//! Sketch curve appearance for the Appearance dialog and viewport.

use solidcraft_engine::Sel;
use solidcraft_engine::Session;
use solidcraft_engine::sketch::CurveLineStyle;

/// A sketch curve selected in the browser or viewport: sketch feature id and curve id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SketchCurveRef {
    pub sketch: u64,
    pub curve: String,
}

fn sketch_id(session: &Session, sketch: Option<u64>) -> Option<u64> {
    sketch.or(session.active_sketch)
}

pub fn ref_from_sel(sel: &Sel, session: &Session) -> Option<SketchCurveRef> {
    match sel {
        Sel::SketchCurve { id, sketch } => {
            let sketch = sketch_id(session, *sketch)?;
            Some(SketchCurveRef { sketch, curve: id.clone() })
        }
        Sel::ExternalSketchCurve { sketch, id } => Some(SketchCurveRef { sketch: *sketch, curve: id.clone() }),
        _ => None,
    }
}

pub fn curve_refs_from_items(items: &[Sel], session: &Session) -> Vec<SketchCurveRef> {
    let mut out = Vec::new();
    for sel in items {
        if let Some(r) = ref_from_sel(sel, session)
            && !out.contains(&r)
        {
            out.push(r);
        }
    }
    out
}

pub fn items_are_sketch_curves(items: &[Sel], session: &Session) -> bool {
    !items.is_empty() && items.iter().all(|s| ref_from_sel(s, session).is_some())
}

/// Stored per-curve colour override on the sketch in the document.
pub fn stored_color(session: &Session, sketch_id: u64, curve_id: &str) -> Option<[u8; 3]> {
    let sk = session.doc.sketch(sketch_id).ok()?;
    let i = sk.curve_index(curve_id)?;
    sk.curves.get(i).and_then(|c| c.color)
}

pub fn stored_line_style(session: &Session, sketch_id: u64, curve_id: &str) -> Option<CurveLineStyle> {
    let sk = session.doc.sketch(sketch_id).ok()?;
    let i = sk.curve_index(curve_id)?;
    sk.curves.get(i).and_then(|c| c.line_style)
}

pub fn stored_weight_scale(session: &Session, sketch_id: u64, curve_id: &str) -> Option<f32> {
    let sk = session.doc.sketch(sketch_id).ok()?;
    let i = sk.curve_index(curve_id)?;
    sk.curves.get(i).and_then(|c| c.weight)
}
