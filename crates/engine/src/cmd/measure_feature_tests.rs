//! Tests for `inspect.measure_feature`.

use serde_json::json;

use crate::tests::{run, Session};

#[test]
fn measure_feature_distance_drives_extrude() {
    let mut s = Session::new();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20})).unwrap();
    let top = json!({"type": "face", "body": "Body1", "point": [20.0, 15.0, 20.0]});
    let bottom = json!({"type": "face", "body": "Body1", "point": [20.0, 15.0, 0.0]});
    let added = run(
        &mut s,
        "inspect.measure_feature",
        json!({"items": [top, bottom], "quantity": "distance", "param": "thickness"}),
    )
    .unwrap();
    assert_eq!(added["param"], "thickness");
    assert!(added["preview"]["distance_mm"].as_f64().unwrap() > 19.0);
    let rows = run(&mut s, "parameters.list", json!({}));
    let driven = rows["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "thickness")
        .expect("thickness parameter");
    assert_eq!(driven["read_only"], true);
    assert!(driven["value"].as_f64().unwrap() > 19.0);
}

#[test]
fn measure_feature_along_direction_projects_distance() {
    let mut s = Session::new();
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 10})).unwrap();
    let a = json!({"type": "point", "position": [0.0, 0.0, 0.0]});
    let b = json!({"type": "point", "position": [3.0, 4.0, 12.0]});
    run(
        &mut s,
        "inspect.measure_feature",
        json!({"items": [a, b], "quantity": "distance", "direction": {"axis": "Z"}, "param": "along_z"}),
    )
    .unwrap();
    let rows = run(&mut s, "parameters.list", json!({}));
    let along = rows["parameters"].as_array().unwrap().iter().find(|r| r["name"] == "along_z").unwrap()["value"].as_f64().unwrap();
    assert!((along - 12.0).abs() < 1e-6, "expected 12 mm along Z, got {along}");
}