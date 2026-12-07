//! Host context for measurement: bodies, meshes, and named construction geometry.

use cad_values::Vec3;
use solidcraft_geom::Mesh;
use solidcraft_kernel::Body;
use std::sync::Arc;

/// A sketch curve in world coordinates: the plain points of its solved sketch, measured here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SketchCurve {
    Line {
        a: Vec3,
        b: Vec3,
    },
    /// A whole circle in the plane square to `normal`.
    Circle {
        center: Vec3,
        normal: Vec3,
        radius: f64,
    },
    /// An arc anticlockwise about `normal` from `a` to `b`.
    Arc {
        center: Vec3,
        normal: Vec3,
        a: Vec3,
        b: Vec3,
    },
}

/// One body as the current model state holds it for display and exact queries.
pub struct MeasureBody<'a> {
    pub body: &'a Body,
    pub mesh: Arc<Mesh>,
}

/// Everything a measure pass needs from the session or from document evaluation.
pub trait MeasureHost {
    /// A world body by name, if it exists in the evaluated model.
    fn body(&self, name: &str) -> Option<MeasureBody<'_>>;

    /// The face index at a point on `body`, when the pick names no index.
    fn face_at_point(&self, body: &str, point: Vec3) -> Option<usize>;

    /// How far a point may be from an edge polyline and still count as on that edge.
    fn edge_pick_tolerance(&self, body: &str) -> f64;

    /// An origin plane (XY, XZ, YZ) or a construction plane by feature name.
    fn plane_named(&self, name: &str) -> Option<(Vec3, Vec3)>;

    /// World X, Y, Z or a construction axis by feature name.
    fn axis_named(&self, name: &str) -> Option<(Vec3, Vec3)>;

    /// A construction point feature or the origin point by name.
    fn construction_point(&self, name: &str) -> Option<Vec3>;

    /// A sketch curve as its solved points place it in the world.
    fn sketch_curve(&self, sketch: u64, id: &str) -> Option<SketchCurve>;

    /// A sketch point where its solved sketch places it in the world.
    fn sketch_point(&self, sketch: u64, id: &str) -> Option<Vec3>;

    /// A closed sketch profile's area when measuring a profile pick.
    fn sketch_profile_area(&self, sketch: u64, index: usize) -> Option<f64>;
}
