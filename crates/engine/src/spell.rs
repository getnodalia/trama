//! Spell check for text layers (gap 11): which words of a text are misspelled, what to suggest, and
//! the words the person added to the dictionary.
//!
//! The words come from `nodalia-proof`, the proofing crate the Nodalia apps share: English checks
//! against its own word list (and the SCOWL dictionaries when the build embeds them), and the other
//! languages against a Hunspell dictionary installed on the computer. A language with no dictionary
//! has no marks at all, so a word is never flagged against another language's dictionary.
//!
//! Positions are char indices, like the rest of text editing (`TextEdit::caret`).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use nodalia_proof::{self as proof, IssueKind, ProofLang};

/// The dictionaries that ship inside the app: Hunspell dictionaries of languages whose licence lets
/// them be embedded (Foundation's language-data manifest says which), as the unmodified Language
/// packs Foundation publishes. Each row is a locale and its files, relative to the pack's folder.
type PackFiles = &'static [(&'static str, &'static [u8])];

const BUNDLED: &[(&str, PackFiles)] = &[
    (
        "es",
        &[
            ("pack.toml", include_bytes!("../assets/language-packs/es/pack.toml")),
            ("spelling.aff", include_bytes!("../assets/language-packs/es/spelling.aff")),
            ("spelling.dic", include_bytes!("../assets/language-packs/es/spelling.dic")),
            ("LICENCES/LICENSE.md", include_bytes!("../assets/language-packs/es/LICENCES/LICENSE.md")),
            ("LICENCES/MIT.txt", include_bytes!("../assets/language-packs/es/LICENCES/MIT.txt")),
            ("LICENCES/MPL-2.0.txt", include_bytes!("../assets/language-packs/es/LICENCES/MPL-2.0.txt")),
            ("LICENCES/README_hunspell_es.txt", include_bytes!("../assets/language-packs/es/LICENCES/README_hunspell_es.txt")),
        ],
    ),
    (
        "fr",
        &[
            ("pack.toml", include_bytes!("../assets/language-packs/fr/pack.toml")),
            ("spelling.aff", include_bytes!("../assets/language-packs/fr/spelling.aff")),
            ("spelling.dic", include_bytes!("../assets/language-packs/fr/spelling.dic")),
            ("LICENCES/MIT.txt", include_bytes!("../assets/language-packs/fr/LICENCES/MIT.txt")),
            ("LICENCES/MPL-2.0.txt", include_bytes!("../assets/language-packs/fr/LICENCES/MPL-2.0.txt")),
            ("LICENCES/README_dict_fr.txt", include_bytes!("../assets/language-packs/fr/LICENCES/README_dict_fr.txt")),
        ],
    ),
];

/// The locales whose dictionary ships with the app.
pub fn bundled_locales() -> Vec<&'static str> {
    BUNDLED.iter().map(|(locale, _)| *locale).collect()
}

/// Puts the dictionaries that ship with the app in `dir` (a folder of the app's own, such as its
/// settings folder) and makes the checker read them, so Spanish and French are checked with no
/// dictionary installed on the computer. A file that is already there with the same bytes is left
/// alone, so this costs a read of each file on a later start. Nothing is written through a symbolic
/// link. The first problem is returned after every other pack was tried.
// The folder is the app's own (the desktop app names it, never a command), so automation roots
// don't apply to it, as for installed plugins. The browser has no files to write.
#[allow(clippy::disallowed_methods)]
pub fn install_bundled(dir: &Path) -> std::io::Result<()> {
    let mut first_error = None;
    for (locale, files) in BUNDLED {
        if let Err(e) = write_pack(&dir.join(locale), files) {
            first_error.get_or_insert(e);
        }
    }
    proof::packs::set_packs_dir(Some(dir.to_path_buf()));
    first_error.map_or(Ok(()), Err)
}

#[allow(clippy::disallowed_methods)]
fn write_pack(folder: &Path, files: PackFiles) -> std::io::Result<()> {
    for (name, bytes) in files {
        let path: PathBuf = folder.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(std::io::Error::other(format!("{} is a symbolic link", path.display())));
            }
            Ok(meta) if meta.is_file() && meta.len() == bytes.len() as u64 && std::fs::read(&path).is_ok_and(|have| have == *bytes) => continue,
            _ => {}
        }
        // Written next to the file and renamed, so a start that is cut short leaves no half file.
        let part = path.with_extension("part");
        std::fs::write(&part, bytes)?;
        std::fs::rename(&part, &path)?;
    }
    Ok(())
}

/// Text longer than this many chars is not checked: the marks would cost more than they help.
pub const MAX_CHARS: usize = 20_000;

/// Most words the dictionary keeps (`pref.spell_words`), and the longest one.
pub const MAX_WORDS: usize = 2000;
pub const MAX_WORD_CHARS: usize = 64;

/// Most suggestions a mark offers.
pub const MAX_SUGGESTIONS: usize = 5;

/// A word the check flagged: chars `start..end` of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Misspelling {
    pub start: usize,
    pub end: usize,
    pub word: String,
}

/// The language to check in: `spell_language` unless it is `auto`; then the interface language
/// when the caller knows it (`interface`: "es", "pt-BR"…); else English.
pub fn language_tag<'a>(spell_language: &'a str, interface: Option<&'a str>) -> &'a str {
    let chosen = spell_language.trim();
    if !chosen.is_empty() && !chosen.eq_ignore_ascii_case("auto") {
        return chosen;
    }
    interface.map(str::trim).filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case("system")).unwrap_or("en")
}

/// Whether text in `tag` can be checked here: a dictionary for it is available.
pub fn is_proofed(tag: &str) -> bool {
    ProofLang::from_tag(Some(tag)).is_proofed()
}

/// A word of the dictionary as it is kept: trimmed, one word, not too long. `None`: not a word.
pub fn clean_word(word: &str) -> Option<String> {
    let w = word.trim();
    let ok = !w.is_empty()
        && w.chars().count() <= MAX_WORD_CHARS
        && w.chars().any(char::is_alphabetic)
        && w.chars().all(|c| c.is_alphanumeric() || matches!(c, '\'' | '’' | '-'));
    ok.then(|| w.to_string())
}

/// Makes the checker know the dictionary's `words` (the checker keeps its words for the whole run,
/// so this only adds the ones it has not seen: a hash of the list says when it changed).
pub fn sync_words(words: &[String]) {
    static SYNCED: Mutex<Option<u64>> = Mutex::new(None);
    let mut h = DefaultHasher::new();
    words.hash(&mut h);
    let key = h.finish();
    let mut synced = SYNCED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if *synced == Some(key) {
        return;
    }
    for w in words.iter().take(MAX_WORDS) {
        proof::add_word(w);
    }
    *synced = Some(key);
}

/// Forgets a word until the app closes: nothing flags it ("Ignore").
pub fn ignore(word: &str) {
    proof::ignore_word(word);
}

/// Counts what the checker was told since the app started: it changes when words were added or
/// ignored, so a caller that keeps the marks of a text knows when they are out of date.
pub fn generation() -> u64 {
    proof::dictionary_generation()
}

/// The misspelled words of `text` in language `tag` (none when it has no dictionary, or the text
/// is longer than [`MAX_CHARS`]), in order.
pub fn misspellings(text: &str, tag: &str) -> Vec<Misspelling> {
    let lang = ProofLang::from_tag(Some(tag));
    if !lang.is_proofed() || text.is_empty() {
        return Vec::new();
    }
    // The check reads bytes: the char of each byte offset is found once, walking the text in step.
    let (text, total) = match text.char_indices().nth(MAX_CHARS) {
        Some((end, _)) => (text.get(..end).unwrap_or(text), MAX_CHARS),
        None => (text, text.chars().count()),
    };
    let mut issues: Vec<_> = proof::check_spelling_in(text, lang).into_iter().filter(|i| i.kind == IssueKind::Spelling).collect();
    issues.sort_by_key(|i| i.start);
    // The char starting at each byte offset: one pass, then a search per mark.
    let starts: Vec<usize> = text.char_indices().map(|(b, _)| b).collect();
    let mut out = Vec::with_capacity(issues.len());
    for i in issues {
        let (Ok(start), Some(word)) = (starts.binary_search(&i.start), text.get(i.start..i.end)) else { continue };
        let end = (start + word.chars().count()).min(total);
        if start < end {
            out.push(Misspelling { start, end, word: word.to_string() });
        }
    }
    out
}

/// What to offer for the misspelled `word` in language `tag`, best first.
pub fn suggestions(word: &str, tag: &str) -> Vec<String> {
    let lang = ProofLang::from_tag(Some(tag));
    if !lang.is_proofed() {
        return Vec::new();
    }
    proof::suggest_in(word, MAX_SUGGESTIONS, lang)
}

/// The mark covering char `index` (the caret inside a word or touching its end), if any.
pub fn at(marks: &[Misspelling], index: usize) -> Option<&Misspelling> {
    marks.iter().find(|m| m.start <= index && index <= m.end)
}
