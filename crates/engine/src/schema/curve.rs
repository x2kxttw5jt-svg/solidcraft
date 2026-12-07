//! Contracts for `curve.line`, `curve.spline` and `curve.arc`: model curves that belong to no
//! sketch. Their reply is a [`super::features::FeatureResult`].

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::types::{ConstructionCommon, GeoRefParam, feature_common};

/// Add a straight model line from one point to another.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct LineParams {
    /// The start: a vertex, a construction point, a sketch point, or a fixed point
    /// `{"point": [x, y, z]}` in millimetres.
    pub start: GeoRefParam,
    /// The end, somewhere else, in the same forms as `start`.
    pub end: GeoRefParam,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<serde_json::Value>,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a model spline through fit points. The curve is the centripetal Catmull–Rom spline
/// through them, the same curve a 3D sketch fit spline is, and it may leave any one plane.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct SplineParams {
    /// The fit points, in order, 3 to 64: each a vertex, a construction point, a sketch point,
    /// or a fixed point `{"point": [x, y, z]}` in millimetres.
    #[schemars(length(min = 3, max = 64))]
    pub points: Vec<GeoRefParam>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<serde_json::Value>,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a helix model curve.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct HelixParams {
    pub base: GeoRefParam,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_ref: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_point: Option<GeoRefParam>,
    pub radius: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub clockwise: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_angle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<serde_json::Value>,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a circular arc in the model from `start` through `through` to `end`.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct ArcParams {
    /// The start, in the same forms as a model line's `start`.
    pub start: GeoRefParam,
    /// A point of the arc between the start and the end, not on the straight line between them.
    pub through: GeoRefParam,
    /// The end.
    pub end: GeoRefParam,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<serde_json::Value>,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// What `curve.set_color` returns.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CurveColorResult {
    /// The model curves that were changed, by feature id.
    pub features: Vec<u64>,
    /// The colour stored when `color` was in the call; null means cleared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Option<[u8; 3]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub line_style: Option<Option<solidcraft_sketch::CurveLineStyle>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub stroke_weight: Option<Option<solidcraft_sketch::CurveStrokeWeight>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub param_warnings: Vec<String>,
}
