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
use crate::params::bad;
use crate::schema::curve::{ArcParams, LineParams, SplineParams};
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
        .params("start, end: point refs (a vertex, a construction point, a sketch point, or {point: [x, y, z]} in mm); name? A straight line in the model, not inside a sketch. A sweep or loft can follow it."),
    CommandSpec::new("curve.spline", "3D Spline", crate::checked!("curve.spline", spline))
        .begins_edit()
        .at("SOLID", "CONSTRUCT")
        .icon("spline")
        .contract(&SPLINE_CONTRACT)
        .output(output_schema_for::<FeatureResult>)
        .params("points: 3…64 point refs, in order (each a vertex, a construction point, a sketch point, or {point: [x, y, z]} in mm); name? The centripetal Catmull–Rom spline through them, in the model, not inside a sketch. It may leave any one plane. A sweep or loft can follow it."),
    CommandSpec::new("curve.arc", "3D Arc", crate::checked!("curve.arc", arc))
        .begins_edit()
        .at("SOLID", "CONSTRUCT")
        .icon("arc3")
        .contract(&ARC_CONTRACT)
        .output(output_schema_for::<FeatureResult>)
        .params("start, through, end: point refs (a vertex, a construction point, a sketch point, or {point: [x, y, z]} in mm); name? The circular arc from start through `through` to end, in the model, not inside a sketch. A sweep or loft can follow it."),
];

fn line(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "curve.line";
    let start = geo(s, p.get("start"), cmd, "start")?;
    let end = geo(s, p.get("end"), cmd, "end")?;
    add_feature(s, p, FeatureKind::ModelCurve { def: ModelCurveDef::Line { start, end } })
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
    add_feature(s, p, FeatureKind::ModelCurve { def: ModelCurveDef::Spline { points } })
}

#[cfg(test)]
#[path = "curve_tests.rs"]
mod curve_tests;

fn arc(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "curve.arc";
    let start = geo(s, p.get("start"), cmd, "start")?;
    let through = geo(s, p.get("through"), cmd, "through")?;
    let end = geo(s, p.get("end"), cmd, "end")?;
    add_feature(s, p, FeatureKind::ModelCurve { def: ModelCurveDef::Arc { start, through, end } })
}
