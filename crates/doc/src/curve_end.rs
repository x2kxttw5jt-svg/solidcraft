//! Model-curve end conditions (G0, G1, G2) and corner reference picking (NX-style).
//!
//! A vertex snap alone is G0 only. G1 and G2 require an explicit reference (edge, curve, or face
//! at the corner). The UI pre-fills the reference whose tangent at the vertex best matches the
//! direction the curve leaves in.

use serde::{Deserialize, Serialize};

use solidcore_record::Vec3;

use crate::construct::GeoRef;

/// Position (G0), tangent (G1), or curvature (G2) continuity at a model-curve end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveContinuity {
    #[default]
    G0,
    G1,
    G2,
}

/// How a G1 constraint uses a face reference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaceTangentMode {
    /// The curve is tangent to the face: its tangent lies in the face tangent plane.
    #[default]
    InPlane,
    /// The curve runs normal to the face instead of in its tangent plane.
    NormalToFace,
}

/// Geometry the end is associated with for G1 or G2 (stored on the feature; recompute errors if
/// it is lost).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ModelCurveEndReference {
    Edge {
        at: Vec3,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    SketchCurve {
        sketch: u64,
        curve: String,
    },
    ModelCurve {
        feature: u64,
    },
    Face {
        at: Vec3,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default)]
        tangent_mode: FaceTangentMode,
    },
}

/// End constraint on a model curve feature.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelCurveEndCondition {
    /// The endpoint location (often a vertex snap). This alone does not set G1 or G2.
    pub anchor: GeoRef,
    #[serde(default)]
    pub continuity: CurveContinuity,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<ModelCurveEndReference>,
    /// Reverses the tangent direction implied by the reference for this end.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip_direction: bool,
    /// Spline-only scalar on tangent magnitude when continuity is G1 or G2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tangent_weight: Option<f64>,
}

/// One candidate reference at a vertex, with the unit direction the curve would follow along it
/// leaving the vertex (for comparing to the curve's leave tangent).
#[derive(Clone, Debug, PartialEq)]
pub struct EndReferenceCandidate {
    pub reference: ModelCurveEndReference,
    pub tangent_at_vertex: Vec3,
}

/// Whether G1/G2 on a face is implemented in the kernel yet (G2 face: disabled in UI until true).
pub fn face_g2_continuity_supported() -> bool {
    false
}

/// G1 and G2 always need an explicit [`ModelCurveEndReference`]; a vertex anchor is not enough.
pub fn reference_required(continuity: CurveContinuity) -> bool {
    matches!(continuity, CurveContinuity::G1 | CurveContinuity::G2)
}

/// Whether this continuity is offered for the curve kind in the dialog.
pub fn continuity_offered(continuity: CurveContinuity, line: bool, arc: bool, spline: bool) -> bool {
    match continuity {
        CurveContinuity::G0 => true,
        CurveContinuity::G1 => line || arc || spline,
        CurveContinuity::G2 => spline,
    }
}

/// Validates stored end data before solve (no silent downgrade at corners).
pub fn validate_end(condition: &ModelCurveEndCondition, line: bool, arc: bool, spline: bool) -> Result<(), String> {
    if !continuity_offered(condition.continuity, line, arc, spline) {
        return Err(format!("{:?} is not supported for this curve type", condition.continuity));
    }
    if reference_required(condition.continuity) && condition.reference.is_none() {
        return Err("G1 and G2 need a Reference (edge, curve, or face at the endpoint)".into());
    }
    if let (CurveContinuity::G2, Some(ModelCurveEndReference::Face { .. })) = (condition.continuity, &condition.reference)
        && !face_g2_continuity_supported()
    {
        return Err("G2 on a face is not supported yet".into());
    }
    if condition.tangent_weight.is_some() && !spline {
        return Err("tangent weight applies to splines only".into());
    }
  Ok(())
}

fn unit_tangent(v: Vec3) -> Option<Vec3> {
    let len = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
    if len <= 1e-12 { None } else { Some(Vec3::new(v.x / len, v.y / len, v.z / len)) }
}

/// Index of the candidate whose tangent at the vertex best aligns with `curve_leave_tangent`
/// (NX-style default when turning on G1/G2 at a corner).
pub fn best_aligned_reference_index(curve_leave_tangent: Vec3, candidates: &[EndReferenceCandidate]) -> Option<usize> {
    let leave = unit_tangent(curve_leave_tangent)?;
    let mut best = None;
    let mut best_dot = f64::NEG_INFINITY;
    for (i, c) in candidates.iter().enumerate() {
        let Some(dir) = unit_tangent(c.tangent_at_vertex) else { continue };
        let d = leave.x * dir.x + leave.y * dir.y + leave.z * dir.z;
        if d > best_dot {
            best_dot = d;
            best = Some(i);
        }
    }
    best
}

/// Tab or the Next control: cycle reference choice among `candidates`.
pub fn cycle_candidate_index(current: usize, len: usize, next: bool) -> usize {
    if len == 0 {
        return 0;
    }
    if next {
        (current + 1) % len
    } else {
        (current + len - 1) % len
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(name: &str, tangent: Vec3) -> EndReferenceCandidate {
        EndReferenceCandidate {
            reference: ModelCurveEndReference::Edge { at: Vec3::ZERO, name: Some(name.into()) },
            tangent_at_vertex: tangent,
        }
    }

    #[test]
    fn default_reference_prefers_tangent_aligned_edge_at_corner() {
        let leave = Vec3::new(0.0, 1.0, 0.0);
        let candidates = vec![
            edge("along_x", Vec3::new(1.0, 0.0, 0.0)),
            edge("along_y", Vec3::new(0.0, 1.0, 0.0)),
            edge("along_z", Vec3::new(0.0, 0.0, 1.0)),
        ];
        assert_eq!(best_aligned_reference_index(leave, &candidates), Some(1));
    }

    #[test]
    fn default_reference_uses_flipped_leave_direction() {
        let leave = Vec3::new(0.0, -1.0, 0.0);
        let candidates = vec![
            edge("along_x", Vec3::new(1.0, 0.0, 0.0)),
            edge("along_y_neg", Vec3::new(0.0, -1.0, 0.0)),
            edge("along_z", Vec3::new(0.0, 0.0, 1.0)),
        ];
        assert_eq!(best_aligned_reference_index(leave, &candidates), Some(1));
    }

    #[test]
    fn g1_requires_reference() {
        let c = ModelCurveEndCondition {
            anchor: GeoRef::Origin,
            continuity: CurveContinuity::G1,
            reference: None,
            flip_direction: false,
            tangent_weight: None,
        };
        assert!(validate_end(&c, false, false, true).is_err());
    }

    #[test]
    fn cycle_candidates_wraps() {
        assert_eq!(cycle_candidate_index(2, 3, true), 0);
        assert_eq!(cycle_candidate_index(0, 3, false), 2);
    }
}