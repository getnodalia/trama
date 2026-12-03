//! Spell check (gap 11): the language a check uses, where the marks sit (in chars, past multi-byte
//! characters), the commands that read and correct them, and the saved dictionary. English is the
//! language every build checks (the crate's own word list), so nothing here needs a dictionary
//! installed. The checker's dictionary and ignored words are shared by the whole process, so each
//! test uses words of its own.

use serde_json::{Value, json};

use crate::spell;
use crate::textedit::begin;
use crate::{Prefs, Session};

fn text(s: &mut Session, chars: &str) -> trama_doc::NodeId {
    crate::params::id_of(&s.execute("text.create", &json!({"text": chars, "x": 0, "y": 0, "props": {"fontSize": 20}})).unwrap()["id"]).unwrap()
}

fn characters(s: &Session, id: trama_doc::NodeId) -> String {
    s.doc().unwrap().node(id).unwrap().kind.text().unwrap().characters.clone()
}

fn check(s: &mut Session, id: trama_doc::NodeId) -> Value {
    s.execute("text.spell.check", &json!({"id": id})).unwrap()
}

#[test]
fn the_language_is_the_chosen_one_else_the_interface_else_english() {
    assert_eq!(spell::language_tag("es", Some("fr")), "es");
    assert_eq!(spell::language_tag("auto", Some("pt-BR")), "pt-BR");
    assert_eq!(spell::language_tag("AUTO", None), "en");
    assert_eq!(spell::language_tag("", Some("system")), "en");
    assert_eq!(spell::language_tag("auto", Some("  ")), "en");
}

#[test]
fn marks_are_char_indices_past_multi_byte_characters() {
    // `→` takes three bytes but one char: the mark of `wrold` starts at char 6.
    let marks = spell::misspellings("→ the wrold is round", "en");
    assert_eq!(marks.len(), 1, "{marks:?}");
    assert_eq!((marks[0].start, marks[0].end, marks[0].word.as_str()), (6, 11, "wrold"));
    let two = spell::misspellings("wrold and wrold", "en");
    assert_eq!(two.iter().map(|m| (m.start, m.end)).collect::<Vec<_>>(), [(0, 5), (10, 15)]);
    assert!(spell::misspellings("", "en").is_empty());
    assert!(spell::misspellings("the world is round", "en").is_empty());
}

#[test]
fn a_language_without_a_dictionary_has_no_marks() {
    assert!(!spell::is_proofed("ja"));
    assert!(spell::misspellings("zorblax wrold", "ja").is_empty());
    assert!(spell::suggestions("wrold", "ja").is_empty());
    assert!(spell::is_proofed("en"));
    assert!(spell::is_proofed("en-GB"));
}

#[test]
fn very_long_text_is_not_checked_past_the_cap() {
    let long = format!("{}wrold", "a ".repeat(spell::MAX_CHARS));
    // The misspelling sits after the cap: no mark, and no cost.
    assert!(spell::misspellings(&long, "en").iter().all(|m| m.word != "wrold"));
}

#[test]
fn the_check_command_names_the_marks_and_suggests() {
    let mut s = Session::new();
    let id = text(&mut s, "the wrold is round");
    let r = check(&mut s, id);
    assert_eq!(r["checked"], true);
    assert_eq!(r["language"], "en");
    let marks = r["misspellings"].as_array().unwrap();
    assert_eq!(marks.len(), 1, "{r}");
    assert_eq!((marks[0]["start"].as_u64(), marks[0]["end"].as_u64(), marks[0]["word"].as_str()), (Some(4), Some(9), Some("wrold")));
    let sug: Vec<&str> = marks[0]["suggestions"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(sug.contains(&"world"), "{sug:?}");
    // Without `id`: the layer being edited, else the one selected.
    begin(&mut s, id, None, false).unwrap();
    assert_eq!(s.execute("text.spell.check", &json!({})).unwrap()["misspellings"].as_array().unwrap().len(), 1);
    // A language chosen for the call, one with no dictionary here.
    let r = s.execute("text.spell.check", &json!({"id": id, "language": "ja"})).unwrap();
    assert_eq!((r["checked"].clone(), r["misspellings"].as_array().unwrap().len()), (json!(false), 0));
    // Not a text layer, and nothing to name.
    let mut s = Session::new();
    assert!(s.execute("text.spell.check", &json!({})).is_err());
    assert!(s.execute("text.spell.check", &json!({"id": "nope"})).is_err());
}

#[test]
fn replacing_a_word_is_one_undo_step_and_leaves_the_caret_after_it() {
    let mut s = Session::new();
    let id = text(&mut s, "the wrold is round");
    begin(&mut s, id, Some(0), false).unwrap();
    s.execute("text.spell.replace", &json!({"start": 4, "end": 9, "word": "world"})).unwrap();
    assert_eq!(characters(&s, id), "the world is round");
    let te = s.ds().unwrap().text_edit.clone().unwrap();
    assert_eq!((te.caret, te.anchor), (9, 9));
    assert!(check(&mut s, id)["misspellings"].as_array().unwrap().is_empty());
    s.execute("text.edit.end", &json!({})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(characters(&s, id), "the wrold is round");
}

#[test]
fn replacing_refuses_what_is_not_a_stretch_of_the_edited_text() {
    let mut s = Session::new();
    let id = text(&mut s, "the wrold");
    // Not editing.
    assert!(s.execute("text.spell.replace", &json!({"start": 4, "end": 9, "word": "world"})).is_err());
    begin(&mut s, id, Some(0), false).unwrap();
    for (a, b) in [(4.0, 4.0), (5.0, 4.0), (0.0, 10.0), (-1.0, 3.0)] {
        assert!(s.execute("text.spell.replace", &json!({"start": a, "end": b, "word": "x"})).is_err(), "{a}..{b}");
    }
    assert!(s.execute("text.spell.replace", &json!({"start": 4, "end": 9})).is_err());
    assert_eq!(characters(&s, id), "the wrold");
}

#[test]
fn an_added_word_is_correct_everywhere_and_is_kept_in_the_preferences() {
    let mut s = Session::new();
    let id = text(&mut s, "a zorblaxx here");
    assert_eq!(check(&mut s, id)["misspellings"].as_array().unwrap().len(), 1);
    assert_eq!(s.execute("text.spell.addWord", &json!({"word": " zorblaxx "})).unwrap()["added"], true);
    assert_eq!(s.prefs.spell_words, ["zorblaxx"]);
    assert!(check(&mut s, id)["misspellings"].as_array().unwrap().is_empty());
    // Again: nothing changes.
    assert_eq!(s.execute("text.spell.addWord", &json!({"word": "zorblaxx"})).unwrap()["added"], false);
    assert_eq!(s.prefs.spell_words.len(), 1);
}

#[test]
fn an_ignored_word_is_not_kept() {
    let mut s = Session::new();
    let id = text(&mut s, "the quuxifyy runs");
    assert_eq!(check(&mut s, id)["misspellings"].as_array().unwrap().len(), 1);
    s.execute("text.spell.ignore", &json!({"word": "quuxifyy"})).unwrap();
    assert!(check(&mut s, id)["misspellings"].as_array().unwrap().is_empty());
    assert!(s.prefs.spell_words.is_empty());
}

#[test]
fn only_one_word_goes_into_the_dictionary() {
    let mut s = Session::new();
    let long = "a".repeat(spell::MAX_WORD_CHARS + 1);
    for bad in ["", "   ", "two words", "1234", "x\ny", "<b>", long.as_str()] {
        assert!(s.execute("text.spell.addWord", &json!({"word": bad})).is_err(), "{bad:?}");
        assert!(s.execute("text.spell.ignore", &json!({"word": bad})).is_err(), "{bad:?}");
    }
    assert!(s.prefs.spell_words.is_empty());
    for w in ["it's", "e-mail", "Ünïcode"] {
        assert!(spell::clean_word(w).is_some(), "{w}");
    }
}

#[test]
fn the_dictionary_holds_a_bounded_number_of_words() {
    let mut s = Session::new();
    s.prefs.spell_words =
        (0..spell::MAX_WORDS).map(|i| format!("w{}", "x".repeat(i % 5 + 1) + &i.to_string().replace(char::is_numeric, "q"))).collect();
    s.prefs.spell_words.dedup();
    let held = s.prefs.spell_words.len();
    s.prefs.spell_words.resize(spell::MAX_WORDS, "padding".into());
    let r = s.execute("text.spell.addWord", &json!({"word": "onemore"}));
    assert!(r.is_err(), "{held}");
}

#[test]
fn a_hand_edited_dictionary_never_costs_the_other_preferences() {
    let junk = json!({
        "nudge_big": 25.0,
        "spell_words": [1, null, "ok", "two words", "ok", "", "x".repeat(200), ["nested"], "fine-word"],
    });
    let p: Prefs = serde_json::from_value(junk).unwrap();
    assert_eq!(p.spell_words, ["ok", "fine-word"]);
    assert_eq!(p.nudge_big, 25.0);
    let not_a_list: Prefs = serde_json::from_value(json!({"spell_words": "nope"})).unwrap();
    assert!(not_a_list.spell_words.is_empty());
    let many: Prefs =
        serde_json::from_value(json!({"spell_words": (0..spell::MAX_WORDS + 50).map(|i| format!("w{}", "q".repeat(i + 1))).collect::<Vec<_>>()}))
            .unwrap();
    assert!(many.spell_words.len() <= spell::MAX_WORDS);
    // The defaults: on, in the interface language, nothing added; and a default dictionary isn't saved.
    let d = Prefs::default();
    assert!(d.spell_check && d.spell_language == "auto" && d.spell_words.is_empty());
    assert!(serde_json::to_value(&d).unwrap().get("spell_words").is_none());
}

#[test]
fn the_preferences_switch_spelling_and_its_language() {
    let mut s = Session::new();
    assert_eq!(s.execute("pref.spellCheck", &json!({})).unwrap()["on"], false);
    assert_eq!(s.execute("pref.spellCheck", &json!({"on": true})).unwrap()["on"], true);
    let r = s.execute("pref.spellLanguage", &json!({"language": "ja"})).unwrap();
    assert_eq!((r["language"].clone(), r["proofed"].clone()), (json!("ja"), json!(false)));
    let r = s.execute("pref.spellLanguage", &json!({})).unwrap();
    assert_eq!(r["language"], "ja");
    // A chosen language leads the check, whatever the interface says.
    let id = text(&mut s, "the wrold");
    assert_eq!(check(&mut s, id)["checked"], false);
    let r = s.execute("pref.spellLanguage", &json!({"language": "auto"})).unwrap();
    assert_eq!((r["language"].clone(), r["proofed"].clone()), (json!("auto"), json!(true)));
    assert_eq!(check(&mut s, id)["misspellings"].as_array().unwrap().len(), 1);
    for bad in ["", "en us", "../x", "a".repeat(40).as_str()] {
        assert!(s.execute("pref.spellLanguage", &json!({"language": bad})).is_err(), "{bad:?}");
    }
}

/// The folder the checker reads dictionaries from is shared by the whole process: the tests that
/// change it take turns.
static PACKS: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn bundled_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("trama-spell-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn spanish_and_french_are_checked_with_no_dictionary_installed() {
    let _turn = PACKS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = bundled_dir("packs");
    spell::install_bundled(&dir).unwrap();
    assert_eq!(spell::bundled_locales(), ["es", "fr"]);
    assert!(spell::is_proofed("es") && spell::is_proofed("es-MX") && spell::is_proofed("fr"));
    // `libbro` and `escuella` are the pack's own check words for Spanish.
    let marks = spell::misspellings("La casa tiene un libbro y una escuella.", "es");
    assert_eq!(marks.iter().map(|m| m.word.as_str()).collect::<Vec<_>>(), ["libbro", "escuella"], "{marks:?}");
    assert!(spell::misspellings("La niña canta una canción en la ciudad.", "es").is_empty());
    assert!(spell::suggestions("libbro", "es").iter().any(|w| w == "libro"));
    assert!(spell::misspellings("Le chat mange une pomme.", "fr").is_empty());
    assert_eq!(spell::misspellings("Le chat mangge une pomme.", "fr").len(), 1);
    // A word of one language is not a mark in another: Spanish text is not checked as English.
    assert!(spell::misspellings("canción niños", "en").iter().any(|m| m.word == "niños"));
    assert!(spell::misspellings("canción niños", "es").is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn installing_again_keeps_the_files_and_replaces_a_damaged_one() {
    let _turn = PACKS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = bundled_dir("again");
    spell::install_bundled(&dir).unwrap();
    let dic = dir.join("es/spelling.dic");
    let first = std::fs::metadata(&dic).unwrap().modified().unwrap();
    spell::install_bundled(&dir).unwrap();
    assert_eq!(std::fs::metadata(&dic).unwrap().modified().unwrap(), first, "an identical file is left alone");
    let whole = std::fs::read(&dic).unwrap();
    std::fs::write(&dic, b"damaged").unwrap();
    spell::install_bundled(&dir).unwrap();
    assert_eq!(std::fs::read(&dic).unwrap(), whole);
    assert!(dir.join("es/LICENCES/MPL-2.0.txt").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_in_the_folder_is_never_written_through() {
    let _turn = PACKS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = bundled_dir("link");
    std::fs::create_dir_all(dir.join("es")).unwrap();
    let target = dir.join("elsewhere.txt");
    std::fs::write(&target, b"mine").unwrap();
    std::os::unix::fs::symlink(&target, dir.join("es/pack.toml")).unwrap();
    assert!(spell::install_bundled(&dir).is_err());
    assert_eq!(std::fs::read(&target).unwrap(), b"mine");
    // The other pack was still put in place.
    assert!(dir.join("fr/spelling.dic").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}
