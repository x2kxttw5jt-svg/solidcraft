//! Topology walks for associative edge and face selection rules (no display meshes).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};

use solidcore_record::Vec3;

use crate::blend::smooth_picks;
use crate::curvature_comb::edge_middle;
use crate::{Body, KernelError, Result};

/// Edge index nearest `pick` on `body`, at a tolerance from the body's size.
pub fn edge_at_pick(body: &Body, pick: Vec3) -> Result<usize> {
    body.require_brep("an edge pick")?;
    if !pick.is_finite() {
        return Err(KernelError::Invalid("a chain seed is not a finite point".into()));
    }
    let tol = (body.size() * 1e-3).max(1e-3);
    let (edge, _) = body.nearest_edge(pick, tol)?.ok_or_else(|| KernelError::Invalid("no edge near a chain seed".into()))?;
    if edge >= body.record().edges.len() {
        return Err(KernelError::Invalid("a chain seed edge no longer exists".into()));
    }
    Ok(edge)
}

/// Middle point on each edge index, on the edge's own curve.
pub fn edge_middles(body: &Body, edges: &[usize]) -> Result<Vec<Vec3>> {
    edges.iter().map(|&e| edge_middle(body, e)?.ok_or_else(|| KernelError::Invalid("a seed edge no longer exists".into()))).collect()
}

/// Every seed edge plus each edge that shares a vertex with any seed (one ring).
pub fn adjacent_edge_ring(body: &Body, seeds: &[usize]) -> Result<Vec<usize>> {
    body.require_brep("an edge ring")?;
    let at = edges_at_vertices(body)?;
    let mut ring = BTreeSet::from_iter(seeds.iter().copied());
    for &seed in seeds {
        let Some(edge) = body.record().edges.get(seed) else {
            return Err(KernelError::Invalid("a seed edge reference".into()));
        };
        for v in edge.vertices {
            if let Some(edges) = at.get(&v) {
                for &e in edges {
                    ring.insert(e);
                }
            }
        }
    }
    Ok(order_with_seeds_first(seeds, ring))
}

/// Every edge of the face loop that contains a seed edge, starting at the first seed on that loop.
pub fn face_loop_edges(body: &Body, seeds: &[usize]) -> Result<Vec<usize>> {
    body.require_brep("a face edge loop")?;
    let topo = body.topology();
    let face = seeds
        .iter()
        .find_map(|&e| {
            let mut uses = topo.edge_uses(e)?;
            let u = uses.next()?;
            Some(u.face as usize)
        })
        .ok_or_else(|| KernelError::Invalid("the seed edge has no face".into()))?;
    let loops = topo.face_edge_loops(face).ok_or_else(|| KernelError::Invalid("the face has no edge loops".into()))?;
    let seed = seeds
        .iter()
        .copied()
        .find(|e| loops.iter().any(|lp| lp.iter().any(|(edge, _)| *edge as usize == *e)))
        .or_else(|| loops.first().and_then(|lp| lp.first().map(|(e, _)| *e as usize)))
        .ok_or_else(|| KernelError::Invalid("the face has no edges".into()))?;
    let mut edges: Vec<usize> = loops
        .into_iter()
        .find(|lp| lp.iter().any(|(e, _)| *e as usize == seed))
        .ok_or_else(|| KernelError::Invalid("the seed edge is not on this face loop".into()))?
        .into_iter()
        .map(|(e, _)| e as usize)
        .collect();
    if let Some(pos) = edges.iter().position(|&e| e == seed) {
        edges.rotate_left(pos);
    }
    Ok(edges)
}

/// Adjacency through shared vertices between all edges.
pub fn vertex_edge_adjacency(body: &Body, skip_smooth: bool) -> Result<Vec<Vec<usize>>> {
    body.require_brep("edge adjacency")?;
    let n = body.record().edges.len();
    let smooth = if skip_smooth { smooth_edges(body, n)? } else { vec![false; n] };
    let at = edges_at_vertices(body)?;
    let mut adj = vec![Vec::new(); n];
    for i in 0..n {
        if smooth[i] {
            continue;
        }
        let Some(edge) = body.record().edges.get(i) else { continue };
        for v in edge.vertices {
            let Some(neighbours) = at.get(&v) else { continue };
            for &j in neighbours {
                if i == j || smooth[j] || adj[i].contains(&j) {
                    continue;
                }
                adj[i].push(j);
            }
        }
    }
    Ok(adj)
}

/// Faces joined across manifold edges (each pair counted once).
pub fn face_adjacency(body: &Body) -> Vec<Vec<usize>> {
    let topo = body.topology();
    let n = topo.face_count();
    let mut adj = vec![Vec::new(); n];
    for e in 0..topo.edge_count() {
        let faces = topo.edge_faces(e);
        if faces.len() == 2 {
            let [a, b] = [faces[0], faces[1]];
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

/// The length of each edge of `body`, on its own curve. A body that is not an exact one counts
/// each edge as 1, so the shortest route is then the one with fewest edges.
pub fn edge_lengths(body: &Body) -> Result<Vec<f64>> {
    let n = body.record().edges.len();
    let Some(form) = body.ops_body() else { return Ok(vec![1.0; n]) };
    let (ops, order) = &*form;
    (0..n).map(|e| ops.edge_length(order, e, 1e-6).map_err(|err| KernelError::Failed(format!("an edge length: {err}")))).collect()
}

/// The shortest run of edges by length from edge `start` to edge `end` that walks through shared
/// vertices, using only the edges in `allowed` when given (the chain a rule makes from `start`).
/// `alt` takes the next shortest route that is not the first, where there is one: the other way
/// round a closed loop.
pub fn chain_between_edges(body: &Body, start: usize, end: usize, allowed: Option<&[usize]>, alt: bool) -> Result<Vec<usize>> {
    body.require_brep("a chain between edges")?;
    let n = body.record().edges.len();
    if start >= n || end >= n {
        return Err(KernelError::Invalid("a chain-between seed is out of range".into()));
    }
    if start == end {
        return Ok(vec![start]);
    }
    if let Some(allowed) = allowed
        && !allowed.contains(&end)
    {
        return Err(KernelError::Invalid("the end edge is not on the chain the rule makes from the start edge".into()));
    }
    let mut adj = vertex_edge_adjacency(body, false)?;
    if let Some(allowed) = allowed {
        let keep: BTreeSet<usize> = allowed.iter().copied().chain([start]).collect();
        for (i, next) in adj.iter_mut().enumerate() {
            if keep.contains(&i) {
                next.retain(|j| keep.contains(j));
            } else {
                next.clear();
            }
        }
    }
    shortest_path_by_weight(&adj, &edge_lengths(body)?, start, end, alt)
}

/// Shortest edge chain by length from `start_e` to `end_e` on one face loop (`alt_longer` takes
/// the other way round; where both are as long, `alt_longer` flips between them).
pub fn face_loop_chain_between(body: &Body, start_e: usize, end_e: usize, alt_longer: bool) -> Result<Vec<usize>> {
    body.require_brep("a face loop chain")?;
    let topo = body.topology();
    let face = topo
        .edge_uses(start_e)
        .and_then(|mut u| u.next().map(|x| x.face as usize))
        .ok_or_else(|| KernelError::Invalid("the start edge has no face".into()))?;
    let loops = topo.face_edge_loops(face).ok_or_else(|| KernelError::Invalid("the start edge has no face loop".into()))?;
    let loop_edges: Vec<usize> = loops
        .into_iter()
        .find(|lp| lp.iter().any(|(e, _)| *e as usize == start_e) && lp.iter().any(|(e, _)| *e as usize == end_e))
        .ok_or_else(|| KernelError::Invalid("both seeds must lie on the same face loop".into()))?
        .into_iter()
        .map(|(e, _)| e as usize)
        .collect();
    pick_loop_path(&loop_edges, &edge_lengths(body)?, start_e, end_e, alt_longer)
}

/// Shortest walk between edge indices on an adjacency graph (`alt` tries a second route).
pub fn shortest_edge_path(adj: &[Vec<usize>], start: usize, end: usize, alt: bool) -> Result<Vec<usize>> {
    if start >= adj.len() || end >= adj.len() {
        return Err(KernelError::Invalid("a chain-between seed is out of range".into()));
    }
    let first = bfs_path(adj, start, end)?;
    if !alt {
        return Ok(first);
    }
    Ok(bfs_path_avoiding(adj, start, end, &first)?.unwrap_or(first))
}

/// The walk from `start` to `end` on `adj` whose nodes' `weights` add up least (Dijkstra; ties go
/// to the lower index). `alt` takes the least walk that steps differently from the first.
fn shortest_path_by_weight(adj: &[Vec<usize>], weights: &[f64], start: usize, end: usize, alt: bool) -> Result<Vec<usize>> {
    let first = least_walk(adj, weights, start, end, &[])?
        .ok_or_else(|| KernelError::Invalid("no chain connects the start and end under the active rule".into()))?;
    if !alt || first.len() < 2 {
        return Ok(first);
    }
    Ok(least_walk(adj, weights, start, end, &first)?.filter(|other| *other != first).unwrap_or(first))
}

/// A weight in the queue: non-negative and finite, so its bits order as the number does.
fn weight_key(w: f64) -> u64 {
    w.max(0.0).to_bits()
}

fn least_walk(adj: &[Vec<usize>], weights: &[f64], start: usize, end: usize, avoid: &[usize]) -> Result<Option<Vec<usize>>> {
    if weights.len() != adj.len() || weights.iter().any(|w| !w.is_finite() || *w < 0.0) {
        return Err(KernelError::Invalid("an edge length is not a finite length".into()));
    }
    let banned = |a: usize, b: usize| avoid.windows(2).any(|w| w[0] == a && w[1] == b);
    let mut dist = vec![f64::INFINITY; adj.len()];
    let mut prev = vec![None; adj.len()];
    let mut queue = BinaryHeap::new();
    dist[start] = weights[start];
    queue.push(Reverse((weight_key(dist[start]), start)));
    while let Some(Reverse((key, node))) = queue.pop() {
        if key > weight_key(dist[node]) {
            continue;
        }
        if node == end {
            return Ok(Some(reconstruct_path(&prev, end)));
        }
        for &next in &adj[node] {
            if banned(node, next) {
                continue;
            }
            let d = dist[node] + weights[next];
            if d < dist[next] {
                dist[next] = d;
                prev[next] = Some(node);
                queue.push(Reverse((weight_key(d), next)));
            }
        }
    }
    Ok(None)
}

fn edges_at_vertices(body: &Body) -> Result<BTreeMap<u32, Vec<usize>>> {
    let mut at: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (e, edge) in body.record().edges.iter().enumerate() {
        for v in edge.vertices {
            at.entry(v).or_default().push(e);
        }
    }
    Ok(at)
}

fn smooth_edges(body: &Body, n: usize) -> Result<Vec<bool>> {
    let mut mids = Vec::new();
    let mut at = Vec::new();
    for e in 0..n {
        if let Ok(Some(mid)) = edge_middle(body, e) {
            mids.push(mid);
            at.push(e);
        }
    }
    let flags = smooth_picks(body, &mids)?;
    let mut smooth = vec![false; n];
    for (i, &e) in at.iter().enumerate() {
        smooth[e] = flags.get(i).copied().unwrap_or(false);
    }
    Ok(smooth)
}

fn order_with_seeds_first(seeds: &[usize], set: BTreeSet<usize>) -> Vec<usize> {
    let mut out = seeds.to_vec();
    for e in set {
        if !out.contains(&e) {
            out.push(e);
        }
    }
    out
}

fn pick_loop_path(loop_edges: &[usize], lengths: &[f64], start_e: usize, end_e: usize, alt_path: bool) -> Result<Vec<usize>> {
    let n = loop_edges.len();
    let i0 = loop_edges.iter().position(|&e| e == start_e).ok_or_else(|| KernelError::Invalid("the start edge is not on this face loop".into()))?;
    let i1 = loop_edges.iter().position(|&e| e == end_e).ok_or_else(|| KernelError::Invalid("the end edge is not on this face loop".into()))?;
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
    let long = |path: &[usize]| path.iter().map(|&e| lengths.get(e).copied().unwrap_or(1.0)).sum::<f64>();
    let (f, b) = (long(&forward), long(&backward));
    let tied = (f - b).abs() <= 1e-9 * f.max(b).max(1.0);
    Ok(if tied {
        if alt_path { backward } else { forward }
    } else if (f < b) != alt_path {
        forward
    } else {
        backward
    })
}

fn bfs_path(adj: &[Vec<usize>], start: usize, end: usize) -> Result<Vec<usize>> {
    let mut queue = VecDeque::from([start]);
    let mut prev = vec![None; adj.len()];
    let mut seen = vec![false; adj.len()];
    seen[start] = true;
    while let Some(node) = queue.pop_front() {
        if node == end {
            return Ok(reconstruct_path(&prev, end));
        }
        for &next in &adj[node] {
            if !seen[next] {
                seen[next] = true;
                prev[next] = Some(node);
                queue.push_back(next);
            }
        }
    }
    Err(KernelError::Invalid("no chain connects the start and end under the active rule".into()))
}

fn bfs_path_avoiding(adj: &[Vec<usize>], start: usize, end: usize, avoid: &[usize]) -> Result<Option<Vec<usize>>> {
    if avoid.len() < 2 {
        return Ok(None);
    }
    let ban = |a: usize, b: usize| avoid.windows(2).any(|w| w[0] == a && w[1] == b);
    let mut queue = VecDeque::from([start]);
    let mut prev = vec![None; adj.len()];
    let mut seen = vec![false; adj.len()];
    seen[start] = true;
    while let Some(node) = queue.pop_front() {
        if node == end {
            let path = reconstruct_path(&prev, end);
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

fn reconstruct_path(prev: &[Option<usize>], end: usize) -> Vec<usize> {
    let mut path = vec![end];
    let mut at = end;
    while let Some(p) = prev[at] {
        path.push(p);
        at = p;
    }
    path.reverse();
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::box_solid;

    /// On a 30 × 10 box top, from the left short edge to the right one: both ways round are as
    /// long. From a long edge to a short one, the short way is one long edge less.
    #[test]
    fn chain_between_takes_the_shortest_way_by_length() {
        let body = box_solid(Vec3::ZERO, Vec3::new(30.0, 10.0, 10.0)).unwrap();
        let e = |x: f64, y: f64| edge_at_pick(&body, Vec3::new(x, y, 10.0)).unwrap();
        let (left, right, front, back) = (e(0.0, 5.0), e(30.0, 5.0), e(15.0, 0.0), e(15.0, 10.0));
        let top: Vec<usize> = vec![left, right, front, back];
        let a = chain_between_edges(&body, left, right, Some(&top), false).unwrap();
        let b = chain_between_edges(&body, left, right, Some(&top), true).unwrap();
        assert_eq!(a.len(), 3);
        assert_eq!(b.len(), 3);
        assert_ne!(a, b, "the other way round");
        let short = chain_between_edges(&body, front, left, Some(&top), false).unwrap();
        assert_eq!(short, vec![front, left]);
        let long = chain_between_edges(&body, front, left, Some(&top), true).unwrap();
        assert_eq!(long, vec![front, right, back, left]);
        let upright = edge_at_pick(&body, Vec3::new(0.0, 0.0, 5.0)).unwrap();
        assert!(chain_between_edges(&body, left, upright, Some(&top), false).is_err(), "an end off the chain");
    }

    #[test]
    fn face_loop_chain_between_can_flip_on_a_box() {
        let body = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let start = edge_at_pick(&body, Vec3::new(0.0, 5.0, 10.0)).unwrap();
        let end = edge_at_pick(&body, Vec3::new(10.0, 5.0, 10.0)).unwrap();
        let a = face_loop_chain_between(&body, start, end, false).unwrap();
        let b = face_loop_chain_between(&body, start, end, true).unwrap();
        assert_ne!(a, b);
        assert_eq!(a.len() + b.len(), 6);
    }
}
