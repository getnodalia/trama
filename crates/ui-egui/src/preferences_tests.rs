//! The Preferences window: its pages and search, a size that doesn't change between pages, and
//! settings that reach the session through their commands.

use egui::accesskit::Role;
use serde_json::json;
use trama_engine::Session;

use crate::layers_drag_tests::Ui;
use crate::live_tests::{flat, has_text};
use crate::panel_width_tests::control;
use crate::preferences::{self, Page};

fn click(u: &mut Ui, at: egui::Pos2) {
    let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    u.frame(vec![egui::Event::PointerMoved(at)]);
    u.frame(vec![press(true)]);
    u.frame(vec![press(false)]);
    u.frame(vec![]);
}

fn window(page: &str) -> Ui {
    let mut u = Ui::new(Session::new());
    preferences::open(&mut u.app, Some(page));
    u.frame(vec![]);
    u.frame(vec![]);
    u
}

/// Where the window's close button is: it moves when the window's size does.
fn close_at(u: &mut Ui) -> egui::Pos2 {
    control(u, Role::Button, "Close").expect("a close button")
}

#[test]
fn every_page_keeps_the_window_where_it_is_and_changes_nothing_by_showing() {
    let mut u = window("general");
    let before = u.app.session.prefs.clone();
    let at = close_at(&mut u);
    for page in Page::ALL {
        assert_eq!(Page::parse(page.id()), Some(page));
        preferences::open(&mut u.app, Some(page.id()));
        for _ in 0..3 {
            u.frame(vec![]);
        }
        assert_eq!(close_at(&mut u), at, "{page:?} resized the window");
        assert!(u.app.ui.last_error.is_none(), "{page:?}");
    }
    assert_eq!(u.app.session.prefs, before);
}

#[test]
fn the_sidebar_picks_the_page_and_a_named_one_opens() {
    let mut u = window("general");
    let at = control(&mut u, Role::Tab, "Files").expect("a Files row");
    click(&mut u, at);
    assert_eq!(u.app.ui.preferences_view.page, Page::Files);
    u.app.run("app.preferences", json!({"page": "spelling"}));
    u.frame(vec![]);
    assert_eq!(u.app.ui.preferences_view.page, Page::Spelling);
    // A page nobody knows leaves the one showing.
    u.app.run("app.preferences", json!({"page": "nowhere"}));
    u.frame(vec![]);
    assert!(u.app.ui.preferences && u.app.ui.preferences_view.page == Page::Spelling);
}

#[test]
fn the_search_looks_through_every_page() {
    let mut u = window("general");
    u.app.ui.preferences_view.query = "NUDGE".into();
    u.frame(vec![]);
    let shapes = flat(&u.frame_output(vec![]).shapes);
    // A section's name brings every row under it.
    assert!(has_text(&shapes, "Arrow keys") && has_text(&shapes, "With Shift") && !has_text(&shapes, "Start on the Home screen"));
    u.app.ui.preferences_view.query = "no such setting".into();
    u.frame(vec![]);
    let shapes = flat(&u.frame_output(vec![]).shapes);
    assert!(has_text(&shapes, "No setting matches the search."));
}

#[test]
fn a_view_switch_changes_the_open_file_and_the_ones_after_it() {
    let mut u = window("canvas");
    let on = u.app.session.ds().unwrap().view.rulers;
    let at = control(&mut u, Role::CheckBox, "Rulers").expect("a Rulers switch");
    click(&mut u, at);
    assert_eq!(u.app.session.ds().unwrap().view.rulers, !on);
    assert_eq!(u.app.session.prefs.view.get("view.rulers"), Some(&!on));
}

#[test]
fn clearing_the_recent_files_empties_only_the_list() {
    let mut u = window("files");
    u.app.session.prefs.recent_files = vec!["/tmp/a.trama".into(), "/tmp/b.trama".into()];
    preferences::open(&mut u.app, Some("files"));
    u.app.ui.preferences_view.query = "Clear recent".into();
    u.frame(vec![]);
    let at = control(&mut u, Role::Button, "Clear").expect("a Clear button");
    click(&mut u, at);
    assert!(u.app.session.prefs.recent_files.is_empty());
}

#[test]
fn a_word_leaves_the_dictionary() {
    let mut u = window("spelling");
    u.app.run("text.spell.addWord", json!({"word": "Nodalia"}));
    u.frame(vec![]);
    let at = control(&mut u, Role::Button, "Remove").expect("a Remove button");
    click(&mut u, at);
    assert!(u.app.session.prefs.spell_words.is_empty());
}

#[test]
fn how_long_the_banner_stays_shows_only_while_there_is_a_banner() {
    let mut u = window("general");
    let at = control(&mut u, Role::ComboBox, "Keep the banner on screen").expect("the minimum time");
    click(&mut u, at);
    let at = control(&mut u, Role::MenuItemCheckBox, "At least 3 s").expect("3 seconds");
    click(&mut u, at);
    assert_eq!(u.app.session.prefs.loading_banner_stay, 3);
    u.app.run("pref.loadingBanner", json!({"on": false}));
    u.frame(vec![]);
    assert!(control(&mut u, Role::ComboBox, "Keep the banner on screen").is_none());
}
