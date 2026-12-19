//! A direction picked by one of several methods and found again on each rebuild: what Extrude's
//! Along and a Measure's direction hold. Each method reads the model through the same exact
//! queries construction axes use; `reverse` turns the result round.

use serde::{Deserialize, Serialize};

use solidcraft_derive::Walk;
use solidcraft_geom::prelude::*;

use crate::construct::{AxisDef, Ctx, GeoRef};
use crate::expr::Kind;
use crate::{DocError, Expr, Result};
use cad_values::Vec3;

/// How a direction is found.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Walk)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum VectorMethod {
    /// Along the frame's X, Y or Z axis.
    Axis { axis: FrameAxis },
    /// Typed components, each a unitless expression, so it follows parameters.
    Components {
        #[serde(with = "crate::document::point_expr")]
        #[walk(direction)]
        dir: crate::DirExpr,
    },
    /// From one point to another.
    TwoPoints { from: GeoRef, to: GeoRef },
    /// Along a straight edge or sketch line, a construction or origin axis, or the axis of a
    /// round edge or a cylinder, cone or torus face.
    Along { of: GeoRef },
    /// Along an edge or sketch curve where it runs, `t` (0 to 1) of the way along it.
    Tangent {
        path: GeoRef,
        #[walk(unitless = "Tangent position")]
        t: Expr,
    },
    /// Square to a flat face or a plane.
    Normal { face: GeoRef },
    /// Square to a face where it passes nearest a point: a curved face's normal there.
    NormalAt { face: GeoRef, point: GeoRef },
}

impl VectorMethod {
    /// The picks the method finds its direction from.
    pub fn refs(&self) -> Vec<&GeoRef> {
        match self {
            VectorMethod::Axis { .. } | VectorMethod::Components { .. } => Vec::new(),
            VectorMethod::TwoPoints { from, to } => vec![from, to],
            VectorMethod::Along { of } => vec![of],
            VectorMethod::Tangent { path, .. } => vec![path],
            VectorMethod::Normal { face } => vec![face],
            VectorMethod::NormalAt { face, point } => vec![face, point],
        }
    }

    /// The picks the method finds its direction from, to remap when the feature is copied.
    pub fn refs_mut(&mut self) -> Vec<&mut GeoRef> {
        match self {
            VectorMethod::Axis { .. } | VectorMethod::Components { .. } => Vec::new(),
            VectorMethod::TwoPoints { from, to } => vec![from, to],
            VectorMethod::Along { of } => vec![of],
            VectorMethod::Tangent { path, .. } => vec![path],
            VectorMethod::Normal { face } => vec![face],
            VectorMethod::NormalAt { face, point } => vec![face, point],
        }
    }
}

/// One of the frame's axes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameAxis {
    X,
    Y,
    Z,
}

impl crate::walk::Walk for FrameAxis {}

/// A direction: how it is found, and whether it is turned round.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Walk)]
pub struct VectorDef {
    #[serde(flatten)]
    pub method: VectorMethod,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reverse: bool,
}

/// [`resolve_vector`] in component `component`'s frame of model state `st`, with parameter
/// values `vals`.
pub(crate) fn resolve_in(
    doc: &crate::Document,
    vals: &std::collections::BTreeMap<String, crate::expr::Value>,
    st: &crate::ModelState,
    component: u64,
    def: &VectorDef,
) -> Result<Vec3> {
    let cst = crate::eval::construction_state(doc, st, component)?;
    resolve_vector(&Ctx { doc, vals, st: cst.as_ref(), depth: 0, component }, def)
}

/// [`resolve_in`] with the design's parameter values as they are now: for a tool's preview.
pub fn resolve_now(doc: &crate::Document, st: &crate::ModelState, component: u64, def: &VectorDef) -> Result<Vec3> {
    resolve_in(doc, &doc.param_values().0, st, component, def)
}

/// The unit direction `def` gives in `ctx`'s frame.
pub(crate) fn resolve_vector(ctx: &Ctx, def: &VectorDef) -> Result<Vec3> {
    let lost = |what: &str| DocError::Invalid(format!("the direction's {what} gives no direction"));
    let raw = match &def.method {
        VectorMethod::Axis { axis } => match axis {
            FrameAxis::X => Vec3::X,
            FrameAxis::Y => Vec3::Y,
            FrameAxis::Z => Vec3::Z,
        },
        VectorMethod::Components { dir } => {
            let mut now = [0.0; 3];
            for (slot, e) in now.iter_mut().zip(dir) {
                *slot = crate::eval::val(ctx.vals, e, Kind::Unitless)?;
            }
            Vec3::new(now[0], now[1], now[2])
        }
        VectorMethod::TwoPoints { from, to } => crate::construct::resolve_axis(ctx, &AxisDef::TwoPoints { a: from.clone(), b: to.clone() })?.1,
        VectorMethod::Along { of } => crate::construct::model_axis_in(Some(ctx.doc), ctx.st, of, ctx.component)?.1,
        VectorMethod::Tangent { path, t } => {
            let t = crate::eval::val(ctx.vals, t, Kind::Unitless)?;
            let run = crate::construct::resolve_path(ctx, path, false)?;
            crate::construct::path_at(&run, t)?.1
        }
        VectorMethod::Normal { face } => crate::construct::plane(ctx, face)?.normal(),
        VectorMethod::NormalAt { face, point } => {
            crate::construct::resolve_axis(ctx, &AxisDef::NormalToFace { face: face.clone(), point: point.clone() })?.1
        }
    };
    let unit = crate::unit_direction(raw).ok_or_else(|| lost("reference"))?;
    Ok(if def.reverse { unit * -1.0 } else { unit })
}
