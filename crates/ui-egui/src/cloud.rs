// SPDX-License-Identifier: MIT OR Apache-2.0
//! Use the same native bytes and file commands as the pathless host.
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use nodalia_cloud_ui::copies;
use serde_json::json;

use crate::{FigApp, i18n};

fn lang() -> &'static str {
    i18n::current().map_or("en", |l| l.code)
}

pub(crate) fn import(app: &mut FigApp, name: &str, data: &[u8]) -> Result<(), String> {
    let params = json!({"name": name, "data": STANDARD.encode(data)});
    app.run_user("file.open", params).map(|_| ()).ok_or_else(|| i18n::tr("Open").to_string())
}

pub(crate) fn export(app: &mut FigApp) -> Result<Vec<u8>, String> {
    let result = app.run("file.saveAs", json!({"data": true})).ok_or_else(|| i18n::tr("Save as").to_string())?;
    let encoded = result["data"].as_str().ok_or_else(|| i18n::tr("Save as").to_string())?;
    STANDARD.decode(encoded).map_err(|e| e.to_string())
}

pub(crate) fn picker(app: &mut FigApp, ui: &mut egui::Ui) -> bool {
    if copies::open_document(ui, "trama", lang(), "trama", |name, data, remote| {
        import(app, name, data)?;
        if let (Some(remote), Some(doc)) = (remote, app.session.docs.get(app.session.active)) {
            app.cloud_saves.bind(doc.uid, remote);
        }
        Ok(())
    }) {
        return true;
    }
    if !app.session.docs.is_empty() {
        copies::save_copy(ui, "trama", lang(), "trama", |_| export(app));
    }
    false
}

fn target(app: &FigApp) -> Option<(u64, u64)> {
    let doc = app.session.docs.get(trama_engine::branches::file_tab(&app.session))?;
    (doc.path.is_none() && app.cloud_saves.is_bound(doc.uid)).then_some((doc.uid, doc.revision))
}

pub(crate) fn save(app: &mut FigApp) -> bool {
    let Some((id, revision)) = target(app) else { return false };
    let Some(ctx) = app.ui_context.clone() else { return false };
    if let Ok(bytes) = export(app) {
        app.cloud_saves.save(&ctx, "trama", id, revision, bytes);
    }
    true
}

pub(crate) fn poll(app: &mut FigApp, ctx: &egui::Context) {
    app.cloud_saves.retain(|id| app.session.docs.iter().any(|d| d.uid == id && d.path.is_none()));
    let Some((id, revision)) = target(app) else { return };
    if let Some((saved, message)) = app.cloud_saves.poll(ctx, "trama", id, lang()) {
        if saved == Some(revision) {
            app.run("file.markSaved", json!({}));
        }
        app.toast(message);
    }
}
