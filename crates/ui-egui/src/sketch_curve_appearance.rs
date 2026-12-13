//! Sketch curve appearance for the Appearance dialog and viewport.

use solidcraft_engine::Sel;
use solidcraft_engine::Session;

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
