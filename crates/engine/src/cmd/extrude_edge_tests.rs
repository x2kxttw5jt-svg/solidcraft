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
fn an_open_edge_chain_defaults_to_a_sheet_without_surface_flag() {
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
            "operation": "new",
        }),
    );
    let st = s.model.state();
    let sheet = st.bodies.iter().find(|b| b.name != "Block").expect("sheet");
    assert!(sheet.body.is_surface());
}

#[test]
fn a_single_open_model_edge_defaults_to_a_sheet() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20, "body_name": "Block"}));
    let edges = vec![json!([20.0, 0.0, 20.0])];
    run(
        &mut s,
        "solid.extrude",
        json!({
            "profile_body": "Block",
            "profile_edges": edges,
            "distance": 8,
            "operation": "new",
        }),
    );
    let st = s.model.state();
    let sheet = st.bodies.iter().find(|b| b.name != "Block").expect("sheet");
    assert!(sheet.body.is_surface());
}

#[test]
fn open_edge_extrude_along_world_z_uses_that_axis_for_auto_operation() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20, "body_name": "Block"}));
    let edges = vec![json!([20.0, 0.0, 20.0]), json!([40.0, 15.0, 20.0])];
    let mut p = json!({"profile_body": "Block", "profile_edges": edges, "distance": 5, "operation": "auto"});
    p["along"] = json!("Z");
    assert_eq!(crate::auto_operation(&s, &p).unwrap(), Some("join"));
    let (_, axis) = crate::extrude_axis(&s, &p).unwrap();
    assert!(axis.z > 1.0 - 1e-6 && axis.x.abs() < 1e-6 && axis.y.abs() < 1e-6, "{axis:?}");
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

fn top_edges_param() -> Value {
    let edges: Vec<Value> = box_points_on_top_edges().into_iter().map(|[x, y, z]| json!([x, y, z])).collect();
    json!({"profile_body": "Block", "profile_edges": edges, "distance": 10})
}

#[test]
fn closed_edge_loop_outward_auto_operation_is_join_not_cut() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20, "body_name": "Block"}));
    let mut p = top_edges_param();
    p["operation"] = json!("auto");
    assert_eq!(crate::auto_operation(&s, &p).unwrap(), Some("join"));
}

#[test]
fn closed_edge_loop_into_body_auto_operation_is_cut() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20, "body_name": "Block"}));
    let mut p = top_edges_param();
    p["operation"] = json!("auto");
    p["direction"] = json!("negative");
    assert_eq!(crate::auto_operation(&s, &p).unwrap(), Some("cut"));
}

#[test]
fn edge_extrude_along_vector_into_body_auto_operation_is_cut() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20, "body_name": "Block"}));
    let mut p = top_edges_param();
    p["operation"] = json!("auto");
    p["along"] = json!([0.0, 0.0, -1.0]);
    assert_eq!(crate::auto_operation(&s, &p).unwrap(), Some("cut"));
}

#[test]
fn edge_extrude_along_vector_reversed_auto_operation_is_join() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20, "body_name": "Block"}));
    let mut p = top_edges_param();
    p["operation"] = json!("auto");
    p["along"] = json!([0.0, 0.0, -1.0]);
    p["direction"] = json!("negative");
    assert_eq!(crate::auto_operation(&s, &p).unwrap(), Some("join"));
}

#[test]
fn extrude_from_edges_with_auto_operation_makes_a_solid() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20, "body_name": "Block"}));
    let mut p = top_edges_param();
    p["operation"] = json!("auto");
    run(&mut s, "solid.extrude", p);
    let st = s.model.state();
    let block = st.bodies.iter().find(|b| b.name == "Block").expect("block");
    let vol = solidcraft_kernel::measure(&block.body).unwrap().volume;
    assert!((vol - 40.0 * 30.0 * 30.0).abs() < 2.0, "join should add 10 mm on top, got {vol}");
}
