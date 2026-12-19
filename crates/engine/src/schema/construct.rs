//! Contracts for the commands in `cmd/construct.rs`: construction axes, points and planes built
//! from model geometry. Their reply is a [`super::features::FeatureResult`].
//!
//! Every reference is a [`GeoRefParam`]; its description says the forms, and each key's says
//! what the evaluation needs it to be (a plane, a line, a point…). A reference of the wrong kind
//! is refused when the feature is evaluated, which fails the command.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::types::{AngleExpr, ConstructionCommon, GeoRefParam, LengthExpr, NumberExpr, PlaneCommon, Point3, feature_common, present};

/// Add a construction axis along the axis of a cylinder, cone or torus face, or of a circular
/// edge.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct AxisThroughCylinderParams {
    /// The face or circular edge whose axis it is. Any line works: a straight edge or sketch
    /// line, X, Y, Z or a construction axis gives itself.
    pub face: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a construction axis square to a face, through a point.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct AxisNormalToFaceParams {
    /// The face: a plane, or a planar, cylindrical, conical, spherical or toroidal face.
    pub face: GeoRefParam,
    /// The point the axis goes through, square to the face where the face is nearest it: a
    /// vertex, a construction point, a sketch point, a fixed point, or the centre of a circular
    /// edge, a sketch circle or arc, or a spherical or toroidal face. Not on the axis of a round
    /// face.
    pub point: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a construction axis where two planes meet.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct AxisTwoPlanesParams {
    /// The first plane or planar face.
    pub a: GeoRefParam,
    /// The second plane or planar face, not parallel to the first.
    pub b: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a construction axis through two points, from `a` towards `b`.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct AxisTwoPointsParams {
    /// The first point: a vertex, a construction point, a sketch point, a fixed point, or the
    /// centre of a circular edge, a sketch circle or arc, or a spherical or toroidal face.
    pub a: GeoRefParam,
    /// The second point, somewhere else.
    pub b: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a construction axis along a straight edge or line.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct AxisEdgeParams {
    /// The line: a straight edge, a sketch line, X, Y, Z or a construction axis (a cylinder, cone
    /// or torus face gives its axis).
    pub edge: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a construction point at a vertex or point.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PointVertexParams {
    /// The point: a vertex, a construction point, a sketch point, a fixed point, or the centre of
    /// a circular edge, a sketch circle or arc, or a spherical or toroidal face.
    pub point: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a construction point where two lines meet, or midway between their closest points.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PointTwoEdgesParams {
    /// The first line: a straight edge, a sketch line, X, Y, Z or a construction axis (a circular
    /// edge or a cylinder, cone or torus face gives its axis).
    pub a: GeoRefParam,
    /// The second line, not parallel to the first.
    pub b: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a construction point where three planes meet.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PointThreePlanesParams {
    /// The first plane or planar face.
    pub a: GeoRefParam,
    /// The second plane or planar face, not parallel to the first.
    pub b: GeoRefParam,
    /// The third plane or planar face, not parallel to the line where the first two meet.
    pub c: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a construction point at the centre of a circle, sphere or torus.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PointCenterParams {
    /// A circular edge, a sketch circle or arc, or a spherical or toroidal face.
    pub of: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a construction point where a line meets a plane.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PointEdgePlaneParams {
    /// The line: a straight edge, a sketch line, X, Y, Z or a construction axis (a circular edge
    /// or a cylinder, cone or torus face gives its axis), not parallel to the plane. Or a curve (a
    /// sketch arc, circle or spline, or another curved model edge) that meets the plane at one point.
    pub edge: GeoRefParam,
    /// The plane or planar face.
    pub plane: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a construction point part way along a path.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PointAlongPathParams {
    /// The path: an edge or a sketch curve, with some length.
    pub path: GeoRefParam,
    /// How far along the path, as a fraction of its length: 0 at its start, 1 at its end (a
    /// value outside is taken as the nearer end). Default: 0.5.
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    #[schemars(with = "NumberExpr")]
    pub t: Option<NumberExpr>,
    /// Whether the path brings what continues it tangentially, so `t` runs along the whole
    /// chain: an edge the edges Fillet's Tangent chain takes, a sketch curve the curves of its
    /// sketch (#26900). Default: false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain: Option<bool>,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a construction point at the average (the centroid) of two or more points.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PointAverageParams {
    /// The points, in any order: vertices, construction points, sketch points, fixed points, or
    /// the centres of circular edges, sketch circles or arcs, or spherical or toroidal faces. The
    /// new point stays at their average as they move.
    #[schemars(length(min = 2, max = 1000))]
    pub points: Vec<GeoRefParam>,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// Add a construction plane halfway between two planes: midway between parallel ones, else
/// through the line where they meet, halving the angle between them.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct MidplaneParams {
    /// The first plane or planar face; between parallel planes, the new plane faces as this one.
    pub a: GeoRefParam,
    /// The second plane or planar face.
    pub b: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: PlaneCommon,
}

/// Add a construction plane through two lines in one plane.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PlaneTwoEdgesParams {
    /// The first line: a straight edge, a sketch line, X, Y, Z or a construction axis (a circular
    /// edge or a cylinder, cone or torus face gives its axis).
    pub a: GeoRefParam,
    /// The second line, in one plane with the first but not on the same line.
    pub b: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: PlaneCommon,
}

/// Add a construction plane containing an axis and a point off that axis.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PlaneAxisPointParams {
    /// An origin axis, construction axis, straight edge or sketch line reference.
    pub axis: GeoRefParam,
    /// A vertex, sketch point, construction point or fixed point, not on the axis.
    pub point: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: PlaneCommon,
}

/// Add a construction plane through three points.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PlaneThreePointsParams {
    /// The first point (the plane's origin): a vertex, a construction point, a sketch point, a
    /// fixed point, or the centre of a circular edge, a sketch circle or arc, or a spherical or
    /// toroidal face.
    pub a: GeoRefParam,
    /// The second point.
    pub b: GeoRefParam,
    /// The third point, not on the line through the first two.
    pub c: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: PlaneCommon,
}

/// Add a construction plane that touches a face at a point.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PlaneTangentParams {
    /// The face: a plane or any face of a body. On a cylindrical, conical, spherical or toroidal
    /// face the plane touches the whole surface the face lies on; on any other curved face (a
    /// loft's, a sweep's, a patch's, an extruded spline's) it touches the face itself, with the
    /// face's exact normal there.
    pub face: GeoRefParam,
    /// Where the plane touches the face, in mm: the point of the face nearest it. Not on the
    /// axis of a round face. Default, for a face picked by a point: that point; required
    /// otherwise.
    #[serde(default)]
    pub at: Option<Point3>,
    /// A plane or planar face to line the plane up with: it touches where the face turns
    /// towards the reference, parallel to it, on the side of `at`. On a planar, cylindrical,
    /// conical, spherical or toroidal face only.
    #[serde(default)]
    pub reference: Option<GeoRefParam>,
    /// With `reference`, how far the plane is turned from it about the face's axis. Not on a
    /// sphere. Default: 0 deg.
    #[serde(default)]
    pub angle: Option<AngleExpr>,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: PlaneCommon,
}

/// Add a construction plane square to a path, part way along it.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PlaneAlongPathParams {
    /// The path: an edge or a sketch curve, with some length.
    pub path: GeoRefParam,
    /// How far along the path, as a fraction of its length: 0 at its start, 1 at its end (a
    /// value outside is taken as the nearer end). Default: 0.5.
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    #[schemars(with = "NumberExpr")]
    pub t: Option<NumberExpr>,
    /// Whether the path brings what continues it tangentially, so `t` runs along the whole
    /// chain: an edge the edges Fillet's Tangent chain takes, a sketch curve the curves of its
    /// sketch (#26900). Default: false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain: Option<bool>,
    /// Which way the plane stands: `across` the path, square to it (the default), or `along`
    /// it, holding the path's tangent (its x axis) and square to the path's own plane, facing out
    /// of the way the path turns. On a body's edge beside an upright wall (a face within 60° of
    /// the plane's normal) it touches the wall and faces out of the material as the wall does, on
    /// a hole's rim too. A straight path has no plane of its own, so `along` needs a curved path
    /// or a chain of edges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orientation: Option<PathPlaneOrientation>,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: PlaneCommon,
}

/// Which way a plane along a path stands.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PathPlaneOrientation {
    /// Square to the path.
    Across,
    /// Holding the path's tangent, square to the path's own plane: against an upright wall
    /// beside a body's edge, facing out of the material.
    Along,
}

/// Add a construction plane that holds a line and is square to a plane.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PlanePerpendicularParams {
    /// The plane or planar face the new plane is square to.
    pub plane: GeoRefParam,
    /// The line it holds: a straight edge, a sketch line, X, Y, Z or a construction axis (a
    /// circular edge or a cylinder, cone or torus face gives its axis), not square to `plane`.
    pub line: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: PlaneCommon,
}

/// Add a construction plane that passes through a point and is square to a line.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PlaneSquareToLineParams {
    /// The line the new plane is square to: a straight edge, a sketch line, X, Y, Z or a
    /// construction axis (a circular edge or a cylinder, cone or torus face gives its axis).
    pub line: GeoRefParam,
    /// The point the new plane passes through: a vertex, sketch point, construction point or
    /// fixed point, on the line or off it.
    pub point: GeoRefParam,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: PlaneCommon,
}

/// Add a construction plane, axis or point (`construct.plane`, `construct.axis`,
/// `construct.point`) with the first of the family's methods (`construct.plane.*`…, in the order
/// the commands are listed) that takes the references in its reference parameters, with `with`.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct ConstructAutoParams {
    /// What to build it from, one to three references in any order.
    #[schemars(length(min = 1, max = 3))]
    pub refs: Vec<GeoRefParam>,
    /// The method's other parameters (`offset`, `angle`, `t`, `name`…): only a method that takes
    /// them all is used.
    #[serde(default)]
    pub with: Option<serde_json::Map<String, serde_json::Value>>,
}

/// What `construct.plane`, `construct.axis` and `construct.point` return: the feature, and the
/// method they chose.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ConstructAutoResult {
    /// The id of the CONSTRUCT command whose method was used (`construct.plane.midplane`…).
    pub method: String,
    #[serde(flatten)]
    pub feature: super::features::FeatureResult,
}

/// Where a coordinate system's origin is: a point, `center` or `bottom` of the active
/// placement's bodies (kept as that typed point), or a reference.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum FrameOrigin {
    /// A point in mm, in the world.
    At(Point3),
    /// `center`: the middle of the box around the active placement's bodies (the whole design
    /// at the top); `bottom`: the middle of that box's bottom (lowest world Z).
    Keyword(FrameOriginKeyword),
    /// A vertex, a round edge's or face's centre, a point picked on a face, a construction
    /// point, a sketch point, or a coordinate system's origin.
    Ref(GeoRefParam),
}

/// A place on the box around the active placement's bodies.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FrameOriginKeyword {
    Center,
    Bottom,
}

/// Which two axes of a coordinate system are given (`axes` method).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CoordinateSystemAxes {
    /// Z, then X.
    Zx,
    /// Z, then Y.
    Zy,
    /// X, then Y.
    Xy,
}

/// A coordinate system's direction: typed, or from a reference.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum FrameDirection {
    /// A direction in the world: `[x, y, z]`, not zero.
    Dir(Point3),
    /// An edge, line or axis (its direction), or a face or plane (its normal).
    Ref(GeoRefParam),
}

/// Add a coordinate system (#14644): a frame of the active component, a history step that
/// changes nothing before it. Its origin, X/Y/Z axes and XY/XZ/YZ planes are datums: a sketch
/// plane (`CS1` or `CS1/XZ`), a joint side (`CS1` is the whole frame), a construction input, or
/// the frame an export is written in. Hidden until shown in the Browser.
/// How a coordinate system is defined. Each takes the fields its name lists; without `method`
/// a call gives `origin` with optional `z` and `x` (the `z_axis_x_axis_origin` method).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CoordinateSystemMethod {
    /// From `selection`: a point for the origin, a line for X, a plane for Z.
    Inferred,
    /// `translate` and `rotate` from `reference` (the world without one).
    Dynamic,
    /// `translate` and `rotate` from `reference` (the world without one).
    OffsetCsys,
    /// `origin`, X toward `x_point`, Y toward `y_point`.
    OriginXPointYPoint,
    /// `origin`, `x_axis`, `y_axis` (made square to X), with `x_flip` and `y_flip`.
    XAxisYAxisOrigin,
    /// `origin`, and two axes `first` and `second` (`axes` says which), each a `{"vector": ...}`
    /// direction; `second` is made square to `first`, and parallel ones are refused.
    Axes,
    /// `origin`, `z`, `x` (made square to Z), with `z_flip` and `x_flip`.
    ZAxisXAxisOrigin,
    /// `origin`, `z`, `y` (made square to Z), with `z_flip` and `y_flip`.
    ZAxisYAxisOrigin,
    /// Z the normal of `plane`, X along `vector` (`vector_flip`), origin `origin` dropped onto the plane.
    PlaneVector,
    /// X and Y the normals of `x_plane` and `y_plane`, the origin where all three planes meet.
    ThreePlanes,
    /// The frame of `object`: another coordinate system, or a planar face.
    ObjectCsys,
    /// The active component's own axes at its origin.
    Absolute,
}

/// Add a coordinate system (#14644): a frame of the active component, a history step that
/// changes nothing before it. Its origin, X/Y/Z axes and XY/XZ/YZ planes are datums: a sketch
/// plane (`CS1` or `CS1/XZ`), a joint side (`CS1` is the whole frame), a construction input, or
/// the frame an export is written in. Hidden until shown in the Browser.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct CoordinateSystemParams {
    /// How it is defined. Default: `origin` with optional `z` and `x`.
    #[serde(default, deserialize_with = "present")]
    pub method: Option<CoordinateSystemMethod>,
    /// Where its origin is.
    #[serde(default, deserialize_with = "present")]
    pub origin: Option<FrameOrigin>,
    /// Which two axes `first` and `second` give (`axes` method): `zx`, `zy` or `xy`.
    #[serde(default, deserialize_with = "present")]
    pub axes: Option<CoordinateSystemAxes>,
    /// The first axis (`axes` method): `{"vector": {...}}`, a direction by one of the shared
    /// vector methods (a face's normal, an edge or axis, two points, a coordinate system's axis,
    /// typed components); `reverse` turns it round.
    #[serde(default, deserialize_with = "present")]
    pub first: Option<super::types::VectorParam>,
    /// The second axis (`axes` method), as `first`; it is made square to the first.
    #[serde(default, deserialize_with = "present")]
    pub second: Option<super::types::VectorParam>,
    /// Its Z axis. Default: the active component's Z.
    #[serde(default, deserialize_with = "present")]
    pub z: Option<FrameDirection>,
    /// Its X axis, laid square to Z. Default: the component's X (its Y when Z runs along X).
    #[serde(default, deserialize_with = "present")]
    pub x: Option<FrameDirection>,
    /// Its Y axis (`z_axis_y_axis_origin`), laid square to Z.
    #[serde(default, deserialize_with = "present")]
    pub y: Option<FrameDirection>,
    /// Reverse Z (a face's normal points out of the body; an edge has no side of its own).
    #[serde(default, deserialize_with = "present")]
    pub z_flip: Option<bool>,
    /// Reverse X.
    #[serde(default, deserialize_with = "present")]
    pub x_flip: Option<bool>,
    /// Reverse Y.
    #[serde(default, deserialize_with = "present")]
    pub y_flip: Option<bool>,
    /// What `inferred` builds the frame from.
    #[serde(default, deserialize_with = "present")]
    pub selection: Option<Vec<GeoRefParam>>,
    /// The point X runs toward (`origin_x_point_y_point`).
    #[serde(default, deserialize_with = "present")]
    pub x_point: Option<GeoRefParam>,
    /// The point Y runs toward (`origin_x_point_y_point`).
    #[serde(default, deserialize_with = "present")]
    pub y_point: Option<GeoRefParam>,
    /// The X axis (`x_axis_y_axis_origin`): a line, an edge or an axis.
    #[serde(default, deserialize_with = "present")]
    pub x_axis: Option<GeoRefParam>,
    /// The Y axis (`x_axis_y_axis_origin`).
    #[serde(default, deserialize_with = "present")]
    pub y_axis: Option<GeoRefParam>,
    /// The plane whose normal is Z (`plane_vector`).
    #[serde(default, deserialize_with = "present")]
    pub plane: Option<GeoRefParam>,
    /// The direction of X (`plane_vector`).
    #[serde(default, deserialize_with = "present")]
    pub vector: Option<GeoRefParam>,
    /// Reverse `vector`.
    #[serde(default, deserialize_with = "present")]
    pub vector_flip: Option<bool>,
    /// The planes of `three_planes`.
    #[serde(default, deserialize_with = "present")]
    pub x_plane: Option<GeoRefParam>,
    #[serde(default, deserialize_with = "present")]
    pub y_plane: Option<GeoRefParam>,
    #[serde(default, deserialize_with = "present")]
    pub z_plane: Option<GeoRefParam>,
    /// The coordinate system or planar face `object_csys` takes its frame from.
    #[serde(default, deserialize_with = "present")]
    pub object: Option<GeoRefParam>,
    /// The coordinate system an offset is from, by name (`dynamic`, `offset_csys`).
    #[serde(default, deserialize_with = "present")]
    pub reference: Option<String>,
    /// The offset along the reference's X, Y and Z.
    #[serde(default, deserialize_with = "present")]
    pub translate: Option<[LengthExpr; 3]>,
    /// The turns about the reference's X, then Y, then Z.
    #[serde(default, deserialize_with = "present")]
    pub rotate: Option<[AngleExpr; 3]>,
    #[serde(flatten, deserialize_with = "feature_common")]
    pub common: ConstructionCommon,
}

/// A coordinate system's frame in the world, where the active placement shows it.
#[derive(Debug, Default, serde::Serialize, JsonSchema)]
pub struct FrameAxes {
    pub origin: [f64; 3],
    pub x: [f64; 3],
    pub y: [f64; 3],
    pub z: [f64; 3],
}

/// What `construct.coordinate_system` returns: a feature command's reply and the frame.
#[derive(Debug, serde::Serialize, JsonSchema)]
pub struct CoordinateSystemResult {
    #[serde(flatten)]
    pub feature: super::features::FeatureResult,
    /// The frame, once evaluated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<FrameAxes>,
}
