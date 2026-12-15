//! Chain between: shortest paths between two seed picks on a body.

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
    #[serde(default, skip_serializing_if = "crate::FaceChainOptions::is_default")]
    pub options: crate::FaceChainOptions,
    #[serde(default, skip_serializing_if = "ChainBetweenSide::is_default")]
    pub side: ChainBetweenSide,
}

impl FaceChainBetween {
    /// The faces of this run on `mb` ([`face_chain_between_with`]).
    pub fn chain(&self, mb: &ModelBody) -> Result<Vec<(usize, Vec3)>, String> {
        face_chain_between_with(mb, *self.start, *self.end, self.rule, self.options, self.side.alt_path)
    }
}

/// Edge indices along the shortest walk by length from `start` to `end` under `rule`: round
/// the face loop with `face_edges`, along the start's tangent chain with `tangent` (with
/// `options.follow_fillet` as the tangent rule takes it), through any shared vertex with
/// `connected` or `adjacent`. `single` and `feature_curves` have no walk of their own, so they
/// route as `connected` does: the picks name both ends, and the route joins them. The sheet and
/// region boundary rules are refused.
pub fn edge_chain_between(
    body: &solidcraft_kernel::Body,
    start: Vec3,
    end: Vec3,
    rule: EdgeChainRule,
    options: EdgeChainOptions,
    alt_path: bool,
) -> Result<Vec<usize>, String> {
    let start_e = solidcraft_kernel::edge_at_pick(body, start).map_err(|e| e.to_string())?;
    let end_e = solidcraft_kernel::edge_at_pick(body, end).map_err(|e| e.to_string())?;
    if start_e == end_e {
        return Ok(vec![start_e]);
    }
    let allowed = match rule {
        EdgeChainRule::FaceEdges => {
            return solidcraft_kernel::face_loop_chain_between(body, start_e, end_e, alt_path).map_err(|e| e.to_string());
        }
        EdgeChainRule::Tangent => Some(crate::edge_chain::expand_edge_indices(body, &[start], rule, options, true)?),
        EdgeChainRule::Connected | EdgeChainRule::Adjacent | EdgeChainRule::Single | EdgeChainRule::FeatureCurves => None,
        EdgeChainRule::SheetBoundary | EdgeChainRule::RegionBoundary => {
            return Err("chain between does not take the sheet or region boundary rule".into());
        }
    };
    solidcraft_kernel::chain_between_edges(body, start_e, end_e, allowed.as_deref(), alt_path).map_err(|e| e.to_string())
}

/// Face indices (and points) from `start` to `end` across shared edges.
pub fn face_chain_between(mb: &ModelBody, start: Vec3, end: Vec3, rule: FaceChainRule, alt_path: bool) -> Result<Vec<(usize, Vec3)>, String> {
    face_chain_between_with(mb, start, end, rule, crate::FaceChainOptions::default(), alt_path)
}

/// [`face_chain_between`] with the rule's options: a Tangent run with an angle tolerance keeps
/// to the faces joined to the start within that angle (exact faces); without one, as before, it
/// may cross any shared edge.
pub fn face_chain_between_with(
    mb: &ModelBody,
    start: Vec3,
    end: Vec3,
    rule: FaceChainRule,
    options: crate::FaceChainOptions,
    alt_path: bool,
) -> Result<Vec<(usize, Vec3)>, String> {
    options.check()?;
    let a = crate::appearance::face_index_at(mb, start).ok_or_else(|| "no face at the start".to_string())?;
    let b = crate::appearance::face_index_at(mb, end).ok_or_else(|| "no face at the end".to_string())?;
    if a == b {
        return Ok(vec![(a, start)]);
    }
    if !matches!(rule, FaceChainRule::Single | FaceChainRule::Adjacent | FaceChainRule::Tangent) {
        return Err("chain between faces needs single, adjacent or tangent face rule".into());
    }
    let mut adj = solidcraft_kernel::face_adjacency(&mb.body);
    if let (FaceChainRule::Tangent, Some(degrees)) = (rule, options.angle_tolerance) {
        let ring: std::collections::BTreeSet<usize> =
            solidcraft_kernel::tangent_face_chain_of_faces(&mb.body, &[a], degrees.to_radians()).map_err(|e| e.to_string())?.into_iter().collect();
        if !ring.contains(&b) {
            return Err("no faces joined within the angle tolerance run from the start to the end".into());
        }
        for (f, next) in adj.iter_mut().enumerate() {
            if ring.contains(&f) {
                next.retain(|g| ring.contains(g));
            } else {
                next.clear();
            }
        }
    }
    let path = solidcraft_kernel::shortest_edge_path(&adj, a, b, alt_path).map_err(|e| e.to_string())?;
    let samples = crate::eval::face_samples(mb);
    Ok(path
        .into_iter()
        .map(|f| {
            let point =
                [start, end].iter().chain(samples.iter()).find(|p| crate::appearance::face_index_at(mb, **p) == Some(f)).copied().unwrap_or(start);
            (f, point)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_kernel::{Body, box_solid, edge_at_pick};

    fn top_rim_pick(body: &Body) -> Vec3 {
        let z = Vec3::new(5.0, 5.0, 10.0);
        let e = edge_at_pick(body, z).unwrap();
        solidcraft_kernel::edge_middle(body, e).unwrap().unwrap()
    }

    #[test]
    fn open_chain_between_two_rim_edges() {
        let body = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let p0 = top_rim_pick(&body);
        let p1 = Vec3::new(10.0, 5.0, 10.0);
        let path = edge_chain_between(&body, p0, p1, EdgeChainRule::Connected, EdgeChainOptions::default(), false).unwrap();
        assert!(path.len() >= 2);
        assert_eq!(*path.first().unwrap(), edge_at_pick(&body, p0).unwrap());
    }

    /// Single and Feature curves have no walk of their own, so Chain between routes them as
    /// Connected does instead of giving nothing.
    #[test]
    fn single_and_feature_curves_route_like_connected() {
        let body = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let p0 = top_rim_pick(&body);
        let p1 = Vec3::new(10.0, 5.0, 10.0);
        let route = |rule| edge_chain_between(&body, p0, p1, rule, EdgeChainOptions::default(), false).unwrap();
        let connected = route(EdgeChainRule::Connected);
        assert_eq!(route(EdgeChainRule::Single), connected);
        assert_eq!(route(EdgeChainRule::FeatureCurves), connected);
        assert!(edge_chain_between(&body, p0, p1, EdgeChainRule::SheetBoundary, EdgeChainOptions::default(), false).is_err());
    }

    #[test]
    fn closed_loop_chain_between_can_flip() {
        let body = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let p0 = Vec3::new(0.0, 5.0, 10.0);
        let p1 = Vec3::new(10.0, 5.0, 10.0);
        let a = edge_chain_between(&body, p0, p1, EdgeChainRule::FaceEdges, EdgeChainOptions::default(), false).unwrap();
        let b = edge_chain_between(&body, p0, p1, EdgeChainRule::FaceEdges, EdgeChainOptions::default(), true).unwrap();
        assert_ne!(a, b);
        assert_eq!(a.len() + b.len(), 6);
    }

    #[test]
    fn face_chain_between_opposite_sides_of_a_box() {
        let body = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let mb = ModelBody::new("B".into(), body, 0);
        let path = face_chain_between(&mb, Vec3::new(10.0, 5.0, 5.0), Vec3::new(5.0, 10.0, 5.0), FaceChainRule::Adjacent, false).unwrap();
        assert!(path.len() >= 2, "expected at least start and end faces, got {path:?}");
    }
}
