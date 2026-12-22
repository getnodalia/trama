//! Dialogs: About, Preferences, keyboard shortcuts, find & replace, rename layers, variables,
//! export.

use std::path::Path;

use egui::{Align2, Context, CornerRadius, RichText, Sense, Stroke, vec2};
use serde_json::{Value, json};
use trama_color::ColorProfile;
use trama_doc::{ExportFormat, ExportSetting, ExportSize, NodeId};
use trama_engine::cmd::file::{export_jobs, exportable_layers};

use crate::FigApp;
use crate::export_panel::{export_layers, save_one, suggested_name};
use crate::i18n::{self, tr, tr_noop, trf, trn};
use crate::theme::{Tokens, regular, semibold};

mod batch_rename;
mod color_profile;
mod export;
mod menu_input;

pub use batch_rename::BatchRenameUi;
use batch_rename::batch_rename_dialog;
#[cfg(test)]
pub(crate) use batch_rename::batch_rename_params;
pub(crate) use batch_rename::open_batch_rename;
use color_profile::color_profile_dialog;
use export::export_dialog;
pub(crate) use export::file_saved;
pub use menu_input::MenuInput;
use menu_input::menu_input_dialog;
pub mod branch_ui;
pub mod import_report;
pub mod missing_fonts;
pub mod plugins_ui;
pub mod sampled_color;
pub mod updates_ui;
pub mod variables_panel;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where a report goes.
const ISSUES: &str = "https://github.com/getnodalia/trama/issues";

/// What the desktop app says when its window couldn't open with `error` (no frame was drawn: the
/// language is the one [`i18n::set`] picked from the preferences). `backend_set`: `WGPU_BACKEND`
/// named the graphics API, so the hint is to unset it rather than to try another one. `tried`: the
/// graphics APIs the app already started again with, so naming another one wouldn't help.
pub fn window_failed(error: &str, backend_set: bool, tried: Option<&str>) -> String {
    let hint = if let Some(apis) = tried {
        trf(
            "Trama tried {apis}, then again with lower requirements on the power-saving GPU. Updating the graphics driver often helps.",
            &[("apis", &apis)],
        )
    } else if backend_set {
        tr("WGPU_BACKEND is set and names the graphics API to use; unsetting it lets Trama choose.").to_string()
    } else if cfg!(windows) {
        // Direct3D 12 and OpenGL are both offered, but wgpu keeps the Direct3D 12 adapter it picked
        // even when its device then fails, so naming OpenGL alone can still help.
        format!(
            "{}

set WGPU_BACKEND=gl
trama.exe",
            tr("Updating the graphics driver often helps. To use OpenGL only, start Trama from a Command Prompt with:")
        )
    } else {
        tr("Updating the graphics driver often helps. WGPU_BACKEND (vulkan, gl, metal) names another graphics API to try.").to_string()
    };
    format!(
        "{}

{hint}

{}",
        trf("Trama couldn't open its window: {error}", &[("error", &error)]),
        trf("If it keeps happening, please report it at {link} with this message.", &[("link", &ISSUES)])
    )
}

/// A dialog window, centred.
pub(crate) fn window<'a>(title: &'a str, ctx: &Context) -> egui::Window<'a> {
    floating(title, ctx).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
}

/// A window styled like the dialogs that the user can move.
pub(crate) fn floating<'a>(title: &'a str, ctx: &Context) -> egui::Window<'a> {
    let t = Tokens::get(ctx);
    egui::Window::new(title).collapsible(false).resizable(false).frame(
        egui::Frame::window(&ctx.global_style())
            .fill(t.panel)
            .corner_radius(egui::CornerRadius::same(crate::theme::ISLAND_RADIUS))
            .inner_margin(egui::Margin::same(20)),
    )
}

/// A dialog in NDL's look: no system title bar; its heading and the round close button (the only
/// window control a dialog has) come from [`header`].
pub(crate) fn ndl_window<'a>(title: &'a str, ctx: &Context) -> egui::Window<'a> {
    window(title, ctx).title_bar(false)
}

/// The heading of an [`ndl_window`]: its title and NDL's round close button at the end. Returns
/// whether the button was clicked.
pub(crate) fn header(ui: &mut egui::Ui, t: &Tokens, title: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), egui::Sense::hover());
    let mut job = egui::text::LayoutJob::simple_singleline(title.to_owned(), crate::theme::semibold(15.0), t.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width((rect.width() - 40.0).max(0.0));
    let g = ui.painter().layout_job(job);
    ui.painter().galley(egui::pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, t.text);
    let close = egui::Rect::from_center_size(egui::pos2(rect.right() - 14.0, rect.center().y), vec2(28.0, 28.0));
    let id = ui.scope_id().with("ndl_dialog_close");
    let clicked = nodalia_theme::creator::close_button(ui, &t.creator(), close, id);
    // NDL names the button in English; screen readers get it in the interface's language.
    ui.ctx().accesskit_node_builder(id, |n| n.set_label(tr("Close")));
    ui.add_space(8.0);
    clicked
}

/// The About window's tab row, drawn like the Design / Prototype tabs of the right panel.
/// A row of tabs (the About window's, the shortcuts panel's): the current one highlighted.
pub(crate) fn tab_strip<T: Copy + PartialEq>(ui: &mut egui::Ui, t: &Tokens, tabs: &[T], label: fn(T) -> &'static str, current: &mut T) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for &tab in tabs {
            let label = label(tab);
            let active = *current == tab;
            let galley = ui.painter().layout_no_wrap(label.into(), semibold(11.0), if active { t.text } else { t.text_secondary });
            let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + 16.0, 24.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, label));
            if active || resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(5), t.hover);
            }
            ui.painter().galley(egui::pos2(r.min.x + 8.0, r.center().y - galley.size().y / 2.0), galley, t.text);
            if resp.clicked() {
                *current = tab;
            }
        }
    });
}

/// About Trama: the page every Nodalia app shares (`nodalia_theme::about`), with Trama's mark, name
/// and version, what it is, the suite it belongs to and its links, then the credit the upstream
/// project keeps in NOTICE and LICENSE-MIT. There are no Contributors or Models tabs.
fn about_body(ui: &mut egui::Ui, t: &Tokens) {
    use nodalia_theme::about as ndl;
    ui.set_width(ndl::measures::WIDTH);
    let version = trf("Version {version}", &[("version", &VERSION)]);
    let links = [
        ndl::Link { label: "getnodalia.com/trama", url: "https://getnodalia.com/trama" },
        ndl::Link { label: tr("Source code and issues on GitHub"), url: "https://github.com/getnodalia/trama" },
    ];
    let info = ndl::Info {
        name: "Trama",
        version: &version,
        tagline: tr("Interface design and prototyping. A free, open-source design tool written in Rust, part of Nodalia."),
        suite: "",
        links: &links,
        footer: tr("Dual-licensed MIT OR Apache-2.0. Made by the Nodalia team and community."),
    };
    let page = ndl::page(ui, &t.creator(), &info, |ui, rect| crate::theme::paint_app_icon(ui, rect));
    if let Some(link) = page.picked.and_then(|i| links.get(i)) {
        ui.ctx().open_url(egui::OpenUrl::new_tab(link.url));
    }
    ui.add_space(4.0);
    // The upstream project's credit, as NOTICE and LICENSE-MIT keep it.
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(tr("Trama began as FigCraft, by the ArtCraft Team and the FigCraft contributors, under the same licences."))
                .color(t.text_secondary)
                .font(regular(11.0)),
        );
    });
}

/// Escape closes the topmost simple dialog (one without menus of its own), before the canvas's
/// shortcuts see it (it doesn't deselect), like a system dialog: from one of its fields too. A menu
/// open over the dialog (Preferences ▸ Interface size) takes the first Escape and closes alone.
pub fn keys(app: &mut FigApp, ctx: &Context) {
    if egui::Popup::is_any_open(ctx) {
        return;
    }
    let u = &mut app.ui;
    let open = u.color_profile.is_some()
        || u.menu_input.is_some()
        || u.find.is_some()
        || u.batch_rename.is_some()
        || u.import_report.is_some()
        || u.missing_fonts.is_some()
        || u.confirm_close
        || matches!(u.close_tab, Some(crate::windows::TabClose::Ask(_)))
        || u.export_preview
        || u.shortcuts_panel
        || u.preferences
        || u.about;
    if !open || !ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        return;
    }
    if u.menu_input.take().is_some()
        || u.color_profile.take().is_some()
        || u.find.take().is_some()
        || u.batch_rename.take().is_some()
        || u.import_report.take().is_some()
        || u.missing_fonts.take().is_some()
    {
        return;
    }
    if matches!(u.close_tab, Some(crate::windows::TabClose::Ask(_))) {
        u.close_tab = None;
        return;
    }
    for flag in [&mut u.confirm_close, &mut u.export_preview, &mut u.shortcuts_panel, &mut u.preferences, &mut u.about] {
        if std::mem::take(flag) {
            return;
        }
    }
}

/// Draw the app's dialogs and cards: pending opens/imports/missing fonts, About,
/// Preferences, shortcuts, find/replace, batch rename, menu input, variables, dev compare,
/// branch, export preview, colour profile, plugin, live join/publish, online dialogs and
/// close confirmation.
pub fn show(app: &mut FigApp, ctx: &Context) {
    // Dropped files waiting to open: their card, then (once it has shown) the files.
    crate::pending_open::pending_opens(app, ctx);
    crate::import_report::show(app, ctx);
    crate::missing_fonts::show(app, ctx);
    crate::sampled_color::show(app, ctx);
    let t = Tokens::get(ctx);
    if app.ui.about {
        let mut open = true;
        ndl_window(tr("About Trama"), ctx).show(ctx, |ui| {
            if header(ui, &t, tr("About Trama")) {
                open = false;
            }
            about_body(ui, &t);
        });
        if !open {
            app.ui.about = false;
        }
    }
    if app.ui.preferences {
        let mut open = true;
        ndl_window(tr("Preferences"), ctx).show(ctx, |ui| {
            // Wide enough for the longest row, so the header ends where the rows do.
            ui.set_width((ctx.content_rect().width() - 60.0).clamp(280.0, 540.0));
            if header(ui, &t, tr("Preferences")) {
                open = false;
            }
            // Taller than a short window, so it scrolls and the header stays.
            let room = (ctx.content_rect().height() - 120.0).max(160.0);
            egui::ScrollArea::vertical().min_scrolled_height(room).max_height(room).show(ui, |ui| {
                let prefs = app.session.prefs.clone();
                let mut toggles = vec![];
                for (label, val, cmd) in [
                    (tr("Keep tool selected after use"), prefs.keep_tool, "pref.keepTool"),
                    (tr("Highlight layers on hover"), prefs.highlight_on_hover, "pref.highlightHover"),
                    (tr("Rename duplicated layers"), prefs.rename_duplicates, "pref.renameDuplicates"),
                    (tr("Show dimensions on objects"), prefs.show_dimensions, "pref.showDimensions"),
                    (tr("Use number keys for opacity"), prefs.number_keys_opacity, "pref.numberKeysOpacity"),
                    (tr("Scroll wheel zoom"), prefs.scroll_wheel_zoom, "pref.scrollWheelZoom"),
                    (tr("Invert zoom direction"), prefs.invert_zoom, "pref.invertZoom"),
                    (tr("Reduce motion"), prefs.reduce_motion, "pref.reduceMotion"),
                    (tr("Check spelling while typing"), prefs.spell_check, "pref.spellCheck"),
                ] {
                    if crate::widgets::checkbox(ui, val, label) {
                        toggles.push(cmd);
                    }
                }
                if app.services.reduce_motion() {
                    crate::widgets::label(ui, tr("Your system asks for reduced motion: animations stay off."), t.text_secondary);
                }
                // The browser has no files to save to.
                if !cfg!(target_arch = "wasm32") && crate::widgets::checkbox(ui, prefs.auto_save, tr("Save files automatically")) {
                    toggles.push("pref.autoSave");
                }
                if !cfg!(target_arch = "wasm32") && crate::widgets::checkbox(ui, prefs.start_on_home, tr("Start on the Home screen")) {
                    toggles.push("pref.startOnHome");
                }
                if !cfg!(target_arch = "wasm32") && crate::widgets::checkbox(ui, prefs.loading_banner, tr("Show the loading banner")) {
                    toggles.push("pref.loadingBanner");
                }
                for c in toggles {
                    app.run(c, json!({}));
                }
                #[cfg(not(target_arch = "wasm32"))]
                if prefs.loading_banner {
                    banner_stay(app, ui, prefs.loading_banner_stay);
                }
                // Where the app registers itself as the opener of invite links (Windows).
                if let Some(on) = app.session.invite_links_on() {
                    if crate::widgets::checkbox(ui, on, tr("Open invite links in Trama")) {
                        app.run("collab.registerLinks", json!({"on": !on}));
                    }
                    crate::widgets::label(
                        ui,
                        tr("trama:// links from a browser, chat or email open this app and join the session."),
                        t.text_secondary,
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(tr("Your name"));
                    crate::live::name_field(app, ui, egui::Id::unique("pref_user_name"), 160.0);
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(tr("Server for online sharing"));
                    // Where Share ▸ Online keeps files and join codes are asked; no key here
                    // (preferences are saved as text).
                    let name = tr("Server for online sharing");
                    if let Some(url) =
                        crate::widgets::text_field_named(ui, egui::Id::unique("pref_publish_server"), &prefs.publish_server, 220.0, name)
                    {
                        app.run("pref.publishServer", json!({"url": url}));
                    }
                    let usual = prefs.publish_server == trama_engine::live::DEFAULT_SERVER;
                    if crate::widgets::button(ui, tr("Reset"), false, !usual).on_hover_text(tr("Back to the Trama server")).clicked() {
                        app.run("pref.publishServer", json!({}));
                    }
                });
                if prefs.publish_server.is_empty() {
                    crate::widgets::label(ui, tr("Online sharing is off: files are shared on the local network only."), t.text_secondary);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(tr("Nudge amount"));
                    let mut small = prefs.nudge_small;
                    let mut big = prefs.nudge_big;
                    let a = ui.add(egui::DragValue::new(&mut small).range(0.1..=100.0));
                    let b = ui.add(egui::DragValue::new(&mut big).range(1.0..=1000.0));
                    if a.changed() || b.changed() {
                        app.run("pref.nudge", json!({"small": small, "big": big}));
                    }
                });
                ui.add_space(8.0);
                interface_size(app, ui, prefs.ui_scale);
                ui.add_space(8.0);
                crate::board_bar::grid_settings(app, ui);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(tr("Theme"));
                    for (l, c) in
                        [(tr_noop("Light"), "view.themeLight"), (tr_noop("Dark"), "view.themeDark"), (tr_noop("System"), "view.themeSystem")]
                    {
                        if ui.selectable_label(app.session.prefs.theme.eq_ignore_ascii_case(l), tr(l)).clicked() {
                            app.run(c, json!({}));
                        }
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(tr("Language"));
                    // Each language by its own name; System follows the OS (the browser on the web).
                    let langs = || {
                        [("system", tr("System"))]
                            .into_iter()
                            .chain(i18n::languages().iter().filter(|l| crate::cjk::can_show(l.code)).map(|l| (l.code, l.name)))
                    };
                    let on = |code: &str| app.session.prefs.language.eq_ignore_ascii_case(code);
                    let selected = langs().find(|(code, _)| on(code)).map_or(tr("System"), |(_, name)| name);
                    let resp = crate::widgets::dropdown(ui, selected, 220.0, None);
                    let mut pick = None;
                    crate::right::menu_popup(&resp).show(|ui| {
                        for (code, name) in langs() {
                            if crate::right::menu_check(ui, on(code), name, "") {
                                pick = Some(code);
                                ui.close();
                            }
                        }
                    });
                    if let Some(code) = pick {
                        app.run("pref.language", json!({"language": code}));
                        ui.ctx().request_repaint();
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(tr("Spelling language"));
                    // The interface's languages that have a dictionary on this computer, each by its own name.
                    let langs = || {
                        [("auto", tr("Same as the interface"))]
                            .into_iter()
                            .chain(i18n::languages().iter().filter(|l| trama_engine::spell::is_proofed(l.code)).map(|l| (l.code, l.name)))
                    };
                    let on = |code: &str| app.session.prefs.spell_language.eq_ignore_ascii_case(code);
                    let selected = langs().find(|(code, _)| on(code)).map_or(tr("Same as the interface"), |(_, name)| name);
                    let resp = crate::widgets::dropdown(ui, selected, 220.0, None);
                    let mut pick = None;
                    crate::right::menu_popup(&resp).show(|ui| {
                        for (code, name) in langs() {
                            if crate::right::menu_check(ui, on(code), name, "") {
                                pick = Some(code);
                                ui.close();
                            }
                        }
                    });
                    if let Some(code) = pick {
                        app.run("pref.spellLanguage", json!({"language": code}));
                    }
                });
                if let Some(lang) = i18n::current().filter(|l| l.draft) {
                    let note = trf("{language}: draft translation, waiting for a native speaker's review.", &[("language", &lang.name)]);
                    crate::widgets::label(ui, &note, t.text_secondary);
                }
            });
        });
        if !open {
            app.ui.preferences = false;
        }
    }
    crate::shortcuts_panel::show(app, ctx);
    if let Some((mut find, mut replace)) = app.ui.find.clone() {
        let mut open = true;
        let mut action = None;
        let t = Tokens::get(ctx);
        floating(tr("Find and replace"), ctx)
            .id(egui::Id::unique("Find and replace"))
            .title_bar(false)
            .anchor(Align2::LEFT_TOP, vec2(260.0, 120.0))
            .show(ctx, |ui| {
                ui.set_width(280.0);
                if header(ui, &t, tr("Find and replace")) {
                    open = false;
                }
                let r = ui.add(egui::TextEdit::singleline(&mut find).hint_text(tr("Find")).desired_width(260.0));
                crate::widgets::select_all_on_focus(ui, &r, &find);
                let r = ui.add(egui::TextEdit::singleline(&mut replace).hint_text(tr("Replace with")).desired_width(260.0));
                crate::widgets::select_all_on_focus(ui, &r, &replace);
                ui.horizontal(|ui| {
                    if ui.button(tr("Find")).clicked() {
                        action = Some(false);
                    }
                    if ui.button(tr("Replace all")).clicked() {
                        action = Some(true);
                    }
                });
            });
        if let Some(rep) = action
            && !find.is_empty()
        {
            let r = if rep {
                app.run("edit.findReplace", json!({"find": find, "replace": replace, "layerNames": false}))
            } else {
                app.run("edit.findReplace", json!({"find": find, "layerNames": true}))
            };
            if let Some(v) = r {
                let n = v["matches"].as_array().map(|a| a.len()).unwrap_or(0);
                app.toast(trn("{n} matches", n, &[]));
            }
        }
        app.ui.find = if open { Some((find, replace)) } else { None };
    }
    batch_rename_dialog(app, ctx);
    menu_input_dialog(app, ctx);
    crate::variables_panel::show(app, ctx);
    crate::dev_compare::show(app, ctx);
    crate::branch_ui::show(app, ctx);
    if app.ui.export_preview {
        export_dialog(app, ctx);
    }
    color_profile_dialog(app, ctx);
    crate::plugins_ui::show(app, ctx);
    crate::live::join_dialog(app, ctx);
    crate::live::publish_dialog(app, ctx);
    crate::online::dialogs(app, ctx);
    crate::windows::confirm_close(app, ctx);
    crate::windows::confirm_close_tab(app, ctx);
}

/// How long the loading banner stays at least. Its crate carries the texts in every language.
#[cfg(not(target_arch = "wasm32"))]
fn banner_stay(app: &mut FigApp, ui: &mut egui::Ui, stay: u64) {
    let texts = nodalia_splash::texts(i18n::current().map_or("en", |l| l.code));
    ui.horizontal(|ui| {
        ui.label(texts.stay);
        let resp = crate::widgets::dropdown(ui, &texts.stay_option(stay), 160.0, None);
        let mut pick = None;
        crate::right::menu_popup(&resp).show(|ui| {
            for seconds in nodalia_splash::preference::STAYS {
                if crate::right::menu_check(ui, stay == seconds, &texts.stay_option(seconds), "") {
                    pick = Some(seconds);
                    ui.close();
                }
            }
        });
        if let Some(seconds) = pick {
            app.run("pref.loadingBannerStay", json!({"seconds": seconds}));
        }
    });
}

/// Preferences ▸ Interface size: a size relative to the system's display scale (100 % is the
/// system's own), as a drop-down that takes effect at once. The browser has its own zoom, so there
/// the row only says so.
fn interface_size(app: &mut FigApp, ui: &mut egui::Ui, chosen: f64) {
    let t = Tokens::get(ui.ctx());
    if cfg!(target_arch = "wasm32") {
        ui.label(tr("Interface size"));
        crate::widgets::label(ui, tr("Use your browser's zoom to change the interface size."), t.text_secondary);
        return;
    }
    let percent = |size: f64| trf("{percent}%", &[("percent", &crate::ui_scale::percent(size as f32))]);
    let shown = percent(chosen);
    ui.horizontal(|ui| {
        ui.label(tr("Interface size"));
        let resp = crate::widgets::dropdown(ui, &shown, 120.0, None);
        crate::a11y::combo(&resp, tr("Interface size"), &shown, crate::a11y::menu_open(&resp));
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
    crate::widgets::label(
        ui,
        tr("Relative to your system's display scaling (100% is the system's own size). Document zoom is separate."),
        t.text_secondary,
    );
    // Said in words, not only by the menu's value: the window is too small for the size chosen.
    if app.ui.ui_scale.limited {
        let note = trf(
            "The window is too small for {size}%, so the interface is drawn at {drawn}%. Make the window larger to use {size}%.",
            &[("size", &crate::ui_scale::percent(chosen as f32)), ("drawn", &crate::ui_scale::percent(app.ui.ui_scale.zoom))],
        );
        crate::widgets::label(ui, &note, t.text_secondary);
    }
}
