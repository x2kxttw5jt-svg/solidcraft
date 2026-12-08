//! STEP wireframe curve round-trip tests.

#[cfg(test)]
mod tests {
    use solidcore_step::wireframe::{StepCurveFont, WireShape};

    use crate::{ExportBody, ExportWireCurve as KernelWire, StepHeader, step_import, step_out::step_export_products_with_curves};

    fn header() -> StepHeader {
        StepHeader { file_name: "wire.step".into(), ..StepHeader::default() }
    }

    fn line_wire(font: StepCurveFont, width_mm: f64, color: Option<[f32; 3]>) -> KernelWire {
        KernelWire { name: "L".into(), shape: WireShape::Line { start: [0.0, 0.0, 0.0], end: [40.0, 0.0, 0.0] }, color, font, width_mm }
    }

    #[test]
    fn line_arc_spline_round_trip() {
        use solidcore_record::Vec3;
        let body = crate::box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let wires = [
            line_wire(StepCurveFont::Continuous, 0.25, Some([1.0, 0.0, 0.0])),
            KernelWire {
                name: "A".into(),
                shape: WireShape::Arc { start: [50.0, 0.0, 0.0], through: [55.0, 5.0, 0.0], end: [60.0, 0.0, 0.0] },
                color: None,
                font: StepCurveFont::Continuous,
                width_mm: 0.25,
            },
            KernelWire {
                name: "S".into(),
                shape: WireShape::Spline { fit: vec![[0.0, 10.0, 0.0], [10.0, 20.0, 0.0], [25.0, 15.0, 0.0], [35.0, 25.0, 0.0]] },
                color: None,
                font: StepCurveFont::Continuous,
                width_mm: 0.25,
            },
        ];
        let exported = [ExportBody { name: "B".into(), body: &body, color: None }];
        let text = step_export_products_with_curves(&exported, &wires, &header()).unwrap();
        let imp = step_import(std::str::from_utf8(&text).unwrap()).unwrap();
        assert_eq!(imp.wire_curves.len(), 3);
        assert!(imp.wire_curves.iter().any(|c| matches!(c.shape, WireShape::Line { .. })));
        assert!(imp.wire_curves.iter().any(|c| matches!(c.shape, WireShape::Arc { .. })));
        assert!(imp.wire_curves.iter().any(|c| matches!(c.shape, WireShape::Spline { .. })));
        assert!(text.windows(b"CURVE_STYLE".len()).any(|w| w == b"CURVE_STYLE"));
    }

    /// A model spline goes out as its exact spans and comes back through the same points, so
    /// another program sees the app's curve and a round trip moves nothing.
    #[test]
    fn a_spline_goes_out_exactly_and_comes_back_through_its_points() {
        let fit = vec![[0.0, 10.0, 0.0], [10.0, 20.0, 3.0], [25.0, 15.0, 0.0], [35.0, 25.0, -2.0], [40.0, 10.0, 0.0]];
        let shape = crate::spline_wire_shape(&fit).unwrap();
        let WireShape::Bspline(b) = &shape else { panic!("{shape:?}") };
        // The B-spline passes through every fit point (at its knots).
        for (t, p) in b.knots.iter().zip(&fit) {
            let q = b.point(*t).unwrap();
            assert!((0..3).all(|i| (q[i] - p[i]).abs() < 1e-9), "{q:?} {p:?}");
        }
        let wires = [KernelWire { name: "S".into(), shape, color: None, font: StepCurveFont::Continuous, width_mm: 0.25 }];
        let text = step_export_products_with_curves(&[], &wires, &header()).unwrap();
        let imp = step_import(std::str::from_utf8(&text).unwrap()).unwrap();
        let [c] = imp.wire_curves.as_slice() else { panic!("{:?}", imp.wire_curves.len()) };
        let WireShape::Spline { fit: back } = &c.shape else { panic!("{:?}", c.shape) };
        assert_eq!(back.len(), fit.len());
        for (q, p) in back.iter().zip(&fit) {
            assert!((0..3).all(|i| (q[i] - p[i]).abs() < 1e-9), "{q:?} {p:?}");
        }
    }

    #[test]
    fn wire_only_step_imports() {
        let wires = [line_wire(StepCurveFont::Continuous, 0.25, None)];
        let text = step_export_products_with_curves(&[], &wires, &header()).unwrap();
        let imp = step_import(std::str::from_utf8(&text).unwrap()).unwrap();
        assert!(imp.bodies.is_empty());
        assert_eq!(imp.wire_curves.len(), 1);
    }

    #[test]
    fn curve_line_types_and_weight_round_trip() {
        let cases = [
            (StepCurveFont::Continuous, "continuous"),
            (StepCurveFont::Dashed, "dashed"),
            (StepCurveFont::Dotted, "dotted"),
            (StepCurveFont::Chain, "chain"),
            (StepCurveFont::ChainDoubleDash, "chain double dash"),
        ];
        for (font, step_name) in cases {
            let width_mm = 0.38;
            let wires = [line_wire(font, width_mm, Some([0.1, 0.2, 0.9]))];
            let text = step_export_products_with_curves(&[], &wires, &header()).unwrap();
            let text = std::str::from_utf8(&text).unwrap();
            let needle = format!("DRAUGHTING_PRE_DEFINED_CURVE_FONT('{step_name}')");
            assert!(text.contains(&needle), "missing font {step_name}");
            assert!(text.contains("POSITIVE_LENGTH_MEASURE"), "missing width for {step_name}");
            let imp = step_import(text).unwrap();
            assert_eq!(imp.wire_curves.len(), 1, "{step_name}");
            let c = &imp.wire_curves[0];
            assert_eq!(c.presentation.font, font, "{step_name}");
            assert!((c.presentation.width_mm - width_mm).abs() < 1e-4, "{step_name}: {}", c.presentation.width_mm);
            assert_eq!(c.color, Some([0.1, 0.2, 0.9]), "{step_name}");
        }
    }

    #[test]
    fn unknown_curve_font_warns_and_falls_back() {
        let mut t = String::from(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('w','',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\n",
        );
        t += "#1=CARTESIAN_POINT('',(0.,0.,0.));\n#2=CARTESIAN_POINT('',(10.,0.,0.));\n#3=DIRECTION('',(1.,0.,0.));\n#4=VECTOR('',#3,10.);\n#5=LINE('',#1,#4);\n#6=TRIMMED_CURVE('',#5,(#1),(#2),.T.,.PARAMETER.);\n";
        t += "#10=GEOMETRIC_CURVE_SET('',(#6));\n#20=AXIS2_PLACEMENT_3D('',#1,$,$);\n#21=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#22))GLOBAL_UNIT_ASSIGNED_CONTEXT((#23,#24,#25)) REPRESENTATION_CONTEXT('id','3D'));\n";
        t += "#22=UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#23,'distance_accuracy_value','');\n#23=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));\n#24=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.));\n#25=(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT());\n";
        t += "#30=SHAPE_REPRESENTATION('',(#10),#21);\n#40=PRODUCT('p','','',());\n#41=PRODUCT_DEFINITION_FORMATION('','',#40);\n#42=PRODUCT_DEFINITION('','',#41,#43);\n#43=PRODUCT_DEFINITION_CONTEXT('',#44,'design');\n#44=APPLICATION_CONTEXT('');\n";
        t += "#50=PRODUCT_DEFINITION_SHAPE('','',#42);\n#51=SHAPE_DEFINITION_REPRESENTATION(#50,#30);\n";
        t += "#60=DRAUGHTING_PRE_DEFINED_CURVE_FONT('zigzag');\n#61=COLOUR_RGB('',1.,0.,0.);\n#62=CURVE_STYLE('',#60,POSITIVE_LENGTH_MEASURE(0.2),#61);\n#63=PRESENTATION_STYLE_ASSIGNMENT((#62));\n#64=STYLED_ITEM('',(#63),#6);\n";
        t += "ENDSEC;\nEND-ISO-10303-21;\n";
        let imp = step_import(&t).unwrap();
        assert_eq!(imp.wire_curves.len(), 1);
        assert_eq!(imp.wire_curves[0].presentation.font, StepCurveFont::Continuous);
        assert!(imp.warnings.iter().any(|w| w.contains("unknown STEP curve font")));
    }
}
