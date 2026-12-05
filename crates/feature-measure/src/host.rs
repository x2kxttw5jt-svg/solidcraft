//! Host context for measurement: bodies, meshes, and named construction geometry.

use solidcore_record::Vec3;
use std::sync::Arc;
use solidcraft_geom::Mesh;
use solidcraft_kernel::Body;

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

    /// Sketch curve length and endpoints when measuring sketch geometry.
    fn sketch_curve(
        &self,
        sketch: u64,
        id: &str,
    ) -> Option<(Vec3, Vec3, f64, Option<(Vec3, Vec3, f64)>)>;

    /// A closed sketch profile's area when measuring a profile pick.
    fn sketch_profile_area(&self, sketch: u64, index: usize) -> Option<f64>;
}