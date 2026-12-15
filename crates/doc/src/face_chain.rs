//! Associative face selection rules (face rule): seed face picks re-expand on rebuild.

use serde::{Deserialize, Serialize};
use solidcraft_kernel::api::record::Vec3;

use crate::ModelBody;

/// How face picks propagate from seeds on a body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, solidcraft_derive::Walk)]
#[serde(rename_all = "snake_case")]
pub enum FaceChainRule {
    #[default]
    Single,
    /// Every face joined smoothly to a seed across tangent edges.
    Tangent,
    /// Each seed plus every face that shares an edge with it (one ring, not a tangent walk).
    Adjacent,
    /// Every face the same feature made as a seed (persistent face names).
    Feature,
    /// Every face of the body the seeds lie on.
    Body,
}

impl FaceChainRule {
    pub fn is_associative(self) -> bool {
        !matches!(self, FaceChainRule::Single)
    }

    pub fn from_tangent_chain(on: bool) -> Self {
        if on { FaceChainRule::Tangent } else { FaceChainRule::Single }
    }
}

/// Options that refine a face rule (stored with the rule).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, solidcraft_derive::Walk)]
pub struct FaceChainOptions {
    /// For Tangent: how far two faces may meet off tangent, in degrees, and still join the
    /// chain ([`crate::edge_chain::CHAIN_ANGLE_RANGE`]); absent, the 2° the rule has always used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_tolerance: Option<f64>,
}

impl FaceChainOptions {
    pub fn is_default(&self) -> bool {
        self.angle_tolerance.is_none()
    }

    /// Why these options cannot be used, if they cannot: an angle out of range.
    pub fn check(&self) -> Result<(), String> {
        self.angle_tolerance.map_or(Ok(()), crate::edge_chain::check_chain_angle)
    }
}

/// Face index and a point on it, one row per face.
pub fn expand_face_chain(mb: &ModelBody, seeds: &[Vec3], rule: FaceChainRule) -> Result<Vec<(usize, Vec3)>, String> {
    expand_face_chain_with(mb, seeds, rule, FaceChainOptions::default())
}

/// [`expand_face_chain`] with the rule's options. A Tangent rule with an angle tolerance walks
/// the body's exact faces ([`solidcraft_kernel::tangent_face_chain_of_faces`]); without one it
/// keeps the walk it has always made, so a design saved before tolerances opens unchanged.
pub fn expand_face_chain_with(mb: &ModelBody, seeds: &[Vec3], rule: FaceChainRule, options: FaceChainOptions) -> Result<Vec<(usize, Vec3)>, String> {
    if seeds.is_empty() {
        return Err("the face chain needs at least one seed".into());
    }
    options.check()?;
    match rule {
        FaceChainRule::Single => single_faces(mb, seeds),
        FaceChainRule::Tangent => match options.angle_tolerance {
            None => Ok(crate::tangent_face_chain(mb, seeds)),
            Some(degrees) => {
                let picked: Vec<usize> = single_faces(mb, seeds)?.into_iter().map(|(f, _)| f).collect();
                let faces = solidcraft_kernel::tangent_face_chain_of_faces(&mb.body, &picked, degrees.to_radians()).map_err(|e| e.to_string())?;
                order_faces(mb, seeds, &faces.into_iter().collect())
            }
        },
        FaceChainRule::Adjacent => adjacent_faces(mb, seeds),
        FaceChainRule::Feature => feature_faces(mb, seeds),
        FaceChainRule::Body => body_faces(mb, seeds),
    }
}

fn face_at(mb: &ModelBody, p: Vec3) -> Result<usize, String> {
    if !p.is_finite() {
        return Err("a face seed is not a finite point".into());
    }
    crate::appearance::face_index_at(mb, p).ok_or_else(|| "no face near a seed".to_string())
}

fn single_faces(mb: &ModelBody, seeds: &[Vec3]) -> Result<Vec<(usize, Vec3)>, String> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for &p in seeds {
        let f = face_at(mb, p)?;
        if seen.insert(f) {
            out.push((f, p));
        }
    }
    Ok(out)
}

fn adjacent_faces(mb: &ModelBody, seeds: &[Vec3]) -> Result<Vec<(usize, Vec3)>, String> {
    let seed_faces = single_faces(mb, seeds)?;
    let mut ring: std::collections::BTreeSet<usize> = seed_faces.iter().map(|(f, _)| *f).collect();
    let topo = mb.body.topology();
    for seed in ring.clone() {
        for e in 0..topo.edge_count() {
            let faces = topo.edge_faces(e);
            if faces.len() != 2 {
                continue;
            }
            let other = if faces[0] == seed {
                faces[1]
            } else if faces[1] == seed {
                faces[0]
            } else {
                continue;
            };
            ring.insert(other);
        }
    }
    order_faces(mb, seeds, &ring)
}

fn feature_faces(mb: &ModelBody, seeds: &[Vec3]) -> Result<Vec<(usize, Vec3)>, String> {
    let names = crate::naming::face_names(mb);
    let seed_faces = single_faces(mb, seeds)?;
    let feature = seed_faces.first().and_then(|(i, _)| names.get(*i)).and_then(|n| crate::persistent_name::made_by(n));
    let Some(feature) = feature else {
        return Ok(seed_faces);
    };
    let mut set = std::collections::BTreeSet::new();
    for (i, name) in names.iter().enumerate() {
        if crate::persistent_name::made_by(name) == Some(feature) {
            set.insert(i);
        }
    }
    for (f, _) in &seed_faces {
        set.insert(*f);
    }
    order_faces(mb, seeds, &set)
}

fn body_faces(mb: &ModelBody, seeds: &[Vec3]) -> Result<Vec<(usize, Vec3)>, String> {
    let count = mb.body.face_count();
    let set: std::collections::BTreeSet<usize> = (0..count).collect();
    order_faces(mb, seeds, &set)
}

fn order_faces(mb: &ModelBody, seeds: &[Vec3], faces: &std::collections::BTreeSet<usize>) -> Result<Vec<(usize, Vec3)>, String> {
    let samples = crate::eval::face_samples(mb);
    let mut out = Vec::new();
    for &f in faces {
        let point = seeds
            .iter()
            .chain(samples.iter())
            .find(|p| face_at(mb, **p).ok() == Some(f))
            .copied()
            .ok_or_else(|| "a face in the chain no longer exists".to_string())?;
        out.push((f, point));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcraft_kernel::box_solid;

    #[test]
    fn adjacent_face_ring_on_a_box_corner() {
        let body = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let mb = ModelBody::new("B".into(), body, 0);
        let p = Vec3::new(5.0, 0.0, 10.0);
        let f = face_at(&mb, p).unwrap();
        let adjacent = expand_face_chain(&mb, &[p], FaceChainRule::Adjacent).unwrap();
        assert!(adjacent.iter().any(|(fi, _)| *fi == f));
        assert_eq!(adjacent.len(), 5, "{adjacent:?}");
    }

    #[test]
    fn tangent_rule_matches_legacy_shell_chain() {
        let body = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let mb = ModelBody::new("B".into(), body, 0);
        let p = Vec3::new(5.0, 0.0, 10.0);
        let tangent = expand_face_chain(&mb, &[p], FaceChainRule::Tangent).unwrap();
        let legacy = crate::tangent_face_chain(&mb, &[p]);
        assert_eq!(tangent.len(), legacy.len());
    }

    #[test]
    fn body_rule_opens_every_face() {
        let body = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let mb = ModelBody::new("B".into(), body, 0);
        let p = Vec3::new(5.0, 0.0, 10.0);
        let all = expand_face_chain(&mb, &[p], FaceChainRule::Body).unwrap();
        assert_eq!(all.len(), mb.body.face_count());
    }

    /// The Tangent face rule's angle tolerance: the two front faces of a plate bent by 3° chain
    /// at 5° and not at 2°; a value out of range is refused.
    #[test]
    fn tangent_face_rule_walks_a_bend_within_its_angle_tolerance() {
        let mb = ModelBody::new("Plate".into(), crate::edge_chain::tests::kinked_plate(3.0), 0);
        let p = Vec3::new(5.0, 0.0, 2.5);
        let at = |deg: f64| expand_face_chain_with(&mb, &[p], FaceChainRule::Tangent, FaceChainOptions { angle_tolerance: Some(deg) });
        assert_eq!(at(2.0).unwrap().len(), 1);
        assert_eq!(at(5.0).unwrap().len(), 2);
        assert_eq!(expand_face_chain(&mb, &[p], FaceChainRule::Tangent).unwrap().len(), 1, "the default stops at the bend");
        for deg in [f64::NAN, -1.0, 0.0, 31.0, 1e300] {
            assert!(at(deg).is_err(), "{deg}");
        }
    }
}
