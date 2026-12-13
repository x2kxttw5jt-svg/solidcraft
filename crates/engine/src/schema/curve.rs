//! Contracts for `curve.line`, `curve.spline`, `curve.arc`, `curve.helix`, `curve.intersection` and
//! `curve.set_color`:
//! model curves that belong to no sketch. Their reply is a [`super::features::FeatureResult`].

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::types::{AngleExpr, ConstructionCommon, GeoRefParam, LengthExpr, NumberExpr, feature_common};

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
    /// The line type: solid, dashed, dotted, center, phantom or hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_style: Option<serde_json::Value>,
    /// The line weight: thin, normal, thick, or a width in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_weight: Option<serde_json::Value>,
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
    /// The line type: solid, dashed, dotted, center, phantom or hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_style: Option<serde_json::Value>,
    /// The line weight: thin, normal, thick, or a width in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_weight: Option<serde_json::Value>,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a helix model curve about an axis: its radius and two of pitch, turns and height.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct HelixParams {
    /// A point on the axis where the helix starts climbing.
    pub base: GeoRefParam,
    /// The axis as Revolve and Coil take one; else `axis_point` gives its direction from `base`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_ref: Option<serde_json::Value>,
    /// A second point on the axis, the way the helix climbs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_point: Option<GeoRefParam>,
    /// The distance from the axis.
    pub radius: LengthExpr,
    /// The climb in one turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<LengthExpr>,
    /// How many turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<NumberExpr>,
    /// The whole climb along the axis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<LengthExpr>,
    /// Turn left-handed about the axis. Default: false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clockwise: Option<bool>,
    /// Where around the axis it starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_angle: Option<AngleExpr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<serde_json::Value>,
    /// The line type: solid, dashed, dotted, center, phantom or hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_style: Option<serde_json::Value>,
    /// The line weight: thin, normal, thick, or a width in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_weight: Option<serde_json::Value>,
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
    /// The line type: solid, dashed, dotted, center, phantom or hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_style: Option<serde_json::Value>,
    /// The line weight: thin, normal, thick, or a width in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_weight: Option<serde_json::Value>,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add the curves where entities meet tools, and the points where curves cross them. Every
/// entity is crossed with every tool: faces, bodies and planes meet in curves; a curve or edge
/// meets a face, body or plane in points. Two planes, or two curves, are refused.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct IntersectionParams {
    /// Faces, planes, curves and edges to intersect, each `{"face": [x, y, z]}`,
    /// `{"edge": [x, y, z]}`, a plane name, `{"sketch", "curve"}`, a standalone curve
    /// `{"model_curve": name}` or another reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 64))]
    pub entities: Option<Vec<GeoRefParam>>,
    /// Whole bodies to intersect, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 64))]
    pub entity_bodies: Option<Vec<String>>,
    /// What the entities are crossed with, in the same forms as `entities`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 64))]
    pub tools: Option<Vec<GeoRefParam>>,
    /// Whole tool bodies, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 64))]
    pub tool_bodies: Option<Vec<String>>,
    /// Keep each piece a curve of its own instead of joining pieces that meet end to end.
    /// Default: false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub separate: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<serde_json::Value>,
    /// The line type: solid, dashed, dotted, center, phantom or hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_style: Option<serde_json::Value>,
    /// The line weight: thin, normal, thick, or a width in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_weight: Option<serde_json::Value>,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Set or clear how curves are shown: standalone curves, sketch curves and 3D sketch curves, in
/// one undo step. A key left out keeps what each curve has; `null` resets it.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct CurveColorParams {
    /// One standalone curve, by name or id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<serde_json::Value>,
    /// Several standalone curves, by name or id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 10000))]
    pub features: Option<Vec<serde_json::Value>>,
    /// Sketch curves and 3D sketch curves, each by its sketch and its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 10000))]
    pub curves: Option<Vec<SketchCurveParam>>,
    /// Sketches, by id or name: every curve and 3D curve of each (a Curves folder item).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(max = 10000))]
    pub sketches: Option<Vec<serde_json::Value>>,
    /// `"#rrggbb"` or `[r, g, b]` (0–255), or null for the default colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<serde_json::Value>,
    /// solid, dashed, dotted, center, phantom or hidden, or null to reset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_style: Option<serde_json::Value>,
    /// thin, normal, thick, a width in pixels from 0.5 to 8, or null to reset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_weight: Option<serde_json::Value>,
    /// How opaque the curves are drawn, above 0 and up to 1, or null for opaque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    /// none, dot (at the start), arrow (at the end, pointing the way the curve runs) or both, or
    /// null for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<String>,
    /// Show a point at each end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_points: Option<bool>,
    /// Show a spline's fit points, or a control point spline's control points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit_points: Option<bool>,
    /// Draw the curves over bodies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_front: Option<bool>,
}

/// A sketch curve or 3D sketch curve named in [`CurveColorParams::curves`].
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct SketchCurveParam {
    /// The sketch, by id or name.
    pub sketch: serde_json::Value,
    /// The curve's id in it (`l1`, `w2`, …).
    pub curve: String,
}

/// A sketch curve or 3D sketch curve that `curve.set_color` changed.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SketchCurveTarget {
    pub sketch: u64,
    pub curve: String,
}

/// What `curve.set_color` returns: the curves it changed and each key it was given (null means
/// reset).
#[derive(Debug, Serialize, JsonSchema)]
pub struct CurveColorResult {
    /// The standalone curves that were changed, by feature id.
    pub features: Vec<u64>,
    /// The sketch curves and 3D sketch curves that were changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub curves: Vec<SketchCurveTarget>,
    /// The colour stored when `color` was in the call; null means cleared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Option<[u8; 3]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub line_style: Option<Option<solidcraft_sketch::CurveLineStyle>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub stroke_weight: Option<Option<solidcraft_sketch::CurveStrokeWeight>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<Option<f32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub ends: Option<Option<solidcraft_sketch::CurveEnds>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_points: Option<Option<bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit_points: Option<Option<bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_front: Option<Option<bool>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub param_warnings: Vec<String>,
}
