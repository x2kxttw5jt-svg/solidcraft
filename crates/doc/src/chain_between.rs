//! NX-style chain-between: shortest paths between two seed picks on a body.

use serde::{Deserialize, Serialize};
use solidcraft_kernel::api::record::Vec3;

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
    body: &solidcraft_kernel::Body,
    start: Vec3,
    end: Vec3,
    rule: EdgeChainRule,
    _options: EdgeChainOptions,
    alt_path: bool,
) -> Result<Vec<usize>, String> {
    let start_e = solidcraft_kernel::edge_at_pick(body, start).map_err(|e| e.to_string())?;
    let end_e = solidcraft_kernel::edge_at_pick(body, end).map_err(|e| e.to_string())?;
    if start_e == end_e {
        return Ok(vec![start_e]);
    }
    match rule {
        EdgeChainRule::Single => Err("chain between needs a rule that walks the model".into()),
        EdgeChainRule::FaceEdges => solidcraft_kernel::face_loop_chain_between(body, start_e, end_e, alt_path).map_err(|e| e.to_string()),
        EdgeChainRule::Tangent => {
            let walk = solidcraft_kernel::corner_edge_adjacency(body).map_err(|e| e.to_string())?;
            solidcraft_kernel::shortest_edge_path(&walk, start_e, end_e, alt_path).map_err(|e| e.to_string())
        }
        _ => {
            let walk = solidcraft_kernel::vertex_edge_adjacency(body, false).map_err(|e| e.to_string())?;
            solidcraft_kernel::shortest_edge_path(&walk, start_e, end_e, alt_path).map_err(|e| e.to_string())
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
    let adj = solidcraft_kernel::face_adjacency(&mb.body);
    let path = solidcraft_kernel::shortest_edge_path(&adj, a, b, alt_path).map_err(|e| e.to_string())?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_kernel::{box_solid, edge_at_pick, Body};

    fn top_rim_pick(body: &Body) -> Vec3 {
        let z = Vec3::new(5.0, 5.0, 10.0);
        let e = edge_at_pick(body, z).unwrap();
        solidcraft_kernel::edge_middle(body, e).unwrap().unwrap()
    }

    #[test]
    fn open_chain_between_two_rim_edges() {
        let body = Body::from(box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap());
        let p0 = top_rim_pick(&body);
        let p1 = Vec3::new(10.0, 5.0, 10.0);
        let path = edge_chain_between(&body, p0, p1, EdgeChainRule::Connected, EdgeChainOptions::default(), false).unwrap();
        assert!(path.len() >= 2);
        assert_eq!(*path.first().unwrap(), edge_at_pick(&body, p0).unwrap());
    }

    #[test]
    fn closed_loop_chain_between_can_flip() {
        let body = Body::from(box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap());
        let p0 = Vec3::new(0.0, 5.0, 10.0);
        let p1 = Vec3::new(10.0, 5.0, 10.0);
        let a = edge_chain_between(&body, p0, p1, EdgeChainRule::FaceEdges, EdgeChainOptions::default(), false).unwrap();
        let b = edge_chain_between(&body, p0, p1, EdgeChainRule::FaceEdges, EdgeChainOptions::default(), true).unwrap();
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