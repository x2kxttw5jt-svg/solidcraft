//! What a curve shows besides its stroke ([`CurveMarks`]): a dot where it starts, an arrow where
//! it ends pointing the way it runs, a point at each end, and a spline's fit or control points.
//! The ends and their directions are read on the exact curve ([`curve_ends_now`]), not on its
//! drawn points.

use cad_values::Vec3;
use solidcraft_engine::doc::construct::{GeoRef, curve_ends_now};
use solidcraft_engine::doc::{Document, ModelState};
use solidcraft_engine::sketch::CurveMarks;
use solidcraft_viewport::vec::Vec3Ops as _;

use crate::gpu::{GpuScene, PaletteIndex};

/// Where a curve's marks go, in the frame its drawn points are in.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct MarkGeometry {
    /// The dot at the start.
    pub dot: Option<Vec3>,
    /// The arrow's tip at the end and the unit direction the curve runs there.
    pub arrow: Option<(Vec3, Vec3)>,
    /// End points, fit points or control points.
    pub points: Vec<Vec3>,
}

impl MarkGeometry {
    pub fn is_empty(&self) -> bool {
        self.dot.is_none() && self.arrow.is_none() && self.points.is_empty()
    }
}

/// Whether `marks` asks for anything drawn at or along the curve.
pub(crate) fn wanted(marks: &CurveMarks) -> bool {
    !marks.ends.is_none() || marks.end_points || marks.fit_points
}

/// The marks of curve `curve` (a standalone curve, a sketch curve or a 3D sketch curve) in the
/// model `st`; `fit` is its fit or control points, drawn when asked for. A standalone curve's
/// marks are in its `component`'s frame. A curve whose ends can't be read gets no end marks.
pub(crate) fn geometry(doc: &Document, st: &ModelState, curve: &GeoRef, component: u64, marks: &CurveMarks, fit: &[Vec3]) -> MarkGeometry {
    let mut out = MarkGeometry::default();
    if (!marks.ends.is_none() || marks.end_points)
        && let Ok([(start, _), (end, leaving)]) = curve_ends_now(doc, st, curve, component)
    {
        out.dot = marks.ends.dot().then_some(start);
        out.arrow = marks.ends.arrow().then_some((end, leaving));
        if marks.end_points {
            out.points.extend([start, end]);
        }
    }
    if marks.fit_points {
        out.points.extend_from_slice(fit);
    }
    out
}

/// Draw `marks` in colour `col`: `at` places a point of the curve's frame in the scene, `width`
/// is the curve's stroke in pixels and `size` the arrow's length in the model. The arrow has four
/// barbs square to each other, so it reads from any side.
pub(crate) fn draw(sc: &mut GpuScene, marks: &MarkGeometry, at: impl Fn(Vec3) -> [f32; 3], col: PaletteIndex, width: f32, size: f64, on_top: bool) {
    let dot = width + 6.0;
    let point = width + 4.0;
    if let Some(p) = marks.dot {
        sc.line(at(p), at(p), col, dot, on_top);
    }
    for p in &marks.points {
        sc.line(at(*p), at(*p), col, point, on_top);
    }
    let Some((tip, leaving)) = marks.arrow else { return };
    let Some(along) = leaving.normalized() else { return };
    let helper = if along.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
    let (Some(side), Some(other)) = (along.cross(helper).normalized(), along.cross(along.cross(helper)).normalized()) else { return };
    let base = tip - along * size;
    let spread = size * 0.4;
    for barb in [side, side * -1.0, other, other * -1.0] {
        sc.line(at(tip), at(base + barb * spread), col, width.max(1.5), on_top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_asked_for_is_nothing_drawn() {
        assert!(!wanted(&CurveMarks::default()));
        assert!(wanted(&CurveMarks { end_points: true, ..CurveMarks::default() }));
        assert!(!wanted(&CurveMarks { in_front: true, opacity: Some(0.5), ..CurveMarks::default() }));
        let mut sc = GpuScene::default();
        draw(&mut sc, &MarkGeometry::default(), |p| p.to_f32(), PaletteIndex(0), 2.0, 5.0, true);
        assert!(MarkGeometry::default().is_empty());
    }
}
