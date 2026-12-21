//! Two point references for a point picked on a curve or a face, away from its snap points:
//! - `{"type": "on_curve", "of": …, "t": 0.37}`: the point the fraction `t` (0…1) of the way
//!   along an edge, sketch curve or standalone curve by length, found again on the curve as it
//!   is now, so it keeps its place along the curve.
//! - `{"type": "snap", "of": {face}, "kind": "on_face", "at": …}`: the face's point nearest
//!   `at`, as the face is now.
//!
//! Earlier, such a click took a point on the work plane. An older design has neither and reads
//! as it did. The last release opens a design that has one with a newer-format warning, and the
//! feature that uses it fails to rebuild there.

#[cfg(test)]
mod tests {
    use crate::construct::{GeoRef, SnapAt};
    use cad_values::Vec3;

    #[test]
    fn on_curve_and_on_face_round_trip() {
        let on_curve = serde_json::json!({"type": "on_curve", "of": {"type": "model_curve", "feature": 4}, "t": 0.25});
        let g: GeoRef = serde_json::from_value(on_curve.clone()).unwrap();
        assert_eq!(g, GeoRef::OnCurve { of: Box::new(GeoRef::ModelCurve { feature: 4 }), t: 0.25, length: None, from_end: false });
        assert_eq!(serde_json::to_value(&g).unwrap(), on_curve);
        let on_face = serde_json::json!({"type": "snap", "of": {"type": "face", "at": [1.0, 2.0, 3.0]}, "kind": "on_face", "at": [1.0, 2.0, 3.5]});
        let g: GeoRef = serde_json::from_value(on_face.clone()).unwrap();
        let face = GeoRef::Face { at: Vec3::new(1.0, 2.0, 3.0), name: None, body: None };
        assert_eq!(g, GeoRef::Snap { of: Box::new(face), kind: SnapAt::OnFace, at: Vec3::new(1.0, 2.0, 3.5), end: None });
        assert_eq!(serde_json::to_value(&g).unwrap(), on_face);
    }
}
