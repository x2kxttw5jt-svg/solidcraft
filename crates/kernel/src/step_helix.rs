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
        .map_err(|e| KernelError::Invalid(e))
}
