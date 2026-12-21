//! The stub build's free wireframe curves of a STEP file, under the solidcore build's names: the
//! values a curve is written from and read into ([`WireShape`], [`StepCurveFont`],
//! [`ExportWireCurve`], [`ImportedWireCurve`]), and the two fits that make a wire shape, each
//! refused. The stub writes and reads no file, so no value of them is ever made by a kernel; the
//! solidcore build's [`WireShape`] also has a B-spline form, which only its fits make.

use crate::{KernelError, Result};

use super::NO_KERNEL;

/// Geometry of one standalone curve.
#[derive(Clone, Debug, PartialEq)]
pub enum WireShape {
    Line { start: [f64; 3], end: [f64; 3] },
    Arc { start: [f64; 3], through: [f64; 3], end: [f64; 3] },
    Spline { fit: Vec<[f64; 3]> },
    Polyline(Vec<[f64; 3]>),
}

/// ISO draughting pre-defined curve fonts in STEP presentation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepCurveFont {
    #[default]
    Continuous,
    Dashed,
    Dotted,
    Chain,
    ChainDoubleDash,
}

/// Curve colour, line type and width from `CURVE_STYLE` / `STYLED_ITEM`.
#[derive(Clone, Debug, PartialEq)]
pub struct WireCurvePresentation {
    pub color: Option<[f32; 3]>,
    pub font: StepCurveFont,
    /// Width in millimetres.
    pub width_mm: f64,
}

impl Default for WireCurvePresentation {
    fn default() -> Self {
        Self { color: None, font: StepCurveFont::Continuous, width_mm: 0.25 }
    }
}

/// A standalone wireframe curve in a product's frame (mm).
#[derive(Clone)]
pub struct ExportWireCurve {
    pub name: String,
    pub shape: WireShape,
    pub color: Option<[f32; 3]>,
    pub font: StepCurveFont,
    pub width_mm: f64,
}

/// A free wireframe curve read from a STEP file.
#[derive(Clone, Debug)]
pub struct ImportedWireCurve {
    pub name: String,
    pub shape: WireShape,
    pub color: Option<[f32; 3]>,
    /// Line type and width from `CURVE_STYLE` when present.
    pub presentation: WireCurvePresentation,
    /// Product path to the part that holds the curve.
    pub path: Vec<String>,
}

/// Fits a constant-radius helix as a STEP wire shape.
///
/// # Errors
/// Always, in the stub build.
#[allow(clippy::too_many_arguments)]
pub fn helix_wire_shape(
    _origin: [f64; 3],
    _axis: [f64; 3],
    _x_ref: [f64; 3],
    _radius: f64,
    _height: f64,
    _turns: f64,
    _right_handed: bool,
    _tolerance_mm: f64,
) -> Result<WireShape> {
    Err(KernelError::Failed(format!("a helix wire shape: {NO_KERNEL}")))
}

/// A fit-point spline as STEP writes it.
///
/// # Errors
/// Always, in the stub build.
pub fn spline_wire_shape(_fit: &[[f64; 3]]) -> Result<WireShape> {
    Err(KernelError::Failed(format!("a spline wire shape: {NO_KERNEL}")))
}
