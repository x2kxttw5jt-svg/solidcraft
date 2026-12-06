//! Associative edge and curve chain rules (NX-style selection intent): a rule plus seed picks,
//! re-expanded on each feature evaluation instead of freezing every edge of the chain.

use serde::{Deserialize, Serialize};
use solidcore_record::Vec3;
use solidcraft_geom::{Mesh, Vec3Geom};

use crate::ModelBody;
use crate::persistent_name;

/// How a chain of body edges is derived from seed picks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, solidcraft_derive::Walk)]
#[serde(rename_all = "snake_case")]
pub enum EdgeChainRule {
    /// Only the picked edges or points; no propagation.
    #[default]
    Single,
    /// Edges that meet end to end at vertices, stopping at a branch (more than one continuation).
    Connected,
    /// The seed edges plus every edge that shares a vertex with a seed (one ring; not a full walk).
    Adjacent,
    /// Edges that continue smoothly as curves (paths, rails, boundaries).
    Tangent,
    /// Every edge of the face the seed lies on (one loop of that face).
    FaceEdges,
    /// Every edge of the feature that made a seed edge (persistent edge names).
    FeatureCurves,
    /// Sheet or thickening boundary edges (reserved; seeds only until implemented).
    SheetBoundary,
    /// Sketch region boundary curves on a body (reserved; seeds only).
    RegionBoundary,
}

impl EdgeChainRule {
    /// Whether evaluation must walk the body from seeds instead of using every stored point.
    pub fn is_associative(self) -> bool {
        !matches!(self, EdgeChainRule::Single)
    }

    /// Legacy `tangent_chain` boolean on fillet, chamfer and shell.
    pub fn from_tangent_chain(on: bool) -> Self {
        if on { EdgeChainRule::Tangent } else { EdgeChainRule::Single }
    }

    pub fn to_tangent_chain(self) -> bool {
        matches!(self, EdgeChainRule::Tangent)
    }
}

/// Options that refine chain walking (stored with the rule).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, solidcraft_derive::Walk)]
pub struct EdgeChainOptions {
    /// For [`EdgeChainRule::Connected`]: stop when a vertex has more than two edges of the walk.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stop_at_intersection: bool,
    /// For [`EdgeChainRule::Tangent`]: include smooth seam and fillet edges in the walk (off:
    /// curve-style tangent chain only).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follow_fillet: bool,
}

impl EdgeChainOptions {
    pub fn is_default(&self) -> bool {
        !self.stop_at_intersection && !self.follow_fillet
    }
}

/// Expand seed points on a solid body into ordered edge reference points for stored features.
pub fn expand_edge_positions(
    body: &solidcraft_kernel::Body,
    mesh: &Mesh,
    seeds: &[Vec3],
    rule: EdgeChainRule,
    options: EdgeChainOptions,
    path_style: bool,
) -> Result<Vec<Vec3>, String> {
    if seeds.is_empty() {
        return Err("the chain needs at least one seed edge".into());
    }
    let indices = expand_edge_indices(mesh, body, seeds, rule, options, path_style)?;
    indices
        .into_iter()
        .map(|e| edge_mid(mesh, body, e))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "a seed edge no longer exists".into())
}

fn edge_mid(mesh: &Mesh, body: &solidcraft_kernel::Body, index: usize) -> Option<Vec3> {
    mesh.edges.get(index).and_then(|p| {
        let a = *p.first()?;
        let b = *p.last()?;
        Some((a + b) * 0.5)
    }).or_else(|| {
        solidcraft_kernel::blend_edge_middles(body, &[mesh.edges.get(index).map(|ep| {
            ep.iter().fold(Vec3::ZERO, |s, p| s + *p) / ep.len().max(1) as f64
        })?]).ok().and_then(|v| v.into_iter().next())
    })
}

/// Display edge indices for a chain, in walk order (kernel-only rules).
pub fn expand_edge_indices(
    mesh: &Mesh,
    body: &solidcraft_kernel::Body,
    seeds: &[Vec3],
    rule: EdgeChainRule,
    options: EdgeChainOptions,
    path_style: bool,
) -> Result<Vec<usize>, String> {
    let seed_edges = resolve_seed_edges(body, seeds)?;
    expand_edge_indices_from_seeds(mesh, body, &seed_edges, rule, options, path_style, None)
}

/// Like [`expand_edge_indices`], including rules that need a [`ModelBody`] (feature curves).
pub fn expand_edge_chain_on_model(
    mb: &ModelBody,
    seeds: &[Vec3],
    rule: EdgeChainRule,
    options: EdgeChainOptions,
    path_style: bool,
) -> Result<Vec<usize>, String> {
    let mesh = mb.mesh();
    let seed_edges = resolve_seed_edges(&mb.body, seeds)?;
    expand_edge_indices_from_seeds(mesh.as_ref(), &mb.body, &seed_edges, rule, options, path_style, Some(mb))
}

fn expand_edge_indices_from_seeds(
    mesh: &Mesh,
    body: &solidcraft_kernel::Body,
    seed_edges: &[usize],
    rule: EdgeChainRule,
    options: EdgeChainOptions,
    path_style: bool,
    model: Option<&ModelBody>,
) -> Result<Vec<usize>, String> {
    if seed_edges.is_empty() {
        return Err("none of the chain seeds lie on an edge".into());
    }
    match rule {
        EdgeChainRule::Single => Ok(seed_edges.to_vec()),
        EdgeChainRule::Connected => solidcraft_kernel::connected_chain_of_edges(body, seed_edges).map_err(|e| e.to_string()),
        EdgeChainRule::Adjacent => adjacent_edge_indices(mesh, body, seed_edges),
        EdgeChainRule::Tangent => {
            if path_style && !options.follow_fillet {
                solidcraft_kernel::curve_chain_of_edges(body, seed_edges, solidcraft_geom::TANGENT_CHAIN).map_err(|e| e.to_string())
            } else {
                let points: Vec<Vec3> = seed_edges.iter().filter_map(|&e| mesh.edges.get(e).map(|ep| poly_mid(ep))).collect();
                solidcraft_kernel::tangent_chain_edges(body, &points).map_err(|e| e.to_string())
            }
        }
        EdgeChainRule::FaceEdges => face_loop_edges(mesh, body, seed_edges),
        EdgeChainRule::FeatureCurves => model
            .map(|mb| feature_curve_indices(mb, seed_edges))
            .unwrap_or_else(|| Ok(seed_edges.to_vec())),
        EdgeChainRule::SheetBoundary | EdgeChainRule::RegionBoundary => Ok(seed_edges.to_vec()),
    }
}

fn poly_mid(ep: &[Vec3]) -> Vec3 {
    ep.iter().fold(Vec3::ZERO, |s, p| s + *p) / ep.len().max(1) as f64
}

fn resolve_seed_edges(body: &solidcraft_kernel::Body, seeds: &[Vec3]) -> Result<Vec<usize>, String> {
    let size = body.size();
    let tol = (size * 1e-3).max(1e-3);
    let mut out = Vec::with_capacity(seeds.len());
    for &p in seeds {
        if !p.is_finite() {
            return Err("a chain seed is not a finite point".into());
        }
        let (edge, _) = body
            .nearest_edge(p, tol)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "no edge near a chain seed".to_string())?;
        if !out.contains(&edge) {
            out.push(edge);
        }
    }
    Ok(out)
}

fn feature_curve_indices(mb: &ModelBody, seeds: &[usize]) -> Result<Vec<usize>, String> {
    let names = crate::naming::edge_names(mb);
    let feature = seeds
        .first()
        .and_then(|&i| names.get(i))
        .and_then(|n| crate::persistent_name::made_by(n));
    let Some(feature) = feature else {
        return Ok(seeds.to_vec());
    };
    let mut set = std::collections::BTreeSet::from_iter(seeds.iter().copied());
    for (i, name) in names.iter().enumerate() {
        if crate::persistent_name::made_by(name) == Some(feature) {
            set.insert(i);
        }
    }
    Ok(set.into_iter().collect())
}

fn adjacent_edge_indices(mesh: &Mesh, body: &solidcraft_kernel::Body, seeds: &[usize]) -> Result<Vec<usize>, String> {
    let tol = (body.size() * 1e-3).max(1e-3);
    let endpoints = |index: usize| -> Option<(Vec3, Vec3)> {
        let edge = mesh.edges.get(index)?;
        Some((*edge.first()?, *edge.last()?))
    };
    let shares_vertex = |a0: Vec3, a1: Vec3, b0: Vec3, b1: Vec3| {
        a0.dist(b0) <= tol || a0.dist(b1) <= tol || a1.dist(b0) <= tol || a1.dist(b1) <= tol
    };
    let mut ring = std::collections::BTreeSet::from_iter(seeds.iter().copied());
    for &seed in seeds {
        let Some((a, b)) = endpoints(seed) else { continue };
        for (index, _) in mesh.edges.iter().enumerate() {
            if ring.contains(&index) {
                continue;
            }
            let Some((c, d)) = endpoints(index) else { continue };
            if shares_vertex(a, b, c, d) {
                ring.insert(index);
            }
        }
    }
    let mut ordered = seeds.to_vec();
    for index in ring {
        if !ordered.contains(&index) {
            ordered.push(index);
        }
    }
    Ok(ordered)
}

fn face_loop_edges(mesh: &Mesh, _body: &solidcraft_kernel::Body, seeds: &[usize]) -> Result<Vec<usize>, String> {
    let face = seeds
        .iter()
        .find_map(|&e| mesh.edge_faces.get(e).and_then(|fs| fs.first().copied()))
        .ok_or_else(|| "the seed edge has no face".to_string())?;
    let loop_edges: Vec<usize> = mesh
        .face_edges(u32::try_from(face).unwrap_or(u32::MAX))
        .into_iter()
        .filter(|&e| mesh.edges.get(e).is_some())
        .collect();
    if loop_edges.is_empty() {
        return Err("the face has no edges".into());
    }
    let start = seeds.iter().copied().find(|e| loop_edges.contains(e)).unwrap_or(loop_edges[0]);
    let mut edges = loop_edges;
    if let Some(pos) = edges.iter().position(|&e| e == start) {
        edges.rotate_left(pos);
    }
    Ok(edges)
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcore_record::Vec3;
    use solidcraft_kernel::{box_solid, Body};

    #[test]
    fn connected_chain_runs_along_a_box_rim() {
        let body = Body::from(box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap());
        let mesh = body.mesh(&solidcraft_kernel::MeshTolerance::display(1.0)).unwrap();
        let mut seed = None;
        for (i, e) in mesh.edges.iter().enumerate() {
            if e.len() >= 2 && (e[0].z - 10.0).abs() < 1e-6 && (e[1].z - 10.0).abs() < 1e-6 {
                seed = Some((i, poly_mid(e)));
                break;
            }
        }
        let (i, p) = seed.expect("top rim edge");
        let connected =
            expand_edge_indices(&mesh, &body, &[p], EdgeChainRule::Connected, EdgeChainOptions::default(), true).unwrap();
        assert_eq!(connected, vec![i], "a box corner is a branch, so connected stops on one edge");
        let adjacent =
            expand_edge_indices(&mesh, &body, &[p], EdgeChainRule::Adjacent, EdgeChainOptions::default(), true).unwrap();
        assert!(adjacent.contains(&i));
        assert_eq!(adjacent.len(), 5, "a rim edge yields its two endpoints and every other edge at each: {adjacent:?}");
        let face_loop =
            expand_edge_indices(&mesh, &body, &[p], EdgeChainRule::FaceEdges, EdgeChainOptions::default(), true).unwrap();
        assert!(face_loop.contains(&i));
        assert_eq!(face_loop.len(), 4, "{face_loop:?}");
    }
}