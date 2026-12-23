use std::io::{Cursor, Write};

use serde_json::{Value, json};
use trama_doc::color::{Color, Paint, PaintKind};
use trama_doc::{Document, Effect, Node, NodeKind, ParagraphStyle, Style, StyleKind, TextData, TextDecoration, TextStyle};
use zip::write::SimpleFileOptions;

use super::{ROOT_ID, export, import};

const FILE: &str = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
const PAGE: &str = "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb";
const OTHER_FILE: &str = "99999999-9999-9999-9999-999999999999";
const RED: &str = "e0000000-0000-0000-0000-000000000001";
const FADE: &str = "e0000000-0000-0000-0000-000000000002";
const HEADING: &str = "d0000000-0000-0000-0000-000000000001";

fn layer_id(n: usize) -> String {
    format!("c0000000-0000-0000-0000-{n:012}")
}

fn fade() -> Value {
    json!({"type":"linear","startX":0,"startY":0,"endX":1,"endY":0,"width":1,
        "stops":[{"color":"#ff0000","opacity":1,"offset":0},{"color":"#0000ff","opacity":0.5,"offset":1}]})
}

fn font(size: &str) -> Value {
    json!({"fontFamily":"Inter","fontId":"gfont-inter","fontVariantId":"700","fontSize":size,"fontWeight":"700","fontStyle":"normal",
        "lineHeight":"1.2","letterSpacing":"0","textTransform":"none"})
}

fn with(mut value: Value, more: Value) -> Value {
    value.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    value
}

/// A fill or stroke colour linked to library colour `id` of `file`.
fn linked(prefix: &str, color: &str, opacity: f64, file: &str, id: &str) -> Value {
    json!({format!("{prefix}Color"): color, format!("{prefix}Opacity"): opacity, format!("{prefix}ColorRefId"): id, format!("{prefix}ColorRefFile"): file})
}

fn typography() -> Value {
    json!({"typographyRefId": HEADING, "typographyRefFile": FILE})
}

/// An archive with a library of two colours and a typography, and `layers` (their ids set here).
fn archive(layers: Vec<Value>) -> Vec<u8> {
    let page = format!("files/{FILE}/pages/{PAGE}");
    let ids: Vec<String> = (0..layers.len()).map(layer_id).collect();
    let mut entries = vec![
        ("manifest.json".to_owned(), json!({"type":"penpot/export-files","version":1,"files":[{"id":FILE,"name":"Library"}]})),
        (format!("{page}.json"), json!({"id":PAGE,"name":"Page","index":0})),
        (format!("{page}/{ROOT_ID}.json"), json!({"id":ROOT_ID,"type":"frame","shapes":ids})),
        (format!("files/{FILE}/colors/{RED}.json"), json!({"id":RED,"name":"red","path":"Brand / Warm","color":"#cc2200","opacity":0.5})),
        (format!("files/{FILE}/colors/{FADE}.json"), json!({"id":FADE,"name":"Fade","opacity":1,"gradient":fade()})),
        (format!("files/{FILE}/typographies/{HEADING}.json"), with(font("24"), json!({"id":HEADING,"name":"Heading","path":"Brand"}))),
    ];
    for (id, layer) in ids.iter().zip(layers) {
        entries.push((format!("{page}/{id}.json"), with(layer, json!({"id":id,"width":100,"height":50}))));
    }
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (path, value) in entries {
        zip.start_file(path, SimpleFileOptions::default()).unwrap();
        zip.write_all(value.to_string().as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn member(bytes: &[u8], path: &str) -> Option<Value> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    serde_json::from_reader(zip.by_name(path).ok()?).ok()
}

fn layer_json(bytes: &[u8], n: usize) -> Value {
    member(bytes, &format!("files/{FILE}/pages/{PAGE}/{}.json", layer_id(n))).unwrap()
}

fn named<'a>(doc: &'a Document, name: &str) -> &'a Node {
    doc.nodes().find(|n| n.name == name).unwrap_or_else(|| panic!("no layer named {name}"))
}

fn style_named<'a>(doc: &'a Document, name: &str) -> &'a Style {
    doc.styles.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no style named {name}"))
}

fn text_layer(name: &str, content: Value) -> Value {
    json!({"type":"text","name":name,"content":{"type":"root","children":[{"type":"paragraph-set","children":content}]}})
}

#[test]
fn the_library_comes_back_whole_from_an_export() {
    let (doc, warnings) = import(&archive(Vec::new())).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let (bytes, warnings) = export(&doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        member(&bytes, &format!("files/{FILE}/colors/{RED}.json")).unwrap(),
        json!({"id":RED,"name":"red","path":"Brand / Warm","color":"#cc2200","opacity":0.5})
    );
    assert_eq!(member(&bytes, &format!("files/{FILE}/colors/{FADE}.json")).unwrap(), json!({"id":FADE,"name":"Fade","opacity":1,"gradient":fade()}));
    assert_eq!(
        member(&bytes, &format!("files/{FILE}/typographies/{HEADING}.json")).unwrap(),
        with(font("24"), json!({"id":HEADING,"name":"Heading","path":"Brand"}))
    );
    let (back, _) = import(&bytes).unwrap();
    assert_eq!(back.styles, doc.styles);
    assert_eq!(back.document_colors, doc.document_colors);
}

#[test]
fn layers_link_to_the_styles_they_show_and_only_to_those() {
    let doc = import(&archive(vec![
        json!({"type":"rect","name":"Linked","fills":[linked("fill", "#cc2200", 0.5, FILE, RED)],"strokes":[with(linked("stroke", "#cc2200", 0.5, FILE, RED), json!({"strokeWidth":2}))]}),
        json!({"type":"rect","name":"Gradient","fills":[{"fillColorGradient":fade(),"fillOpacity":1,"fillColorRefId":FADE,"fillColorRefFile":FILE}]}),
        json!({"type":"rect","name":"Edited","fills":[linked("fill", "#00cc22", 0.5, FILE, RED)]}),
        json!({"type":"rect","name":"Two fills","fills":[linked("fill", "#cc2200", 0.5, FILE, RED), {"fillColor":"#ffffff","fillOpacity":1}]}),
        json!({"type":"rect","name":"Outside","fills":[linked("fill", "#cc2200", 0.5, OTHER_FILE, RED)]}),
    ]))
    .unwrap()
    .0;
    let red = style_named(&doc, "Brand / Warm/red").id.clone();
    let linked = named(&doc, "Linked");
    assert_eq!((linked.styles.fill.as_ref(), linked.styles.stroke.as_ref()), (Some(&red), Some(&red)));
    assert_eq!(named(&doc, "Gradient").styles.fill.as_ref(), Some(&style_named(&doc, "Fade").id));
    for name in ["Edited", "Two fills", "Outside"] {
        assert!(named(&doc, name).styles.is_empty(), "{name}");
    }
    assert!(named(&doc, "Edited").fills[0].solid_color().unwrap().to_rgba8()[1] == 0xcc);
    assert!(doc.validate().is_empty());
}

#[test]
fn text_links_to_its_typography_by_run_and_to_its_colour() {
    let red = || json!({"fills":[linked("fill", "#cc2200", 0.5, FILE, RED)]});
    let heading = |text: &str| with(with(with(font("24"), typography()), red()), json!({"text":text}));
    let doc = import(&archive(vec![
        text_layer(
            "Whole",
            json!([with(heading("One"), json!({"text":null,"type":"paragraph","children":[heading("One")]})), {"type":"paragraph","children":[heading("Two")]}]),
        ),
        text_layer("Part", json!([{"type":"paragraph","children":[heading("Bold"), with(with(font("12"), red()), json!({"text":" small"}))]}])),
        text_layer("Resized", json!([{"type":"paragraph","children":[with(heading("Big"), font("30"))]}])),
    ]))
    .unwrap()
    .0;
    let (heading, red) = (&style_named(&doc, "Brand/Heading").id, &style_named(&doc, "Brand / Warm/red").id);
    let whole = named(&doc, "Whole");
    assert_eq!((whole.styles.text.as_ref(), whole.styles.fill.as_ref()), (Some(heading), Some(red)));
    let part = named(&doc, "Part");
    assert_eq!((part.styles.text.as_ref(), part.styles.fill.as_ref()), (None, Some(red)));
    let NodeKind::Text(text) = &part.kind else { panic!() };
    assert!(text.links_text_style(heading));
    let resized = named(&doc, "Resized");
    let NodeKind::Text(text) = &resized.kind else { panic!() };
    assert!(resized.styles.text.is_none() && !text.links_text_style(heading));
}

#[test]
fn a_link_survives_numbers_written_with_fewer_digits() {
    let long = with(with(font("24"), typography()), json!({"lineHeight":"1.2000001","letterSpacing":"0.00000001","text":"Title"}));
    let source = archive(vec![
        text_layer("Title", json!([{"type":"paragraph","children":[long]}])),
        json!({"type":"rect","name":"Box","fills":[linked("fill", "#CC2200", 0.500001, FILE, RED)]}),
        json!({"type":"rect","name":"Fainter","fills":[linked("fill", "#CC2200", 0.49, FILE, RED)]}),
    ]);
    let (doc, _) = import(&source).unwrap();
    assert!(named(&doc, "Title").styles.text.is_some());
    let style = style_named(&doc, "Brand / Warm/red");
    assert!(matches!(&style.kind, StyleKind::Paint { paints } if *paints == named(&doc, "Box").fills));
    assert_eq!(named(&doc, "Box").styles.fill.as_ref(), Some(&style.id));
    assert!(named(&doc, "Fainter").styles.is_empty());
}

#[test]
fn edited_layers_keep_their_links_and_unlinked_ones_lose_them_on_export() {
    let heading = with(with(font("24"), typography()), json!({"text":"Title","fills":[linked("fill", "#cc2200", 0.5, FILE, RED)]}));
    let stroke = with(linked("stroke", "#cc2200", 0.5, FILE, RED), json!({"strokeWidth":2,"strokeStyle":"solid","strokeAlignment":"center"}));
    let (mut doc, _) = import(&archive(vec![
        text_layer("Title", json!([{"type":"paragraph","children":[heading]}])),
        json!({"type":"rect","name":"Unlinked","strokes":[stroke]}),
        json!({"type":"rect","name":"Thicker","strokes":[stroke]}),
    ]))
    .unwrap();
    let (title, unlinked, thicker) = (named(&doc, "Title").id, named(&doc, "Unlinked").id, named(&doc, "Thicker").id);
    if let NodeKind::Text(text) = &mut doc.node_mut(title).unwrap().kind {
        text.characters = "Other".into();
    }
    doc.node_mut(unlinked).unwrap().styles.stroke = None;
    doc.node_mut(thicker).unwrap().stroke.weight = 5.0;
    let (bytes, _) = export(&doc).unwrap();
    let leaf = layer_json(&bytes, 0).pointer("/content/children/0/children/0/children/0").unwrap().clone();
    assert_eq!((&leaf["text"], &leaf["typographyRefId"], &leaf["typographyRefFile"]), (&json!("Other"), &json!(HEADING), &json!(FILE)));
    assert_eq!((&leaf["fills"][0]["fillColorRefId"], &leaf["fills"][0]["fillColorRefFile"]), (&json!(RED), &json!(FILE)));
    assert_eq!(layer_json(&bytes, 1)["strokes"][0].get("strokeColorRefId"), None);
    assert_eq!(layer_json(&bytes, 2)["strokes"][0]["strokeColorRefId"], json!(RED));
    let (back, _) = import(&bytes).unwrap();
    assert_eq!(named(&back, "Title").styles, named(&doc, "Title").styles);
}

#[test]
fn unchanged_text_drops_references_to_a_deleted_style_and_keeps_those_to_other_libraries() {
    let leaf = |file: &str| with(with(font("24"), json!({"typographyRefId":HEADING,"typographyRefFile":file})), json!({"text":"Same"}));
    let (mut doc, _) = import(&archive(vec![
        text_layer("Own", json!([{"type":"paragraph","children":[leaf(FILE)]}])),
        text_layer("Library", json!([{"type":"paragraph","children":[leaf(OTHER_FILE)]}])),
    ]))
    .unwrap();
    doc.styles.retain(|s| !matches!(s.kind, StyleKind::Text { .. }));
    let (bytes, _) = export(&doc).unwrap();
    let reference = |n: usize| layer_json(&bytes, n).pointer("/content/children/0/children/0/children/0/typographyRefFile").cloned();
    assert_eq!(reference(0), None);
    assert_eq!(reference(1), Some(json!(OTHER_FILE)));
}

#[test]
fn styles_made_in_trama_are_written_and_the_ones_penpot_lacks_are_named() {
    let mut doc = Document::new("Styles");
    let mut style = |id: &str, name: &str, kind: StyleKind| {
        doc.styles.push(Style { id: id.into(), name: name.into(), description: String::new(), kind, bound: Default::default() });
    };
    let ink = Paint::solid(Color::BLACK);
    style("s1", "Brand/Ink", StyleKind::Paint { paints: vec![ink.clone()] });
    style("s2", "Two", StyleKind::Paint { paints: vec![ink.clone(), ink.clone()] });
    style("s3", "Shadow", StyleKind::Effect { effects: vec![Effect::drop_shadow()] });
    let underlined = TextStyle { decoration: TextDecoration::Underline, ..TextStyle::default() };
    style("s4", "/", StyleKind::Text { style: underlined, paragraph: Box::new(ParagraphStyle::default()) });
    let page = doc.first_page().unwrap();
    let text = doc.create(page, NodeKind::Text(TextData::new("Hi")), "Hi", 0.0, 0.0, 10.0, 10.0).unwrap();
    let node = doc.node_mut(text).unwrap();
    node.fills = vec![ink];
    node.styles.fill = Some("s1".into());
    let (bytes, warnings) = export(&doc).unwrap();
    assert!(warnings.iter().any(|w| w.contains("other shared styles were left out")), "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains("Penpot typographies hold no decoration")), "{warnings:?}");
    let (back, _) = import(&bytes).unwrap();
    let mut names: Vec<_> = back.styles.iter().map(|s| s.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["/", "Brand/Ink"]);
    assert_eq!(named(&back, "Hi").styles.fill.as_ref(), Some(&style_named(&back, "Brand/Ink").id));
    assert_eq!(export(&doc).unwrap().0, bytes, "the ids are stable");
}

#[test]
fn a_copy_with_another_shared_colour_stays_an_instance_with_that_override() {
    let main = "f0000000-0000-0000-0000-000000000001";
    let component = json!({"componentId":main,"componentFile":FILE});
    let shapes = vec![
        with(
            json!({"type":"frame","name":"Main","mainInstance":true,"componentRoot":true,"shapes":[],"fills":[linked("fill", "#cc2200", 0.5, FILE, RED)]}),
            component.clone(),
        ),
        with(
            json!({"type":"frame","name":"Copy","componentRoot":true,"shapeRef":layer_id(0),"shapes":[],
            "fills":[{"fillColorGradient":fade(),"fillOpacity":1,"fillColorRefId":FADE,"fillColorRefFile":FILE}]}),
            component,
        ),
    ];
    let source = archive(shapes);
    let mut zip = zip::ZipWriter::new_append(Cursor::new(source)).unwrap();
    zip.start_file(format!("files/{FILE}/components/{main}.json"), SimpleFileOptions::default()).unwrap();
    zip.write_all(json!({"id":main,"name":"Main","path":"","mainInstanceId":layer_id(0),"mainInstancePage":PAGE}).to_string().as_bytes()).unwrap();
    let (doc, warnings) = import(&zip.finish().unwrap().into_inner()).unwrap();
    let copy = named(&doc, "Copy");
    let NodeKind::Instance { .. } = &copy.kind else { panic!("{warnings:?}") };
    assert!(matches!(copy.fills[0].kind, PaintKind::Gradient(_)));
    assert_eq!(copy.styles.fill.as_ref(), Some(&style_named(&doc, "Fade").id));
}
