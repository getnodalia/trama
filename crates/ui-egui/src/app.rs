use super::clock::{AUTO_SAVE_RETRY_SECS, AUTOSAVE_SECS, CJK_CHANGES, FrameClock, TOAST_SECS, ToastClock, repaint_in};
use super::open::OPEN_EXTENSIONS;
use super::services::{DialogFuture, PickFuture, Picked, RepaintWaker, Services};
use super::state::{LEFT_PANEL, LeftTab, MOBILE_STRIP, MobilePanel, NARROW_WIDTH, PANEL_DEFAULT, RIGHT_PANEL, RightTab, TitleBar, fit_panels};
use super::{
    Arc, Done, FigApp, NodeId, OsStr, Path, PathBuf, PendingAck, PendingDialog, Poll, Session, TaskContext, UiState, Value, Waker, a11y, branch_ui,
    canvas, cjk, comments, cursors, dev_compare, dialogs, frame_stats, home, home_recents, i18n, icons, import_report, json, layers, live, menus,
    missing_fonts, online, plugins_ui, present, render_worker, right, selection_spacing, shortcuts, style_picker, tabs, theme, toolbar, ui_scale,
    updates_ui, variable_ui, versions, widgets, windows,
};

mod clipboard;
mod commands;
mod control;
mod files;
mod frame;
mod ime;

/// The side panels' fill, and the colour of their edge lines to put back inside them. As
/// islands the panels are the window's colour around their cards, and their edge lines, which
/// would cross the gaps, are cleared without giving up their room.
fn side_panel_colours(ui: &mut egui::Ui, t: &theme::Tokens, islands: bool) -> (egui::Color32, egui::Color32) {
    let edge_line = ui.visuals().widgets.noninteractive.bg_stroke.color;
    if !islands {
        return (edge_line, t.panel);
    }
    ui.visuals_mut().widgets.noninteractive.bg_stroke.color = egui::Color32::TRANSPARENT;
    (edge_line, t.bg)
}

/// How much of the rail's side toward the left panel is window colour between its islands.
const RAIL_STRIP: f32 = 6.0;

/// Takes the strip beside the left panel off the rail's rect, and returns that strip.
pub(crate) fn cut_rail_strip(rail: &mut egui::Rect, mirrored: bool) -> egui::Rect {
    let mut strip = *rail;
    if mirrored {
        strip.max.x = rail.min.x + RAIL_STRIP;
        rail.min.x = strip.max.x;
    } else {
        strip.min.x = rail.max.x - RAIL_STRIP;
        rail.max.x = strip.min.x;
    }
    strip
}

/// The rail's island stops short of the left panel, so the panel's cards stand apart from it.
/// The strip is painted over, so nothing in either moves; `rail` shrinks to the island.
fn part_rail_from_panel(painter: &egui::Painter, window: egui::Color32, rail: &mut egui::Rect, mirrored: bool) {
    painter.rect_filled(cut_rail_strip(rail, mirrored), 0.0, window);
}

impl FigApp {
    /// Construct `FigApp` from a session and services, taking panel widths and pages height
    /// from preferences and initializing UI, canvas, clocks, capture/IME and transient channel
    /// state.
    pub fn new(session: Session, services: Box<dyn Services>) -> Self {
        // The main window's panels open as wide as they were left.
        // Widths saved under other limits are clamped to the current ones, not rejected; one that
        // isn't finite falls back to the default.
        let (left_width, right_width) = session.prefs.panel_widths;
        let within = |w: f32, range: std::ops::RangeInclusive<f32>| if w.is_finite() { w.clamp(*range.start(), *range.end()) } else { PANEL_DEFAULT };
        let (left_width, right_width) = (within(left_width, LEFT_PANEL), within(right_width, RIGHT_PANEL));
        let pages_height = session.prefs.pages_height;
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            assistant_rt: Default::default(),
            #[cfg(target_os = "linux")]
            global_menu: None,
            ui: UiState { left_width, right_width, pages_height, ..UiState::default() },
            session,
            canvas: canvas::CanvasState::default(),
            services,
            worker: None,
            fonts_installed: false,
            script_fonts: None,
            cjk_checked: None,
            language: None,
            field_focus: false,
            panels_unsaved: false,
            control_queue: Vec::new(),
            control_waits: Default::default(),
            control_input: Vec::new(),
            frame_stats: frame_stats::FrameStats::default(),
            windows: windows::Windows::default(),
            window_requests: Vec::new(),
            waiting: Vec::new(),
            pending_dialog: None,
            #[cfg(not(target_arch = "wasm32"))]
            cloud_saves: Default::default(),
            ui_context: None,
            automation_roots: None,
            control_input_doc: None,
            control_synthetic: false,
            input_acks: Vec::new(),
            applied_acks: Vec::new(),
            applied_input: None,
            control_input_queued: false,
            applied_frame: None,
            clock: FrameClock::default(),
            capture: crate::control::CaptureState::default(),
            logic_ticked: false,
            ui_frame_stamp: None,
            ime: egui::ime_context::ImeContextTracker::new(),
            updates_rt: updates_ui::Runtime::default(),
            #[cfg(test)]
            ime_observations: 0,
        }
    }

    /// UI-phase setup that needs a real current `Ui`: fonts/language/theme, interface zoom and the
    /// render worker. Runs once per frame (pass 0) for the main window, and once per frame for
    /// every child window (`windows::draw`), never on a logic-only tick.
    fn ui_setup(&mut self, ctx: &egui::Context) {
        self.viewport_setup(ctx);
    }

    /// The app-global part of [`Self::ui_setup`] that every window's frame needs: language, fonts,
    /// theme and `ui.dark`, the render worker, and the interface zoom plan. eframe only calls
    /// `App::ui` for the root window, so a child must run this itself before it draws; a child that
    /// only runs while the root is minimised still gets theme switches, CJK faces for its own
    /// document, and the right `ui.dark` for its tabs and dialogs.
    pub(crate) fn viewport_setup(&mut self, ctx: &egui::Context) {
        if self.language.as_ref() != Some(&self.session.prefs.language) {
            i18n::set(&self.session.prefs.language, self.services.system_language().as_deref());
            self.language = Some(self.session.prefs.language.clone());
            self.ui.mirrored = i18n::right_to_left();
        }
        // egui's own chrome follows: scroll bars on the left, submenus opening to the left,
        // checkboxes with their label on the left.
        if ctx.global_style().right_to_left != self.ui.mirrored {
            let mirrored = self.ui.mirrored;
            ctx.all_styles_mut(|s| s.right_to_left = mirrored);
        }
        // Screen-reader and bidi language of the UI (fork E17).
        ctx.set_language(i18n::current().map(|l| l.code.to_string()));
        if !self.fonts_installed {
            // Cmd/Ctrl+= / - / 0 zoom the canvas (view.zoomIn, view.zoomOut, view.zoom100): egui's
            // own keyboard zoom would scale the whole interface on the same keys.
            ctx.options_mut(|o| o.zoom_with_keyboard = false);
            // A double-click's window is the platform's (0.5 s, Windows' default), not egui's
            // stricter 0.3 s: a double-click the OS takes must enter a shape's points too.
            ctx.memory_mut(|m| m.options.input_options.max_double_click_delay = 0.5);
            theme::install_fonts(ctx, false, 0);
            self.fonts_installed = true;
            // Installed fonts apply from the next frame; a child window draws on here, so ask for
            // that frame (the root draws nothing on the frame it installs them).
            ctx.request_repaint();
        } else if trama_text::system_fonts_scanned() {
            // Once the system fonts are indexed: faces for names in scripts the UI fonts lack, and
            // for each CJK script once something shows it.
            let installed = self.script_fonts.map_or(0, |(s, _)| s);
            let cjk = installed | self.cjk_needed(ctx, installed);
            // The UI language's script leads the CJK faces, so another language lays them out again.
            let lang = i18n::current().map_or("en", |l| l.code);
            if self.script_fonts != Some((cjk, lang)) {
                self.script_fonts = Some((cjk, lang));
                theme::install_fonts(ctx, true, cjk);
            }
        }
        // egui's zoom is for the whole app and multiplies each window's own system scale, so the
        // size is the same relative to every screen; the main window, whose size can hold a size
        // back, sets it. The browser keeps its own zoom. Every window records its own plan (the
        // Preferences warning and `ui.inspect` read it), from its own size.
        {
            let window_px = ctx.content_rect().size() * ctx.pixels_per_point();
            let size = if cfg!(target_arch = "wasm32") { 1.0 } else { self.session.prefs.ui_scale };
            let plan = ui_scale::plan(size, ctx.native_pixels_per_point(), Some((window_px.x, window_px.y)));
            if ctx.viewport_id() == egui::ViewportId::ROOT {
                ctx.set_zoom_factor(plan.zoom);
            }
            // A size that just changed (a key, Preferences, a command) draws at the new size from
            // the next frame: ask for it rather than wait for the next input.
            if plan != self.ui.ui_scale {
                ctx.request_repaint();
            }
            self.ui.ui_scale = plan;
        }
        let dark = match self.session.prefs.theme.as_str() {
            "dark" => true,
            // The active visuals were set by us last frame (possibly for a manual theme). Read the
            // integration's OS theme; winit reports none on Linux and the BSDs, where the platform
            // services' colour scheme answers instead. Without either, keep the light fallback.
            "system" => ctx.system_theme().map(|t| t == egui::Theme::Dark).or_else(|| self.services.system_dark()).unwrap_or(false),
            _ => false,
        };
        self.ui.dark = dark;
        // New files take the theme's page colour (existing pages keep theirs).
        self.session.set_ui_dark(dark);
        theme::apply_with(ctx, if dark { theme::Tokens::dark() } else { theme::Tokens::light() }, self.reduce_motion());
        if self.worker.is_none() {
            self.worker = Some(render_worker::Worker::new(ctx.clone()));
        }
    }

    /// On Linux, export the menus to the desktop's top bar when it shows the focused app's menus
    /// (NDL); elsewhere, or with no such bar, they stay in the main menu. Call it once, at start.
    pub fn install_global_menu(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "linux")]
        {
            let items = crate::global_menu::items(self);
            self.global_menu = crate::global_menu::install(ctx, &items).map(|m| (m, 0.0));
        }
        #[cfg(not(target_os = "linux"))]
        let _ = ctx;
    }

    /// Runs what was picked in the desktop's top-bar menu and keeps its items current.
    #[cfg(target_os = "linux")]
    fn serve_global_menu(&mut self) {
        let Some((menu, _)) = self.global_menu.as_ref() else { return };
        let picked: Vec<String> = menu.take();
        for id in &picked {
            crate::global_menu::run(self, id);
        }
        let now = self.now_secs();
        if picked.is_empty() && self.global_menu.as_ref().is_some_and(|(_, sent)| now - sent < 0.5) {
            return;
        }
        let items = crate::global_menu::items(self);
        if let Some((menu, sent)) = self.global_menu.as_mut() {
            menu.update(&items);
            *sent = now;
        }
    }

    /// Draw the whole UI: the main window (the other windows draw themselves).
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        #[cfg(not(target_arch = "wasm32"))]
        let t0 = std::time::Instant::now();
        let ctx = ui.ctx().clone();
        self.ui_context = Some(ctx.clone());
        #[cfg(not(target_arch = "wasm32"))]
        crate::cloud::poll(self, &ctx);
        // `App::logic` already ticked this pass; direct harnesses do not call it. The marker only
        // covers the tick that shares this pass: clearing it here keeps a direct `App::ui` harness
        // ticking on every frame (it used to tick every other frame).
        if !std::mem::take(&mut self.logic_ticked) {
            self.background_tick(&ctx);
            self.logic_ticked = false;
        }
        // Setup once per frame (pass 0), not once per pass and never on a logic-only tick.
        let stamp = (ctx.viewport_id(), ctx.cumulative_frame_nr());
        let first = !self.fonts_installed;
        if ctx.current_pass_index() == 0 && self.ui_frame_stamp != Some(stamp) {
            self.ui_frame_stamp = Some(stamp);
            self.frame_stats.record(&ctx);
            self.ui_setup(&ctx);
        }
        if first && self.fonts_installed {
            // New fonts apply from the next frame; draw nothing until then. Anything taken into
            // this frame's (undrawn) input waits for the first drawn frame.
            ctx.request_repaint();
            if let Some(events) = self.applied_input.take() {
                self.push_control_input(events);
            }
            self.input_acks.append(&mut self.applied_acks);
            self.applied_frame = None;
            self.control_synthetic = false;
            // The next (drawn) frame ticks for itself in a direct harness.
            self.logic_ticked = false;
            self.observe_ime(&ctx, false);
            return;
        }
        windows::begin(self, &ctx);
        let (files, prefs) = (self.session.docs.len(), self.session.prefs.clone());
        self.frame(ui);
        windows::settle(self, &ctx, files);
        if self.session.prefs != prefs {
            // This window too: a preference set during the frame (the interface size, the theme)
            // is applied as the next frame begins, so ask for it now rather than wait for input.
            ctx.request_repaint();
            windows::repaint_others(self, &ctx);
        }
        windows::show(self, &ctx);
        // The injected batch was applied by the frame that took it. A discarded sizing pass keeps
        // its acknowledgement for the presented pass but never replays the input (its side effects
        // already happened and would otherwise duplicate).
        self.end_input_frame(&ctx);
        // Plugins installed, removed or set up are kept at once: a crash doesn't lose them.
        // So are the owner tokens of files put online, and preferences a command keeps at once.
        if std::mem::take(&mut self.session.plugins.unsaved)
            | std::mem::take(&mut self.session.live.unsaved)
            | std::mem::take(&mut self.session.prefs_unsaved)
        {
            self.services.save_prefs(&self.session.prefs);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.ui.frame_ms = t0.elapsed().as_secs_f64() * 1000.0;
            self.frame_stats.timed(self.ui.frame_ms);
        }
    }

    /// One frame of the window drawing now.
    pub(crate) fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // Bind this input batch before controls or pointer input can replace its composing
        // target/caret. Outgoing IME receipts run after mutation and cannot authorize it.
        let ime_input = shortcuts::ImeInputBaseline::capture(self);
        let t = theme::Tokens::get(&ctx);
        // A field that had the keyboard when the frame began keeps its keys from the shortcuts
        // even if it lets go during the frame (Enter commits it), or as it began (egui drops the
        // focus on Escape before the frame, which cancels the field's edit and nothing else).
        let typing = std::mem::take(&mut self.field_focus) || a11y::field_focused(&ctx);
        // Bind the originating field/file before tabs can switch. Its widget commits only after
        // processing this batch; delivery remains deferred until the following frame.
        let field_save = shortcuts::prepare_field_save(self, &ctx);
        let paste = shortcuts::paste_events(self, &ctx);
        // A dialog that closed acts first, in the window it was opened from.
        self.poll_dialog(&ctx);
        // Control requests run first so their results reflect this frame.
        crate::control::drain(self, &ctx);
        #[cfg(target_os = "linux")]
        if self.windows.current == 0 {
            self.serve_global_menu();
        }
        windows::requests(self, &ctx);
        selection_spacing::sync(self, &ctx);
        // Before any widget: the navigation keys (F6, Tab, arrows, Escape) move the keyboard.
        a11y::begin(self, &ctx, ui.scope_id());
        if self.ui.title_bar == TitleBar::Custom {
            tabs::resize_edges(&ctx);
        }
        if self.ui.icon_gallery {
            icons::gallery(&ctx);
        }
        theme::set_doc_profile(&ctx, self.session.doc().map_or(trama_color::ColorProfile::Srgb, |d| d.color_profile));
        widgets::set_nudge(&ctx, self.session.prefs.nudge_small, self.session.prefs.nudge_big);
        self.sync_dev_mode();
        self.end_pen_outside_design();
        tabs::relink_presents(self);
        tabs::tab_bar(self, ui);
        // Control/window work and this pass's physical tab click may have replaced the owner.
        // A shared field ID in that replacement must never consume the old commit marker.
        let field_save = shortcuts::revalidate_field_save(self, &ctx, field_save);
        // Docked at the window's edge, outside the panels; not over a presentation.
        #[cfg(not(target_arch = "wasm32"))]
        if self.ui.present.is_none() {
            self.assistant_panel(ui);
        }
        if self.ui.present.is_some() {
            // A close request can arrive while the presenter fills the window. Let its unsaved
            // changes dialog take Escape and draw above the player just as it does in the editor.
            dialogs::keys(self, &ctx);
            present::show(self, ui);
            // NDL's main menu (the hamburger in the bar) opens here too.
            menus::popups(self, &ctx);
            dialogs::show(self, &ctx);
            updates_ui::show(self, &ctx);
            // What went wrong while presenting (a widget's plugin failing) shows over it.
            self.toast_ui(&ctx);
            windows::requests(self, &ctx);
            shortcuts::clear_field_save_marker(&ctx);
            self.observe_ime(&ctx, false);
            return;
        }
        if !self.has_files() || self.ui.home {
            let docs = &self.session.docs;
            self.canvas.drop_closed(|uid| docs.iter().any(|d| d.uid == uid));
            home::show(self, ui);
            // The shortcuts panel belongs to the canvas; it doesn't hang over the home screen
            // (cleared after the home widgets, which may have just asked for it).
            self.ui.shortcuts_panel = false;
            // The keymap runs with the canvas; here the one shortcut that still applies is read directly.
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) {
                self.run("app.preferences", serde_json::json!({}));
            }
            dialogs::keys(self, &ctx);
            // NDL's main menu (the hamburger in the bar) opens on Home too.
            menus::popups(self, &ctx);
            dialogs::show(self, &ctx);
            updates_ui::show(self, &ctx);
            self.toast_ui(&ctx);
            windows::requests(self, &ctx);
            shortcuts::clear_field_save_marker(&ctx);
            self.observe_ime(&ctx, false);
            return;
        }
        let hidden = self.session.ds().map(|d| d.view.ui_hidden).unwrap_or(false);
        // Minimized (Shift+Cmd/Ctrl+\, the Minimize button by the file name): "collapses the
        // navigation bar, left sidebar, and right sidebar"; "If you select an object while the
        // panels are minimized, the left sidebar remains minimized while the right sidebar expands
        // [...] Once all objects are deselected, the right panel minimizes again" (Explore the
        // navigation bar and left sidebar). The toolbar stays; Hide UI takes everything.
        let narrow = !hidden && ui.available_width() < NARROW_WIDTH;
        // A narrow window has no sidebars beside the canvas to take: its panels open from their
        // buttons as before, and the interface is minimized again once the window is wide.
        let minimized = !hidden && !narrow && self.session.ds().is_ok_and(|d| d.view.ui_minimized);
        let right_minimized = minimized && self.session.selection().is_empty();
        let mobile = self.ui.mobile_panel.filter(|_| narrow);
        self.ui.narrow = narrow;
        // A narrow window shows the right panel when its button asks for it, a board's too.
        let right_open = (self.right_panel_shown(hidden) && !narrow && !right_minimized) || mobile == Some(MobilePanel::Right);
        // A highlighted fill, stroke or effect row goes with the panel it's in, before it draws.
        crate::property_rows::reconcile(self, &ctx, right_open);
        // A right-to-left UI language mirrors the window: the "left" rail and panel go on the
        // right, the "right" (Design) panel on the left. Their ids and widths stay as they are.
        let mirrored = self.ui.mirrored;
        let side = |start: bool, id: &'static str| if start != mirrored { egui::Panel::left(id) } else { egui::Panel::right(id) };
        // The panels and the canvas are NDL islands on the window's colour, `ISLAND_GAP` apart and
        // from the window's edges (the tab bar above is the gap at their top). With the interface
        // hidden or minimized, and in a phone-sized window, the canvas has the whole window.
        let islands = !hidden && !minimized && !narrow;
        let gap = if islands { theme::ISLAND_GAP } else { 0.0 };
        self.ui.islands = islands;
        // An island's outer margin on the window's start (left) or end side: `edge` toward the
        // window's edge, `inner` toward the canvas, and the gap below.
        let island = |start: bool, edge: f32, inner: f32| {
            let (l, r) = if start != mirrored { (edge, inner) } else { (inner, edge) };
            egui::Margin { left: l as i8, right: r as i8, top: 0, bottom: gap as i8 }
        };
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, t.bg);
        // The panels' edge lines would cross the gaps: clear their colour, keeping their room.
        let (edge_line, side_fill) = side_panel_colours(ui, &t, islands);
        let mut rail_rect = None;
        let rail_open = !hidden && !minimized && (!narrow || mobile == Some(MobilePanel::Left));
        if rail_open {
            side(true, "left_rail")
                .exact_size(layers::RAIL_WIDTH + gap)
                .resizable(false)
                .frame(egui::Frame::NONE.fill(t.panel).outer_margin(island(true, gap, 0.0)))
                .show(ui, |ui| {
                    rail_rect = Some(ui.max_rect());
                    a11y::region(&mut self.ui.nav, ui, a11y::Region::Layers, egui::accesskit::Role::Navigation, i18n::tr("Sidebar"));
                    ui.visuals_mut().widgets.noninteractive.bg_stroke.color = edge_line;
                    layers::rail(self, ui)
                });
        }
        // The panels are as wide as asked, less in a window too small for them and the canvas.
        let left_open = !hidden && !minimized && if narrow { mobile == Some(MobilePanel::Left) } else { !self.ui.left_collapsed };
        // The gaps beside the left panel, around the right one and the canvas take their room.
        let room = (ui.available_width() - 3.0 * gap).max(0.0);
        let (left_w, right_w) = if narrow {
            let w = (room - MOBILE_STRIP).max(0.0);
            (if left_open { w } else { 0.0 }, w)
        } else {
            fit_panels(room, left_open.then_some(self.ui.left_width), right_open.then_some(self.ui.right_width))
        };
        let rows = ui.available_rect_before_wrap().y_range();
        let mut edges: Vec<(&str, f32, f32, f32)> = Vec::new();
        // The x of the edge facing the canvas of a panel `w` wide on the window's start (left)
        // side, or its end side (the middle of the gap between its island and the canvas's), and
        // which way a drag to the right sizes it. `outer`: the gap between the panel's island and
        // the window's edge.
        let edge = |ui: &egui::Ui, start: bool, w: f32, outer: f32| {
            let room = ui.available_rect_before_wrap();
            if start != mirrored { (room.min.x + outer + w + gap / 2.0, 1.0) } else { (room.max.x - outer - w - gap / 2.0, -1.0) }
        };
        if left_open {
            if !narrow {
                let (x, grows) = edge(ui, true, left_w, 0.0);
                edges.push(("left", x, left_w, grows));
            }
            side(true, "left_panel")
                .resizable(false)
                .exact_size(left_w + gap / 2.0)
                .frame(egui::Frame::NONE.fill(side_fill).outer_margin(island(true, 0.0, gap / 2.0)))
                .show(ui, |ui| {
                    let label = match self.ui.left_tab {
                        _ if self.ui.versions.open => i18n::tr("Version history"),
                        LeftTab::File => i18n::tr("Layers"),
                        LeftTab::Assets => i18n::tr("Assets"),
                    };
                    a11y::region(&mut self.ui.nav, ui, a11y::Region::Layers, egui::accesskit::Role::Pane, label);
                    ui.visuals_mut().widgets.noninteractive.bg_stroke.color = edge_line;
                    layers::left_panel(self, ui)
                });
        }
        self.ui.right_panel_rect = None;
        if right_open {
            if !narrow {
                let (x, grows) = edge(ui, false, right_w, gap);
                edges.push(("right", x, right_w, grows));
            }
            side(false, "right_panel")
                .resizable(false)
                .exact_size(right_w + gap * 1.5)
                .frame(egui::Frame::NONE.fill(side_fill).outer_margin(island(false, gap, gap / 2.0)))
                .show(ui, |ui| {
                    let label = right_tab_label(self.ui.right_tab);
                    a11y::region(&mut self.ui.nav, ui, a11y::Region::Properties, egui::accesskit::Role::Pane, label);
                    ui.visuals_mut().widgets.noninteractive.bg_stroke.color = edge_line;
                    right::right_panel(self, ui)
                });
        }
        // The canvas island: half the gap beside a panel's island, the whole gap at the window's edge.
        let (start_side, end_side) = (rail_open, right_open);
        let (on_left, on_right) = if mirrored { (end_side, start_side) } else { (start_side, end_side) };
        let beside = |panel: bool| if panel { (gap / 2.0) as i8 } else { gap as i8 };
        let canvas_margin = egui::Margin { left: beside(on_left), right: beside(on_right), top: 0, bottom: gap as i8 };
        ui.visuals_mut().widgets.noninteractive.bg_stroke.color = edge_line;
        let mut canvas_rect = None;
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.canvas).outer_margin(canvas_margin)).show(ui, |ui| {
            canvas_rect = Some(ui.max_rect());
            let worker = self.worker.take();
            let mut worker = worker.unwrap_or_else(|| render_worker::Worker::new(ctx.clone()));
            canvas::show(self, ui, &mut worker);
            // The strip the floating bottom toolbar covers, for Zoom to selection (0 when it's hidden).
            let inset =
                if !hidden && mobile.is_none() { f64::from(self.canvas.rect.max.y - toolbar::pill_rect(self.canvas.rect, 0.0).min.y) } else { 0.0 };
            if let Ok(ds) = self.session.ds_mut() {
                ds.view.bottom_inset = inset;
            }
            self.worker = Some(worker);
            if !hidden && mobile.is_none() {
                ui.scope_builder(egui::UiBuilder::new().id_salt("toolbar"), |ui| {
                    a11y::container(ui, egui::accesskit::Role::Toolbar, i18n::tr("Tools"));
                    toolbar::show(self, ui);
                });
            }
        });
        if islands
            && left_open
            && let Some(r) = rail_rect.as_mut()
        {
            part_rail_from_panel(ui.painter(), t.bg, r, mirrored);
        }
        // The islands' rounded corners, over what each drew; the side panels' cards draw their own.
        for r in [rail_rect, canvas_rect].into_iter().flatten().filter(|_| islands) {
            theme::round_island(ui.painter(), &t, r);
        }
        if narrow {
            // In the strip beside the open panel; with none open, on the Design panel's side.
            let at_right = (mobile == Some(MobilePanel::Left)) != mirrored;
            let x = if at_right { ctx.content_rect().max.x - MOBILE_STRIP + 4.0 } else { ctx.content_rect().min.x + 4.0 };
            self.mobile_buttons(&ctx, egui::pos2(x, rows.min + 8.0));
        } else if minimized {
            // Where the navigation bar was: on the right in a mirrored window.
            let x = if mirrored { ctx.content_rect().max.x - 40.0 } else { ctx.content_rect().min.x + 8.0 };
            self.expand_button(&ctx, egui::pos2(x, rows.min + 8.0));
        }
        // The panels' edges, over the canvas and the panels (drawn after them: they take the press).
        for (name, x, shown, grows) in edges {
            if let Some(w) = Self::panel_edge(ui, name, x, rows, shown, grows) {
                let (l, r) = if name == "left" { (w, self.ui.right_width) } else { (self.ui.left_width, w) };
                self.set_panel_widths(l, r);
                self.panels_unsaved = true;
            }
        }
        // Kept once the drag is over (not on every pointer move).
        if self.panels_unsaved && !ctx.input(|i| i.pointer.any_down()) {
            self.panels_unsaved = false;
            self.services.save_prefs(&self.session.prefs);
        }
        // Before the shortcuts: keys the hovered pane's prototype uses don't reach the editor, and
        // the arrows step through comment threads with the Comment tool.
        present::show_pane(self, &ctx);
        comments::keys(self, &ctx);
        dev_compare::keys(self, &ctx);
        branch_ui::keys(self, &ctx);
        live::dialog_keys(self, &ctx);
        dialogs::keys(self, &ctx);
        shortcuts::handle_input(self, &ctx, typing, paste, ime_input, field_save);
        menus::popups(self, &ctx);
        variable_ui::picker(self, &ctx);
        style_picker::show(self, &ctx);
        self.end_unwanted_text_preview(&ctx);
        self.end_pen_outside_design();
        dialogs::show(self, &ctx);
        updates_ui::show(self, &ctx);
        // A scrub that changed speed (the pointer moved up or down) says so at the bottom.
        if let Some(notice) = ctx.data_mut(|d| d.remove_temp::<&'static str>(widgets::scrub_notice_id())) {
            self.toast(i18n::tr(notice));
        }
        self.toast_ui(&ctx);
        // A rename started after the layers panel drew (Cmd/Ctrl+R, a double-click) opens its field
        // next frame; while the panel isn't drawn (the interface hidden or minimized, the panel
        // closed in a narrow window) the rename waits for it without asking for frames.
        if self.ui.rename.is_some_and(|r| r.start) && left_open && self.ui.left_tab == LeftTab::File {
            ctx.request_repaint();
        }
        a11y::end(self, &ctx);
        self.field_focus = a11y::field_focused(&ctx);
        windows::requests(self, &ctx);
        // Your pointer, selection and view to the others in each live session (when they
        // changed), from the window with its file.
        let windows = &self.windows;
        self.session.live_sync_in(|uid| uid.map_or(0, |u| windows.of(u)) == windows.current);
        // The canvas editor's IME context is observed exactly once per pass, after every command
        // this pass ran (shortcuts, menus, dialogs, window requests and live sync). A focused panel
        // field or an open palette owns the platform IME instead; the early `home`/present paths
        // above make the same single idle observation.
        self.observe_ime(&ctx, !typing && !self.field_focus && self.ui.palette.is_none());
    }
}

/// The right panel's tab name, which its accessibility region reads.
pub(crate) fn right_tab_label(tab: RightTab) -> &'static str {
    match tab {
        RightTab::Design => i18n::tr("Design"),
        RightTab::Prototype => i18n::tr("Prototype"),
        RightTab::Inspect => i18n::tr("Developer Mode"),
    }
}
