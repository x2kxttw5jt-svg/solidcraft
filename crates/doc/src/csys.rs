//! Coordinate system definitions (#14644): by method, resolved to a right-handed frame.

use serde::{Deserialize, Serialize};
use solidcraft_geom::prelude::*;

use crate::walk::Vec3;

use crate::construct::{self, Ctx, GeoRef};
use crate::expr::Kind;
use crate::{Dir, DocError, FeatureKind, PointExpr, Result};

/// Translation (mm in the reference frame) and rotation (degrees about reference X, Y, Z).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, solidcraft_derive::Walk)]
pub struct CsysOffsetValues {
    #[serde(default = "zero_point_expr")]
    #[walk(length = "Translation")]
    pub translate: PointExpr,
    #[serde(default = "zero_point_expr")]
    #[walk(angle = "Rotation")]
    pub rotate: PointExpr,
}

impl Default for CsysOffsetValues {
    fn default() -> Self {
        Self { translate: zero_point_expr(), rotate: zero_point_expr() }
    }
}

fn zero_point_expr() -> PointExpr {
    crate::point_expr(Vec3::ZERO)
}

/// Which two axes [`CsysMethod::Axes`] is given; the third is made from them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CsysAxes {
    /// Z first, then X (turned square to Z).
    #[serde(rename = "zx")]
    ZX,
    /// Z first, then Y (turned square to Z).
    #[serde(rename = "zy")]
    ZY,
    /// X first, then Y (turned square to X).
    #[serde(rename = "xy")]
    XY,
}

impl crate::walk::Walk for CsysAxes {}

/// How a coordinate system is defined. Serialized with `"method"`; older designs without it
/// load as [`Self::ZAxisXAxisOrigin`] with `origin` / `z` / `x` fields only.
// `remote = "Self"` makes the derived (de)serializers inherent functions, so the trait impls at
// the end of this file can add the legacy form without calling themselves.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, solidcraft_derive::Walk)]
#[serde(remote = "Self", tag = "method", rename_all = "snake_case")]
pub enum CsysMethod {
    /// Inferred: derive origin and axes from whatever geometry is selected (default for new CSYS).
    Inferred {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        selection: Vec<GeoRef>,
    },
    /// Origin at the first point; X toward the second; Y from the third (projected square to X).
    OriginXPointYPoint { origin: GeoRef, x_point: GeoRef, y_point: GeoRef },
    /// Pick origin, an X axis (line/edge), and a Y axis; X is kept, Y is made square to X.
    XAxisYAxisOrigin {
        origin: GeoRef,
        x_axis: GeoRef,
        y_axis: GeoRef,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        x_flip: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        y_flip: bool,
    },
    /// Origin, Z axis, X axis (X made square to Z). SolidCraft's original command shape.
    ZAxisXAxisOrigin {
        origin: GeoRef,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        z: Option<GeoRef>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        z_dir: Option<Dir>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        z_flip: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        x: Option<GeoRef>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        x_dir: Option<Dir>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        x_flip: bool,
    },
    ZAxisYAxisOrigin {
        origin: GeoRef,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        z: Option<GeoRef>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        z_dir: Option<Dir>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        z_flip: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        y: Option<GeoRef>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        y_dir: Option<Dir>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        y_flip: bool,
    },
    /// A plane (normal = Z) and a vector in the plane (X); origin on the plane at the pick.
    PlaneVector {
        plane: GeoRef,
        vector: GeoRef,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        origin: Option<GeoRef>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        vector_flip: bool,
    },
    /// Three planes: normals become X, Y, Z; origin at their mutual intersection.
    ThreePlanes { x_plane: GeoRef, y_plane: GeoRef, z_plane: GeoRef },
    /// The origin, and two of the three axes each given as a direction by the shared vector
    /// methods (a face's normal, an edge, axis or line, two points, another coordinate system's
    /// axis, typed components), each of which can be turned round. The second is made square to
    /// the first; two parallel ones are refused.
    Axes { origin: GeoRef, axes: CsysAxes, first: Box<crate::VectorDef>, second: Box<crate::VectorDef> },
    /// Another coordinate system datum, or a planar face (triad on the face at the pick).
    ObjectCsys { object: GeoRef },
    /// The active component's absolute axes at the origin.
    Absolute,
    /// On-screen manipulator and typed offset from a reference CSYS (`reference` absent = absolute).
    Dynamic {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reference: Option<crate::FeatureName>,
        #[serde(flatten)]
        offset: CsysOffsetValues,
    },
    /// Translation and rotation relative to another coordinate system.
    OffsetCsys {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reference: Option<crate::FeatureName>,
        #[serde(flatten)]
        offset: CsysOffsetValues,
    },
}

impl Default for CsysMethod {
    fn default() -> Self {
        Self::Inferred { selection: Vec::new() }
    }
}

impl CsysMethod {
    /// References this method reads for evaluation and walk.
    pub fn refs(&self) -> Vec<&GeoRef> {
        match self {
            Self::Inferred { selection } => selection.iter().collect(),
            Self::OriginXPointYPoint { origin, x_point, y_point } => vec![origin, x_point, y_point],
            Self::XAxisYAxisOrigin { origin, x_axis, y_axis, .. } => vec![origin, x_axis, y_axis],
            Self::ZAxisXAxisOrigin { origin, z, x, .. } => std::iter::once(origin).chain(z.iter()).chain(x.iter()).collect(),
            Self::ZAxisYAxisOrigin { origin, z, y, .. } => std::iter::once(origin).chain(z.iter()).chain(y.iter()).collect(),
            Self::PlaneVector { plane, vector, origin, .. } => origin.iter().chain([plane, vector]).collect(),
            Self::Axes { origin, first, second, .. } => std::iter::once(origin).chain(first.method.refs()).chain(second.method.refs()).collect(),
            Self::ThreePlanes { x_plane, y_plane, z_plane } => vec![x_plane, y_plane, z_plane],
            Self::ObjectCsys { object } => vec![object],
            Self::Absolute => Vec::new(),
            Self::Dynamic { .. } | Self::OffsetCsys { .. } => Vec::new(),
        }
    }

    pub fn refs_mut(&mut self) -> Vec<&mut GeoRef> {
        match self {
            Self::Inferred { selection } => selection.iter_mut().collect(),
            Self::OriginXPointYPoint { origin, x_point, y_point } => vec![origin, x_point, y_point],
            Self::XAxisYAxisOrigin { origin, x_axis, y_axis, .. } => vec![origin, x_axis, y_axis],
            Self::ZAxisXAxisOrigin { origin, z, x, .. } => {
                let mut out = vec![origin];
                if let Some(z) = z {
                    out.push(z);
                }
                if let Some(x) = x {
                    out.push(x);
                }
                out
            }
            Self::ZAxisYAxisOrigin { origin, z, y, .. } => {
                let mut out = vec![origin];
                if let Some(z) = z {
                    out.push(z);
                }
                if let Some(y) = y {
                    out.push(y);
                }
                out
            }
            Self::PlaneVector { plane, vector, origin, .. } => {
                let mut out = vec![plane, vector];
                if let Some(o) = origin {
                    out.push(o);
                }
                out
            }
            Self::Axes { origin, first, second, .. } => {
                let mut out = vec![origin];
                out.extend(first.method.refs_mut());
                out.extend(second.method.refs_mut());
                out
            }
            Self::ThreePlanes { x_plane, y_plane, z_plane } => vec![x_plane, y_plane, z_plane],
            Self::ObjectCsys { object } => vec![object],
            Self::Absolute => Vec::new(),
            Self::Dynamic { .. } | Self::OffsetCsys { .. } => Vec::new(),
        }
    }
}

/// Resolve a coordinate system definition to origin, X, and Y (Z = X × Y).
pub(crate) fn resolve(ctx: &Ctx, method: &CsysMethod) -> Result<(Vec3, Vec3, Vec3)> {
    match method {
        CsysMethod::Absolute => Ok((Vec3::ZERO, Vec3::X, Vec3::Y)),
        CsysMethod::Inferred { selection } => infer(ctx, selection),
        CsysMethod::OriginXPointYPoint { origin, x_point, y_point } => {
            let (o, px, py) = (construct::point(ctx, origin)?, construct::point(ctx, x_point)?, construct::point(ctx, y_point)?);
            frame_from_origin_x_y_points(o, px, py)
        }
        CsysMethod::XAxisYAxisOrigin { origin, x_axis, y_axis, x_flip, y_flip } => {
            let o = construct::point(ctx, origin)?;
            let mut xv = axis_dir(ctx, x_axis)?;
            let mut yv = axis_dir(ctx, y_axis)?;
            if *x_flip {
                xv = -xv;
            }
            if *y_flip {
                yv = -yv;
            }
            frame_from_x_y_origin(o, xv, yv, "Y")
        }
        CsysMethod::ZAxisXAxisOrigin { origin, z, z_dir, z_flip, x, x_dir, x_flip } => {
            let o = construct::point(ctx, origin)?;
            let zv = axis_or_dir(ctx, z, z_dir, *z_flip, "Z", Vec3::Z)?;
            let xv = match (x, x_dir) {
                (Some(g), None) => square_to(zv, axis_dir(ctx, g)?, "X")?,
                (None, Some(d)) => square_to(zv, Vec3::from(*d), "X")?,
                (Some(_), Some(_)) => return Err(invalid("give X by a reference or as numbers, not both")),
                (None, None) => square_fallback(zv),
            };
            let xv = if *x_flip { -xv } else { xv };
            let (xv, yv) = z_frame(zv, xv, "X")?;
            Ok((o, xv, yv))
        }
        CsysMethod::ZAxisYAxisOrigin { origin, z, z_dir, z_flip, y, y_dir, y_flip } => {
            let o = construct::point(ctx, origin)?;
            let zv = axis_or_dir(ctx, z, z_dir, *z_flip, "Z", Vec3::Z)?;
            let yv = axis_or_dir(ctx, y, y_dir, *y_flip, "Y", Vec3::Y)?;
            // The frame with its first axis along Y gives (Y, Z × Y); Z × Y is -X.
            let (yv, neg_x) = z_frame(zv, square_to(zv, yv, "Y")?, "Y")?;
            Ok((o, -neg_x, yv))
        }
        CsysMethod::Axes { origin, axes, first, second } => {
            let o = construct::point(ctx, origin)?;
            let a = crate::vector_def::resolve_vector(ctx, first.as_ref())?;
            let b = crate::vector_def::resolve_vector(ctx, second.as_ref())?;
            axes_frame(o, *axes, a, b)
        }
        CsysMethod::PlaneVector { plane, vector, origin, vector_flip } => plane_vector(ctx, plane, vector, origin.as_ref(), *vector_flip),
        CsysMethod::ThreePlanes { x_plane, y_plane, z_plane } => three_planes(ctx, x_plane, y_plane, z_plane),
        CsysMethod::ObjectCsys { object } => object_csys(ctx, object),
        CsysMethod::Dynamic { reference, offset } | CsysMethod::OffsetCsys { reference, offset } => offset_from_reference(ctx, reference, offset),
    }
}

/// The frame at `o` whose two `axes` run along `a` and then `b` (turned square to `a`). The two
/// being parallel is an error, not a frame.
fn axes_frame(o: Vec3, axes: CsysAxes, a: Vec3, b: Vec3) -> Result<(Vec3, Vec3, Vec3)> {
    let parallel = || invalid("the two axes are parallel: give two different directions");
    let (a, b) = (unit(a).ok_or_else(|| invalid("the first axis has no length"))?, unit(b).ok_or_else(|| invalid("the second axis has no length"))?);
    match axes {
        CsysAxes::ZX => {
            let (x, y) = z_frame(a, b, "second").map_err(|_| parallel())?;
            Ok((o, x, y))
        }
        CsysAxes::ZY => {
            // The frame with its first axis along Y gives (Y, Z × Y); Z × Y is -X.
            let (y, neg_x) = z_frame(a, b, "second").map_err(|_| parallel())?;
            Ok((o, -neg_x, y))
        }
        CsysAxes::XY => Ok((o, a, square_to(a, b, "second").map_err(|_| parallel())?)),
    }
}

fn offset_from_reference(ctx: &Ctx, reference: &Option<crate::FeatureName>, offset: &CsysOffsetValues) -> Result<(Vec3, Vec3, Vec3)> {
    let (o, x, y) = resolve_reference_frame(ctx, reference.as_ref())?;
    let t = eval_lengths(ctx, &offset.translate)?;
    let r = eval_angles(ctx, &offset.rotate)?;
    offset_frame((o, x, y), t, r)
}

/// The frame `t` (mm, along the reference's axes) from the reference origin, its axes the
/// reference's turned `r` (degrees, right-handed) about the reference's X, then Y, then Z.
fn offset_frame((o, x, y): (Vec3, Vec3, Vec3), t: Vec3, r: Vec3) -> Result<(Vec3, Vec3, Vec3)> {
    // The kernel's frame about Y with X second has X × Y, the reference Z, first.
    let [z, _] = solidcraft_kernel::affine::frame_axes(arr(y), arr(x)).map_err(|_| invalid("the reference axes are parallel"))?;
    let z = Vec3::from(z);
    let mut turn = crate::IDENTITY;
    for (axis, deg) in [([1.0, 0.0, 0.0], r.x), ([0.0, 1.0, 0.0], r.y), ([0.0, 0.0, 1.0], r.z)] {
        if deg != 0.0 {
            let step = solidcraft_kernel::affine::rotation([0.0; 3], axis, deg.to_radians()).map_err(|_| invalid("the rotation is not a number"))?;
            turn = solidcraft_kernel::affine::then(&turn, &step).map_err(|_| invalid("the rotation is not a number"))?;
        }
    }
    // Local directions under the turn, then carried into the reference frame.
    let to_world = |l: [f64; 3]| x * l[0] + y * l[1] + z * l[2];
    let lx = solidcraft_kernel::affine::apply_point(&turn, [1.0, 0.0, 0.0]);
    let ly = solidcraft_kernel::affine::apply_point(&turn, [0.0, 1.0, 0.0]);
    let origin = o + to_world(arr(t));
    let xv = unit(to_world(lx)).ok_or_else(|| invalid("the X axis has no length"))?;
    let yv = unit(to_world(ly)).ok_or_else(|| invalid("the Y axis has no length"))?;
    Ok((origin, xv, yv))
}

fn resolve_reference_frame(ctx: &Ctx, reference: Option<&crate::FeatureName>) -> Result<(Vec3, Vec3, Vec3)> {
    let Some(feature) = reference else {
        return Ok((Vec3::ZERO, Vec3::X, Vec3::Y));
    };
    let f = ctx.doc.find_feature(feature).ok_or_else(|| invalid(&format!("no coordinate system `{feature}`")))?;
    if !matches!(f.kind, FeatureKind::CoordinateSystem { .. }) {
        return Err(invalid("the reference must be a coordinate system feature"));
    }
    if f.component != ctx.component {
        return Err(invalid("the reference coordinate system must be in the same component"));
    }
    let m = ctx.st.frames.get(&f.id).ok_or_else(|| invalid("place the reference coordinate system earlier in the timeline"))?;
    mat_to_frame(m)
}

fn eval_lengths(ctx: &Ctx, p: &PointExpr) -> Result<Vec3> {
    Ok(Vec3::new(
        crate::eval::val(ctx.vals, &p[0], Kind::Length)?,
        crate::eval::val(ctx.vals, &p[1], Kind::Length)?,
        crate::eval::val(ctx.vals, &p[2], Kind::Length)?,
    ))
}

fn eval_angles(ctx: &Ctx, p: &PointExpr) -> Result<Vec3> {
    // Typed offsets are in degrees; the expression evaluator works in radians.
    Ok(Vec3::new(
        crate::eval::val(ctx.vals, &p[0], Kind::Angle)?.to_degrees(),
        crate::eval::val(ctx.vals, &p[1], Kind::Angle)?.to_degrees(),
        crate::eval::val(ctx.vals, &p[2], Kind::Angle)?.to_degrees(),
    ))
}

fn mat_to_frame(m: &crate::Mat) -> Result<(Vec3, Vec3, Vec3)> {
    let o = Vec3::new(m[3][0], m[3][1], m[3][2]);
    let x = Vec3::new(m[0][0], m[0][1], m[0][2]);
    let y = Vec3::new(m[1][0], m[1][1], m[1][2]);
    let x = unit(x).ok_or_else(|| invalid("the X axis has no length"))?;
    let y = unit(y).ok_or_else(|| invalid("the Y axis has no length"))?;
    Ok((o, x, y))
}

fn infer(ctx: &Ctx, selection: &[GeoRef]) -> Result<(Vec3, Vec3, Vec3)> {
    if selection.is_empty() {
        return Err(DocError::Invalid("pick a point, curve or plane to infer a coordinate system".into()));
    }
    let mut origin = None;
    let mut x = None;
    let mut z = None;
    // With no point picked, the origin is on the picked plane (its origin), else at the start
    // of the picked line.
    let mut plane_origin = None;
    let mut line_start = None;
    for g in selection {
        if origin.is_none() && construct::point(ctx, g).is_ok() {
            origin = Some(construct::point(ctx, g)?);
            continue;
        }
        if x.is_none()
            && let Ok(d) = construct::line(ctx, g)
        {
            x = Some(unit(d.1 - d.0).ok_or_else(|| DocError::Invalid("inferred X axis has no length".into()))?);
            line_start = Some(d.0);
            continue;
        }
        if z.is_none()
            && let Ok(p) = construct::plane(ctx, g)
        {
            z = Some(unit(p.normal()).ok_or_else(|| DocError::Invalid("inferred plane has no normal".into()))?);
            plane_origin = Some(p.origin);
        }
    }
    let o =
        origin.or(plane_origin).or(line_start).ok_or_else(|| DocError::Invalid("inferred coordinate system needs a point for the origin".into()))?;
    let zv = z.unwrap_or(Vec3::Z);
    let xv = x.map(|v| square_to(zv, v, "X")).transpose()?.unwrap_or_else(|| square_fallback(zv));
    let (xv, yv) = z_frame(zv, xv, "X")?;
    Ok((o, xv, yv))
}

fn plane_vector(ctx: &Ctx, plane: &GeoRef, vector: &GeoRef, origin: Option<&GeoRef>, flip: bool) -> Result<(Vec3, Vec3, Vec3)> {
    let pl = construct::plane(ctx, plane)?;
    let mut xv = axis_dir(ctx, vector)?;
    if flip {
        xv = -xv;
    }
    let zv = unit(pl.normal()).ok_or_else(|| invalid("plane has no normal"))?;
    if solidcraft_kernel::direction_cosine(arr(xv), arr(zv)).is_none_or(|c| c.abs() > 1.0 - 1e-6) {
        return Err(invalid("the vector must not be parallel to the plane normal"));
    }
    let (xv, yv) = z_frame(zv, xv, "vector")?;
    let o = match origin {
        // The picked point dropped onto the plane along its normal.
        Some(g) => {
            let p = construct::point(ctx, g)?;
            p - zv * solidcraft_kernel::affine::distance_along(arr(pl.origin), arr(zv), arr(p))
        }
        None => pl.origin,
    };
    Ok((o, xv, yv))
}

fn three_planes(ctx: &Ctx, xa: &GeoRef, ya: &GeoRef, za: &GeoRef) -> Result<(Vec3, Vec3, Vec3)> {
    use crate::construct::PointDef;
    let o = construct::resolve_point(ctx, &PointDef::ThreePlanes { a: xa.clone(), b: ya.clone(), c: za.clone() })?;
    let xv = plane_normal(ctx, xa, "first plane")?;
    // The second normal square to the first: unit and square, so the third axis is sound.
    let yv = square_to(xv, plane_normal(ctx, ya, "second plane")?, "second plane")?;
    // Z is X × Y; when the third normal points the other way, Y turns over so Z follows it.
    let zn = plane_normal(ctx, za, "third plane")?;
    let [z, _] = solidcraft_kernel::affine::frame_axes(arr(yv), arr(xv)).map_err(|_| invalid("the first two planes are parallel"))?;
    let along = solidcraft_kernel::direction_cosine(z, arr(zn)).unwrap_or(1.0);
    Ok((o, xv, if along < 0.0 { -yv } else { yv }))
}

fn plane_normal(ctx: &Ctx, g: &GeoRef, label: &str) -> Result<Vec3> {
    unit(construct::plane(ctx, g)?.normal()).ok_or_else(|| invalid(&format!("the {label} has no normal")))
}

fn axis_or_dir(ctx: &Ctx, r: &Option<GeoRef>, typed: &Option<Dir>, flip: bool, what: &str, default: Vec3) -> Result<Vec3> {
    match (r, typed) {
        (None, None) => Ok(if flip { -default } else { default }),
        _ => dir_ref(ctx, r, typed, flip, what),
    }
}

fn object_csys(ctx: &Ctx, object: &GeoRef) -> Result<(Vec3, Vec3, Vec3)> {
    if let GeoRef::Datum { datum } = object {
        return construct::datum_frame(ctx, datum);
    }
    if let Ok(pl) = construct::plane(ctx, object) {
        let zv = unit(pl.normal()).ok_or_else(|| invalid("face has no normal"))?;
        let (xv, yv) = z_frame(zv, square_fallback(zv), "face")?;
        return Ok((pl.origin, xv, yv));
    }
    Err(invalid("pick a coordinate system or a planar face"))
}

fn frame_from_origin_x_y_points(o: Vec3, px: Vec3, py: Vec3) -> Result<(Vec3, Vec3, Vec3)> {
    let xv = unit(px - o).ok_or_else(|| invalid("origin and X point must be different"))?;
    let yv = square_to(xv, py - o, "Y point")?;
    Ok((o, xv, yv))
}

fn frame_from_x_y_origin(o: Vec3, xv: Vec3, yv: Vec3, y_label: &str) -> Result<(Vec3, Vec3, Vec3)> {
    let xv = unit(xv).ok_or_else(|| invalid("X axis has no length"))?;
    let yv = square_to(xv, yv, y_label)?;
    Ok((o, xv, yv))
}

fn axis_dir(ctx: &Ctx, g: &GeoRef) -> Result<Vec3> {
    let dir = match g {
        GeoRef::Edge { .. } | GeoRef::Face { .. } => construct::model_axis(ctx.st, g).map(|(_, d)| d)?,
        _ => construct::line(ctx, g)
            .and_then(|(a, b)| unit(b - a).ok_or_else(|| invalid("axis has no length")))
            .or_else(|_| construct::plane(ctx, g).and_then(|p| unit(p.normal()).ok_or_else(|| invalid("plane has no normal"))))?,
    };
    Ok(construct::canonical_dir(dir))
}

fn dir_ref(ctx: &Ctx, r: &Option<GeoRef>, typed: &Option<Dir>, flip: bool, what: &str) -> Result<Vec3> {
    let v = match (r, typed) {
        (Some(_), Some(_)) => return Err(invalid(&format!("give the {what} by a reference or as numbers, not both"))),
        (Some(g), None) => axis_dir(ctx, g)?,
        (None, Some(d)) => Vec3::from(*d),
        (None, None) => return Err(invalid(&format!("the {what} direction is missing"))),
    };
    Ok(if flip { -v } else { v })
}

/// `v`'s part square to `z`, made unit by the kernel.
fn square_to(z: Vec3, v: Vec3, label: &str) -> Result<Vec3> {
    // The kernel's frame about `z` puts its second axis along `v`'s part square to `z`.
    solidcraft_kernel::affine::frame_axes(arr(z), arr(v))
        .map(|[_, y]| Vec3::from(y))
        .map_err(|_| invalid(&format!("the {label} direction is parallel to Z")))
}

/// The X and Y axes of the right-handed frame with Z along `z` and X along `x`'s part square to
/// it: the kernel's frame about `z` has `x` second and `Y` turned back first.
fn z_frame(z: Vec3, x: Vec3, label: &str) -> Result<(Vec3, Vec3)> {
    let [back, along] =
        solidcraft_kernel::affine::frame_axes(arr(z), arr(x)).map_err(|_| invalid(&format!("the {label} direction is parallel to Z")))?;
    Ok((Vec3::from(along), -Vec3::from(back)))
}

/// `v` made unit by the kernel, `None` for no length.
fn unit(v: Vec3) -> Option<Vec3> {
    crate::unit_direction(v)
}

fn arr(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

fn square_fallback(z: Vec3) -> Vec3 {
    square_to(z, Vec3::X, "").or_else(|_| square_to(z, Vec3::Y, "")).unwrap_or_else(|_| z.any_perp())
}

fn invalid(msg: &str) -> DocError {
    DocError::Invalid(msg.into())
}

impl serde::Serialize for CsysMethod {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        CsysMethod::serialize(self, serializer)
    }
}

impl<'de> serde::Deserialize<'de> for CsysMethod {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(deserializer)?;
        if v.get("method").is_some() {
            return CsysMethod::deserialize(v).map_err(serde::de::Error::custom);
        }
        if v.get("origin").is_some() {
            let legacy: LegacyCoordinateSystem = serde_json::from_value(v).map_err(serde::de::Error::custom)?;
            return Ok(legacy.into());
        }
        Ok(CsysMethod::default())
    }
}

#[derive(serde::Deserialize)]
struct LegacyCoordinateSystem {
    origin: GeoRef,
    #[serde(default)]
    z: Option<GeoRef>,
    #[serde(default)]
    z_dir: Option<Dir>,
    #[serde(default)]
    z_flip: bool,
    #[serde(default)]
    x: Option<GeoRef>,
    #[serde(default)]
    x_dir: Option<Dir>,
    #[serde(default)]
    x_flip: bool,
}

impl From<LegacyCoordinateSystem> for CsysMethod {
    fn from(l: LegacyCoordinateSystem) -> Self {
        CsysMethod::ZAxisXAxisOrigin { origin: l.origin, z: l.z, z_dir: l.z_dir, z_flip: l.z_flip, x: l.x, x_dir: l.x_dir, x_flip: l.x_flip }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-9
    }

    /// A saved method reads back as itself, and a design without `method` reads as the old shape.
    #[test]
    fn a_saved_method_reads_back() {
        let methods = [
            CsysMethod::Absolute,
            CsysMethod::default(),
            CsysMethod::OffsetCsys {
                reference: Some("Base".into()),
                offset: CsysOffsetValues { translate: crate::point_expr(Vec3::new(1.0, 2.0, 3.0)), rotate: zero_point_expr() },
            },
        ];
        for m in methods {
            let text = serde_json::to_string(&m).unwrap();
            assert!(text.contains("\"method\""), "{text}");
            let back: CsysMethod = serde_json::from_str(&text).unwrap();
            assert_eq!(back, m);
        }
        let origin = serde_json::to_value(GeoRef::Point { p: Vec3::new(1.0, 2.0, 3.0) }).unwrap();
        let legacy: CsysMethod = serde_json::from_value(serde_json::json!({ "origin": origin })).unwrap();
        assert!(matches!(legacy, CsysMethod::ZAxisXAxisOrigin { .. }), "{legacy:?}");
    }

    /// The offset moves along the reference's axes and turns right-handed about them, a turned
    /// reference included.
    #[test]
    fn an_offset_csys_method_reads_rotate() {
        let v = serde_json::json!({
            "method": "offset_csys",
            "reference": "Base",
            "translate": ["0", "20 mm", "0"],
            "rotate": ["0", "0", "90 deg"],
        });
        let m: CsysMethod = serde_json::from_value(v).unwrap();
        let CsysMethod::OffsetCsys { offset, .. } = m else { panic!("expected offset csys") };
        assert_eq!(offset.rotate[2].as_str(), "90 deg");
    }

    #[test]
    fn an_offset_moves_then_turns_in_the_reference() {
        let world = (Vec3::ZERO, Vec3::X, Vec3::Y);
        let (o, x, y) = offset_frame(world, Vec3::new(0.0, 20.0, 0.0), Vec3::new(0.0, 0.0, 90.0)).unwrap();
        assert!(close(o, Vec3::new(0.0, 20.0, 0.0)) && close(x, Vec3::Y) && close(y, -Vec3::X), "{o:?} {x:?} {y:?}");
        let (_, x, y) = offset_frame(world, Vec3::ZERO, Vec3::new(90.0, 0.0, 0.0)).unwrap();
        assert!(close(x, Vec3::X) && close(y, Vec3::Z), "{x:?} {y:?}");
        // A reference at (5, 0, 0) with X along world Y: 10 along its X is 10 along world Y.
        let turned = (Vec3::new(5.0, 0.0, 0.0), Vec3::Y, -Vec3::X);
        let (o, x, y) = offset_frame(turned, Vec3::new(10.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 90.0)).unwrap();
        assert!(close(o, Vec3::new(5.0, 10.0, 0.0)) && close(x, -Vec3::X) && close(y, -Vec3::Y), "{o:?} {x:?} {y:?}");
    }
}
