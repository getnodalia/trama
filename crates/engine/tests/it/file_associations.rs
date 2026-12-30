//! The files Trama opens are the files its installers say it opens: the Linux MIME package and
//! `.desktop`, the macOS document types and the Windows registrations name the same formats, and
//! each of them really opens. `.sketch` is import-only and has its own fixtures in
//! `trama_format::sketch`; here it is checked to be routed to that importer and refused cleanly
//! when damaged.

use std::path::Path;

use base64::Engine;
use serde_json::{Value, json};
use trama_engine::Session;

/// Trama's own format and the older names that still open.
const NATIVE: &[&str] = &["tra", "trama", "figcraft"];
/// Images Trama opens (SVG as editable layers, PNG and JPEG as an image layer).
const IMAGES: &[&str] = &["svg", "png", "jpg", "jpeg"];

#[allow(clippy::disallowed_methods)]
fn packaging(path: &str) -> String {
    let full = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging").join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()))
}

#[test]
fn every_installer_names_the_formats_it_associates() {
    let mime = packaging("linux/dev.danielmiguelt.Trama.mime.xml");
    let plist = packaging("macos/Info.plist.in");
    let wix = packaging("windows/trama.wxs");
    for ext in NATIVE.iter().chain(&["sketch"]) {
        assert!(mime.contains(&format!("pattern=\"*.{ext}\"")), "mime.xml: .{ext}");
        assert!(wix.contains(&format!("SupportedTypes\" Name=\".{ext}\"")), "trama.wxs: .{ext}");
    }
    for ext in NATIVE.iter().chain(&["sketch"]) {
        assert!(plist.contains(&format!("<string>{ext}</string>")), "Info.plist.in: .{ext}");
    }
    // Images are declared by their public type identifiers on macOS, and by MIME type on Linux.
    for uti in ["public.svg-image", "public.png", "public.jpeg"] {
        assert!(plist.contains(&format!("<string>{uti}</string>")), "Info.plist.in: {uti}");
    }
    for ext in IMAGES {
        assert!(wix.contains(&format!("Software\\Classes\\.{ext}\\OpenWithProgids")), "trama.wxs: .{ext}");
    }
    assert!(wix.contains("Extension Id=\"tra\""), "trama.wxs: .tra");
}

#[test]
fn the_desktop_entry_lists_every_declared_mime_type() {
    let mime = packaging("linux/dev.danielmiguelt.Trama.mime.xml");
    let desktop = packaging("linux/dev.danielmiguelt.Trama.desktop");
    let line = desktop.lines().find_map(|l| l.strip_prefix("MimeType=")).expect("MimeType=");
    for part in mime.split("<mime-type type=\"").skip(1) {
        let name = part.split('"').next().unwrap_or_default();
        assert!(line.split(';').any(|m| m == name), "{name}");
    }
    for mime in ["image/svg+xml", "image/png", "image/jpeg"] {
        assert!(line.split(';').any(|m| m == mime), "{mime}");
    }
}

fn data(v: &Value) -> String {
    v["data"].as_str().expect("data").to_owned()
}

fn drawing() -> Session {
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    let props = json!({"fill": "#FF0000", "stroke": "#0000FF", "strokeWeight": 4});
    s.execute("shape.rectangle", &json!({"x": 10, "y": 10, "width": 80, "height": 60, "props": props})).unwrap();
    s
}

#[test]
fn every_native_extension_opens_the_saved_design_in_any_case() {
    let mut s = drawing();
    let saved = s.execute("file.saveAs", &json!({"data": true})).unwrap();
    let layers = s.doc().unwrap().nodes().count();
    for ext in NATIVE {
        for name in [format!("book.{ext}"), format!("BOOK.{}", ext.to_uppercase())] {
            let mut again = Session::new();
            again.execute("file.open", &json!({"data": data(&saved), "name": name})).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(again.doc().unwrap().nodes().count(), layers, "{name}");
        }
    }
}

#[test]
fn every_image_trama_exports_opens_again() {
    let mut s = drawing();
    for (ext, format) in [("svg", "svg"), ("png", "png"), ("jpg", "jpg"), ("jpeg", "jpg")] {
        let exported = s.execute("file.export", &json!({"format": format})).unwrap_or_else(|e| panic!(".{ext}: {e}"));
        let name = format!("image.{ext}");
        let mut again = Session::new();
        again.execute("file.open", &json!({"data": data(&exported), "name": name})).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(again.doc().unwrap().nodes().count() > 1, "{name} opened as an empty design");
    }
}

#[test]
fn a_damaged_file_of_any_associated_extension_is_refused_without_a_crash() {
    let junk = base64::engine::general_purpose::STANDARD.encode(b"not a design at all");
    for ext in NATIVE.iter().chain(IMAGES).chain(&["sketch"]) {
        let mut s = Session::new();
        let r = s.execute("file.open", &json!({"data": junk, "name": format!("broken.{ext}")}));
        assert!(r.is_err(), ".{ext}");
    }
}
