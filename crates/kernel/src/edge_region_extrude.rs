//! Extrude a non-planar closed chain of model edges by sweeping its enclosed face region and
//! boundary ([`solidcore_ops::edge_region_extrude`]). Open chains and regions with no enclosed
//! faces become ruled side-wall sheets only ([`crate::ruled_surface`]).

use std::collections::{BTreeSet, HashSet, VecDeque};

use solidcore_record::brep::{Brep, Loop};
use solidcore_record::Vec3;
use solidcraft_geom::prelude::*;

use crate::body::Body;
use crate::bridge::chain_closes;
use crate::surfaces::Chain;
use crate::surface_ruled::{ruled_surface, Ruled, RuledMode};
use crate::history::EdgeOrigin;
use crate::surfaces::taken;
use crate::{KernelError, Result, guard};

fn invalid(m: impl Into<String>) -> KernelError {
    KernelError::Invalid(m.into())
}

fn neighbors(r: &Brep, face: usize, chain_edges: &BTreeSet<usize>) -> Vec<usize> {
    let Some(f) = r.faces.get(face) else { return Vec::new() };
    let mut out = Vec::new();
    for lp in &f.loops {
        let Loop::Edges { edges } = lp else { continue };
        for oe in edges {
            let e = oe.edge as usize;
            if chain_edges.contains(&e) {
                continue;
            }
            let Some(edge) = r.edges.get(e) else { continue };
            for u in &edge.uses {
                let other = u.face as usize;
                if other != face {
                    out.push(other);
                }
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn flood(r: &Brep, seed: usize, chain_edges: &BTreeSet<usize>) -> HashSet<usize> {
    let mut seen = HashSet::new();
    let mut q = VecDeque::from([seed]);
    while let Some(f) = q.pop_front() {
        if !seen.insert(f) {
            continue;
        }
        for n in neighbors(r, f, chain_edges) {
            if !seen.contains(&n) {
                q.push_back(n);
            }
        }
    }
    seen
}

fn faces_on_chain(r: &Brep, edge: usize) -> Vec<usize> {
    r.edges.get(edge).map_or(Vec::new(), |e| e.uses.iter().map(|u| u.face as usize).collect())
}

/// Record face indices of the body region bounded by `chain`, not crossing the chain. When the
/// chain splits two regions on the body, the smaller (by summed face area) is taken unless
/// `region_flip` requests the other.
pub fn region_faces(r: &Brep, chain: &Chain, region_flip: bool) -> Result<Vec<usize>> {
    let chain_edges: BTreeSet<usize> = chain.iter().map(|(e, _)| *e).collect();
    let seeds: Vec<usize> = chain.first().map_or(Vec::new(), |(e, _)| faces_on_chain(r, *e));
    if seeds.is_empty() {
        return Ok(Vec::new());
    }
    if seeds.len() == 1 {
        return Ok(flood(r, seeds[0], &chain_edges).into_iter().collect());
    }
    let a = flood(r, seeds[0], &chain_edges);
    let b = flood(r, seeds[1], &chain_edges);
    let weight = |set: &HashSet<usize>| {
        set.iter()
            .filter_map(|&f| r.faces.get(f))
            .map(|face| {
                face.loops
                    .iter()
                    .map(|lp| match lp {
                        Loop::Edges { edges } => edges.len(),
                        Loop::Vertex { .. } => 0,
                    })
                    .sum::<usize>()
                    .max(1) as f64
            })
            .sum::<f64>()
    };
    let smaller_is_a = weight(&a) <= weight(&b);
    let use_a = if region_flip { !smaller_is_a } else { smaller_is_a };
    let chosen = if use_a { &a } else { &b };
    Ok(chosen.iter().copied().collect())
}

fn cap_boundary_edges(cap: &Body, chain_edges: &BTreeSet<usize>) -> Result<Vec<usize>> {
    let history = cap.history().ok_or_else(|| invalid("the cap sheet has no history"))?;
    Ok(history
        .edges
        .iter()
        .enumerate()
        .filter(|(_, ep)| {
            ep.origins
                .iter()
                .any(|o| matches!(o, EdgeOrigin::Edge { operand: 0, edge } if chain_edges.contains(edge)))
        })
        .map(|(i, _)| i)
        .collect())
}

fn direction_tangent_to_region(body: &Body, region: &[usize], direction: Vec3) -> bool {
    let Some(dir) = direction.normalized() else {
        return true;
    };
    let r = body.record();
    for &f in region {
        let Some(face) = r.faces.get(f) else { continue };
        if let solidcore_record::brep::Surface::Plane { origin, u_axis, v_axis } = &face.surface {
            let u = Vec3::from(*u_axis);
            let v = Vec3::from(*v_axis);
            let n = u.cross(v);
            if let Some(nu) = n.normalized() {
                if nu.dot(dir).abs() > 1e-3 {
                    continue;
                }
            }
            let _ = origin;
        }
        for lp in &face.loops {
            let Loop::Edges { edges } = lp else { continue };
            for oe in edges {
                let e = oe.edge as usize;
                let Some(edge) = r.edges.get(e) else { continue };
                if let solidcore_record::brep::Curve::Line { start, end } = &edge.curve {
                    let along = Vec3::from(*end) - Vec3::from(*start);
                    if let Some(au) = along.normalized() {
                        if au.dot(dir).abs() > 1.0 - 1e-3 {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

/// Extrudes a closed non-planar chain as a solid tool body: the region faces and chain edges are
/// swept along `direction` over `distance`.
pub fn extrude_edge_region_solid(
    source: &Body,
    chain: &Chain,
    direction: Vec3,
    distance: f64,
    region_flip: bool,
) -> Result<Body> {
    source.require_brep("edge region extrude")?;
    if !chain_closes(source, chain) {
        return Err(invalid("a solid edge-region extrude needs a closed chain"));
    }
    let r = source.record();
    let region = region_faces(r, chain, region_flip)?;
    if region.is_empty() {
        return Err(invalid("the chain does not enclose a face region on the body"));
    }
    if direction_tangent_to_region(source, &region, direction) {
        return Err(invalid("the extrude direction is tangent to the region or its boundary; choose another direction"));
    }
    let chain_edges: BTreeSet<usize> = chain.iter().map(|(e, _)| *e).collect();
    let picked: Vec<(usize, bool)> = region.iter().map(|&f| (f, false)).collect();
    let cap = taken(source, r, &picked)?;
    let edges = cap_boundary_edges(&cap, &chain_edges)?;
    if edges.is_empty() {
        return Err(invalid("the chain does not border the enclosed region"));
    }
    let faces: Vec<usize> = (0..cap.face_count()).collect();
    let form = cap.ops_body_result("edge region extrude", || invalid("edge region extrude needs an exact body"))?;
    let (operand, order) = &*form;
    guard("edge region extrude", || {
        solidcore_ops::edge_region_extrude::sweep_region(
            operand,
            order,
            &faces,
            &edges,
            [direction.x, direction.y, direction.z],
            distance,
        )
        .map_err(|e| KernelError::Failed(format!("edge region extrude: {e}")))
    })?;
    let (record, _order) = operand.to_record().map_err(|e| KernelError::Failed(format!("edge region extrude: {e}")))?;
    let face_prov: Vec<_> = (0..record.faces.len())
        .map(|_| crate::record::generated(vec![crate::history::FaceOrigin::Cap { end: true }]))
        .collect();
    let history = crate::record::of_faces(&record, 2, face_prov, &[]);
    Body::from_record(record)?
        .with_history_counts(history, &crate::record::counts(&[&cap, source]))
        .map_err(|e| KernelError::Failed(format!("edge region extrude: {e}")))
}

/// Extrudes an open or region-less chain as a sheet body: ruled strips along `direction` only.
pub fn extrude_edge_chain_sheet(at: &[Vec3], source: &Body, direction: Vec3, distance: f64) -> Result<Body> {
    source.require_brep("edge chain sheet extrude")?;
    if !(distance.is_finite() && distance > 0.0) {
        return Err(invalid("the extrude distance must be positive and finite"));
    }
    let dir = direction.normalized().ok_or_else(|| invalid("the extrude direction has no length"))?;
    ruled_surface(
        source,
        at,
        &Ruled { distance, mode: RuledMode::Direction(dir), flip: false, corners: Default::default(), face: None },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcore_ops::make_box;

    #[test]
    fn a_closed_loop_on_a_box_top_extrudes_a_solid_tool() {
        let record = make_box([0.0; 3], [10.0, 10.0, 10.0]).unwrap().to_record().unwrap().0;
        let body = Body::from_record(record).unwrap();
        let points = [
            Vec3::new(5.0, 0.0, 10.0),
            Vec3::new(10.0, 5.0, 10.0),
            Vec3::new(5.0, 10.0, 10.0),
            Vec3::new(0.0, 5.0, 10.0),
        ];
        let chain = crate::chain(&body, &points).unwrap();
        let solid = extrude_edge_region_solid(&body, &chain, Vec3::Z, 5.0, false).unwrap();
        let vol = crate::measure(&solid).unwrap().volume;
        assert!((vol - 500.0).abs() < 5.0, "{vol}");
        assert!(!solid.is_surface());
    }

    #[test]
    fn an_open_chain_makes_a_sheet_body() {
        let record = make_box([0.0; 3], [10.0, 10.0, 10.0]).unwrap().to_record().unwrap().0;
        let body = Body::from_record(record).unwrap();
        let points = [Vec3::new(5.0, 0.0, 10.0), Vec3::new(10.0, 5.0, 10.0)];
        let sheet = extrude_edge_chain_sheet(&points, &body, Vec3::Z, 4.0).unwrap();
        assert!(sheet.is_surface());
        assert!(sheet.open_edge_count().unwrap() >= 2);
    }

    #[test]
    fn a_nonplanar_open_chain_sweeps_along_a_slanted_direction() {
        let record = make_box([0.0; 3], [10.0, 10.0, 10.0]).unwrap().to_record().unwrap().0;
        let body = Body::from_record(record).unwrap();
        // Top front to front face: the chain is not planar.
        let points = [Vec3::new(5.0, 0.0, 10.0), Vec3::new(10.0, 0.0, 5.0)];
        let dir = Vec3::new(3.0, 0.0, 4.0);
        let sheet = extrude_edge_chain_sheet(&points, &body, dir, 8.0).unwrap();
        assert!(sheet.is_surface());
        let bounds = sheet.exact_bounds().unwrap();
        assert!(bounds.max.z > 10.5, "the lean carries the sheet above the box top");
    }
}