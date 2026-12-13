//! Extrude along a chosen direction: the distance is the travel along that direction, and the
//! end face stays parallel to the profile. Volumes are the profile area times the height along
//! the normal, which is the travel times the direction's component on the normal.

use cad_geom::det::DetMath;
use serde_json::{Value, json};
use solidcraft_doc::Document;

use crate::Session;

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

fn volume(s: &mut Session) -> f64 {
    run(s, "inspect.measure", json!({}))["total"]["volume_mm3"].as_f64().unwrap()
}

fn volume_of(s: &mut Session, body: &str) -> f64 {
    run(s, "inspect.measure", json!({"bodies": [body]}))["total"]["volume_mm3"].as_f64().unwrap()
}

fn bbox(s: &mut Session) -> (f64, f64, f64, f64, f64, f64) {
    let b = &run(s, "inspect.measure", json!({}))["bodies"][0]["bbox"];
    let n = |side: &str, i: usize| b[side][i].as_f64().unwrap();
    (n("min", 0), n("min", 1), n("min", 2), n("max", 0), n("max", 1), n("max", 2))
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-4 * b.abs().max(1.0), "{a} != {b}");
}

/// A 10 × 10 square from the origin on XY. Area 100.
fn square(s: &mut Session) {
    run(s, "sketch.create", json!({"plane": "XY", "name": "Square"}));
    run(s, "sketch.rectangle.two_point", json!({"p0": [0, 0], "p1": [10, 10]}));
    run(s, "sketch.finish", json!({}));
}

fn err(s: &mut Session, p: Value) -> String {
    s.execute("solid.extrude", &p).unwrap_err().to_string()
}

/// `[3, 0, 4]` is length 5, so the unit direction is `(0.6, 0, 0.8)` and its component on Z is
/// `0.8`. A travel of 10 is 8 along the normal, and the top shifts `10 * 0.6 = 6` along X.
const LEAN: [f64; 3] = [3.0, 0.0, 4.0];

#[test]
fn a_vector_along_the_normal_matches_a_plain_extrude() {
    for along in [json!([0, 0, 1]), json!("Z"), json!("z")] {
        let mut plain = Session::default();
        square(&mut plain);
        run(&mut plain, "solid.extrude", json!({"sketch": "Square", "distance": 10}));
        let mut leaned = Session::default();
        square(&mut leaned);
        run(&mut leaned, "solid.extrude", json!({"sketch": "Square", "distance": 10, "along": along}));
        close(volume(&mut leaned), volume(&mut plain));
        assert_eq!(bbox(&mut leaned).2, 0.0);
        close(bbox(&mut leaned).5, 10.0);
    }
}

#[test]
fn a_vector_against_the_normal_extrudes_that_way() {
    let mut s = Session::default();
    square(&mut s);
    run(&mut s, "solid.extrude", json!({"sketch": "Square", "distance": 10, "along": [0, 0, -1]}));
    close(volume(&mut s), 1000.0);
    close(bbox(&mut s).2, -10.0);
    close(bbox(&mut s).5, 0.0);
}

#[test]
fn an_oblique_vector_keeps_the_end_parallel_and_the_volume_of_the_height() {
    // Area 100, height 10 * 0.8 = 8, volume 800. The top moves 6 along X.
    let mut s = Session::default();
    square(&mut s);
    run(&mut s, "solid.extrude", json!({"sketch": "Square", "distance": 10, "along": LEAN}));
    close(volume(&mut s), 800.0);
    let (x0, y0, z0, x1, y1, z1) = bbox(&mut s);
    close(x0, 0.0);
    close(y0, 0.0);
    close(z0, 0.0);
    close(x1, 16.0);
    close(y1, 10.0);
    close(z1, 8.0);
}

#[test]
fn an_oblique_vector_leans_a_round_profile_exactly() {
    // A Ø10 circle: its wall leans into an oblique cylinder, each level a Ø10 circle moved along
    // X. Height 8, so volume 25π × 8 = 200π; the top circle's centre is at x = 6.
    let mut s = Session::default();
    run(&mut s, "sketch.create", json!({"plane": "XY", "name": "Disc"}));
    run(&mut s, "sketch.circle.center", json!({"center": [0, 0], "diameter": 10}));
    run(&mut s, "sketch.finish", json!({}));
    run(&mut s, "solid.extrude", json!({"sketch": "Disc", "distance": 10, "along": LEAN}));
    close(volume(&mut s), 200.0 * std::f64::consts::PI);
    let (x0, y0, z0, x1, y1, z1) = bbox(&mut s);
    // The box may be the display mesh's, a polygon just inside each circle.
    let near = |a: f64, b: f64| assert!((a - b).abs() < 0.05, "{a} != {b}");
    near(x0, -5.0);
    near(y0, -5.0);
    close(z0, 0.0);
    near(x1, 11.0);
    near(y1, 5.0);
    close(z1, 8.0);
}

#[test]
fn symmetric_and_two_sides_measure_each_travel_along_the_direction() {
    // Symmetric 20 is 10 each way: height 8 each way, volume 1600, ends shift ±6 in X.
    let mut symmetric = Session::default();
    square(&mut symmetric);
    run(&mut symmetric, "solid.extrude", json!({"sketch": "Square", "distance": 20, "direction": "symmetric", "along": LEAN}));
    close(volume(&mut symmetric), 1600.0);
    let (x0, _, z0, x1, _, z1) = bbox(&mut symmetric);
    close(z0, -8.0);
    close(z1, 8.0);
    close(x0, -6.0);
    close(x1, 16.0);

    // Two sides: 10 one way (height 8, shift +6) and 5 the other (height 4, shift -3).
    let mut two = Session::default();
    square(&mut two);
    run(&mut two, "solid.extrude", json!({"sketch": "Square", "distance": 10, "distance2": 5, "along": LEAN}));
    close(volume(&mut two), 1200.0);
    let (x0, _, z0, x1, _, z1) = bbox(&mut two);
    close(z0, -4.0);
    close(z1, 8.0);
    close(x0, -3.0);
    close(x1, 16.0);
}

#[test]
fn a_start_offset_stays_along_the_normal() {
    // The profile moves to z = 2, unshifted in X, then travels 10 along the lean (height 8).
    let mut s = Session::default();
    square(&mut s);
    run(&mut s, "solid.extrude", json!({"sketch": "Square", "distance": 10, "start_offset": 2, "along": LEAN}));
    close(volume(&mut s), 800.0);
    let (x0, _, z0, x1, _, z1) = bbox(&mut s);
    close(x0, 0.0);
    close(z0, 2.0);
    close(x1, 16.0);
    close(z1, 10.0);
}

#[test]
fn a_thin_wall_a_cut_and_a_join_follow_the_direction() {
    // A straight wall 10 long and 2 thick has area 20. Height 8 gives volume 160.
    let mut thin = Session::default();
    run(&mut thin, "sketch.create", json!({"plane": "XY", "name": "Line"}));
    run(&mut thin, "sketch.line", json!({"points": [[0, 0], [10, 0]]}));
    run(&mut thin, "sketch.finish", json!({}));
    run(&mut thin, "solid.extrude", json!({"sketch": "Line", "thin": true, "thickness": 2, "distance": 10, "along": LEAN}));
    close(volume(&mut thin), 160.0);

    // The lean of height 8 and shift 6 lies inside a 20 × 10 × 10 box, so the cut removes 800.
    let mut cut = Session::default();
    run(&mut cut, "solid.box", json!({"length": 20, "width": 10, "height": 10, "body_name": "Block"}));
    square(&mut cut);
    run(&mut cut, "solid.extrude", json!({"sketch": "Square", "distance": 10, "along": LEAN, "operation": "cut", "targets": ["Block"]}));
    close(volume(&mut cut), 1200.0);

    // Join along +Z adds the part of a 4 × 4 × 15 boss that stands above the 10 mm box: 80.
    let mut join = Session::default();
    run(&mut join, "solid.box", json!({"length": 10, "width": 10, "height": 10, "body_name": "Block"}));
    run(&mut join, "sketch.create", json!({"plane": "XY", "name": "Boss"}));
    run(&mut join, "sketch.rectangle.two_point", json!({"p0": [0, 0], "p1": [4, 4]}));
    run(&mut join, "sketch.finish", json!({}));
    run(&mut join, "solid.extrude", json!({"sketch": "Boss", "distance": 15, "along": [0, 0, 1], "operation": "join", "targets": ["Block"]}));
    close(volume(&mut join), 1080.0);
}

#[test]
fn a_direction_in_the_profile_plane_is_refused() {
    let mut s = Session::default();
    square(&mut s);
    let message = err(&mut s, json!({"sketch": "Square", "distance": 10, "along": [1, 0, 0]}));
    assert!(message.contains("parallel to the profile plane"), "{message}");
    assert_eq!(s.doc.features.iter().filter(|f| matches!(f.kind, solidcraft_doc::FeatureKind::Extrude { .. })).count(), 0);
}

#[test]
fn a_taper_or_through_all_needs_the_profile_normal() {
    let mut s = Session::default();
    square(&mut s);
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 10, "name": "Stock"}));
    let taper = err(&mut s, json!({"sketch": "Square", "distance": 10, "along": LEAN, "taper": "5 deg"}));
    assert!(taper.contains("taper") && taper.contains("profile normal"), "{taper}");
    let through = err(&mut s, json!({"sketch": "Square", "through_all": true, "along": LEAN, "operation": "cut"}));
    assert!(through.contains("Through All") && through.contains("profile normal"), "{through}");
    // Along the normal, a taper still builds. 10 × 10 square, 10 tall, 5 deg outward:
    // each side grows by 10 * tan(5°), so the far side is 10 + 2 * 10 * tan(5°).
    let grow = 10.0 * 5.0_f64.to_radians().det_tan();
    let far = 10.0 + 2.0 * grow;
    let expected = 10.0 / 3.0 * (100.0 + far * far + 10.0 * far);
    run(
        &mut s,
        "solid.extrude",
        json!({"sketch": "Square", "distance": 10, "along": [0, 0, 1], "taper": "5 deg", "operation": "new", "body_name": "Draft"}),
    );
    close(volume_of(&mut s, "Draft"), expected);
}

#[test]
fn the_direction_is_saved_and_a_parameter_or_an_axis_rebuilds_it() {
    let mut s = Session::default();
    run(&mut s, "parameters.add", json!({"name": "t", "expression": "1", "unit": ""}));
    square(&mut s);
    run(&mut s, "solid.extrude", json!({"sketch": "Square", "distance": 10, "along": ["0", "0", "t"], "name": "Pad"}));
    close(volume(&mut s), 1000.0);
    let mut reopened = Session::new(Document::from_json(&s.doc.to_json()).unwrap());
    close(volume(&mut reopened), 1000.0);

    run(&mut s, "parameters.change", json!({"name": "t", "expression": "-1"}));
    close(bbox(&mut s).2, -10.0);
    close(bbox(&mut s).5, 0.0);

    // A construction axis is found again when its definition changes.
    let mut followed = Session::default();
    run(&mut followed, "construct.axis.two_points", json!({"a": {"point": [0, 0, 0]}, "b": {"point": [3, 0, 4]}, "name": "Lean"}));
    square(&mut followed);
    run(&mut followed, "solid.extrude", json!({"sketch": "Square", "distance": 10, "along": "Lean", "name": "Pad"}));
    close(volume(&mut followed), 800.0);
    run(
        &mut followed,
        "timeline.redefine",
        json!({"feature": "Lean", "command": "construct.axis.two_points", "params": {"a": {"point": [0, 0, 0]}, "b": {"point": [0, 0, 5]}}}),
    );
    close(volume(&mut followed), 1000.0);
    close(bbox(&mut followed).5, 10.0);
    let (x0, _, _, x1, _, _) = bbox(&mut followed);
    close(x1 - x0, 10.0);
}

#[test]
fn a_vertical_edge_extrudes_along_z_and_is_kept_on_the_feature() {
    let mut s = Session::default();
    run(&mut s, "solid.box", json!({"length": 10, "width": 10, "height": 10, "body_name": "Block"}));
    square(&mut s);
    // The edge at x = 0, y = 0 runs from z = 0 to z = 10.
    let made = run(
        &mut s,
        "solid.extrude",
        json!({"sketch": "Square", "distance": 4, "along": {"edge": [0, 0, 5]}, "operation": "new", "body_name": "Rib", "name": "Rib"}),
    );
    close(volume_of(&mut s, "Rib"), 400.0);
    let id = made["feature"].as_u64().unwrap();
    let solidcraft_doc::FeatureKind::Extrude { extent, .. } = &s.doc.feature(id).unwrap().kind else { panic!("extrude") };
    assert!(matches!(extent.along, Some(solidcraft_doc::ExtrudeAlong::Model { .. })), "{:?}", extent.along);
}

/// The volume and box of body `name`.
fn body_extent(s: &mut Session, name: &str) -> (f64, [f64; 6]) {
    let m = run(s, "inspect.measure", json!({"bodies": [name]}));
    let b = &m["bodies"][0]["bbox"];
    let n = |side: &str, i: usize| b[side][i].as_f64().unwrap();
    (m["total"]["volume_mm3"].as_f64().unwrap(), [n("min", 0), n("min", 1), n("min", 2), n("max", 0), n("max", 1), n("max", 2)])
}

/// A 10 mm cube at (50, 0, 0) to pick directions from, then the square to extrude.
fn cube_and_square(s: &mut Session) {
    run(s, "solid.box", json!({"corner": [50, 0, 0], "length": 10, "width": 10, "height": 10, "body_name": "Cube"}));
    square(s);
}

fn pushed(s: &mut Session, vector: Value) -> (f64, [f64; 6]) {
    run(s, "solid.extrude", json!({"sketch": "Square", "distance": 10, "along": {"vector": vector}, "operation": "new", "body_name": "Pushed"}));
    body_extent(s, "Pushed")
}

#[test]
fn a_vector_by_axis_components_or_two_points_sets_the_direction() {
    // Z turned round: down from the sketch.
    let mut s = Session::default();
    cube_and_square(&mut s);
    let (v, b) = pushed(&mut s, json!({"method": "axis", "axis": "Z", "reverse": true}));
    close(v, 1000.0);
    close(b[2], -10.0);
    close(b[5], 0.0);
    // Components and two points along LEAN: the oblique prism of the test above.
    for vector in [json!({"method": "components", "dir": LEAN}), json!({"method": "two_points", "from": {"point": [0, 0, 0]}, "to": {"point": LEAN}})]
    {
        let mut s = Session::default();
        cube_and_square(&mut s);
        let (v, b) = pushed(&mut s, vector.clone());
        close(v, 800.0);
        close(b[3], 16.0);
        close(b[5], 8.0);
    }
}

#[test]
fn a_vector_from_a_face_normal_or_an_edge_tangent_follows_the_model() {
    // The cube's top faces up: a plain extrude.
    let mut s = Session::default();
    cube_and_square(&mut s);
    let (v, b) = pushed(&mut s, json!({"method": "normal", "face": {"face": [55, 5, 10]}}));
    close(v, 1000.0);
    close(b[5], 10.0);
    // An upright edge of the cube, either way it runs, and turned round the other way.
    let mut ups = Vec::new();
    for reverse in [false, true] {
        let mut s = Session::default();
        cube_and_square(&mut s);
        let (v, b) = pushed(&mut s, json!({"method": "tangent", "path": {"edge": [50, 0, 5]}, "t": 0.5, "reverse": reverse}));
        close(v, 1000.0);
        ups.push(b[5] > 5.0);
    }
    assert_ne!(ups[0], ups[1], "reverse turns the tangent round");
    // The cube's front face is square to Y, in the sketch's plane: no extrude along it.
    let mut s = Session::default();
    cube_and_square(&mut s);
    let p = json!({"sketch": "Square", "distance": 10, "along": {"vector": {"method": "normal", "face": {"face": [55, 0, 5]}}}, "operation": "new"});
    let e = err(&mut s, p);
    assert!(!e.is_empty());
}

#[test]
fn an_unknown_vector_method_is_refused() {
    let mut s = Session::default();
    square(&mut s);
    let e = err(&mut s, json!({"sketch": "Square", "distance": 10, "along": {"vector": {"method": "sideways"}}}));
    assert!(e.contains("method"), "{e}");
}
