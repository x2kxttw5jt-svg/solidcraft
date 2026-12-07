//! Shared curve projection settings for **Project Curve** (timeline, model-space output) and
//! **Split Face** model/sketch curve tools. Evaluation and kernel wiring are not here yet;
//! both features should call into the same solver once implemented.

use serde::{Deserialize, Serialize};

use crate::construct::GeoRef;
use crate::Dir;

/// How curves are swept or dropped onto targets before trimming to face boundaries.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum CurveProjectionDirection {
    /// Along the face normal at each point on the target (default for planar faces).
    #[default]
    AlongFaceNormal,
    /// Along a fixed direction: edge tangent, axis, plane normal, world axis, or explicit vector.
    AlongVector {
        direction: Dir,
    },
    /// From each curve sample toward one construction point.
    TowardPoint {
        point: GeoRef,
    },
    /// Shortest path from each sample to the target surface (not a fixed sweep direction).
    ClosestPoint,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionHitPolicy {
    /// When several intersections occur along the ray, keep the one nearest the source curve.
    #[default]
    Closest,
    /// Keep the first hit along the forward direction only.
    FirstAlongDirection,
}

/// Options shared by project-curve features and split-face curve projection.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CurveProjectionOptions {
    pub direction: CurveProjectionDirection,
    /// Project both along `direction` and its opposite (where the mode supports a ray).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub both_directions: bool,
    #[serde(default)]
    pub hit_policy: ProjectionHitPolicy,
}

/// Pick one intersection distance when `both_directions` or multiple targets return several hits.
pub fn select_hit(distances: &[f64], policy: ProjectionHitPolicy, forward: bool) -> Option<f64> {
    let valid: Vec<f64> = distances.iter().copied().filter(|d| d.is_finite()).collect();
    if valid.is_empty() {
        return None;
    }
    match policy {
        ProjectionHitPolicy::Closest => valid.into_iter().min_by(|a, b| a.abs().partial_cmp(&b.abs()).unwrap_or(std::cmp::Ordering::Equal)),
        ProjectionHitPolicy::FirstAlongDirection => {
            if forward {
                valid.into_iter().filter(|d| *d >= 0.0).min_by(f64::total_cmp)
            } else {
                valid.into_iter().filter(|d| *d <= 0.0).max_by(f64::total_cmp)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closest_policy_picks_smallest_abs_distance() {
        assert_eq!(select_hit(&[10.0, -2.0, 5.0], ProjectionHitPolicy::Closest, true), Some(-2.0));
    }

    #[test]
    fn first_along_forward_picks_nearest_positive_hit() {
        assert_eq!(select_hit(&[-1.0, 3.0, 8.0], ProjectionHitPolicy::FirstAlongDirection, true), Some(3.0));
    }
}