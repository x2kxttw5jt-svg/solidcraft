//! The point of a display mesh nearest a picked point: what a vertex reference on a mesh body
//! resolves to.

use cad_mesh::Mesh;
use cad_values::Vec3;

use crate::vec_geom::Vec3Geom;

/// The point nearest `at`, within `reach`, among the points of `mesh`'s edges (seams left out)
/// and the corners of its triangles, that is nearer than `best` (its distance and point): the
/// better of the two.
#[must_use]
pub fn nearest_vertex(
    mesh: &Mesh,
    at: Vec3,
    reach: f64,
    mut best: Option<(f64, Vec3)>,
) -> Option<(f64, Vec3)> {
    let mut take = |p: Vec3| {
        let d = p.dist(at);
        if d <= reach && best.as_ref().is_none_or(|(bd, _)| d < *bd) {
            best = Some((d, p));
        }
    };
    for (i, points) in mesh.edges.iter().enumerate() {
        if mesh.seams.get(i).copied().unwrap_or(false) {
            continue;
        }
        points.iter().copied().for_each(&mut take);
    }
    for tri in &mesh.triangles {
        for &vi in tri {
            if let Some(p) = mesh.positions.get(vi as usize).copied() {
                take(p);
            }
        }
    }
    best
}
