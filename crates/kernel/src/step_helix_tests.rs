//! STEP export of model helix curves as fitted B-splines.

#[cfg(test)]
mod tests {
    use solidcore_step::wireframe::WireShape;
    use solidcore_step::wireframe_helix::helix_wire_shape;
    use solidcraft_doc::curve_helix::HelixGeometry;
    use solidcraft_kernel::{step_import, step_out::step_export_products_with_curves, ExportWireCurve, StepHeader};

    fn helix_point(g: &HelixGeometry, t: f64) -> [f64; 3] {
        let p = g.point_at(t);
        [p.x, p.y, p.z]
    }

    fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    fn max_dist_to_helix(points: &[[f64; 3]], g: &HelixGeometry) -> f64 {
        let mut worst = 0.0;
        for p in points {
            let mut best = f64::MAX;
            for i in 0..=200 {
                let t = i as f64 / 200.0;
                best = best.min(dist(*p, helix_point(g, t)));
            }
            worst = worst.max(best);
        }
        worst
    }

    #[test]
    fn helix_wire_uses_bspline_with_several_knots() {
        let tol = 0.001;
        let wire = helix_wire_shape([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], 6.0, 12.0, 3.0, true, tol).unwrap();
        let WireShape::Bspline(b) = wire else { panic!("helix export must be a B-spline") };
        assert!(b.degree >= 2 && b.degree <= 5);
        assert!(b.knots.len() >= 6, "expected multiple knot spans, got {} unique knots", b.knots.len());
        assert!(b.points.len() >= b.degree + 2);
    }

    #[test]
    fn helix_step_round_trip_stays_near_true_helix() {
        let tol = 0.001;
        let g = HelixGeometry {
            axis_origin: solidcore_record::Vec3::new(0.0, 0.0, 0.0),
            axis: solidcore_record::Vec3::new(0.0, 0.0, 1.0),
            x_ref: solidcore_record::Vec3::new(1.0, 0.0, 0.0),
            radius: 5.0,
            pitch: 2.0,
            turns: 4.0,
            height: 8.0,
            clockwise: false,
        };
        let wire = helix_wire_shape(
            [0.0, 0.0, 0.0],
            [g.axis.x, g.axis.y, g.axis.z],
            [g.x_ref.x, g.x_ref.y, g.x_ref.z],
            g.radius,
            g.height,
            g.turns,
            g.right_handed(),
            tol,
        )
        .unwrap();
        let bytes = step_export_products_with_curves(
            &[],
            &[ExportWireCurve { name: "Helix1".into(), shape: wire, color: None, font: Default::default(), width_mm: 0.25 }],
            &StepHeader::default(),
        )
        .unwrap();
        let imp = step_import(std::str::from_utf8(&bytes).unwrap()).unwrap();
        assert_eq!(imp.wire_curves.len(), 1);
        let fit = match &imp.wire_curves[0].shape {
            WireShape::Spline { fit } => fit.clone(),
            other => panic!("imported helix should be a spline model curve, got {other:?}"),
        };
        let dev = max_dist_to_helix(&fit, &g);
        assert!(dev <= tol, "round-trip spline max deviation {dev} mm should be <= {tol} mm");
    }
}