//! SOLID ▸ CONSTRUCT: lines, fit splines and circular arcs that belong to the model, not to a
//! sketch. A sweep or a loft can follow one as a path, a guide rail or a centerline.
//!
//! A point is given as `{point: [x, y, z]}`, `{vertex: [x, y, z]}`, `{construct_point: name}`,
//! `{sketch, point}` or any other construction point reference (`construct::geo`).

use serde_json::Value;
use solidcraft_doc::Expr;
use solidcraft_doc::FeatureKind;
use solidcraft_doc::curve::{MAX_CURVE_POINTS, ModelCurveDef};

use super::CommandSpec;
use super::construct::geo;
use super::features::add_feature;
use crate::cmd::inspect::color_param;
use crate::params::bad;
use crate::schema::curve::{ArcParams, CurveColorParams, CurveColorResult, HelixParams, IntersectionParams, LineParams, SplineParams};
use crate::schema::features::FeatureResult;
use crate::schema::{TypedContract, output_schema_for};
use crate::{Result, Session};

const LINE_CONTRACT: TypedContract<LineParams> = TypedContract::new();
const SPLINE_CONTRACT: TypedContract<SplineParams> = TypedContract::new();
const ARC_CONTRACT: TypedContract<ArcParams> = TypedContract::new();
const HELIX_CONTRACT: TypedContract<HelixParams> = TypedContract::new();
const INTERSECTION_CONTRACT: TypedContract<IntersectionParams> = TypedContract::new();
const SET_COLOR_CONTRACT: TypedContract<CurveColorParams> = TypedContract::new();

const POINT: &str = "vertex, construction point, sketch point or {point: [x, y, z]}";

pub static COMMANDS: &[CommandSpec] = &[
    CommandSpec::new("curve.line", "3D Line", crate::checked!("curve.line", line))
        .begins_edit()
        .at("SOLID", "CONSTRUCT")
        .icon("line")
        .contract(&LINE_CONTRACT)
        .output(output_schema_for::<FeatureResult>)
        .params("start, end: point refs (a vertex, a construction point, a sketch point, or {point: [x, y, z]} in mm); color?: \"#rrggbb\" or [r, g, b] with values 0–255, or null to use the default model-curve colour; name? A straight line in the model, not inside a sketch. A sweep or loft can follow it."),
    CommandSpec::new("curve.spline", "3D Spline", crate::checked!("curve.spline", spline))
        .begins_edit()
        .at("SOLID", "CONSTRUCT")
        .icon("spline")
        .contract(&SPLINE_CONTRACT)
        .output(output_schema_for::<FeatureResult>)
        .params("points: 3…64 point refs, in order (each a vertex, a construction point, a sketch point, or {point: [x, y, z]} in mm); color?: as for curve.line; name? The centripetal Catmull–Rom spline through them, in the model, not inside a sketch. It may leave any one plane. A sweep or loft can follow it."),
    CommandSpec::new("curve.arc", "3D Arc", crate::checked!("curve.arc", arc))
        .begins_edit()
        .at("SOLID", "CONSTRUCT")
        .icon("arc3")
        .contract(&ARC_CONTRACT)
        .output(output_schema_for::<FeatureResult>)
        .params("start, through, end: point refs (a vertex, a construction point, a sketch point, or {point: [x, y, z]} in mm); color?: as for curve.line; name? The circular arc from start through `through` to end, in the model, not inside a sketch. A sweep or loft can follow it."),
    CommandSpec::new("curve.helix", "3D Helix", crate::checked!("curve.helix", helix))
        .begins_edit()
        .at("SOLID", "CONSTRUCT")
        .icon("coil")
        .contract(&HELIX_CONTRACT)
        .output(output_schema_for::<FeatureResult>)
        .params(
            "base: point on the helix axis; axis_ref?: as for revolve/coil; axis_point?: axis direction from base when axis_ref is omitted; radius; exactly two of pitch, turns and height; clockwise?, start_angle?; appearance fields as for curve.line. STEP export fits a B-spline within helix_step_fit_tolerance_mm on the design (default 0.001 mm).",
        ),
    CommandSpec::new("curve.intersection", "Intersection Curve", crate::checked!("curve.intersection", intersection))
        .begins_edit()
        .at("SOLID", "CONSTRUCT")
        .icon("intersection_curve")
        .contract(&INTERSECTION_CONTRACT)
        .output(output_schema_for::<FeatureResult>)
        .params("entities?: [face, plane, sketch curve or edge refs]; entity_bodies?: [body names]; tools?, tool_bodies?: the same, what the entities are crossed with; separate?: keep each piece its own curve (default false: pieces that meet are joined); appearance fields as for curve.line. Faces, bodies and planes meet in curves; a curve or edge meets a face, body or plane in points. Two planes or two curves are refused."),
    CommandSpec::new("curve.set_color", "Curve Color", crate::checked!("curve.set_color", set_color))
        .at("SOLID", "CONSTRUCT")
        .icon("construction")
        .contract(&SET_COLOR_CONTRACT)
        .output(output_schema_for::<CurveColorResult>)
        .params("feature?: name or id; features?: [names or ids] (standalone curves); curves?: [{sketch: id or name, curve: id}] (sketch curves and 3D sketch curves); sketches?: [ids or names] (every curve of each); at least one target. Each key given changes every target, a key left out keeps what each has, null resets it: color?: \"#rrggbb\" or [r, g, b] with values 0–255; line_style?: solid|dashed|dotted|center|phantom|hidden; stroke_weight?: thin|normal|thick or a pixel width from 0.5 to 8; opacity?: above 0 and up to 1; ends?: none|dot|arrow|both (a dot at the start, an arrow at the end); end_points?, fit_points?, in_front?: true or false. One undo step."),
];

fn line_style_param(v: &Value, cmd: &str) -> crate::Result<solidcraft_sketch::CurveLineStyle> {
    let s = v.as_str().ok_or_else(|| bad(cmd, "`line_style` must be a name or null"))?;
    serde_json::from_value(Value::String(s.into())).map_err(|_| bad(cmd, "`line_style` is not recognised"))
}

fn stroke_weight_param(v: &Value, cmd: &str) -> crate::Result<solidcraft_sketch::CurveStrokeWeight> {
    if let Some(s) = v.as_str() {
        return serde_json::from_value(Value::String(s.into())).map_err(|_| bad(cmd, "`stroke_weight` is not recognised"));
    }
    if let Some(w) = v.as_f64().map(|n| solidcraft_sketch::CurveStrokeWeight::Pixels(n as f32)).filter(|w| w.is_valid()) {
        return Ok(w);
    }
    let [low, high] = [*solidcraft_sketch::line_style::STROKE_PIXELS.start(), *solidcraft_sketch::line_style::STROKE_PIXELS.end()];
    Err(bad(cmd, format!("`stroke_weight` must be thin, normal, thick, a pixel width from {low} to {high}, or null")))
}

fn model_curve_kind(
    def: ModelCurveDef,
    color: Option<[u8; 3]>,
    line_style: Option<solidcraft_sketch::CurveLineStyle>,
    stroke_weight: Option<solidcraft_sketch::CurveStrokeWeight>,
) -> FeatureKind {
    FeatureKind::ModelCurve { def, color, line_style, stroke_weight, marks: Default::default() }
}

fn merge_color_on_create(p: &Value, cmd: &str, def: ModelCurveDef) -> Result<FeatureKind> {
    let color = match p.get("color") {
        None => None,
        Some(Value::Null) => None,
        Some(v) => Some(color_param(v).ok_or_else(|| bad(cmd, "`color` must be \"#rrggbb\" or [r, g, b] with values 0–255, or null"))?),
    };
    let line_style = match p.get("line_style") {
        None | Some(Value::Null) => None,
        Some(v) => Some(line_style_param(v, cmd)?),
    };
    let stroke_weight = match p.get("stroke_weight") {
        None | Some(Value::Null) => None,
        Some(v) => Some(stroke_weight_param(v, cmd)?),
    };
    Ok(model_curve_kind(def, color, line_style, stroke_weight))
}

fn line(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "curve.line";
    let start = geo(s, p.get("start"), cmd, "start")?;
    let end = geo(s, p.get("end"), cmd, "end")?;
    add_feature(s, p, merge_color_on_create(p, cmd, ModelCurveDef::Line { start, end })?)
}

fn spline(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "curve.spline";
    let Some(list) = p.get("points").and_then(Value::as_array) else {
        return Err(bad(cmd, format!("`points` is required: 3…{MAX_CURVE_POINTS} of {POINT}")));
    };
    if !(3..=MAX_CURVE_POINTS).contains(&list.len()) {
        return Err(bad(cmd, format!("`points` needs 3…{MAX_CURVE_POINTS} points")));
    }
    let points = list.iter().map(|v| geo(s, Some(v), cmd, "points")).collect::<Result<Vec<_>>>()?;
    add_feature(s, p, merge_color_on_create(p, cmd, ModelCurveDef::Spline { points })?)
}

#[cfg(test)]
#[path = "curve_tests.rs"]
mod curve_tests;

fn arc(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "curve.arc";
    let start = geo(s, p.get("start"), cmd, "start")?;
    let through = geo(s, p.get("through"), cmd, "through")?;
    let end = geo(s, p.get("end"), cmd, "end")?;
    add_feature(s, p, merge_color_on_create(p, cmd, ModelCurveDef::Arc { start, through, end })?)
}

fn helix(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "curve.helix";
    let base = geo(s, p.get("base"), cmd, "base")?;
    // The axis as a revolve's is given (X, Y, Z, a construction axis by name, {origin, dir},
    // {edge|face: [x,y,z]}…), or as saved. A helix has no sketch, so sketch lines and axes are
    // refused.
    let axis_ref = match p.get("axis_ref") {
        None => None,
        Some(v) => match serde_json::from_value::<solidcraft_doc::AxisRef>(v.clone()) {
            Ok(saved) => Some(saved),
            Err(_) => match super::features::axis_param(s, 0, &serde_json::json!({ "axis": v }), cmd)? {
                solidcraft_doc::AxisRef::SketchLine { .. } | solidcraft_doc::AxisRef::SketchAxis { .. } => {
                    return Err(bad(cmd, "`axis_ref` must be X, Y, Z, a construction axis, {origin, dir} or {edge|face: [x,y,z]}"));
                }
                axis => Some(axis),
            },
        },
    };
    let axis_point = match p.get("axis_point") {
        None => None,
        Some(v) => Some(geo(s, Some(v), cmd, "axis_point")?),
    };
    if axis_ref.is_none() && axis_point.is_none() {
        return Err(bad(cmd, "`axis_ref` or `axis_point` is required"));
    }
    let radius = optional_expr(p.get("radius"), cmd, "radius")?.ok_or_else(|| bad(cmd, "`radius` is required (a length expression)"))?;
    let pitch = optional_expr(p.get("pitch"), cmd, "pitch")?;
    let turns = optional_expr(p.get("turns"), cmd, "turns")?;
    let height = optional_expr(p.get("height"), cmd, "height")?;
    let count = [pitch.as_ref(), turns.as_ref(), height.as_ref()].iter().filter(|v| v.is_some()).count();
    if count != 2 {
        return Err(bad(cmd, "exactly two of `pitch`, `turns` and `height` are required"));
    }
    let clockwise = match p.get("clockwise") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(bad(cmd, "`clockwise` must be true or false")),
    };
    let start_angle = optional_expr(p.get("start_angle"), cmd, "start_angle")?;
    let def = ModelCurveDef::Helix { base, axis_ref, axis_point, radius, pitch, turns, height, clockwise, start_angle };
    add_feature(s, p, merge_color_on_create(p, cmd, def)?)
}

/// A list of references under `key`, at most 64; absent or null is none.
fn geo_list(s: &Session, p: &Value, cmd: &str, key: &str) -> Result<Vec<solidcraft_doc::construct::GeoRef>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(list)) if list.len() <= 64 => list.iter().map(|v| geo(s, Some(v), cmd, key)).collect(),
        Some(_) => Err(bad(cmd, format!("`{key}` must be a list of at most 64 references"))),
    }
}

/// Body names under `key`, at most 64, each a body of the model; absent or null is none.
fn body_list(s: &Session, p: &Value, cmd: &str, key: &str) -> Result<Vec<solidcraft_doc::BodyName>> {
    let names = match p.get(key) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(list)) if list.len() <= 64 => list
            .iter()
            .map(|v| v.as_str().map(str::to_owned).ok_or_else(|| bad(cmd, format!("each `{key}` entry must be a body name"))))
            .collect::<Result<Vec<_>>>()?,
        Some(_) => return Err(bad(cmd, format!("`{key}` must be a list of at most 64 body names"))),
    };
    let st = s.model.state();
    if let Some(b) = names.iter().find(|b| st.body(b).is_none()) {
        return Err(bad(cmd, format!("no body `{b}`")));
    }
    Ok(names.into_iter().map(solidcraft_doc::BodyName).collect())
}

fn intersection(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "curve.intersection";
    let entities = geo_list(s, p, cmd, "entities")?;
    let entity_bodies = body_list(s, p, cmd, "entity_bodies")?;
    let tools = geo_list(s, p, cmd, "tools")?;
    let tool_bodies = body_list(s, p, cmd, "tool_bodies")?;
    if entities.is_empty() && entity_bodies.is_empty() {
        return Err(bad(cmd, "`entities` or `entity_bodies` is required: what to intersect"));
    }
    if tools.is_empty() && tool_bodies.is_empty() {
        return Err(bad(cmd, "`tools` or `tool_bodies` is required: what the entities are crossed with"));
    }
    let separate = match p.get("separate") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(bad(cmd, "`separate` must be true or false")),
    };
    let def = ModelCurveDef::Intersection { entities, entity_bodies, tools, tool_bodies, separate };
    add_feature(s, p, merge_color_on_create(p, cmd, def)?)
}

/// An expression given as text or a number; absent or null is none, anything else refused.
fn optional_expr(v: Option<&Value>, cmd: &str, key: &str) -> Result<Option<Expr>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(Some(Expr::new(s.clone()))),
        Some(Value::Number(n)) => Ok(Some(Expr::new(n.to_string()))),
        Some(_) => Err(bad(cmd, format!("`{key}` must be an expression or a number"))),
    }
}

fn model_curve_feature_ids(s: &Session, cmd: &str, p: &Value) -> Result<Vec<u64>> {
    let mut ids = Vec::new();
    if let Some(v) = p.get("features") {
        let Some(list) = v.as_array() else {
            return Err(bad(cmd, "`features` must list model curves"));
        };
        for v in list {
            ids.push(resolve_model_curve(s, cmd, v)?);
        }
    }
    if let Some(v) = p.get("feature") {
        ids.push(resolve_model_curve(s, cmd, v)?);
    }
    if ids.is_empty() {
        return Err(bad(cmd, "`feature` or `features` must name model curves"));
    }
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

fn resolve_model_curve(s: &Session, cmd: &str, v: &Value) -> Result<u64> {
    let f = match v {
        Value::Number(n) => n.as_u64().and_then(|id| s.doc.feature(id)),
        Value::String(name) => s.doc.find_feature(name).or_else(|| s.doc.resolve_feature_name(name).ok()),
        Value::Object(obj) => obj.get("id").and_then(Value::as_u64).and_then(|id| s.doc.feature(id)).or_else(|| {
            obj.get("name").and_then(Value::as_str).and_then(|name| s.doc.find_feature(name).or_else(|| s.doc.resolve_feature_name(name).ok()))
        }),
        _ => None,
    };
    match f.filter(|f| matches!(f.kind, FeatureKind::ModelCurve { .. })) {
        Some(f) => Ok(f.id),
        _ => Err(bad(cmd, format!("{v} is not a model curve"))),
    }
}

/// A change a `curve.set_color` key asks for: `None` when the key is absent (each curve keeps
/// what it has), `Some(None)` for null (back to the default), `Some(Some(v))` to store `v`.
type Change<T> = Option<Option<T>>;

/// How the curves of one call are to be shown: every key that was given.
#[derive(Clone, Copy, Default)]
struct LookChange {
    color: Change<[u8; 3]>,
    line_style: Change<solidcraft_sketch::CurveLineStyle>,
    stroke_weight: Change<solidcraft_sketch::CurveStrokeWeight>,
    opacity: Change<f32>,
    ends: Change<solidcraft_sketch::CurveEnds>,
    end_points: Change<bool>,
    fit_points: Change<bool>,
    in_front: Change<bool>,
}

impl LookChange {
    fn read(p: &Value, cmd: &str) -> Result<Self> {
        fn change<T>(p: &Value, key: &str, parse: impl FnOnce(&Value) -> Result<T>) -> Result<Change<T>> {
            match p.get(key) {
                None => Ok(None),
                Some(Value::Null) => Ok(Some(None)),
                Some(v) => Ok(Some(Some(parse(v)?))),
            }
        }
        let flag = |key: &'static str| move |v: &Value| v.as_bool().ok_or_else(|| bad(cmd, format!("`{key}` must be true, false or null")));
        let look = Self {
            color: change(p, "color", |v| {
                color_param(v).ok_or_else(|| bad(cmd, "`color` must be \"#rrggbb\" or [r, g, b] with values 0–255, or null"))
            })?,
            line_style: change(p, "line_style", |v| line_style_param(v, cmd))?,
            stroke_weight: change(p, "stroke_weight", |v| stroke_weight_param(v, cmd))?,
            opacity: change(p, "opacity", |v| {
                v.as_f64()
                    .map(|a| a as f32)
                    .filter(|a| solidcraft_sketch::CurveMarks::opacity_valid(*a))
                    .ok_or_else(|| bad(cmd, "`opacity` must be a number above 0 and up to 1, or null"))
            })?,
            ends: change(p, "ends", |v| {
                v.as_str()
                    .and_then(|name| serde_json::from_value(Value::String(name.into())).ok())
                    .ok_or_else(|| bad(cmd, "`ends` must be none, dot, arrow, both or null"))
            })?,
            end_points: change(p, "end_points", flag("end_points"))?,
            fit_points: change(p, "fit_points", flag("fit_points"))?,
            in_front: change(p, "in_front", flag("in_front"))?,
        };
        let any = look.color.is_some()
            || look.line_style.is_some()
            || look.stroke_weight.is_some()
            || look.opacity.is_some()
            || look.ends.is_some()
            || look.end_points.is_some()
            || look.fit_points.is_some()
            || look.in_front.is_some();
        if !any {
            return Err(bad(
                cmd,
                "give at least one of `color`, `line_style`, `stroke_weight`, `opacity`, `ends`, `end_points`, `fit_points`, `in_front`",
            ));
        }
        Ok(look)
    }

    /// Change one curve's look as asked, leaving what was not asked for.
    fn apply(
        &self,
        color: &mut Option<[u8; 3]>,
        line_style: &mut Option<solidcraft_sketch::CurveLineStyle>,
        stroke_weight: &mut Option<solidcraft_sketch::CurveStrokeWeight>,
        marks: &mut solidcraft_sketch::CurveMarks,
    ) {
        if let Some(v) = self.color {
            *color = v;
        }
        if let Some(v) = self.line_style {
            *line_style = v;
        }
        if let Some(v) = self.stroke_weight {
            *stroke_weight = v;
        }
        if let Some(v) = self.opacity {
            marks.opacity = v;
        }
        if let Some(v) = self.ends {
            marks.ends = v.unwrap_or_default();
        }
        if let Some(v) = self.end_points {
            marks.end_points = v.unwrap_or(false);
        }
        if let Some(v) = self.fit_points {
            marks.fit_points = v.unwrap_or(false);
        }
        if let Some(v) = self.in_front {
            marks.in_front = v.unwrap_or(false);
        }
    }
}

/// The sketch `v` names, by id or name.
fn sketch_param(s: &Session, cmd: &str, v: &Value) -> Result<u64> {
    let f = match v {
        Value::Number(n) => n.as_u64().and_then(|id| s.doc.feature(id)),
        Value::String(name) => s.doc.find_feature(name),
        _ => None,
    };
    match f.filter(|f| matches!(f.kind, FeatureKind::Sketch { .. })) {
        Some(f) => Ok(f.id),
        None => Err(bad(cmd, format!("{v} is not a sketch"))),
    }
}

/// The sketch curves and 3D sketch curves of a call, by sketch: those listed under `curves`
/// (`{sketch, curve}` each) and, for each sketch under `sketches`, all of them. `None` in place of
/// a list is every curve of that sketch.
fn sketch_targets(s: &Session, cmd: &str, p: &Value) -> Result<std::collections::BTreeMap<u64, Option<Vec<String>>>> {
    let mut out: std::collections::BTreeMap<u64, Option<Vec<String>>> = std::collections::BTreeMap::new();
    match p.get("curves") {
        None | Some(Value::Null) => {}
        Some(Value::Array(list)) => {
            for v in list {
                let sketch = v.get("sketch").ok_or_else(|| bad(cmd, "each `curves` entry needs `sketch` and `curve`"))?;
                let curve = v.get("curve").and_then(Value::as_str).ok_or_else(|| bad(cmd, "each `curves` entry needs `sketch` and `curve`"))?;
                let id = sketch_param(s, cmd, sketch)?;
                if let Some(list) = out.entry(id).or_insert_with(|| Some(Vec::new()))
                    && !list.iter().any(|c| c == curve)
                {
                    list.push(curve.to_owned());
                }
            }
        }
        Some(_) => return Err(bad(cmd, "`curves` must list {sketch, curve} entries")),
    }
    match p.get("sketches") {
        None | Some(Value::Null) => {}
        Some(Value::Array(list)) => {
            for v in list {
                out.insert(sketch_param(s, cmd, v)?, None);
            }
        }
        Some(_) => return Err(bad(cmd, "`sketches` must list sketches by id or name")),
    }
    Ok(out)
}

fn set_color(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "curve.set_color";
    let look = LookChange::read(p, cmd)?;
    let sketches = sketch_targets(s, cmd, p)?;
    let ids = if p.get("feature").is_some() || p.get("features").is_some() || sketches.is_empty() {
        model_curve_feature_ids(s, cmd, p)?
    } else {
        Vec::new()
    };
    let mut doc = (*s.doc).clone();
    for id in &ids {
        let Some(f) = doc.feature_mut(*id) else { continue };
        if let FeatureKind::ModelCurve { color, line_style, stroke_weight, marks, .. } = &mut f.kind {
            look.apply(color, line_style, stroke_weight, marks);
        }
    }
    let mut curves = Vec::new();
    for (sketch, listed) in &sketches {
        let mut sk = super::sketch_store::read(&doc, *sketch)?.clone();
        let named: Vec<String> = match listed {
            Some(list) => list.clone(),
            // A whole sketch is its curves and its 3D curves; a spline's tangent guides and
            // control polygon sides and brush strokes are not curves of their own.
            None => sk
                .curves
                .iter()
                .filter(|c| c.spline_guide_owner().is_none())
                .map(|c| c.id.clone())
                .chain(sk.wires.iter().filter(|w| w.ink_diameter.is_none()).map(|w| w.id.clone()))
                .collect(),
        };
        for id in &named {
            if let Some(cu) = sk.curve_index(id).and_then(|i| sk.curves.get_mut(i)) {
                look.apply(&mut cu.color, &mut cu.line_style, &mut cu.stroke_weight, &mut cu.marks);
                // Older releases read the width multiple.
                cu.weight = cu.stroke_weight.map(solidcraft_sketch::CurveStrokeWeight::sketch_scale);
            } else if let Some(w) = sk.wires.iter_mut().find(|w| w.id == *id && w.ink_diameter.is_none()) {
                look.apply(&mut w.color, &mut w.line_style, &mut w.stroke_weight, &mut w.marks);
            } else {
                return Err(bad(cmd, format!("sketch {sketch} has no curve `{id}`")));
            }
            curves.push(crate::schema::curve::SketchCurveTarget { sketch: *sketch, curve: id.clone() });
        }
        // A colour shows on the sketch while it is edited too, in place of the colours that tell
        // what is still free: in this same step, so one undo takes both back.
        if matches!(look.color, Some(Some(_))) && !named.is_empty() {
            sk.view.custom_curve_colours = true;
        }
        super::sketch_store::write(&mut doc, *sketch, sk)?;
    }
    *s.doc_mut() = doc;
    reply(CurveColorResult {
        features: ids,
        curves,
        color: look.color,
        line_style: look.line_style,
        stroke_weight: look.stroke_weight,
        opacity: look.opacity,
        ends: look.ends,
        end_points: look.end_points,
        fit_points: look.fit_points,
        in_front: look.in_front,
        param_warnings: Vec::new(),
    })
}

fn reply<T: serde::Serialize>(value: T) -> Result<Value> {
    serde_json::to_value(value).map_err(|e| crate::EngineError::Other(e.to_string()))
}
