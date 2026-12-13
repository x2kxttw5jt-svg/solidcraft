//! Curve appearance: one look for every kind of curve.
//!
//! - A 3D curve (a sketch's `wires` entry) gains `color` (`[r, g, b]`), `line_style`
//!   and `stroke_weight`, as sketch curves and standalone curves already have.
//! - Sketch curves gain `stroke_weight` ("thin", "normal", "thick" or a number of pixels), the
//!   scale standalone curves use. The older `weight` (a multiple of the normal width, 0.25 to 4)
//!   is still written beside it for older releases; a file that has only `weight` reads it as the
//!   same width: 0.7 is thin, 1 normal, 2.5 thick, any other multiple that many times 2 pixels.
//! - Sketch curves, 3D curves and standalone curves (`ModelCurve` features) gain `marks`:
//!   `opacity` (above 0, up to 1), `ends` ("none", "dot", "arrow" or "both": marks at the curve's
//!   own start and end, the arrow pointing along it), `end_points`, `fit_points` (splines) and
//!   `in_front` (drawn over bodies), each a boolean.
//!
//! Every new field is optional and left out when unset, so a file without them reads as before.
//! A sketch curve read with only `weight` is saved with the matching `stroke_weight` beside it.
//! A build that does not know this change warns that the file is newer, opens what it can read
//! and keeps the rest: its curves draw without the new looks.

#[cfg(test)]
mod tests {
    use cad_values::{Vec2, Vec3};
    use solidcraft_sketch::{CurveEnds, CurveLineStyle, CurveMarks, CurveStrokeWeight, Sketch, Wire, WireSpace};

    fn wire() -> Wire {
        Wire {
            id: "w1".into(),
            pts: vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 5.0)],
            space: WireSpace::Component,
            link: None,
            fit: Vec::new(),
            ink_diameter: None,
            ink_color: None,
            arc: None,
            control: None,
            exact: Vec::new(),
            color: None,
            line_style: None,
            stroke_weight: None,
            marks: CurveMarks::default(),
        }
    }

    #[test]
    fn curve_looks_round_trip_and_unset_ones_are_left_out() {
        let plain = serde_json::to_value(wire()).unwrap();
        for key in ["color", "line_style", "stroke_weight", "marks"] {
            assert!(plain.get(key).is_none(), "{key} is left out when unset");
        }
        let marks = CurveMarks { opacity: Some(0.4), ends: CurveEnds::Arrow, end_points: true, fit_points: false, in_front: true };
        let styled = Wire {
            color: Some([200, 40, 80]),
            line_style: Some(CurveLineStyle::Dashed),
            stroke_weight: Some(CurveStrokeWeight::Thick),
            marks,
            ..wire()
        };
        let mut sk = Sketch::new();
        let line = sk.add_line(Vec2::new(0.0, 0.0), Vec2::new(5.0, 0.0), None, None, Some("l1")).unwrap();
        sk.curves.get_mut(line).unwrap().stroke_weight = Some(CurveStrokeWeight::Pixels(3.0));
        sk.curves.get_mut(line).unwrap().weight = Some(1.5);
        sk.curves.get_mut(line).unwrap().marks = marks;
        sk.wires.push(styled.clone());
        let back: Sketch = serde_json::from_value(serde_json::to_value(&sk).unwrap()).unwrap();
        assert_eq!(back.wires[0], styled);
        assert_eq!(back.curves.get(line).unwrap().stroke_weight, Some(CurveStrokeWeight::Pixels(3.0)));
        assert_eq!(back.curves.get(line).unwrap().marks, marks);
    }

    #[test]
    fn an_older_weight_reads_as_the_same_width() {
        let mut sk = Sketch::new();
        let line = sk.add_line(Vec2::new(0.0, 0.0), Vec2::new(5.0, 0.0), None, None, Some("l1")).unwrap();
        sk.curves.get_mut(line).unwrap().weight = Some(2.5);
        sk.curves.get_mut(line).unwrap().stroke_weight = None;
        let back: Sketch = serde_json::from_value(serde_json::to_value(&sk).unwrap()).unwrap();
        assert_eq!(back.curves.get(line).unwrap().stroke_weight, Some(CurveStrokeWeight::Thick));
        assert_eq!(back.curves.get(line).unwrap().stroke(), Some(CurveStrokeWeight::Thick));
    }

    #[test]
    fn a_standalone_curve_keeps_its_marks() {
        let marks = CurveMarks { opacity: None, ends: CurveEnds::Both, end_points: false, fit_points: true, in_front: false };
        let v = serde_json::to_value(marks).unwrap();
        assert_eq!(v, serde_json::json!({"ends": "both", "fit_points": true}));
        assert_eq!(serde_json::from_value::<CurveMarks>(v).unwrap(), marks);
    }
}
