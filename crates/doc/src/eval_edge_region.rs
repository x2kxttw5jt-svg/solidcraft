//! Non-planar model-edge extrudes: region sweep solids and ruled sheet bodies.

use solidcore_record::Vec3;
use crate::{DocError, Document, Extent, Feature, ModelState, ProfileSel, Position, Result};
use solidcraft_geom::PlaneGeom;

use crate::eval::{constructor_profile_in_frame, extent_sides, require_sketch, resolve_extrude_along, val};
use crate::expr::Kind;
use crate::lineage::Traced;
use crate::kernel;

fn planar_chain(body: &solidcraft_kernel::Body, chain: &[(usize, bool)]) -> bool {
    let mut face_votes: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for (e, _) in chain {
        if let Some(edge) = body.record().edges.get(*e) {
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
    if thin {
        return Ok(None);
    }
    let mb = st.body(profile_body).ok_or_else(|| DocError::Invalid(format!("no body `{profile_body}`")))?;
    let points: Vec<Vec3> = profile_edges.iter().map(|p| p.0).collect();
    let chain = kernel::chain(&mb.body, &points).map_err(|e| DocError::Invalid(e.to_string()))?;
    let closed = kernel::chain_closes(&mb.body, &chain);
    let planar = planar_chain(&mb.body, &chain);
    let region = if closed {
        Some(kernel::region_faces(mb.body.record(), &chain, profile_region_flip).map_err(|e| DocError::Invalid(e.to_string()))?)
    } else {
        None
    };
    if planar {
        let region_fills = region.as_ref().is_some_and(|r| !r.is_empty());
        if !closed || region_fills {
            return Ok(None);
        }
    }
    let ss = constructor_profile_in_frame(doc, require_sketch(doc, st, sketch, "sketch")?, f)?;
    let profile_normal = ss.plane.normal();
    let along = extent
        .along
        .as_ref()
        .map(|spec| resolve_extrude_along(doc, vals, st, f.component, spec, profile_normal))
        .transpose()?;
    let d = val(vals, &extent.distance, Kind::Length)?;
    let off = extent.start_offset.as_deref().map(|e| val(vals, e, Kind::Length)).transpose()?.unwrap_or(0.0);
    let along_component = along.as_ref().map(|run| run.c).unwrap_or(1.0);
    let (a, b) = extent_sides(vals, extent, d, extent.direction, None, along_component)?;
    let distance = (b - a).abs() + off;
    let dir = match &along {
        Some(run) => {
            let sign = if a <= b { 1.0 } else { -1.0 };
            run.u * sign
        }
        None => {
            let mut n = profile_normal;
            if b < a {
                n = -n;
            }
            n
        }
    };
    let region_empty = region.as_ref().is_none_or(|r| r.is_empty());
    if surface || !closed || region_empty {
        let sheet = kernel::extrude_edge_chain_sheet(&points, &mb.body, dir, distance).map_err(|e| DocError::Invalid(e.to_string()))?;
        return Ok(Some(vec![Traced::unnamed(sheet)]));
    }
    let solid = kernel::extrude_edge_region_solid(&mb.body, &chain, dir, distance, profile_region_flip)
        .map_err(|e| DocError::Invalid(e.to_string()))?;
    Ok(Some(vec![Traced::unnamed(solid)]))
}