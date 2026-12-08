//! Whether a sweep direction runs along what it would sweep: tangent to a flat face of the
//! region, or along one of its straight edges. A region swept that way has no thickness.

use crate::geom::vector3d::Vec3;

/// How far a direction may lean onto a flat face before it counts as tangent to it: a sine
/// within a thousandth.
const LEAN: f64 = 1e-3;

/// Shorter than this is no direction.
const MIN_LENGTH: f64 = 1e-12;

/// Whether `direction` runs along the region: square to the normal of one of `planes` (each its
/// two axes, `u` and `v`) within [`LEAN`], or within [`LEAN`] of one of `lines` (each its start
/// and end). A `direction` of no length runs along everything. A flat face that `direction`
/// leaves still has its edges checked.
#[must_use]
pub fn runs_along(
    direction: [f64; 3],
    planes: &[([f64; 3], [f64; 3])],
    lines: &[([f64; 3], [f64; 3])],
) -> bool {
    let dir = Vec3::from(direction);
    if dir.direction_cosine(dir, MIN_LENGTH).is_none() {
        return true;
    }
    let tangent_to = |&(u, v): &([f64; 3], [f64; 3])| {
        Vec3::from(u)
            .cross(Vec3::from(v))
            .direction_cosine(dir, MIN_LENGTH)
            .is_some_and(|c| c.abs() <= LEAN)
    };
    let along = |&(a, b): &([f64; 3], [f64; 3])| {
        (Vec3::from(b) - Vec3::from(a))
            .direction_cosine(dir, MIN_LENGTH)
            .is_some_and(|c| c.abs() > 1.0 - LEAN)
    };
    planes.iter().any(tangent_to) || lines.iter().any(along)
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: [f64; 3] = [1.0, 0.0, 0.0];
    const Y: [f64; 3] = [0.0, 1.0, 0.0];
    const Z: [f64; 3] = [0.0, 0.0, 1.0];

    #[test]
    fn a_direction_across_the_faces_and_edges_does_not_run_along() {
        assert!(!runs_along(Z, &[(X, Y)], &[([0.0; 3], X)]));
        assert!(!runs_along(
            [0.3, 0.2, 1.0],
            &[(X, Y)],
            &[([0.0; 3], X), ([0.0; 3], Y)]
        ));
    }

    #[test]
    fn a_direction_on_a_flat_face_or_along_an_edge_runs_along() {
        assert!(runs_along(X, &[(X, Y)], &[]));
        assert!(runs_along([1.0, 1.0, 0.0], &[(X, Y)], &[]));
        assert!(runs_along(
            [0.0, 0.0, -2.0],
            &[],
            &[([1.0, 1.0, 0.0], [1.0, 1.0, 5.0])]
        ));
    }

    #[test]
    fn no_direction_runs_along_everything() {
        assert!(runs_along([0.0; 3], &[], &[]));
    }
}
