//! Coordinate System dialog: a Type row and per-method picks (#14644).

use crate::SolveApp;
use crate::dialogs::tool_body::{PickLayout, ToolBody, picks_range, render};
use crate::dialogs::{Dialog, Kind, construct_optional, construct_ref, sels};
use crate::selection::SelInput;
use crate::tool_form::Field;
use serde_json::{Value, json};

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
        _ => "inferred",
    }
}

fn picks_for(method: usize) -> Option<(&'static str, &'static str, Vec<(&'static str, u32, &'static str, bool)>)> {
    const PLANE: u32 = crate::selection::PLANES | crate::selection::PLANAR_FACES;
    const POINT: u32 = crate::selection::VERTICES | crate::selection::POINTS | crate::selection::CONSTRUCTION_POINTS | crate::selection::SNAP_POINTS;
    const LINE: u32 = crate::selection::EDGES | crate::selection::AXES;
    const FACES: u32 = crate::selection::FACES | PLANE;
    let rows = match method {
        INFERRED => vec![("Selection", POINT | LINE | FACES, "selection", true)],
        DYNAMIC | OFFSET_CSYS => vec![("Reference coordinate system (optional)", crate::selection::FEATURES, "reference_feature", false)],
        ORIGIN_X_Y_POINTS => {
            vec![("Origin", POINT | FACES, "origin", false), ("X point", POINT, "x_point", false), ("Y point", POINT, "y_point", false)]
        }
        X_Y_ORIGIN => {
            vec![("Origin", POINT | FACES, "origin", false), ("X axis", LINE | PLANE, "x_axis", false), ("Y axis", LINE | PLANE, "y_axis", false)]
        }
        Z_X_ORIGIN => vec![
            ("Origin", POINT | FACES | crate::selection::EDGES | crate::selection::ORIGIN, "origin", false),
            ("Z direction", LINE | PLANE | FACES, "z", false),
            ("X direction", LINE | PLANE | FACES, "x", false),
        ],
        Z_Y_ORIGIN => vec![
            ("Origin", POINT | FACES, "origin", false),
            ("Z direction", LINE | PLANE | FACES, "z", false),
            ("Y direction", LINE | PLANE | FACES, "y", false),
        ],
        PLANE_VECTOR => {
            vec![("Plane", PLANE, "plane", false), ("Vector", LINE | PLANE, "vector", false), ("Origin (optional)", POINT, "origin", false)]
        }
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

fn rebuild(d: &mut Dialog, method: usize) {
    let Some((command, title, picks)) = picks_for(method) else { return };
    let inputs = picks.iter().map(|(label, accept, _, many)| SelInput::new(label, *accept, *many)).collect();
    let keys = picks.iter().map(|(_, _, key, _)| *key).collect();
    d.kind = Kind::Construct { command, title, keys, t: None, chain: None };
    d.inputs = inputs;
    d.active = 0;
}

pub fn type_row(_app: &SolveApp, d: &mut Dialog, host: &mut impl ToolBody) {
    if !matches!(&d.kind, Kind::Construct { command: "construct.coordinate_system", .. }) {
        return;
    }
    let current = method_id(d);
    let mut ty = current.min(TYPES.len() - 1);
    render(host, [Field::choice("csys_type", "Type", &mut ty, TYPES)]);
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
    if n > 0 {
        picks_range(host, d, session, 0..n, PickLayout::Inline);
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
    if let Kind::Construct { command, keys, .. } = &d.kind {
        if *command != "construct.coordinate_system" {
            return Err("not a coordinate system dialog".into());
        }
        for (i, key) in keys.iter().enumerate() {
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
