//! STEP wireframe export of helix model curves as fitted B-splines.

use solidcore_step::wireframe::WireShape;

use crate::{KernelError, Result};

/// Fits a constant-radius helix as a STEP B-spline wire shape.
pub fn helix_wire_shape(
    origin: [f64; 3],
    axis: [f64; 3],
    x_ref: [f64; 3],
    radius: f64,
    height: f64,
    turns: f64,
    right_handed: bool,
    tolerance_mm: f64,
) -> Result<WireShape> {
    solidcore_step::wireframe_helix::helix_wire_shape(origin, axis, x_ref, radius, height, turns, right_handed, tolerance_mm)
        .map_err(KernelError::Invalid)
}

/// A fit-point spline as STEP writes it: its exact spans (the app's own centripetal Catmull-Rom
/// spline through the points) as one B-spline, so another program shows the same curve.
pub fn spline_wire_shape(fit: &[[f64; 3]]) -> Result<WireShape> {
    let pts: Vec<solidcore_record::Vec3> = fit.iter().map(|p| solidcore_record::Vec3::new(p[0], p[1], p[2])).collect();
    let spans = solidcraft_geom::catmull_rom::beziers(&pts).ok_or_else(|| KernelError::Invalid("the spline is not finite".into()))?;
    let spans: Vec<[[f64; 3]; 4]> = spans.iter().map(|s| s.map(|p| [p.x, p.y, p.z])).collect();
    solidcore_step::wireframe::bezier_spans_bspline(&spans).map(WireShape::Bspline).map_err(KernelError::Invalid)
}
