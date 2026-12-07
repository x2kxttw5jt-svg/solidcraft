//! Model curves in STEP wireframe export and import as timeline model-curve features.

use serde_json::json;
use solidcraft_doc::{curve::CurveShape, Document, ModelState};
use solidcraft_kernel::{ExportWireCurve, ImportedWireCurve, WireShape};

/// Maps an evaluated model curve to STEP wire geometry.
pub fn wire_shape(shape: &CurveShape) -> WireShape {
    match shape {
        CurveShape::Line { a, b } => WireShape::Line { start: [a.x, a.y, a.z], end: [b.x, b.y, b.z] },
        CurveShape::Arc { a, b, c } => WireShape::Arc { start: [a.x, a.y, a.z], through: [b.x, b.y, b.z], end: [c.x, c.y, c.z] },
        CurveShape::Spline { fit } => {
            WireShape::Spline { fit: fit.iter().map(|p| [p.x, p.y, p.z]).collect() }
        }
    }
}

/// Wire curves of `component` in that component's frame, optionally filtered by `include`.
pub fn export_wire_curves(state: &ModelState, doc: &Document, include: bool, component: u64) -> Vec<ExportWireCurve> {
    if !include {
        return Vec::new();
    }
    state
        .model_curves
        .iter()
        .filter(|c| c.component == component)
        .filter_map(|c| {
            let shape = if c.component == component {
                c.shape.clone()
            } else {
                c.shape.in_frame(doc, c.component, component).ok()?
            };
            let shape = wire_shape(&shape);
            let color = c.color.map(|rgb| [rgb[0] as f32 / 255.0, rgb[1] as f32 / 255.0, rgb[2] as f32 / 255.0]);
            Some(ExportWireCurve { name: c.name.clone(), shape, color })
        })
        .collect()
}

/// Command and JSON params to add one imported wire curve as a model curve.
pub fn wire_curve_command(c: &ImportedWireCurve) -> Option<(&'static str, serde_json::Value)> {
    let name = if c.name.trim().is_empty() { "Imported curve".to_string() } else { c.name.clone() };
    let color = c.color.map(|rgb| json!([ (rgb[0] * 255.0) as u8, (rgb[1] * 255.0) as u8, (rgb[2] * 255.0) as u8 ]));
    match &c.shape {
        WireShape::Line { start, end } => Some((
            "curve.line",
            json!({"start": {"point": start}, "end": {"point": end}, "name": name, "color": color}),
        )),
        WireShape::Arc { start, through, end } => Some((
            "curve.arc",
            json!({"start": {"point": start}, "through": {"point": through}, "end": {"point": end}, "name": name, "color": color}),
        )),
        WireShape::Spline { fit } if fit.len() >= 3 => Some((
            "curve.spline",
            json!({"points": fit.iter().map(|p| json!({"point": p})).collect::<Vec<_>>(), "name": name, "color": color}),
        )),
        WireShape::Polyline(pts) if pts.len() >= 3 => Some((
            "curve.spline",
            json!({"points": pts.iter().map(|p| json!({"point": p})).collect::<Vec<_>>(), "name": name, "color": color}),
        )),
        _ => None,
    }
}