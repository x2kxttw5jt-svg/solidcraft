//! The vector picker: one way to give a direction, shared by the tools that take one (Measure's
//! direction, Extrude's Along). A method list (inferred from the picks, two points, along an edge
//! or axis, tangent to a curve, a face's or plane's normal, X, Y, Z, typed components, the view
//! direction), up to two picks, and Reverse. What it sends is the command's
//! `{"vector": {"method", ..., "reverse"}}`; the view direction is sent as the components it had
//! when picked, since the view is not part of the design.

use serde_json::{Map, Value, json};
use solidcraft_engine::Sel;

use crate::SolveApp;
use crate::selection::{self, Accept};

/// The methods in the order the list shows them: their labels.
pub(crate) const METHODS: &[&str] = &[
    "ui.vector.none",
    "ui.vector.inferred",
    "ui.vector.two_points",
    "ui.vector.along",
    "ui.vector.tangent",
    "ui.vector.normal",
    "ui.vector.x",
    "ui.vector.y",
    "ui.vector.z",
    "ui.vector.components",
    "ui.vector.view",
];
pub(crate) const NONE: usize = 0;
pub(crate) const INFERRED: usize = 1;
pub(crate) const TWO_POINTS: usize = 2;
pub(crate) const ALONG: usize = 3;
pub(crate) const TANGENT: usize = 4;
pub(crate) const NORMAL: usize = 5;
pub(crate) const X: usize = 6;
pub(crate) const Z: usize = 8;
pub(crate) const COMPONENTS: usize = 9;
pub(crate) const VIEW: usize = 10;

/// What a point pick may be.
pub(crate) const POINTS: Accept = selection::POINTS
    | selection::VERTICES
    | selection::CONSTRUCTION_POINTS
    | selection::ORIGIN
    | selection::SNAP_POINTS
    | selection::SKETCH_POINTS
    | selection::EXTERNAL_POINTS;

/// The settings kept with the picks in a dialog's `extra`.
const REVERSE: &str = "vector_reverse";
const DIR: &str = "vector_dir";
const T: &str = "vector_t";
/// The view direction as it was when picked.
const VIEWED: &str = "vector_viewed";

/// What the first pick of `method` may be; nothing for a method that takes no pick.
pub(crate) fn first_accepts(method: usize) -> Accept {
    match method {
        INFERRED => {
            POINTS
                | selection::FACES
                | selection::EDGES
                | selection::AXES
                | selection::PLANES
                | selection::SKETCH_LINES
                | selection::CURVES
                | selection::MODEL_CURVES
        }
        TWO_POINTS => POINTS,
        ALONG => selection::AXES | selection::EDGES | selection::FACES | selection::SKETCH_LINES | selection::MODEL_CURVES,
        TANGENT => selection::EDGES | selection::CURVES | selection::SKETCH_LINES,
        NORMAL => selection::FACES | selection::PLANES,
        _ => 0,
    }
}

/// Whether `method` takes a second pick after `first`: the end of two points, also when the
/// inferred method's first pick is a point.
pub(crate) fn takes_second(method: usize, first: Option<&Sel>) -> bool {
    method == TWO_POINTS || (method == INFERRED && first.is_some_and(is_point))
}

/// How many picks `method` shows boxes for.
pub(crate) fn picks(method: usize, first: Option<&Sel>) -> usize {
    match first_accepts(method) {
        0 => 0,
        _ if takes_second(method, first) || method == TWO_POINTS => 2,
        _ => 1,
    }
}

/// What to tell the user to pick for `method`.
pub(crate) fn hint(method: usize) -> &'static str {
    match method {
        INFERRED => "ui.vector.inferred_hint",
        TWO_POINTS => "ui.vector.two_points_hint",
        ALONG => "ui.vector.along_hint",
        TANGENT => "ui.vector.tangent_hint",
        NORMAL => "ui.vector.normal_hint",
        COMPONENTS => "ui.vector.components_hint",
        VIEW => "ui.vector.view_hint",
        _ => "ui.vector.axis_hint",
    }
}

/// Whether a pick is a point: one end of a two-point direction.
pub(crate) fn is_point(sel: &Sel) -> bool {
    matches!(
        sel,
        Sel::Vertex { .. }
            | Sel::SketchPoint { .. }
            | Sel::PlacedSketchPoint { .. }
            | Sel::SketchMidpoint { .. }
            | Sel::ExternalSketchPoint { .. }
            | Sel::ConstructionPoint { .. }
            | Sel::PointCloudPoint { .. }
    )
}

/// Whether Reverse is on.
pub(crate) fn reversed(extra: &Map<String, Value>) -> bool {
    extra.get(REVERSE).and_then(Value::as_bool).unwrap_or(false)
}

fn text(extra: &Map<String, Value>, key: &str, i: usize, default: &str) -> String {
    match extra.get(key) {
        Some(Value::Array(a)) => a.get(i).and_then(Value::as_str).unwrap_or(default).to_string(),
        Some(Value::String(s)) if i == 0 => s.clone(),
        _ => default.to_string(),
    }
}

/// The parameter the picker gives: `{"vector": {...}}`, `None` for no direction, or what is
/// still to pick.
pub(crate) fn param(
    app: &SolveApp,
    extra: &Map<String, Value>,
    method: usize,
    first: Option<&Sel>,
    second: Option<&Sel>,
) -> Result<Option<Value>, String> {
    let r = |sel: &Sel| crate::dialogs::construct_ref(app, sel);
    let need_first = || first.ok_or_else(|| solidcraft_ui_text::tr_label(hint(method)).to_string());
    let body = match method {
        NONE => return Ok(None),
        X..=Z => {
            let axis = ["X", "Y", "Z"].get(method - X).copied().unwrap_or("Z");
            json!({"method": "axis", "axis": axis})
        }
        COMPONENTS => {
            let dir: Vec<String> = (0..3).map(|i| text(extra, DIR, i, if i == 2 { "1" } else { "0" })).collect();
            json!({"method": "components", "dir": dir})
        }
        VIEW => {
            let seen = extra.get(VIEWED).cloned().unwrap_or_else(|| {
                let v = app.cam.target - app.cam.eye();
                json!([v.x, v.y, v.z])
            });
            json!({"method": "components", "dir": seen})
        }
        TWO_POINTS => {
            let a = need_first()?;
            let b = second.ok_or_else(|| solidcraft_ui_text::tr_label("ui.vector.second_point").to_string())?;
            json!({"method": "two_points", "from": r(a)?, "to": r(b)?})
        }
        ALONG => json!({"method": "along", "of": r(need_first()?)?}),
        TANGENT => json!({"method": "tangent", "path": r(need_first()?)?, "t": text(extra, T, 0, "0.5")}),
        NORMAL => {
            let face = need_first()?;
            first_resolving(app, normal_candidates(app, face)?).ok_or_else(|| solidcraft_ui_text::tr_label("ui.vector.no_direction").to_string())?
        }
        _ => {
            let a = need_first()?;
            if is_point(a) {
                let b = second.ok_or_else(|| solidcraft_ui_text::tr_label("ui.vector.second_point").to_string())?;
                json!({"method": "two_points", "from": r(a)?, "to": r(b)?})
            } else {
                first_resolving(app, inferred_candidates(app, a)?)
                    .ok_or_else(|| solidcraft_ui_text::tr_label("ui.vector.no_direction").to_string())?
            }
        }
    };
    let mut body = body;
    if reversed(extra) {
        body["reverse"] = json!(true);
    }
    Ok(Some(json!({"vector": body})))
}

/// A face's normal: the plane's for a flat face or a plane, else where the face was picked.
fn normal_candidates(app: &SolveApp, face: &Sel) -> Result<Vec<Value>, String> {
    let f = crate::dialogs::construct_ref(app, face)?;
    let mut out = vec![json!({"method": "normal", "face": f})];
    if let Sel::Face { point, .. } = face {
        out.push(json!({"method": "normal_at", "face": f, "point": {"point": [point.x, point.y, point.z]}}));
    }
    Ok(out)
}

/// What a pick most likely means as a direction, in order: a straight edge, a line or an axis
/// along itself; a round edge or face along its axis; a flat face or a plane along its normal;
/// a curved face along its normal where picked; a curve along its tangent.
fn inferred_candidates(app: &SolveApp, sel: &Sel) -> Result<Vec<Value>, String> {
    let r = crate::dialogs::construct_ref(app, sel)?;
    Ok(match sel {
        Sel::Face { .. } => {
            let mut out = vec![json!({"method": "normal", "face": r}), json!({"method": "along", "of": r})];
            out.extend(normal_candidates(app, sel)?.into_iter().skip(1));
            out
        }
        Sel::Plane { .. } => vec![json!({"method": "normal", "face": r})],
        _ => vec![json!({"method": "along", "of": r}), json!({"method": "tangent", "path": r, "t": "0.5"})],
    })
}

/// The first of `candidates` that gives a direction now.
fn first_resolving(app: &SolveApp, candidates: Vec<Value>) -> Option<Value> {
    candidates.into_iter().find(|c| solidcraft_engine::vector_unit(&app.session, &json!({"vector": c})).is_some())
}

/// The unit direction the picker gives now, for the arrow and a measurement along it.
pub(crate) fn unit(
    app: &SolveApp,
    extra: &Map<String, Value>,
    method: usize,
    first: Option<&Sel>,
    second: Option<&Sel>,
) -> Option<solidcraft_engine::kernel::api::Vec3> {
    let p = param(app, extra, method, first, second).ok()??;
    solidcraft_engine::vector_unit(&app.session, &p)
}

/// The method list, Reverse and the method's own settings (components, the place along a
/// path), drawn into a tool's panel. `id` keeps the controls apart from the tool's own. Returns
/// whether anything changed.
pub(crate) fn fields(
    app: &SolveApp,
    host: &mut impl crate::dialogs::tool_body::ToolBody,
    id: &str,
    label: &'static str,
    method: &mut usize,
    extra: &mut Map<String, Value>,
) -> bool {
    use crate::tool_form::Field;
    let labels: Vec<String> = METHODS.iter().map(|k| solidcraft_ui_text::tr_label(k).to_string()).collect();
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let before = (*method, extra.clone());
    let choice_id = format!("{id}_method");
    crate::dialogs::tool_body::render(host, [Field::choice(&choice_id, label, method, &refs).target("vector:method")]);
    if *method == NONE {
        return before.0 != *method;
    }
    let hint_id = format!("{id}_hint");
    let hint_text = solidcraft_ui_text::tr_label(hint(*method)).to_string();
    crate::dialogs::tool_body::render(host, [Field::hint(&hint_id, &hint_text)]);
    if *method == COMPONENTS {
        let mut dir: Vec<String> = (0..3).map(|i| text(extra, DIR, i, if i == 2 { "1" } else { "0" })).collect();
        let ids: Vec<String> = ["x", "y", "z"].iter().map(|c| format!("{id}_{c}")).collect();
        let [x, y, z] = &mut dir[..] else { return false };
        crate::dialogs::tool_body::render(
            host,
            [Field::expr(&ids[0], "X", x, ""), Field::expr(&ids[1], "Y", y, ""), Field::expr(&ids[2], "Z", z, "")],
        );
        extra.insert(DIR.into(), json!(dir));
    }
    if *method == TANGENT {
        let mut t = text(extra, T, 0, "0.5");
        let t_id = format!("{id}_t");
        crate::dialogs::tool_body::render(host, [Field::expr(&t_id, solidcraft_ui_text::tr_label("ui.vector.position"), &mut t, "0 … 1")]);
        extra.insert(T.into(), json!(t));
    }
    if *method == VIEW && (before.0 != VIEW || !extra.contains_key(VIEWED)) {
        // The view as it is when the method is chosen: turning the view later leaves it.
        let v = app.cam.target - app.cam.eye();
        extra.insert(VIEWED.into(), json!([v.x, v.y, v.z]));
    }
    let mut reverse = reversed(extra);
    let reverse_id = format!("{id}_reverse");
    crate::dialogs::tool_body::render(
        host,
        [Field::toggle(&reverse_id, solidcraft_ui_text::tr_label("ui.vector.reverse"), &mut reverse).target("vector:reverse")],
    );
    extra.insert(REVERSE.into(), json!(reverse));
    before.0 != *method || before.1 != *extra
}

/// The picker set from a saved direction: its method index, with `extra` holding its settings.
/// The picks it names are the caller's to put back. `None` for a direction it does not show.
pub(crate) fn method_of(saved: &solidcraft_engine::doc::VectorDef, extra: &mut Map<String, Value>) -> usize {
    use solidcraft_engine::doc::{FrameAxis, VectorMethod};
    extra.insert(REVERSE.into(), json!(saved.reverse));
    match &saved.method {
        VectorMethod::Axis { axis } => match axis {
            FrameAxis::X => X,
            FrameAxis::Y => X + 1,
            FrameAxis::Z => Z,
        },
        VectorMethod::Components { dir } => {
            extra.insert(DIR.into(), json!(dir.iter().map(ToString::to_string).collect::<Vec<_>>()));
            COMPONENTS
        }
        VectorMethod::TwoPoints { .. } => TWO_POINTS,
        VectorMethod::Along { .. } => ALONG,
        VectorMethod::Tangent { t, .. } => {
            extra.insert(T.into(), json!(t.to_string()));
            TANGENT
        }
        VectorMethod::Normal { .. } | VectorMethod::NormalAt { .. } => NORMAL,
    }
}

/// The references a saved direction picks, in pick order.
pub(crate) fn saved_picks(saved: &solidcraft_engine::doc::VectorDef) -> Vec<&solidcraft_engine::doc::construct::GeoRef> {
    use solidcraft_engine::doc::VectorMethod;
    match &saved.method {
        VectorMethod::TwoPoints { from, to } => vec![from, to],
        VectorMethod::Along { of } => vec![of],
        VectorMethod::Tangent { path, .. } => vec![path],
        VectorMethod::Normal { face } | VectorMethod::NormalAt { face, .. } => vec![face],
        _ => Vec::new(),
    }
}
