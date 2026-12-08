//! Model curves and sketch curves: optional `line_style` and stroke weight on saved geometry.
//!
//! Backward compatible: omitted fields keep solid lines and normal weight.

#[cfg(test)]
mod tests {
    use solidcraft_sketch::{CurveLineStyle, CurveStrokeWeight};

    #[test]
    fn line_style_names_round_trip() {
        for name in ["solid", "dashed", "dotted", "center", "phantom", "hidden"] {
            let style: CurveLineStyle = serde_json::from_value(serde_json::Value::String(name.into())).unwrap();
            assert_eq!(style.segment_mode(), CurveLineStyle::from_segment_mode(style.segment_mode()).unwrap().segment_mode());
        }
        let thick: CurveStrokeWeight = serde_json::from_value(serde_json::json!("thick")).unwrap();
        assert_eq!(thick, CurveStrokeWeight::Thick);
        assert_eq!(serde_json::to_value(CurveStrokeWeight::Thick).unwrap(), serde_json::json!("thick"));
        let px: CurveStrokeWeight = serde_json::from_value(serde_json::to_value(CurveStrokeWeight::Pixels(2.5)).unwrap()).unwrap();
        assert_eq!(px, CurveStrokeWeight::Pixels(2.5));
    }
}
