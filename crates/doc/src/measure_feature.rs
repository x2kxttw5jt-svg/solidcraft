//! Associative Measure timeline features: read-only parameters driven by model geometry.

use cad_values::Vec3;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use solidcraft_derive::Walk;
use solidcraft_feature_measure::{MeasureBody, MeasureHost, measure_items};
use solidcraft_geom::prelude::*;

use std::collections::BTreeMap;

use crate::construct::{AxisDef, ConstructGeom, Ctx, GeoRef};
use crate::eval::ModelState;
use crate::expr::Value as ExprValue;
use crate::{DocError, Document};

/// Optional measurement direction: same associative picks as construction axes, or a named axis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Walk)]
#[serde(untagged)]
pub enum MeasureDirection {
    Definition(AxisDef),
    /// World `X`/`Y`/`Z` or a construction axis feature name.
    Named {
        axis: String,
    },
}

/// What an associative Measure feature records.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default, Walk)]
#[serde(rename_all = "snake_case")]
pub enum MeasureQuantity {
    #[default]
    Auto,
    Distance,
    Angle,
    Length,
    Radius,
    Diameter,
    Area,
    Volume,
}

impl MeasureQuantity {
    pub fn is_auto(&self) -> bool {
        matches!(self, MeasureQuantity::Auto)
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            MeasureQuantity::Auto => "auto",
            MeasureQuantity::Distance => "distance",
            MeasureQuantity::Angle => "angle",
            MeasureQuantity::Length => "length",
            MeasureQuantity::Radius => "radius",
            MeasureQuantity::Diameter => "diameter",
            MeasureQuantity::Area => "area",
            MeasureQuantity::Volume => "volume",
        }
    }
}

/// For a two-item distance measurement: minimum gap or centre-to-centre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default, Walk)]
#[serde(rename_all = "snake_case")]
pub enum MeasureBetween {
    #[default]
    Min,
    Center,
}

impl MeasureBetween {
    pub fn is_min(&self) -> bool {
        matches!(self, MeasureBetween::Min)
    }
}

fn resolve_direction(
    doc: &Document,
    st: &ModelState,
    component: u64,
    vals: &BTreeMap<String, ExprValue>,
    direction: &MeasureDirection,
) -> std::result::Result<Vec3, DocError> {
    match direction {
        MeasureDirection::Definition(def) => {
            let cst = crate::eval::construction_state(doc, st, component).map_err(|e| DocError::Invalid(e.to_string()))?;
            let ctx = Ctx { doc, vals, st: cst.as_ref(), depth: 0, component };
            let (_, dir) = crate::construct::resolve_axis(&ctx, def).map_err(|e| DocError::Invalid(e.to_string()))?;
            crate::unit_direction(dir).ok_or_else(|| DocError::Invalid("direction reference lost".into()))
        }
        MeasureDirection::Named { axis } => match axis.to_ascii_uppercase().as_str() {
            "X" => Ok(Vec3::X),
            "Y" => Ok(Vec3::Y),
            "Z" => Ok(Vec3::Z),
            _ => st
                .construct
                .iter()
                .find(|c| c.name == *axis)
                .and_then(|c| match c.geom {
                    ConstructGeom::Axis { dir, .. } => crate::unit_direction(dir),
                    _ => None,
                })
                .ok_or_else(|| DocError::Invalid(format!("axis `{axis}` is not available"))),
        },
    }
}

/// Evaluate a Measure feature and return the driven parameter value.
pub(crate) fn evaluate_measure(
    doc: &Document,
    st: &ModelState,
    component: u64,
    vals: &BTreeMap<String, ExprValue>,
    items: &[GeoRef],
    quantity: &MeasureQuantity,
    between: MeasureBetween,
    direction: Option<&MeasureDirection>,
) -> std::result::Result<ExprValue, DocError> {
    let host = EvalMeasureHost { doc, st };
    let json_items: Vec<Value> = items.iter().map(|r| geo_ref_to_json(&host, r)).collect::<std::result::Result<Vec<_>, DocError>>()?;
    let reply = measure_items(&host, &json_items).map_err(|e| DocError::Invalid(e.0))?;
    let along = match direction {
        None => None,
        Some(d) => Some(resolve_direction(doc, st, component, vals, d)?),
    };
    if along.is_some() && items.len() != 2 {
        return Err(DocError::Invalid("a measurement direction needs exactly two items".into()));
    }
    let (v, is_angle) = if let Some(dir) = along {
        solidcraft_feature_measure::measure_quantity_along_direction(&reply, quantity.as_str(), matches!(between, MeasureBetween::Center), dir)
            .map_err(|e| DocError::Invalid(e.0))?
    } else {
        solidcraft_feature_measure::measure_quantity_from_reply(&reply, quantity.as_str(), matches!(between, MeasureBetween::Center))
            .map_err(|e| DocError::Invalid(e.0))?
    };
    Ok(if is_angle { ExprValue::angle(v) } else { ExprValue::length(v) })
}

fn geo_ref_to_json(host: &EvalMeasureHost<'_>, r: &GeoRef) -> std::result::Result<Value, DocError> {
    crate::construct::measure_item_json(host.st, r)
}

struct EvalMeasureHost<'a> {
    doc: &'a Document,
    st: &'a ModelState,
}

impl MeasureHost for EvalMeasureHost<'_> {
    fn body(&self, name: &str) -> Option<MeasureBody<'_>> {
        self.st.body(name).map(|b| MeasureBody { body: &b.body, mesh: std::sync::Arc::new(solidcraft_geom::Mesh::default()) })
    }

    fn face_at_point(&self, body: &str, point: Vec3) -> Option<usize> {
        self.st.body(body).and_then(|b| crate::appearance::face_index_at(b, point))
    }

    fn edge_pick_tolerance(&self, body: &str) -> f64 {
        self.st.body(body).map(crate::appearance::pick_tolerance).unwrap_or(1e-6)
    }

    fn plane_named(&self, name: &str) -> Option<(Vec3, Vec3)> {
        match name {
            "XY" => Some((Vec3::ZERO, Vec3::Z)),
            "XZ" => Some((Vec3::ZERO, Vec3::Y)),
            "YZ" => Some((Vec3::ZERO, Vec3::X)),
            _ => self.st.construct.iter().find(|c| c.name == name).and_then(|c| match c.geom {
                crate::construct::ConstructGeom::Plane(p) => Some((p.origin, p.x.cross(p.y))),
                _ => None,
            }),
        }
    }

    fn axis_named(&self, name: &str) -> Option<(Vec3, Vec3)> {
        match name {
            "X" => Some((Vec3::ZERO, Vec3::X)),
            "Y" => Some((Vec3::ZERO, Vec3::Y)),
            "Z" => Some((Vec3::ZERO, Vec3::Z)),
            _ => self.st.construct.iter().find(|c| c.name == name).and_then(|c| match c.geom {
                crate::construct::ConstructGeom::Axis { origin, dir } => Some((origin, dir)),
                _ => None,
            }),
        }
    }

    fn construction_point(&self, name: &str) -> Option<Vec3> {
        if name.eq_ignore_ascii_case("origin") {
            return Some(Vec3::ZERO);
        }
        self.st.construct.iter().find(|c| c.name == name).and_then(|c| match c.geom {
            crate::construct::ConstructGeom::Point(p) => Some(p),
            _ => None,
        })
    }

    fn sketch_curve(&self, _sketch: u64, _id: &str) -> Option<(Vec3, Vec3, f64, Option<(Vec3, Vec3, f64)>)> {
        None
    }

    fn sketch_profile_area(&self, _sketch: u64, _index: usize) -> Option<f64> {
        None
    }
}
