//! A point reference may save a snap point of kind `quadrant` (`{"type": "snap", "of": …, "kind":
//! "quadrant", "at": …}`): a quadrant of a round body edge, sketch curve or standalone arc or
//! circle (where it crosses the world X direction, or Y for a circle square to X, and each quarter
//! turn on), the one nearest `at` as the curve is on each rebuild, so a point picked there follows
//! the curve. Earlier, a picked quadrant was saved as a fixed point. An older design has no such
//! reference and reads as it did. The last release opens a design that has one with a
//! newer-format warning, and the feature that uses it fails to rebuild there.

#[cfg(test)]
mod tests {
    use crate::construct::{GeoRef, SnapAt};
    use cad_values::Vec3;

    #[test]
    fn a_quadrant_round_trips() {
        let saved = serde_json::json!({
            "type": "snap",
            "of": {"type": "model_curve", "feature": 3},
            "kind": "quadrant",
            "at": [10.0, 0.0, 0.0]
        });
        let g: GeoRef = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(g, GeoRef::Snap { of: Box::new(GeoRef::ModelCurve { feature: 3 }), kind: SnapAt::Quadrant, at: Vec3::new(10.0, 0.0, 0.0), end: None });
        assert_eq!(serde_json::to_value(&g).unwrap(), saved);
    }
}
