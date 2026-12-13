//! Helix model curves: size solving, axis frames and exact evaluation (no display mesh).

use std::collections::BTreeMap;

use cad_geom::det::DetMath;
use crate::expr::Value;
use std::f64::consts::TAU;

use crate::walk::Vec3;

use crate::Expr;
use crate::construct::{self, Ctx, GeoRef};
use crate::document::AxisRef;
use crate::eval::{construction_axis_in, point, val};
use crate::expr::Kind;
use crate::{DocError, Result};

/// Default STEP B-spline fit tolerance for helix export (mm).
pub const DEFAULT_HELIX_STEP_FIT_MM: f64 = 0.001;

const SAMPLES_PER_TURN: usize = 48;
const MIN_SAMPLES: usize = 64;

/// Exactly two of pitch, turns and height must be set; the third is derived.
pub fn solve_helix_size(pitch: Option<f64>, turns: Option<f64>, height: Option<f64>) -> Result<(f64, f64, f64)> {
    let count = [pitch, turns, height].iter().filter(|v| v.is_some()).count();
    if count != 2 {
        return Err(DocError::Invalid("a helix needs exactly two of pitch, turns and height; the third is calculated".into()));
    }
    match (pitch, turns, height) {
        (Some(p), Some(n), None) => {
            if !(p.is_finite() && p > 0.0 && n.is_finite() && n > 0.0) {
                return Err(DocError::Invalid("pitch and turns must be finite and positive".into()));
            }
            Ok((p, n, p * n))
        }
        (Some(p), None, Some(h)) => {
            if !(p.is_finite() && p > 0.0 && h.is_finite() && h > 0.0) {
                return Err(DocError::Invalid("pitch and height must be finite and positive".into()));
            }
            Ok((p, h / p, h))
        }
        (None, Some(n), Some(h)) => {
            if !(n.is_finite() && n > 0.0 && h.is_finite() && h > 0.0) {
                return Err(DocError::Invalid("turns and height must be finite and positive".into()));
            }
            Ok((h / n, n, h))
        }
        _ => Err(DocError::Invalid("a helix needs exactly two of pitch, turns and height".into())),
    }
}

/// Resolved helix geometry in its feature's component frame.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HelixGeometry {
    /// A point on the axis where axial parameter `t = 0`.
    pub axis_origin: Vec3,
    /// Unit axis direction (the helix climbs along this as `t` increases).
    pub axis: Vec3,
    /// Unit vector from the axis to the helix at `t = 0` (after `start_angle`).
    pub x_ref: Vec3,
    pub radius: f64,
    pub pitch: f64,
    pub turns: f64,
    pub height: f64,
    /// When true, rotation is left-handed about `axis` (the Coil `clockwise` flag).
    pub clockwise: bool,
}

impl HelixGeometry {
    /// Analytic helix point; `t` from 0 to 1 along the axis.
    pub fn point_at(&self, t: f64) -> Vec3 {
        let t = t.clamp(0.0, 1.0);
        let h = t * self.height;
        let wind = if self.clockwise { -1.0 } else { 1.0 };
        let theta = wind * TAU * self.turns * t;
        let cross = |a: Vec3, b: Vec3| Vec3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
        let y_ref = cross(self.axis, self.x_ref);
        Vec3::new(
            self.axis_origin.x + self.x_ref.x * (self.radius * theta.det_cos()) + y_ref.x * (self.radius * theta.det_sin()) + self.axis.x * h,
            self.axis_origin.y + self.x_ref.y * (self.radius * theta.det_cos()) + y_ref.y * (self.radius * theta.det_sin()) + self.axis.y * h,
            self.axis_origin.z + self.x_ref.z * (self.radius * theta.det_cos()) + y_ref.z * (self.radius * theta.det_sin()) + self.axis.z * h,
        )
    }

    pub fn sample_count(&self) -> usize {
        sample_count(self.turns)
    }

    pub fn samples(&self) -> Vec<Vec3> {
        let n = self.sample_count();
        (0..=n).map(|i| self.point_at(i as f64 / n as f64)).collect()
    }

    /// Right-handed winding for solidcore's helix fitter (Coil convention).
    pub fn right_handed(&self) -> bool {
        !self.clockwise
    }
}

/// The most samples of one helix: `SAMPLES_PER_TURN` for each of the kernel's most turns, so a
/// long helix is never drawn with fewer per turn than a short one.
const MAX_SAMPLES: usize = SAMPLES_PER_TURN * (solidcraft_kernel::MAX_HELIX_TURNS as usize + 1);

fn sample_count(turns: f64) -> usize {
    let t = turns.max(0.0);
    (MIN_SAMPLES.max((t * SAMPLES_PER_TURN as f64).ceil() as usize)).min(MAX_SAMPLES)
}

/// Reads pitch / turns / height expressions; exactly two must be present.
pub fn read_size(vals: &BTreeMap<String, Value>, pitch: &Option<Expr>, turns: &Option<Expr>, height: &Option<Expr>) -> Result<(f64, f64, f64)> {
    let p = pitch.as_ref().map(|e| val(vals, e.as_str(), Kind::Length)).transpose()?;
    let n = turns.as_ref().map(|e| val(vals, e.as_str(), Kind::Unitless)).transpose()?;
    let h = height.as_ref().map(|e| val(vals, e.as_str(), Kind::Length)).transpose()?;
    solve_helix_size(p, n, h)
}

/// Resolves the axis line (origin on axis, unit direction) for a helix.
pub(crate) fn resolve_axis(ctx: &Ctx, base: &GeoRef, axis_ref: &Option<AxisRef>, axis_point: &Option<GeoRef>) -> Result<(Vec3, Vec3)> {
    let base_p = construct::point(ctx, base)?;
    if let Some(aref) = axis_ref {
        return resolve_axis_ref(ctx, aref, base_p);
    }
    let toward = match axis_point {
        Some(g) => construct::point(ctx, g)?,
        None => return Err(DocError::Invalid("a helix needs axis_ref or axis_point".into())),
    };
    let d = Vec3::new(toward.x - base_p.x, toward.y - base_p.y, toward.z - base_p.z);
    let l = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
    let axis = if l > 1e-12 {
        Vec3::new(d.x / l, d.y / l, d.z / l)
    } else {
        return Err(DocError::Invalid("axis_point must differ from base".into()));
    };
    Ok((base_p, axis))
}

fn resolve_axis_ref(ctx: &Ctx, aref: &AxisRef, base_hint: Vec3) -> Result<(Vec3, Vec3)> {
    let (origin, direction) = match aref {
        AxisRef::Construction { feature } => construction_axis_in(Some(ctx.doc), ctx.st, *feature, ctx.component)?,
        AxisRef::Model { geo } => construct::coil_model_axis(ctx.st, geo)?,
        AxisRef::World { axis } => {
            let d = match axis.to_ascii_uppercase().as_str() {
                "X" => Vec3::new(1.0, 0.0, 0.0),
                "Y" => Vec3::new(0.0, 1.0, 0.0),
                "Z" => Vec3::new(0.0, 0.0, 1.0),
                _ => return Err(DocError::Unknown(format!("axis `{axis}`"))),
            };
            (Vec3::new(0.0, 0.0, 0.0), d)
        }
        AxisRef::Line { origin, dir } => (point(ctx.vals, origin)?, dir.0),
        AxisRef::SketchLine { .. } | AxisRef::SketchAxis { .. } => {
            return Err(DocError::Invalid(
                "sketch-axis helix references need the sketch owner on the feature (set axis_ref.sketch in the saved design)".into(),
            ));
        }
    };
    let l = (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z).sqrt();
    let direction = if l > 1e-12 {
        Vec3::new(direction.x / l, direction.y / l, direction.z / l)
    } else {
        return Err(DocError::Invalid("the helix axis direction is zero".into()));
    };
    let origin = if origin.is_finite() { origin } else { base_hint };
    Ok((origin, direction))
}

/// Builds [`HelixGeometry`] from stored inputs.
pub(crate) fn build(
    ctx: &Ctx,
    base: &GeoRef,
    axis_ref: &Option<AxisRef>,
    axis_point: &Option<GeoRef>,
    radius: &Expr,
    pitch: &Option<Expr>,
    turns: &Option<Expr>,
    height: &Option<Expr>,
    clockwise: bool,
    start_angle: &Option<Expr>,
) -> Result<HelixGeometry> {
    let (mut axis_origin, axis) = resolve_axis(ctx, base, axis_ref, axis_point)?;
    let base_p = construct::point(ctx, base)?;
    let radius = val(ctx.vals, radius.as_str(), Kind::Length)?;
    if !(radius.is_finite() && radius > 0.0) {
        return Err(DocError::Invalid("radius must be finite and positive".into()));
    }
    let (pitch, turns, height) = read_size(ctx.vals, pitch, turns, height)?;
    if turns > solidcraft_kernel::MAX_HELIX_TURNS {
        return Err(DocError::Invalid(format!("turns must be at most {} (the kernel limit for a helix)", solidcraft_kernel::MAX_HELIX_TURNS)));
    }
    let a0 = match start_angle {
        Some(e) => val(ctx.vals, e.as_str(), Kind::Angle)?,
        None => 0.0,
    };
    let x_axis = Vec3::new(1.0, 0.0, 0.0);
    let cross = |a: Vec3, b: Vec3| Vec3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
    let dot = |a: Vec3, b: Vec3| a.x * b.x + a.y * b.y + a.z * b.z;
    let len = |v: Vec3| (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
    let scale = |v: Vec3, s: f64| Vec3::new(v.x * s, v.y * s, v.z * s);
    let add = |a: Vec3, b: Vec3| Vec3::new(a.x + b.x, a.y + b.y, a.z + b.z);
    let sub = |a: Vec3, b: Vec3| Vec3::new(a.x - b.x, a.y - b.y, a.z - b.z);
    let normalized = |v: Vec3| {
        let l = len(v);
        if l <= 1e-12 { None } else { Some(scale(v, 1.0 / l)) }
    };
    let x0 = if len(cross(axis, x_axis)) > 1e-6 {
        normalized(sub(x_axis, scale(axis, dot(axis, x_axis) / dot(axis, axis))))
    } else {
        normalized(if axis.x.abs() < 0.9 { cross(axis, x_axis) } else { cross(axis, Vec3::new(0.0, 1.0, 0.0)) })
    };
    let x0 = x0.ok_or_else(|| DocError::Invalid("helix axis".into()))?;
    let x_ref = add(scale(x0, a0.det_cos()), scale(cross(axis, x0), a0.det_sin()));
    let x_ref = normalized(x_ref).ok_or_else(|| DocError::Invalid("start angle".into()))?;
    let along = Vec3::new(base_p.x - axis_origin.x, base_p.y - axis_origin.y, base_p.z - axis_origin.z);
    let dot = along.x * axis.x + along.y * axis.y + along.z * axis.z;
    axis_origin = Vec3::new(axis_origin.x + axis.x * dot, axis_origin.y + axis.y * dot, axis_origin.z + axis.z * dot);
    if height <= 1e-9 {
        return Err(DocError::Invalid("the helix has no height".into()));
    }
    Ok(HelixGeometry { axis_origin, axis, x_ref, radius, pitch, turns, height, clockwise })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solve_size_from_pitch_and_turns() {
        let (p, n, h) = solve_helix_size(Some(5.0), Some(2.0), None).unwrap();
        assert!((p - 5.0).abs() < 1e-12 && (n - 2.0).abs() < 1e-12 && (h - 10.0).abs() < 1e-12);
    }

    #[test]
    fn solve_size_from_height_and_turns() {
        let (p, n, h) = solve_helix_size(None, Some(4.0), Some(20.0)).unwrap();
        assert!((p - 5.0).abs() < 1e-12 && (n - 4.0).abs() < 1e-12 && (h - 20.0).abs() < 1e-12);
    }

    #[test]
    fn handedness_changes_start_tangent() {
        let mk = |cw: bool| HelixGeometry {
            axis_origin: Vec3::new(0.0, 0.0, 0.0),
            axis: Vec3::new(0.0, 0.0, 1.0),
            x_ref: Vec3::new(1.0, 0.0, 0.0),
            radius: 10.0,
            pitch: 5.0,
            turns: 1.0,
            height: 5.0,
            clockwise: cw,
        };
        let p0 = mk(false).point_at(1.0 / 48.0);
        let p1 = mk(true).point_at(1.0 / 48.0);
        assert!((p0.y - -p1.y).abs() < 1e-6);
    }

    #[test]
    fn helix_endpoints_match_radius_and_height() {
        let g = HelixGeometry {
            axis_origin: Vec3::new(0.0, 0.0, 0.0),
            axis: Vec3::new(0.0, 0.0, 1.0),
            x_ref: Vec3::new(1.0, 0.0, 0.0),
            radius: 8.0,
            pitch: 4.0,
            turns: 2.5,
            height: 10.0,
            clockwise: false,
        };
        let start = g.point_at(0.0);
        assert!((start.x - 8.0).abs() < 1e-9 && start.z.abs() < 1e-9);
        let end = g.point_at(1.0);
        assert!((end.z - 10.0).abs() < 1e-9);
        let r = (end.x * end.x + end.y * end.y).sqrt();
        assert!((r - 8.0).abs() < 1e-6);
    }
}
