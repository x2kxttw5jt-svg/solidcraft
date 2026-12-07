//! STEP wireframe curve round-trip tests.

#[cfg(test)]
mod tests {
    use solidcore_step::wireframe::WireShape;

    use crate::{step_import, step_out::step_export_products_with_curves, ExportBody, ExportWireCurve as KernelWire, StepHeader};

    fn header() -> StepHeader {
        StepHeader { file_name: "wire.step".into(), ..StepHeader::default() }
    }

    #[test]
    fn line_arc_spline_round_trip() {
        use solidcore_record::Vec3;
        let body = crate::box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let wires = [
            KernelWire {
                name: "L".into(),
                shape: WireShape::Line { start: [0.0, 0.0, 0.0], end: [40.0, 0.0, 0.0] },
                color: Some([1.0, 0.0, 0.0]),
            },
            KernelWire {
                name: "A".into(),
                shape: WireShape::Arc { start: [50.0, 0.0, 0.0], through: [55.0, 5.0, 0.0], end: [60.0, 0.0, 0.0] },
                color: None,
            },
            KernelWire {
                name: "S".into(),
                shape: WireShape::Spline { fit: vec![[0.0, 10.0, 0.0], [10.0, 20.0, 0.0], [25.0, 15.0, 0.0], [35.0, 25.0, 0.0]] },
                color: None,
            },
        ];
        let exported = [ExportBody { name: "B".into(), body: &body, color: None }];
        let text = step_export_products_with_curves(&exported, &wires, &header()).unwrap();
        let imp = step_import(std::str::from_utf8(&text).unwrap()).unwrap();
        assert_eq!(imp.wire_curves.len(), 3);
        assert!(imp.wire_curves.iter().any(|c| matches!(c.shape, WireShape::Line { .. })));
        assert!(imp.wire_curves.iter().any(|c| matches!(c.shape, WireShape::Arc { .. })));
        assert!(imp.wire_curves.iter().any(|c| matches!(c.shape, WireShape::Spline { .. })));
    }

    #[test]
    fn wire_only_step_imports() {
        let wires = [KernelWire {
            name: "free".into(),
            shape: WireShape::Line { start: [1.0, 2.0, 3.0], end: [4.0, 5.0, 6.0] },
            color: None,
        }];
        let text = step_export_products_with_curves(&[], &wires, &header()).unwrap();
        let imp = step_import(std::str::from_utf8(&text).unwrap()).unwrap();
        assert!(imp.bodies.is_empty());
        assert_eq!(imp.wire_curves.len(), 1);
    }
}