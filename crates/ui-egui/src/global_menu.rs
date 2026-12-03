//! The Linux desktop's global menu (NDL): Trama's menus exported to the desktop's top bar through
//! `nodalia-global-menu`, so a top bar that shows the focused app's menus (Nodalix's)
//! shows Trama's, and the main menu in the window keeps only the app's own entries while it does.
//!
//! The menus are the catalog's ([`trama_engine::catalog::MENU`]) under the same top menus as the
//! window's main menu. A chosen item runs as a click in that menu does ([`crate::menus::invoke`]).
//! Items the window draws by hand (Open recent, the installed plugins) stay in the window's menu
//! and the Actions palette.
//!
//! Only a registrar that pairs a menu with its window by process (Nodalix's) shows it. With any
//! other registrar, none, or one that goes away, the menus stay in (or come back to) the window.

use std::sync::atomic::{AtomicBool, Ordering};

use trama_engine::catalog::{MENU, SEP};

use crate::FigApp;
use crate::i18n::tr;

/// Set while the desktop's top bar shows Trama's menus.
static SHOWN: AtomicBool = AtomicBool::new(false);

/// The desktop shows Trama's menus in its own bar.
pub fn shown() -> bool {
    SHOWN.load(Ordering::Relaxed)
}

/// One entry of the exported menus: the id it runs, its label, its menu path (top menu first),
/// whether it can run now and whether its setting is on.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub label: String,
    pub path: Vec<String>,
    pub enabled: bool,
    pub checked: Option<bool>,
}

/// The menus as the desktop shows them, in the window's menu order.
pub fn items(app: &FigApp) -> Vec<Item> {
    let mut out = Vec::new();
    for m in MENU.iter() {
        if m.label == SEP || m.id.is_empty() || m.id == "file.openRecent" {
            continue;
        }
        let mut parts = m.menu.split('/');
        let Some(top) = parts.next() else { continue };
        // The window's bar has no Tools menu: tools live in the toolbar.
        if !crate::menus::TOP_MENUS.contains(&top) {
            continue;
        }
        let rest: Vec<&str> = parts.collect();
        if rest.first().is_some_and(|sub| crate::menus::hidden_submenu(top, sub)) {
            continue;
        }
        let path = std::iter::once(top).chain(rest).map(|s| tr(s).to_string()).collect();
        out.push(Item {
            id: m.id.to_string(),
            label: crate::i18n::menu_item(m.id, m.label).into_owned(),
            path,
            enabled: crate::menus::available(m.id) && m.id != "window.new",
            checked: trama_engine::cmd::view::checked(&app.session, m.id),
        });
    }
    out
}

/// Runs an item the desktop's menu sent, as the window's menu runs it.
pub fn run(app: &mut FigApp, id: &str) {
    if MENU.iter().any(|m| m.id == id) && crate::menus::available(id) {
        crate::menus::invoke(app, id);
    }
}

#[cfg(target_os = "linux")]
pub use dbus::{GlobalMenu, install};

/// The exporter's side: the menus go to the desktop through `nodalia-global-menu`, the exporter
/// every Nodalia app shares.
#[cfg(target_os = "linux")]
mod dbus {
    use super::{Item, SHOWN, tr};
    use nodalia_global_menu::{Action, Entry, GlobalMenu as Exporter, Menu};
    use std::sync::atomic::Ordering;

    /// The exporter's menus for `items`: the top menus in the window bar's order, and a submenu
    /// where its first item is. A menu not in the bar is left out.
    pub(super) fn menus(items: &[Item]) -> Vec<Menu> {
        fn level(items: &[&Item], depth: usize) -> Vec<Entry> {
            let mut entries = Vec::new();
            let mut subs: Vec<&str> = Vec::new();
            for it in items {
                match it.path.get(depth).map(String::as_str) {
                    Some(sub) => {
                        if subs.contains(&sub) {
                            continue;
                        }
                        subs.push(sub);
                        let inner: Vec<&Item> = items.iter().copied().filter(|x| x.path.get(depth).map(String::as_str) == Some(sub)).collect();
                        entries.push(Entry::Submenu(Menu::new(sub.to_string(), level(&inner, depth.saturating_add(1)))));
                    }
                    None => {
                        let mut action = Action::new(it.id.clone(), it.label.clone()).enabled(it.enabled);
                        if let Some(on) = it.checked {
                            action = action.checked(on);
                        }
                        entries.push(Entry::Action(action));
                    }
                }
            }
            entries
        }
        crate::menus::TOP_MENUS
            .iter()
            .filter_map(|top| {
                let top = tr(top);
                let mine: Vec<&Item> = items.iter().filter(|i| i.path.first().map(String::as_str) == Some(top)).collect();
                (!mine.is_empty()).then(|| Menu::new(top.to_string(), level(&mine, 1)))
            })
            .collect()
    }

    /// What the app keeps of the global menu.
    pub struct GlobalMenu {
        exporter: Exporter,
    }

    impl GlobalMenu {
        /// The ids of the items chosen in the top bar since the last call, to run with
        /// [`super::run`]. Also keeps [`super::shown`] current.
        pub fn take(&self) -> Vec<String> {
            SHOWN.store(self.exporter.shown(), Ordering::Relaxed);
            self.exporter.take()
        }

        /// Takes `items` to the desktop when they changed since last time.
        pub fn update(&mut self, items: &[Item]) {
            self.exporter.update(&menus(items));
        }
    }

    /// Exports the menus and registers them with the desktop's registrar, now and whenever a
    /// registrar appears. `None` (the menus stay in the window) without a session bus.
    pub fn install(ctx: &egui::Context, items: &[Item]) -> Option<GlobalMenu> {
        let wake = ctx.clone();
        let exporter = Exporter::start(&menus(items), move || wake.request_repaint())?;
        SHOWN.store(exporter.shown(), Ordering::Relaxed);
        Some(GlobalMenu { exporter })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn item(id: &str, label: &str, path: &[&str], enabled: bool) -> Item {
            Item { id: id.into(), label: label.into(), path: path.iter().map(|s| s.to_string()).collect(), enabled, checked: Some(false) }
        }

        fn items() -> Vec<Item> {
            vec![
                item("edit.undo", "Undo", &["Edit"], true),
                item("file.new_doc", "New_Doc", &["File"], true),
                item("file.export.png", "PNG", &["File", "Export"], true),
                item("file.export.gif", "GIF", &["File", "Export"], false),
                item("file.save", "Save", &["File"], true),
                item("nowhere", "Lost", &["Nowhere"], true),
            ]
        }

        #[test]
        fn menus_follow_the_window_bar() {
            let m = menus(&items());
            // File comes before Edit, as in the bar; a menu not in the bar is left out.
            assert_eq!(m.iter().map(|m| m.title.as_str()).collect::<Vec<_>>(), vec!["File", "Edit"]);
            // The submenu sits where its first item was; checks are shown.
            let file = &m[0].entries;
            assert_eq!(file.len(), 3);
            assert_eq!(file[0], Entry::Action(Action::new("file.new_doc", "New_Doc").enabled(true).checked(false)));
            let Entry::Submenu(export) = &file[1] else { panic!("Export is a submenu") };
            assert_eq!(export.title, "Export");
            assert_eq!(export.entries.len(), 2);
            assert_eq!(export.entries[1], Entry::Action(Action::new("file.export.gif", "GIF").enabled(false).checked(false)));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_menu_item_is_exported_under_a_window_menu() {
        let app = crate::FigApp::new(trama_engine::Session::empty(), Box::new(crate::NoServices));
        let items = super::items(&app);
        let tops: Vec<&str> = crate::menus::TOP_MENUS.iter().map(|t| crate::i18n::tr(t)).collect();
        assert!(items.iter().any(|i| i.id == "file.save"));
        assert!(items.iter().all(|i| i.path.first().is_some_and(|t| tops.contains(&t.as_str()))), "every item sits under a top menu of the window");
        // Light and dark are chosen in Preferences only.
        assert!(!items.iter().any(|i| i.id.starts_with("view.theme")));
    }
}
