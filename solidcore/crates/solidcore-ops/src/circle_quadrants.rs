//! [`solidcore::curve::circle_quadrants`] on checked plain numbers: a circle's quadrant points,
//! the points a pointer snaps to on a round edge or curve.

use crate::error::{Error, Result};
use crate::sweep::coord_ok;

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
        && axes.iter().all(|a| coord_ok(a))
        && arc.is_none_or(|arc| arc.iter().all(|p| coord_ok(p)));
    if !finite || radius <= 0.0 {
        return Err(Error::Argument);
    }
    solidcore::curve::circle_quadrants::circle_quadrants(centre, normal, radius, axes, arc)
        .ok_or(Error::Argument)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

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
