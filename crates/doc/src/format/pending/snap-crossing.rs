//! A point reference for a point picked where two curves cross, or where a curve meets a face:
//! `{"type": "crossing", "a": {curve}, "b": {curve or face}, "at": …}`. Curve `a` is an edge,
//! sketch curve or standalone curve; `b` is one of those or a face. Of the points where they
//! meet, found again from the exact geometry as it is now, it is the one nearest `at`, so it
//! follows both.
//!
//! Earlier, such a click took a point on one of them. An older design has none and reads as it
//! did. The last release opens a design that has one with a newer-format warning, and the
//! feature that uses it fails to rebuild there.

#[cfg(test)]
mod tests {
    use crate::construct::GeoRef;
    use cad_values::Vec3;

    #[test]
    fn crossing_round_trips() {
        let saved = serde_json::json!({
            "type": "crossing",
            "a": {"type": "model_curve", "feature": 4},
            "b": {"type": "face", "at": [1.0, 2.0, 3.0]},
            "at": [1.0, 2.0, 3.0]
        });
        let g: GeoRef = serde_json::from_value(saved.clone()).unwrap();
        let face = GeoRef::Face { at: Vec3::new(1.0, 2.0, 3.0), name: None, body: None };
        assert_eq!(g, GeoRef::Crossing { a: Box::new(GeoRef::ModelCurve { feature: 4 }), b: Box::new(face), at: Vec3::new(1.0, 2.0, 3.0) });
        assert_eq!(serde_json::to_value(&g).unwrap(), saved);
    }
}
