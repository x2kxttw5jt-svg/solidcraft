//! A snap reference to a curve's control point: `{"type": "snap", "of": {curve}, "kind":
//! "control", "at": …, "end": 2}`. For a standalone curve it is a defining point (a spline's
//! through-point; an arc's start, through-point and end; a line's ends); for a spline edge or
//! sketch curve, a control point. `end` is which one, counted from the curve's start (without
//! it, the one nearest `at`), found again as the curve is now, so it follows the curve.
//!
//! Earlier, such a click took the point where it was. An older design has none and reads as it
//! did. The last release opens a design that has one with a newer-format warning, and the
//! feature that uses it fails to rebuild there.

#[cfg(test)]
mod tests {
    use crate::construct::{GeoRef, SnapAt};
    use cad_values::Vec3;

    #[test]
    fn control_snap_round_trips() {
        let saved = serde_json::json!({"type": "snap", "of": {"type": "model_curve", "feature": 7}, "kind": "control", "at": [1.0, 2.0, 3.0], "end": 2});
        let g: GeoRef = serde_json::from_value(saved.clone()).unwrap();
        let want = GeoRef::Snap { of: Box::new(GeoRef::ModelCurve { feature: 7 }), kind: SnapAt::Control, at: Vec3::new(1.0, 2.0, 3.0), end: Some(2) };
        assert_eq!(g, want);
        assert_eq!(serde_json::to_value(&g).unwrap(), saved);
    }
}
