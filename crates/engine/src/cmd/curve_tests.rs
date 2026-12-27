//! Model curves (lines, splines and arcs that belong to no sketch): they are features, they
//! round-trip, and a sweep or loft can follow them. Volumes are the closed forms of a cylinder
//! and a quarter torus.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::f64::consts::PI;

use cad_geom::det::DetMath;
use serde_json::{Value, json};
use solidcraft_doc::curve::ModelCurveDef;
use solidcraft_doc::{FeatureKind, PathEntry, SketchId, SweepRail};
use solidcraft_geom::prelude::*;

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
fn the_commands_are_on_the_create_panel() {
    for spec in COMMANDS {
        assert_eq!((spec.tab, spec.panel), ("SOLID", "CREATE"), "{}", spec.id);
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
    assert!((first.x.det_hypot(first.y) - 10.0).abs() < 1e-6 && first.z.abs() < 1e-9, "{first:?}");
    assert!((last.x.det_hypot(last.y) - 10.0).abs() < 1e-6 && (last.z - 10.0).abs() < 1e-6, "{last:?}");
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

/// A 10 mm block `A` at the origin and a 2 × 2 × 20 bar `B` standing through it, kept apart.
fn block_and_bar(s: &mut Session) {
    run(s, "solid.box", json!({"length": 10, "width": 10, "height": 10, "corner": [0, 0, 0], "body_name": "A"}));
    run(s, "solid.box", json!({"length": 2, "width": 2, "height": 20, "corner": [4, 4, -5], "body_name": "B", "operation": "new"}));
}

fn curves_of(s: &Session, name: &str) -> Vec<solidcraft_doc::curve::SolvedModelCurve> {
    s.model.state().model_curves.iter().filter(|c| c.name == name).cloned().collect()
}

fn points_of(s: &Session, name: &str) -> Vec<[f64; 3]> {
    s.model
        .state()
        .construct
        .iter()
        .filter(|c| c.name == name)
        .filter_map(|c| match c.geom {
            solidcraft_doc::construct::ConstructGeom::Point(p) => Some([p.x, p.y, p.z]),
            _ => None,
        })
        .collect()
}

#[test]
fn two_bodies_meet_in_curves_on_both() {
    let mut s = Session::default();
    block_and_bar(&mut s);
    run(&mut s, "curve.intersection", json!({"entity_bodies": ["A"], "tool_bodies": ["B"], "name": "Meet"}));
    let curves = curves_of(&s, "Meet");
    // The bar leaves the block through its top and its bottom: two closed squares.
    assert_eq!(curves.len(), 2, "{curves:?}");
    for c in &curves {
        let z = c.samples[0].z;
        assert!(z.abs() < 1e-6 || (z - 10.0).abs() < 1e-6, "{z}");
        for p in &c.samples {
            assert!((p.z - z).abs() < 1e-6 && (4.0 - 1e-6..=6.0 + 1e-6).contains(&p.x) && (4.0 - 1e-6..=6.0 + 1e-6).contains(&p.y), "{p:?}");
        }
    }
    // Kept separate, each square is its four sides.
    run(&mut s, "curve.intersection", json!({"entity_bodies": ["A"], "tool_bodies": ["B"], "separate": true, "name": "Sides"}));
    assert_eq!(curves_of(&s, "Sides").len(), 8);
}

#[test]
fn a_face_meets_a_plane_and_several_tool_bodies() {
    let mut s = Session::default();
    block_and_bar(&mut s);
    run(&mut s, "construct.plane.offset", json!({"base": "XY", "offset": 3, "name": "Low"}));
    // The front face (y = 0) of the block across the plane z = 3: one straight line along it.
    run(&mut s, "curve.intersection", json!({"entities": [{"face": [5, 0, 5]}], "tools": ["Low"], "name": "Cut"}));
    let cut = curves_of(&s, "Cut");
    assert_eq!(cut.len(), 1, "{cut:?}");
    let (a, b) = (cut[0].samples[0], *cut[0].samples.last().unwrap());
    let xs = [a.x.min(b.x), a.x.max(b.x)];
    assert!(xs[0].abs() < 1e-6 && (xs[1] - 10.0).abs() < 1e-6 && (a.z - 3.0).abs() < 1e-6 && a.y.abs() < 1e-6, "{a:?} {b:?}");
    // A second tool body: the bar and a slab across the block's top face.
    run(&mut s, "solid.box", json!({"length": 20, "width": 2, "height": 2, "corner": [-5, 1, 9], "body_name": "C", "operation": "new"}));
    run(&mut s, "curve.intersection", json!({"entities": [{"face": [1, 8, 10]}], "tool_bodies": ["B", "C"], "name": "Top"}));
    assert_eq!(curves_of(&s, "Top").len(), 2, "{:?}", curves_of(&s, "Top"));
}

#[test]
fn a_face_lying_in_the_plane_gives_its_edges() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 10, "width": 6, "height": 4, "corner": [0, 0, 0], "body_name": "A"}));
    // The bottom face lies in XY: the plane meets it along its four edges, one closed loop.
    run(&mut s, "curve.intersection", json!({"entity_bodies": ["A"], "tools": ["XY"], "name": "Rim"}));
    let rim = curves_of(&s, "Rim");
    assert_eq!(rim.len(), 1, "{rim:?}");
    assert!(rim[0].samples.iter().all(|p| p.z.abs() < 1e-6), "{rim:?}");
    let (xs, ys): (Vec<f64>, Vec<f64>) = rim[0].samples.iter().map(|p| (p.x, p.y)).unzip();
    assert!(xs.iter().any(|x| (x - 10.0).abs() < 1e-6) && ys.iter().any(|y| (y - 6.0).abs() < 1e-6), "{rim:?}");
    // A side face whose bottom edge lies in XY: that edge alone.
    run(&mut s, "curve.intersection", json!({"entities": [{"face": [5, 0, 2]}], "tools": ["XY"], "name": "Foot"}));
    let foot = curves_of(&s, "Foot");
    assert_eq!(foot.len(), 1, "{foot:?}");
    assert!(foot[0].samples.iter().all(|p| p.z.abs() < 1e-6 && p.y.abs() < 1e-6), "{foot:?}");
}

#[test]
fn an_edge_crosses_a_body_in_points() {
    let mut s = Session::default();
    block_and_bar(&mut s);
    // The bar's edge at x = y = 4 runs from z = -5 to 15 through the block's bottom and top.
    run(&mut s, "curve.intersection", json!({"entities": [{"edge": [4, 4, 12]}], "tool_bodies": ["A"], "name": "Hits"}));
    let mut zs: Vec<f64> = points_of(&s, "Hits").iter().map(|p| p[2]).collect();
    zs.sort_by(f64::total_cmp);
    assert_eq!(zs.len(), 2, "{zs:?}");
    assert!(zs[0].abs() < 1e-6 && (zs[1] - 10.0).abs() < 1e-6, "{zs:?}");
    assert!(points_of(&s, "Hits").iter().all(|p| (p[0] - 4.0).abs() < 1e-6 && (p[1] - 4.0).abs() < 1e-6));
    // Across a plane, one point.
    run(&mut s, "construct.plane.offset", json!({"base": "XY", "offset": 7, "name": "Mid"}));
    run(&mut s, "curve.intersection", json!({"entities": [{"edge": [4, 4, 12]}], "tools": ["Mid"], "name": "Through"}));
    let p = points_of(&s, "Through");
    assert!(p.len() == 1 && (p[0][2] - 7.0).abs() < 1e-6, "{p:?}");
}

#[test]
fn model_curves_cross_bodies_and_planes_in_points() {
    let mut s = Session::default();
    block_and_bar(&mut s);
    // A 3D line straight down through the block, and a spline across it at mid height.
    run(&mut s, "curve.line", json!({"start": point([2.0, 2.0, 20.0]), "end": point([2.0, 2.0, -20.0]), "name": "Down"}));
    run(&mut s, "curve.spline", json!({"name": "Across", "points": [point([-5.0, 3.0, 5.0]), point([5.0, 6.0, 5.0]), point([15.0, 3.0, 5.0])]}));
    run(&mut s, "curve.intersection", json!({"entities": [{"model_curve": "Down"}], "tool_bodies": ["A"], "name": "DownHits"}));
    let mut zs: Vec<f64> = points_of(&s, "DownHits").iter().map(|p| p[2]).collect();
    zs.sort_by(f64::total_cmp);
    assert!(zs.len() == 2 && zs[0].abs() < 1e-6 && (zs[1] - 10.0).abs() < 1e-6, "{zs:?}");
    // The spline leaves the block through its two side faces x = 0 and x = 10, exactly.
    run(&mut s, "curve.intersection", json!({"entity_bodies": ["A"], "tools": [{"model_curve": "Across"}], "name": "AcrossHits"}));
    let mut xs: Vec<f64> = points_of(&s, "AcrossHits").iter().map(|p| p[0]).collect();
    xs.sort_by(f64::total_cmp);
    assert!(xs.len() == 2 && xs[0].abs() < 1e-6 && (xs[1] - 10.0).abs() < 1e-6, "{xs:?}");
    // A curve of an intersection is an input too: the square on the block's top crosses the
    // plane x = 5 in two points.
    run(&mut s, "curve.intersection", json!({"entities": [{"face": [1, 1, 10]}], "tool_bodies": ["B"], "name": "Ring"}));
    run(&mut s, "construct.plane.offset", json!({"base": "YZ", "offset": 5, "name": "Half"}));
    run(&mut s, "curve.intersection", json!({"entities": [{"model_curve": "Ring"}], "tools": ["Half"], "name": "RingHits"}));
    let p = points_of(&s, "RingHits");
    assert!(p.len() == 2 && p.iter().all(|q| (q[0] - 5.0).abs() < 1e-6 && (q[2] - 10.0).abs() < 1e-6), "{p:?}");
    // A curve that is not one, and two curves, are refused.
    assert!(fail(&mut s, "curve.intersection", json!({"entities": [{"model_curve": "A"}], "tool_bodies": ["B"]})).contains("not a model curve"));
    assert!(
        fail(&mut s, "curve.intersection", json!({"entities": [{"model_curve": "Down"}], "tools": [{"model_curve": "Across"}]}))
            .contains("both curves")
    );
}

#[test]
fn an_intersection_without_both_sides_or_of_two_planes_is_refused() {
    let mut s = Session::default();
    block_and_bar(&mut s);
    assert!(fail(&mut s, "curve.intersection", json!({"tool_bodies": ["A"]})).contains("entities"));
    assert!(fail(&mut s, "curve.intersection", json!({"entity_bodies": ["A"]})).contains("tools"));
    assert!(fail(&mut s, "curve.intersection", json!({"entity_bodies": ["Nope"], "tool_bodies": ["A"]})).contains("Nope"));
    assert!(fail(&mut s, "curve.intersection", json!({"entities": ["XY"], "tools": ["XZ"]})).contains("two planes"));
    // Far apart, nothing meets.
    run(&mut s, "solid.box", json!({"length": 1, "width": 1, "height": 1, "corner": [50, 50, 50], "body_name": "Far", "operation": "new"}));
    assert!(fail(&mut s, "curve.intersection", json!({"entity_bodies": ["A"], "tool_bodies": ["Far"]})).contains("do not meet"));
}

#[test]
fn an_intersection_round_trips() {
    let mut s = Session::default();
    block_and_bar(&mut s);
    run(&mut s, "curve.intersection", json!({"entity_bodies": ["A"], "tool_bodies": ["B"], "name": "Meet"}));
    let saved = s.doc.to_json();
    assert!(saved.contains("\"intersection\""), "{saved}");
    let reopened = Session::new(solidcraft_doc::Document::from_json(&saved).unwrap());
    assert_eq!(curves_of(&reopened, "Meet").len(), 2);
    assert!(matches!(reopened.doc.find_feature("Meet").unwrap().kind, FeatureKind::ModelCurve { def: ModelCurveDef::Intersection { .. }, .. }));
}

/// The end of the model line `name`.
fn line_end(s: &Session, name: &str) -> cad_values::Vec3 {
    match curves_of(s, name).first().map(|c| c.shape.clone()) {
        Some(solidcraft_doc::curve::CurveShape::Line { b, .. }) => b,
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn a_point_along_a_curve_keeps_its_arc_length_or_its_fraction_from_either_end() {
    let mut s = Session::default();
    // A half circle of radius 10 round the origin, from +X through +Y to -X.
    let half = |s: &mut Session, r: f64| {
        let id = s.doc.find_feature("Half").map(|f| f.id);
        let def = ModelCurveDef::Arc {
            start: solidcraft_doc::construct::GeoRef::Point { p: cad_values::Vec3::new(r, 0.0, 0.0) },
            through: solidcraft_doc::construct::GeoRef::Point { p: cad_values::Vec3::new(0.0, r, 0.0) },
            end: solidcraft_doc::construct::GeoRef::Point { p: cad_values::Vec3::new(-r, 0.0, 0.0) },
        };
        match id {
            None => {
                run(
                    s,
                    "curve.arc",
                    json!({"name": "Half", "start": point([r, 0.0, 0.0]), "through": point([0.0, r, 0.0]), "end": point([-r, 0.0, 0.0])}),
                );
            }
            Some(id) => {
                if let FeatureKind::ModelCurve { def: d, .. } = &mut s.doc_mut().feature_mut(id).unwrap().kind {
                    *d = def;
                }
                s.refresh();
            }
        }
    };
    half(&mut s, 10.0);
    let arc = s.doc.find_feature("Half").unwrap().id;
    let on = |extra: Value| {
        let mut v = json!({"type": "on_curve", "of": {"type": "model_curve", "feature": arc}, "t": 0.25});
        v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        v
    };
    run(&mut s, "curve.line", json!({"name": "ByLength", "start": point([0.0, 0.0, 5.0]), "end": on(json!({"length": 10.0}))}));
    run(&mut s, "curve.line", json!({"name": "FromEnd", "start": point([0.0, 0.0, 5.0]), "end": on(json!({"from_end": true}))}));
    run(
        &mut s,
        "curve.line",
        json!({"name": "LengthFromEnd", "start": point([0.0, 0.0, 5.0]), "end": on(json!({"length": 10.0, "from_end": true}))}),
    );
    run(&mut s, "curve.line", json!({"name": "PastEnd", "start": point([0.0, 0.0, 5.0]), "end": on(json!({"length": 1000.0}))}));
    let near = |p: cad_values::Vec3, q: [f64; 3]| (p.x - q[0]).abs() < 1e-6 && (p.y - q[1]).abs() < 1e-6 && (p.z - q[2]).abs() < 1e-6;
    // 10 mm round a radius of 10 is one radian; a quarter from the end is three quarters round.
    let at = |r: f64, angle: f64| [r * angle.det_cos(), r * angle.det_sin(), 0.0];
    assert!(near(line_end(&s, "ByLength"), at(10.0, 1.0)), "{:?}", line_end(&s, "ByLength"));
    assert!(near(line_end(&s, "FromEnd"), at(10.0, 0.75 * PI)), "{:?}", line_end(&s, "FromEnd"));
    assert!(near(line_end(&s, "LengthFromEnd"), at(10.0, PI - 1.0)), "{:?}", line_end(&s, "LengthFromEnd"));
    assert!(near(line_end(&s, "PastEnd"), [-10.0, 0.0, 0.0]), "{:?}", line_end(&s, "PastEnd"));
    // Twice the radius: still 10 mm round (half a radian), and still three quarters round.
    half(&mut s, 20.0);
    assert!(near(line_end(&s, "ByLength"), at(20.0, 0.5)), "{:?}", line_end(&s, "ByLength"));
    assert!(near(line_end(&s, "FromEnd"), at(20.0, 0.75 * PI)), "{:?}", line_end(&s, "FromEnd"));
    // A negative length is refused in words.
    let refused = fail(&mut s, "curve.line", json!({"start": point([0.0, 0.0, 5.0]), "end": on(json!({"length": -1.0}))}));
    assert!(refused.contains("0 or more"), "{refused}");
}

/// What a curve is shown with, as the design holds it: colour, line type, weight and marks.
type Look = (Option<[u8; 3]>, Option<solidcraft_sketch::CurveLineStyle>, Option<solidcraft_sketch::CurveStrokeWeight>, solidcraft_sketch::CurveMarks);

/// The curves of every kind this test makes: model ones by name, curves of the 2D sketch
/// `sketch` and 3D curves of the curve set `set`, by id.
struct Curves {
    model: Vec<&'static str>,
    sketch: u64,
    sketch_curves: Vec<String>,
    set: u64,
    wires: Vec<String>,
}

impl Curves {
    fn looks(&self, s: &Session) -> Vec<Look> {
        let mut out = Vec::new();
        for name in &self.model {
            match &s.doc.find_feature(name).unwrap().kind {
                FeatureKind::ModelCurve { color, line_style, stroke_weight, marks, .. } => out.push((*color, *line_style, *stroke_weight, *marks)),
                other => panic!("{name}: {other:?}"),
            }
        }
        let sk = s.doc.sketch(self.sketch).unwrap();
        for id in &self.sketch_curves {
            let c = &sk.curves[sk.curve_index(id).unwrap()];
            out.push((c.color, c.line_style, c.stroke(), c.marks));
        }
        let sk = s.doc.sketch(self.set).unwrap();
        for id in &self.wires {
            let w = &sk.wires[sk.wire_index(id).unwrap()];
            out.push((w.color, w.line_style, w.stroke_weight, w.marks));
        }
        out
    }

    /// A call of `curve.set_color` that names every one of them.
    fn call(&self, look: Value) -> Value {
        let mut p = look;
        p["features"] = json!(self.model);
        p["curves"] = json!(
            self.sketch_curves
                .iter()
                .map(|c| json!({"sketch": self.sketch, "curve": c}))
                .chain(self.wires.iter().map(|w| json!({"sketch": self.set, "curve": w})))
                .collect::<Vec<_>>()
        );
        p
    }
}

/// One of every kind of curve: a model line, arc, spline, helix and intersection curve, a
/// line, arc, circle and spline of a 2D sketch, and a 3D curve of a curve set.
fn every_kind_of_curve(s: &mut Session) -> Curves {
    block_and_bar(s);
    run(s, "curve.line", json!({"name": "Line1", "start": point([0.0, 0.0, 20.0]), "end": point([30.0, 0.0, 20.0])}));
    run(
        s,
        "curve.arc",
        json!({"name": "Arc1", "start": point([0.0, 0.0, 30.0]), "through": point([5.0, 5.0, 30.0]), "end": point([10.0, 0.0, 30.0])}),
    );
    run(s, "curve.spline", json!({"name": "Spline1", "points": [point([0.0, 0.0, 40.0]), point([5.0, 8.0, 40.0]), point([10.0, 0.0, 41.0])]}));
    run(
        s,
        "curve.helix",
        json!({"name": "Helix1", "base": point([40.0, 0.0, 0.0]), "axis_point": point([40.0, 0.0, 10.0]), "radius": 4, "pitch": 5, "turns": 2}),
    );
    run(s, "curve.intersection", json!({"name": "Meet1", "entity_bodies": ["A"], "tool_bodies": ["B"]}));
    run(s, "sketch.create", json!({"plane": "XY", "name": "Flat"}));
    let sketch = s.active_sketch.unwrap();
    let mut sketch_curves = Vec::new();
    for (cmd, p) in [
        ("sketch.line", json!({"points": [[0, 50], [20, 50]], "infer": false})),
        ("sketch.circle.center", json!({"center": [10, 70], "radius": 4})),
        ("sketch.arc.three_point", json!({"start": [30, 50], "through": [35, 55], "end": [40, 50]})),
        ("sketch.spline.fit_point", json!({"points": [[50, 50], [55, 58], [60, 50]]})),
    ] {
        sketch_curves.push(run(s, cmd, p)["curves"][0].as_str().unwrap().to_string());
    }
    run(s, "sketch.finish", json!({}));
    run(s, "sketch.create3d", json!({"curve": true}));
    let set = s.active_sketch.unwrap();
    let wire = run(s, "sketch.line3d", json!({"points": [[0, 80, 0], [20, 80, 15]]}))["curves"][0].as_str().unwrap().to_string();
    run(s, "sketch.finish", json!({}));
    Curves { model: vec!["Line1", "Arc1", "Spline1", "Helix1", "Meet1"], sketch, sketch_curves, set, wires: vec![wire] }
}

/// One call gives curves of every kind the same look. It is saved and read back, taken back and
/// given again by undo and redo, and kept when a curve is edited.
#[test]
fn every_kind_of_curve_takes_one_look_and_keeps_it() {
    use solidcraft_sketch::{CurveEnds, CurveLineStyle, CurveMarks, CurveStrokeWeight};
    let mut s = Session::default();
    let all = every_kind_of_curve(&mut s);
    let plain = all.looks(&s);
    assert!(plain.iter().all(|l| *l == (None, None, None, CurveMarks::default())), "{plain:?}");
    run(
        &mut s,
        "curve.set_color",
        all.call(json!({
            "color": "#c02030", "line_style": "dashed", "stroke_weight": "thick", "opacity": 0.5,
            "ends": "both", "end_points": true, "in_front": true
        })),
    );
    let marks = CurveMarks { opacity: Some(0.5), ends: CurveEnds::Both, end_points: true, fit_points: false, in_front: true };
    let want: Look = (Some([0xc0, 0x20, 0x30]), Some(CurveLineStyle::Dashed), Some(CurveStrokeWeight::Thick), marks);
    let styled = all.looks(&s);
    assert_eq!(styled.len(), 10);
    assert!(styled.iter().all(|l| *l == want), "{styled:?}");
    // Saved and read back.
    let reopened = Session::new(solidcraft_doc::Document::from_json(&s.doc.to_json()).unwrap());
    assert_eq!(all.looks(&reopened), styled);
    // The Browser's rows show the colour: a model curve's, and the one a curve set shares.
    let row_colour = |s: &Session, name: &str| s.doc.curve_color(s.doc.find_feature(name).unwrap().id);
    for name in &all.model {
        assert_eq!(row_colour(&s, name), want.0, "{name}");
    }
    assert_eq!(s.doc.curve_color(all.set), want.0);
    assert_eq!(s.doc.curve_color(all.sketch), None, "a sketch's own colour is the sketch's, not its curves'");
    // One undo takes the look off every kind; one redo gives it back.
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(all.looks(&s), plain);
    assert_eq!(row_colour(&s, "Line1"), None);
    assert_eq!(s.doc.curve_color(all.set), None);
    run(&mut s, "edit.redo", json!({}));
    assert_eq!(all.looks(&s), styled);
    // Editing a model curve's points keeps how it is shown.
    let id = s.doc.find_feature("Line1").unwrap().id;
    run(
        &mut s,
        "timeline.redefine",
        json!({"feature": id, "command": "curve.line", "start": point([0.0, 0.0, 20.0]), "end": point([30.0, 5.0, 20.0])}),
    );
    assert_eq!(all.looks(&s), styled);
    // A key left out keeps what each curve has; null takes the property off every kind.
    run(&mut s, "curve.set_color", all.call(json!({"line_style": null, "ends": null})));
    let after = all.looks(&s);
    assert!(
        after.iter().all(|l| l.0 == want.0 && l.1.is_none() && l.2 == want.2 && l.3.ends == CurveEnds::None && l.3.opacity == Some(0.5)),
        "{after:?}"
    );
    // The viewport reads the look of the model ones from the design.
    for (_, name, _, color, style, weight) in crate::view::model_curves(&s) {
        assert_eq!((color, style, weight), (want.0, None, want.2), "{name}");
    }
}

/// Curves of different kinds picked together are changed together, or none is: a name that is no
/// curve refuses the whole call and leaves the design as it was.
#[test]
fn a_look_given_to_several_kinds_of_curve_changes_all_or_none() {
    let mut s = Session::default();
    let all = every_kind_of_curve(&mut s);
    let before = s.doc.clone();
    let mut p = all.call(json!({"color": [1, 2, 3]}));
    p["curves"].as_array_mut().unwrap().push(json!({"sketch": all.sketch, "curve": "nope"}));
    fail(&mut s, "curve.set_color", p);
    assert_eq!(s.doc, before);
    let mut p = all.call(json!({"color": [1, 2, 3]}));
    p["features"].as_array_mut().unwrap().push(json!("A"));
    fail(&mut s, "curve.set_color", p);
    assert_eq!(s.doc, before);
}

/// The reference a pick of a model curve's point saves.
fn curve_point(s: &Session, curve: &str, kind: &str, end: Option<usize>) -> Value {
    let feature = s.doc.find_feature(curve).unwrap().id;
    let mut saved = json!({"type": "snap", "of": {"type": "model_curve", "feature": feature}, "kind": kind, "at": [0.0, 0.0, 0.0]});
    if let Some(end) = end {
        saved["end"] = json!(end);
    }
    saved
}

fn measured(s: &mut Session, name: &str) -> f64 {
    let rows = run(s, "parameters.list", json!({}));
    rows["parameters"].as_array().unwrap().iter().find(|r| r["name"] == name).and_then(|r| r["value"].as_f64()).unwrap()
}

/// A model line's end is measured as that point, not as the whole line, and follows the line.
#[test]
fn a_measure_from_a_model_line_end_is_exact_and_follows_the_line() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 40, "width": 30, "height": 20}));
    // 3 along X and 4 along Y from the box's corner (40, 30, 20): 5 mm away.
    run(&mut s, "curve.line", json!({"start": point([43.0, 34.0, 20.0]), "end": point([60.0, 34.0, 20.0]), "name": "Line1"}));
    let items = json!([curve_point(&s, "Line1", "end", Some(0)), {"vertex": [40.0, 30.0, 20.0]}]);
    let added = run(&mut s, "inspect.measure_feature", json!({"items": items, "quantity": "distance", "param": "gap"}));
    assert!((added["preview"]["distance_mm"].as_f64().unwrap() - 5.0).abs() < 1e-12, "{added}");
    assert!((measured(&mut s, "gap") - 5.0).abs() < 1e-12);
    // The start moves to 6 along X and 8 along Y from the corner: 10 mm away.
    let id = s.doc.find_feature("Line1").unwrap().id;
    let line = json!({"feature": id, "command": "curve.line", "start": point([46.0, 38.0, 20.0]), "end": point([60.0, 34.0, 20.0])});
    run(&mut s, "timeline.redefine", line);
    assert!((measured(&mut s, "gap") - 10.0).abs() < 1e-12);
}

/// The arc from (5, 10) to (15, 10) through (10, 15) has its centre at (10, 10) and radius 5;
/// through (10, 20) instead, radius 6.25 and centre (10, 13.75). A point at the centre follows.
#[test]
fn a_point_at_a_model_arc_centre_follows_a_radius_change() {
    let mut s = Session::default();
    let arc = |through: [f64; 3]| json!({"start": point([5.0, 10.0, 0.0]), "through": point(through), "end": point([15.0, 10.0, 0.0])});
    let mut first = arc([10.0, 15.0, 0.0]);
    first["name"] = json!("Arc1");
    run(&mut s, "curve.arc", first);
    let centre = curve_point(&s, "Arc1", "centre", None);
    run(&mut s, "construct.point.vertex", json!({"point": centre}));
    let at = |s: &Session| crate::view::construction_points(s).pop().unwrap().2;
    assert!(at(&s).dist(cad_values::Vec3::new(10.0, 10.0, 0.0)) < 1e-9, "{:?}", at(&s));
    let mut larger = arc([10.0, 20.0, 0.0]);
    larger["feature"] = json!(s.doc.find_feature("Arc1").unwrap().id);
    larger["command"] = json!("curve.arc");
    run(&mut s, "timeline.redefine", larger);
    assert!(at(&s).dist(cad_values::Vec3::new(10.0, 13.75, 0.0)) < 1e-9, "{:?}", at(&s));
}

/// A spline symmetric about its middle through-point offers that point as a through-point, not
/// as the curve's middle, so a pick of it stays on it.
#[test]
fn a_spline_offers_its_through_points() {
    use crate::snap::{SnapKind, snap_points};
    let mut s = Session::default();
    let points = json!([point([0.0, 0.0, 0.0]), point([10.0, 5.0, 0.0]), point([20.0, 0.0, 0.0])]);
    run(&mut s, "curve.spline", json!({"name": "Spline1", "points": points}));
    let offered = snap_points(&s, &crate::Sel::ModelCurve { name: "Spline1".into() });
    let at = |p: [f64; 3]| offered.iter().filter(|x| x.at.dist(p.into()) < 1e-6).map(|x| x.kind).collect::<Vec<_>>();
    assert_eq!(at([0.0, 0.0, 0.0]), [SnapKind::End]);
    assert_eq!(at([10.0, 5.0, 0.0]), [SnapKind::Control]);
    assert_eq!(at([20.0, 0.0, 0.0]), [SnapKind::End]);
}
