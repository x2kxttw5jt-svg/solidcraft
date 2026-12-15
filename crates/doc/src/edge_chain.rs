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

/// The chain rules' angle tolerance when none is stored, in degrees ([`solidcraft_geom::TANGENT_CHAIN`]).
pub const CHAIN_ANGLE_DEFAULT: f64 = 2.0;
/// The angle tolerances a chain rule takes, in degrees.
pub const CHAIN_ANGLE_RANGE: std::ops::RangeInclusive<f64> = 0.1..=30.0;
/// The largest gap tolerance a chain rule takes, in mm.
pub const CHAIN_GAP_MAX: f64 = 1.0;

/// Whether `degrees` is an angle tolerance a chain rule takes; why not, if not.
pub fn check_chain_angle(degrees: f64) -> Result<(), String> {
    if degrees.is_finite() && CHAIN_ANGLE_RANGE.contains(&degrees) {
        Ok(())
    } else {
        Err(format!("a chain's angle tolerance must be {}° to {}°", CHAIN_ANGLE_RANGE.start(), CHAIN_ANGLE_RANGE.end()))
    }
}

/// Whether `mm` is a gap tolerance a chain rule takes; why not, if not.
pub fn check_chain_gap(mm: f64) -> Result<(), String> {
    if mm.is_finite() && mm > 0.0 && mm <= CHAIN_GAP_MAX {
        Ok(())
    } else {
        Err(format!("a chain's gap tolerance must be more than 0 mm and at most {CHAIN_GAP_MAX} mm"))
    }
}

/// Options that refine chain walking (stored with the rule).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, solidcraft_derive::Walk)]
pub struct EdgeChainOptions {
    /// Reserved: Connected always stops where more than two edges meet, and a call that asks
    /// for this is refused.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stop_at_intersection: bool,
    /// For [`EdgeChainRule::Tangent`]: include smooth seam and fillet edges in the walk (off:
    /// curve-style tangent chain only).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follow_fillet: bool,
    /// For Tangent and Connected: how far a joint may turn, in degrees, and still run on
    /// ([`CHAIN_ANGLE_RANGE`]); absent, [`CHAIN_ANGLE_DEFAULT`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_tolerance: Option<f64>,
    /// For Tangent and Connected: how far apart two edge ends may lie, in mm, and still meet
    /// (up to [`CHAIN_GAP_MAX`]); absent, only the ends the body joins meet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap_tolerance: Option<f64>,
}

impl EdgeChainOptions {
    pub fn is_default(&self) -> bool {
        !self.stop_at_intersection && !self.follow_fillet && self.angle_tolerance.is_none() && self.gap_tolerance.is_none()
    }

    /// The angle tolerance in radians.
    pub fn angle(&self) -> f64 {
        self.angle_tolerance.unwrap_or(CHAIN_ANGLE_DEFAULT).to_radians()
    }

    /// The walk's tolerance for the kernel.
    pub fn tolerance(&self) -> solidcraft_kernel::ChainTolerance {
        solidcraft_kernel::ChainTolerance { angle: self.angle(), gap: self.gap_tolerance }
    }

    /// Why these options cannot be used, if they cannot: a tolerance out of range (a hostile or
    /// hand-edited design).
    pub fn check(&self) -> Result<(), String> {
        self.angle_tolerance.map_or(Ok(()), check_chain_angle)?;
        self.gap_tolerance.map_or(Ok(()), check_chain_gap)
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
    options.check()?;
    let tol = options.tolerance();
    match rule {
        EdgeChainRule::Single => Ok(seed_edges.to_vec()),
        EdgeChainRule::Connected => solidcraft_kernel::connected_chain_of_edges_within(body, seed_edges, tol).map_err(|e| e.to_string()),
        EdgeChainRule::Adjacent => solidcraft_kernel::adjacent_edge_ring(body, seed_edges).map_err(|e| e.to_string()),
        EdgeChainRule::Tangent => {
            let walk = |seeds: &[usize]| -> solidcraft_kernel::Result<Vec<usize>> {
                if path_style && !options.follow_fillet {
                    solidcraft_kernel::curve_chain_of_edges(body, seeds, tol.angle)
                } else {
                    let points = solidcraft_kernel::edge_middles(body, seeds)?;
                    solidcraft_kernel::tangent_chain_edges_at(body, &points, tol.angle)
                }
            };
            let chain = walk(seed_edges).map_err(|e| e.to_string())?;
            solidcraft_kernel::bridge_chain_gaps(body, chain, tol, walk).map_err(|e| e.to_string())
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
pub(crate) mod tests {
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
                serde_json::from_value(
                    serde_json::json!({"type":"box","corner":["0","0","0"],"length":"20","width":"12","height":"10","operation":"new_body"}),
                )
                .unwrap(),
                Some("Block"),
            )
            .unwrap();
        doc.feature_mut(block).unwrap().body_names = vec!["Block".into()];
        let cut = doc
            .add_feature(
                serde_json::from_value(
                    serde_json::json!({"type":"cylinder","base":["10","6","-1"],"axis":[0.0,0.0,1.0],"radius":"3","height":"12","operation":"cut"}),
                )
                .unwrap(),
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

    /// A plate whose front bends by `kink` degrees at x = 10: its outline runs (0,0), (10,0),
    /// then 10 mm on at the bend, round to the back; 5 mm deep.
    pub(crate) fn kinked_plate(kink: f64) -> solidcraft_kernel::Body {
        use cad_values::{Loop2, Plane, Region2, Vec2};
        let (s, c) = cad_geom::det::DetMath::det_sin_cos(kink.to_radians());
        let outline =
            [Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0), Vec2::new(10.0 + 10.0 * c, 10.0 * s), Vec2::new(10.0 + 10.0 * c, 8.0), Vec2::new(0.0, 8.0)];
        solidcraft_kernel::extrude(&Plane::XY, &[Region2 { outer: Loop2::polygon(&outline), holes: vec![] }], 0.0, 5.0).unwrap().remove(0)
    }

    fn with_angle(deg: f64) -> EdgeChainOptions {
        EdgeChainOptions { angle_tolerance: Some(deg), ..Default::default() }
    }

    /// The Tangent rule's angle tolerance: a 3° bend stops the chain at the default 2° and is
    /// walked through at 5°, for paths (curve chain) and for blends (edge chain) alike.
    #[test]
    fn tangent_rule_walks_a_bend_within_its_angle_tolerance() {
        let body = kinked_plate(3.0);
        let seed = [Vec3::new(5.0, 0.0, 5.0)];
        for path_style in [true, false] {
            let at = |options| expand_edge_indices(&body, &seed, EdgeChainRule::Tangent, options, path_style).unwrap();
            assert_eq!(at(EdgeChainOptions::default()).len(), 1, "path {path_style}: a 3° bend stops the default");
            assert_eq!(at(with_angle(2.0)).len(), 1, "path {path_style}: a 3° bend stops 2°");
            let through = at(with_angle(5.0));
            assert_eq!(through.len(), 2, "path {path_style}: 5° runs on through the 3° bend: {through:?}");
            for e in through {
                let m = edge_middle(&body, e).unwrap().unwrap();
                assert!((m.z - 5.0).abs() < 1e-6, "edge {e} at {m:?} is not on the top front");
            }
        }
    }

    /// Two blocks 0.01 mm apart, end to end: their top front edges join across the gap only
    /// with a gap tolerance that spans it, for Tangent and Connected.
    #[test]
    fn a_gap_tolerance_joins_edges_whose_ends_do_not_quite_meet() {
        let a = box_solid(Vec3::ZERO, Vec3::new(10.0, 6.0, 5.0)).unwrap();
        let b = box_solid(Vec3::new(10.01, 0.0, 0.0), Vec3::new(20.01, 6.0, 5.0)).unwrap();
        let body = solidcraft_kernel::union_apart(&[a, b]).unwrap().unwrap();
        let seed = [Vec3::new(5.0, 0.0, 5.0)];
        let far = edge_at_pick(&body, Vec3::new(15.0, 0.0, 5.0)).unwrap();
        let gap = |mm| EdgeChainOptions { gap_tolerance: mm, ..Default::default() };
        for rule in [EdgeChainRule::Tangent, EdgeChainRule::Connected] {
            let apart = expand_edge_indices(&body, &seed, rule, gap(None), true).unwrap();
            assert!(!apart.contains(&far), "{rule:?}: no gap tolerance keeps the blocks apart: {apart:?}");
            let short = expand_edge_indices(&body, &seed, rule, gap(Some(0.005)), true).unwrap();
            assert!(!short.contains(&far), "{rule:?}: 0.005 mm does not span 0.01 mm: {short:?}");
            let joined = expand_edge_indices(&body, &seed, rule, gap(Some(0.02)), true).unwrap();
            assert!(joined.contains(&far), "{rule:?}: 0.02 mm spans the gap: {joined:?}");
        }
        let tangent = expand_edge_indices(&body, &seed, EdgeChainRule::Tangent, gap(Some(0.02)), false).unwrap();
        assert_eq!(tangent.len(), 2, "the two straight edges and nothing round the corners: {tangent:?}");
    }

    /// Tolerances out of range (hand-edited or hostile designs) are refused, never walked and
    /// never a panic; the defaults are stored as nothing.
    #[test]
    fn chain_tolerances_out_of_range_are_refused() {
        let body = kinked_plate(3.0);
        let seed = [Vec3::new(5.0, 0.0, 5.0)];
        for deg in [f64::NAN, f64::INFINITY, -2.0, 0.0, 0.05, 30.5, 1e300] {
            assert!(with_angle(deg).check().is_err(), "{deg}");
            assert!(expand_edge_indices(&body, &seed, EdgeChainRule::Tangent, with_angle(deg), false).is_err(), "{deg}");
            assert!(expand_edge_indices(&body, &seed, EdgeChainRule::Connected, with_angle(deg), true).is_err(), "{deg}");
        }
        for mm in [f64::NAN, -0.01, 0.0, 1.5, 1e300] {
            let o = EdgeChainOptions { gap_tolerance: Some(mm), ..Default::default() };
            assert!(o.check().is_err(), "{mm}");
            assert!(expand_edge_indices(&body, &seed, EdgeChainRule::Connected, o, true).is_err(), "{mm}");
        }
        for deg in [0.1, 2.0, 30.0] {
            assert!(with_angle(deg).check().is_ok(), "{deg}");
        }
        assert_eq!(serde_json::to_value(EdgeChainOptions::default()).unwrap(), serde_json::json!({}));
        let set = EdgeChainOptions { angle_tolerance: Some(5.0), gap_tolerance: Some(0.02), ..Default::default() };
        let v = serde_json::to_value(set).unwrap();
        assert_eq!(v, serde_json::json!({"angle_tolerance": 5.0, "gap_tolerance": 0.02}));
        assert_eq!(serde_json::from_value::<EdgeChainOptions>(v).unwrap(), set);
    }

    /// A design saves the tolerances only where they differ from the defaults, and reads them
    /// back unchanged.
    #[test]
    fn chain_tolerances_round_trip_through_a_saved_design() {
        use crate::Document;
        let mut doc = Document::new("tolerances");
        let block = serde_json::json!({"type":"box","corner":["0","0","0"],"length":"20","width":"12","height":"10","operation":"new_body"});
        doc.add_feature(serde_json::from_value(block).unwrap(), Some("Block")).unwrap();
        let fillet = |options| serde_json::json!({"type":"fillet","edges":[[10.0,0.0,10.0]],"radius":"1","edge_chain_rule":"tangent","edge_chain_options":options});
        let shell = serde_json::json!({"type":"shell","faces":[[10.0,6.0,10.0]],"thickness":"1","face_chain_rule":"tangent","face_chain_options":{"angle_tolerance":5.0}});
        let plain = serde_json::json!({"type":"shell","faces":[[10.0,6.0,10.0]],"thickness":"1","face_chain_rule":"tangent"});
        doc.add_feature(serde_json::from_value(fillet(serde_json::json!({"angle_tolerance":5.0,"gap_tolerance":0.02}))).unwrap(), Some("Round"))
            .unwrap();
        doc.add_feature(serde_json::from_value(fillet(serde_json::json!({}))).unwrap(), Some("Plain round")).unwrap();
        doc.add_feature(serde_json::from_value(shell).unwrap(), Some("Shell")).unwrap();
        doc.add_feature(serde_json::from_value(plain).unwrap(), Some("Plain shell")).unwrap();
        let saved = doc.to_json();
        assert_eq!(saved.matches("\"angle_tolerance\"").count(), 2, "{saved}");
        assert_eq!(saved.matches("\"gap_tolerance\"").count(), 1, "{saved}");
        assert_eq!(saved.matches("face_chain_options").count(), 1, "the default is not saved: {saved}");
        let back = Document::from_json(&saved).unwrap();
        let kinds = |d: &Document| d.features.iter().map(|f| f.kind.clone()).collect::<Vec<_>>();
        assert_eq!(kinds(&back), kinds(&doc));
        assert_eq!(back.to_json(), saved);
    }
}
