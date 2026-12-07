//! Picking points for SOLID ▸ CONSTRUCT model curves (`curve.line`, `curve.spline`, `curve.arc`, `curve.helix`)
//! when the ray hits no geometry: project onto a work plane, snap to the sketch grid when it
//! applies, and accept typed X/Y/Z in the dialog.

use egui::Pos2;
use serde_json::{Map, Value, json};
use solidcore_record::{Plane, Vec3};
use solidcraft_engine::geom::prelude::*;
use solidcraft_engine::Session;
use solidcraft_engine::Sel;
use solidcraft_engine::doc::expr::Kind as ValueKind;

use crate::SolveApp;
use crate::dialogs::tool_body::{ToolBody, render};
use crate::dialogs::{Dialog, Kind, plane_by_name};
use crate::selection::{CONSTRUCTION_POINTS, POINTS, SNAP_POINTS, VERTICES};
use crate::tool_form::Field;
use crate::viewport::Proj;

pub(crate) fn is_curve_command(command: &str) -> bool {
    matches!(command, "curve.line" | "curve.spline" | "curve.arc" | "curve.helix")
}

fn construct_curve(d: &Dialog) -> Option<(&str, &[&'static str])> {
    let Kind::Construct { command, keys, .. } = &d.kind else {
        return None;
    };
    is_curve_command(command).then_some((command, keys.as_slice()))
}

/// Active construct parameter key for the waiting pick (start, end, through, points).
pub(crate) fn active_param_key(d: &Dialog) -> Option<&'static str> {
    let (_, keys) = construct_curve(d)?;
    keys.get(d.active).copied()
}

/// The plane empty-space clicks land on: the open sketch's plane, a selected datum or
/// construction plane, the view plane through the camera target, or the XY origin plane.
pub(crate) fn work_plane(app: &SolveApp) -> Plane {
    if let Ok(Some(p)) = solidcraft_engine::view::open_sketch_plane(&app.session) {
        return p;
    }
    if let Some(Sel::Plane { name }) = app.session.selection.iter().find(|s| matches!(s, Sel::Plane { .. })) {
        if let Some(p) = plane_by_name(&app.session, name) {
            return p;
        }
    }
    let back = app.cam.back();
    if back.z.abs() > 1.0 - 1e-6 {
        return plane_by_name(&app.session, "XY").unwrap_or_else(|| Plane::named("XY").expect("XY plane"));
    }
    Plane::from_normal(app.cam.target, back).unwrap_or_else(|| Plane::named("XY").expect("XY plane"))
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

/// Accept a click in empty space into the active model-curve pick field.
pub(crate) fn pick_empty_space(dialog: &mut Dialog, app: &SolveApp, proj: &Proj, pos: Pos2) -> bool {
    let Some((_, keys)) = construct_curve(dialog) else {
        return false;
    };
    let inp = dialog.active_input().filter(|i| i.accept & (VERTICES | POINTS | CONSTRUCTION_POINTS | SNAP_POINTS) != 0);
    let Some(inp) = inp else {
        return false;
    };
    let _ = inp;
    let Some(key) = keys.get(dialog.active).copied() else {
        return false;
    };
    let Some(point) = point_at_cursor(app, proj, pos) else {
        return false;
    };
    dialog.pick(&app.session, Sel::Vertex { body: String::new(), point });
    picked(&app.session.doc, key, &mut dialog.extra, point);
    true
}

fn coord(doc: &solidcraft_engine::doc::Document, v: f64) -> String {
    let v = (v * 1e6).round() / 1e6;
    let v = if v == 0.0 { 0.0 } else { v };
    doc.design_length(v).1
}

fn eval_coord(doc: &solidcraft_engine::doc::Document, v: &Value) -> Option<f64> {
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

fn current_coords(session: &Session, extra: &Map<String, Value>, key: &str) -> [String; 3] {
    let doc = &session.doc;
    let point = extra.get(key).and_then(Value::as_array);
    let read = |i: usize| {
        point
            .and_then(|p| p.get(i))
            .and_then(|v| eval_coord(doc, v))
            .map(|v| coord(doc, v))
            .unwrap_or_else(|| crate::dialogs::length_default(session, "0"))
    };
    [read(0), read(1), read(2)]
}

fn store_point(extra: &mut Map<String, Value>, key: &str, coords: &[String; 3]) {
    extra.insert(key.to_string(), json!([coords[0].clone(), coords[1].clone(), coords[2].clone()]));
}

pub(crate) fn picked(doc: &solidcraft_engine::doc::Document, key: &str, extra: &mut Map<String, Value>, point: Vec3) {
    let coords = [coord(doc, point.x), coord(doc, point.y), coord(doc, point.z)];
    store_point(extra, key, &coords);
}

/// X, Y and Z for the active model-curve pick. Enter in a field stores the point for OK.
pub(crate) fn rows(host: &mut impl ToolBody, app: &SolveApp, d: &mut Dialog) -> bool {
    let Some(key) = active_param_key(d) else {
        return false;
    };
    let doc = &app.session.doc;
    let mut coords = current_coords(&app.session, &d.extra, key);
    let before = coords.clone();
    let mut enter = false;
    for (label, value) in ["X", "Y", "Z"].into_iter().zip(coords.iter_mut()) {
        let id = format!("curve_pt_{key}_{label}");
        enter |= render(host, [Field::expr(&id, label, value, "")]);
    }
    if coords != before {
        store_point(&mut d.extra, key, &coords);
        let values: Vec<Value> = coords.iter().map(|t| Value::String(t.clone())).collect();
        if let (Some(x), Some(y), Some(z)) = (
            values.first().and_then(|v| eval_coord(doc, v)),
            values.get(1).and_then(|v| eval_coord(doc, v)),
            values.get(2).and_then(|v| eval_coord(doc, v)),
        ) {
            let point = Vec3::new(x, y, z);
            if point.is_finite() && let Some(inp) = d.inputs.get_mut(d.active) {
                inp.items = vec![Sel::Vertex { body: String::new(), point }];
                d.awaiting_pick = false;
                d.pick_refused = None;
            }
        }
    }
    enter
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::Harness;
    use serde_json::json;

    #[test]
    fn empty_space_click_fills_line_start() {
        let mut h = Harness::new();
        h.step(&json!({"call": "ui.view", "params": {"view": "top"}})).unwrap();
        h.step(&json!({"start": "curve.line"})).unwrap();
        h.frames(2);
        h.step(&json!({"click": {"world": [40.0, 25.0, 0.0]}})).unwrap();
        h.frames(2);
        let d = h.app.dialog.as_ref().expect("line dialog");
        assert_eq!(d.inputs[0].items.len(), 1, "start picked in empty space");
        let Sel::Vertex { point, body } = &d.inputs[0].items[0] else {
            panic!("expected vertex pick");
        };
        assert!(body.is_empty());
        assert!((point.x - 40.0).abs() < 1e-6 && (point.y - 25.0).abs() < 1e-6);
    }

    #[test]
    fn typed_coordinates_place_line_end() {
        let mut h = Harness::new();
        h.step(&json!({"start": "curve.line"})).unwrap();
        h.frames(2);
        h.step(&json!({"click": {"world": [0.0, 0.0, 0.0]}})).unwrap();
        h.frames(2);
        h.step(&json!({"text": "50"})).unwrap();
        h.frames(1);
        h.step(&json!({"key": "Tab"})).unwrap();
        h.step(&json!({"text": "0"})).unwrap();
        h.step(&json!({"key": "Tab"})).unwrap();
        h.step(&json!({"text": "0"})).unwrap();
        h.frames(2);
        let d = h.app.dialog.as_ref().unwrap();
        assert_eq!(d.inputs[1].items.len(), 1, "end from typed coords");
        let Sel::Vertex { point, .. } = &d.inputs[1].items[0] else {
            panic!("expected vertex pick");
        };
        assert!((point.x - 50.0).abs() < 1e-6);
    }
}