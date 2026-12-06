//! NX-style chain-between: shortest paths between two seed picks on a body.

use serde::{Deserialize, Serialize};
use solidcore_record::Vec3;
use solidcraft_geom::{Mesh, Vec3Geom};

use crate::{EdgeChainOptions, EdgeChainRule, FaceChainRule, ModelBody, Position};

/// Which of two equally short routes to take on a closed loop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, solidcraft_derive::Walk)]
pub struct ChainBetweenSide {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alt_path: bool,
}

/// Associative curve chain between two edge seeds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, solidcraft_derive::Walk)]
pub struct CurveChainBetween {
    pub start: Position,
    pub end: Position,
    pub rule: EdgeChainRule,
    #[serde(default, skip_serializing_if = "EdgeChainOptions::is_default")]
    pub options: EdgeChainOptions,
    #[serde(default, skip_serializing_if = "ChainBetweenSide::is_default")]
    pub side: ChainBetweenSide,
}

impl ChainBetweenSide {
    pub fn is_default(s: &Self) -> bool {
        !s.alt_path
    }
}

/// Associative face chain between two face seeds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, solidcraft_derive::Walk)]
pub struct FaceChainBetween {
    pub start: Position,
    pub end: Position,
    pub rule: FaceChainRule,
    #[serde(default, skip_serializing_if = "ChainBetweenSide::is_default")]
    pub side: ChainBetweenSide,
}

/// Edge indices along the shortest walk from `start` to `end` under `rule`.
pub fn edge_chain_between(
    mesh: &Mesh,
    body: &solidcraft_kernel::Body,
    start: Vec3,
    end: Vec3,
    rule: EdgeChainRule,
    _options: EdgeChainOptions,
    alt_path: bool,
) -> Result<Vec<usize>, String> {
    let start_e = seed_edge(body, mesh, start)?;
    let end_e = seed_edge(body, mesh, end)?;
    if start_e == end_e {
        return Ok(vec![start_e]);
    }
    match rule {
        EdgeChainRule::Single => Err("chain between needs a rule that walks the model".into()),
        EdgeChainRule::FaceEdges => walk_on_face_loop(mesh, start_e, end_e, alt_path),
        EdgeChainRule::Tangent => {
            let walk = tangent_adjacency(mesh, body)?;
            shortest_path(&walk, start_e, end_e, alt_path)
        }
        _ => {
            let walk = vertex_adjacency(mesh, body);
            shortest_path(&walk, start_e, end_e, alt_path)
        }
    }
}

/// Face indices (and points) from `start` to `end` across shared edges.
pub fn face_chain_between(mb: &ModelBody, start: Vec3, end: Vec3, rule: FaceChainRule, alt_path: bool) -> Result<Vec<(usize, Vec3)>, String> {
    let a = crate::appearance::face_index_at(mb, start).ok_or_else(|| "no face at the start".to_string())?;
    let b = crate::appearance::face_index_at(mb, end).ok_or_else(|| "no face at the end".to_string())?;
    if a == b {
        return Ok(vec![(a, start)]);
    }
    if !matches!(rule, FaceChainRule::Single | FaceChainRule::Adjacent | FaceChainRule::Tangent) {
        return Err("chain between faces needs single, adjacent or tangent face rule".into());
    }
    let adj = face_adjacency(mb);
    let path = shortest_path(&adj, a, b, alt_path)?;
    let samples = crate::eval::face_samples(mb);
    Ok(path
        .into_iter()
        .map(|f| {
            let point = [start, end]
                .iter()
                .chain(samples.iter())
                .find(|p| crate::appearance::face_index_at(mb, **p) == Some(f))
                .copied()
                .unwrap_or(start);
            (f, point)
        })
        .collect())
}

fn seed_edge(body: &solidcraft_kernel::Body, mesh: &Mesh, p: Vec3) -> Result<usize, String> {
    let tol = (body.size() * 1e-3).max(1e-3);
    let (edge, _) = body
        .nearest_edge(p, tol)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "no edge near a chain-between seed".to_string())?;
    if mesh.edges.get(edge).is_none() {
        return Err("a chain-between seed edge no longer exists".into());
    }
    Ok(edge)
}

fn vertex_adjacency(mesh: &Mesh, body: &solidcraft_kernel::Body) -> Vec<Vec<usize>> {
    let n = mesh.edges.len();
    let mut adj = vec![Vec::new(); n];
    let tol = (body.size() * 1e-3).max(1e-3);
    let ends = |i: usize| -> Option<(Vec3, Vec3)> {
        let e = mesh.edges.get(i)?;
        Some((*e.first()?, *e.last()?))
    };
    for i in 0..n {
        let Some((a, b)) = ends(i) else { continue };
        for j in (i + 1)..n {
            let Some((c, d)) = ends(j) else { continue };
            if shares_vertex(a, b, c, d, tol) {
                adj[i].push(j);
                adj[j].push(i);
            }
        }
    }
    adj
}

fn tangent_adjacency(mesh: &Mesh, body: &solidcraft_kernel::Body) -> Result<Vec<Vec<usize>>, String> {
    let n = mesh.edges.len();
    let mut adj = vec![Vec::new(); n];
    let mids: Vec<Vec3> = mesh
        .edges
        .iter()
        .map(|ep| ep.iter().fold(Vec3::ZERO, |s, p| s + *p) / ep.len().max(1) as f64)
        .collect();
    let smooth = solidcraft_kernel::smooth_picks(body, &mids).map_err(|e| e.to_string())?;
    let tol = (body.size() * 1e-3).max(1e-3);
    let ends = |i: usize| -> Option<(Vec3, Vec3)> {
        let e = mesh.edges.get(i)?;
        Some((*e.first()?, *e.last()?))
    };
    for i in 0..n {
        if smooth.get(i).copied().unwrap_or(false) {
            continue;
        }
        let Some((a, b)) = ends(i) else { continue };
        for j in (i + 1)..n {
            if smooth.get(j).copied().unwrap_or(false) {
                continue;
            }
            let Some((c, d)) = ends(j) else { continue };
            if shares_vertex(a, b, c, d, tol) {
                adj[i].push(j);
                adj[j].push(i);
            }
        }
    }
    Ok(adj)
}

fn face_adjacency(mb: &ModelBody) -> Vec<Vec<usize>> {
    let mesh = mb.mesh();
    let n = mb.body.face_count();
    let mut adj = vec![Vec::new(); n];
    for (edge_idx, faces) in mesh.edge_faces.iter().enumerate() {
        let (Some(&a), Some(&b)) = (faces.first(), faces.get(1)) else { continue };
        if mesh.edges.get(edge_idx).is_none() {
            continue;
        }
        let a = a as usize;
        let b = b as usize;
        if a < n && b < n {
            if !adj[a].contains(&b) {
                adj[a].push(b);
            }
            if !adj[b].contains(&a) {
                adj[b].push(a);
            }
        }
    }
    adj
}

fn shares_vertex(a0: Vec3, a1: Vec3, b0: Vec3, b1: Vec3, tol: f64) -> bool {
    a0.dist(b0) <= tol || a0.dist(b1) <= tol || a1.dist(b0) <= tol || a1.dist(b1) <= tol
}

fn shortest_path(adj: &[Vec<usize>], start: usize, end: usize, alt_path: bool) -> Result<Vec<usize>, String> {
    if start >= adj.len() || end >= adj.len() {
        return Err("a chain-between seed is out of range".into());
    }
    let first = bfs(adj, start, end)?;
    if !alt_path {
        return Ok(first);
    }
    let second = bfs_excluding(adj, start, end, &first)?;
    Ok(second.unwrap_or(first))
}

fn bfs(adj: &[Vec<usize>], start: usize, end: usize) -> Result<Vec<usize>, String> {
    let mut queue = std::collections::VecDeque::from([start]);
    let mut prev = vec![None; adj.len()];
    let mut seen = vec![false; adj.len()];
    seen[start] = true;
    while let Some(node) = queue.pop_front() {
        if node == end {
            return Ok(reconstruct(&prev, end));
        }
        for &next in &adj[node] {
            if !seen[next] {
                seen[next] = true;
                prev[next] = Some(node);
                queue.push_back(next);
            }
        }
    }
    Err("no chain connects the start and end under the active rule".into())
}

fn bfs_excluding(adj: &[Vec<usize>], start: usize, end: usize, avoid: &[usize]) -> Result<Option<Vec<usize>>, String> {
    if avoid.len() < 2 {
        return Ok(None);
    }
    let ban = |a: usize, b: usize| avoid.windows(2).any(|w| w[0] == a && w[1] == b);
    let mut queue = std::collections::VecDeque::from([start]);
    let mut prev = vec![None; adj.len()];
    let mut seen = vec![false; adj.len()];
    seen[start] = true;
    while let Some(node) = queue.pop_front() {
        if node == end {
            let path = reconstruct(&prev, end);
            if path != avoid {
                return Ok(Some(path));
            }
            continue;
        }
        for &next in &adj[node] {
            if !seen[next] && !ban(node, next) {
                seen[next] = true;
                prev[next] = Some(node);
                queue.push_back(next);
            }
        }
    }
    Ok(None)
}

fn reconstruct(prev: &[Option<usize>], end: usize) -> Vec<usize> {
    let mut path = vec![end];
    let mut at = end;
    while let Some(p) = prev[at] {
        path.push(p);
        at = p;
    }
    path.reverse();
    path
}

fn walk_on_face_loop(mesh: &Mesh, start_e: usize, end_e: usize, alt_path: bool) -> Result<Vec<usize>, String> {
    let face = mesh
        .edge_faces
        .get(start_e)
        .and_then(|fs| fs.first().copied())
        .ok_or_else(|| "the start edge has no face".to_string())?;
    let loop_edges: Vec<usize> = mesh
        .face_edges(face)
        .into_iter()
        .filter(|&e| mesh.edges.get(e).is_some())
        .collect();
    if !loop_edges.contains(&start_e) || !loop_edges.contains(&end_e) {
        return Err("both seeds must lie on the same face loop".into());
    }
    let n = loop_edges.len();
    let Some(i0) = loop_edges.iter().position(|&e| e == start_e) else {
        return Err("the start edge is not on this face loop".into());
    };
    let Some(i1) = loop_edges.iter().position(|&e| e == end_e) else {
        return Err("the end edge is not on this face loop".into());
    };
    let mut forward = Vec::new();
    let mut i = i0;
    loop {
        forward.push(loop_edges[i]);
        if i == i1 {
            break;
        }
        i = (i + 1) % n;
    }
    let mut backward = Vec::new();
    i = i0;
    loop {
        backward.push(loop_edges[i]);
        if i == i1 {
            break;
        }
        i = (i + n - 1) % n;
    }
    Ok(if forward.len() == backward.len() {
        if alt_path { backward } else { forward }
    } else if alt_path {
        if forward.len() > backward.len() { forward } else { backward }
    } else if forward.len() < backward.len() {
        forward
    } else {
        backward
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_kernel::{box_solid, Body};

    fn top_rim_edge(mesh: &Mesh) -> (usize, Vec3) {
        for (i, e) in mesh.edges.iter().enumerate() {
            if e.len() >= 2 && (e[0].z - 10.0).abs() < 1e-6 && (e[1].z - 10.0).abs() < 1e-6 {
                return (i, (e[0] + e[1]) * 0.5);
            }
        }
        panic!("rim");
    }

    #[test]
    fn open_chain_between_two_rim_edges() {
        let body = Body::from(box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap());
        let mesh = body.mesh(&solidcraft_kernel::MeshTolerance::display(1.0)).unwrap();
        let (_, p0) = top_rim_edge(&mesh);
        let p1 = Vec3::new(10.0, 5.0, 10.0);
        let path = edge_chain_between(&mesh, &body, p0, p1, EdgeChainRule::Connected, EdgeChainOptions::default(), false).unwrap();
        assert!(path.len() >= 2);
        assert_eq!(*path.first().unwrap(), top_rim_edge(&mesh).0);
    }

    #[test]
    fn closed_loop_chain_between_can_flip() {
        let body = Body::from(box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap());
        let mesh = body.mesh(&solidcraft_kernel::MeshTolerance::display(1.0)).unwrap();
        let p0 = Vec3::new(0.0, 5.0, 10.0);
        let p1 = Vec3::new(10.0, 5.0, 10.0);
        let a = edge_chain_between(&mesh, &body, p0, p1, EdgeChainRule::FaceEdges, EdgeChainOptions::default(), false).unwrap();
        let b = edge_chain_between(&mesh, &body, p0, p1, EdgeChainRule::FaceEdges, EdgeChainOptions::default(), true).unwrap();
        assert_ne!(a, b);
        assert_eq!(a.len() + b.len(), 6);
    }

    #[test]
    fn face_chain_between_opposite_sides_of_a_box() {
        let body = Body::from(box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap());
        let mb = ModelBody::new("B".into(), body, 0);
        let path = face_chain_between(
            &mb,
            Vec3::new(10.0, 5.0, 5.0),
            Vec3::new(5.0, 10.0, 5.0),
            FaceChainRule::Adjacent,
            false,
        )
        .unwrap();
        assert!(path.len() >= 2, "expected at least start and end faces, got {path:?}");
    }
}