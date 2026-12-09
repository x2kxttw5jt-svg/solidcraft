//! A Draft may save `pull_vector`: its pull direction by one of the shared vector methods
//! (`method`: along, normal, axis, components, two_points, tangent, normal_at, and `reverse`), so
//! a pull picked along a line, edge or axis, or square to a plane, follows it on each rebuild.
//! `pull` still holds where it pointed when picked. An older design has no `pull_vector` and reads
//! as it did. The last release opens a design that has one with a newer-format warning and drafts
//! along the saved `pull`.

#[cfg(test)]
mod tests {
    use crate::construct::GeoRef;
    use crate::{VectorDef, VectorMethod};

    #[test]
    fn a_draft_pull_along_a_standalone_curve_round_trips() {
        let saved = serde_json::json!({"method": "along", "of": {"type": "model_curve", "feature": 4}, "reverse": true});
        let v: VectorDef = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(v, VectorDef { method: VectorMethod::Along { of: GeoRef::ModelCurve { feature: 4 } }, reverse: true });
        assert_eq!(serde_json::to_value(&v).unwrap(), saved);
    }
}
