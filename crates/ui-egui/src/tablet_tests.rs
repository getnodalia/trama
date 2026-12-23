//! Drawing with the pen of a tablet, through whole headless frames: the Pencil takes every point
//! it reports, each with its pressure, and its eraser end erases on a board.

use egui::{Event, Modifiers, Pen, PenTool, PointerButton, Pos2, pos2};
use serde_json::json;
use trama_engine::Session;
use trama_engine::tools::ToolId;

use crate::layers_drag_tests::Ui;

fn pen(tool: PenTool, pressure: f32) -> Event {
    Event::Pen(Some(Pen { tool, in_contact: pressure > 0.0, pressure: Some(pressure), ..Default::default() }))
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

/// A half circle drawn in three frames of twenty reports each, pressing harder to the middle.
fn stroke(u: &mut Ui, tool: PenTool) {
    let at = |k: usize| {
        let a = std::f32::consts::PI * k as f32 / 60.0;
        pos2(700.0 - 100.0 * a.cos(), 450.0 - 100.0 * a.sin())
    };
    let pressure = |k: usize| (std::f32::consts::PI * k as f32 / 60.0).sin().max(0.02);
    u.frame(vec![pen(tool, 0.0), Event::PointerMoved(at(0))]);
    u.frame(vec![pen(tool, pressure(0)), button(at(0), true)]);
    for f in 0..3 {
        u.frame((f * 20 + 1..=f * 20 + 20).flat_map(|k| [pen(tool, pressure(k)), Event::PointerMoved(at(k))]).collect());
    }
    u.frame(vec![pen(tool, 0.0), button(at(60), false)]);
    u.frame(vec![]);
}

#[test]
fn the_pencil_follows_the_pen_between_frames() {
    let mut u = Ui::new(Session::new());
    u.app.run("tool.set", json!({"tool": "pencil"}));
    stroke(&mut u, PenTool::Tip);
    let doc = u.app.session.doc().unwrap();
    let drawn = *doc.node(u.app.session.page().unwrap()).unwrap().children.last().expect("a stroke");
    let bounds = doc.world_bounds(drawn).unwrap();
    // Three points, one a frame, would be a trapezoid with 87 % of the height.
    assert!((bounds.height() / bounds.width() - 0.5).abs() < 0.02, "a half circle: {bounds:?}");
    let profile = doc.node(drawn).unwrap().stroke.profile().expect("the pressure is its width");
    let width = |t: f64| profile.scale_at(t);
    assert!(width(0.0) < 0.15 && width(1.0) < 0.15, "thin ends: {profile:?}");
    assert!(width(0.5) > 1.9, "full in the middle: {profile:?}");
}

#[test]
fn the_eraser_end_erases_what_the_marker_drew() {
    let mut u = Ui::new(Session::new());
    u.app.run("file.newBoard", json!({}));
    u.frame(vec![]);
    u.app.run("tool.marker", json!({}));
    let count = |u: &Ui| u.app.session.doc().unwrap().node(u.app.session.page().unwrap()).unwrap().children.len();
    let before = count(&u);
    stroke(&mut u, PenTool::Tip);
    assert_eq!(count(&u), before + 1);
    stroke(&mut u, PenTool::Eraser);
    assert_eq!(count(&u), before, "erased");
    assert_eq!(u.app.session.tool.tool, ToolId::Marker, "and the marker is back in hand");
}
