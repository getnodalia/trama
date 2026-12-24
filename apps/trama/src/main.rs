//! Trama desktop app.
//!
//! Usage: `trama [--control <port>] [files…] [trama://join?…]` (an invite link joins that
//! live session; the app registers itself as the opener of such links: `collab.registerLinks`).
//!
//! `--control <port>` (or `TRAMA_CONTROL_PORT`) starts a localhost JSON-lines control server:
//! `{"id":1,"method":"engine.execute","params":{"command":"shape.rectangle","params":{"x":0,"y":0,"width":100,"height":100}}}`
//! → `{"id":1,"ok":true,"result":{…}}`. Methods: `trama_ui_egui::control`.
//!
//! `--automation-read-root <dir>` / `--automation-write-root <dir>` (each repeatable) confine the
//! files the window and the control channel read and write (`trama_engine::file_access`); the
//! app's own folders (settings, recovery copies, installed plugins) and opening the files given on
//! the command line are not. A root that isn't an existing folder stops the app at startup, and so
//! does any flag the app doesn't know (a mistyped root flag must not start the app unconfined).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

// A missing Windows GNU flag re-enables the COM error-info lookup that crashes while AccessKit
// reports a removed UI Automation node. Catch build configurations that drop the workaround.
#[cfg(all(target_os = "windows", target_env = "gnu", not(windows_slim_errors)))]
compile_error!("Windows GNU builds must set windows_slim_errors to keep UI Automation responsive");

mod args;
mod control_server;
mod gamepad;
mod graphics;
mod open_requests;
mod recovery;
mod services;
mod splash;
mod startup;
mod window_frame;

#[cfg(test)]
mod args_tests;
#[cfg(test)]
mod graphics_tests;
#[cfg(test)]
mod open_requests_tests;
#[cfg(test)]
mod recovery_online_tests;
#[cfg(test)]
mod recovery_tests;
#[cfg(test)]
mod services_tests;
#[cfg(test)]
mod settings_dir_tests;
#[cfg(test)]
mod startup_tests;

use std::sync::{Arc, Mutex};

use serde_json::json;
use trama_engine::Session;
use trama_ui_egui::windows::with_app;
use trama_ui_egui::{ControlRequest, FigApp};

/// The app state lives in [`trama_ui_egui::windows`] (other windows draw it too).
struct App {
    queue: Arc<Mutex<Vec<ControlRequest>>>,
    ctx_slot: Arc<Mutex<Option<egui::Context>>>,
    /// The window title last sent: a viewport command asks for another frame, so it's only sent
    /// when the title changes (sending it every frame kept an idle window redrawing).
    title: String,
    /// Shared with the services, which write the copies after a panic.
    recovery: recovery::Shared,
    /// Keeps the custom title bar's undecorated windows borderless (Windows, #1343).
    window_frame: window_frame::WindowFrame,
    /// Documents and quit requests from the file manager, the Dock and Open With.
    open_requests: nodalia_open::Inbox,
}

impl eframe::App for App {
    /// Native eframe logic callback: store the first context, drain control requests, run
    /// guarded background work, poll file-manager open requests, handle close requests and title
    /// changes, and schedule recovery repaints on the app clock.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        {
            let mut slot = self.ctx_slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if slot.is_none() {
                *slot = Some(ctx.clone());
            }
        }
        let title = with_app(|fig| {
            control_server::drain_queue(&self.queue, &mut fig.control_queue);
            // Phase-safe background work: control queues, autosave/recovery deadlines, live polling.
            // It runs on logic-only callbacks too, so it never reads UI input.
            trama_ui_egui::windows::guard(fig, ctx, |fig| fig.background_tick(ctx));
            open_requests::poll(&self.open_requests, fig, ctx);
            // Closing the window asks about unsaved changes (and keeps the app running while other
            // windows are open).
            trama_ui_egui::windows::on_close_request(fig, ctx);
            fig.title()
        });
        // Window title follows the document.
        if let Some(title) = title
            && title != self.title
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        // Recovery deadlines use the same monotonic clock as the app's background work: a
        // logic-only tick leaves `ctx.input(i.time)` stale.
        if let Some(wait) = with_app(|fig| {
            let now = fig.now_secs();
            recovery::lock(&self.recovery).as_mut().and_then(|r| r.tick(&fig.session, now))
        })
        .flatten()
        {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        // winit gives an undecorated window its caption back when it changes the window's flags
        // (maximize, restore, ...): take it off again before the frame is laid out (#1343).
        self.window_frame.run();
        // Pointer and key events sent over the control channel (`ui.input`), for the window
        // about to draw.
        if let Some(events) = with_app(|fig| trama_ui_egui::windows::take_input(fig, raw_input.viewport_id)) {
            raw_input.events.extend(events);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        services::parented(frame, || with_app(|fig| trama_ui_egui::windows::guard(fig, &ctx, |fig| fig.ui(ui))));
    }

    fn on_exit(&mut self) {
        // With the app out of reach (busy), its recovery copies stay for the next start.
        let copies = recovery::lock(&self.recovery).take();
        with_app(|fig| {
            services::shutdown(fig, services::config_dir().as_deref(), copies);
        });
        // Everything is kept: end before the windows' teardown, where AppKit's Touch Bar support
        // throws on the content view AccessKit restores (nodalia-libs#3, #781).
        #[cfg(target_os = "macos")]
        std::process::exit(0);
    }
}

/// `trama --mcp` answers the person's own agents over stdio, through the open window.
fn agent_pipe() -> bool {
    if !nodalia_assistant::live::wanted() {
        return false;
    }
    if let Err(e) = nodalia_assistant::live::stdio("trama", "Trama") {
        eprintln!("trama: {e}");
        std::process::exit(1);
    }
    true
}

fn main() -> eframe::Result {
    // Before anything is read or started: stdout carries only the protocol.
    if agent_pipe() {
        return Ok(());
    }
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!(
            "Trama {}{}",
            env!("CARGO_PKG_VERSION"),
            option_env!("TRAMA_BUILD_SHA").filter(|s| !s.is_empty()).map(|s| format!(" ({s})")).unwrap_or_default()
        );
        return Ok(());
    }
    let args = args::parse(&args);
    if let Some(flag) = args.unknown.first() {
        eprintln!(
            "Trama: unknown option {flag}\nUsage: trama [--control PORT] [--automation-read-root DIR]... [--automation-write-root DIR]... [FILE | trama://join?...]..."
        );
        std::process::exit(2);
    }
    let roots =
        match (args.read_roots.is_empty() && args.write_roots.is_empty(), trama_engine::file_access::Roots::new(&args.read_roots, &args.write_roots))
        {
            (true, _) => None,
            (false, Ok(r)) => Some(Arc::new(r)),
            (false, Err(e)) => {
                eprintln!("Trama: {e}");
                std::process::exit(2);
            }
        };
    let port = args.control.or_else(|| std::env::var("TRAMA_CONTROL_PORT").ok().and_then(|p| p.parse().ok()));
    // Registered before the event loop starts, so it catches the Finder event that launched the app
    // as well as later ones, and on Linux and Windows hands a launch that only names files to the
    // Trama already running (before any session or recovery state is touched). An automation run
    // (`--control`) and a `trama://join` link keep a window of their own.
    let opener = match nodalia_open::Config::new("dev.danielmiguelt.Trama")
        .hand_over(port.is_none() && args.join.is_none())
        .handle_quit(true)
        .start(std::env::args_os().skip(1))
    {
        nodalia_open::Launch::Forwarded => return Ok(()),
        nodalia_open::Launch::Run(opener) => opener,
    };
    let opener = std::rc::Rc::new(opener);
    // System fonts: index them in the background, then wake the UI (an idle window draws no frames)
    // to lay text out again with them.
    let ctx_slot: Arc<Mutex<Option<egui::Context>>> = Arc::new(Mutex::new(None));
    // Wakes the window (once it is there) from another thread.
    let wake = |slot: &Arc<Mutex<Option<egui::Context>>>| {
        let slot = slot.clone();
        move || {
            if let Some(c) = slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
                c.request_repaint();
            }
        }
    };
    let fonts_wake = wake(&ctx_slot);
    std::thread::spawn(move || {
        trama_text::scan_system_fonts();
        fonts_wake();
    });
    // The preferences first: they say what the banner looks like and hold the online files a
    // recovered document may be one of.
    let recovery = recovery::Shared::default();
    let svc = services::Desktop::load(recovery.clone());
    svc.follow_system_dark(wake(&ctx_slot));
    let svc_dark = trama_ui_egui::Services::system_dark(&svc);
    let first_run = svc.prefs.is_none() && args.join.is_none();
    let prefs = svc.prefs.clone().unwrap_or_default();
    // The interface language from the first frame on, and for the message when the window can't
    // open (no frame then).
    trama_ui_egui::i18n::set(&prefs.language, trama_ui_egui::Services::system_language(&svc).as_deref());
    let icon = services::app_icon();
    // The app id is the Wayland app_id and the X11 window class on Linux: the desktop entry's name
    // and StartupWMClass (FreeBSD's package matches the binary's name instead).
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Trama")
        .with_app_id("dev.danielmiguelt.Trama")
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([800.0, 500.0])
        .with_drag_and_drop(true);
    // Who draws the window frame is decided once, before the viewport is built, by the shared
    // nodalia-window crate (the rest of the Nodalia suite uses it too). On macOS the system frame is
    // kept with Trama's inset traffic lights; on Windows it is the system frame; on Linux the
    // decision follows the desktop: a Wayland compositor with server-side decorations (KDE, Sway,
    // Hyprland, COSMIC) or an X11 window manager keeps the native frame, while GNOME's Mutter —
    // which draws no server-side frame — leaves it to the app's own custom title bar. This replaces
    // the old bespoke xdg-decoration probe that always drew Trama's custom title bar on KDE.
    let title_bar = desktop_title_bar();
    viewport = window_chrome(viewport, title_bar);
    let custom_titlebar = title_bar == trama_ui_egui::TitleBar::Custom;
    viewport = viewport.with_icon(icon.window_icon());
    let mut options = eframe::NativeOptions { viewport, renderer: eframe::Renderer::Wgpu, ..Default::default() };
    let graphics = graphics::Plan::configure(&mut options.wgpu_options);
    // Counts the frames drawn, which tells a window that failed starting up from one that ran.
    let window = ctx_slot.clone();
    let launch_control = port.is_some();
    // Listens for the desktop's open requests until the window is gone.
    let listening = opener.clone();
    let result = eframe::run_native(
        "Trama",
        options,
        Box::new(|cc| {
            // Number fields and sliders follow the system's decimal mark.
            cc.egui_ctx.options_mut(|o| o.decimal_separator = nodalia_region::system().decimal);
            if let Err(e) = services::app_icon().install(&cc.egui_ctx) {
                log::warn!("the app icon was not shown in the system: {e}");
            }
            if let Some(state) = &cc.wgpu_render_state {
                graphics.opened(&state.adapter.get_info());
            }
            // An automation run gets its document at once, with no banner in its pictures.
            let banner = if launch_control { None } else { splash::banner(&cc.egui_ctx, &prefs, svc_dark) };
            // Off the window's thread, while the banner is up.
            let prepare = |_: &nodalia_splash::Progress| {
                // Spanish and French are checked with the dictionaries that ship with the app, put
                // beside the settings (a folder that cannot be written leaves English and the
                // installed dictionaries).
                if let Some(dir) = services::config_dir().map(|d| d.join("LanguagePacks"))
                    && let Err(e) = trama_engine::spell::install_bundled(&dir)
                {
                    log::warn!("bundled dictionaries: {e}");
                }
            };
            let load = move |ctx: &egui::Context, ()| {
                let mut session = Session::empty();
                // Live sessions: the network threads wake the window when something arrives.
                session.live.install(Box::new(trama_collab_net::NetLink::new(Arc::new(wake(&ctx_slot)))));
                // A file that won't open is said in the window too: it may have been double-clicked.
                let mut failed_open = None;
                for f in &args.files {
                    if let Err(e) = session.execute("file.open", &json!({"path": f})) {
                        log::error!("{f}: {e}");
                        let name = std::path::Path::new(f).file_name().map_or_else(|| f.into(), |n| n.to_string_lossy());
                        failed_open = Some(format!("{name}: {e}"));
                    }
                }
                let opened: Vec<u64> = session.docs.iter().map(|d| d.uid).collect();
                // Documents a crashed or killed run left unsaved come back; this run keeps its own copies.
                let recovery_root = services::config_dir().map(|d| d.join("Recovery"));
                session.prefs = prefs;
                let recovered = recovery_root.as_deref().map(|r| recovery::recover_all(r, &mut session)).unwrap_or_default();
                let mut copies = recovery_root.as_deref().and_then(recovery::Recovery::start);
                // Copies of online files stay until their files arrive from their servers.
                if let Some(r) = copies.as_mut() {
                    r.adopt(recovered.waiting);
                }
                *recovery::lock(&recovery) = copies;
                // Plugins installed from a server's plugin directory live with the user's settings.
                session.plugins.install_dir = services::config_dir().map(|d| d.join("Plugins"));
                // Invite links open this app (Windows registers per user at run time; installed builds by
                // default, never a build from source unless asked).
                session.live.links = trama_collab_net::links::system();
                session.invite_links_startup();
                if session.docs.is_empty() && opens_new_file(first_run, session.prefs.start_on_home, port.is_some()) {
                    let _ = session.execute("file.new", &json!({}));
                }
                let mut fig = FigApp::new(session, Box::new(svc));
                fig.set_startup_update_check(true);
                fig.enable_assistant();
                fig.automation_roots = roots;
                fig.ui.home = false;
                // Files named on the command line are the user's too: their missing fonts are listed.
                fig.ui.font_checks = opened;
                fig.note_recovered(recovered.copies);
                if let Some(message) = failed_open {
                    fig.show_error(message);
                }
                if let Some(link) = &args.join {
                    trama_ui_egui::live::open_invite(&mut fig, link);
                }
                let queue: Arc<Mutex<Vec<ControlRequest>>> = Arc::new(Mutex::new(Vec::new()));
                if let Some(p) = port {
                    control_server::start(p, graphics::port_wait(), queue.clone(), ctx_slot.clone(), fig.session.events.clone());
                }
                fig.ui.title_bar = title_bar;
                trama_ui_egui::windows::install(fig);
                with_app(|fig| fig.services.set_egui_context(ctx));
                // Linux: the menus go to the desktop's top bar when it has one (NDL).
                with_app(|fig| fig.install_global_menu(ctx));
                // winit's own Quit (⌘Q) ends the process through `terminate:` without ever asking the
                // app, so unsaved changes are lost with no warning (issue #857). This menu's Quit
                // sends the root window a close request instead, and the unsaved-changes question
                // asks just as it does for the close button. Failure keeps winit's menu: the app
                // runs, but ⌘Q ends it without asking.
                #[cfg(target_os = "macos")]
                if let Err(e) = nodalia_menu::mac::install_app_menu(ctx, "Trama") {
                    log::warn!("app menu: kept winit's Quit, which ends the app without asking: {e}");
                }
                App {
                    queue,
                    ctx_slot,
                    title: String::new(),
                    recovery,
                    // The custom title bar's undecorated window must stay borderless, or its caption
                    // and border offset the content and the pointer on some Windows systems (#1343).
                    window_frame: window_frame::WindowFrame::new(custom_titlebar),
                    open_requests: {
                        let ctx = ctx.clone();
                        opener.set_wake(move || ctx.request_repaint());
                        opener.inbox()
                    },
                }
            };
            Ok(Box::new(nodalia_splash::Boot::start(&cc.egui_ctx, banner, prepare, load)))
        }),
    );
    drop(listening);
    let frames = window.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().map_or(0, egui::Context::cumulative_frame_nr);
    // Start again on other graphics, or say why instead of quitting silently: release builds on
    // Windows have no console.
    graphics.finish(result, frames, launch_control)
}

/// With nothing to open, whether the window starts in a new file rather than on the home screen.
/// A first run (no settings kept yet) shows the home screen's tips and templates, and later runs
/// do too unless the preference asks for a new file. `--control` always gets one: its callers expect
/// a document to act on.
fn opens_new_file(first_run: bool, start_on_home: bool, control: bool) -> bool {
    !first_run && (!start_on_home || control)
}

/// The title bar Trama starts with, decided by the shared nodalia-window crate so every Craft app
/// agrees on who draws the frame per desktop. The override variable is `TRAMA_TITLEBAR`
/// (`app` / `system`). macOS keeps its inset traffic lights unchanged (nodalia-window returns the
/// desktop frame there); Windows keeps the system frame; on Linux the compositor/window manager
/// decides (KDE/Sway/Hyprland/COSMIC and X11 keep the native frame, GNOME gets the custom one).
fn desktop_title_bar() -> trama_ui_egui::TitleBar {
    let choice = nodalia_window::Choice::probe(nodalia_window::Prefix::new("TRAMA"));
    let forced_desktop = choice.overridden() == Some(false);
    title_bar_for(choice.into_frame(), forced_desktop)
}

/// Map nodalia-window's [`nodalia_window::Frame`] onto Trama's own [`trama_ui_egui::TitleBar`],
/// following the Nodalia Design Language: NDL's round window controls on Linux and the BSDs only,
/// each platform's own controls on macOS and Windows.
///
/// - macOS: the inset title bar with the system's traffic lights (`TitleBar::Inset`).
/// - Windows: Trama's custom title bar with Windows' own caption buttons (`TitleBar::Custom`).
/// - Linux and the BSDs: Trama draws the frame with NDL's controls (`TitleBar::Custom`), unless
///   `TRAMA_TITLEBAR=desktop` (or `system`) forced the desktop's own (`forced_desktop`).
fn title_bar_for(frame: nodalia_window::Frame, forced_desktop: bool) -> trama_ui_egui::TitleBar {
    use trama_ui_egui::TitleBar;
    match frame {
        nodalia_window::Frame::Desktop if cfg!(target_os = "macos") => TitleBar::Inset,
        nodalia_window::Frame::Desktop if cfg!(target_os = "windows") => TitleBar::Custom,
        nodalia_window::Frame::Desktop if forced_desktop => TitleBar::Native,
        nodalia_window::Frame::Desktop | nodalia_window::Frame::App(_) => TitleBar::Custom,
    }
}

fn window_chrome(viewport: egui::ViewportBuilder, title_bar: trama_ui_egui::TitleBar) -> egui::ViewportBuilder {
    use trama_ui_egui::TitleBar;
    match title_bar {
        TitleBar::Inset => viewport.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false),
        TitleBar::Native => viewport.with_decorations(true),
        TitleBar::Custom => viewport.with_decorations(false),
    }
}

#[cfg(test)]
mod title_bar_tests {
    use trama_ui_egui::TitleBar;

    /// nodalia-window's app frame (GNOME's Wayland session, or a `TRAMA_TITLEBAR=app` override)
    /// becomes Trama's custom title bar on every platform, and `window_chrome` then drops the
    /// decorations so Trama draws its own.
    #[test]
    fn the_app_frame_maps_to_the_custom_title_bar() {
        let layout = nodalia_window::Layout::default();
        let bar = super::title_bar_for(nodalia_window::Frame::App(layout), false);
        assert_eq!(bar, TitleBar::Custom);
        let viewport = super::window_chrome(egui::ViewportBuilder::default(), bar);
        assert_eq!(viewport.decorations, Some(false));
    }

    /// The desktop frame keeps macOS's inset traffic lights and Windows' own caption buttons; on
    /// Linux and the BSDs Trama draws NDL's controls unless the desktop's were asked for.
    #[test]
    fn the_desktop_frame_is_mapped_per_platform() {
        let bar = super::title_bar_for(nodalia_window::Frame::Desktop, false);
        let forced = super::title_bar_for(nodalia_window::Frame::Desktop, true);
        if cfg!(target_os = "macos") {
            assert_eq!((bar, forced), (TitleBar::Inset, TitleBar::Inset));
        } else if cfg!(target_os = "windows") {
            assert_eq!((bar, forced), (TitleBar::Custom, TitleBar::Custom));
        } else {
            assert_eq!(bar, TitleBar::Custom, "NDL's window controls by default");
            assert_eq!(forced, TitleBar::Native, "TRAMA_TITLEBAR=desktop keeps the desktop's frame");
            let viewport = super::window_chrome(egui::ViewportBuilder::default(), forced);
            assert_eq!(viewport.decorations, Some(true));
        }
    }

    /// macOS is untouched by this change: its inset title bar with the system traffic lights stays,
    /// and `window_chrome` still asks for the full-size content view rather than toggling the
    /// window decorations.
    #[test]
    #[cfg(target_os = "macos")]
    fn macos_keeps_its_inset_title_bar() {
        let bar = super::desktop_title_bar();
        assert_eq!(bar, TitleBar::Inset);
        let viewport = super::window_chrome(egui::ViewportBuilder::default(), bar);
        assert_eq!(viewport.fullsize_content_view, Some(true));
        assert_eq!(viewport.title_shown, Some(false));
    }
}

#[cfg(test)]
mod start_tests {
    use super::opens_new_file;

    #[test]
    fn the_home_preference_starts_on_home_except_for_control_callers() {
        assert!(!opens_new_file(false, true, false), "Home by default");
        assert!(opens_new_file(false, false, false), "a new file when the preference asks");
        assert!(opens_new_file(false, true, true), "--control still starts with a document");
        assert!(!opens_new_file(true, false, false), "a first run shows the home screen");
    }
}
