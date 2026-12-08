//! A model curve: a line, a fit spline or a circular arc that belongs to the timeline, not to a
//! sketch. Sweep and loft read it as a path, a guide rail or a centerline. Its points are
//! construction references, resolved again on each evaluation, in the feature's component frame.

use solidcraft_geom::prelude::*;

use crate::walk::Vec3;
use solidcraft_kernel::{self as kernel, PathPiece};

use crate::construct::{Ctx, GeoRef};
use crate::curve_helix::HelixGeometry;
use crate::document::AxisRef;
use crate::{DocError, Document, Expr, Result};

/// The most fit points a model spline takes, and the most model curves one path or rail joins.
pub const MAX_CURVE_POINTS: usize = 64;
pub const MAX_CURVES_IN_PATH: usize = 32;

/// How a model curve is defined. Points are construction references, so a line between two
/// vertices follows them.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, solidcraft_derive::Walk)]
#[serde(tag = "curve", rename_all = "snake_case")]
pub enum ModelCurveDef {
    /// A straight line from `start` to `end`.
    Line { start: GeoRef, end: GeoRef },
    /// A centripetal Catmull–Rom spline through `points` (three or more), the same curve a 3D
    /// sketch fit spline is.
    Spline { points: Vec<GeoRef> },
    /// The circular arc from `start` through `through` to `end`.
    Arc { start: GeoRef, through: GeoRef, end: GeoRef },
    /// A helix about an axis: `radius`, and exactly two of `pitch`, `turns` and `height`.
    /// `axis_ref` or `axis_point` sets the axis (as for a Coil); `base` is a point on the axis
    /// where the helix starts axially. `clockwise` is left-handed winding; `start_angle` is
    /// measured like a Coil's. Future taper / variable pitch ([#4735] upstream) will add fields here.
    Helix {
        base: GeoRef,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        axis_ref: Option<AxisRef>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        axis_point: Option<GeoRef>,
        #[walk(length = "Radius")]
        radius: Expr,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[walk(length = "Pitch")]
        pitch: Option<Expr>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[walk(unitless = "Turns")]
        turns: Option<Expr>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[walk(length = "Height")]
        height: Option<Expr>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        clockwise: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[walk(angle = "Start angle")]
        start_angle: Option<Expr>,
    },
    /// Where each of the entities meets each of the tools: faces, bodies and planes meet in curves,
    /// a curve or edge meets a face, body or plane in points. The curves are joined end to end
    /// where they meet unless `separate`.
    Intersection {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        entities: Vec<GeoRef>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        entity_bodies: Vec<crate::BodyName>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tools: Vec<GeoRef>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tool_bodies: Vec<crate::BodyName>,
        /// Standalone curves among the entities, by their features' ids.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        entity_curves: Vec<u64>,
        /// Standalone curves among the tools, by their features' ids.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tool_curves: Vec<u64>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        separate: bool,
    },
}

impl ModelCurveDef {
    /// The references the curve is built from, in order along it.
    pub fn refs(&self) -> Vec<&GeoRef> {
        match self {
            ModelCurveDef::Line { start, end } => vec![start, end],
            ModelCurveDef::Spline { points } => points.iter().collect(),
            ModelCurveDef::Arc { start, through, end } => vec![start, through, end],
            ModelCurveDef::Helix { base, axis_ref, axis_point, .. } => {
                let mut v = vec![base];
                // An axis on a model edge or face is a reference too, for naming and repair.
                if let Some(crate::AxisRef::Model { geo }) = axis_ref {
                    v.push(geo);
                }
                if let Some(p) = axis_point {
                    v.push(p);
                }
                v
            }
            ModelCurveDef::Intersection { entities, tools, .. } => entities.iter().chain(tools).collect(),
        }
    }

    pub fn refs_mut(&mut self) -> Vec<&mut GeoRef> {
        match self {
            ModelCurveDef::Line { start, end } => vec![start, end],
            ModelCurveDef::Spline { points } => points.iter_mut().collect(),
            ModelCurveDef::Arc { start, through, end } => vec![start, through, end],
            ModelCurveDef::Helix { base, axis_ref, axis_point, .. } => {
                let mut v = vec![base];
                if let Some(crate::AxisRef::Model { geo }) = axis_ref {
                    v.push(geo);
                }
                if let Some(p) = axis_point {
                    v.push(p);
                }
                v
            }
            ModelCurveDef::Intersection { entities, tools, .. } => entities.iter_mut().chain(tools.iter_mut()).collect(),
        }
    }

    /// The curve in `ctx`'s frame: each reference as the point it is now.
    pub(crate) fn resolve(&self, ctx: &Ctx) -> Result<CurveShape> {
        let at = |g: &GeoRef| crate::construct::point(ctx, g);
        match self {
            ModelCurveDef::Line { start, end } => {
                let (a, b) = (at(start)?, at(end)?);
                if !(a.is_finite() && b.is_finite()) || a.dist(b) <= 1e-9 {
                    return Err(DocError::Invalid("a line needs two different finite points".into()));
                }
                Ok(CurveShape::Line { a, b })
            }
            ModelCurveDef::Spline { points } => {
                if !(3..=MAX_CURVE_POINTS).contains(&points.len()) {
                    return Err(DocError::Invalid(format!("a spline needs 3…{MAX_CURVE_POINTS} points")));
                }
                let fit = points.iter().map(at).collect::<Result<Vec<_>>>()?;
                if !fit.iter().all(|p| p.is_finite()) {
                    return Err(DocError::Invalid("a spline's points must be finite".into()));
                }
                let length: f64 = fit.windows(2).map(|w| w[0].dist(w[1])).sum();
                if !(length > 1e-9) {
                    return Err(DocError::Invalid("a spline needs some length".into()));
                }
                Ok(CurveShape::Spline { fit })
            }
            ModelCurveDef::Arc { start, through, end } => {
                let (a, b, c) = (at(start)?, at(through)?, at(end)?);
                if ![a, b, c].iter().all(|p| p.is_finite()) || a.dist(b) <= 1e-9 || b.dist(c) <= 1e-9 || c.dist(a) <= 1e-9 {
                    return Err(DocError::Invalid("an arc needs three different finite points".into()));
                }
                Ok(CurveShape::Arc { a, b, c })
            }
            ModelCurveDef::Helix { base, axis_ref, axis_point, radius, pitch, turns, height, clockwise, start_angle } => {
                let geom = crate::curve_helix::build(ctx, base, axis_ref, axis_point, radius, pitch, turns, height, *clockwise, start_angle)?;
                Ok(CurveShape::Helix { geom })
            }
            ModelCurveDef::Intersection { .. } => Err(DocError::Invalid("an intersection makes curves and points, not one curve".into())),
        }
    }
}

/// A model curve as evaluated, in its feature's component frame.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CurveShape {
    Line {
        a: Vec3,
        b: Vec3,
    },
    /// Fit points of the centripetal Catmull–Rom spline.
    Spline {
        fit: Vec<Vec3>,
    },
    /// Start, a point on the arc, and the end.
    Arc {
        a: Vec3,
        b: Vec3,
        c: Vec3,
    },
    /// An analytic helix (exact evaluation; STEP export fits a B-spline separately).
    Helix {
        geom: HelixGeometry,
    },
    /// Exact record curves in order along the curve, each on its interval (an intersection curve).
    Exact {
        pieces: Vec<solidcraft_sketch::WireCurve>,
    },
}

impl CurveShape {
    /// The shape in `to`'s frame. `from` is the frame the points are stored in.
    pub fn in_frame(&self, doc: &Document, from: u64, to: u64) -> Result<CurveShape> {
        if from == to {
            return Ok(self.clone());
        }
        self.mapped(|q| point_in_frame(doc, from, to, q))
    }

    /// The shape with each of its points carried by `p` (a rigid placement): a helix's axis and
    /// start direction carried as the points their tips are.
    pub fn mapped(&self, p: impl Fn(Vec3) -> Result<Vec3>) -> Result<CurveShape> {
        Ok(match self {
            CurveShape::Line { a, b } => CurveShape::Line { a: p(*a)?, b: p(*b)? },
            CurveShape::Spline { fit } => CurveShape::Spline { fit: fit.iter().copied().map(&p).collect::<Result<_>>()? },
            CurveShape::Arc { a, b, c } => CurveShape::Arc { a: p(*a)?, b: p(*b)?, c: p(*c)? },
            CurveShape::Helix { geom } => {
                let axis_origin = p(geom.axis_origin)?;
                let direction = |v: Vec3, what: &str| {
                    crate::unit_direction(p(geom.axis_origin + v)? - axis_origin)
                        .ok_or_else(|| DocError::Invalid(format!("the helix {what} has no length")))
                };
                CurveShape::Helix {
                    geom: HelixGeometry {
                        axis_origin,
                        axis: direction(geom.axis, "axis")?,
                        x_ref: direction(geom.x_ref, "start direction")?,
                        ..geom.clone()
                    },
                }
            }
            CurveShape::Exact { pieces } => {
                // A rigid motion is where it takes the origin and the three unit axes.
                let o = p(Vec3::ZERO)?;
                let [ex, ey, ez] = [Vec3::X, Vec3::Y, Vec3::Z].map(|v| p(v).map(|q| q - o));
                let (ex, ey, ez) = (ex?, ey?, ez?);
                let vector = |v: Vec3| ex * v.x + ey * v.y + ez * v.z;
                let point = |q: Vec3| o + vector(q);
                let pieces = pieces
                    .iter()
                    .map(|w| w.mapped(&point, &vector))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| DocError::Invalid("not supported yet: moving a curve that runs along two surfaces' meeting".into()))?;
                CurveShape::Exact { pieces }
            }
        })
    }

    /// The curve as one centerline path piece: a line or an exact arc. A loft's centerline
    /// takes lines and arcs, not splines ([`kernel::loft_along_centerline`]), so a spline is
    /// refused here.
    pub fn to_centerline_piece(&self) -> Result<PathPiece> {
        match self {
            CurveShape::Line { a, b } => Ok(PathPiece::Segs(vec![kernel::PathSeg::Line { a: *a, b: *b }])),
            CurveShape::Arc { a, b, c } => {
                let arc = solidcraft_sketch::arc_from_3_points(*a, *b, *c)
                    .ok_or_else(|| DocError::Invalid("the three points of an arc must differ and not be collinear".into()))?;
                Ok(PathPiece::Segs(vec![kernel::PathSeg::Arc {
                    a: arc.start,
                    center: arc.center,
                    axis: arc.normal,
                    angle: solidcraft_sketch::arc_sweep(&arc),
                }]))
            }
            CurveShape::Exact { pieces } => {
                let segs = exact_segs(pieces)?;
                if segs.iter().all(|s| matches!(s, kernel::PathSeg::Line { .. } | kernel::PathSeg::Arc { .. })) {
                    Ok(PathPiece::Segs(segs))
                } else {
                    Err(DocError::Invalid("not supported yet: a curved intersection in a loft's centerline (it takes lines and arcs)".into()))
                }
            }
            CurveShape::Spline { .. } | CurveShape::Helix { .. } => {
                Err(DocError::Invalid("not supported yet: a helix or spline in a loft's centerline (it takes lines and arcs)".into()))
            }
        }
    }

    /// The curve as exact record curves, each on its interval, in order along it: what an
    /// intersection crosses with faces and planes. A helix has no exact record curve yet.
    pub(crate) fn exact_pieces(&self) -> Result<Vec<solidcraft_sketch::WireCurve>> {
        use kernel::api::record::brep::Curve;
        let wire = |(curve, interval): (Curve, [f64; 2])| solidcraft_sketch::WireCurve { curve, interval };
        let line = |a: Vec3, b: Vec3| vec![wire((Curve::Line { start: a.into(), end: b.into() }, [0.0, 1.0]))];
        match self {
            CurveShape::Line { a, b } => Ok(line(*a, *b)),
            CurveShape::Arc { a, b, c } => {
                let xyz = |p: Vec3| [p.x, p.y, p.z];
                let curve = kernel::curves::arc_through([xyz(*a), xyz(*b), xyz(*c)]).map_err(|e| DocError::Invalid(format!("the arc: {e}")))?;
                Ok(vec![wire((curve, [0.0, 1.0]))])
            }
            CurveShape::Spline { fit } => match fit.as_slice() {
                [a, b] => Ok(line(*a, *b)),
                _ => {
                    let spans = PathPiece::Spline { fit: fit.clone(), reversed: false }
                        .spans()?
                        .ok_or_else(|| DocError::Invalid("the spline has no length".into()))?;
                    Ok(kernel::datum::record_curves(&spans)?.into_iter().map(wire).collect())
                }
            },
            CurveShape::Helix { .. } => Err(DocError::Invalid("not supported yet: a helix in an intersection".into())),
            CurveShape::Exact { pieces } => Ok(pieces.clone()),
        }
    }

    /// The curve as one sweep path piece. A line is straight, a spline is the kernel's fit
    /// spline, and an arc is the circle through its three points from the start to the end.
    pub fn to_piece(&self) -> Result<PathPiece> {
        match self {
            CurveShape::Line { a, b } => Ok(PathPiece::Polyline(vec![*a, *b])),
            CurveShape::Spline { fit } => Ok(PathPiece::Spline { fit: fit.clone(), reversed: false }),
            CurveShape::Arc { a, b, c } => {
                let xyz = |p: Vec3| [p.x, p.y, p.z];
                let curve = kernel::curves::arc_through([xyz(*a), xyz(*b), xyz(*c)]).map_err(|e| DocError::Invalid(format!("the arc: {e}")))?;
                // The arc is the rational quadratic on [0, 1], from the start at 0 to the end at 1.
                Ok(PathPiece::Segs(kernel::curve_path(&curve, [0.0, 1.0])?))
            }
            CurveShape::Helix { geom } => Ok(PathPiece::Polyline(geom.samples())),
            CurveShape::Exact { pieces } => Ok(PathPiece::Segs(exact_segs(pieces)?)),
        }
    }
}

/// Exact pieces as path segments. A piece along two surfaces' meeting has no exact record curve,
/// so it is the fitted curve the record keeps with it, within the meeting's tolerance.
fn exact_segs(pieces: &[solidcraft_sketch::WireCurve]) -> Result<Vec<kernel::PathSeg>> {
    use kernel::api::record::brep::Curve;
    let mut segs = Vec::new();
    for w in pieces {
        let curve = match &w.curve {
            Curve::SurfaceIntersection { leader, .. } => leader.as_ref(),
            c => c,
        };
        segs.extend(kernel::curve_path(curve, w.interval)?);
    }
    if segs.is_empty() {
        return Err(DocError::Invalid("the curve has no pieces".into()));
    }
    Ok(segs)
}

/// One model curve in the evaluated model, in its feature's component frame.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SolvedModelCurve {
    pub feature: u64,
    pub component: u64,
    pub name: String,
    pub shape: CurveShape,
    /// A polyline of the curve, for drawing and picking, in the same frame as `shape`.
    pub samples: Vec<Vec3>,
    /// Per-curve colour override; `None` uses the default model-curve colour at draw time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_style: Option<solidcraft_sketch::CurveLineStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_weight: Option<solidcraft_sketch::CurveStrokeWeight>,
}

/// `p`, stored in `from`'s frame, as `to`'s frame has it.
pub fn point_in_frame(doc: &Document, from: u64, to: u64, p: Vec3) -> Result<Vec3> {
    if from == to {
        return Ok(p);
    }
    let world = crate::apply_point(&doc.component_transform(from), p);
    let inverse = crate::mat_inverse(&doc.component_transform(to)).ok_or_else(|| DocError::Invalid("the curve's frame is not invertible".into()))?;
    Ok(crate::apply_point(&inverse, world))
}
