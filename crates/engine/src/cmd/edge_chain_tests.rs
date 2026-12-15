#![allow(clippy::unwrap_used)]
//! Associative edge chain rules on commands and evaluation.

use crate::Session;
use serde_json::json;

fn run(s: &mut Session, command: &str, params: serde_json::Value) -> serde_json::Value {
    s.execute(command, &params).unwrap_or_else(|e| panic!("{command}: {e}"))
}

/// A path saved as one seed and `path_chain_rule: tangent` rebuilds the same tube as listing every
/// edge of the rounded top outline explicitly.
#[test]
fn associative_sweep_path_matches_explicit_edge_list() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 20, "height": 10, "corner": [0, 0, 0], "body_name": "B"}));
    for p in [[0, 0, 5], [40, 0, 5], [0, 20, 5], [40, 20, 5]] {
        run(&mut s, "solid.fillet", json!({"edges": [p], "radius": 4, "tangent_chain": false, "body": "B"}));
    }
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Prof"}));
    run(&mut s, "sketch.circle", json!({"center": [0, 0], "radius": 2, "id": "c"}));
    let explicit: Vec<[f64; 3]> = [[20.0, 0.0, 10.0], [40.0, 10.0, 10.0], [20.0, 20.0, 10.0], [0.0, 10.0, 10.0], [20.0, 0.0, 10.0]]
        .into_iter()
        .chain([[20.0, -4.0, 10.0], [20.0, 0.0, 10.0]])
        .collect();
    run(
        &mut s,
        "solid.sweep",
        json!({
            "sketch": "Prof", "profiles": [0], "path_body": "B",
            "path_edges": explicit.iter().map(|p| json!(p)).collect::<Vec<_>>(),
            "operation": "new", "body_name": "Explicit"
        }),
    );
    let v_explicit = s.model.state().body("Explicit").unwrap().body.volume_at(1e-8).unwrap();
    run(
        &mut s,
        "solid.sweep",
        json!({
            "sketch": "Prof", "profiles": [0], "path_body": "B",
            "path_edges": [[20.0, 0.0, 10.0]],
            "path_chain_rule": "tangent",
            "operation": "new", "body_name": "Associative"
        }),
    );
    let v_assoc = s.model.state().body("Associative").unwrap().body.volume_at(1e-8).unwrap();
    assert!((v_explicit - v_assoc).abs() < 1.0, "explicit {v_explicit} associative {v_assoc}");
}

#[test]
fn fillet_edge_chain_rule_adjacent_expands_on_rebuild() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 20, "width": 20, "height": 10}));
    run(
        &mut s,
        "solid.fillet",
        json!({
            "edges": [[10.0, 0.0, 10.0]],
            "edge_chain_rule": "adjacent",
            "radius": 1,
            "tangent_chain": false
        }),
    );
    let id = s.doc.features.last().unwrap().id;
    assert!(s.model.result(id).unwrap().error.is_none());
}

#[test]
fn fillet_edge_chain_rule_face_edges_expands_box_top_loop_on_rebuild() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 20, "width": 20, "height": 10}));
    run(
        &mut s,
        "solid.fillet",
        json!({
            "edges": [[10.0, 0.0, 10.0]],
            "edge_chain_rule": "face_edges",
            "radius": 1,
            "tangent_chain": false
        }),
    );
    let f = s.doc.features.last().unwrap();
    let id = f.id;
    assert!(s.model.result(id).unwrap().error.is_none());
    let solidcraft_doc::FeatureKind::Fillet { edge_chain_rule, .. } = &f.kind else {
        panic!("{:?}", f.kind);
    };
    assert_eq!(*edge_chain_rule, Some(solidcraft_doc::EdgeChainRule::FaceEdges));
}

/// Feature curves rounds every edge the picked edge's feature made, not just the one picked: the
/// Fillet dialog listed all twelve box edges but the rebuild rounded one (live test, Dec 2026).
#[test]
fn fillet_edge_chain_rule_feature_curves_rounds_every_edge_of_the_feature() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 20, "width": 20, "height": 10, "body_name": "B"}));
    run(&mut s, "solid.fillet", json!({"edges": [[10.0, 0.0, 10.0]], "edge_chain_rule": "feature_curves", "radius": 2, "body": "B"}));
    let id = s.doc.features.last().unwrap().id;
    assert!(s.model.result(id).unwrap().error.is_none());
    let state = s.model.state();
    let body = &state.body("B").unwrap().body;
    // 6 planes + 12 edge rounds + 8 corner patches; one round alone gives 7 faces.
    assert!(body.face_count() > 7 + 11, "all twelve edges rounded: {} faces", body.face_count());
}

#[test]
fn fillet_edge_chain_rule_connected_expands_on_rebuild() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 20, "width": 20, "height": 10}));
    run(
        &mut s,
        "solid.fillet",
        json!({
            "edges": [[10.0, 0.0, 10.0]],
            "edge_chain_rule": "connected",
            "radius": 1,
            "tangent_chain": false
        }),
    );
    let id = s.doc.features.last().unwrap().id;
    assert!(s.model.result(id).unwrap().error.is_none());
}

#[test]
fn shell_face_chain_rule_adjacent_expands_on_rebuild() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 20, "width": 20, "height": 10, "body_name": "B"}));
    run(
        &mut s,
        "solid.shell",
        json!({
            "faces": [[10.0, 0.0, 10.0]],
            "face_chain_rule": "adjacent",
            "thickness": 1,
            "body": "B",
            "tangent_chain": false
        }),
    );
    let id = s.doc.features.last().unwrap().id;
    assert!(s.model.result(id).unwrap().error.is_none());
}

/// Chain tolerances on a command: a value out of range, or not a number, is refused with a
/// message (never a panic); a value in range is saved, and the default angle is saved as none.
#[test]
fn chain_tolerances_are_checked_and_saved() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 20, "width": 20, "height": 10, "body_name": "B"}));
    let fillet = |extra: serde_json::Value| {
        let mut p = json!({"edges": [[10.0, 0.0, 10.0]], "edge_chain_rule": "tangent", "radius": 1, "body": "B"});
        for (k, v) in extra.as_object().unwrap() {
            p[k] = v.clone();
        }
        p
    };
    for bad in [
        json!({"chain_angle_tolerance": -2.0}),
        json!({"chain_angle_tolerance": 0.0}),
        json!({"chain_angle_tolerance": 45.0}),
        json!({"chain_angle_tolerance": 1e300}),
        json!({"chain_angle_tolerance": "5"}),
        json!({"chain_gap_tolerance": 0.0}),
        json!({"chain_gap_tolerance": -0.01}),
        json!({"chain_gap_tolerance": 2.0}),
        json!({"edge_chain_between": [{"start": [10.0, 0.0, 10.0], "end": [20.0, 10.0, 10.0], "rule": "tangent", "options": {"angle_tolerance": 90.0}}]}),
    ] {
        let before = s.doc.features.len();
        assert!(s.execute("solid.fillet", &fillet(bad.clone())).is_err(), "{bad}");
        assert_eq!(s.doc.features.len(), before, "{bad}: nothing added");
    }
    let saved = |s: &Session| match &s.doc.features.last().unwrap().kind {
        solidcraft_doc::FeatureKind::Fillet { edge_chain_options, .. } => *edge_chain_options,
        other => panic!("{other:?}"),
    };
    run(&mut s, "solid.fillet", fillet(json!({"chain_angle_tolerance": 2.0})));
    assert!(saved(&s).is_default(), "the default angle is saved as none");
    run(&mut s, "edit.undo", json!({}));
    run(&mut s, "solid.fillet", fillet(json!({"chain_angle_tolerance": 5.0, "chain_gap_tolerance": 0.02})));
    let o = saved(&s);
    assert_eq!((o.angle_tolerance, o.gap_tolerance), (Some(5.0), Some(0.02)));
    let id = s.doc.features.last().unwrap().id;
    assert!(s.model.result(id).unwrap().error.is_none());
    for bad in [-1.0, 31.0, f64::MAX] {
        let p = json!({"faces": [[10.0, 0.0, 10.0]], "face_chain_rule": "tangent", "thickness": 1, "body": "B", "chain_angle_tolerance": bad});
        assert!(s.execute("solid.shell", &p).is_err(), "{bad}");
    }
}
