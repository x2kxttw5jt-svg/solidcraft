//! Circular arcs in space: the point and tangent along one, and the arcs through two ends that a
//! radius or a tangent picks. Plain points and directions; the arc itself is its caller's.

use cad_values::Vec3;

use crate::det::{self, DetMath};
use crate::vec_geom::Vec3Geom;

/// Why [`through_for_radius`] or [`tangent`] builds no arc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArcRefused {
    /// The two ends coincide.
    SameEnds,
    /// The point the arc passes near is on the line through its ends.
    Collinear,
    /// The points set no plane.
    NoPlane,
    /// The radius can't reach between ends `half * 2` apart.
    TooSmall {
        /// Half the distance between the ends: the least radius.
        half: f64,
    },
    /// The point the arc passes near is at its centre.
    NearAtCentre,
    /// The point the arc passes near is on one of its ends.
    NearOnEnd,
    /// The leaving direction has no length.
    NoDirection,
    /// The end is at the start.
    EndAtStart,
    /// The end is straight ahead or behind.
    StraightAhead,
    /// The radius is one the caller does not take.
    Radius,
    /// The end is at the arc's centre.
    EndAtCentre,
    /// The arc would close on itself.
    Closes,
}

/// The point the fraction `t` (0 to 1) of `sweep` radians from `start`, counter-clockwise about
/// the unit `normal` round `center` (`end` itself at 1), and the unit tangent there; `None` for an
/// arc with no length.
#[must_use]
pub fn point_and_tangent(
    center: Vec3,
    normal: Vec3,
    start: Vec3,
    end: Vec3,
    sweep: f64,
    t: f64,
) -> Option<(Vec3, Vec3)> {
    let a = sweep * t;
    let u = start - center;
    let e = normal.cross(u);
    let p = if t == 1.0 {
        end
    } else {
        center + u * a.det_cos() + e * a.det_sin()
    };
    let d = (e * a.det_cos() - u * a.det_sin()).normalized()?;
    Some((p, d))
}

/// The point an arc of `radius` from `start` to `end` passes through, on the side of `hint`: of
/// the two circles of that radius through the ends in the plane of the three points, the one that
/// passes nearer `hint`, at the point of it in `hint`'s direction from the centre.
///
/// # Errors
/// [`ArcRefused`]: coinciding ends, a collinear `hint`, a radius too small to reach, or a `hint`
/// that leaves no point between the ends.
pub fn through_for_radius(
    start: Vec3,
    hint: Vec3,
    end: Vec3,
    radius: f64,
) -> Result<Vec3, ArcRefused> {
    let chord = end - start;
    let half = chord.len() * 0.5;
    if half.is_nan() || half <= 1e-9 {
        return Err(ArcRefused::SameEnds);
    }
    let n = chord.cross(hint - start);
    if n.len2() < 1e-18 * chord.len2() * (hint - start).len2().max(1e-18) {
        return Err(ArcRefused::Collinear);
    }
    let normal = n.normalized().ok_or(ArcRefused::NoPlane)?;
    if radius + 1e-9 < half {
        return Err(ArcRefused::TooSmall { half });
    }
    let mid = start + chord * 0.5;
    let rise = det::sqrt((radius * radius - half * half).max(0.0));
    let across = normal
        .cross(chord)
        .normalized()
        .ok_or(ArcRefused::NoPlane)?;
    let centres = [mid + across * rise, mid - across * rise];
    let off = |c: Vec3| (c.dist(hint) - radius).abs();
    let centre = if off(centres[0]) <= off(centres[1]) {
        centres[0]
    } else {
        centres[1]
    };
    let toward = hint - centre;
    let toward = toward - normal * toward.dot(normal);
    let dir = toward.normalized().ok_or(ArcRefused::NearAtCentre)?;
    let through = centre + dir * radius;
    if through.dist(start) < 1e-9 || through.dist(end) < 1e-9 {
        return Err(ArcRefused::NearOnEnd);
    }
    Ok(through)
}

/// The three points (start, through, end) of an arc that leaves `start` along `leaving` and bends
/// towards `end`, in the plane of the direction and `end`. With no `radius` the arc ends on
/// `end`. With one, the arc has that radius and `end` only says how far round it goes: it ends
/// where the circle is nearest `end`. `radius_ok` says which radii the caller takes.
///
/// # Errors
/// [`ArcRefused`]: no direction, `end` at `start` or straight along the tangent, a radius not
/// taken, `end` at the centre, or an arc that would close on itself.
pub fn tangent(
    start: Vec3,
    leaving: Vec3,
    end: Vec3,
    radius: Option<f64>,
    radius_ok: impl Fn(f64) -> bool,
) -> Result<[Vec3; 3], ArcRefused> {
    let dir = leaving.normalized().ok_or(ArcRefused::NoDirection)?;
    let to_end = end - start;
    if to_end.len().is_nan() || to_end.len() <= 1e-9 {
        return Err(ArcRefused::EndAtStart);
    }
    let side = to_end - dir * to_end.dot(dir);
    let Some(across) = side
        .normalized()
        .filter(|_| side.len() > 1e-9 * to_end.len().max(1.0))
    else {
        return Err(ArcRefused::StraightAhead);
    };
    let r = match radius {
        // The circle tangent to `dir` at `start` through `end`: its centre is along `across`.
        None => to_end.len2() / (2.0 * to_end.dot(across)),
        Some(r) => r,
    };
    if !radius_ok(r) {
        return Err(ArcRefused::Radius);
    }
    let centre = start + across * r;
    let normal = (start - centre)
        .cross(dir)
        .normalized()
        .ok_or(ArcRefused::NoPlane)?;
    let toward = end - centre;
    let toward = toward - normal * toward.dot(normal);
    let last = centre + toward.normalized().ok_or(ArcRefused::EndAtCentre)? * r;
    // The sweep from the start to the end, counter-clockwise about `normal` (the way `dir` runs).
    let (u, v) = (start - centre, last - centre);
    let mut sweep = u.cross(v).dot(normal).det_atan2(u.dot(v));
    if sweep <= 1e-9 {
        sweep += std::f64::consts::TAU;
    }
    if sweep >= std::f64::consts::TAU - 1e-9 {
        return Err(ArcRefused::Closes);
    }
    let half = sweep * 0.5;
    let w = normal.cross(u);
    let through = centre + u * half.det_cos() + w * half.det_sin();
    Ok([start, through, last])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quarter_arc_by_fraction_radius_and_tangent() {
        let (o, x, y) = (Vec3::ZERO, Vec3::X, Vec3::Y);
        let (p, d) = point_and_tangent(o, Vec3::Z, x, y, std::f64::consts::FRAC_PI_2, 0.5).unwrap();
        let h = std::f64::consts::FRAC_1_SQRT_2;
        assert!(p.dist(Vec3::new(h, h, 0.0)) < 1e-12 && d.dist(Vec3::new(-h, h, 0.0)) < 1e-12);
        let through = through_for_radius(x, Vec3::new(1.0, 1.0, 0.0), y, 1.0).unwrap();
        assert!(through.dist(Vec3::new(h, h, 0.0)) < 1e-12, "{through:?}");
        let [_, mid, end] = tangent(x, Vec3::Y, y, None, |_| true).unwrap();
        assert!(mid.dist(Vec3::new(h, h, 0.0)) < 1e-12 && end.dist(y) < 1e-12);
    }

    #[test]
    fn arcs_that_cannot_be_built_are_refused() {
        let (a, b) = (Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0));
        assert_eq!(
            through_for_radius(a, Vec3::Y, b, 1.0),
            Err(ArcRefused::TooSmall { half: 2.0 })
        );
        assert_eq!(
            through_for_radius(a, Vec3::X, b, 3.0),
            Err(ArcRefused::Collinear)
        );
        assert_eq!(
            tangent(a, Vec3::X, b, None, |_| true),
            Err(ArcRefused::StraightAhead)
        );
        assert_eq!(
            tangent(a, Vec3::Y, b, None, |_| false),
            Err(ArcRefused::Radius)
        );
    }
}
