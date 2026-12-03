//! Documents the file manager asks the running Trama to open, and the macOS quit event (#289).
//!
//! Finder double-clicks, Open With, drops on the Dock icon and `open -a Trama file.trama` reach
//! macOS apps as a `kAEOpenDocuments` Apple event instead of arguments, and on Linux and Windows a
//! second launch that only names files should open them in the window already running instead of
//! starting another. Both arrive through `nodalia-open` (nodalia-design), the one mechanism every
//! Nodalia app shares; its Objective-C interop is isolated in that crate, so this workspace keeps
//! `unsafe` forbidden.

use std::path::PathBuf;

use nodalia_open::{Inbox, Request};
use serde_json::json;
use trama_ui_egui::FigApp;

/// Open the documents and act on the quit requests that arrived since the last frame.
pub fn poll(inbox: &Inbox, fig: &mut FigApp, ctx: &egui::Context) {
    for e in inbox.drain() {
        match e {
            Request::Open(paths) => open_documents(fig, paths),
            Request::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }
}

/// Open `paths` as File › Open does; a file that fails shows its error and the others still open.
pub fn open_documents(fig: &mut FigApp, paths: Vec<PathBuf>) {
    for p in paths {
        if fig.run_user("file.open", json!({"path": p.to_string_lossy()})).is_some() {
            fig.ui.home = false;
        }
    }
}
