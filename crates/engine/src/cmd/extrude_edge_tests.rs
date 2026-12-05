//! Extrude from model edges without a prior sketch projection.
#![allow(clippy::unwrap_used, clippy::panic)]

use serde_json::{Value, json};
use solidcraft_derive::json;
use solidcraft_geom::prelude::*;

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
fn an_open_edge_chain_needs_thin_or_surface() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20, "body_name": "Block"}));
    let edges = vec![json!([20.0, 0.0, 20.0]), json!([40.0, 15.0, 20.0])];
    let err = s
        .execute(
            "solid.extrude",
            &json!({"profile_body": "Block", "profile_edges": edges, "distance": 5}),
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("thin") || err.contains("surface"), "{err}");
}