//! Tests for `inspect.measure_feature`.

use serde_json::{Value, json};

use crate::Session;

fn run(s: &mut Session, id: &str, p: Value) -> crate::Result<Value> {
    s.execute(id, &p)
}

#[test]
fn measure_feature_distance_drives_extrude() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20})).unwrap();
    let top = json!({"type": "face", "body": "Body1", "point": [20.0, 15.0, 20.0]});
    let bottom = json!({"type": "face", "body": "Body1", "point": [20.0, 15.0, 0.0]});
    let added = run(&mut s, "inspect.measure_feature", json!({"items": [top, bottom], "quantity": "distance", "param": "thickness"})).unwrap();
    assert_eq!(added["param"], "thickness");
    assert!(added["preview"]["distance_mm"].as_f64().unwrap() > 19.0);
    let rows = run(&mut s, "parameters.list", json!({})).unwrap();
    let driven = rows["parameters"].as_array().unwrap().iter().find(|r| r["name"] == "thickness").expect("thickness parameter");
    assert_eq!(driven["read_only"], true);
    assert!(driven["value"].as_f64().unwrap() > 19.0);
}

#[test]
fn measure_feature_construct_ref_preview_round_trip() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20})).unwrap();
    let top = json!({"face": [20.0, 15.0, 20.0]});
    let bottom = json!({"face": [20.0, 15.0, 0.0]});
    let added = run(&mut s, "inspect.measure_feature", json!({"items": [top, bottom], "quantity": "distance", "param": "gap"})).unwrap();
    assert_eq!(added["param"], "gap");
    assert!(added["preview"]["distance_mm"].as_f64().unwrap() > 19.0);
    let items = added["preview"]["items"].as_array().expect("preview items");
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["type"], "face");
    assert_eq!(items[0]["body"], "Body1");
}

#[test]
fn measure_feature_body_in_browser_group() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 20, "width": 20, "height": 10, "body_name": "A"})).unwrap();
    run(&mut s, "solid.box", json!({"length": 20, "width": 20, "height": 10, "corner": [30, 0, 0], "body_name": "B", "operation": "join"})).unwrap();
    run(&mut s, "browser.group", json!({"folder": "bodies", "name": "Group1", "items": ["A", "B"]})).unwrap();
    let face_a = json!({"face": [10.0, 10.0, 10.0]});
    let face_b = json!({"face": [40.0, 10.0, 10.0]});
    let added = run(&mut s, "inspect.measure_feature", json!({"items": [face_a, face_b], "quantity": "distance", "param": "span"})).unwrap();
    assert!(added["preview"]["distance_mm"].as_f64().unwrap() > 5.0);
}

#[test]
fn measure_feature_vertex_and_face_construct_refs() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 10})).unwrap();
    let vtx = json!({"vertex": [0.0, 0.0, 0.0]});
    let face = json!({"face": [10.0, 5.0, 5.0]});
    run(&mut s, "inspect.measure_feature", json!({"items": [vtx, face], "quantity": "distance", "param": "corner_span"})).unwrap();
}

#[test]
fn measure_feature_along_direction_projects_distance() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 10})).unwrap();
    let a = json!({"type": "point", "position": [0.0, 0.0, 0.0]});
    let b = json!({"type": "point", "position": [3.0, 4.0, 12.0]});
    run(&mut s, "inspect.measure_feature", json!({"items": [a, b], "quantity": "distance", "direction": {"axis": "Z"}, "param": "along_z"})).unwrap();
    let rows = run(&mut s, "parameters.list", json!({})).unwrap();
    let along = rows["parameters"].as_array().unwrap().iter().find(|r| r["name"] == "along_z").unwrap()["value"].as_f64().unwrap();
    assert!((along - 12.0).abs() < 1e-6, "expected 12 mm along Z, got {along}");
}

/// The value of read-only parameter `name`.
fn param_value(s: &mut Session, name: &str) -> f64 {
    let rows = run(s, "parameters.list", json!({})).unwrap();
    rows["parameters"].as_array().unwrap().iter().find(|r| r["name"] == name).unwrap_or_else(|| panic!("no `{name}`: {rows}"))["value"]
        .as_f64()
        .unwrap_or_else(|| panic!("`{name}` has no value: {rows}"))
}

#[test]
fn measure_feature_reads_a_holes_rim_exactly() {
    // A 40 × 30 × 10 block with a Ø8 hole through it at (20, 15).
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 10})).unwrap();
    run(&mut s, "solid.cylinder", json!({"radius": 4, "height": 12, "base": [20, 15, -1], "operation": "cut"})).unwrap();
    let rim = json!({"edge": [24.0, 15.0, 10.0]});
    run(&mut s, "inspect.measure_feature", json!({"items": [rim.clone()], "quantity": "diameter", "param": "bore"})).unwrap();
    run(&mut s, "inspect.measure_feature", json!({"items": [rim], "quantity": "radius", "param": "bore_r"})).unwrap();
    assert!((param_value(&mut s, "bore") - 8.0).abs() < 1e-9, "the circle's own diameter");
    assert!((param_value(&mut s, "bore_r") - 4.0).abs() < 1e-9);
}

#[test]
fn measure_feature_lengths_and_edge_distances_are_exact() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 10})).unwrap();
    run(&mut s, "solid.cylinder", json!({"radius": 4, "height": 12, "base": [20, 15, -1], "operation": "cut"})).unwrap();
    // A straight top edge, 40 long, and the rim's whole circumference.
    run(&mut s, "inspect.measure_feature", json!({"items": [{"edge": [20.0, 0.0, 10.0]}], "quantity": "length", "param": "side"})).unwrap();
    run(&mut s, "inspect.measure_feature", json!({"items": [{"edge": [24.0, 15.0, 10.0]}], "quantity": "length", "param": "round"})).unwrap();
    // From the front top edge to the back face, 30 away.
    let to_back = json!({"items": [{"edge": [20.0, 0.0, 10.0]}, {"face": [20.0, 30.0, 5.0]}], "quantity": "distance", "param": "depth"});
    run(&mut s, "inspect.measure_feature", to_back).unwrap();
    assert!((param_value(&mut s, "side") - 40.0).abs() < 1e-9);
    assert!((param_value(&mut s, "round") - 8.0 * std::f64::consts::PI).abs() < 1e-6, "the circle's length, not a polygon's");
    assert!((param_value(&mut s, "depth") - 30.0).abs() < 1e-6);
}

#[test]
fn measure_feature_reads_sketch_curves() {
    let mut s = Session::default();
    let made = run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Layout"})).unwrap();
    let sketch = made["sketch"].as_u64().unwrap();
    run(&mut s, "sketch.line", json!({"points": [[0, 0], [30, 40]]})).unwrap();
    run(&mut s, "sketch.circle.center", json!({"center": [60, 0], "diameter": 14})).unwrap();
    run(&mut s, "sketch.finish", json!({})).unwrap();
    let ids: Vec<(String, bool)> = {
        let st = s.model.state();
        let ss = st.sketch(sketch).unwrap();
        ss.sketch.curves.iter().map(|c| (c.id.clone(), matches!(c.kind, solidcraft_sketch::CurveKind::Line { .. }))).collect()
    };
    let line = ids.iter().find(|(_, l)| *l).map(|(id, _)| id.clone()).unwrap();
    let circle = ids.iter().find(|(_, l)| !*l).map(|(id, _)| id.clone()).unwrap();
    run(&mut s, "inspect.measure_feature", json!({"items": [{"sketch": sketch, "curve": line}], "quantity": "length", "param": "run"})).unwrap();
    run(&mut s, "inspect.measure_feature", json!({"items": [{"sketch": sketch, "curve": circle}], "quantity": "diameter", "param": "dia"})).unwrap();
    assert!((param_value(&mut s, "run") - 50.0).abs() < 1e-9, "a 30-40-50 line");
    assert!((param_value(&mut s, "dia") - 14.0).abs() < 1e-9);
}

#[test]
fn measure_feature_takes_a_vector_direction() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 10})).unwrap();
    let a = json!({"type": "point", "position": [0.0, 0.0, 0.0]});
    let b = json!({"type": "point", "position": [3.0, 4.0, 12.0]});
    let along = |vector: Value| json!({"items": [a.clone(), b.clone()], "quantity": "distance", "direction": {"vector": vector}});
    let mut p = along(json!({"method": "axis", "axis": "X"}));
    p["param"] = json!("along_x");
    run(&mut s, "inspect.measure_feature", p).unwrap();
    let mut p = along(json!({"method": "two_points", "from": {"point": [0, 0, 0]}, "to": {"point": [0, 2, 0]}}));
    p["param"] = json!("along_y");
    run(&mut s, "inspect.measure_feature", p).unwrap();
    let mut p = along(json!({"method": "normal", "face": {"face": [5.0, 5.0, 10.0]}}));
    p["param"] = json!("along_up");
    run(&mut s, "inspect.measure_feature", p).unwrap();
    assert!((param_value(&mut s, "along_x") - 3.0).abs() < 1e-9);
    assert!((param_value(&mut s, "along_y") - 4.0).abs() < 1e-9);
    assert!((param_value(&mut s, "along_up") - 12.0).abs() < 1e-9);
}

/// A saved Measure parameter is still there after the design is saved and reopened, and still
/// follows the model: the file reader's name repair once dropped it, as a Measure feature has no
/// inputs of its own, and the reopened feature then failed with "needs a parameter name".
#[test]
fn measure_feature_parameter_survives_save_and_reopen() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20})).unwrap();
    let top = json!({"type": "face", "body": "Body1", "point": [20.0, 15.0, 20.0]});
    let bottom = json!({"type": "face", "body": "Body1", "point": [20.0, 15.0, 0.0]});
    run(&mut s, "inspect.measure_feature", json!({"items": [top, bottom], "quantity": "distance", "param": "thickness"})).unwrap();
    let saved = s.doc.to_json();
    let mut reopened = Session::new(solidcraft_doc::Document::from_json(&saved).unwrap());
    let errors: Vec<String> = reopened.model.results.iter().filter_map(|r| r.error.clone()).collect();
    assert!(errors.is_empty(), "{errors:?}");
    assert!((param_value(&mut reopened, "thickness") - 20.0).abs() < 1e-6);
    run(&mut reopened, "parameters.change", json!({"name": "d3", "expression": "35"})).unwrap();
    assert!((param_value(&mut reopened, "thickness") - 35.0).abs() < 1e-6);
}
