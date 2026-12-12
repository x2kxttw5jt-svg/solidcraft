//! Associative edge and curve chain rules (selection intent): a rule plus seed picks,
//! re-expanded on each feature evaluation instead of freezing every edge of the chain.

use serde::{Deserialize, Serialize};
use solidcraft_kernel::api::record::Vec3;

use crate::ModelBody;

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
    /// Sheet or thickening boundary edges (reserved: refused until it is made).
    SheetBoundary,
    /// Sketch region boundary curves on a body (reserved: refused until it is made).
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
    /// Reserved: Connected always stops where more than two edges meet, and a call that asks
    /// for this is refused.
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
    seeds: &[Vec3],
    rule: EdgeChainRule,
    options: EdgeChainOptions,
    path_style: bool,
) -> Result<Vec<Vec3>, String> {
    if seeds.is_empty() {
        return Err("the chain needs at least one seed edge".into());
    }
    let indices = expand_edge_indices(body, seeds, rule, options, path_style)?;
    solidcraft_kernel::edge_middles(body, &indices).map_err(|e| e.to_string())
}

/// Display edge indices for a chain, in walk order (kernel-only rules).
pub fn expand_edge_indices(
    body: &solidcraft_kernel::Body,
    seeds: &[Vec3],
    rule: EdgeChainRule,
    options: EdgeChainOptions,
    path_style: bool,
) -> Result<Vec<usize>, String> {
    let seed_edges = resolve_seed_edges(body, seeds)?;
    expand_edge_indices_from_seeds(body, &seed_edges, rule, options, path_style, None)
}

/// Like [`expand_edge_indices`], including rules that need a [`ModelBody`] (feature curves).
pub fn expand_edge_chain_on_model(
    mb: &ModelBody,
    seeds: &[Vec3],
    rule: EdgeChainRule,
    options: EdgeChainOptions,
    path_style: bool,
) -> Result<Vec<usize>, String> {
    let seed_edges = resolve_seed_edges(&mb.body, seeds)?;
    expand_edge_indices_from_seeds(&mb.body, &seed_edges, rule, options, path_style, Some(mb))
}

fn expand_edge_indices_from_seeds(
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
        EdgeChainRule::Adjacent => solidcraft_kernel::adjacent_edge_ring(body, seed_edges).map_err(|e| e.to_string()),
        EdgeChainRule::Tangent => {
            if path_style && !options.follow_fillet {
                solidcraft_kernel::curve_chain_of_edges(body, seed_edges, solidcraft_geom::TANGENT_CHAIN).map_err(|e| e.to_string())
            } else {
                let points = solidcraft_kernel::edge_middles(body, seed_edges).map_err(|e| e.to_string())?;
                solidcraft_kernel::tangent_chain_edges(body, &points).map_err(|e| e.to_string())
            }
        }
        EdgeChainRule::FaceEdges => solidcraft_kernel::face_loop_edges(body, seed_edges).map_err(|e| e.to_string()),
        EdgeChainRule::FeatureCurves => model.map(|mb| feature_curve_indices(mb, seed_edges)).unwrap_or_else(|| Ok(seed_edges.to_vec())),
        EdgeChainRule::SheetBoundary | EdgeChainRule::RegionBoundary => Err("the sheet and region boundary chain rules are not available yet".into()),
    }
}

fn resolve_seed_edges(body: &solidcraft_kernel::Body, seeds: &[Vec3]) -> Result<Vec<usize>, String> {
    let mut out = Vec::with_capacity(seeds.len());
    for &p in seeds {
        let edge = solidcraft_kernel::edge_at_pick(body, p).map_err(|e| e.to_string())?;
        if !out.contains(&edge) {
            out.push(edge);
        }
    }
    Ok(out)
}

fn feature_curve_indices(mb: &ModelBody, seeds: &[usize]) -> Result<Vec<usize>, String> {
    let made = edge_features(mb);
    let feature = seeds.first().and_then(|&i| made.get(i).copied().flatten());
    let Some(feature) = feature else {
        return Ok(seeds.to_vec());
    };
    let mut set = std::collections::BTreeSet::from_iter(seeds.iter().copied());
    set.extend(made.iter().enumerate().filter(|(_, f)| **f == Some(feature)).map(|(i, _)| i));
    Ok(set.into_iter().collect())
}

/// The feature that made each edge of `mb`, by its exact edge index: the latest of the features
/// that made the faces it bounds (by face name), as an edge comes into being with the later of
/// its faces: a hole's rim belongs to the hole, not to the plate whose top it cuts. `None` where
/// no face of the edge names a feature.
fn edge_features(mb: &ModelBody) -> Vec<Option<u64>> {
    let faces = crate::naming::face_names(mb);
    mb.body
        .edge_faces_and_points()
        .into_iter()
        .map(|(fs, _)| fs.iter().filter_map(|&f| faces.get(f as usize).and_then(|n| crate::persistent_name::made_by(n))).max())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_kernel::{box_solid, edge_at_pick, edge_middle};

    #[test]
    fn connected_chain_runs_along_a_box_rim() {
        let body = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let p = Vec3::new(5.0, 0.0, 10.0);
        let i = edge_at_pick(&body, p).unwrap();
        let connected = expand_edge_indices(&body, &[p], EdgeChainRule::Connected, EdgeChainOptions::default(), true).unwrap();
        assert_eq!(connected.len(), 4, "a rim edge runs on round one face's rim: {connected:?}");
        assert!(connected.contains(&i));
        let middles: Vec<Vec3> = connected.iter().map(|&e| edge_middle(&body, e).unwrap().unwrap()).collect();
        let on_top = middles.iter().all(|m| (m.z - 10.0).abs() < 1e-6);
        let on_front = middles.iter().all(|m| m.y.abs() < 1e-6);
        assert!(on_top || on_front, "the four edges keep to one face: {middles:?}");
        let adjacent = expand_edge_indices(&body, &[p], EdgeChainRule::Adjacent, EdgeChainOptions::default(), true).unwrap();
        assert!(adjacent.contains(&i));
        assert_eq!(adjacent.len(), 5, "a rim edge yields its two endpoints and every other edge at each: {adjacent:?}");
        let face_loop = expand_edge_indices(&body, &[p], EdgeChainRule::FaceEdges, EdgeChainOptions::default(), true).unwrap();
        assert!(face_loop.contains(&i));
        assert_eq!(face_loop.len(), 4, "{face_loop:?}");
        assert!(edge_middle(&body, i).unwrap().is_some());
    }

    /// On a block with rounded upright corners, a top edge runs on through each rounded corner
    /// (the least turn) round the whole top outline, and not down the corners' smooth edges.
    #[test]
    fn connected_runs_round_a_rounded_outline() {
        let block = box_solid(Vec3::ZERO, Vec3::new(20.0, 10.0, 10.0)).unwrap();
        let corners = [Vec3::new(0.0, 0.0, 5.0), Vec3::new(20.0, 0.0, 5.0), Vec3::new(20.0, 10.0, 5.0), Vec3::new(0.0, 10.0, 5.0)];
        let body = solidcraft_kernel::fillet(&block, &corners, 2.0).unwrap();
        let outline = expand_edge_indices(&body, &[Vec3::new(10.0, 0.0, 10.0)], EdgeChainRule::Connected, EdgeChainOptions::default(), true).unwrap();
        assert_eq!(outline.len(), 8, "four sides and four rounds: {outline:?}");
        for e in outline {
            let m = edge_middle(&body, e).unwrap().unwrap();
            assert!((m.z - 10.0).abs() < 1e-6, "edge {e} at {m:?} is not on the top outline");
        }
    }

    /// Feature curves takes the edges of the feature that made the picked edge, by exact
    /// topology and face names: a cut's rim gives only the cut's edges, not every edge that
    /// touches a face of the block it cuts (all of which once read as the block's).
    #[test]
    fn feature_curves_takes_the_edges_of_the_feature_that_made_the_pick() {
        use crate::{Document, Model};
        let mut doc = Document::new("feature curves");
        let block = doc
            .add_feature(
                serde_json::from_value(serde_json::json!({"type":"box","corner":["0","0","0"],"length":"20","width":"12","height":"10","operation":"new_body"})).unwrap(),
                Some("Block"),
            )
            .unwrap();
        doc.feature_mut(block).unwrap().body_names = vec!["Block".into()];
        let cut = doc
            .add_feature(
                serde_json::from_value(serde_json::json!({"type":"cylinder","base":["10","6","-1"],"axis":[0.0,0.0,1.0],"radius":"3","height":"12","operation":"cut"})).unwrap(),
                Some("Bore"),
            )
            .unwrap();
        doc.feature_mut(cut).unwrap().participants = vec!["Block".into()];
        let mut model = Model::new();
        model.evaluate(&doc);
        let state = model.state();
        let mb = state.body("Block").unwrap();
        let count = mb.body.edge_faces_and_points().len();
        let rule = |p: Vec3| expand_edge_chain_on_model(mb, &[p], EdgeChainRule::FeatureCurves, EdgeChainOptions::default(), false).unwrap();
        let block_edges = rule(Vec3::new(10.0, 0.0, 10.0));
        assert_eq!(block_edges.len(), 12, "the block's own twelve edges: {block_edges:?}");
        assert_eq!(rule(Vec3::new(20.0, 0.0, 5.0)), block_edges, "an upright edge of the block gives the same set");
        let rim = rule(Vec3::new(13.0, 6.0, 10.0));
        assert!(!rim.is_empty() && rim.iter().all(|e| !block_edges.contains(e)), "the bore's rim gives only the bore's edges: {rim:?}");
        assert_eq!(rim.len() + block_edges.len(), count, "every edge is the block's or the bore's");
    }
}
