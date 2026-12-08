//! A circular helix about an axis: the start direction from an axis and a start angle, and exact
//! points along it. Units are millimetres and radians.

use cad_values::Vec3;

use crate::Vec3Geom;

/// A helix climbing `height` along the unit `axis` in `turns` turns of `radius`, starting from
/// the unit direction `x_ref` (perpendicular to the axis) at `axis_origin`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Helix {
    pub axis_origin: Vec3,
    pub axis: Vec3,
    pub x_ref: Vec3,
    pub radius: f64,
    pub turns: f64,
    pub height: f64,
    /// Left-handed about `axis` when true.
    pub clockwise: bool,
}

impl Helix {
    /// The point at `t` from 0 (start) to 1 (end); `t` outside that range is clamped.
    pub fn point_at(&self, t: f64) -> Vec3 {
        let t = t.clamp(0.0, 1.0);
        let wind = if self.clockwise { -1.0 } else { 1.0 };
        let theta = wind * std::f64::consts::TAU * self.turns * t;
        let y_ref = self.axis.cross(self.x_ref);
        self.axis_origin + self.x_ref * (self.radius * theta.cos()) + y_ref * (self.radius * theta.sin()) + self.axis * (t * self.height)
    }
}

/// The unit direction from the axis to a helix's start: world X made perpendicular to the unit
/// `axis` (or another fixed direction when the axis runs along X), turned `start_angle` about the
/// axis. `None` for a zero axis.
pub fn start_direction(axis: Vec3, start_angle: f64) -> Option<Vec3> {
    let x_axis = Vec3::new(1.0, 0.0, 0.0);
    let axis = axis.normalized()?;
    let x0 = if axis.cross(x_axis).len() > 1e-6 {
        (x_axis - axis * axis.dot(x_axis)).normalized()
    } else if axis.x.abs() < 0.9 {
        axis.cross(x_axis).normalized()
    } else {
        axis.cross(Vec3::new(0.0, 1.0, 0.0)).normalized()
    }?;
    (x0 * start_angle.cos() + axis.cross(x0) * start_angle.sin()).normalized()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn z_helix(clockwise: bool) -> Helix {
        Helix {
            axis_origin: Vec3::new(0.0, 0.0, 0.0),
            axis: Vec3::new(0.0, 0.0, 1.0),
            x_ref: Vec3::new(1.0, 0.0, 0.0),
            radius: 8.0,
            turns: 2.5,
            height: 10.0,
            clockwise,
        }
    }

    #[test]
    fn ends_sit_on_the_radius_at_the_height() {
        let h = z_helix(false);
        let start = h.point_at(0.0);
        assert!((start.x - 8.0).abs() < 1e-9 && start.y.abs() < 1e-9 && start.z.abs() < 1e-9);
        let end = h.point_at(1.0);
        assert!((end.z - 10.0).abs() < 1e-9 && (end.x.hypot(end.y) - 8.0).abs() < 1e-9);
    }

    #[test]
    fn handedness_mirrors_the_winding() {
        let a = z_helix(false).point_at(0.1);
        let b = z_helix(true).point_at(0.1);
        assert!((a.y + b.y).abs() < 1e-9 && (a.x - b.x).abs() < 1e-9);
    }

    #[test]
    fn start_direction_is_perpendicular_and_turns_with_the_angle() {
        let z = Vec3::new(0.0, 0.0, 1.0);
        let d0 = start_direction(z, 0.0).unwrap();
        assert!((d0.x - 1.0).abs() < 1e-12);
        let d90 = start_direction(z, std::f64::consts::FRAC_PI_2).unwrap();
        assert!((d90.y - 1.0).abs() < 1e-12);
        let x = start_direction(Vec3::new(1.0, 0.0, 0.0), 0.0).unwrap();
        assert!(x.x.abs() < 1e-12 && (x.len() - 1.0).abs() < 1e-12);
        assert!(start_direction(Vec3::new(0.0, 0.0, 0.0), 0.0).is_none());
    }
}
