//! A Penpot file's shared library: its colours and typographies as Trama styles, the links layers
//! have to them (`fillColorRefId`, `strokeColorRefId`, `typographyRefId`), and both on the way out.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};
use trama_doc::color::{Color, Paint, PaintKind};
use trama_doc::{Document, LetterSpacing, LineHeight, Node, NodeKind, Style, StyleKind, TextStyle};

use super::{MAX_DEPTH, list, string, uuid};

const COLOR: &str = "penpot:color:";
const TEXT: &str = "penpot:text:";
/// Styles made from a file's compound tokens: its token source already carries them.
pub(super) const TOKEN_STYLE: &str = "penpot:token-style:";

/// The style made from colour `id` of the file at `base` (`files/<file id>`).
pub(super) fn color_id(base: &str, id: &str) -> String {
    format!("{COLOR}{base}:{id}")
}

/// The style made from typography `id` of the file at `base` (`files/<file id>`).
pub(super) fn text_id(base: &str, id: &str) -> String {
    format!("{TEXT}{base}:{id}")
}

/// A library entry's name with its path in front: "Brand/Primary".
pub(super) fn full_name(entry: &Value, name: &str) -> String {
    let name = match string(entry, "path").filter(|s| !s.is_empty()) {
        Some(path) => format!("{path}/{name}"),
        None => name.to_owned(),
    };
    name.chars().take(256).collect()
}

/// The library entry `v`'s `{key}RefId` and `{key}RefFile` name, as (file id, entry id).
fn reference<'a>(v: &'a Value, key: &str) -> Option<(&'a str, &'a str)> {
    let part = |end: &str| string(v, &format!("{key}{end}")).filter(|s| uuid(s));
    Some((part("RefFile")?, part("RefId")?))
}

/// The style the only paint in `v`'s `key` (`fills` or `strokes`) is linked to.
pub(super) fn paint_link(v: &Value, key: &str) -> Option<String> {
    let mut paints = list(v, key);
    let (only, None) = (paints.next()?, paints.next()) else { return None };
    let (file, id) = reference(only, if key == "strokes" { "strokeColor" } else { "fillColor" })?;
    Some(color_id(&format!("files/{file}"), id))
}

/// The text style a text layer's root, paragraph or run is linked to.
pub(super) fn typography_link(v: &Value) -> Option<String> {
    let (file, id) = reference(v, "typography")?;
    Some(text_id(&format!("files/{file}"), id))
}

/// The style every run of a text layer's content takes its colour from.
pub(super) fn text_paint_link(shape: &Value) -> Option<String> {
    fn walk(v: &Value, inherited: Option<&str>, found: &mut BTreeSet<Option<String>>, depth: usize) {
        if depth >= 64 || found.len() > 1 {
            return;
        }
        let own = v.get("fills").is_some().then(|| paint_link(v, "fills"));
        let link = own.as_ref().map_or(inherited, |l| l.as_deref());
        if string(v, "text").is_some_and(|t| !t.is_empty()) {
            found.insert(link.map(str::to_owned));
        }
        for child in list(v, "children") {
            walk(child, link, found, depth + 1);
        }
    }
    let mut found = BTreeSet::new();
    walk(shape.get("content")?, None, &mut found, 0);
    if found.len() > 1 {
        return None;
    }
    found.pop_first().flatten()
}

/// Keep the links whose layer shows what the style holds, and drop the rest: a style never
/// repaints a layer the file saved with another look, and a library outside the archive has none.
pub(super) fn settle_links(doc: &mut Document) {
    let styles: BTreeMap<String, StyleKind> =
        doc.styles.iter().filter(|s| s.id.starts_with(COLOR) || s.id.starts_with(TEXT)).map(|s| (s.id.clone(), s.kind.clone())).collect();
    let linked: Vec<_> = doc.nodes().filter(|n| !n.styles.is_empty() || has_text_link(n)).map(|n| n.id).collect();
    for id in linked {
        let Some(node) = doc.node_mut(id) else { continue };
        settle_paints(&mut node.styles.fill, &mut node.fills, &styles);
        settle_paints(&mut node.styles.stroke, &mut node.strokes, &styles);
        if let NodeKind::Text(text) = &mut node.kind {
            for style in std::iter::once(&mut text.style).chain(text.runs.iter_mut().map(|r| &mut r.style)) {
                match style.style_id.as_ref().and_then(|id| styles.get(id)) {
                    Some(StyleKind::Text { style: def, .. }) if take_text(style, def) => {}
                    _ => style.style_id = None,
                }
            }
            text.normalize();
            node.styles.text = text.text_style_link().flatten().map(str::to_owned);
        }
    }
}

/// Files hold the same number with more or fewer digits in a library entry and in the layers that
/// use it.
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-4
}

/// Keep `link` if `paints` show what its style holds, taking the style's exact numbers.
fn settle_paints(link: &mut Option<String>, paints: &mut Vec<Paint>, styles: &BTreeMap<String, StyleKind>) {
    let Some(id) = link else { return };
    match (styles.get(id), paints.as_mut_slice()) {
        (Some(StyleKind::Paint { paints: held }), [paint]) if matches!(held.as_slice(), [h] if same_paint(paint, h)) => paints.clone_from(held),
        _ => *link = None,
    }
}

fn same_paint(a: &Paint, b: &Paint) -> bool {
    let color = |a: Color, b: Color| a.to_rgba8() == b.to_rgba8();
    let point = |a: (f64, f64), b: (f64, f64)| near(a.0, b.0) && near(a.1, b.1);
    let same = match (&a.kind, &b.kind) {
        (PaintKind::Solid { color: a }, PaintKind::Solid { color: b }) => color(*a, *b),
        (PaintKind::Gradient(a), PaintKind::Gradient(b)) => {
            a.kind == b.kind
                && point(a.from, b.from)
                && point(a.to, b.to)
                && point(a.width, b.width)
                && a.stops.len() == b.stops.len()
                && a.stops.iter().zip(&b.stops).all(|(a, b)| color(a.color, b.color) && near(a.position.into(), b.position.into()))
        }
        _ => false,
    };
    same && a.visible == b.visible && a.blend == b.blend && near(a.opacity.into(), b.opacity.into())
}

/// Whether `style` shows text style `def`; if so it takes the style's exact numbers.
fn take_text(style: &mut TextStyle, def: &TextStyle) -> bool {
    let mut taken = style.clone();
    match (style.line_height, def.line_height) {
        (LineHeight::Percent(a), LineHeight::Percent(b)) if near(a, b) => taken.line_height = def.line_height,
        _ => {}
    }
    match (style.letter_spacing, def.letter_spacing) {
        (LetterSpacing::Pixels(a), LetterSpacing::Pixels(b)) if near(a, b) => taken.letter_spacing = def.letter_spacing,
        _ => {}
    }
    if near(style.font_size, def.font_size) {
        taken.font_size = def.font_size;
    }
    let shows = taken.shows_text_style(def);
    if shows {
        *style = taken;
    }
    shows
}

fn has_text_link(node: &Node) -> bool {
    matches!(&node.kind, NodeKind::Text(t) if t.style.style_id.is_some() || t.runs.iter().any(|r| r.style.style_id.is_some()))
}

/// A token bound to a value sets it, not the shared colour: Penpot keeps one or the other.
pub(super) fn prefer_tokens(doc: &mut Document) {
    let bound = |n: &Node, field: &str| n.bound.keys().any(|k| k.starts_with(field));
    let both: Vec<_> = doc
        .nodes()
        .filter(|n| (n.styles.fill.is_some() && bound(n, "fills/")) || (n.styles.stroke.is_some() && bound(n, "strokes/")))
        .map(|n| (n.id, bound(n, "fills/"), bound(n, "strokes/")))
        .collect();
    for (id, fill, stroke) in both {
        let Some(node) = doc.node_mut(id) else { continue };
        if fill {
            node.styles.fill = None;
        }
        if stroke {
            node.styles.stroke = None;
        }
    }
}

/// The library an export writes: the Penpot id of each style that has a Penpot equivalent.
pub(super) struct Library<'a> {
    file_id: String,
    styles: BTreeMap<&'a str, (String, &'a Style)>,
    /// Files the document was imported from: a reference to one of their entries that no style
    /// stands for any more has nothing to point at.
    imported: BTreeSet<&'a str>,
}

impl<'a> Library<'a> {
    /// `fresh` makes the id of a style that didn't come from Penpot.
    pub(super) fn new(doc: &'a Document, file_id: &str, keeps_tokens: bool, fresh: impl Fn(&str) -> String) -> Self {
        let mut used = BTreeSet::new();
        let mut styles = BTreeMap::new();
        let exported = |s: &&Style| !(keeps_tokens && s.id.starts_with(TOKEN_STYLE));
        for style in doc.styles.iter().filter(exported) {
            let supported = match &style.kind {
                StyleKind::Paint { paints } => single_paint(paints).is_some(),
                StyleKind::Text { .. } => true,
                StyleKind::Effect { .. } | StyleKind::Grid { .. } => false,
            };
            if !supported {
                continue;
            }
            let own = style.id.strip_prefix(COLOR).or_else(|| style.id.strip_prefix(TEXT)).and_then(|s| s.rsplit(':').next());
            let mut id = own.filter(|id| uuid(id) && !used.contains(*id)).map(str::to_owned);
            let mut salt = 0;
            while id.is_none() {
                id = Some(fresh(&format!("style:{}:{salt}", style.id))).filter(|id| !used.contains(id));
                salt += 1;
            }
            let id = id.unwrap_or_default();
            used.insert(id.clone());
            styles.insert(style.id.as_str(), (id, style));
        }
        let imported = doc.pages.iter().filter_map(|p| doc.node(*p)?.plugin_data.get("penpot.fileId")).map(String::as_str).collect();
        Library { file_id: file_id.to_owned(), styles, imported }
    }

    /// The styles written, with their Penpot ids.
    pub(super) fn entries(&self) -> impl Iterator<Item = (&str, &'a Style)> {
        self.styles.values().map(|(id, style)| (id.as_str(), *style))
    }

    fn holds(&self, style: &Style) -> bool {
        self.styles.contains_key(style.id.as_str())
    }

    /// Whether some style of `doc` has no Penpot equivalent.
    pub(super) fn leaves_out(&self, doc: &Document) -> bool {
        doc.styles.iter().any(|s| !s.id.starts_with(TOKEN_STYLE) && !self.holds(s))
    }

    fn insert(&self, fields: &mut Map<String, Value>, key: &str, id: &str) {
        fields.insert(format!("{key}RefId"), json!(id));
        fields.insert(format!("{key}RefFile"), json!(self.file_id));
    }

    /// Link the paint in `fields` to colour style `style`, if it is what `paints` show.
    pub(super) fn link_paint(&self, fields: &mut [Value], key: &str, style: Option<&str>, paints: &[Paint]) {
        if let ([Value::Object(only)], Some((id, style))) = (fields, style.and_then(|s| self.styles.get(s)))
            && matches!(&style.kind, StyleKind::Paint { paints: held } if held == paints)
        {
            self.insert(only, key, id);
        }
    }

    /// Link a text run to the typography its characters use.
    pub(super) fn link_text(&self, fields: &mut Map<String, Value>, style: &TextStyle) {
        if let Some((id, held)) = style.style_id.as_deref().and_then(|s| self.styles.get(s))
            && matches!(&held.kind, StyleKind::Text { style: def, .. } if style.shows_text_style(def))
        {
            self.insert(fields, "typography", id);
        }
    }

    /// Point the references in source Penpot JSON at the library this export writes. A deleted
    /// style's go; one to a library outside the document stays as the file had it.
    pub(super) fn relink(&self, source: &mut Value) {
        self.relink_at(source, 0);
    }

    fn relink_at(&self, source: &mut Value, depth: usize) {
        if depth >= MAX_DEPTH {
            return;
        }
        match source {
            Value::Array(items) => items.iter_mut().for_each(|v| self.relink_at(v, depth + 1)),
            Value::Object(_) => {
                for (key, prefix) in [("fillColor", COLOR), ("strokeColor", COLOR), ("typography", TEXT)] {
                    let Some((file, id)) = reference(source, key) else { continue };
                    let written = self.styles.get(format!("{prefix}files/{file}:{id}").as_str()).map(|(id, _)| id.clone());
                    let gone = self.imported.contains(file);
                    let Some(fields) = source.as_object_mut() else { continue };
                    if let Some(id) = written {
                        self.insert(fields, key, &id);
                    } else if gone {
                        fields.remove(&format!("{key}RefId"));
                        fields.remove(&format!("{key}RefFile"));
                    }
                }
                source.as_object_mut().into_iter().flat_map(Map::values_mut).for_each(|v| self.relink_at(v, depth + 1));
            }
            _ => {}
        }
    }
}

/// The paint of a colour style Penpot can hold: one solid colour or gradient.
pub(super) fn single_paint(paints: &[Paint]) -> Option<&Paint> {
    match paints {
        [paint] if paint.visible && matches!(paint.kind, PaintKind::Solid { .. } | PaintKind::Gradient(_)) => Some(paint),
        _ => None,
    }
}

/// A library entry with `id` and a style's name, its folders in Penpot's `path`.
pub(super) fn entry(id: &str, name: &str) -> Map<String, Value> {
    let (path, name) = match name.rsplit_once('/') {
        Some((path, leaf)) if !path.trim().is_empty() && !leaf.trim().is_empty() => (Some(path), leaf),
        _ => (None, name),
    };
    let mut out = Map::from_iter([("id".to_owned(), json!(id)), ("name".to_owned(), json!(name))]);
    if let Some(path) = path {
        out.insert("path".into(), json!(path));
    }
    out
}
