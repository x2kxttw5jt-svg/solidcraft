//! What a picked item is, exactly (#1392): circles, arcs and cylinders (round items with an
//! axis), planes, straight lines and points, from the B-rep's exact curves and surfaces or the
//! sketch's own geometry. Round items report their diameter and radius, and a pair with a
//! round item measures from its centre or axis, with the closest and farthest distances too.

use cad_geom::shape_measure::SlotFace;
pub use cad_geom::shape_measure::{Centre, Shape, centre, coverage, cylinder, plane_plane};
use cad_geom::shape_measure::FULL_TURN;
use cad_values::Vec3;
use serde_json::{Value, json};
use solidcraft_geom::prelude::*;

use std::f64::consts::TAU;

/// Diameter, radius and length (circumference or arc length, with the arc's angle) of a round
/// item, added to its description. Ø first, then R, then the length.
pub fn add_round(v: &mut Value, shape: &Shape) {
    let Shape::Round { center, axis, radius, angle, planar, .. } = *shape else { return };
    v["diameter"] = json!(2.0 * radius);
    v["radius"] = json!(radius);
    if angle >= FULL_TURN {
        v["circumference"] = json!(TAU * radius);
    } else {
        v["angle_deg"] = json!(angle.to_degrees());
        v["arc_length"] = json!(radius * angle);
    }
    v["center"] = json!(center);
    v["axis"] = json!(axis);
    v["round"] = json!(if !planar {
        "cylinder"
    } else if angle >= FULL_TURN {
        "circle"
    } else {
        "arc"
    });
}

/// The radius of a toroidal or spherical face, added to its description: a fillet round a
/// circular edge is a torus whose tube radius is the fillet's (`major_radius` is the ring
/// through the middle of the rolling ball), a ball or a spherical corner patch a sphere. These
/// faces have no axis to measure from, so they stay out of [`Shape`].
pub fn add_curved(v: &mut Value, surface: Option<solidcraft_kernel::FaceSurface>) {
    use solidcraft_kernel::FaceSurface;
    let (radius, kind) = match surface {
        Some(FaceSurface::Torus { minor, major, .. }) if minor.is_finite() && minor > 0.0 => {
            if major.is_finite() {
                v["major_radius"] = json!(major.abs());
            }
            (minor, "torus")
        }
        Some(FaceSurface::Sphere { radius, .. }) if radius.is_finite() && radius > 0.0 => (radius, "sphere"),
        _ => return,
    };
    v["diameter"] = json!(2.0 * radius);
    v["radius"] = json!(radius);
    v["surface"] = json!(kind);
}

/// A slot's sizes: width (the ends' diameter), the distance between the ends' centres and the
/// overall length, with the two centres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub width: f64,
    pub centres: (Vec3, Vec3),
}

impl Slot {
    pub fn json(&self) -> Value {
        let c2c = self.centres.0.dist(self.centres.1);
        json!({"width": self.width, "center_distance": c2c, "overall_length": c2c + self.width, "centers": [self.centres.0, self.centres.1]})
    }
}

/// A slot's outline in its plane: two half-circle ends of one radius joined by two straight
/// sides. The two centres and the radius ([`cad_geom::shape_measure::slot_outline`]).
pub use cad_geom::shape_measure::slot_outline;

/// A slot cut or boss on a solid, found from one of its half-cylinder ends
/// ([`cad_geom::shape_measure::slot_from_faces`]). `faces` gives each face's surface and points.
pub fn slot_from_faces(picked: &Shape, picked_pts: &[Vec3], faces: &[(solidcraft_kernel::FaceSurface, Vec<Vec3>)]) -> Option<Slot> {
    use solidcraft_kernel::FaceSurface;
    let faces: Vec<(SlotFace, &[Vec3])> = faces
        .iter()
        .map(|(s, pts)| {
            let face = match *s {
                FaceSurface::Cylinder { origin, axis, radius } => SlotFace::Cylinder { origin, axis, radius },
                FaceSurface::Plane { normal, point } => SlotFace::Plane { normal, point },
                _ => SlotFace::Other,
            };
            (face, pts.as_slice())
        })
        .collect();
    cad_geom::shape_measure::slot_from_faces(picked, picked_pts, &faces).map(|(width, centres)| Slot { width, centres })
}
