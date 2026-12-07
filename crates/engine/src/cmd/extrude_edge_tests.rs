//! Extrude from model edges without a prior sketch projection.
#![allow(clippy::unwrap_used, clippy::panic)]

use serde_json::{Value, json};

use crate::Session;

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

fn box_points_on_top_edges() -> Vec<[f64; 3]> {
    // Midpoints on the four top edges of a 40×30×20 box at the origin.
    vec![[20.0, 0.0, 20.0], [40.0, 15.0, 20.0], [20.0, 30.0, 20.0], [0.0, 15.0, 20.0]]
}

#[test]
fn a_closed_planar_edge_loop_extrudes_as_a_solid() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20, "body_name": "Block"}));
    let edges: Vec<Value> = box_points_on_top_edges().into_iter().map(|[x, y, z]| json!([x, y, z])).collect();
    run(
        &mut s,
        "solid.extrude",
        json!({
            "profile_body": "Block",
            "profile_edges": edges,
            "distance": 10,
            "operation": "new",
        }),
    );
    let st = s.model.state();
    let bodies: Vec<_> = st.bodies.iter().filter(|b| b.name != "Block").collect();
    assert_eq!(bodies.len(), 1);
    let vol = solidcraft_kernel::measure(&bodies[0].body).unwrap().volume;
    assert!((vol - 40.0 * 30.0 * 10.0).abs() < 1.0, "{vol}");
}

#[test]
#[test]
fn an_open_edge_chain_surface_extrude_makes_a_sheet() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20, "body_name": "Block"}));
    let edges = vec![json!([20.0, 0.0, 20.0]), json!([40.0, 15.0, 20.0])];
    run(
        &mut s,
        "solid.extrude",
        json!({
            "profile_body": "Block",
            "profile_edges": edges,
            "distance": 5,
            "surface": true,
            "operation": "new",
        }),
    );
    let st = s.model.state();
    let sheet = st.bodies.iter().find(|b| b.name != "Block").expect("sheet");
    assert!(sheet.body.is_surface());
}

#[test]
fn an_open_edge_chain_needs_thin_or_surface() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20, "body_name": "Block"}));
    let edges = vec![json!([20.0, 0.0, 20.0]), json!([40.0, 15.0, 20.0])];
    let err = s.execute("solid.extrude", &json!({"profile_body": "Block", "profile_edges": edges, "distance": 5})).unwrap_err().to_string();
    assert!(err.contains("thin") || err.contains("surface"), "{err}");
}

fn box_points_on_bottom_edges() -> Vec<[f64; 3]> {
    vec![[20.0, 0.0, 0.0], [40.0, 15.0, 0.0], [20.0, 30.0, 0.0], [0.0, 15.0, 0.0]]
}

#[test]
fn two_edge_extrudes_in_one_part_get_distinct_profile_sketches() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20, "body_name": "Block"}));
    let top: Vec<Value> = box_points_on_top_edges().into_iter().map(|[x, y, z]| json!([x, y, z])).collect();
    run(
        &mut s,
        "solid.extrude",
        json!({
            "profile_body": "Block",
            "profile_edges": top,
            "distance": 10,
            "operation": "new",
        }),
    );
    let bottom: Vec<Value> = box_points_on_bottom_edges().into_iter().map(|[x, y, z]| json!([x, y, z])).collect();
    run(
        &mut s,
        "solid.extrude",
        json!({
            "profile_body": "Block",
            "profile_edges": bottom,
            "distance": 5,
            "operation": "new",
        }),
    );
    let edge_sketches: Vec<_> = s.doc.features.iter().filter(|f| f.name.starts_with("Edge profile")).map(|f| f.name.clone()).collect();
    assert_eq!(edge_sketches.len(), 2, "{edge_sketches:?}");
    assert_ne!(edge_sketches[0], edge_sketches[1]);
    let extrudes = s.doc.features.iter().filter(|f| matches!(f.kind, solidcraft_doc::FeatureKind::Extrude { .. })).count();
    assert_eq!(extrudes, 2);
    let st = s.model.state();
    assert_eq!(st.bodies.iter().filter(|b| b.name != "Block").count(), 2);
}
