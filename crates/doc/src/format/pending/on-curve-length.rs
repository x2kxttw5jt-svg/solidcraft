//! A point on a curve (`{"type": "on_curve", …}`) can be measured two more ways:
//! - `"length": 12.5`: that many millimetres along the curve by exact arc length, so it keeps its
//!   distance when the curve changes length (past the curve's end it sits at the end); `t` then
//!   only records where it was picked.
//! - `"from_end": true`: `t` or `length` is measured from the curve's end instead of its start.
//!
//! A design without them reads as before: a fraction `t` from the start. The last release opens
//! a design that has them with a newer-format warning, ignores both and places the point at `t`
//! from the start.

#[cfg(test)]
mod tests {
    use crate::construct::GeoRef;

    #[test]
    fn on_curve_length_and_end_round_trip() {
        let saved = serde_json::json!({"type": "on_curve", "of": {"type": "model_curve", "feature": 4}, "t": 0.25, "length": 10.0, "from_end": true});
        let g: GeoRef = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(g, GeoRef::OnCurve { of: Box::new(GeoRef::ModelCurve { feature: 4 }), t: 0.25, length: Some(10.0), from_end: true });
        assert_eq!(serde_json::to_value(&g).unwrap(), saved);
        let old = serde_json::json!({"type": "on_curve", "of": {"type": "model_curve", "feature": 4}, "t": 0.25});
        let g: GeoRef = serde_json::from_value(old.clone()).unwrap();
        assert_eq!(g, GeoRef::OnCurve { of: Box::new(GeoRef::ModelCurve { feature: 4 }), t: 0.25, length: None, from_end: false });
        assert_eq!(serde_json::to_value(&g).unwrap(), old);
    }
}
