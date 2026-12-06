//! Per-sketch curve display: status colours vs custom colours, and curve colour overrides.

use serde_json::json;

use crate::Session;
use solidcraft_viewport::Rgb;

use crate::view::{colors, sketch_lines, Palette};

fn run(s: &mut Session, id: &str, p: serde_json::Value) -> serde_json::Value {
    s.execute(id, &p).unwrap()
}

fn custom_flag(s: &mut Session, sketch: u64) -> bool {
    run(s, "sketch.options", json!({"sketch": sketch}))["options"]["custom_curve_colours"]
        .as_bool()
        .unwrap()
}

#[test]
fn custom_curve_colours_is_per_sketch_and_undoable() {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "A"}));
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [10, 0]]}));
    run(&mut s, "sketch.finish", json!({}));
    let a = s.doc.find_feature("A").unwrap().id;
    run(&mut s, "sketch.create", json!({"plane": "XZ", "name": "B"}));
    let b = s.active_sketch.unwrap();
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [0, 10]]}));
    run(&mut s, "sketch.options", json!({"custom_curve_colours": true}));
    assert!(custom_flag(&mut s, b));
    assert!(!custom_flag(&mut s, a));
    run(&mut s, "edit.undo", json!({}));
    assert!(!custom_flag(&mut s, b));
}

#[test]
fn a_coloured_curve_uses_custom_colour_only_in_custom_mode_while_editing() {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [10, 0]], "infer": false}));
    run(&mut s, "sketch.curve_colour", json!({"curves": ["l1"], "color": [200, 40, 40]}));
    let st = s.model.state();
    let ss = st.sketches.last().unwrap();
    let status = sketch_lines(&ss.sketch, &ss.plane, true, &ss.report.curve_determined);
    assert_eq!(status[0].1, colors::SKETCH, "status colours ignore the override");
    run(&mut s, "sketch.options", json!({"custom_curve_colours": true}));
    s.refresh();
    let st = s.model.state();
    let ss = st.sketches.last().unwrap();
    let custom = sketch_lines(&ss.sketch, &ss.plane, true, &ss.report.curve_determined);
    assert_eq!(custom[0].1, Rgb(200, 40, 40));
}

#[test]
fn finished_sketches_use_done_colour_not_constraint_status() {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY"}));
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [10, 0]], "infer": false}));
    run(&mut s, "sketch.finish", json!({}));
    s.refresh();
    let st = s.model.state();
    let ss = st.sketches.last().unwrap();
    let lines = sketch_lines(&ss.sketch, &ss.plane, false, &[]);
    assert_eq!(lines[0].1, Palette::DEFAULT.sketch_done);
}