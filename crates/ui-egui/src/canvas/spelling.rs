//! Spell check while a text layer is edited (gap 11): the red squiggle under each misspelled word,
//! and what a right-click on one offers (suggestions, Add to dictionary, Ignore), shown at the top of
//! the canvas context menu. The words come from [`trama_engine::spell`]; every correction goes
//! through the `text.spell.*` commands.

use std::sync::{Arc, Mutex};

use egui::{Painter, Pos2, Shape, Stroke};
use trama_doc::NodeId;
use trama_engine::spell::{self, Misspelling};

use super::outline::TextOnScreen;
use crate::FigApp;
use crate::theme::Tokens;

/// A word right-clicked in the text being edited: its chars, and what to offer instead.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SpellMenu {
    pub start: usize,
    pub end: usize,
    pub word: String,
    pub suggestions: Vec<String>,
}

/// The marks of one text, kept while the text, the language and the dictionary stay as they are:
/// the check runs once per edit, not once per frame.
#[derive(Clone)]
struct Cached {
    node: NodeId,
    text_hash: u64,
    tag: String,
    generation: u64,
    marks: Arc<Vec<Misspelling>>,
}

static CACHE: Mutex<Option<Cached>> = Mutex::new(None);

/// The language words are spelled in now: the preference, else the interface language.
pub(crate) fn language(app: &FigApp) -> String {
    let prefs = &app.session.prefs;
    spell::language_tag(&prefs.spell_language, crate::i18n::current().map(|l| l.code)).to_string()
}

/// The misspelled words of text layer `id` (none when spelling is off or the text is not text).
fn marks(app: &FigApp, doc: &trama_doc::Document, id: NodeId) -> Arc<Vec<Misspelling>> {
    use std::hash::{Hash, Hasher};
    let none = Arc::new(Vec::new());
    if !app.session.prefs.spell_check {
        return none;
    }
    let Some(text) = doc.node(id).and_then(|n| n.kind.text()).map(|t| t.characters.as_str()) else { return none };
    spell::sync_words(&app.session.prefs.spell_words);
    let tag = language(app);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    let (text_hash, generation) = (h.finish(), spell::generation());
    let mut cache = CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(c) = cache.as_ref().filter(|c| c.node == id && c.text_hash == text_hash && c.tag == tag && c.generation == generation) {
        return c.marks.clone();
    }
    let marks = Arc::new(spell::misspellings(text, &tag));
    *cache = Some(Cached { node: id, text_hash, tag, generation, marks: marks.clone() });
    marks
}

/// Underlines the misspelled words of the text being edited. The word the caret ends is left alone
/// while it is typed: it gets its mark once the caret moves on.
pub(super) fn underline(app: &FigApp, painter: &Painter, t: &Tokens, doc: &trama_doc::Document, text: &TextOnScreen, te: &trama_engine::TextEdit) {
    if te.preedit.is_some() {
        return;
    }
    let typing = te.caret == te.anchor;
    for m in marks(app, doc, te.id).iter().filter(|m| !(typing && m.end == te.caret)) {
        for q in text.selection(app, m.start, m.end) {
            squiggle(painter, q, t.danger);
        }
    }
}

/// A wave along the bottom edge of the quad `q` (top-left, top-right, bottom-right, bottom-left on
/// screen), just under the text.
fn squiggle(painter: &Painter, q: [Pos2; 4], colour: egui::Color32) {
    const STEP: f32 = 3.0;
    const AMPLITUDE: f32 = 1.5;
    let (from, to) = (q[3], q[2]);
    let along = to - from;
    let length = along.length();
    // A text too small to read, or a quad with no width, takes no mark.
    if !length.is_finite() || length < STEP || (q[3] - q[0]).length() < 5.0 {
        return;
    }
    let dir = along / length;
    let down = (q[3] - q[0]).normalized();
    let steps = (length / STEP).floor() as usize;
    let mut points: Vec<Pos2> = (0..=steps).map(|i| from + dir * (i as f32 * STEP) + down * if i % 2 == 0 { 0.5 } else { 0.5 + AMPLITUDE }).collect();
    points.push(to + down * 0.5);
    painter.add(Shape::line(points, Stroke::new(1.0, colour)));
}

/// What a right-click at screen `pos` offers: the misspelled word under it in the text being edited
/// (`None`: no text is edited, spelling is off, or the pointer is not on a misspelled word).
pub(crate) fn menu_at(app: &FigApp, pos: Pos2) -> Option<SpellMenu> {
    let ds = app.session.ds().ok()?;
    let te = ds.text_edit.as_ref()?;
    let doc = ds.doc.clone();
    let node = doc.node(te.id)?;
    let p = app.to_page(pos);
    // On the layer's own box: a click beside it reaches the layers behind.
    if !doc.world_bounds(te.id).is_some_and(|b| b.contains(p)) || node.kind.text().is_none() {
        return None;
    }
    let index = app.session.text_index_at(te.id, p).ok()?;
    let marks = marks(app, &doc, te.id);
    // A point between two words takes the mark whose start or end it touches, not both.
    let m = spell::at(&marks, index)?;
    let tag = language(app);
    Some(SpellMenu { start: m.start, end: m.end, word: m.word.clone(), suggestions: spell::suggestions(&m.word, &tag) })
}
