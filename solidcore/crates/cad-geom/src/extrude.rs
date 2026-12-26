//! The extents of an extrusion along its direction, and what a straight extrusion's feedback
//! reads of it: its caps and the facing of a leaning wall.

use cad_values::Vec3;

use crate::vec_geom::Vec3Geom;

/// Positive and negative wing `(start, end)` intervals for a symmetric-offset extrude with
/// clearance `gap` on each side of the symmetry plane and `half` distance per wing.
#[must_use]
pub fn symmetric_offset_intervals(gap: f64, half: f64) -> [(f64, f64); 2] {
    let gap = gap.abs();
    [(gap, gap + half), (-gap - half, -gap)]
}

/// Whether an extrusion along `direction` runs along a face with unit normal `normal` rather than
/// leaving it.
#[must_use]
pub fn runs_along_face(direction: Vec3, normal: Vec3) -> bool {
    direction.dot(normal).abs() < 1e-8
}

/// The offsets of a straight extrusion's two caps from its profile, `shift` being how far it
/// moves: the cap behind, then the cap further along the profile's `normal`.
#[must_use]
pub fn cap_offsets(shift: Vec3, normal: Vec3) -> (Vec3, Vec3) {
    if shift.dot(normal) > 0.0 {
        (Vec3::ZERO, shift)
    } else {
        (shift, Vec3::ZERO)
    }
}

/// The normal of the wall the edge `a` to `b` sweeps when moved by `shift`; `None` when the edge
/// runs along `shift`.
#[must_use]
pub fn swept_wall_normal(a: Vec3, b: Vec3, shift: Vec3) -> Option<Vec3> {
    (b - a).cross(shift).normalized()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direction_in_the_face_runs_along_it() {
        assert!(runs_along_face(Vec3::X, Vec3::Z));
        assert!(!runs_along_face(Vec3::new(1.0, 0.0, 1.0), Vec3::Z));
    }

    #[test]
    fn the_caps_follow_the_normal() {
        let up = Vec3::new(0.0, 0.0, 3.0);
        assert_eq!(cap_offsets(up, Vec3::Z), (Vec3::ZERO, up));
        assert_eq!(cap_offsets(-up, Vec3::Z), (-up, Vec3::ZERO));
        assert_eq!(swept_wall_normal(Vec3::ZERO, Vec3::X, up), Some(-Vec3::Y));
    }
}
