//! Non-planar model-edge extrudes: region sweep solids and ruled sheet bodies.

use crate::{DocError, Document, Extent, Feature, ModelState, Position, ProfileSel, Result};
use cad_values::Vec3;
use solidcraft_geom::PlaneGeom;

use crate::eval::{constructor_profile_in_frame, extent_sides, require_sketch, resolve_extrude_along, val};
use crate::expr::Kind;
use crate::kernel;
use crate::lineage::Traced;

fn planar_chain(body: &solidcraft_kernel::Body, chain: &[(usize, bool)]) -> bool {
    let Ok(record) = body.try_record() else { return false };
    let mut face_votes: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for (e, _) in chain {
        if let Some(edge) = record.edges.get(*e) {
            for u in &edge.uses {
                *face_votes.entry(u.face as usize).or_default() += 1;
            }
        }
    }
    let Some((fi, _)) = face_votes.into_iter().max_by_key(|(_, votes)| *votes) else {
        return false;
    };
    let Some(plane) = body.planar_face(fi) else { return false };
    let edges: Vec<usize> = chain.iter().map(|(e, _)| *e).collect();
    body.planar_edges(&plane, &edges).into_iter().all(|pieces| pieces.is_some())
}

/// What an extrude straight from model edges cannot do yet, refused rather than left out: a
/// taper, Through All, To Object and From Object on either side.
fn refuse_unsupported_extent(extent: &Extent) -> Result<()> {
    let refuse = |what: &str| Err(DocError::Invalid(format!("not supported yet: {what} for an extrude from edges that do not lie in one plane")));
    if extent.taper.is_some() || extent.taper2.is_some() {
        return refuse("a taper");
    }
    if extent.through_all || extent.through_all2 {
        return refuse("Through All");
    }
    if extent.to.is_some() || extent.to2.is_some() || extent.from.is_some() {
        return refuse("To Object or From Object");
    }
    if extent.symmetric_offset {
        return refuse("a symmetric offset");
    }
    Ok(())
}

/// When the profile is a chain of model edges, build the tool with a region sweep or a ruled sheet.
/// Planar closed loops with an enclosed region return `None` so the sketch extrude runs unchanged.
pub(super) fn try_nonplanar_edge_extrude(
    doc: &Document,
    vals: &std::collections::BTreeMap<String, crate::expr::Value>,
    f: &Feature,
    st: &ModelState,
    sketch: u64,
    profile_body: &str,
    profile_edges: &[Position],
    surface: bool,
    profile_region_flip: bool,
    extent: &Extent,
    _profiles: &ProfileSel,
    thin: bool,
) -> Result<Option<Vec<Traced>>> {
    let mb = st.body(profile_body).ok_or_else(|| DocError::Invalid(format!("no body `{profile_body}`")))?;
    let points: Vec<Vec3> = profile_edges.iter().map(|p| p.0).collect();
    let chain = kernel::chain(&mb.body, &points).map_err(|e| DocError::Invalid(e.to_string()))?;
    let closed = kernel::chain_closes(&mb.body, &chain);
    let planar = planar_chain(&mb.body, &chain);
    if thin {
        if planar {
            return Ok(None);
        }
        // The sketch path would wall the chain flattened onto a plane: not the edges picked.
        return Err(DocError::Invalid("not supported yet: a thin wall from edges that do not lie in one plane".into()));
    }
    let region = if closed {
        Some(
            kernel::region_faces(mb.body.try_record().map_err(|e| DocError::Invalid(e.to_string()))?, &chain, profile_region_flip)
                .map_err(|e| DocError::Invalid(e.to_string()))?,
        )
    } else {
        None
    };
    if planar {
        let region_fills = region.as_ref().is_some_and(|r| !r.is_empty());
        if !closed || region_fills {
            return Ok(None);
        }
    }
    refuse_unsupported_extent(extent)?;
    let ss = constructor_profile_in_frame(doc, require_sketch(doc, st, sketch, "sketch")?, f)?;
    let d = val(vals, &extent.distance, Kind::Length)?;
    let off = extent.start_offset.as_deref().map(|e| val(vals, e, Kind::Length)).transpose()?.unwrap_or(0.0);
    // Where the extrude starts and ends along its direction, as a sketch extrude has them: one
    // side, the other, both ways or two distances, all moved by the start offset.
    let (a, b) = extent_sides(vals, extent, d, extent.direction, None, 1.0)?;
    let (lo, hi) = (a.min(b) + off, a.max(b) + off);
    if hi - lo <= 0.0 {
        return Err(DocError::Invalid("extrude distance is zero".into()));
    }
    let mut n = ss.plane.normal();
    if let Some(along) = &extent.along {
        n = resolve_extrude_along(doc, vals, st, f.component, along, n)?.u;
    }
    let distance = hi - lo;
    // The sweep runs from the edges; a start away from them moves the result there.
    let placed = |body: solidcraft_kernel::Body| -> Result<solidcraft_kernel::Body> {
        if lo == 0.0 {
            return Ok(body);
        }
        let t = n * lo;
        let m = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [t.x, t.y, t.z, 1.0]];
        kernel::transform_matrix(&body, m).map_err(|e| DocError::Invalid(e.to_string()))
    };
    let region_empty = region.as_ref().is_none_or(|r| r.is_empty());
    if surface || !closed || region_empty {
        let sheet = kernel::extrude_edge_chain_sheet(&points, &mb.body, n, distance).map_err(|e| DocError::Invalid(e.to_string()))?;
        return Ok(Some(vec![Traced::unnamed(placed(sheet)?)]));
    }
    let solid =
        kernel::extrude_edge_region_solid(&mb.body, &chain, n, distance, profile_region_flip).map_err(|e| DocError::Invalid(e.to_string()))?;
    Ok(Some(vec![Traced::unnamed(placed(solid)?)]))
}
