//! Model curves in STEP wireframe export and import as timeline model-curve features.

use serde_json::json;
use solidcraft_doc::{DocError, Document, ModelState, curve::CurveShape};
use solidcraft_kernel::{ExportWireCurve, ImportedWireCurve, StepCurveFont, WireShape};
use solidcraft_sketch::{CurveLineStyle, CurveStrokeWeight};

/// Default curve width in millimetres on STEP export (matches normal screen stroke).
pub const STEP_WIDTH_NORMAL_MM: f64 = 0.25;
const STEP_WIDTH_THIN_MM: f64 = 0.18;
const STEP_WIDTH_THICK_MM: f64 = 0.40;

/// Maps a model-curve line type to a STEP pre-defined curve font.
pub fn step_font(line: CurveLineStyle) -> StepCurveFont {
    match line {
        CurveLineStyle::Solid => StepCurveFont::Continuous,
        CurveLineStyle::Dashed => StepCurveFont::Dashed,
        CurveLineStyle::Dotted => StepCurveFont::Dotted,
        CurveLineStyle::Center => StepCurveFont::Chain,
        CurveLineStyle::Phantom => StepCurveFont::ChainDoubleDash,
        CurveLineStyle::Hidden => StepCurveFont::Dashed,
    }
}

/// Maps a STEP curve font back to a model-curve line type (nearest match).
pub fn from_step_font(font: StepCurveFont) -> CurveLineStyle {
    match font {
        StepCurveFont::Continuous => CurveLineStyle::Solid,
        StepCurveFont::Dashed => CurveLineStyle::Dashed,
        StepCurveFont::Dotted => CurveLineStyle::Dotted,
        StepCurveFont::Chain => CurveLineStyle::Center,
        StepCurveFont::ChainDoubleDash => CurveLineStyle::Phantom,
    }
}

/// Maps stroke weight to millimetres for `CURVE_STYLE`.
pub fn step_width_mm(w: CurveStrokeWeight) -> f64 {
    let px = w.model_pixels(false);
    let normal_px = CurveStrokeWeight::Normal.model_pixels(false);
    STEP_WIDTH_NORMAL_MM * (px as f64 / normal_px as f64)
}

/// Maps a STEP curve width (mm) to the nearest stroke weight preset or a pixel width.
pub fn from_step_width_mm(mm: f64) -> CurveStrokeWeight {
    if !mm.is_finite() || mm <= 0.0 {
        return CurveStrokeWeight::Normal;
    }
    let candidates = [
        (STEP_WIDTH_THIN_MM, CurveStrokeWeight::Thin),
        (STEP_WIDTH_NORMAL_MM, CurveStrokeWeight::Normal),
        (STEP_WIDTH_THICK_MM, CurveStrokeWeight::Thick),
    ];
    let mut best = CurveStrokeWeight::Normal;
    let mut dist = f64::MAX;
    for (m, w) in candidates {
        let d = (mm - m).abs();
        if d < dist {
            dist = d;
            best = w;
        }
    }
    if dist <= 0.05 { best } else { CurveStrokeWeight::Pixels((mm / STEP_WIDTH_NORMAL_MM * 1.8) as f32) }
}

/// Maps an evaluated model curve to STEP wire geometry.
pub fn wire_shape(shape: &CurveShape, doc: &Document) -> std::result::Result<WireShape, DocError> {
    match shape {
        CurveShape::Line { a, b } => Ok(WireShape::Line { start: [a.x, a.y, a.z], end: [b.x, b.y, b.z] }),
        CurveShape::Arc { a, b, c } => Ok(WireShape::Arc { start: [a.x, a.y, a.z], through: [b.x, b.y, b.z], end: [c.x, c.y, c.z] }),
        CurveShape::Spline { fit } => {
            let fit: Vec<[f64; 3]> = fit.iter().map(|p| [p.x, p.y, p.z]).collect();
            solidcraft_kernel::spline_wire_shape(&fit).map_err(|e| DocError::Invalid(e.to_string()))
        }
        CurveShape::Helix { geom } => {
            let tol = doc.helix_step_fit_tolerance_mm;
            let tol = if tol.is_finite() && tol > 0.0 { tol } else { solidcraft_doc::curve_helix::DEFAULT_HELIX_STEP_FIT_MM };
            solidcraft_kernel::helix_wire_shape(
                [geom.axis_origin.x, geom.axis_origin.y, geom.axis_origin.z],
                [geom.axis.x, geom.axis.y, geom.axis.z],
                [geom.x_ref.x, geom.x_ref.y, geom.x_ref.z],
                geom.radius,
                geom.height,
                geom.turns,
                geom.right_handed(),
                tol,
            )
            .map_err(|e| DocError::Invalid(e.to_string()))
        }
        // An intersection curve's exact pieces are written as the polyline drawn for it, until
        // STEP export takes record curves.
        CurveShape::Exact { .. } => {
            Ok(WireShape::Polyline(solidcraft_kernel::piece_points(&shape.to_piece()?).iter().map(|p| [p.x, p.y, p.z]).collect()))
        }
    }
}

/// Wire curves for a STEP file, when `include`: those of `Some(component)` in that component's
/// frame (one part of an assembly), or with `None` every curve of the design in the world (a
/// flat file).
pub fn export_wire_curves(
    state: &ModelState,
    doc: &Document,
    include: bool,
    component: Option<u64>,
) -> std::result::Result<Vec<ExportWireCurve>, DocError> {
    if !include {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for c in state.model_curves.iter().filter(|c| component.is_none_or(|k| c.component == k)) {
        let shape = if component.is_some() { c.shape.clone() } else { c.shape.in_frame(doc, c.component, 0)? };
        let shape = wire_shape(&shape, doc)?;
        let color = c.color.map(|rgb| [rgb[0] as f32 / 255.0, rgb[1] as f32 / 255.0, rgb[2] as f32 / 255.0]);
        let font = c.line_style.map(step_font).unwrap_or_default();
        let width_mm = c.stroke_weight.map(step_width_mm).unwrap_or(STEP_WIDTH_NORMAL_MM);
        out.push(ExportWireCurve { name: c.name.clone(), shape, color, font, width_mm });
    }
    Ok(out)
}

fn style_json(c: &ImportedWireCurve) -> (Option<serde_json::Value>, Option<serde_json::Value>) {
    let line_style = serde_json::to_value(from_step_font(c.presentation.font)).ok();
    let stroke_weight = serde_json::to_value(from_step_width_mm(c.presentation.width_mm)).ok();
    (line_style, stroke_weight)
}

/// Command and JSON params to add one imported wire curve as a model curve.
pub fn wire_curve_command(c: &ImportedWireCurve) -> Option<(&'static str, serde_json::Value)> {
    let name = if c.name.trim().is_empty() { "Imported curve".to_string() } else { c.name.clone() };
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let color = c.color.map(|rgb| json!([byte(rgb[0]), byte(rgb[1]), byte(rgb[2])]));
    let (line_style, stroke_weight) = style_json(c);
    match &c.shape {
        WireShape::Line { start, end } => Some((
            "curve.line",
            json!({"start": {"point": start}, "end": {"point": end}, "name": name, "color": color, "line_style": line_style, "stroke_weight": stroke_weight}),
        )),
        WireShape::Arc { start, through, end } => Some((
            "curve.arc",
            json!({"start": {"point": start}, "through": {"point": through}, "end": {"point": end}, "name": name, "color": color, "line_style": line_style, "stroke_weight": stroke_weight}),
        )),
        WireShape::Spline { fit } if fit.len() >= 3 => Some((
            "curve.spline",
            json!({"points": fit.iter().map(|p| json!({"point": p})).collect::<Vec<_>>(), "name": name, "color": color, "line_style": line_style, "stroke_weight": stroke_weight}),
        )),
        WireShape::Polyline(pts) if pts.len() >= 3 => Some((
            "curve.spline",
            json!({"points": pts.iter().map(|p| json!({"point": p})).collect::<Vec<_>>(), "name": name, "color": color, "line_style": line_style, "stroke_weight": stroke_weight}),
        )),
        // Two points are a straight line, whatever the file called them.
        WireShape::Spline { fit: pts } | WireShape::Polyline(pts) if pts.len() == 2 => Some((
            "curve.line",
            json!({"start": {"point": pts[0]}, "end": {"point": pts[1]}, "name": name, "color": color, "line_style": line_style, "stroke_weight": stroke_weight}),
        )),
        _ => None,
    }
}
