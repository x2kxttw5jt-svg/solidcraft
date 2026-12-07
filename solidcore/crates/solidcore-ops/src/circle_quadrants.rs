//! A circle's quadrant points: where it crosses two square directions in its plane, at 0, 90,
//! 180 and 270 degrees, the points a pointer snaps to on a round edge or curve. The directions
//! come from the caller's axes (a work frame's X, then Y), the first that does not run along the
//! circle's axis taken into its plane, and the quarter turn after it. An arc keeps those it
//! sweeps through, its own ends left to the end snaps.

use crate::error::{Error, Result};
use crate::sweep::coord_ok;

/// Angles closer than this (radians) are one place: an arc ending on a quadrant leaves that
/// point to its end.
const SAME_ANGLE: f64 = 1e-9;

/// The quadrant points of the circle about `centre`, square to `normal`, of `radius`: at the
/// first of `axes` not along `normal` (taken into the circle's plane), then a quarter turn on,
/// right-handed about `normal`, round to 270 degrees. With `arc` (start, end and a point between
/// them, all on the circle), only the quadrants inside that arc, its ends excluded.
///
/// # Errors
/// [`Error::Argument`] for a number not finite or past the coordinate bound, a radius not
/// positive, a `normal` of no length, no axis but along `normal`, or an arc point on the axis.
pub fn circle_quadrants(
    centre: [f64; 3],
    normal: [f64; 3],
    radius: f64,
    axes: &[[f64; 3]],
    arc: Option<[[f64; 3]; 3]>,
) -> Result<Vec<[f64; 3]>> {
    let finite = coord_ok(&centre)
        && coord_ok(&normal)
        && coord_ok(&[radius])
        && axes.iter().all(|a| coord_ok(a));
    if !finite || radius <= 0.0 {
        return Err(Error::Argument);
    }
    let n = unit(normal).ok_or(Error::Argument)?;
    let u = axes
        .iter()
        .find_map(|a| unit(sub(*a, scale(n, dot(*a, n)))))
        .ok_or(Error::Argument)?;
    let v = cross(n, u);
    let dirs = [u, v, scale(u, -1.0), scale(v, -1.0)];
    let at = |d: [f64; 3]| add(centre, scale(d, radius));
    let Some(arc) = arc else {
        return Ok(dirs.into_iter().map(at).collect());
    };
    if !arc.iter().all(|p| coord_ok(p)) {
        return Err(Error::Argument);
    }
    // Each point's angle round the circle from the arc's start, anticlockwise about `normal`.
    let angle = |p: [f64; 3]| -> Option<f64> {
        let d = sub(p, centre);
        let (x, y) = (dot(d, u), dot(d, v));
        (x.hypot(y) > 0.0).then(|| y.atan2(x))
    };
    let [s, e, m] = [angle(arc[0]), angle(arc[1]), angle(arc[2])];
    let (Some(s), Some(e), Some(m)) = (s, e, m) else {
        return Err(Error::Argument);
    };
    let from_start = |a: f64| (a - s).rem_euclid(std::f64::consts::TAU);
    let (to_end, to_middle) = (from_start(e), from_start(m));
    // Anticlockwise when the middle comes before the end going that way round.
    let anticlockwise = to_middle < to_end;
    let inside = |a: f64| {
        let d = from_start(a);
        let near_end = (d - to_end).abs() <= SAME_ANGLE;
        let near_start = d <= SAME_ANGLE || std::f64::consts::TAU - d <= SAME_ANGLE;
        if near_end || near_start {
            return false;
        }
        if anticlockwise {
            d < to_end
        } else {
            d > to_end
        }
    };
    Ok(dirs
        .into_iter()
        .filter(|d| angle(add(centre, *d)).is_some_and(inside))
        .map(at)
        .collect())
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// `a` at unit length, or nothing for a vector too short to give a direction.
fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let len = dot(a, a).sqrt();
    (len > 1e-12 && len.is_finite()).then(|| scale(a, 1.0 / len))
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: [f64; 3] = [1.0, 0.0, 0.0];
    const Y: [f64; 3] = [0.0, 1.0, 0.0];
    const Z: [f64; 3] = [0.0, 0.0, 1.0];

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        sub(a, b).iter().all(|x| x.abs() < 1e-9)
    }

    fn has(points: &[[f64; 3]], p: [f64; 3]) -> bool {
        points.iter().any(|q| near(*q, p))
    }

    #[test]
    fn a_circle_in_xy_crosses_x_and_y() {
        let q = circle_quadrants([1.0, 2.0, 3.0], Z, 2.0, &[X, Y], None).unwrap_or_default();
        assert_eq!(q.len(), 4);
        for p in [
            [3.0, 2.0, 3.0],
            [1.0, 4.0, 3.0],
            [-1.0, 2.0, 3.0],
            [1.0, 0.0, 3.0],
        ] {
            assert!(has(&q, p), "{p:?} in {q:?}");
        }
    }

    #[test]
    fn a_circle_square_to_x_uses_the_next_axis() {
        // Normal along X: X gives no direction in the plane, so Y and then Z (a quarter turn on).
        let q = circle_quadrants([0.0; 3], X, 1.0, &[X, Y], None).unwrap_or_default();
        for p in [Y, Z, [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]] {
            assert!(has(&q, p), "{p:?} in {q:?}");
        }
    }

    #[test]
    fn a_tilted_circle_takes_x_into_its_plane() {
        let n = [0.0, 1.0, 1.0];
        let q = circle_quadrants([0.0; 3], n, 1.0, &[X, Y], None).unwrap_or_default();
        assert!(has(&q, X) && has(&q, [-1.0, 0.0, 0.0]), "{q:?}");
        let s = std::f64::consts::FRAC_1_SQRT_2;
        assert!(has(&q, [0.0, -s, s]) && has(&q, [0.0, s, -s]), "{q:?}");
    }

    #[test]
    fn an_arc_keeps_only_the_quadrants_it_sweeps() {
        let s = std::f64::consts::FRAC_1_SQRT_2;
        // From 45 to 135 degrees anticlockwise: only +Y.
        let short = [[s, s, 0.0], [-s, s, 0.0], Y];
        assert_eq!(
            circle_quadrants([0.0; 3], Z, 1.0, &[X, Y], Some(short)).unwrap_or_default(),
            vec![Y]
        );
        // The same ends the long way round, through -Y: +X, -X and -Y.
        let long = [[s, s, 0.0], [-s, s, 0.0], [0.0, -1.0, 0.0]];
        let q = circle_quadrants([0.0; 3], Z, 1.0, &[X, Y], Some(long)).unwrap_or_default();
        assert_eq!(q.len(), 3, "{q:?}");
        assert!(
            has(&q, X) && has(&q, [-1.0, 0.0, 0.0]) && has(&q, [0.0, -1.0, 0.0]),
            "{q:?}"
        );
    }

    #[test]
    fn an_arc_ending_on_a_quadrant_leaves_it_to_the_end() {
        // A half circle from +X to -X through +Y: only +Y, its ends being end snaps.
        let half = [X, [-1.0, 0.0, 0.0], Y];
        assert_eq!(
            circle_quadrants([0.0; 3], Z, 1.0, &[X, Y], Some(half)).unwrap_or_default(),
            vec![Y]
        );
    }

    #[test]
    fn hostile_input_is_refused() {
        let nan = f64::NAN;
        assert!(circle_quadrants([nan, 0.0, 0.0], Z, 1.0, &[X], None).is_err());
        assert!(circle_quadrants([0.0; 3], [0.0; 3], 1.0, &[X], None).is_err());
        assert!(circle_quadrants([0.0; 3], Z, 0.0, &[X], None).is_err());
        assert!(circle_quadrants([0.0; 3], Z, -1.0, &[X], None).is_err());
        assert!(circle_quadrants([0.0; 3], Z, 1.0, &[Z], None).is_err());
        assert!(circle_quadrants([0.0; 3], Z, 1.0, &[], None).is_err());
        assert!(circle_quadrants([0.0; 3], Z, 1.0, &[X], Some([[0.0; 3], X, Y])).is_err());
        assert!(circle_quadrants([0.0; 3], Z, f64::INFINITY, &[X], None).is_err());
    }
}
