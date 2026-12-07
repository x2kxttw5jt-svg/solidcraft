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
    let added = run(
        &mut s,
        "inspect.measure_feature",
        json!({"items": [top, bottom], "quantity": "distance", "param": "gap"}),
    )
    .unwrap();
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
    let added = run(
        &mut s,
        "inspect.measure_feature",
        json!({"items": [face_a, face_b], "quantity": "distance", "param": "span"}),
    )
    .unwrap();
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
