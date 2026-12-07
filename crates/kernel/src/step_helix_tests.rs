//! STEP export of model helix curves as fitted B-splines.

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use solidcore_step::wireframe::WireShape;
    use solidcore_step::wireframe_helix::helix_wire_shape;

    use crate::{ExportWireCurve, StepHeader, step_import, step_out::step_export_products_with_curves};

    fn helix_point(radius: f64, height: f64, turns: f64, t: f64, right_handed: bool) -> [f64; 3] {
        let wind = if right_handed { 1.0 } else { -1.0 };
        let theta = wind * TAU * turns * t;
        [radius * theta.cos(), radius * theta.sin(), height * t]
    }

    fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    fn max_dist_to_helix(points: &[[f64; 3]], radius: f64, height: f64, turns: f64, right_handed: bool) -> f64 {
        let mut worst = 0.0_f64;
        for p in points {
            let mut best = f64::MAX;
            for i in 0..=200 {
                let t = i as f64 / 200.0;
                best = best.min(dist(*p, helix_point(radius, height, turns, t, right_handed)));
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
    fn helix_export_bspline_within_tolerance() {
        let tol = 0.001;
        let radius = 5.0;
        let height = 8.0;
        let turns = 4.0;
        let right_handed = true;
        let wire = helix_wire_shape([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], radius, height, turns, right_handed, tol).unwrap();
        let WireShape::Bspline(b) = wire else { panic!("expected bspline") };
        let (lo, hi) = b.domain().expect("domain");
        let mut worst = 0.0_f64;
        for i in 0..=400 {
            let u = lo + (hi - lo) * (i as f64 / 400.0);
            let p = b.point(u).expect("evaluate");
            let t = (p[2] / height).clamp(0.0, 1.0);
            let q = helix_point(radius, height, turns, t, right_handed);
            worst = worst.max(dist(p, q));
        }
        assert!(worst <= tol, "exported B-spline max deviation {worst} mm should be <= {tol} mm");
    }

    #[test]
    fn helix_step_round_trip_imports_as_spline_model_curve() {
        let tol = 0.001;
        let wire = helix_wire_shape([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], 5.0, 8.0, 4.0, true, tol).unwrap();
        let bytes = step_export_products_with_curves(
            &[],
            &[ExportWireCurve { name: "Helix1".into(), shape: wire, color: None, font: Default::default(), width_mm: 0.25 }],
            &StepHeader::default(),
        )
        .unwrap();
        let imp = step_import(std::str::from_utf8(&bytes).unwrap()).unwrap();
        assert_eq!(imp.wire_curves.len(), 1);
        match &imp.wire_curves[0].shape {
            WireShape::Spline { fit } => assert!(fit.len() >= 3, "imported helix should be a fit spline"),
            other => panic!("imported helix should not be recognised as a helix; expected Spline, got {other:?}"),
        }
    }
}
