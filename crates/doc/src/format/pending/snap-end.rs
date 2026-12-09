//! A point reference may save a snap point of kind `end` (`{"type": "snap", "of": …, "kind":
//! "end", "at": …, "end": 0|1}`): one end of a body edge, a sketch curve or a standalone curve,
//! found again along the curve on each rebuild, so a curve drawn from another curve's end
//! follows it. `end` 0 is the curve's start and 1 its end; without `end`, the end nearest `at`.
//! An older design has no such reference and reads as it did. The last release opens a design
//! that has one with a newer-format warning, and the feature that uses it fails to rebuild there.

#[cfg(test)]
mod tests {
    use crate::construct::{GeoRef, SnapAt};
    use cad_values::Vec3;

    #[test]
    fn a_standalone_curve_end_round_trips() {
        let saved = serde_json::json!({
            "type": "snap",
            "of": {"type": "model_curve", "feature": 7},
            "kind": "end",
            "at": [1.0, 2.0, 3.0],
            "end": 1
        });
        let g: GeoRef = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(
            g,
            GeoRef::Snap { of: Box::new(GeoRef::ModelCurve { feature: 7 }), kind: SnapAt::End, at: Vec3::new(1.0, 2.0, 3.0), end: Some(1) }
        );
        assert_eq!(serde_json::to_value(&g).unwrap(), saved);
    }
}
