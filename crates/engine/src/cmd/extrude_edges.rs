//! Extrude from a chain of a body's edges: the edges are projected into a sketch on their
//! supporting plane, then extruded like sketch geometry.

use serde_json::{Value, json};
use solidcore_record::{Plane, Vec3};
use solidcraft_doc::{Position, ProfileSel, ThinWall};
use solidcraft_geom::prelude::*;

use crate::params::{bad, str_, vec3};
use crate::{Result, Session};

/// Built extrude input from model edges (see [`edge_profile_extrude`]).
pub(super) struct EdgeProfilePlan {
    pub sketch: u64,
    pub profiles: ProfileSel,
    pub thin: Option<ThinWall>,
    pub surface: bool,
    pub body: String,
    pub edges: Vec<Position>,
}

/// Points on the edges of an extrude profile (`profile_edges`), one per edge of the chain.
pub(super) fn profile_edge_points(p: &Value, cmd: &str) -> Result<Vec<Position>> {
    let a = p.get("profile_edges").and_then(Value::as_array).ok_or_else(|| bad(cmd, "`profile_edges` must be a list of points"))?;
    if a.is_empty() || a.len() > 1000 {
        return Err(bad(cmd, "the profile needs 1…1000 edges"));
    }
    a.iter()
        .map(|e| vec3(e).map(Position::from).ok_or_else(|| bad(cmd, "each `profile_edges` entry must be a point [x,y,z]")))
        .collect()
}

/// Whether `profile_body` / `profile_edges` are set (model-edge extrude input).
pub(super) fn has_profile_edges(p: &Value) -> bool {
    p.get("profile_body").is_some_and(|b| !b.is_null()) || p.get("profile_edges").is_some_and(|e| !e.is_null())
}

/// Refuse mixed profile inputs.
pub(super) fn refuse_mixed_profile_inputs(p: &Value, cmd: &str) -> Result<()> {
    if !has_profile_edges(p) {
        return Ok(());
    }
    if p.get("face").is_some() || p.get("faces").is_some() {
        return Err(bad(cmd, "`profile_body` and `profile_edges` cannot be combined with `face` or `faces`"));
    }
    if p.get("sketch").is_some() || p.get("profiles").is_some() {
        return Err(bad(cmd, "`profile_body` and `profile_edges` cannot be combined with `sketch` or `profiles`"));
    }
    Ok(())
}

/// Build a sketch profile from `profile_body` and `profile_edges` when present.
pub(super) fn edge_profile_extrude(s: &mut Session, p: &Value, cmd: &str) -> Result<Option<EdgeProfilePlan>> {
    refuse_mixed_profile_inputs(p, cmd)?;
    if !has_profile_edges(p) {
        return Ok(None);
    }
    let body = str_(p, "profile_body").ok_or_else(|| bad(cmd, "`profile_body` must be a body name"))?;
    if s.model.state().body(body).is_none() {
        return Err(bad(cmd, format!("no body `{body}`")));
    }
    let picks = profile_edge_points(p, cmd)?;
    let st = s.model.state();
    let mb = st.body(body).ok_or_else(|| bad(cmd, format!("no body `{body}`")))?;
    let points: Vec<Vec3> = picks.iter().map(|p| p.0).collect();
    let chain = solidcraft_kernel::chain(&mb.body, &points).map_err(|e| bad(cmd, e.to_string()))?;
    let closed = solidcraft_kernel::chain_closes(&mb.body, &chain);
    let plane = support_plane(&mb.body, &chain, &points, cmd)?;
    let planar = chain_is_planar(&mb.body, &chain, &plane)?;
    let want_thin = p.get("thin").and_then(Value::as_bool) == Some(true);
    let want_surface = p.get("surface").and_then(Value::as_bool) == Some(true);
    let open = !closed;
    if open && !want_thin && !want_surface {
        return Err(bad(
            cmd,
            "an open chain of edges needs a thin extrude (`thin: true`) or a surface extrude (`surface: true`); closed planar loops can make a solid",
        ));
    }
    if !planar && !open && !want_thin && !want_surface {
        return Err(bad(
            cmd,
            "a non-planar closed loop cannot be extruded as a solid profile yet; use `thin: true` or `surface: true`, or pick edges that lie in one plane",
        ));
    }
    let (sketch, curve_ids) = sketch_with_projected_edges(s, body, &plane, &points, cmd)?;
    let surface = want_surface || (open && !want_thin);
    let thin = if want_thin || (open && !surface) {
        // The profile sketch sits at the history marker; refresh so thin extrude can read it.
        s.refresh();
        Some(super::features::thin_wall_param(s, p, sketch, &curve_ids, cmd)?)
    } else {
        None
    };
    let profiles = if thin.is_some() {
        ProfileSel::All
    } else if surface {
        ProfileSel::Curves { loops: vec![curve_ids], sides: vec![] }
    } else {
        ProfileSel::All
    };
    Ok(Some(EdgeProfilePlan { sketch, profiles, thin, surface, body: body.to_string(), edges: picks }))
}

fn edge_faces(body: &solidcraft_kernel::Body, edge: usize) -> Vec<usize> {
    body.record().edges.get(edge).map_or(Vec::new(), |e| e.uses.iter().map(|u| u.face as usize).collect())
}

fn chain_is_planar(body: &solidcraft_kernel::Body, chain: &[(usize, bool)], plane: &Plane) -> Result<bool> {
    let n = plane.normal();
    let o = plane.origin;
    let tol = body.planar_edges_tolerance();
    for (e, _) in chain {
        if let Ok(Some(mid)) = solidcraft_kernel::edge_middle(body, *e) {
            if ((mid - o).dot(n)).abs() > tol {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn plane_from_normal(origin: Vec3, normal: Vec3) -> Plane {
    let n = normal.normalized().unwrap_or(Vec3::Z);
    let x = if n.cross(Vec3::X).len() > 1e-6 {
        n.cross(Vec3::X).normalized().unwrap_or(Vec3::X)
    } else {
        Vec3::Y
    };
    let y = n.cross(x).normalized().unwrap_or(Vec3::Y);
    Plane { origin, x, y }
}

fn support_plane(body: &solidcraft_kernel::Body, chain: &[(usize, bool)], picks: &[Vec3], cmd: &str) -> Result<Plane> {
    let mut face_votes: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for (e, _) in chain {
        for f in edge_faces(body, *e) {
            *face_votes.entry(f).or_default() += 1;
        }
    }
    if let Some((fi, _)) = face_votes.iter().max_by_key(|(_, c)| *c) {
        if let Some(p) = body.planar_face(*fi) {
            let n = p.normal();
            let o = p.origin;
            let tol = body.planar_edges_tolerance();
            if picks.iter().all(|pt| ((*pt - o).dot(n)).abs() <= tol) {
                return Ok(p);
            }
        }
    }
    let Some(&first) = picks.first() else { return Err(bad(cmd, "no edges")) };
    let mut others: Vec<Vec3> = picks.iter().copied().skip(1).filter(|p| p.dist(first) > 1e-9).collect();
    if others.is_empty() {
        for (e, _) in chain {
            if let Ok(Some(mid)) = solidcraft_kernel::edge_middle(body, *e) {
                if mid.dist(first) > 1e-9 {
                    others.push(mid);
                }
            }
        }
    }
    let Some(a) = others.first().copied() else {
        return Err(bad(cmd, "the picked edges do not define a plane; pick more edges or use Thin Extrude"));
    };
    let Some(b) = others.iter().find(|p| ((**p - first).cross(a - first).len()) > 1e-9).copied() else {
        return Err(bad(cmd, "the picked edges are collinear; pick edges that span a plane"));
    };
    let n = (a - first).cross(b - first).normalized().ok_or_else(|| bad(cmd, "the picked edges do not define a plane"))?;
    let tol = body.planar_edges_tolerance();
    if picks.iter().any(|p| ((*p - first).dot(n)).abs() > tol) {
        return Err(bad(cmd, "the picked edges do not lie in one plane; use `thin: true` or `surface: true` for a non-planar chain"));
    }
    Ok(plane_from_normal(first, n))
}

fn sketch_with_projected_edges(s: &mut Session, body: &str, plane: &Plane, edge_points: &[Vec3], cmd: &str) -> Result<(u64, Vec<String>)> {
    let run = |s: &mut Session, id: &str, p: Value| -> Result<Value> {
        let spec = crate::find_command(id).ok_or_else(|| bad(cmd, id))?;
        (spec.run)(s, &p)
    };
    let sketch_name = s.doc.unique_name("Edge profile");
    let r = run(
        s,
        "sketch.create",
        json!({
            "plane": {
                "origin": [plane.origin.x, plane.origin.y, plane.origin.z],
                "x_dir": [plane.x.x, plane.x.y, plane.x.z],
                "y_dir": [plane.y.x, plane.y.y, plane.y.z],
            },
            "name": sketch_name,
        }),
    )?;
    let sid = r.get("sketch").and_then(Value::as_u64).ok_or_else(|| bad(cmd, "could not start a sketch on the edge plane"))?;
    let refs: Vec<Value> = edge_points.iter().map(|p| json!({"edge": [p.x, p.y, p.z], "body": body})).collect();
    let construction = s.project_construction;
    s.project_construction = false;
    let pr = run(
        s,
        "sketch.project",
        json!({"refs": refs, "projection_link": true, "construction": false}),
    );
    s.project_construction = construction;
    let pr = pr?;
    // Nested `sketch.project` runs skip `Session::with_created`; curve ids live on `links`.
    let curves: Vec<String> = pr
        .get("links")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|link| {
            link.get("curves")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_string))
        })
        .collect();
    if curves.is_empty() {
        return Err(bad(cmd, "could not project the picked edges into a sketch"));
    }
    Ok((sid, curves))
}