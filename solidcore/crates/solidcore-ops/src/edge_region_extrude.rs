//! Extrude a closed chain's enclosed face region and its boundary edges along a direction
//! ([`non_manifold_sweep`]): caps from the region faces and ruled side walls from the chain.

use solidcore::geom::vector3d::Vec3;
use solidcore::sweep::api_brep::{non_manifold_sweep, SweepSelection};
use solidcore::topology::FaceId;

use crate::body::Body;
use crate::order::{self, Order};
use crate::session::with_body;
use crate::{Error, Result};

const OP: &str = "edge_region_extrude::sweep";

/// Sweeps `faces` and `edges` of `body` (record indices through `order`) along `direction` over
/// `distance`, stitching and merging. The body is edited in place.
///
/// # Errors
///
/// [`Error::Argument`] for bad indices, direction or distance; the kernel's sweep refusals
/// (face swept into the body, tangent sweep, self-intersection) otherwise.
pub fn sweep_region(
    body: &Body,
    order: &Order,
    faces: &[usize],
    edges: &[usize],
    direction: [f64; 3],
    distance: f64,
) -> Result<()> {
    if faces.is_empty() || edges.is_empty() || faces.len() > 10_000 || edges.len() > 10_000 {
        return Err(Error::Argument);
    }
    if !(distance.is_finite() && distance > 0.0 && distance < 1e9) {
        return Err(Error::Argument);
    }
    let dir = Vec3::new(direction[0], direction[1], direction[2]);
    let face_sel: Vec<Option<FaceId>> = faces
        .iter()
        .map(|&i| order::face(order, i).map(Some))
        .collect::<Result<_>>()?;
    let edge_sel: Vec<Option<solidcore::topology::EdgeId>> = edges
        .iter()
        .map(|&i| order::edge(order, i).map(Some))
        .collect::<Result<_>>()?;
    with_body(OP, body, |k, brep| {
        let selection = SweepSelection {
            faces: Some(&face_sel),
            edges: Some(&edge_sel),
            vertices: None,
        };
        non_manifold_sweep(k, brep, None, dir, distance, true, false, selection)
    })
}
/// Whether `direction` runs along the region of `record` it would sweep: tangent to one of its
/// flat faces, or along one of the straight edges bounding it
/// ([`solidcore::sweep::lean::runs_along`]). A region swept that way has no thickness, so the
/// extrude is refused. A `direction` of no length counts as running along.
#[must_use]
pub fn direction_tangent_to_region(
    record: &solidcore_record::brep::Brep,
    region: &[usize],
    direction: [f64; 3],
) -> bool {
    use solidcore_record::brep::{Curve, Loop, Surface};
    let faces: Vec<_> = region.iter().filter_map(|&f| record.faces.get(f)).collect();
    let planes: Vec<([f64; 3], [f64; 3])> = faces
        .iter()
        .filter_map(|face| match &face.surface {
            Surface::Plane { u_axis, v_axis, .. } => Some((*u_axis, *v_axis)),
            _ => None,
        })
        .collect();
    let lines: Vec<([f64; 3], [f64; 3])> = faces
        .iter()
        .flat_map(|face| &face.loops)
        .filter_map(|lp| match lp {
            Loop::Edges { edges } => Some(edges),
            Loop::Vertex { .. } => None,
        })
        .flatten()
        .filter_map(|oe| {
            usize::try_from(oe.edge)
                .ok()
                .and_then(|e| record.edges.get(e))
        })
        .filter_map(|edge| match &edge.curve {
            Curve::Line { start, end } => Some((*start, *end)),
            _ => None,
        })
        .collect();
    solidcore::sweep::lean::runs_along(direction, &planes, &lines)
}
