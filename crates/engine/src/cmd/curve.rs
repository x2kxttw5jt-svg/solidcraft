//! SOLID ▸ CONSTRUCT: lines, fit splines and circular arcs that belong to the model, not to a
//! sketch. A sweep or a loft can follow one as a path, a guide rail or a centerline.
//!
//! A point is given as `{point: [x, y, z]}`, `{vertex: [x, y, z]}`, `{construct_point: name}`,
//! `{sketch, point}` or any other construction point reference (`construct::geo`).

use serde_json::Value;
use solidcraft_doc::{AxisRef, Expr};
use solidcraft_doc::FeatureKind;
use solidcraft_doc::curve::{MAX_CURVE_POINTS, ModelCurveDef};

use super::CommandSpec;
use super::construct::geo;
use super::features::add_feature;
use crate::cmd::inspect::color_param;
use crate::params::bad;
use crate::schema::curve::{ArcParams, CurveColorResult, HelixParams, LineParams, SplineParams};
use crate::schema::features::FeatureResult;
use crate::schema::{TypedContract, output_schema_for};
use crate::{Result, Session};

const LINE_CONTRACT: TypedContract<LineParams> = TypedContract::new();
const SPLINE_CONTRACT: TypedContract<SplineParams> = TypedContract::new();
const ARC_CONTRACT: TypedContract<ArcParams> = TypedContract::new();
const HELIX_CONTRACT: TypedContract<HelixParams> = TypedContract::new();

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
        .icon("helix")
        .contract(&HELIX_CONTRACT)
        .output(output_schema_for::<FeatureResult>)
        .params(
            "base: point on the helix axis; axis_ref?: as for revolve/coil; axis_point?: axis direction from base when axis_ref is omitted; radius; exactly two of pitch, turns and height; clockwise?, start_angle?; appearance fields as for curve.line. STEP export fits a B-spline within helix_step_fit_tolerance_mm on the design (default 0.001 mm).",
        ),
    CommandSpec::new("curve.set_color", "Curve Color", crate::checked!("curve.set_color", set_color))
        .at("SOLID", "CONSTRUCT")
        .icon("construction")
        .output(output_schema_for::<CurveColorResult>)
        .params("feature?: name or id; features?: [names or ids] (one model curve or several); color?: \"#rrggbb\" or [r, g, b] with values 0–255, or null to reset to the default model-curve colour; line_style?: solid|dashed|dotted|center|phantom|hidden or null to reset; stroke_weight?: thin|normal|thick, a pixel width, or null to reset."),
];

fn line_style_param(v: &Value, cmd: &str) -> crate::Result<solidcraft_sketch::CurveLineStyle> {
    let s = v.as_str().ok_or_else(|| bad(cmd, "`line_style` must be a name or null"))?;
    serde_json::from_value(Value::String(s.into())).map_err(|_| bad(cmd, "`line_style` is not recognised"))
}

fn stroke_weight_param(v: &Value, cmd: &str) -> crate::Result<solidcraft_sketch::CurveStrokeWeight> {
    if let Some(s) = v.as_str() {
        return serde_json::from_value(Value::String(s.into())).map_err(|_| bad(cmd, "`stroke_weight` is not recognised"));
    }
  if let Some(n) = v.as_f64().filter(|n| n.is_finite() && *n > 0.0) {
        return Ok(solidcraft_sketch::CurveStrokeWeight::Pixels(n as f32));
    }
    Err(bad(cmd, "`stroke_weight` must be thin, normal, thick, a pixel width, or null"))
}

fn color_from_param(p: &Value, cmd: &str, key: &str) -> Result<Option<[u8; 3]>> {
    match p.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(None),
        Some(v) => color_param(v).ok_or_else(|| bad(cmd, format!("`{key}` must be \"#rrggbb\" or [r, g, b] with values 0–255, or null"))).map(Some),
    }
}

fn model_curve_kind(
    def: ModelCurveDef,
    color: Option<[u8; 3]>,
    line_style: Option<solidcraft_sketch::CurveLineStyle>,
    stroke_weight: Option<solidcraft_sketch::CurveStrokeWeight>,
) -> FeatureKind {
    FeatureKind::ModelCurve { def, color, line_style, stroke_weight, start: None, end: None }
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
    let axis_ref = match p.get("axis_ref") {
        None => None,
        Some(v) => Some(serde_json::from_value(v.clone()).map_err(|_| bad(cmd, "`axis_ref` is not a valid axis reference"))?),
    };
    let axis_point = match p.get("axis_point") {
        None => None,
        Some(v) => Some(geo(s, Some(v), cmd, "axis_point")?),
    };
    if axis_ref.is_none() && axis_point.is_none() {
        return Err(bad(cmd, "`axis_ref` or `axis_point` is required"));
    }
    let radius = p
        .get("radius")
        .and_then(Value::as_str)
        .ok_or_else(|| bad(cmd, "`radius` is required (a length expression)"))?;
    let pitch = optional_expr(p.get("pitch"));
    let turns = optional_expr(p.get("turns"));
    let height = optional_expr(p.get("height"));
    let count = [pitch.as_ref(), turns.as_ref(), height.as_ref()].iter().filter(|v| v.is_some()).count();
    if count != 2 {
        return Err(bad(cmd, "exactly two of `pitch`, `turns` and `height` are required"));
    }
    let clockwise = p.get("clockwise").and_then(Value::as_bool).unwrap_or(false);
    let start_angle = optional_expr(p.get("start_angle"));
    let def = ModelCurveDef::Helix {
        base,
        axis_ref,
        axis_point,
        radius: Expr::new(radius),
        pitch,
        turns,
        height,
        clockwise,
        start_angle,
    };
    add_feature(s, p, merge_color_on_create(p, cmd, def)?)
}

fn optional_expr(v: Option<&Value>) -> Option<Expr> {
    v.and_then(|v| match v {
        Value::Null => None,
        Value::String(s) => Some(Expr::new(s.clone())),
        Value::Number(n) => Some(Expr::new(n.to_string())),
        _ => None,
    })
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
        Value::Object(obj) => obj
            .get("id")
            .and_then(Value::as_u64)
            .and_then(|id| s.doc.feature(id))
            .or_else(|| {
                obj.get("name")
                    .and_then(Value::as_str)
                    .and_then(|name| s.doc.find_feature(name).or_else(|| s.doc.resolve_feature_name(name).ok()))
            }),
        _ => None,
    };
    match f.filter(|f| matches!(f.kind, FeatureKind::ModelCurve { .. })) {
        Some(f) => Ok(f.id),
        _ => Err(bad(cmd, format!("{v} is not a model curve"))),
    }
}

fn set_color(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "curve.set_color";
    let color = match p.get("color") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(v) => Some(
            Some(color_param(v).ok_or_else(|| bad(cmd, "`color` must be \"#rrggbb\" or [r, g, b] with values 0–255, or null"))?),
        ),
    };
    let line_style = match p.get("line_style") {
        None => None,
        Some(v) if v.is_null() => Some(None),
        Some(v) => Some(Some(line_style_param(v, cmd)?)),
    };
    let stroke_weight = match p.get("stroke_weight") {
        None => None,
        Some(v) if v.is_null() => Some(None),
        Some(v) => Some(Some(stroke_weight_param(v, cmd)?)),
    };
    if color.is_none() && line_style.is_none() && stroke_weight.is_none() {
        return Err(bad(cmd, "give `color`, `line_style` and/or `stroke_weight`"));
    }
    let ids = model_curve_feature_ids(s, cmd, p)?;
    for id in &ids {
        let Some(f) = s.doc_mut().feature_mut(*id) else { continue };
        if let FeatureKind::ModelCurve { color: stored, line_style: ls, stroke_weight: sw, .. } = &mut f.kind {
            if let Some(c) = color {
                *stored = c;
            }
            if let Some(v) = line_style {
                *ls = v;
            }
            if let Some(v) = stroke_weight {
                *sw = v;
            }
        }
    }
    reply(CurveColorResult { features: ids, color, line_style, stroke_weight, param_warnings: Vec::new() })
}

fn reply<T: serde::Serialize>(value: T) -> Result<Value> {
    Ok(serde_json::to_value(value).map_err(|e| crate::EngineError::Other(e.to_string()))?)
}