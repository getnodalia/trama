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
use std::sync::Mutex;

use nodalia_proof::{self as proof, IssueKind, ProofLang};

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
