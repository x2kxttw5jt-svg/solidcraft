//! Body-edge quadrant snap points stay in the engine but only wake under the curve-window filter.

use cad_values::Vec3;
use serde_json::json;
use solidcraft_engine::geom::prelude::*;
use solidcraft_engine::snap::SnapKind;

use crate::scenario::Harness;

fn plate_with_rim() -> Harness {
    let mut h = Harness::new();
    h.app.home.open = false;
    h.app.set_origin_shown(false);
    h.app.ui.show_browser = false;
    h.app.run("solid.box", json!({"length": 60, "width": 40, "height": 10})).unwrap();
    h.app
        .run(
            "solid.cylinder",
            json!({"radius": 4, "height": 12, "base": [45, 20, -1], "operation": "cut"}),
        )
        .unwrap();
    h.app.run("select.clear", json!({})).unwrap();
    h.app.cam.distance = 220.0;
    h.settle();
    h
}

/// On a full circle edge, quadrant points wake only while a standalone curve window has the snap
/// filter up and Quadrant turned on.
#[test]
fn a_body_circle_edge_offers_quadrants_under_the_snap_filter() {
    let mut h = plate_with_rim();
    h.app.start("curve.line");
    h.frames(2);
    assert!(crate::snap_filter::active(&h.app));
    crate::snap_filter::set(&mut h.app, "quadrant", true);
    let quadrant = Vec3::new(49.0, 20.0, 10.0);
    h.step(&json!({ "move": { "world": [quadrant.x, quadrant.y, quadrant.z] } })).unwrap();
    assert!(
        crate::snap_wake::shown(&h.app).iter().any(|(_, p)| p.kind == SnapKind::Quadrant && p.at.dist(quadrant) < 1e-6),
        "woken {:?}, shown {:?}",
        h.app.viewport.woken,
        crate::snap_wake::shown(&h.app)
    );
}

/// Measure and a model view without the curve snap filter do not wake body-edge quadrants.
#[test]
fn body_circle_quadrants_do_not_wake_in_measure_or_without_the_snap_filter() {
    let quadrant = Vec3::new(49.0, 20.0, 10.0);
    let mut h = plate_with_rim();
    h.app.start("inspect.measure");
    h.step(&json!({ "move": { "world": [quadrant.x, quadrant.y, quadrant.z] } })).unwrap();
    assert!(
        !h.app.viewport.woken.points.iter().any(|p| p.kind == SnapKind::Quadrant),
        "Measure must not wake quadrants: {:?}",
        h.app.viewport.woken
    );
    assert!(
        h.app.viewport.woken.points.iter().any(|p| p.kind == SnapKind::Centre),
        "the rim still wakes its centre: {:?}",
        h.app.viewport.woken
    );

    h.app.dialog = None;
    h.frames(2);
    assert!(!crate::snap_filter::active(&h.app));
    h.step(&json!({ "move": { "world": [quadrant.x, quadrant.y, quadrant.z] } })).unwrap();
    assert!(
        !h.app.viewport.woken.points.iter().any(|p| p.kind == SnapKind::Quadrant),
        "without the filter nothing wakes quadrants: {:?}",
        h.app.viewport.woken
    );
}