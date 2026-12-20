//! Coordinate System dialog: a Type row and per-method picks (#14644).
//!
//! The Origin of every method that has one is the point section of the 3D curve windows
//! ([`crate::curve_points`]): its Type, Reference, X/Y/Z, Follow reference and tags. The
//! "Origin and two axes" method gives its orientation with the shared direction picker
//! ([`crate::vector_pick`], the one Measure, Extrude and Draft use) for each of two axes.

use crate::SolveApp;
use crate::dialogs::tool_body::{PickLayout, ToolBody, picks_range, render};
use crate::dialogs::{Dialog, Kind, construct_optional, construct_ref, sels};
use crate::selection::SelInput;
use crate::tool_form::Field;
use serde_json::{Map, Value, json};
use solidcraft_ui_text::{tr, tr_label};

/// The ways a coordinate system can be defined, in the Type row's order.
pub const TYPES: &[&str] = &[
    "Inferred",
    "Dynamic",
    "Offset CSYS",
    "Origin, X-Point, Y-Point",
    "X-Axis, Y-Axis, Origin",
    "Z-Axis, X-Axis, Origin",
    "Z-Axis, Y-Axis, Origin",
    "Plane + Vector",
    "Three Planes",
    "Object CSYS",
    "Absolute",
    "Origin and two axes",
];
pub const INFERRED: usize = 0;
pub const DYNAMIC: usize = 1;
pub const OFFSET_CSYS: usize = 2;
pub const ORIGIN_X_Y_POINTS: usize = 3;
pub const X_Y_ORIGIN: usize = 4;
pub const Z_X_ORIGIN: usize = 5;
pub const Z_Y_ORIGIN: usize = 6;
pub const PLANE_VECTOR: usize = 7;
pub const THREE_PLANES: usize = 8;
pub const OBJECT_CSYS: usize = 9;
pub const ABSOLUTE: usize = 10;
/// The origin and two of the three axes, each given as a direction by the shared picker.
pub const AXES: usize = 11;

/// The methods the Type row no longer offers: "Origin and two axes" covers them. A saved one
/// still opens as itself.
const LEGACY: [usize; 3] = [X_Y_ORIGIN, Z_X_ORIGIN, Z_Y_ORIGIN];

/// Which two axes "Origin and two axes" gives, as the command's `axes` names them.
const AXES_SET: [&str; 3] = ["zx", "zy", "xy"];

pub(crate) fn method_id(d: &Dialog) -> usize {
    d.extra.get("csys_type").and_then(Value::as_u64).map(|n| n as usize).unwrap_or(INFERRED)
}

pub(crate) fn method_snake(id: usize) -> &'static str {
    match id {
        INFERRED => "inferred",
        DYNAMIC => "dynamic",
        OFFSET_CSYS => "offset_csys",
        ORIGIN_X_Y_POINTS => "origin_x_point_y_point",
        X_Y_ORIGIN => "x_axis_y_axis_origin",
        Z_X_ORIGIN => "z_axis_x_axis_origin",
        Z_Y_ORIGIN => "z_axis_y_axis_origin",
        PLANE_VECTOR => "plane_vector",
        THREE_PLANES => "three_planes",
        OBJECT_CSYS => "object_csys",
        ABSOLUTE => "absolute",
        AXES => "axes",
        _ => "inferred",
    }
}

fn picks_for(method: usize) -> Option<(&'static str, &'static str, Vec<(&'static str, u32, &'static str, bool)>)> {
    const PLANE: u32 = crate::selection::PLANES | crate::selection::PLANAR_FACES;
    const POINT: u32 = crate::selection::VERTICES | crate::selection::POINTS | crate::selection::CONSTRUCTION_POINTS | crate::selection::SNAP_POINTS;
    const LINE: u32 = crate::selection::EDGES | crate::selection::AXES;
    const FACES: u32 = crate::selection::FACES | PLANE;
    // The Origin takes what a 3D curve window's points take, and a design or coordinate system origin.
    const ORIGIN_POINT: u32 = POINT | crate::selection::CLOUD_POINTS | crate::selection::ORIGIN;
    let rows = match method {
        INFERRED => vec![("Selection", POINT | LINE | FACES, "selection", true)],
        DYNAMIC | OFFSET_CSYS => vec![("Reference coordinate system (optional)", crate::selection::FEATURES, "reference_feature", false)],
        ORIGIN_X_Y_POINTS => {
            vec![("Origin", ORIGIN_POINT, "origin", false), ("X point", POINT, "x_point", false), ("Y point", POINT, "y_point", false)]
        }
        X_Y_ORIGIN => {
            vec![("Origin", ORIGIN_POINT, "origin", false), ("X axis", LINE | PLANE, "x_axis", false), ("Y axis", LINE | PLANE, "y_axis", false)]
        }
        Z_X_ORIGIN => vec![
            ("Origin", ORIGIN_POINT, "origin", false),
            ("Z direction", LINE | PLANE | FACES, "z", false),
            ("X direction", LINE | PLANE | FACES, "x", false),
        ],
        Z_Y_ORIGIN => vec![
            ("Origin", ORIGIN_POINT, "origin", false),
            ("Z direction", LINE | PLANE | FACES, "z", false),
            ("Y direction", LINE | PLANE | FACES, "y", false),
        ],
        PLANE_VECTOR => {
            vec![("Plane", PLANE, "plane", false), ("Vector", LINE | PLANE, "vector", false), ("Origin (optional)", ORIGIN_POINT, "origin", false)]
        }
        // Each axis: the pick of its direction method, and a second point for two points.
        AXES => vec![
            ("Origin", ORIGIN_POINT, "origin", false),
            ("ui.csys_axis_z", crate::vector_pick::first_accepts(crate::vector_pick::INFERRED), "first", false),
            ("ui.csys_axis_second_point", crate::vector_pick::POINTS, "first_2", false),
            ("ui.csys_axis_x", crate::vector_pick::first_accepts(crate::vector_pick::INFERRED), "second", false),
            ("ui.csys_axis_second_point", crate::vector_pick::POINTS, "second_2", false),
        ],
        THREE_PLANES => vec![("X plane", PLANE, "x_plane", false), ("Y plane", PLANE, "y_plane", false), ("Z plane", PLANE, "z_plane", false)],
        OBJECT_CSYS => vec![("Object", FACES | crate::selection::FEATURES, "object", false)],
        ABSOLUTE => Vec::new(),
        _ => return None,
    };
    Some(("construct.coordinate_system", "cmd.construct.coordinate_system", rows))
}

/// A saved coordinate system back into its dialog: its type, its picks (each keeping its saved
/// reference until a new pick replaces it), its flips and its offset.
pub fn refill(s: &solidcraft_engine::Session, method: &solidcraft_engine::doc::csys::CsysMethod) -> Option<Dialog> {
    use solidcraft_engine::doc::construct::GeoRef;
    let saved = serde_json::to_value(method).ok()?;
    let tag = saved.get("method").and_then(Value::as_str)?;
    let id = (0..TYPES.len()).find(|&i| method_snake(i) == tag)?;
    let mut d = start(id);
    let keys = match &d.kind {
        Kind::Construct { keys, .. } => keys.clone(),
        _ => return None,
    };
    for (i, key) in keys.iter().enumerate() {
        let field = if *key == "reference_feature" { "reference" } else { key };
        let Some(v) = saved.get(field) else { continue };
        let Some(input) = d.inputs.get_mut(i) else { continue };
        if *key == "reference_feature" {
            input.items =
                v.as_str().and_then(|name| s.doc.find_feature(name)).map(|f| solidcraft_engine::Sel::Feature { id: f.id }).into_iter().collect();
            continue;
        }
        if input.multi {
            let refs: Vec<GeoRef> = serde_json::from_value(v.clone()).unwrap_or_default();
            input.items = refs.iter().map(|g| crate::dialogs::point_pick(s, g)).collect();
            continue;
        }
        if let Ok(g) = serde_json::from_value::<GeoRef>(v.clone()) {
            input.items = crate::dialogs::saved_pick(s, &g).into_iter().collect();
            d.extra.insert((*key).to_string(), v.clone());
        }
    }
    for key in ["z_flip", "x_flip", "y_flip", "vector_flip"] {
        if let Some(v) = saved.get(key) {
            d.extra.insert(key.into(), v.clone());
        }
    }
    if let solidcraft_engine::doc::csys::CsysMethod::Axes { axes, first, second, .. } = method {
        use solidcraft_engine::doc::csys::CsysAxes;
        d.extra.insert(
            "csys_axes".into(),
            json!(match axes {
                CsysAxes::ZX => 0,
                CsysAxes::ZY => 1,
                CsysAxes::XY => 2,
            }),
        );
        for (which, def) in [first, second].into_iter().enumerate() {
            let mut extra = Map::new();
            let chosen = crate::vector_pick::method_of(def, &mut extra);
            set_axis_state(&mut d, which, chosen, extra);
            for (j, g) in crate::vector_pick::saved_picks(def).into_iter().enumerate() {
                if let Some(input) = d.inputs.get_mut(1 + 2 * which + j) {
                    input.items = crate::dialogs::saved_pick(s, g).into_iter().collect();
                }
            }
        }
    }
    let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
    for (field, names) in [("translate", ["tx", "ty", "tz"]), ("rotate", ["rx", "ry", "rz"])] {
        if let Some(values) = saved.get(field).and_then(Value::as_array) {
            for (name, v) in names.iter().zip(values) {
                d.extra.insert((*name).into(), json!(text(v)));
            }
        }
    }
    Some(d)
}

pub fn start(method: usize) -> Dialog {
    let mut d = Dialog::new(rebuild_kind(method), Vec::new());
    d.extra.insert("csys_type".into(), json!(method));
    rebuild(&mut d, method);
    d
}

fn rebuild_kind(method: usize) -> Kind {
    let Some((command, title, picks)) = picks_for(method) else {
        return Kind::Construct {
            command: "construct.coordinate_system",
            title: "cmd.construct.coordinate_system",
            keys: vec![],
            t: None,
            chain: None,
        };
    };
    let keys = picks.iter().map(|(_, _, key, _)| *key).collect();
    Kind::Construct { command, title, keys, t: None, chain: None }
}

fn origin_index(d: &Dialog) -> Option<usize> {
    let Kind::Construct { keys, .. } = &d.kind else { return None };
    keys.iter().position(|k| *k == "origin")
}

fn rebuild(d: &mut Dialog, method: usize) {
    let Some((command, title, picks)) = picks_for(method) else { return };
    // The origin stays when the method changes to one that has an origin too.
    let origin = origin_index(d).and_then(|i| d.inputs.get(i)).map(|i| i.items.clone()).filter(|items| !items.is_empty());
    let inputs = picks
        .iter()
        .map(|(label, accept, key, many)| {
            let mut input = SelInput::new(label, *accept, *many);
            if *key == "origin" {
                input.tip = Some("dialog.model_curve_point_tip");
            }
            input
        })
        .collect();
    let keys = picks.iter().map(|(_, _, key, _)| *key).collect();
    d.kind = Kind::Construct { command, title, keys, t: None, chain: None };
    d.inputs = inputs;
    d.active = 0;
    if let (Some(items), Some(i)) = (origin, origin_index(d))
        && let Some(input) = d.inputs.get_mut(i)
    {
        input.items = items;
        // The next pick is for the input after it.
        d.active = (0..d.inputs.len()).find(|&j| d.inputs.get(j).is_some_and(|inp| inp.items.is_empty())).unwrap_or(0);
    }
}

/// The method, and its settings (reverse, typed components, the place along a path), of the
/// direction picker for axis `which` (0 the first axis given, 1 the second).
fn axis_state(d: &Dialog, which: usize) -> (usize, Map<String, Value>) {
    let (method, extra) = [("csys_first_method", "csys_first"), ("csys_second_method", "csys_second")][which.min(1)];
    let chosen = d.extra.get(method).and_then(Value::as_u64).map_or(crate::vector_pick::INFERRED, |n| n as usize);
    (chosen, d.extra.get(extra).and_then(Value::as_object).cloned().unwrap_or_default())
}

fn set_axis_state(d: &mut Dialog, which: usize, method: usize, extra: Map<String, Value>) {
    let (m, e) = [("csys_first_method", "csys_first"), ("csys_second_method", "csys_second")][which.min(1)];
    d.extra.insert(m.into(), json!(method));
    d.extra.insert(e.into(), Value::Object(extra));
}

/// Which two axes are given: an index into [`AXES_SET`].
fn axes_set(d: &Dialog) -> usize {
    d.extra.get("csys_axes").and_then(Value::as_u64).map_or(0, |n| (n as usize).min(AXES_SET.len() - 1))
}

/// The labels of the first and second axis given, for the axes chosen.
fn axis_labels(set: usize) -> [&'static str; 2] {
    match set {
        1 => ["ui.csys_axis_z", "ui.csys_axis_y"],
        2 => ["ui.csys_axis_x", "ui.csys_axis_y"],
        _ => ["ui.csys_axis_z", "ui.csys_axis_x"],
    }
}

/// Whether input `i` of "Origin and two axes" is shown: an axis's first pick when its method takes
/// one, its second when the method takes two points.
fn axis_input_shown(d: &Dialog, i: usize) -> bool {
    if i == 0 {
        return true;
    }
    let which = (i - 1) / 2;
    let (method, _) = axis_state(d, which);
    let base = 1 + 2 * which;
    if i == base { crate::vector_pick::first_accepts(method) != 0 } else { crate::vector_pick::takes_second(method, sels(d, base).first()) }
}

/// Keep each axis's pick boxes to what its method takes, and the next pick on one that is shown.
fn sync_axes(d: &mut Dialog) {
    let labels = axis_labels(axes_set(d));
    for (which, label) in labels.into_iter().enumerate() {
        let (method, _) = axis_state(d, which);
        let base = 1 + 2 * which;
        let accepts = crate::vector_pick::first_accepts(method);
        if let Some(input) = d.inputs.get_mut(base) {
            input.label = label;
            if input.accept != accepts {
                input.accept = accepts;
                input.items.clear();
            }
        }
        if !crate::vector_pick::takes_second(method, sels(d, base).first())
            && let Some(input) = d.inputs.get_mut(base + 1)
        {
            input.items.clear();
        }
    }
    if !axis_input_shown(d, d.active) {
        let n = d.inputs.len();
        let next = (0..n).find(|&i| axis_input_shown(d, i) && sels(d, i).is_empty()).or_else(|| (0..n).find(|&i| axis_input_shown(d, i)));
        if let Some(i) = next {
            d.active = i;
        }
    }
}

pub fn type_row(_app: &SolveApp, d: &mut Dialog, host: &mut impl ToolBody) {
    if !matches!(&d.kind, Kind::Construct { command: "construct.coordinate_system", .. }) {
        return;
    }
    let current = method_id(d);
    // The older axis methods are not offered, unless one is what is being edited.
    let offered: Vec<usize> = (0..TYPES.len()).filter(|i| !LEGACY.contains(i) || *i == current).collect();
    let labels: Vec<&str> = offered.iter().filter_map(|i| TYPES.get(*i).copied()).collect();
    let mut at = offered.iter().position(|i| *i == current).unwrap_or(0);
    render(host, [Field::choice("csys_type", "Type", &mut at, &labels)]);
    let ty = offered.get(at).copied().unwrap_or(current).min(TYPES.len() - 1);
    if ty != current {
        d.extra.insert("csys_type".into(), json!(ty));
        rebuild(d, ty);
        d.error = None;
    }
    if ty == Z_X_ORIGIN
        && let Kind::Construct { keys, .. } = &mut d.kind
    {
        for (i, key) in keys.iter().enumerate() {
            if matches!(*key, "z" | "x") && d.inputs.get_mut(i).is_some() {
                d.inputs[i].tip = Some("ui.csys_optional_axis_tip");
            }
        }
    }
}

pub fn render_picks(app: &SolveApp, d: &mut Dialog, host: &mut impl ToolBody, session: &solidcraft_engine::Session) {
    if !matches!(&d.kind, Kind::Construct { command: "construct.coordinate_system", .. }) {
        return;
    }
    type_row(app, d, host);
    let method = method_id(d);
    flip_toggles(d, host, method);
    offset_fields(d, host, session, method);
    let n = d.inputs.len();
    if method == AXES {
        sync_axes(d);
        origin_rows(app, d, host, session);
        axes_rows(app, d, host, session);
        return;
    }
    match origin_index(d) {
        // Everything before the Origin, the Origin as a curve window's point, then the rest.
        Some(o) => {
            picks_range(host, d, session, 0..o, PickLayout::Inline);
            origin_rows(app, d, host, session);
            picks_range(host, d, session, o + 1..n, PickLayout::Inline);
        }
        None => {
            if n > 0 {
                picks_range(host, d, session, 0..n, PickLayout::Inline);
            }
            // A method with no Origin pick still has an origin: say where an edited one is.
            origin_hint(app, d, host, session);
        }
    }
}

/// The Origin: the point section of the 3D curve windows, and where the origin works out to be.
fn origin_rows(app: &SolveApp, d: &mut Dialog, host: &mut impl ToolBody, session: &solidcraft_engine::Session) {
    crate::curve_points::rows(app, d, host);
    origin_hint(app, d, host, session);
}

/// "Origin at X, Y, Z": the Origin pick's point, else, for a coordinate system being edited, where
/// it is now (every method, whether or not it has an Origin pick).
fn origin_hint(app: &SolveApp, d: &Dialog, host: &mut impl ToolBody, session: &solidcraft_engine::Session) {
    // An edit rolls the timeline back to before the feature, so its frame is read from the
    // design as it was when the edit began.
    let before = app.editing_state.as_ref().map_or(session, |e| &e.original);
    let saved = d.editing.and_then(|(id, _)| solidcraft_engine::view::construction_frames(before).into_iter().find(|f| f.0 == id)).map(|f| f.2);
    if let Some(at) = crate::curve_points::origin_now(d).or(saved) {
        let text = tr!("ui.csys_origin_at", point = &crate::curve_points::coords_text(app, at));
        render(host, [Field::hint("csys_origin_now", &text)]);
    }
}

/// Which two axes are given, then each one's direction by the shared picker, with its picks.
fn axes_rows(app: &SolveApp, d: &mut Dialog, host: &mut impl ToolBody, session: &solidcraft_engine::Session) {
    let labels = [tr("ui.csys_axes_zx"), tr("ui.csys_axes_zy"), tr("ui.csys_axes_xy")];
    let mut set = axes_set(d);
    render(host, [Field::choice("csys_axes", tr_label("ui.csys_axes_label"), &mut set, &labels)]);
    d.extra.insert("csys_axes".into(), json!(set));
    sync_axes(d);
    let names = axis_labels(set);
    for (which, name) in names.into_iter().enumerate() {
        let (mut method, mut extra) = axis_state(d, which);
        crate::vector_pick::fields(app, host, &format!("csys_axis_{which}"), name, &mut method, &mut extra);
        set_axis_state(d, which, method, extra);
        sync_axes(d);
        let base = 1 + 2 * which;
        let shown = crate::vector_pick::picks(method, sels(d, base).first());
        if shown > 0 {
            picks_range(host, d, session, base..base + shown, PickLayout::Inline);
        }
    }
}

fn offset_fields(d: &mut Dialog, host: &mut impl ToolBody, session: &solidcraft_engine::Session, method: usize) {
    if !matches!(method, DYNAMIC | OFFSET_CSYS) {
        return;
    }
    let z = || crate::length_input::default(&session.doc, "0");
    let a = || "0 deg".to_string();
    let mut tx = d.extra.get("tx").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(z);
    let mut ty = d.extra.get("ty").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(z);
    let mut tz = d.extra.get("tz").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(z);
    let mut rx = d.extra.get("rx").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(a);
    let mut ry = d.extra.get("ry").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(a);
    let mut rz = d.extra.get("rz").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(a);
    render(
        host,
        [
            Field::expr("tx", "X offset", &mut tx, ""),
            Field::expr("ty", "Y offset", &mut ty, ""),
            Field::expr("tz", "Z offset", &mut tz, ""),
            Field::expr("rx", "X rotation", &mut rx, ""),
            Field::expr("ry", "Y rotation", &mut ry, ""),
            Field::expr("rz", "Z rotation", &mut rz, ""),
        ],
    );
    d.extra.insert("tx".into(), json!(tx));
    d.extra.insert("ty".into(), json!(ty));
    d.extra.insert("tz".into(), json!(tz));
    d.extra.insert("rx".into(), json!(rx));
    d.extra.insert("ry".into(), json!(ry));
    d.extra.insert("rz".into(), json!(rz));
}

fn flip_toggles(d: &mut Dialog, host: &mut impl ToolBody, method: usize) {
    const DIR: [&str; 2] = ["Forward", "Reverse"];
    let z_flip = d.extra.get("z_flip").and_then(Value::as_bool).unwrap_or(false);
    let x_flip = d.extra.get("x_flip").and_then(Value::as_bool).unwrap_or(false);
    let y_flip = d.extra.get("y_flip").and_then(Value::as_bool).unwrap_or(false);
    let vf = d.extra.get("vector_flip").and_then(Value::as_bool).unwrap_or(false);
    match method {
        Z_X_ORIGIN => {
            let mut z = usize::from(z_flip);
            let mut x = usize::from(x_flip);
            render(host, [Field::choice("z_flip", "Z direction", &mut z, &DIR), Field::choice("x_flip", "X direction", &mut x, &DIR)]);
            d.extra.insert("z_flip".into(), json!(z == 1));
            d.extra.insert("x_flip".into(), json!(x == 1));
        }
        Z_Y_ORIGIN => {
            let mut z = usize::from(z_flip);
            let mut y = usize::from(y_flip);
            render(host, [Field::choice("z_flip", "Z direction", &mut z, &DIR), Field::choice("y_flip", "Y direction", &mut y, &DIR)]);
            d.extra.insert("z_flip".into(), json!(z == 1));
            d.extra.insert("y_flip".into(), json!(y == 1));
        }
        X_Y_ORIGIN => {
            let mut x = usize::from(x_flip);
            let mut y = usize::from(y_flip);
            render(host, [Field::choice("x_flip", "X direction", &mut x, &DIR), Field::choice("y_flip", "Y direction", &mut y, &DIR)]);
            d.extra.insert("x_flip".into(), json!(x == 1));
            d.extra.insert("y_flip".into(), json!(y == 1));
        }
        PLANE_VECTOR => {
            let mut v = usize::from(vf);
            render(host, [Field::choice("vector_flip", "Vector", &mut v, &DIR)]);
            d.extra.insert("vector_flip".into(), json!(v == 1));
        }
        _ => {}
    }
}

pub fn params(app: &SolveApp, d: &Dialog) -> Result<Value, String> {
    let method = method_id(d);
    let mut p = serde_json::Map::new();
    p.insert("method".into(), json!(method_snake(method)));
    if method == AXES {
        p.insert("origin".into(), crate::curve_points::origin_reference(app, d)?);
        p.insert("axes".into(), json!(AXES_SET[axes_set(d)]));
        for (which, key) in ["first", "second"].into_iter().enumerate() {
            let (chosen, extra) = axis_state(d, which);
            let base = 1 + 2 * which;
            let vector = crate::vector_pick::param(app, &extra, chosen, sels(d, base).first(), sels(d, base + 1).first())?;
            p.insert(key.into(), vector.ok_or_else(|| tr("ui.csys_axis_choose").to_string())?);
        }
        return Ok(Value::Object(p));
    }
    if let Kind::Construct { command, keys, .. } = &d.kind {
        if *command != "construct.coordinate_system" {
            return Err("not a coordinate system dialog".into());
        }
        for (i, key) in keys.iter().enumerate() {
            // The Origin is the curve windows' point: its reference as that section made it.
            if *key == "origin" {
                if sels(d, i).is_empty() && d.extra.get("origin").is_none() && method == PLANE_VECTOR {
                    continue;
                }
                p.insert("origin".into(), crate::curve_points::origin_reference(app, d)?);
                continue;
            }
            if sels(d, i).is_empty()
                && d.extra.get(*key).is_none()
                && (construct_optional(command, key) || *key == "origin" && method == PLANE_VECTOR)
            {
                continue;
            }
            if d.inputs.get(i).is_some_and(|inp| inp.multi) {
                let picked = sels(d, i);
                if picked.is_empty() && method == INFERRED {
                    return Err("pick geometry to infer a coordinate system".into());
                }
                let refs = picked.iter().map(|sel| construct_ref(app, sel)).collect::<Result<Vec<_>, _>>()?;
                p.insert((*key).to_string(), Value::Array(refs));
                continue;
            }
            if method == ABSOLUTE {
                continue;
            }
            let input = d.inputs.get(i).map_or("", |inp| inp.label);
            if *key == "reference_feature" {
                if let Some(solidcraft_engine::Sel::Feature { id }) = sels(d, i).first()
                    && let Some(name) = app.session.doc.feature(*id).map(|f| f.name.clone())
                {
                    p.insert("reference".into(), json!(name));
                }
                continue;
            }
            let sel = sels(d, i).first();
            if sel.is_none() && d.extra.get(*key).is_none() {
                if *key == "origin" && method == PLANE_VECTOR {
                    continue;
                }
                if construct_optional(command, key) {
                    continue;
                }
                return Err(format!("pick the {}", input.to_lowercase()));
            }
            p.insert(
                (*key).to_string(),
                match d.extra.get(*key) {
                    Some(saved) => saved.clone(),
                    None => construct_ref(app, sel.ok_or_else(|| format!("pick the {}", input.to_lowercase()))?)?,
                },
            );
        }
    }
    for key in ["z_flip", "x_flip", "y_flip", "vector_flip"] {
        if let Some(v) = d.extra.get(key) {
            p.insert((*key).into(), v.clone());
        }
    }
    if matches!(method, DYNAMIC | OFFSET_CSYS) {
        p.insert(
            "translate".into(),
            json!([
                d.extra.get("tx").and_then(|v| v.as_str()).unwrap_or("0"),
                d.extra.get("ty").and_then(|v| v.as_str()).unwrap_or("0"),
                d.extra.get("tz").and_then(|v| v.as_str()).unwrap_or("0"),
            ]),
        );
        p.insert(
            "rotate".into(),
            json!([
                d.extra.get("rx").and_then(|v| v.as_str()).unwrap_or("0 deg"),
                d.extra.get("ry").and_then(|v| v.as_str()).unwrap_or("0 deg"),
                d.extra.get("rz").and_then(|v| v.as_str()).unwrap_or("0 deg"),
            ]),
        );
        if let Some(solidcraft_engine::Sel::Feature { id }) = sels(d, 0).first()
            && let Some(name) = app.session.doc.feature(*id).map(|f| f.name.clone())
        {
            p.insert("reference".into(), json!(name));
        }
    }
    Ok(Value::Object(p))
}
