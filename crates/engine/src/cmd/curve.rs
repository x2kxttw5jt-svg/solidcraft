//! SOLID ▸ CONSTRUCT: lines, fit splines and circular arcs that belong to the model, not to a
//! sketch. A sweep or a loft can follow one as a path, a guide rail or a centerline.
//!
//! A point is given as `{point: [x, y, z]}`, `{vertex: [x, y, z]}`, `{construct_point: name}`,
//! `{sketch, point}` or any other construction point reference (`construct::geo`).

use serde_json::Value;
use solidcraft_doc::FeatureKind;
use solidcraft_doc::curve::{MAX_CURVE_POINTS, ModelCurveDef};

use super::CommandSpec;
use super::construct::geo;
use super::features::add_feature;
use crate::cmd::inspect::color_param;
use crate::params::bad;
use crate::schema::curve::{ArcParams, CurveColorResult, LineParams, SplineParams};
use crate::schema::features::FeatureResult;
use crate::schema::{TypedContract, output_schema_for};
use crate::{Result, Session};

const LINE_CONTRACT: TypedContract<LineParams> = TypedContract::new();
const SPLINE_CONTRACT: TypedContract<SplineParams> = TypedContract::new();
const ARC_CONTRACT: TypedContract<ArcParams> = TypedContract::new();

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
    CommandSpec::new("curve.set_color", "Curve Color", crate::checked!("curve.set_color", set_color))
        .at("SOLID", "CONSTRUCT")
        .icon("construction")
        .output(output_schema_for::<CurveColorResult>)
        .params("feature?: name or id; features?: [names or ids] (one model curve or several); color?: \"#rrggbb\" or [r, g, b] with values 0–255, or null to reset to the default model-curve colour."),
];

fn color_from_param(p: &Value, cmd: &str, key: &str) -> Result<Option<[u8; 3]>> {
    match p.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(None),
        Some(v) => color_param(v).ok_or_else(|| bad(cmd, format!("`{key}` must be \"#rrggbb\" or [r, g, b] with values 0–255, or null"))).map(Some),
    }
}

fn model_curve_kind(def: ModelCurveDef, color: Option<[u8; 3]>) -> FeatureKind {
    FeatureKind::ModelCurve { def, color, start: None, end: None }
}

fn merge_color_on_create(p: &Value, cmd: &str, def: ModelCurveDef) -> Result<FeatureKind> {
    let color = match p.get("color") {
        None => None,
        Some(Value::Null) => None,
        Some(v) => Some(color_param(v).ok_or_else(|| bad(cmd, "`color` must be \"#rrggbb\" or [r, g, b] with values 0–255, or null"))?),
    };
    Ok(model_curve_kind(def, color))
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
    let color = color_from_param(p, cmd, "color")?;
    let ids = model_curve_feature_ids(s, cmd, p)?;
    for id in &ids {
        let Some(f) = s.doc_mut().feature_mut(*id) else { continue };
        if let FeatureKind::ModelCurve { color: stored, .. } = &mut f.kind {
            *stored = color;
        }
    }
    reply(CurveColorResult { features: ids, color, param_warnings: Vec::new() })
}

fn reply<T: serde::Serialize>(value: T) -> Result<Value> {
    Ok(serde_json::to_value(value).map_err(|e| crate::EngineError::Other(e.to_string()))?)
}