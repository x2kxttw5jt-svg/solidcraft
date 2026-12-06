//! Shared resolution of [`CurveRef`] chains into paths, segments and planar trim chains.

use solidcraft_geom::prelude::*;
use solidcraft_kernel::{self as kernel};
use solidcore_record::{Plane, Seg2, Vec3};

use crate::curve_wire::{PlanarLoop, WireRole};
use crate::eval::{self, PathCurve, ReadFrames, chain_pieces, edge_path_segments, path_curves, path_points, path_segments_at, sketch_in_feature_frame};
use crate::{CurveRef, DocError, Document, ModelState, Result, SketchId};

pub(crate) fn point_path(
    doc: &Document,
    st: &ModelState,
    entries: &[CurveRef],
    home_sketch: SketchId,
    consumer: u64,
    start: Vec3,
    role: WireRole,
) -> Result<kernel::PointPath> {
    let disconnected = role.disconnected();
    if entries.is_empty() || entries.len() > crate::curve::MAX_CURVES_IN_PATH {
        return Err(DocError::Invalid(format!(
            "{} needs 1…{} curves",
            role.label(),
            crate::curve::MAX_CURVES_IN_PATH
        )));
    }
    if entries.iter().all(|e| e.sketch_curve(home_sketch).is_some()) {
        let frames = read_frames(doc, consumer, entries, home_sketch);
        let curves = path_curves(doc, st, entries, home_sketch, consumer, &frames)?;
        if let Some(path) = path_points(&curves, start)? {
            return Ok(path);
        }
        let segs = path_segments_at(&curves, start, None)?;
        if segs.is_empty() {
            return Err(DocError::Invalid(format!("{} has no curves", role.label())));
        }
        return Ok(kernel::PointPath { pieces: vec![kernel::PathPiece::Segs(segs)] });
    }
    let pieces = mixed_pieces(doc, st, entries, home_sketch, consumer)?;
    chain_pieces(pieces, start, disconnected)?.ok_or_else(|| DocError::Invalid(format!("{} has no curves", role.label())))
}

pub(crate) fn path_segments(
    doc: &Document,
    st: &ModelState,
    entries: &[CurveRef],
    home_sketch: SketchId,
    consumer: u64,
    start: Vec3,
    profile_plane: Option<&solidcore_record::Plane>,
) -> Result<Vec<kernel::PathSeg>> {
    let frames = read_frames(doc, consumer, entries, home_sketch);
    let curves = path_curves(doc, st, entries, home_sketch, consumer, &frames)?;
    if path_points(&curves, start)?.is_some() {
        return Err(DocError::Invalid("the path uses 3D sketch splines: use a point path".into()));
    }
    path_segments_at(&curves, start, profile_plane)
}

pub(crate) fn planar_trim_chains(
    doc: &Document,
    st: &ModelState,
    entries: &[CurveRef],
    home_sketch: SketchId,
    consumer: u64,
) -> Result<(solidcore_record::Plane, Vec<Vec<Seg2>>)> {
    if entries.iter().any(|e| e.model_edge().is_some()) {
        return Err(DocError::Invalid("trim curves must be sketch or model curves, not model edges".into()));
    }
    let ss = st
        .sketch(home_sketch.0)
        .ok_or_else(|| DocError::Unknown(format!("sketch {home_sketch} (it must come earlier in the timeline)")))?;
    let ss = sketch_in_feature_frame(doc, ss, consumer)?;
    let ids: Vec<String> = entries
        .iter()
        .map(|e| match e {
            CurveRef::OfPathSketch(id) => Ok(id.clone()),
            CurveRef::OfSketch { sketch, curve } if *sketch == home_sketch => Ok(curve.clone()),
            CurveRef::OfSketch { sketch, .. } => Err(DocError::Invalid(format!(
                "trim curves from sketch {sketch} must be saved with each curve's sketch"
            ))),
            CurveRef::OfModelCurve { .. } => {
                Err(DocError::Invalid("model curves on a trim tool must be dropped onto the surface from the feature's plane (not supported as planar sketch trim yet)".into()))
            }
            CurveRef::OfModelEdge { .. } => unreachable!(),
        })
        .collect::<Result<Vec<_>>>()?;
    let chains = crate::eval::surface::curve_chains(&ss, &ids)?;
    if chains.is_empty() {
        return Err(DocError::Invalid(format!("sketch `{}` has no curves to trim with", ss.name)));
    }
    Ok((ss.plane, chains))
}

pub(crate) fn closed_planar_loop(
    doc: &Document,
    st: &ModelState,
    entries: &[CurveRef],
    home_sketch: SketchId,
    consumer: u64,
) -> Result<PlanarLoop> {
    let (plane, chains) = planar_trim_chains(doc, st, entries, home_sketch, consumer)?;
    if chains.len() != 1 {
        return Err(DocError::Invalid("the curves must form one closed loop".into()));
    }
    let chain = &chains[0];
    let first = chain.first().ok_or_else(|| DocError::Invalid("empty loop".into()))?;
    let last = chain.last().ok_or_else(|| DocError::Invalid("empty loop".into()))?;
    let closed = plane.to_world(first.start()).dist(plane.to_world(last.end())) <= 1e-3;
    if !closed {
        return Err(DocError::Invalid("the curves must form a closed planar loop for this feature".into()));
    }
    Ok(PlanarLoop { plane, chains })
}

fn read_frames(doc: &Document, consumer: u64, entries: &[CurveRef], home_sketch: SketchId) -> ReadFrames {
    let owner = |sketch: u64| doc.feature(sketch).map(|f| f.component).unwrap_or(0);
    let mut owners = Vec::new();
    for entry in entries {
        if let Some(id) = entry.model_id() {
            owners.push(doc.feature(id).map(|f| f.component).unwrap_or(0));
        } else if let Some((sk, _)) = entry.sketch_curve(home_sketch) {
            owners.push(owner(sk.0));
        }
    }
    ReadFrames { captured: None, consumer }
}

fn mixed_pieces(
    doc: &Document,
    st: &ModelState,
    entries: &[CurveRef],
    home_sketch: SketchId,
    consumer: u64,
) -> Result<Vec<kernel::PathPiece>> {
    let mut pieces = Vec::with_capacity(entries.len());
    let inverse = crate::mat_inverse(&doc.component_transform(consumer))
        .ok_or_else(|| DocError::Invalid("path consumer frame is not invertible".into()))?;
    for entry in entries {
        if let Some(id) = entry.model_id() {
            let solved = st
                .model_curves
                .iter()
                .find(|c| c.feature == id)
                .ok_or_else(|| DocError::Unknown(format!("model curve {id} (it must come earlier in the timeline)")))?;
            let shape = solved.shape.in_frame(doc, solved.component, consumer)?;
            pieces.push(shape.to_piece()?);
            continue;
        }
        if let Some((body, point)) = entry.model_edge() {
            let nan = Vec3::new(f64::NAN, f64::NAN, f64::NAN);
            let segs = edge_path_segments(st, body, std::slice::from_ref(point), nan, None)?;
            pieces.push(kernel::PathPiece::Segs(segs));
            continue;
        }
        let (sk, id) = entry
            .sketch_curve(home_sketch)
            .ok_or_else(|| DocError::Invalid("a path entry must be a sketch curve, model curve or model edge".into()))?;
        let rs = st.sketch(sk.0).ok_or_else(|| DocError::Unknown(format!("sketch {sk} (it must come earlier in the timeline)")))?;
        let owner = doc.feature(sk.0).map(|f| f.component).unwrap_or(0);
        let frames = ReadFrames { captured: None, consumer };
        let rel = frames.relative(doc, owner)?;
        let ss = std::rc::Rc::new(eval::path_with_frame(rs, &rel, &inverse)?.into_owned());
        let pc = PathCurve { ss, id: id.to_string() };
        pieces.push(sketch_piece(&pc)?);
    }
    Ok(pieces)
}

fn sketch_piece(c: &PathCurve) -> Result<kernel::PathPiece> {
    if let Some(wi) = c.ss.sketch.wire_index(&c.id) {
        return Ok(match c.ss.sketch.wires.get(wi) {
            Some(solidcraft_sketch::Wire { arc: Some(arc), .. }) => {
                let x = (arc.start - arc.center).normalized().ok_or_else(|| DocError::Invalid("a 3D arc of no radius".into()))?;
                let y = arc.normal.cross(x);
                let frame = solidcore_record::brep::Frame { origin: arc.center.into(), x_axis: x.into(), y_axis: y.into() };
                let circle = solidcore_record::brep::Curve::Circle { frame, radius: arc.radius };
                kernel::PathPiece::Segs(kernel::curve_path(&circle, [0.0, solidcraft_sketch::arc_sweep(&arc)])?)
            }
            Some(w) if w.control.is_some() => {
                let cv = w.control_curve().ok_or_else(|| DocError::Invalid(format!("3D control point spline `{}` has no curve", w.id)))?;
                kernel::PathPiece::Segs(kernel::curve_path(&cv.curve, cv.interval)?)
            }
            Some(w) if w.fit.len() >= 3 => kernel::PathPiece::Spline { fit: w.fit.clone(), reversed: false },
            Some(w) if !w.exact.is_empty() => {
                let mut segs = Vec::new();
                for cv in &w.exact {
                    segs.extend(kernel::curve_path(&cv.curve, cv.interval)?);
                }
                kernel::PathPiece::Segs(segs)
            }
            w => kernel::PathPiece::Polyline(w.map(|w| w.pts.clone()).unwrap_or_default()),
        });
    }
    let ci = c.ss.sketch.curve_index(&c.id).ok_or_else(|| DocError::Unknown(format!("path curve `{}`", c.id)))?;
    let segs = c.ss.sketch.exact_segs(ci).unwrap_or_else(|| c.ss.sketch.segs(ci));
    Ok(kernel::PathPiece::Segs(segs.iter().map(|s| kernel::PathSeg::of_sketch(&c.ss.plane, s)).collect()))
}