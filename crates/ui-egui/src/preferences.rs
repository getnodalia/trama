//! Preferences: a page per subject, picked in a sidebar of the Creator suite's rows, and a search
//! that looks through every page. Each row shows one setting and changes it through its command.

use egui::{Align, Align2, Context, CornerRadius, Layout, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use nodalia_theme::creator;
use serde_json::json;

use crate::FigApp;
use crate::dialogs::{header, ndl_window};
use crate::home_recents::{Sort, SortKey, View};
use crate::i18n::{self, tr, tr_noop, trf};
use crate::theme::{Tokens, regular, semibold};
use crate::{a11y, widgets};

/// The window's size, the same on every page (smaller only when the app's window is).
const SIZE: egui::Vec2 = vec2(860.0, 550.0);
const SIDEBAR: f32 = 204.0;
/// Where a row's control starts being too wide for its label.
const CONTROL: f32 = 230.0;

/// A page of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Appearance,
    Canvas,
    Snapping,
    Editing,
    Files,
    Spelling,
    Collaboration,
    /// The AI assistant's choices (desktop only).
    Assistant,
}

impl Page {
    /// The sidebar, top to bottom. A browser build has no keychain, so no assistant.
    #[cfg(not(target_arch = "wasm32"))]
    pub const ALL: [Page; 9] = [
        Page::General,
        Page::Appearance,
        Page::Canvas,
        Page::Snapping,
        Page::Editing,
        Page::Files,
        Page::Spelling,
        Page::Collaboration,
        Page::Assistant,
    ];
    #[cfg(target_arch = "wasm32")]
    pub const ALL: [Page; 8] =
        [Page::General, Page::Appearance, Page::Canvas, Page::Snapping, Page::Editing, Page::Files, Page::Spelling, Page::Collaboration];

    /// The id `app.preferences {page}` takes.
    pub fn id(self) -> &'static str {
        match self {
            Page::General => "general",
            Page::Appearance => "appearance",
            Page::Canvas => "canvas",
            Page::Snapping => "snapping",
            Page::Editing => "editing",
            Page::Files => "files",
            Page::Spelling => "spelling",
            Page::Collaboration => "collaboration",
            Page::Assistant => "assistant",
        }
    }

    pub fn parse(id: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.id() == id)
    }

    fn icon(self) -> &'static str {
        match self {
            Page::General => "settings",
            Page::Appearance => "palette",
            Page::Canvas => "artboard",
            Page::Snapping => "magnet",
            Page::Editing => "pen",
            Page::Files => "folder",
            Page::Spelling => "spellcheck",
            Page::Collaboration => "users",
            Page::Assistant => "sparkle",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Page::General => tr_noop("General"),
            Page::Appearance => tr_noop("Appearance"),
            Page::Canvas => tr_noop("Canvas"),
            Page::Snapping => tr_noop("Grid and snapping"),
            Page::Editing => tr_noop("Editing"),
            Page::Files => tr_noop("Files"),
            Page::Spelling => tr_noop("Spelling"),
            Page::Collaboration => tr_noop("Collaboration"),
            Page::Assistant => tr_noop("Assistant"),
        }
    }
}

/// The page showing and what the search field holds.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub page: Page,
    pub query: String,
}

/// Open the window, on the page `id` when it names one.
pub fn open(app: &mut FigApp, id: Option<&str>) {
    app.ui.preferences = true;
    app.ui.preferences_view.query.clear();
    if let Some(page) = id.and_then(Page::parse) {
        app.ui.preferences_view.page = page;
    }
}

#[cfg(test)]
#[test]
fn preference_pages_have_system_icons() {
    for page in Page::ALL {
        assert!(nodalia_theme::icons::get(page.icon()).is_some(), "{page:?}");
    }
}

/// The window.
pub fn show(app: &mut FigApp, ctx: &Context) {
    let t = Tokens::get(ctx);
    let mut open = true;
    let screen = ctx.content_rect().size();
    let size = SIZE.min(screen - vec2(64.0, 110.0)).max(vec2(240.0, 120.0));
    ndl_window(tr("Preferences"), ctx).id(egui::Id::unique("trama-preferences")).show(ctx, |ui| {
        ui.set_width(size.x);
        if header(ui, &t, tr("Preferences")) {
            open = false;
        }
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let sidebar = Rect::from_min_size(rect.min, vec2(SIDEBAR.min(size.x * 0.4), size.y));
        let body = Rect::from_min_max(pos2(sidebar.right() + 24.0, rect.top()), rect.max);
        ui.scope_builder(UiBuilder::new().max_rect(sidebar).id_salt("prefs_sidebar"), |ui| pages(app, ui, &t));
        ui.scope_builder(UiBuilder::new().max_rect(body).id_salt("prefs_body"), |ui| {
            let view = app.ui.preferences_view.clone();
            let query = view.query.trim().to_lowercase();
            // Each page keeps its own scroll position; a search starts at the top.
            egui::ScrollArea::both().id_salt((view.page.id(), &query)).auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width((body.width() - 14.0).max(360.0));
                let mut rows = Rows { t, query, page: ("", false), section: ("", false), shown: 0 };
                for page in Page::ALL {
                    if rows.query.is_empty() && page != view.page {
                        continue;
                    }
                    rows.page = (tr(page.label()), true);
                    rows.section = ("", false);
                    draw(app, ui, &mut rows, page);
                }
                if rows.shown == 0 {
                    widgets::label(ui, tr("No setting matches the search."), t.text_secondary);
                }
                ui.add_space(8.0);
            });
        });
    });
    if !open {
        app.ui.preferences = false;
    }
}

/// The search field and the pages under it.
fn pages(app: &mut FigApp, ui: &mut Ui, t: &Tokens) {
    let look = t.creator();
    let state = &mut app.ui.preferences_view;
    let width = ui.available_width();
    ui.scope(|ui| {
        // The text fills the field's line, level with the glass.
        ui.spacing_mut().interact_size.y = 18.0;
        creator::search_field(ui, &look, &mut state.query, tr("Search settings"), width);
    });
    ui.add_space(8.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    let searching = !state.query.trim().is_empty();
    egui::ScrollArea::vertical().id_salt("prefs_pages").auto_shrink([false, false]).show(ui, |ui| {
        for page in Page::ALL {
            let selected = !searching && state.page == page;
            let row = ui.horizontal(|ui| {
                let (tile, hit) = ui.allocate_exact_size(vec2(18.0, 28.0), Sense::CLICK);
                if let Some(icon) = nodalia_theme::icons::get(page.icon()) {
                    let rect = Rect::from_center_size(tile.center(), vec2(16.0, 16.0));
                    let ink = if selected { t.text } else { t.text_secondary };
                    nodalia_theme::icons::suite::paint_tool(ui.painter(), rect, icon, ink, t.accent);
                }
                let response = creator::nav_row(ui, &look, tr(page.label()), selected, false);
                hit.clicked() || response.on_hover_text(tr(page.label())).clicked()
            });
            if row.inner {
                state.page = page;
                state.query.clear();
            }
        }
    });
}

/// What the rows of the page being drawn share: the search, and the headings a row that shows
/// brings with it.
struct Rows {
    t: Tokens,
    /// In lower case; empty: no search.
    query: String,
    /// The headings the rows being drawn are under, and whether each is still to be drawn.
    page: (&'static str, bool),
    section: (&'static str, bool),
    shown: usize,
}

impl Rows {
    fn section(&mut self, title: &'static str) {
        self.section = (title, true);
    }

    /// Whether a row named by `texts` shows, with the headings above it drawn first when it does.
    fn begin(&mut self, ui: &mut Ui, texts: &[&str]) -> bool {
        let named = texts.iter().copied().chain([self.page.0, self.section.0]).any(|s| s.to_lowercase().contains(&self.query));
        if !named {
            return false;
        }
        if std::mem::take(&mut self.page.1) {
            if self.shown > 0 {
                ui.add_space(20.0);
            }
            ui.label(egui::RichText::new(self.page.0).font(semibold(17.0)).color(self.t.text));
            ui.add_space(2.0);
        }
        if std::mem::take(&mut self.section.1) {
            ui.add_space(10.0);
            ui.label(egui::RichText::new(self.section.0).font(semibold(12.5)).color(self.t.text_secondary));
        }
        self.shown += 1;
        true
    }

    /// A setting: its name with `note` under it, and its control at the end of the row.
    fn row(&mut self, ui: &mut Ui, label: &str, note: &str, control: impl FnOnce(&mut Ui)) {
        if !self.begin(ui, &[label, note]) {
            return;
        }
        let t = self.t;
        let width = ui.available_width();
        let space = CONTROL.min(width * 0.55);
        let names = ui.scope(|ui| {
            ui.set_width(width - space - 12.0);
            ui.set_min_height(40.0);
            ui.add_space(if note.is_empty() { 12.0 } else { 5.0 });
            named(ui, &t, label, note);
        });
        // The control sits level with the middle of its name and note.
        let names = names.response.rect;
        let end = Rect::from_min_max(pos2(names.left() + width - space, names.top()), pos2(names.left() + width, names.bottom()));
        ui.scope_builder(UiBuilder::new().max_rect(end).layout(Layout::right_to_left(Align::Center)), |ui| {
            // Numbers look like the fields and drop-downs beside them, not like plain text.
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.weak_bg_fill = t.field;
            widgets.hovered.weak_bg_fill = t.hover;
            control(ui);
        });
    }

    /// An on/off setting: the whole row is its switch. Whether it was clicked.
    fn switch(&mut self, ui: &mut Ui, on: bool, label: &str, note: &str) -> bool {
        if !self.begin(ui, &[label, note]) {
            return false;
        }
        let t = self.t;
        let width = ui.available_width();
        let inner = ui.scope(|ui| {
            ui.set_width(width - 52.0);
            ui.set_min_height(32.0);
            ui.add_space(if note.is_empty() { 9.0 } else { 4.0 });
            named(ui, &t, label, note);
        });
        let rect = Rect::from_min_size(inner.response.rect.min, vec2(width, inner.response.rect.height()));
        let resp = ui.interact(rect, ui.scope_id().with(("pref_switch", label)), Sense::click());
        a11y::checkbox(&resp, label, on);
        widgets::paint_switch(ui, Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(32.0, 18.0)), on);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    /// An on/off setting changed by `command` (which toggles).
    fn toggle(&mut self, app: &mut FigApp, ui: &mut Ui, on: bool, label: &str, note: &str, command: &str) {
        if self.switch(ui, on, label, note) {
            app.run(command, json!({"on": !on}));
        }
    }

    /// Something `body` draws across the page, found by a search for any of `texts`.
    fn block(&mut self, ui: &mut Ui, texts: &[&str], body: impl FnOnce(&mut Ui)) {
        if self.begin(ui, texts) {
            ui.add_space(6.0);
            body(ui);
        }
    }

    /// A line under the row before it, when that row shows.
    fn note(&self, ui: &mut Ui, texts: &[&str], text: &str) {
        if texts.iter().copied().chain([self.page.0, self.section.0]).any(|s| s.to_lowercase().contains(&self.query)) {
            ui.add(egui::Label::new(egui::RichText::new(text).font(regular(11.0)).color(self.t.text_secondary)).wrap());
        }
    }
}

/// A setting's name and the sentence that explains it.
fn named(ui: &mut Ui, t: &Tokens, label: &str, note: &str) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.add(egui::Label::new(egui::RichText::new(label).font(regular(13.0)).color(t.text)).wrap());
    if !note.is_empty() {
        ui.add(egui::Label::new(egui::RichText::new(note).font(regular(12.0)).color(t.text_secondary)).wrap());
    }
}

/// A drop-down of `options` (id, label) at the end of a row; the id picked.
fn choice<'a>(ui: &mut Ui, name: &str, options: &[(&'a str, &str)], current: &str) -> Option<&'a str> {
    let on = |id: &str| id.eq_ignore_ascii_case(current);
    let shown = options.iter().find(|(id, _)| on(id)).or(options.first()).map_or("", |(_, label)| *label);
    let resp = widgets::dropdown(ui, shown, 200.0, None);
    a11y::combo(&resp, name, shown, a11y::menu_open(&resp));
    let mut pick = None;
    crate::right::menu_popup(&resp).show(|ui| {
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for (id, label) in options {
                if crate::right::menu_check(ui, on(id), label, "") {
                    pick = Some(*id);
                    ui.close();
                }
            }
        });
    });
    pick
}

/// A number the user drags or types.
fn number(ui: &mut Ui, name: &str, value: &mut f64, range: std::ops::RangeInclusive<f64>, suffix: &str) -> bool {
    let resp = ui.add(egui::DragValue::new(value).range(range).max_decimals(2).suffix(suffix));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::SpinButton, true, name));
    resp.changed()
}

fn draw(app: &mut FigApp, ui: &mut Ui, rows: &mut Rows, page: Page) {
    match page {
        Page::General => general(app, ui, rows),
        Page::Appearance => appearance(app, ui, rows),
        Page::Canvas => canvas(app, ui, rows),
        Page::Snapping => snapping(app, ui, rows),
        Page::Editing => editing(app, ui, rows),
        Page::Files => files(app, ui, rows),
        Page::Spelling => spelling(app, ui, rows),
        Page::Collaboration => collaboration(app, ui, rows),
        Page::Assistant => assistant(app, ui, rows),
    }
}

/// The suite's own page: its controls keep what they change as it is made.
fn assistant(app: &mut FigApp, ui: &mut Ui, rows: &mut Rows) {
    if !rows.begin(ui, &[tr("Assistant"), "AI", "MCP"]) {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    app.assistant_preferences(ui);
    #[cfg(target_arch = "wasm32")]
    let _ = app;
}

fn general(app: &mut FigApp, ui: &mut Ui, rows: &mut Rows) {
    let prefs = app.session.prefs.clone();
    rows.row(ui, tr("Language"), "", |ui| {
        // Each language by its own name; System follows the OS (the browser on the web).
        let langs: Vec<_> = [("system", tr("System"))]
            .into_iter()
            .chain(i18n::languages().iter().filter(|l| crate::cjk::can_show(l.code)).map(|l| (l.code, l.name)))
            .collect();
        if let Some(code) = choice(ui, tr("Language"), &langs, &prefs.language) {
            app.run("pref.language", json!({"language": code}));
            ui.ctx().request_repaint();
        }
    });
    if let Some(lang) = i18n::current().filter(|l| l.draft) {
        let note = trf("{language}: draft translation, waiting for a native speaker's review.", &[("language", &lang.name)]);
        rows.note(ui, &[tr("Language")], &note);
    }
    // The browser opens the page straight into a file.
    if !cfg!(target_arch = "wasm32") {
        rows.section(tr("When Trama opens"));
        rows.toggle(app, ui, prefs.start_on_home, tr("Start on the Home screen"), tr("Off: Trama opens with a new file."), "pref.startOnHome");
        rows.toggle(app, ui, prefs.loading_banner, tr("Show the loading banner"), "", "pref.loadingBanner");
        #[cfg(not(target_arch = "wasm32"))]
        if prefs.loading_banner {
            banner_stay(app, ui, rows, prefs.loading_banner_stay);
        }
    }
}

/// How long the banner stays: until the window is ready, or at least a few seconds. Its texts come
/// with the banner, in every language.
#[cfg(not(target_arch = "wasm32"))]
fn banner_stay(app: &mut FigApp, ui: &mut Ui, rows: &mut Rows, stay: u64) {
    let texts = nodalia_splash::texts(i18n::current().map_or("en", |l| l.code));
    let options: Vec<_> = nodalia_splash::preference::STAYS.iter().map(|s| (s.to_string(), texts.stay_option(*s))).collect();
    let options: Vec<_> = options.iter().map(|(id, label)| (id.as_str(), label.as_str())).collect();
    rows.row(ui, texts.stay, "", |ui| {
        if let Some(seconds) = choice(ui, texts.stay, &options, &stay.to_string()).and_then(|id| id.parse::<u64>().ok()) {
            app.run("pref.loadingBannerStay", json!({"seconds": seconds}));
        }
    });
}

fn appearance(app: &mut FigApp, ui: &mut Ui, rows: &mut Rows) {
    let theme = app.session.prefs.theme.clone();
    let themes = [("system", tr("System"), "view.themeSystem"), ("light", tr("Light"), "view.themeLight"), ("dark", tr("Dark"), "view.themeDark")];
    rows.block(ui, &[tr("Theme"), tr("Light"), tr("Dark")], |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let width = ((ui.available_width() - 20.0) / 3.0).clamp(60.0, 150.0);
            for (id, label, command) in themes {
                if theme_tile(ui, id, label, theme.eq_ignore_ascii_case(id), width) {
                    app.run(command, json!({}));
                }
            }
        });
        ui.add_space(6.0);
    });
    // The web build installs no icon to choose.
    if nodalia_app_icon::installed(ui.ctx()) {
        let language = crate::i18n::current().map_or("en", |l| l.code);
        let title = nodalia_app_icon::texts(language).title;
        rows.block(ui, &[title], |ui| {
            ui.label(title);
            nodalia_app_icon::preferences(ui, language);
            ui.add_space(6.0);
        });
    }
    let scale = app.session.prefs.ui_scale;
    interface_size(app, ui, rows, scale);
    let note = if app.services.reduce_motion() { tr("Your system asks for reduced motion: animations stay off.") } else { "" };
    let on = app.session.prefs.reduce_motion;
    rows.toggle(app, ui, on, tr("Reduce motion"), note, "pref.reduceMotion");
}

/// A theme as a small window in its own colours, with its name under it. Whether it was clicked.
fn theme_tile(ui: &mut Ui, id: &str, label: &str, on: bool, width: f32) -> bool {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 100.0), Sense::click());
    a11y::radio(&resp, label, on);
    let fill = if on {
        t.selected_row
    } else if resp.hovered() {
        t.hover
    } else {
        t.field
    };
    ui.painter().rect_filled(rect, CornerRadius::same(creator::layout::CONTROL_RADIUS), fill);
    let picture = Rect::from_min_max(rect.min + vec2(8.0, 8.0), pos2(rect.right() - 8.0, rect.bottom() - 26.0));
    let (left, right) = picture.split_left_right_at_fraction(0.5);
    match id {
        "light" => mini_window(ui, picture, picture, &Tokens::light()),
        "dark" => mini_window(ui, picture, picture, &Tokens::dark()),
        _ => {
            mini_window(ui, picture, left, &Tokens::light());
            mini_window(ui, picture, right, &Tokens::dark());
        }
    }
    if on {
        ui.painter().rect_stroke(rect, CornerRadius::same(creator::layout::CONTROL_RADIUS), Stroke::new(2.0, t.accent), StrokeKind::Inside);
    }
    let shown = widgets::elide(ui, label, width - 12.0);
    ui.painter().text(pos2(rect.center().x, rect.bottom() - 13.0), Align2::CENTER_CENTER, shown, regular(11.0), t.text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Trama's window in miniature with `t`'s colours: `clip` is the part of it drawn.
fn mini_window(ui: &Ui, window: Rect, clip: Rect, t: &Tokens) {
    let p = ui.painter().with_clip_rect(clip.intersect(ui.clip_rect()));
    p.rect_filled(window, CornerRadius::same(6), t.canvas);
    let side = window.width() * 0.22;
    let inner = window.shrink(4.0);
    for x in [inner.left(), inner.right() - side] {
        let panel = Rect::from_min_size(pos2(x, inner.top()), vec2(side, inner.height()));
        p.rect_filled(panel, CornerRadius::same(3), t.panel);
        for i in 0..4 {
            let y = panel.top() + 7.0 + i as f32 * 8.0;
            let line = Rect::from_min_max(pos2(panel.left() + 4.0, y), pos2(panel.right() - 4.0 - (i % 2) as f32 * 4.0, y + 2.0));
            p.rect_filled(line, CornerRadius::same(1), if i == 0 { t.text } else { t.text_tertiary });
        }
    }
    let art = Rect::from_center_size(window.center(), vec2(window.width() * 0.3, window.height() * 0.5));
    p.rect_filled(art, CornerRadius::same(3), t.accent);
}

/// The View menu's switches of `ids`, named as the menu names them.
fn view_toggles(app: &mut FigApp, ui: &mut Ui, rows: &mut Rows, items: &[(&str, &str)]) {
    for (id, english) in items {
        let on = trama_engine::cmd::view::setting(&app.session, id).unwrap_or(false);
        rows.toggle(app, ui, on, &i18n::command(id, english), "", id);
    }
}

fn canvas(app: &mut FigApp, ui: &mut Ui, rows: &mut Rows) {
    let prefs = app.session.prefs.clone();
    rows.section(tr("Shown on the canvas"));
    view_toggles(
        app,
        ui,
        rows,
        &[
            ("view.rulers", "Rulers"),
            ("view.pixelGrid", "Pixel grid"),
            ("view.layoutGrids", "Layout grids"),
            ("view.frameOutlines", "Frame outlines"),
            ("view.maskOutlines", "Mask outlines"),
            ("view.slices", "Slices"),
            ("view.comments", "Comments"),
        ],
    );
    rows.section(tr("Layers"));
    rows.toggle(app, ui, prefs.highlight_on_hover, tr("Highlight layers on hover"), "", "pref.highlightHover");
    rows.toggle(app, ui, prefs.show_dimensions, tr("Show dimensions on objects"), "", "pref.showDimensions");
    rows.section(tr("Outline mode"));
    view_toggles(
        app,
        ui,
        rows,
        &[("view.outlinesHiddenLayers", "Include hidden layers in outlines"), ("view.outlinesObjectBounds", "Include object bounds in outlines")],
    );
}

fn snapping(app: &mut FigApp, ui: &mut Ui, rows: &mut Rows) {
    rows.section(tr("Snapping"));
    view_toggles(
        app,
        ui,
        rows,
        &[("view.snapPixel", "Snap to pixel grid"), ("view.snapObjects", "Snap to objects"), ("view.snapGeometry", "Snap to geometry")],
    );
    let (mut small, mut big) = (app.session.prefs.nudge_small, app.session.prefs.nudge_big);
    rows.section(tr("Nudge amount"));
    rows.row(ui, tr("Arrow keys"), "", |ui| {
        if number(ui, tr("Arrow keys"), &mut small, 0.1..=100.0, " px") {
            app.run("pref.nudge", json!({"small": small}));
        }
    });
    rows.row(ui, tr("With Shift"), "", |ui| {
        if number(ui, tr("With Shift"), &mut big, 1.0..=1000.0, " px") {
            app.run("pref.nudge", json!({"big": big}));
        }
    });
    rows.section(tr("Boards"));
    board_grid(app, ui, rows);
}

/// The grid boards show (`board.grid`): its style, then (with a grid) how far apart, how large and
/// how strong its marks are, and graph paper's cells per strong line.
fn board_grid(app: &mut FigApp, ui: &mut Ui, rows: &mut Rows) {
    use trama_engine::board_grid::{CONTRAST, GridStyle, MAJOR, SIZE, SPACING};
    let g = app.session.prefs.board_grid.clone().sanitized();
    let mut set = None;
    let styles =
        [(GridStyle::Dots, tr("Dots")), (GridStyle::Lines, tr("Lines")), (GridStyle::Graph, tr("Graph paper")), (GridStyle::None, tr("None"))];
    rows.row(ui, tr("Board grid"), "", |ui| {
        let options = styles.map(|(style, label)| (style.id(), label));
        if let Some(id) = choice(ui, tr("Board grid"), &options, g.style.id()) {
            set = Some(json!({"style": id}));
        }
    });
    if g.style != GridStyle::None {
        let mut spacing = g.spacing;
        rows.row(ui, tr("Spacing"), "", |ui| {
            if number(ui, tr("Spacing"), &mut spacing, SPACING.0..=SPACING.1, " px") {
                set = Some(json!({"spacing": spacing}));
            }
        });
        if g.style == GridStyle::Graph {
            let mut major = g.major;
            rows.row(ui, tr("Strong line every"), "", |ui| {
                let resp = ui.add(egui::DragValue::new(&mut major).range(MAJOR.0..=MAJOR.1));
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::SpinButton, true, tr("Strong line every")));
                if resp.changed() {
                    set = Some(json!({"major": major}));
                }
            });
        }
        for (key, label, value, (lo, hi)) in [("size", tr("Size"), g.size, SIZE), ("contrast", tr("Contrast"), g.contrast, CONTRAST)] {
            rows.row(ui, label, "", |ui| {
                let mut percent = value * 100.0;
                if number(ui, label, &mut percent, lo * 100.0..=hi * 100.0, " %") {
                    set = Some(json!({key: percent / 100.0}));
                }
                // A double-click goes back to the usual one.
                if let Some((v, _)) = widgets::slider(ui, egui::Id::unique(("pref_board_grid", key)), lo..=hi, Some(1.0), Some(value), 130.0, label) {
                    set = Some(json!({key: v.map_or(1.0, |v| (v * 20.0).round() / 20.0)}));
                }
            });
        }
        if g != Default::default() {
            rows.block(ui, &[tr("Reset grid"), tr("Board grid")], |ui| {
                if widgets::button(ui, tr("Reset grid"), false, true).clicked() {
                    set = Some(json!({"reset": true}));
                }
            });
        }
    }
    if let Some(p) = set {
        app.run("board.grid", p);
    }
}

fn editing(app: &mut FigApp, ui: &mut Ui, rows: &mut Rows) {
    let prefs = app.session.prefs.clone();
    rows.section(tr("Tools and layers"));
    rows.toggle(app, ui, prefs.keep_tool, tr("Keep tool selected after use"), "", "pref.keepTool");
    rows.toggle(app, ui, prefs.rename_duplicates, tr("Rename duplicated layers"), "", "pref.renameDuplicates");
    rows.toggle(app, ui, prefs.number_keys_opacity, tr("Use number keys for opacity"), "", "pref.numberKeysOpacity");
    rows.section(tr("Mouse wheel"));
    let note = tr("The wheel zooms and Cmd/Ctrl with the wheel scrolls. Off: the other way round.");
    rows.toggle(app, ui, prefs.scroll_wheel_zoom, tr("Scroll wheel zoom"), note, "pref.scrollWheelZoom");
    rows.toggle(app, ui, prefs.invert_zoom, tr("Invert zoom direction"), "", "pref.invertZoom");
    let label = i18n::command("pref.zoomSpeed", "Wheel zoom speed");
    rows.row(ui, &label, tr("A trackpad pinch keeps its own speed."), |ui| {
        let (lo, hi) = trama_engine::ZOOM_SPEED;
        let mut percent = prefs.zoom_speed * 100.0;
        if number(ui, &label, &mut percent, lo * 100.0..=hi * 100.0, " %") {
            app.run("pref.zoomSpeed", json!({"speed": percent / 100.0}));
        }
        let id = egui::Id::unique("pref_zoom_speed");
        // A double-click goes back to the usual speed.
        if let Some((speed, _)) = widgets::slider(ui, id, lo..=hi, Some(1.0), Some(prefs.zoom_speed), 130.0, &label) {
            app.run("pref.zoomSpeed", json!({"speed": speed.map_or(1.0, |v| (v * 20.0).round() / 20.0)}));
        }
    });
}

fn files(app: &mut FigApp, ui: &mut Ui, rows: &mut Rows) {
    let prefs = app.session.prefs.clone();
    // The browser has no files to save to.
    if !cfg!(target_arch = "wasm32") {
        rows.section(tr("Saving"));
        let note = tr("Files that already have a name. New files still ask for one.");
        rows.toggle(app, ui, prefs.auto_save, tr("Save files automatically"), note, "pref.autoSave");
        let label = i18n::command("pref.autoSaveDelay", "Time before saving automatically");
        rows.row(ui, &label, tr("Counted from the last change."), |ui| {
            let mut secs = prefs.auto_save_delay;
            let (lo, hi) = trama_engine::AUTO_SAVE_DELAY;
            ui.add_enabled_ui(prefs.auto_save, |ui| {
                if number(ui, &label, &mut secs, lo..=hi, " s") {
                    app.run("pref.autoSaveDelay", json!({"seconds": secs}));
                }
            });
        });
    }
    rows.section(tr("Recent files"));
    let (view, sort) = (View::of(&prefs), Sort::of(&prefs));
    rows.row(ui, tr("Show as"), "", |ui| {
        if let Some(v) = choice(ui, tr("Show as"), &[("grid", tr("Grid")), ("list", tr("List"))], view.id()).and_then(View::parse) {
            v.store(&mut app.session.prefs);
            app.session.prefs_unsaved = true;
        }
    });
    rows.row(ui, tr("Order"), "", |ui| {
        let keys = SortKey::ALL.map(|k| (k.id(), tr(k.label())));
        if let Some(k) = choice(ui, tr("Order"), &keys, sort.key.id()).and_then(SortKey::parse) {
            Sort::by(k).store(&mut app.session.prefs);
            app.session.prefs_unsaved = true;
        }
    });
    let label = i18n::command("pref.recentLimit", "Recent files to remember");
    rows.row(ui, &label, "", |ui| {
        let (lo, hi) = trama_engine::RECENT_LIMIT;
        // Kept when the drag ends: passing through a small number must not drop files.
        let id = egui::Id::unique("pref_recent_limit");
        let mut files = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(prefs.recent_limit);
        let resp = ui.add(egui::DragValue::new(&mut files).range(lo..=hi).update_while_editing(false));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::SpinButton, true, &*label));
        if resp.dragged() {
            ui.data_mut(|d| d.insert_temp(id, files));
        } else {
            ui.data_mut(|d| d.remove::<usize>(id));
            if files != prefs.recent_limit {
                app.run("pref.recentLimit", json!({"files": files}));
            }
        }
    });
    let any = !prefs.recent_files.is_empty();
    rows.row(ui, tr("Clear recent"), tr("Only the list: the files stay where they are."), |ui| {
        if widgets::button(ui, tr("Clear"), false, any).clicked() {
            app.run("file.openRecent", json!({"clear": true}));
            app.session.prefs_unsaved = true;
        }
    });
}

fn spelling(app: &mut FigApp, ui: &mut Ui, rows: &mut Rows) {
    let prefs = app.session.prefs.clone();
    rows.toggle(app, ui, prefs.spell_check, tr("Check spelling while typing"), "", "pref.spellCheck");
    rows.row(ui, tr("Spelling language"), "", |ui| {
        // The interface's languages that have a dictionary on this computer, each by its own name.
        let langs: Vec<_> = [("auto", tr("Same as the interface"))]
            .into_iter()
            .chain(i18n::languages().iter().filter(|l| trama_engine::spell::is_proofed(l.code)).map(|l| (l.code, l.name)))
            .collect();
        if let Some(code) = choice(ui, tr("Spelling language"), &langs, &prefs.spell_language) {
            app.run("pref.spellLanguage", json!({"language": code}));
        }
    });
    rows.section(tr("Your dictionary"));
    rows.block(ui, &[&i18n::command("text.spell.addWord", "Add to dictionary")], |ui| {
        let t = Tokens::get(ui.ctx());
        if prefs.spell_words.is_empty() {
            widgets::label(ui, tr("Words you add from a misspelled word's menu show here."), t.text_secondary);
        }
        egui::ScrollArea::vertical().id_salt("pref_words").max_height(200.0).auto_shrink([false, true]).show_rows(
            ui,
            widgets::FIELD_H,
            prefs.spell_words.len(),
            |ui, shown| {
                for word in prefs.spell_words.get(shown).unwrap_or_default() {
                    ui.push_id(word, |ui| {
                        ui.horizontal(|ui| {
                            widgets::label(ui, word, t.text);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if widgets::button(ui, tr("Remove"), false, true).clicked() {
                                    app.run("text.spell.removeWord", json!({"word": word}));
                                }
                            });
                        });
                    });
                }
            },
        );
    });
}

fn collaboration(app: &mut FigApp, ui: &mut Ui, rows: &mut Rows) {
    let prefs = app.session.prefs.clone();
    rows.row(ui, tr("Your name"), tr("Signs your comments and names you in live sessions."), |ui| {
        crate::live::name_field(app, ui, egui::Id::unique("pref_user_name"), 200.0);
    });
    view_toggles(app, ui, rows, &[("view.multiplayerCursors", "Multiplayer cursors")]);
    rows.section(tr("Sharing"));
    let name = tr("Server for online sharing");
    let off = if prefs.publish_server.is_empty() { tr("Online sharing is off: files are shared on the local network only.") } else { "" };
    rows.row(ui, name, off, |ui| {
        // Where Share ▸ Online keeps files and join codes are asked; no key here (preferences are
        // saved as text).
        let usual = prefs.publish_server == trama_engine::live::DEFAULT_SERVER;
        if widgets::button(ui, tr("Reset"), false, !usual).on_hover_text(tr("Back to the Trama server")).clicked() {
            app.run("pref.publishServer", json!({}));
        }
        let width = ui.available_width();
        if let Some(url) = widgets::text_field_named(ui, egui::Id::unique("pref_publish_server"), &prefs.publish_server, width, name) {
            app.run("pref.publishServer", json!({"url": url}));
        }
    });
    // Where the app registers itself as the opener of invite links (Windows).
    if let Some(on) = app.session.invite_links_on() {
        let note = tr("trama:// links from a browser, chat or email open this app and join the session.");
        rows.toggle(app, ui, on, tr("Open invite links in Trama"), note, "collab.registerLinks");
    }
    rows.section(tr("Prototypes"));
    let label = i18n::command("proto.linkNotice", "Notice before leaving for a link");
    let shown = !prefs.link_notice_skipped;
    if rows.switch(ui, shown, &label, "") {
        app.run("proto.linkNotice", json!({"show": !shown}));
    }
}

/// Preferences ▸ Interface size: a size relative to the system's display scale (100 % is the
/// system's own), as a drop-down that takes effect at once. The browser has its own zoom, so there
/// the row only says so.
fn interface_size(app: &mut FigApp, ui: &mut egui::Ui, rows: &mut Rows, chosen: f64) {
    let name = tr("Interface size");
    if cfg!(target_arch = "wasm32") {
        rows.row(ui, name, tr("Use your browser's zoom to change the interface size."), |_| {});
        return;
    }
    let percent = |size: f64| trf("{percent}%", &[("percent", &crate::ui_scale::percent(size as f32))]);
    let shown = percent(chosen);
    let note = tr("Relative to your system's display scaling (100% is the system's own size). Document zoom is separate.");
    rows.row(ui, name, note, |ui| {
        let (sample, _) = ui.allocate_exact_size(vec2(60.0, 40.0), Sense::hover());
        let size = 12.0 * (chosen as f32).clamp(0.75, 3.0);
        let ink = ui.visuals().text_color();
        ui.painter().rect_filled(sample, 7.0, ui.visuals().faint_bg_color);
        ui.painter_at(sample).text(sample.center(), egui::Align2::CENTER_CENTER, "Aa", egui::FontId::proportional(size), ink);
        let resp = crate::widgets::dropdown(ui, &shown, 120.0, None);
        crate::a11y::combo(&resp, name, &shown, crate::a11y::menu_open(&resp));
        crate::right::menu_popup(&resp).show(|ui| {
            let focused = ui.memory(|memory| memory.focused());
            let step = ui.input(|input| {
                if input.key_pressed(egui::Key::ArrowDown) || (input.key_pressed(egui::Key::Tab) && !input.modifiers.shift) {
                    1
                } else if input.key_pressed(egui::Key::ArrowUp) || (input.key_pressed(egui::Key::Tab) && input.modifiers.shift) {
                    -1
                } else {
                    0
                }
            });
            let mut rows = Vec::with_capacity(crate::ui_scale::SIZES.len());
            for size in crate::ui_scale::SIZES {
                let label = percent(size);
                let selected = (chosen - size).abs() < 1e-6;
                let row = crate::right::menu_row(ui, &format!("{}{label}", if selected { "✓ " } else { "    " }), "", 0.0, |_, _, _| {});
                crate::a11y::menu_item(&row, &label, "", Some(selected));
                if row.has_focus() {
                    ui.memory_mut(|memory| memory.set_focus_lock_filter(row.id, egui::EventFilter { tab: true, ..Default::default() }));
                }
                rows.push(row.id);
                if row.clicked() {
                    app.run("pref.uiScale", json!({"scale": size}));
                    ui.close();
                }
            }
            // Spatial focus can jump to a control behind the popup when the menu overlaps the
            // Preferences window. Once an item is focused, walk the menu's own rows instead.
            if step != 0
                && let Some(index) = rows.iter().position(|id| Some(*id) == focused)
            {
                let next = index.saturating_add_signed(step).min(rows.len() - 1);
                ui.memory_mut(|memory| {
                    memory.request_focus(rows[next]);
                    memory.move_focus(egui::FocusDirection::None);
                });
            }
        });
    });
    let reset = i18n::command("pref.uiScaleReset", "Default interface size");
    rows.block(ui, &[name, &reset], |ui| {
        ui.horizontal_wrapped(|ui| {
            let lo = trama_engine::UI_SCALE_MIN * 100.0;
            let hi = trama_engine::UI_SCALE_MAX * 100.0;
            let draft = ui.scope_id().with("interface-scale-draft");
            let mut value = ui.data(|d| d.get_temp::<f64>(draft)).unwrap_or(chosen * 100.0);
            let input = egui::DragValue::new(&mut value).range(lo..=hi).suffix(" %").max_decimals(1).update_while_editing(false);
            let edit = ui.add(input).accessible_name(name);
            if edit.dragged() {
                ui.data_mut(|d| d.insert_temp(draft, value));
            } else if edit.changed() || edit.drag_stopped() {
                ui.data_mut(|d| d.remove::<f64>(draft));
                app.run("pref.uiScale", json!({"scale": value / 100.0}));
            }
            let look = Tokens::get(ui.ctx()).creator();
            if creator::secondary_button(ui, &look, &reset, (chosen - 1.0).abs() > 1e-6).clicked() {
                app.run("pref.uiScaleReset", json!({}));
            }
        });
    });
    // Said in words, not only by the menu's value: the window is too small for the size chosen.
    if app.ui.ui_scale.limited {
        let note = trf(
            "The window is too small for {size}%, so the interface is drawn at {drawn}%. Make the window larger to use {size}%.",
            &[("size", &crate::ui_scale::percent(chosen as f32)), ("drawn", &crate::ui_scale::percent(app.ui.ui_scale.zoom))],
        );
        rows.note(ui, &[name], &note);
    }
}
