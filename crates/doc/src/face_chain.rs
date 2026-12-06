//! Associative face selection rules (NX-style face rule): seed face picks re-expand on rebuild.

use serde::{Deserialize, Serialize};
use solidcore_record::Vec3;
use solidcraft_geom::Mesh;

use crate::ModelBody;
use crate::persistent_name;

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

/// Face index and a point on it, one row per face.
pub fn expand_face_chain(mb: &ModelBody, seeds: &[Vec3], rule: FaceChainRule) -> Result<Vec<(usize, Vec3)>, String> {
    if seeds.is_empty() {
        return Err("the face chain needs at least one seed".into());
    }
    match rule {
        FaceChainRule::Single => single_faces(mb, seeds),
        FaceChainRule::Tangent => Ok(crate::tangent_face_chain(mb, seeds)),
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
    let mesh = mb.mesh();
    let seed_faces = single_faces(mb, seeds)?;
    let mut ring: std::collections::BTreeSet<usize> = seed_faces.iter().map(|(f, _)| *f).collect();
    let seeds_in_ring: Vec<usize> = ring.iter().copied().collect();
    for seed in seeds_in_ring {
        for (edge_idx, edge_faces) in mesh.edge_faces.iter().enumerate() {
            let (Some(&a), Some(&b)) = (edge_faces.first(), edge_faces.get(1)) else { continue };
            let other = if a as usize == seed {
                b as usize
            } else if b as usize == seed {
                a as usize
            } else {
                continue;
            };
            if mesh.edges.get(edge_idx).is_some() {
                ring.insert(other);
            }
        }
    }
    order_faces(mb, seeds, &ring)
}

fn feature_faces(mb: &ModelBody, seeds: &[Vec3]) -> Result<Vec<(usize, Vec3)>, String> {
    let names = crate::naming::face_names(mb);
    let seed_faces = single_faces(mb, seeds)?;
    let feature = seed_faces
        .first()
        .and_then(|(i, _)| names.get(*i))
        .and_then(|n| crate::persistent_name::made_by(n));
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
    use solidcraft_kernel::{box_solid, Body};

    #[test]
    fn adjacent_face_ring_on_a_box_corner() {
        let body = Body::from(box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap());
        let mb = ModelBody::new("B".into(), body, 0);
        let mesh = mb.mesh();
        let mut seed = None;
        for (i, e) in mesh.edges.iter().enumerate() {
            if e.len() >= 2 && (e[0].z - 10.0).abs() < 1e-6 && (e[1].z - 10.0).abs() < 1e-6 {
                seed = Some((i, (e[0] + e[1]) * 0.5));
                break;
            }
        }
        let (_, p) = seed.expect("rim");
        let f = face_at(&mb, p).unwrap();
        let adjacent = expand_face_chain(&mb, &[p], FaceChainRule::Adjacent).unwrap();
        assert!(adjacent.iter().any(|(fi, _)| *fi == f));
        assert_eq!(adjacent.len(), 5, "{adjacent:?}");
    }

    #[test]
    fn tangent_rule_matches_legacy_shell_chain() {
        let body = Body::from(box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap());
        let mb = ModelBody::new("B".into(), body, 0);
        let p = Vec3::new(5.0, 0.0, 10.0);
        let tangent = expand_face_chain(&mb, &[p], FaceChainRule::Tangent).unwrap();
        let legacy = crate::tangent_face_chain(&mb, &[p]);
        assert_eq!(tangent.len(), legacy.len());
    }

    #[test]
    fn body_rule_opens_every_face() {
        let body = Body::from(box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap());
        let mb = ModelBody::new("B".into(), body, 0);
        let p = Vec3::new(5.0, 0.0, 10.0);
        let all = expand_face_chain(&mb, &[p], FaceChainRule::Body).unwrap();
        assert_eq!(all.len(), mb.body.face_count());
    }
}