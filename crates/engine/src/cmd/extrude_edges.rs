//! Extrude from a chain of a body's edges: the edges are projected into a sketch on their
//! supporting plane, then extruded like sketch geometry.

use serde_json::{Value, json};
use solidcraft_doc::{Position, ProfileSel, ThinWall};
use solidcraft_geom::PlaneGeom;
use solidcraft_kernel::api::{Plane, Vec3};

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
    a.iter().map(|e| vec3(e).map(Position::from).ok_or_else(|| bad(cmd, "each `profile_edges` entry must be a point [x,y,z]"))).collect()
}

/// Whether `profile_body` / `profile_edges` are set (model-edge extrude input).
pub(super) fn has_profile_edges(p: &Value) -> bool {
    p.get("profile_body").is_some_and(|b| !b.is_null()) || p.get("profile_edges").is_some_and(|e| !e.is_null())
}

/// Whether an extrude from model edges makes a sheet: `surface` asked for, or an open chain
/// with no thin wall asked for ([`edge_profile_extrude`]). A sheet is New Body only.
pub(crate) fn edge_profile_is_sheet(s: &Session, p: &Value) -> bool {
    if !has_profile_edges(p) || p.get("thin").and_then(Value::as_bool) == Some(true) {
        return false;
    }
    if p.get("surface").and_then(Value::as_bool) == Some(true) {
        return true;
    }
    let (Some(body), Ok(picks)) = (str_(p, "profile_body"), profile_edge_points(p, "solid.extrude")) else { return false };
    let st = s.model.state();
    let Some(mb) = st.body(body) else { return false };
    let points: Vec<Vec3> = picks.iter().map(|p| p.0).collect();
    solidcraft_kernel::chain(&mb.body, &points).is_ok_and(|chain| !solidcraft_kernel::chain_closes(&mb.body, &chain))
}

/// Where an extrude from model edges starts and which way is positive, for previews and `operation: auto`.
pub(crate) fn extrude_base_from_edges(s: &Session, p: &Value) -> Option<(Vec3, Vec3)> {
    const STEP_MM: f64 = 0.1;
    let cmd = "solid.extrude";
    if !has_profile_edges(p) {
        return None;
    }
    let body_name = str_(p, "profile_body")?;
    let picks = profile_edge_points(p, cmd).ok()?;
    if picks.is_empty() {
        return None;
    }
    let st = s.model.state();
    let mb = st.body(body_name)?;
    let points: Vec<Vec3> = picks.iter().map(|p| p.0).collect();
    let chain = solidcraft_kernel::chain(&mb.body, &points).ok()?;
    let plane = support_plane(&mb.body, &chain, cmd).or_else(|_| approximate_plane(&points, cmd)).ok()?;
    let mut n = plane.normal();
    let count = points.len() as f64;
    let base = points.iter().fold(Vec3::ZERO, |a, p| a + *p) / count;
    let outward = base + n * STEP_MM;
    if matches!(mb.body.classify_point(outward), Ok(solidcraft_kernel::PointClass::Inside)) {
        n = -n;
    }
    let axis = super::features::extrude_probe_normal(s, p, n).unwrap_or(n);
    Some((base, axis))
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
    let planar = support_plane(&mb.body, &chain, cmd).is_ok();
    let want_thin = p.get("thin").and_then(Value::as_bool) == Some(true);
    let want_surface = p.get("surface").and_then(Value::as_bool) == Some(true);
    let open = !closed;
    let plane = if planar { support_plane(&mb.body, &chain, cmd)? } else { approximate_plane(&points, cmd)? };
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
    body.try_record().ok().and_then(|r| r.edges.get(edge)).map_or(Vec::new(), |e| e.uses.iter().map(|u| u.face as usize).collect())
}

fn edge_indices(chain: &[(usize, bool)]) -> Vec<usize> {
    chain.iter().map(|(e, _)| *e).collect()
}

fn edges_lie_on_plane(body: &solidcraft_kernel::Body, plane: &Plane, chain: &[(usize, bool)]) -> bool {
    body.planar_edges(plane, &edge_indices(chain)).into_iter().all(|pieces| pieces.is_some())
}

fn support_plane(body: &solidcraft_kernel::Body, chain: &[(usize, bool)], cmd: &str) -> Result<Plane> {
    let mut face_votes: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for (e, _) in chain {
        for f in edge_faces(body, *e) {
            *face_votes.entry(f).or_default() += 1;
        }
    }
    let Some((fi, _)) = face_votes.into_iter().max_by_key(|(_, votes)| *votes) else {
        return Err(bad(cmd, "the picked edges do not lie on one planar face"));
    };
    let Some(plane) = body.planar_face(fi) else {
        return Err(bad(cmd, "the picked edges do not lie on one planar face"));
    };
    if edges_lie_on_plane(body, &plane, chain) {
        return Ok(plane);
    }
    Err(bad(cmd, "the picked edges do not lie on one planar face; use `thin: true` or `surface: true` for a non-planar chain"))
}

fn approximate_plane(points: &[Vec3], cmd: &str) -> Result<Plane> {
    if points.len() < 3 {
        return Err(bad(cmd, "pick at least three edges for a non-planar chain"));
    }
    let origin = points.iter().fold(Vec3::ZERO, |a, p| a + *p) / points.len() as f64;
    // The normal the picked points turn about (their ring's vector area).
    let n = solidcraft_geom::Ring::new(points.to_vec()).area_vector();
    <Plane as PlaneGeom>::from_normal(origin, n).ok_or_else(|| bad(cmd, "could not place a sketch for the non-planar edge chain"))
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
    let pr = run(s, "sketch.project", json!({"refs": refs, "projection_link": true, "construction": false}));
    s.project_construction = construction;
    let pr = pr?;
    // Nested `sketch.project` runs skip `Session::with_created`; curve ids live on `links`.
    let curves: Vec<String> = pr
        .get("links")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|link| link.get("curves").and_then(Value::as_array).into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)))
        .collect();
    if curves.is_empty() {
        return Err(bad(cmd, "could not project the picked edges into a sketch"));
    }
    Ok((sid, curves))
}
