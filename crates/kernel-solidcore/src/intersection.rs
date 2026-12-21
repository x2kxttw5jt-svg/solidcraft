//! Where two bodies meet, each whole or one face of it: the edges SMLib's imprint of the first by
//! the second makes (`capi/include/smlib.h`, "Imprint": each face the tool meets is cut along the
//! intersection). SMLib intersects the faces' surfaces and trims each curve to both faces, so an
//! edge it makes is exactly where they meet: its record curve (a B-spline SMLib fitted within its
//! tolerance, or the line, circle or ellipse it is) on its interval. Which edges are new comes from
//! the imprint's own history: an edge no edge of either operand became.

use solidcore_record::Vec3;
use solidcore_record::brep::Curve;
use solidcraft_geom::prelude::*;

use crate::body::{Body, MeshTolerance};
use crate::{KernelError, Result};

pub use solidcraft_kernel_api::op_values::MeetingEdge;

fn failed(what: &str, e: impl crate::Cause) -> KernelError {
    crate::smlib_error(format!("SMLib intersection curve: {what}"), e)
}

/// `body` itself, or its faces `faces` (in its face order) alone as a surface body.
fn part(body: &Body, faces: Option<&[usize]>) -> Result<Body> {
    let Some(faces) = faces else { return Ok(body.clone()) };
    let count = body.record().faces.len();
    if let Some(f) = faces.iter().find(|f| **f >= count) {
        return Err(KernelError::Invalid(format!("the body has no face {f}")));
    }
    if faces.is_empty() {
        return Err(KernelError::Invalid("no face given".into()));
    }
    let taken: Vec<(usize, bool)> = faces.iter().map(|f| (*f, false)).collect();
    crate::surfaces::taken(body, body.record(), &taken)
}

/// An edge the imprint places inside a face without cutting it counts (`imprint_edges`): where
/// `b` stops inside a face of `a` (a wall swept from a spline meeting a face wider than it), the
/// curve where they meet cuts no face, and the imprint's face-cut flag alone said they met
/// nowhere (solidcore#3563).
fn imprint(a: &Body, a_face: Option<&[usize]>, b: &Body, b_face: Option<&[usize]>) -> Result<Option<solidcraft_smlib::Brep>> {
    let (a, b) = (part(a, a_face)?, part(b, b_face)?);
    let ta = a.smlib()?.tagged(0).map_err(|e| failed("tag", e))?;
    let tb = b.smlib()?.tagged(1).map_err(|e| failed("tag", e))?;
    ta.imprint_edges(&tb).map_err(|e| failed("imprint", e))
}

fn new_edges(cut: &solidcraft_smlib::Brep) -> Result<impl Iterator<Item = usize>> {
    let history = cut.history().map_err(|e| failed("history", e))?;
    Ok(history.edges.into_iter().enumerate().filter_map(|(i, e)| e.origins.is_empty().then_some(i)))
}

/// Whether the imprint makes an edge that neither operand already had.
pub(crate) fn has_meeting_edges(a: &Body, a_face: Option<&[usize]>, b: &Body, b_face: Option<&[usize]>) -> Result<bool> {
    let Some(cut) = imprint(a, a_face, b, b_face)? else { return Ok(false) };
    let has_edge = new_edges(&cut)?.next().is_some();
    Ok(has_edge)
}

/// The imprint's body and the indices of its new edges in record order numbering.
pub(crate) fn imprinted_edges(a: &Body, a_face: Option<&[usize]>, b: &Body, b_face: Option<&[usize]>) -> Result<Option<(Body, Vec<usize>)>> {
    let Some(cut) = imprint(a, a_face, b, b_face)? else { return Ok(None) };
    let indices: Vec<_> = new_edges(&cut)?.collect();
    if indices.is_empty() {
        return Ok(None);
    }
    let (body, order) = crate::native::body_from_smlib_ordered(&cut)?;
    let order = order.ok_or_else(|| failed("history", "the imprint's edges cannot be numbered"))?;
    let indices = indices
        .into_iter()
        .map(|i| {
            let at = if order.edges.is_empty() { Some(i) } else { order.edges.get(i).copied() };
            at.filter(|&at| at < body.record().edges.len()).ok_or_else(|| failed("history", format!("edge {i} is not in the imprinted body")))
        })
        .collect::<Result<_>>()?;
    Ok(Some((body, indices)))
}

/// Where `a` (or its faces `a_face`) meets `b` (or its faces `b_face`): every edge SMLib's imprint
/// makes, with a polyline for drawing it at the requested `chord` tolerance. Empty where they
/// do not meet.
pub fn meeting_edges(a: &Body, a_face: Option<&[usize]>, b: &Body, b_face: Option<&[usize]>, chord: f64) -> Result<Vec<MeetingEdge>> {
    let Some((body, indices)) = imprinted_edges(a, a_face, b, b_face)? else { return Ok(Vec::new()) };
    let record = body.record();
    let tolerance = MeshTolerance::chord(chord);
    let size = body.size();
    let mut out = Vec::new();
    for at in indices {
        let e = record.edges.get(at).ok_or_else(|| failed("history", format!("edge {at} is not in the imprinted body")))?;
        let points = solidcore_tess::edge_curve_points(record, at, tolerance, size).map_err(crate::tess_error)?.into_iter().map(Into::into).collect();
        out.push(MeetingEdge { curve: e.parameters().clone(), interval: e.interval, points });
    }
    Ok(out)
}

/// Where `curve` over `interval` meets faces `faces` of `body` (every face when `None`): the
/// points the kernel finds where the curve crosses or touches each face, trimmed to the face and
/// to the asked piece of the curve (solidcore-ops' `curve_face_points`), each kept once. Empty
/// where they do not meet; a part of the curve lying on a face gives no point.
pub fn curve_face_points(body: &Body, faces: Option<&[usize]>, curve: &Curve, interval: [f64; 2]) -> Result<Vec<Vec3>> {
    let form = body.ops_body_result("a curve meeting a face", || KernelError::Invalid("a mesh body has no exact faces to meet".into()))?;
    let (ops, order) = (&form.0, &form.1);
    let count = body.record().faces.len();
    let all: Vec<usize> = (0..count).collect();
    let faces = faces.unwrap_or(&all);
    if let Some(f) = faces.iter().find(|f| **f >= count) {
        return Err(KernelError::Invalid(format!("the body has no face {f}")));
    }
    let tol = body.tolerance().max(1e-9);
    let mut out: Vec<Vec3> = Vec::new();
    for &face in faces {
        let found = solidcore_ops::curve_face::curve_face_points(ops, order, face, curve, interval, tol)
            .map_err(|e| crate::body::ops_failure("a curve meeting a face", e))?;
        for p in found {
            let p = Vec3::new(p[0], p[1], p[2]);
            // A crossing on an edge two faces share is found on both.
            if !out.iter().any(|q| q.dist(p) <= 10.0 * tol) {
                out.push(p);
            }
        }
    }
    Ok(out)
}
