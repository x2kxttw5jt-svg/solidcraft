//! A circle's quadrant points: where it crosses two square directions in its plane, at 0, 90,
//! 180 and 270 degrees, the points a pointer snaps to on a round edge or curve. The directions
//! come from the caller's axes (a work frame's X, then Y), the first that does not run along the
//! circle's axis taken into its plane, and the quarter turn after it. An arc keeps those it
//! sweeps through, its own ends left to the end snaps.

use crate::math::det;

/// Angles closer than this (radians) are one place: an arc ending on a quadrant leaves that
/// point to its end.
const SAME_ANGLE: f64 = 1e-9;

/// The quadrant points of the circle about `centre`, square to `normal`, of `radius`: at the
/// first of `axes` not along `normal` (taken into the circle's plane), then a quarter turn on,
/// right-handed about `normal`, round to 270 degrees. With `arc` (start, end and a point between
/// them, all on the circle), only the quadrants inside that arc, its ends excluded.
/// Nothing for a `normal` of no length, no axis but along `normal`, or an arc point on the
/// axis. The caller checks the numbers are finite and the radius positive.
#[must_use]
pub fn circle_quadrants(
    centre: [f64; 3],
    normal: [f64; 3],
    radius: f64,
    axes: &[[f64; 3]],
    arc: Option<[[f64; 3]; 3]>,
) -> Option<Vec<[f64; 3]>> {
    let n = unit(normal)?;
    let u = axes
        .iter()
        .find_map(|a| unit(sub(*a, scale(n, dot(*a, n)))))?;
    let v = cross(n, u);
    let dirs = [u, v, scale(u, -1.0), scale(v, -1.0)];
    let at = |d: [f64; 3]| add(centre, scale(d, radius));
    let Some(arc) = arc else {
        return Some(dirs.into_iter().map(at).collect());
    };
    // Each point's angle round the circle from the arc's start, anticlockwise about `normal`.
    let angle = |p: [f64; 3]| -> Option<f64> {
        let d = sub(p, centre);
        let (x, y) = (dot(d, u), dot(d, v));
        (det::hypot(x, y) > 0.0).then(|| det::atan2(y, x))
    };
    let [s, e, m] = [angle(arc[0]), angle(arc[1]), angle(arc[2])];
    let (s, e, m) = (s?, e?, m?);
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
    Some(
        dirs.into_iter()
            .filter(|d| angle(add(centre, *d)).is_some_and(inside))
            .map(at)
            .collect(),
    )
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
    let len = det::sqrt(dot(a, a));
    (len > 1e-12 && len.is_finite()).then(|| scale(a, 1.0 / len))
}
