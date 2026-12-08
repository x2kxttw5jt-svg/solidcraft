//! Model curves (lines, splines and arcs that belong to no sketch): they are features, they
//! round-trip, and a sweep or loft can follow them. Volumes are the closed forms of a cylinder
//! and a quarter torus.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::f64::consts::PI;

use serde_json::{Value, json};
use solidcraft_doc::curve::ModelCurveDef;
use solidcraft_doc::{FeatureKind, PathEntry, SketchId, SweepRail};

use super::COMMANDS;
use crate::Session;

fn run(s: &mut Session, cmd: &str, p: Value) -> Value {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"))
}

fn fail(s: &mut Session, cmd: &str, p: Value) -> String {
    s.execute(cmd, &p).expect_err(&format!("{cmd} {p} should be refused")).to_string()
}

fn volume(s: &Session, body: &str) -> f64 {
    solidcraft_kernel::measure(&s.world_state().unwrap().body(body).unwrap().body).unwrap().volume
}

fn point(p: [f64; 3]) -> Value {
    json!({"point": p})
}

/// A circle of radius 5 on the XY plane, named `Profile`.
fn circle_on_xy(s: &mut Session) {
    run(s, "sketch.create", json!({"plane": "XY", "name": "Profile"}));
    run(s, "sketch.circle.center", json!({"center": [0, 0], "radius": 5}));
    run(s, "sketch.finish", json!({}));
}

#[test]
fn the_commands_are_on_the_construct_panel() {
    for spec in COMMANDS {
        assert_eq!((spec.tab, spec.panel), ("SOLID", "CONSTRUCT"), "{}", spec.id);
        assert!(spec.contract.is_some(), "{}", spec.id);
    }
}

#[test]
fn a_line_and_a_spline_are_model_features_and_not_sketches() {
    let mut s = Session::default();
    run(&mut s, "curve.line", json!({"start": point([0.0, 0.0, 0.0]), "end": point([0.0, 0.0, 20.0]), "name": "Line1"}));
    run(&mut s, "curve.spline", json!({"name": "Spline1", "points": [point([0.0, 0.0, 0.0]), point([0.0, 10.0, 10.0]), point([0.0, 0.0, 20.0])]}));
    assert!(s.doc.features.iter().all(|f| !matches!(f.kind, FeatureKind::Sketch { .. })));
    match &s.doc.find_feature("Line1").unwrap().kind {
        FeatureKind::ModelCurve { def: ModelCurveDef::Line { .. }, .. } => {}
        other => panic!("line: {other:?}"),
    }
    match &s.doc.find_feature("Spline1").unwrap().kind {
        FeatureKind::ModelCurve { def: ModelCurveDef::Spline { points }, .. } => assert_eq!(points.len(), 3),
        other => panic!("spline: {other:?}"),
    }
    assert!(s.doc.find_feature("Line1").unwrap().kind.is_construction());
    let curves = crate::view::model_curves(&s);
    let line = curves.iter().find(|(_, name, _, _, _, _)| name == "Line1").unwrap();
    assert_eq!(line.2.len(), 2);
    assert!((line.2[0].x).abs() < 1e-9 && (line.2[0].y).abs() < 1e-9 && (line.2[0].z).abs() < 1e-9);
    assert!((line.2[1].z - 20.0).abs() < 1e-9 && (line.2[1].x).abs() < 1e-9 && (line.2[1].y).abs() < 1e-9);
    let spline = curves.iter().find(|(_, name, _, _, _, _)| name == "Spline1").unwrap();
    // The fit spline passes through its middle point, off the straight line between the ends.
    assert!(spline.2.iter().any(|p| (p.y - 10.0).abs() < 1e-6 && (p.z - 10.0).abs() < 1e-6), "{:?}", spline.2);
    let reopened = Session::new(solidcraft_doc::Document::from_json(&s.doc.to_json()).unwrap());
    assert!(matches!(reopened.doc.find_feature("Spline1").unwrap().kind, FeatureKind::ModelCurve { def: ModelCurveDef::Spline { .. }, .. }));
}

#[test]
fn a_circle_swept_along_a_model_line_is_a_cylinder() {
    let mut s = Session::default();
    circle_on_xy(&mut s);
    run(&mut s, "curve.line", json!({"start": point([0.0, 0.0, 0.0]), "end": point([0.0, 0.0, 20.0]), "name": "Line1"}));
    run(&mut s, "solid.sweep", json!({"sketch": "Profile", "path_curves": ["Line1"], "operation": "new", "body_name": "Rod"}));
    let want = 500.0 * PI;
    let built = volume(&s, "Rod");
    assert!((built - want).abs() < 1e-4 * want, "volume {built} vs {want}");
    match &s.doc.features.iter().find(|f| matches!(f.kind, FeatureKind::Sweep { .. })).unwrap().kind {
        FeatureKind::Sweep { path, path_sketch, .. } => {
            let id = s.doc.find_feature("Line1").unwrap().id;
            assert_eq!(path, &vec![PathEntry::OfModelCurve { model_curve: id }]);
            assert_eq!(*path_sketch, SketchId(0));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn circles_lofted_along_a_model_arc_make_a_quarter_torus() {
    let mut s = Session::default();
    for (name, origin, x_dir) in [("Start", [20.0, 0.0, 0.0], [1.0, 0.0, 0.0]), ("End", [0.0, 20.0, 0.0], [0.0, 1.0, 0.0])] {
        run(&mut s, "sketch.create", json!({"name": name, "plane": {"origin": origin, "x_dir": x_dir, "y_dir": [0.0, 0.0, 1.0]}}));
        run(&mut s, "sketch.circle.center", json!({"center": [0.0, 0.0], "radius": 5.0}));
        run(&mut s, "sketch.finish", json!({}));
    }
    let h = 20.0 * std::f64::consts::FRAC_1_SQRT_2;
    run(
        &mut s,
        "curve.arc",
        json!({"name": "Bend", "start": point([20.0, 0.0, 0.0]), "through": point([h, h, 0.0]), "end": point([0.0, 20.0, 0.0])}),
    );
    run(
        &mut s,
        "solid.loft",
        json!({"sections": [{"sketch": "Start"}, {"sketch": "End"}], "centerline": {"model_curves": ["Bend"]}, "operation": "new", "body_name": "Elbow"}),
    );
    // pi r^2 * (pi R / 2) = 250 pi^2, the quarter torus of tube radius 5 and path radius 20.
    let want = 250.0 * PI * PI;
    let built = volume(&s, "Elbow");
    assert!((built - want).abs() < 1e-3 * want, "volume {built} vs {want}");
    let id = s.doc.find_feature("Bend").unwrap().id;
    match &s.doc.features.iter().find(|f| matches!(f.kind, FeatureKind::Loft { .. })).unwrap().kind {
        FeatureKind::Loft { centerline, .. } => {
            assert_eq!(centerline, &Some(SweepRail { sketch: SketchId(0), curves: vec![PathEntry::OfModelCurve { model_curve: id }] }));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_spline_that_leaves_the_plane_is_a_loft_rail() {
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Low"}));
    run(&mut s, "sketch.circle.center", json!({"center": [0.0, 0.0], "radius": 5.0}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "sketch.create", json!({"name": "High", "plane": {"origin": [0.0, 0.0, 20.0], "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 1.0, 0.0]}}));
    run(&mut s, "sketch.circle.center", json!({"center": [0.0, 0.0], "radius": 5.0}));
    run(&mut s, "sketch.finish", json!({}));
    // From a point on the lower circle, out of the plane, and back to the matching point on the upper circle.
    run(&mut s, "curve.spline", json!({"name": "Guide", "points": [point([5.0, 0.0, 0.0]), point([5.0, 10.0, 10.0]), point([5.0, 0.0, 20.0])]}));
    run(
        &mut s,
        "solid.loft",
        json!({"sections": [{"sketch": "Low"}, {"sketch": "High"}], "rails": [{"model_curves": ["Guide"]}], "operation": "new", "body_name": "Bowed"}),
    );
    let straight = {
        let mut plain = Session::default();
        run(&mut plain, "sketch.create", json!({"plane": "XY", "name": "Low"}));
        run(&mut plain, "sketch.circle.center", json!({"center": [0.0, 0.0], "radius": 5.0}));
        run(&mut plain, "sketch.finish", json!({}));
        run(
            &mut plain,
            "sketch.create",
            json!({"name": "High", "plane": {"origin": [0.0, 0.0, 20.0], "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 1.0, 0.0]}}),
        );
        run(&mut plain, "sketch.circle.center", json!({"center": [0.0, 0.0], "radius": 5.0}));
        run(&mut plain, "sketch.finish", json!({}));
        run(&mut plain, "solid.loft", json!({"sections": [{"sketch": "Low"}, {"sketch": "High"}], "operation": "new", "body_name": "Tube"}));
        volume(&plain, "Tube")
    };
    let bowed = volume(&s, "Bowed");
    // The rail leaves the straight generator, so the loft is not the cylinder between the circles.
    assert!(bowed.is_finite() && bowed > 0.0, "{bowed}");
    assert!((bowed - straight).abs() > 1.0, "rail loft {bowed} should differ from the straight loft {straight}");
}

#[test]
fn a_line_of_no_length_and_a_short_spline_are_refused() {
    let mut s = Session::default();
    let line = fail(&mut s, "curve.line", json!({"start": point([0.0, 0.0, 0.0]), "end": point([0.0, 0.0, 0.0])}));
    assert!(line.contains("length") || line.contains("different"), "{line}");
    let spline = fail(&mut s, "curve.spline", json!({"points": [point([0.0, 0.0, 0.0]), point([1.0, 0.0, 0.0])]}));
    assert!(spline.contains("3"), "{spline}");
    assert!(s.doc.features.is_empty());
}

#[test]
fn model_curve_colour_round_trips_and_resets() {
    let mut s = Session::default();
    run(&mut s, "curve.line", json!({"start": point([0.0, 0.0, 0.0]), "end": point([0.0, 0.0, 10.0]), "name": "Line1", "color": [200, 40, 80]}));
    match &s.doc.find_feature("Line1").unwrap().kind {
        FeatureKind::ModelCurve { color: Some(c), .. } => assert_eq!(*c, [200, 40, 80]),
        other => panic!("{other:?}"),
    }
    let reopened = Session::new(solidcraft_doc::Document::from_json(&s.doc.to_json()).unwrap());
    match &reopened.doc.find_feature("Line1").unwrap().kind {
        FeatureKind::ModelCurve { color: Some(c), .. } => assert_eq!(*c, [200, 40, 80]),
        other => panic!("reopen: {other:?}"),
    }
    run(&mut s, "curve.set_color", json!({"feature": "Line1", "color": null}));
    assert!(matches!(&s.doc.find_feature("Line1").unwrap().kind, FeatureKind::ModelCurve { color: None, .. }));
    let after: Value = serde_json::from_str(&s.doc.to_json()).unwrap();
    let row = after["features"].as_array().unwrap().iter().find(|f| f.get("name") == Some(&json!("Line1"))).unwrap();
    assert!(row.get("color").is_none(), "reset colour stays omitted: {row}");
    let id = s.doc.find_feature("Line1").unwrap().id;
    run(&mut s, "curve.set_color", json!({"features": [{"id": id}], "color": [1, 2, 3]}));
    match &s.doc.find_feature("Line1").unwrap().kind {
        FeatureKind::ModelCurve { color: Some(c), .. } => assert_eq!(*c, [1, 2, 3]),
        other => panic!("{other:?}"),
    }
    let mut plain = Session::default();
    run(&mut plain, "curve.line", json!({"start": point([0.0, 0.0, 0.0]), "end": point([1.0, 0.0, 0.0]), "name": "Plain"}));
    let legacy: Value = serde_json::from_str(&plain.doc.to_json()).unwrap();
    let row = legacy["features"].as_array().unwrap().first().unwrap();
    assert!(row.get("color").is_none(), "curves without an override omit colour: {row}");
}

#[test]
fn model_curve_line_style_round_trips() {
    let mut s = Session::default();
    run(&mut s, "curve.line", json!({"start": point([0.0, 0.0, 0.0]), "end": point([0.0, 0.0, 5.0]), "name": "Styled"}));
    run(&mut s, "curve.set_color", json!({"feature": "Styled", "line_style": "dashed", "stroke_weight": "thick"}));
    match &s.doc.find_feature("Styled").unwrap().kind {
        FeatureKind::ModelCurve { line_style: Some(solidcraft_sketch::CurveLineStyle::Dashed), stroke_weight: Some(w), .. } => {
            assert_eq!(*w, solidcraft_sketch::CurveStrokeWeight::Thick);
        }
        other => panic!("{other:?}"),
    }
    let reopened = Session::new(solidcraft_doc::Document::from_json(&s.doc.to_json()).unwrap());
    match &reopened.doc.find_feature("Styled").unwrap().kind {
        FeatureKind::ModelCurve { line_style: Some(solidcraft_sketch::CurveLineStyle::Dashed), .. } => {}
        other => panic!("reopen: {other:?}"),
    }
    run(&mut s, "curve.set_color", json!({"feature": "Styled", "line_style": null, "stroke_weight": null}));
    assert!(matches!(&s.doc.find_feature("Styled").unwrap().kind, FeatureKind::ModelCurve { line_style: None, stroke_weight: None, .. }));
}

/// A helix about an axis from its base: it starts a radius from the axis and climbs the given
/// turns of the given pitch; a number is a radius as well as text, and wrong types are refused.
#[test]
fn a_helix_climbs_its_turns_at_its_radius() {
    let mut s = Session::default();
    run(
        &mut s,
        "curve.helix",
        json!({"base": point([0.0, 0.0, 0.0]), "axis_point": point([0.0, 0.0, 10.0]), "radius": 10, "pitch": "5 mm", "turns": 2, "name": "Coil"}),
    );
    let st = s.world_state().unwrap();
    let c = st.model_curves.iter().find(|c| c.name == "Coil").unwrap();
    let (first, last) = (c.samples[0], *c.samples.last().unwrap());
    assert!((first.x.hypot(first.y) - 10.0).abs() < 1e-6 && first.z.abs() < 1e-9, "{first:?}");
    assert!((last.x.hypot(last.y) - 10.0).abs() < 1e-6 && (last.z - 10.0).abs() < 1e-6, "{last:?}");
    let doc = s.doc.clone();
    for bad in [json!({"radius": [1]}), json!({"clockwise": "yes"}), json!({"pitch": true})] {
        let mut p = json!({"base": point([0.0, 0.0, 0.0]), "axis_point": point([0.0, 0.0, 10.0]), "radius": 10, "pitch": 5, "turns": 2});
        for (k, v) in bad.as_object().unwrap() {
            p[k] = v.clone();
        }
        fail(&mut s, "curve.helix", p);
        assert_eq!(s.doc, doc);
    }
}

/// A circle swept along a model helix follows it exactly, by the screw motion that traces it:
/// the coil's volume is 2π · turns · the circle's area · its distance from the axis (true of a
/// section on a plane through the axis), closer than a sweep along the helix's samples comes,
/// and it reaches exactly the helix's radius and height plus the circle's.
#[test]
fn a_circle_swept_along_a_model_helix_is_an_exact_coil() {
    let mut s = Session::default();
    run(
        &mut s,
        "curve.helix",
        json!({"base": point([0.0, 0.0, 0.0]), "axis_point": point([0.0, 0.0, 10.0]), "radius": 10, "pitch": 5, "turns": 2, "name": "Coil"}),
    );
    // On the XZ plane (sketch y = −Z) at the helix's start, (10, 0, 0).
    run(&mut s, "sketch.create", json!({"plane": "XZ", "name": "Wire"}));
    run(&mut s, "sketch.circle.center", json!({"center": [10, 0], "radius": 1}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.sweep", json!({"sketch": "Wire", "path_curves": ["Coil"], "operation": "new", "body_name": "Spring"}));
    let want = 2.0 * PI * 2.0 * PI * 10.0;
    let m = solidcraft_kernel::measure(&s.world_state().unwrap().body("Spring").unwrap().body).unwrap();
    assert!((m.volume - want).abs() < 2e-4 * want, "volume {} vs {want}", m.volume);
    for (got, want) in
        [(m.bbox.min.x, -11.0), (m.bbox.max.x, 11.0), (m.bbox.min.y, -11.0), (m.bbox.max.y, 11.0), (m.bbox.min.z, -1.0), (m.bbox.max.z, 11.0)]
    {
        assert!((got - want).abs() < 1e-3, "{:?}", m.bbox);
    }
}

/// A quarter turn of helix swept from either end gives the same coil, which turns the helix's
/// way: anticlockwise about +Z from +X towards +Y, clockwise towards −Y.
#[test]
fn a_helix_sweep_runs_from_the_end_nearest_the_profile_and_keeps_its_hand() {
    for clockwise in [false, true] {
        for at_top in [false, true] {
            let mut s = Session::default();
            run(
                &mut s,
                "curve.helix",
                json!({"base": point([0.0, 0.0, 0.0]), "axis_point": point([0.0, 0.0, 10.0]), "radius": 10, "height": 10, "turns": 0.25,
                       "clockwise": clockwise, "name": "Coil"}),
            );
            let side = if clockwise { -1.0 } else { 1.0 };
            // The start (10, 0, 0) on XZ (sketch y = −Z); the end (0, ±10, 10) on YZ (sketch x = +Y, y = +Z).
            let (plane, center) = if at_top { ("YZ", [10.0 * side, 10.0]) } else { ("XZ", [10.0, 0.0]) };
            run(&mut s, "sketch.create", json!({"plane": plane, "name": "Wire"}));
            run(&mut s, "sketch.circle.center", json!({"center": center, "radius": 1}));
            run(&mut s, "sketch.finish", json!({}));
            run(&mut s, "solid.sweep", json!({"sketch": "Wire", "path_curves": ["Coil"], "operation": "new", "body_name": "Spring"}));
            let m = solidcraft_kernel::measure(&s.world_state().unwrap().body("Spring").unwrap().body).unwrap();
            let want = 0.5 * PI * 10.0 * PI;
            assert!((m.volume - want).abs() < 2e-4 * want, "clockwise {clockwise} top {at_top}: volume {} vs {want}", m.volume);
            let (y_lo, y_hi) = if clockwise { (-11.0, 0.0) } else { (0.0, 11.0) };
            for (got, want) in
                [(m.bbox.min.x, 0.0), (m.bbox.max.x, 11.0), (m.bbox.min.y, y_lo), (m.bbox.max.y, y_hi), (m.bbox.min.z, -1.0), (m.bbox.max.z, 11.0)]
            {
                assert!((got - want).abs() < 1e-3, "clockwise {clockwise} top {at_top}: {:?}", m.bbox);
            }
        }
    }
}
