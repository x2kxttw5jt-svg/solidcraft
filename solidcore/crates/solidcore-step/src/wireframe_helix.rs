//! Fitting a helix to a STEP B-spline using solidcore's helix segment fitter.

use solidcore::geom::axis2_placement::Axis2Placement;
use solidcore::geom::vector3d::Point3;
use solidcore::nurbs::b_spline_curve::BSplineCurve as KernelBspline;
use solidcore::nurbs::b_spline_curve_n_lib::HelixSpec;

use crate::geom::{BSplineCurve, CurveForm, KnotSpec, Logical, P3};
use crate::read::R;
use crate::wireframe::WireShape;

/// Fits a constant-radius helix and returns a [`WireShape::Bspline`] for STEP export.
pub fn helix_wire_shape(
    origin: P3,
    axis: P3,
    x_ref: P3,
    radius: f64,
    height: f64,
    turns: f64,
    right_handed: bool,
    tolerance: f64,
) -> R<WireShape> {
    let frame = axis2_from(origin, axis, x_ref)?;
    let curve = KernelBspline::create_helix_segment(&HelixSpec {
        frame,
        height,
        radius_start: radius,
        radius_end: radius,
        num_turns: turns,
        right_handed,
        approx_tol: tolerance,
    })
    .map_err(|e| e.to_string())?;
    Ok(WireShape::Bspline(kernel_bspline_to_geom(&curve)?))
}

fn axis2_from(origin: P3, axis: P3, x_ref: P3) -> R<Axis2Placement> {
    let z = norm(axis).ok_or("helix axis")?;
    let x = norm(x_ref).ok_or("helix start direction")?;
    let y = cross(z, x);
    if y.iter().map(|c| c * c).sum::<f64>() <= 1e-24 {
        return Err("helix axis and start direction are parallel".into());
    }
    let y = norm(y).ok_or("helix frame")?;
    let mut frame = Axis2Placement::default();
    frame.set_canonical(point3(origin), vec3(x), vec3(y)).map_err(|_| String::from("helix frame"))?;
    Ok(frame)
}

pub(crate) fn kernel_bspline_to_geom(curve: &KernelBspline) -> R<BSplineCurve> {
    let degree = curve.degree().map_err(|e| e.to_string())?;
    let (points, weights) = curve.control_polygon().map_err(|e| e.to_string())?;
    let (knots, multiplicities) = curve.knots(None).map_err(|e| e.to_string())?;
    let points: Vec<P3> = points.into_iter().map(|p| [p.x, p.y, p.z]).collect();
    let weights = if weights.is_empty() { None } else { Some(weights) };
    Ok(BSplineCurve {
        degree,
        points,
        weights,
        knots,
        multiplicities,
        form: CurveForm::Unspecified,
        closed: Logical::False,
        self_intersect: Logical::Unknown,
        knot_spec: KnotSpec::Unspecified,
    })
}

fn point3(p: P3) -> Point3 {
    Point3::new(p[0], p[1], p[2])
}

fn vec3(v: P3) -> solidcore::geom::vector3d::Vec3 {
    solidcore::geom::vector3d::Vec3::new(v[0], v[1], v[2])
}

fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(v: P3) -> Option<P3> {
    let l2 = v.iter().map(|c| c * c).sum::<f64>();
    if l2 <= 1e-30 {
        return None;
    }
    let l = l2.sqrt();
    Some([v[0] / l, v[1] / l, v[2] / l])
}