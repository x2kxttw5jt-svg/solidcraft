//! A picked reference may be a **standalone curve** (`{"type": "model_curve", "feature": <id>}`):
//! a 3D line, arc, spline, helix or intersection curve that belongs to no sketch, by its feature's
//! id, so renaming the curve keeps what uses it. Wherever a feature takes a picked curve (an
//! intersection's entities and tools, a point at a curve's centre, a plane along a path), it may
//! name one. An older design has none, and reads as it did. A build that does not know this change
//! warns that the file is newer, opens what it can read and keeps the rest.

#[cfg(test)]
mod tests {
    use crate::construct::GeoRef;

    #[test]
    fn a_standalone_curve_reference_round_trips_by_feature_id() {
        let g: GeoRef = serde_json::from_value(serde_json::json!({"type": "model_curve", "feature": 7})).unwrap();
        assert_eq!(g, GeoRef::ModelCurve { feature: 7 });
        let saved = serde_json::to_value(&g).unwrap();
        assert_eq!(saved, serde_json::json!({"type": "model_curve", "feature": 7}));
    }
}
