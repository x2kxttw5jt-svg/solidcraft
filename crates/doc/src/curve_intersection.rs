//! An intersection curve: where entities (faces, bodies, planes, curves and edges) meet tools of
//! the same kinds. Two surfaces meet in curves; a curve meets a face or plane in points. Every
//! entity is crossed with every tool, on the exact geometry.

use cad_values::{Plane, Vec3};
use solidcraft_geom::prelude::*;
use solidcraft_sketch::WireCurve;

use crate::construct::{Ctx, GeoRef};
use crate::project3d::Side;
use crate::{DocError, ModelBody, Result};

/// The most entities and tools one intersection takes, each list.
pub const MAX_INTERSECTION_INPUTS: usize = 64;

/// What an intersection made: its curves, each its exact pieces in order along it, and the points
/// where curves cross faces or planes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Crossings {
    pub curves: Vec<Vec<WireCurve>>,
    pub points: Vec<Vec3>,
}

/// One input as it is crossed: a body or some of its faces, a plane, or a curve's exact pieces.
enum Input<'a> {
    Part { body: &'a ModelBody, faces: Option<Vec<usize>> },
    Plane(Plane),
    Curve { pieces: Vec<WireCurve>, name: String },
}

impl Input<'_> {
    fn name(&self) -> String {
        match self {
            Input::Part { body, faces: None } => format!("body `{}`", body.name),
            Input::Part { body, faces: Some(_) } => format!("faces of `{}`", body.name),
            Input::Plane(_) => "the plane".into(),
            Input::Curve { name, .. } => name.clone(),
        }
    }
}

/// One side of an intersection as saved: picked geometry and whole bodies by name.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Picks<'s> {
    pub refs: &'s [GeoRef],
    pub bodies: &'s [crate::BodyName],
}

/// `picks` as inputs: picked faces grouped by their body, so the faces of one body are crossed
/// as one patch and their curves run on across the faces' shared edges. A model curve is
/// crossed as its exact pieces, in the intersection's frame; each curve of an intersection
/// feature is one input.
fn inputs<'a>(ctx: &Ctx<'a>, picks: Picks<'_>, what: &str) -> Result<Vec<Input<'a>>> {
    let Picks { refs, bodies } = picks;
    if refs.len() + bodies.len() > MAX_INTERSECTION_INPUTS {
        return Err(DocError::Invalid(format!("an intersection takes at most {MAX_INTERSECTION_INPUTS} {what}")));
    }
    let mut out: Vec<Input<'a>> = Vec::new();
    for name in bodies {
        let body = ctx.st.body(name).ok_or_else(|| DocError::Unknown(format!("body `{name}`")))?;
        out.push(Input::Part { body, faces: None });
    }
    for g in refs {
        match g {
            GeoRef::Face { .. } => {
                let (body, face) = crate::construct::face_pick(ctx.st, g)?;
                let same = out.iter_mut().find_map(|i| match i {
                    Input::Part { body: b, faces } if b.name == body.name => Some(faces),
                    _ => None,
                });
                match same {
                    // The whole body is already in the list.
                    Some(None) => {}
                    Some(Some(faces)) => {
                        if !faces.contains(&face) {
                            faces.push(face);
                        }
                    }
                    None => out.push(Input::Part { body, faces: Some(vec![face]) }),
                }
            }
            GeoRef::Plane { .. } | GeoRef::Datum { .. } | GeoRef::SketchPlane { .. } => out.push(Input::Plane(crate::construct::plane(ctx, g)?)),
            GeoRef::SketchCurve { curve, .. } => {
                let pieces = crate::construct::curve_pieces(ctx, g)?;
                if pieces.is_empty() {
                    return Err(DocError::Unknown(format!("curve `{curve}`")));
                }
                out.push(Input::Curve { pieces, name: format!("curve `{curve}`") });
            }
            GeoRef::ModelCurve { feature } => {
                let solved: Vec<_> = ctx.st.model_curves.iter().filter(|c| c.feature == *feature).collect();
                let Some(first) = solved.first() else {
                    return Err(DocError::Unknown(format!("curve {feature} (it must come earlier in the timeline)")));
                };
                let name = format!("curve `{}`", first.name);
                for c in solved {
                    let pieces = c.shape.in_frame(ctx.doc, c.component, ctx.component)?.exact_pieces()?;
                    out.push(Input::Curve { pieces, name: name.clone() });
                }
            }
            GeoRef::Edge { name, .. } => {
                let pieces = crate::construct::curve_pieces(ctx, g)?;
                if pieces.is_empty() {
                    return Err(DocError::reselect(name.as_deref().unwrap_or("the edge")));
                }
                out.push(Input::Curve { pieces, name: name.as_ref().map_or_else(|| "an edge".into(), |n| format!("edge `{n}`")) });
            }
            _ => return Err(DocError::Invalid(format!("the {what} of an intersection are faces, bodies, planes, curves or edges"))),
        }
    }
    Ok(out)
}

/// Where each of `entities` meets each of `tools`. Curves joined end to end where they meet
/// unless `separate`, then one per exact piece. Nothing meeting at all is refused, so a pick that
/// moved away shows as an error, not as an empty feature.
pub(crate) fn crossings<'a>(ctx: &Ctx<'a>, entities: Picks<'_>, tools: Picks<'_>, separate: bool) -> Result<Crossings> {
    let es = inputs(ctx, entities, "entities")?;
    let ts = inputs(ctx, tools, "tools")?;
    if es.is_empty() || ts.is_empty() {
        return Err(DocError::Invalid("an intersection needs at least one entity and one tool".into()));
    }
    // The bodies' tolerance: curve ends and points closer than ten times it are one.
    let tol = 10.0
        * es.iter()
            .chain(&ts)
            .filter_map(|i| match i {
                Input::Part { body, .. } => Some(body.body.tolerance()),
                _ => None,
            })
            .fold(1e-7, f64::max);
    let mut wires: Vec<(Vec<Vec3>, Vec<WireCurve>)> = Vec::new();
    let mut points: Vec<Vec3> = Vec::new();
    for e in &es {
        for t in &ts {
            let (en, tn) = (e.name(), t.name());
            match (e, t) {
                (Input::Curve { .. }, Input::Curve { .. }) => {
                    return Err(DocError::Invalid(format!("{en} and {tn} are both curves: pick a face, body or plane on one side")));
                }
                (Input::Curve { pieces, .. }, Input::Plane(p)) | (Input::Plane(p), Input::Curve { pieces, .. }) => {
                    let refs: Vec<_> = pieces.iter().map(|w| (&w.curve, w.interval)).collect();
                    let found = crate::kernel::curves::piece_plane_crossings(&refs, p).map_err(|e| DocError::Invalid(e.to_string()))?;
                    points.extend(found.into_iter().map(|q| p.to_world(q)));
                }
                (Input::Curve { pieces, .. }, Input::Part { body, faces }) | (Input::Part { body, faces }, Input::Curve { pieces, .. }) => {
                    for w in pieces {
                        points.extend(crate::kernel::curve_face_points(&body.body, faces.as_deref(), &w.curve, w.interval)?);
                    }
                }
                (a, b) => {
                    let side = |i: &Input<'a>| match i {
                        Input::Part { body, faces } => Some(Side::Part(body, faces.clone())),
                        Input::Plane(p) => Some(Side::Plane(*p)),
                        Input::Curve { .. } => None,
                    };
                    let (Some(sa), Some(sb)) = (side(a), side(b)) else { continue };
                    let mut found = crate::project3d::meeting(sa, sb, [&en, &tn])?;
                    // A face lying in the plane, or an edge lying in it, meets the plane along
                    // its edges: the surface crossing leaves those out, so add them here.
                    if let (Input::Part { body, faces }, Input::Plane(p)) | (Input::Plane(p), Input::Part { body, faces }) = (a, b) {
                        found.extend(edges_in_plane(body, faces.as_deref(), p, tol, &found));
                    }
                    wires.extend(found);
                }
            }
        }
    }
    let mut unique: Vec<Vec3> = Vec::new();
    for p in points {
        if p.is_finite() && !unique.iter().any(|q| q.dist(p) <= tol) {
            unique.push(p);
        }
    }
    let curves: Vec<Vec<WireCurve>> = if separate {
        wires.into_iter().flat_map(|(_, pieces)| pieces.into_iter().map(|w| vec![w])).collect()
    } else {
        crate::project3d::join_curves(wires, tol).into_iter().map(|(_, pieces)| pieces).filter(|p| !p.is_empty()).collect()
    };
    if curves.is_empty() && unique.is_empty() {
        return Err(DocError::Invalid("the entities and tools do not meet".into()));
    }
    Ok(Crossings { curves, points: unique })
}

/// The edges of `body` (of `faces` where given) that lie in `plane`, as wires, leaving out
/// those a wire of `found` already covers. Exact: the kernel's in-plane test, then the edge's
/// own points at its ends and middle within `tol` of the plane.
fn edges_in_plane(
    body: &ModelBody,
    faces: Option<&[usize]>,
    plane: &Plane,
    tol: f64,
    found: &[(Vec<Vec3>, Vec<WireCurve>)],
) -> Vec<(Vec<Vec3>, Vec<WireCurve>)> {
    if body.body.is_mesh() {
        return Vec::new();
    }
    let Ok(record) = body.body.try_record() else { return Vec::new() };
    let mut cands: Vec<usize> = match faces {
        Some(fs) => fs.iter().flat_map(|&f| crate::kernel::face_edge_indices(&body.body, f)).collect(),
        None => (0..record.edges.len()).collect(),
    };
    cands.sort_unstable();
    cands.dedup();
    let flat = body.body.planar_edges(plane, &cands);
    let normal = plane.normal();
    let off = |q: Vec3| cad_geom::vector::distance_along(q.into(), plane.origin.into(), normal.into()).abs();
    let mut out = Vec::new();
    for (&i, lies) in cands.iter().zip(flat) {
        let Some(e) = record.edges.get(i) else { continue };
        if lies.is_none() {
            continue;
        }
        let [t0, t1] = e.interval;
        let at = |t: f64| crate::kernel::curves::curve_point(e.parameters(), t);
        let (Some(a), Some(m), Some(b)) = (at(t0), at(0.5 * (t0 + t1)), at(t1)) else { continue };
        if [a, m, b].into_iter().any(|q| !q.is_finite() || off(q) > tol) {
            continue;
        }
        let covered = found.iter().chain(out.iter()).any(|(pts, _): &(Vec<Vec3>, Vec<WireCurve>)| pts.iter().any(|q| q.dist(m) <= tol));
        if covered {
            continue;
        }
        out.push((vec![a, m, b], vec![WireCurve { curve: e.parameters().clone(), interval: e.interval }]));
    }
    out
}
