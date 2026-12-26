//! Picking points for SOLID ▸ CONSTRUCT model curves (`curve.line`, `curve.spline`, `curve.arc`, `curve.helix`)
//! away from snap points: where two curves under the pointer cross, or a curve meets a face
//! (Intersection), else a point on a curve or face under the pointer (Point on curve, Point
//! on face), else, when the ray hits no geometry, the work plane's, snapped to the sketch grid
//! when it applies. Each point's type in the window (`curve_points`) decides which of these a
//! click takes.

use egui::Pos2;
use serde_json::{Map, Value, json};
use solidcraft_engine::Sel;
use solidcraft_engine::Session;
use solidcraft_engine::doc::expr::Kind as ValueKind;
use solidcraft_engine::geom::prelude::*;
use solidcraft_kernel::api::record::{Plane, Vec3};

use crate::SolveApp;
use crate::dialogs::{Dialog, Kind, plane_by_name};
use crate::selection::{CONSTRUCTION_POINTS, POINTS, SNAP_POINTS, VERTICES};
use crate::viewport::{Hit, Proj};
use solidcraft_engine::doc::construct::GeoRef;

pub(crate) fn is_curve_command(command: &str) -> bool {
    matches!(command, "curve.line" | "curve.spline" | "curve.arc" | "curve.helix")
}

/// A window whose points are picked as a curve's are: a curve window, or the Coordinate System
/// window, whose Origin is such a point.
fn construct_curve(d: &Dialog) -> Option<(&str, &[&'static str])> {
    let Kind::Construct { command, keys, .. } = &d.kind else {
        return None;
    };
    (is_curve_command(command) || (*command == "construct.coordinate_system" && keys.contains(&"origin"))).then_some((command, keys.as_slice()))
}

/// Active construct parameter key for the waiting pick (start, end, through, points); a coordinate
/// system's Origin alone, its other inputs being directions and planes.
pub(crate) fn active_param_key(d: &Dialog) -> Option<&'static str> {
    let (command, keys) = construct_curve(d)?;
    let key = keys.get(d.active).copied()?;
    (command != "construct.coordinate_system" || key == "origin").then_some(key)
}

/// The plane empty-space clicks land on: the open sketch's plane, a selected datum or
/// construction plane, the view plane through the camera target, or the XY origin plane.
pub(crate) fn work_plane(app: &SolveApp) -> Plane {
    if let Ok(Some(p)) = solidcraft_engine::view::open_sketch_plane(&app.session) {
        return p;
    }
    if let Some(Sel::Plane { name, .. }) = app.session.selection.iter().find(|s| matches!(s, Sel::Plane { .. }))
        && let Some(p) = plane_by_name(&app.session, name)
    {
        return p;
    }
    let back = app.cam.back();
    if back.z.abs() > 1.0 - 1e-6 {
        return plane_by_name(&app.session, "XY").unwrap_or(Plane::XY);
    }
    Plane::from_normal(app.cam.target, back).unwrap_or(Plane::XY)
}

fn sketch_no_snap(app: &SolveApp) -> bool {
    let Some(sketch) = app.session.active_sketch else {
        return false;
    };
    let st = crate::open_meshing::session_world(&app.session);
    st.sketch(sketch).is_some_and(|ss| ss.sketch.view.no_snap)
}

fn snap_on_plane(app: &SolveApp, plane: &Plane, world: Vec3) -> Vec3 {
    if crate::drag_snap::suppressed() || sketch_no_snap(app) {
        return world;
    }
    let lp = plane.to_local(world);
    let (minor, fine) = solidcraft_engine::view::sketch_grid_step(app.cam.half_height());
    let snapped = if app.preferences.sketch_snap_to_visible_grid {
        solidcraft_engine::view::sketch_grid_point(lp, minor, fine)
    } else {
        solidcraft_engine::view::sketch_grid_lattice(lp, fine)
    };
    plane.to_world(snapped)
}

/// World point for a viewport click that missed geometry.
pub(crate) fn point_at_cursor(app: &SolveApp, proj: &Proj, pos: Pos2) -> Option<Vec3> {
    let plane = work_plane(app);
    let (o, d) = proj.ray(pos);
    let world = plane.intersect_ray(o, d)?;
    world.is_finite().then(|| snap_on_plane(app, &plane, world))
}

/// What a click away from snap points takes for the point being picked: a point and the
/// reference saved for it, or, for an Intersection asked for object by object, the first
/// object and where it was clicked.
pub(crate) enum Found {
    Point(Vec3, Value),
    First(Value, Vec3),
}

/// The curve under the pointer (a model curve or a body edge): its reference, its point
/// under the pointer and the line it is drawn as.
fn curve_under(app: &SolveApp, st: &solidcraft_engine::doc::ModelState, proj: &Proj, pos: Pos2, hits: &[Hit]) -> Option<(Value, Vec3, Vec<Vec3>)> {
    let doc = &app.session.doc;
    hits.iter().find_map(|h| match h {
        Hit::ModelCurve { name } => {
            let feature = doc.find_feature(name)?.id;
            let (drawn, near) = crate::viewport::model_curve_line_at(app, proj, name, pos)?;
            Some((json!({"type": "model_curve", "feature": feature}), near, drawn))
        }
        Hit::Edge { body, index, mid, point } => {
            let drawn = st.body(body)?.mesh().edges.get(*index)?.clone();
            Some((json!({"type": "edge", "at": [mid.x, mid.y, mid.z]}), *point, drawn))
        }
        _ => None,
    })
}

/// The curve, else the face, under the pointer: its reference, the point under the pointer and
/// whether it is a face.
fn object_under(app: &SolveApp, st: &solidcraft_engine::doc::ModelState, proj: &Proj, pos: Pos2, hits: &[Hit]) -> Option<(Value, Vec3, bool)> {
    if let Some((of, near, _)) = curve_under(app, st, proj, pos, hits) {
        return Some((of, near, false));
    }
    hits.iter().find_map(|h| match h {
        Hit::Face { point, .. } => Some((json!({"type": "face", "at": [point.x, point.y, point.z]}), *point, true)),
        _ => None,
    })
}

/// Where curve or face `a` meets curve or face `b`, nearest `near`, saved as their crossing.
/// A curve goes first; two faces meet in no point.
fn crossing_of(app: &SolveApp, st: &solidcraft_engine::doc::ModelState, a: Value, b: (Value, Vec3, bool)) -> Option<(Vec3, Value)> {
    let is_face = |v: &Value| v.get("type").and_then(Value::as_str) == Some("face");
    let (b, near, b_face) = b;
    let (a, b) = match (is_face(&a), b_face) {
        (true, true) => return None,
        (true, false) => (b, a),
        _ => (a, b),
    };
    if a == b {
        return None;
    }
    let (ga, gb) = (serde_json::from_value::<GeoRef>(a.clone()).ok()?, serde_json::from_value::<GeoRef>(b.clone()).ok()?);
    let p = solidcraft_engine::doc::construct::crossing_near(&app.session.doc, st, &ga, &gb, near).ok().filter(|p| p.is_finite())?;
    Some((p, json!({"type": "crossing", "a": a, "b": b, "at": [p.x, p.y, p.z]})))
}

/// What a click at `pos` on a curve or a face, away from its snap points, takes for the point
/// being picked, by the point's type: where two curves (or a curve and a face) cross under the
/// pointer; under Predicted or Centre, a circle's or arc's centre; the curve's point under the
/// pointer, saved as how far along the curve it is; or the face's point nearest it. An object
/// added to a point, or the second of an Intersection asked for object by object, takes where
/// the two meet. All are found on the exact geometry.
pub(crate) fn on_geometry_at(app: &SolveApp, dialog: &Dialog, proj: &Proj, pos: Pos2, hits: &[Hit]) -> Option<Found> {
    active_param_key(dialog)?;
    if dialog.active_input().is_none_or(|i| i.accept & SNAP_POINTS == 0) {
        return None;
    }
    let mode = crate::curve_points::active_mode(dialog);
    if mode == "typed" {
        return None;
    }
    let st = app.session.world_state().ok()?;
    let doc = &app.session.doc;
    if let Some(first) = crate::curve_points::first_object(app, dialog) {
        let second = object_under(app, &st, proj, pos, hits)?;
        return crossing_of(app, &st, first, second).map(|(p, v)| Found::Point(p, v));
    }
    if crate::snap_filter::on_in(app, dialog, "intersection")
        && let Some((p, v)) = crossing_at(app, &st, proj, pos)
    {
        return Some(Found::Point(p, v));
    }
    if mode == "intersection" {
        return object_under(app, &st, proj, pos, hits).map(|(of, near, _)| Found::First(of, near));
    }
    if let Some(found) = kind_on_curve(app, &st, proj, pos, hits, mode) {
        return Some(found);
    }
    let centre = matches!(mode, "predicted" | "centre");
    let on_curve = crate::snap_filter::on_in(app, dialog, "on_curve");
    if (on_curve || centre)
        && let Some((of, near, drawn)) = curve_under(app, &st, proj, pos, hits)
    {
        let g = serde_json::from_value::<GeoRef>(of.clone()).ok()?;
        // A circle or arc stands for its centre.
        if centre {
            let saved = json!({"type": "snap", "of": of, "kind": "centre", "at": [near.x, near.y, near.z]});
            if let Some(c) = serde_json::from_value::<GeoRef>(saved.clone())
                .ok()
                .and_then(|r| solidcraft_engine::doc::construct::point_now(doc, &st, &r).ok())
                .filter(|c| c.is_finite())
            {
                return Some(Found::Point(c, json!({"type": "snap", "of": of, "kind": "centre", "at": [c.x, c.y, c.z]})));
            }
        }
        if on_curve {
            return solidcraft_engine::doc::construct::along_at(doc, &st, &g, near, &drawn)
                .ok()
                .filter(|(_, p)| p.is_finite())
                .map(|(t, p)| Found::Point(p, json!({"type": "on_curve", "of": of, "t": t})));
        }
    }
    if crate::snap_filter::on_in(app, dialog, "on_face")
        && let Some(Hit::Face { point, .. }) = hits.iter().find(|h| matches!(h, Hit::Face { .. }))
    {
        let of = json!({"type": "face", "at": [point.x, point.y, point.z]});
        return serde_json::from_value::<GeoRef>(of.clone())
            .ok()
            .and_then(|g| solidcraft_engine::doc::construct::face_nearest(doc, &st, &g, *point).ok())
            .filter(|p| p.is_finite())
            .map(|p| Found::Point(p, json!({"type": "snap", "of": of, "kind": "on_face", "at": [p.x, p.y, p.z]})));
    }
    None
}

/// Under an End point, Middle, Quadrant or Control point type, a click anywhere on a curve
/// takes that kind of point of the curve nearest the click.
fn kind_on_curve(app: &SolveApp, st: &solidcraft_engine::doc::ModelState, proj: &Proj, pos: Pos2, hits: &[Hit], mode: &str) -> Option<Found> {
    use solidcraft_engine::snap::SnapKind;
    let kinds: &[SnapKind] = match mode {
        "end" => &[SnapKind::End, SnapKind::Vertex],
        "middle" => &[SnapKind::Middle],
        "quadrant" => &[SnapKind::Quadrant],
        "control" => &[SnapKind::Control],
        _ => return None,
    };
    let (_, near, _) = curve_under(app, st, proj, pos, hits)?;
    let item = hits.iter().find_map(|h| match h {
        Hit::ModelCurve { name } => Some(Sel::ModelCurve { name: name.clone() }),
        Hit::Edge { body, index, mid, .. } => Some(Sel::Edge { body: body.clone(), index: *index, point: *mid }),
        _ => None,
    })?;
    let snap = solidcraft_engine::snap::snap_points_from(&app.session, &item)
        .into_iter()
        .map(|(p, _)| p)
        .filter(|p| kinds.contains(&p.kind) && p.at.is_finite())
        .min_by(|a, b| a.at.dist(near).total_cmp(&b.at.dist(near)))?;
    let saved = crate::dialogs::snap_ref(app, &item, &snap).ok()?;
    Some(Found::Point(snap.at, saved))
}

/// Accept a click on a curve or a face, away from its snap points, into the active model-curve
/// pick field ([`on_geometry_at`]).
pub(crate) fn pick_on_geometry(dialog: &mut Dialog, app: &mut SolveApp, proj: &Proj, pos: Pos2, hits: &[Hit]) -> bool {
    let Some(key) = active_param_key(dialog) else {
        return false;
    };
    match on_geometry_at(app, dialog, proj, pos, hits) {
        Some(Found::First(of, near)) => {
            crate::curve_points::set_first(dialog, of, near);
            dialog.pick_refused = None;
            true
        }
        Some(Found::Point(point, saved)) => {
            dialog.pick(&app.session, Sel::Vertex { body: String::new(), point });
            picked(&app.session.doc, key, &mut dialog.extra, point);
            app.viewport.on_picks.push((point, saved));
            true
        }
        None => false,
    }
}

/// The point where two curves under the pointer cross, or where a curve meets a face under it,
/// when it shows within snapping reach of the pointer: the point and the reference saved for it
/// (`{"type": "crossing", "a", "b", "at"}`), found from the exact geometry.
fn crossing_at(app: &SolveApp, st: &solidcraft_engine::doc::ModelState, proj: &Proj, pos: Pos2) -> Option<(Vec3, Value)> {
    let doc = &app.session.doc;
    let all = crate::viewport::pick_all(app, proj, pos);
    let mut curves: Vec<(Value, Vec3)> = Vec::new();
    let mut face = None;
    for h in &all {
        let item = match h {
            Hit::ModelCurve { name } => doc
                .find_feature(name)
                .map(|f| f.id)
                .zip(crate::viewport::model_curve_line_at(app, proj, name, pos))
                .map(|(feature, (_, near))| (json!({"type": "model_curve", "feature": feature}), near)),
            Hit::Edge { mid, point, .. } => Some((json!({"type": "edge", "at": [mid.x, mid.y, mid.z]}), *point)),
            Hit::Face { point, .. } if face.is_none() => {
                face = Some((json!({"type": "face", "at": [point.x, point.y, point.z]}), *point));
                None
            }
            _ => None,
        };
        if let Some(c) = item.filter(|(r, _)| !curves.iter().any(|(q, _)| q == r)) {
            curves.push(c);
        }
    }
    let (a, b) = match (curves.first(), curves.get(1), face) {
        (Some(a), Some(b), _) => (a.clone(), b.clone()),
        (Some(a), None, Some(f)) => (a.clone(), f),
        _ => return None,
    };
    let (ga, gb) = (serde_json::from_value::<GeoRef>(a.0.clone()).ok()?, serde_json::from_value::<GeoRef>(b.0.clone()).ok()?);
    let p = solidcraft_engine::doc::construct::crossing_near(doc, st, &ga, &gb, a.1).ok()?;
    let shown = proj.to_screen(p)?;
    (p.is_finite() && crate::viewport::pixel_distance(shown, pos) <= crate::snap_wake::REACH)
        .then(|| (p, json!({"type": "crossing", "a": a.0, "b": b.0, "at": [p.x, p.y, p.z]})))
}

/// Accept a click in empty space into the active model-curve pick field.
pub(crate) fn pick_empty_space(dialog: &mut Dialog, app: &SolveApp, proj: &Proj, pos: Pos2) -> bool {
    let Some(key) = active_param_key(dialog) else {
        return false;
    };
    if dialog.active_input().is_none_or(|i| i.accept & (VERTICES | POINTS | CONSTRUCTION_POINTS | SNAP_POINTS) == 0) {
        return false;
    }
    // A point of one kind, or typed, takes no click in empty space; nor one waiting for an object.
    if !matches!(crate::curve_points::active_mode(dialog), "predicted" | "any") || crate::curve_points::only_kind(dialog).is_some() {
        return false;
    }
    let Some(point) = point_at_cursor(app, proj, pos) else {
        return false;
    };
    dialog.pick(&app.session, Sel::Vertex { body: String::new(), point });
    picked(&app.session.doc, key, &mut dialog.extra, point);
    true
}

pub(crate) fn coord(doc: &solidcraft_engine::doc::Document, v: f64) -> String {
    let v = (v * 1e6).round() / 1e6;
    let v = if v == 0.0 { 0.0 } else { v };
    doc.design_length(v).1
}

pub(crate) fn eval_coord(doc: &solidcraft_engine::doc::Document, v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(t) if t.trim().is_empty() => Some(0.0),
        Value::String(t) => {
            let e = crate::length_input::expression(doc, t, ValueKind::Length);
            solidcraft_engine::doc::Document::eval_in(&std::collections::BTreeMap::new(), &e, ValueKind::Length).ok()
        }
        _ => None,
    }
}

fn store_point(extra: &mut Map<String, Value>, key: &str, coords: &[String; 3]) {
    extra.insert(key.to_string(), json!([coords[0].clone(), coords[1].clone(), coords[2].clone()]));
}

pub(crate) fn picked(doc: &solidcraft_engine::doc::Document, key: &str, extra: &mut Map<String, Value>, point: Vec3) {
    let coords = [coord(doc, point.x), coord(doc, point.y), coord(doc, point.z)];
    store_point(extra, key, &coords);
}

/// Read a typed point for `construct_ref` when the pick list is still empty.
pub(crate) fn typed_point(session: &Session, extra: &Map<String, Value>, key: &str) -> Option<Value> {
    let arr = extra.get(key)?.as_array()?;
    if arr.len() < 3 {
        return None;
    }
    let x = eval_coord(&session.doc, arr.first()?)?;
    let y = eval_coord(&session.doc, arr.get(1)?)?;
    let z = eval_coord(&session.doc, arr.get(2)?)?;
    (x.is_finite() && y.is_finite() && z.is_finite()).then(|| json!({"point": [x, y, z]}))
}
