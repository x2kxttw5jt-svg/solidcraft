//! Measuring picked geometry for `inspect.measure` and associative Measure features.

use cad_geom::det::DetMath;
use cad_values::Vec3;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use solidcraft_geom::prelude::*;
use solidcraft_geom::{Mesh, mesh_distance::TriangleSet};
use solidcraft_kernel::{self as kernel, BodyDistance, FaceSurface, Members};

use crate::host::{MeasureHost, SketchCurve};
use crate::measure_shape::{Shape, add_round, centre};

const MEASURE_ITEM_COUNT: &str = "give one or two items to measure";
const MEASURE_TOO_MANY: &str = "at most 64 items may be measured at once";

/// Why measurement failed.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct MeasureError(pub String);

type Result<T> = std::result::Result<T, MeasureError>;

fn bad(msg: impl Into<String>) -> MeasureError {
    MeasureError(msg.into())
}

/// Geometry samples for distance queries.
enum Geo {
    Points(Vec<Vec3>),
    Tris(Vec<[Vec3; 3]>),
}

struct Item {
    geo: Geo,
    dir: Option<Vec3>,
    json: Value,
    shape: Shape,
    exact: Option<Exact>,
}

enum Exact {
    Faces { body: String, faces: Vec<usize> },
    Edges { body: String, edges: Vec<usize> },
    Point(Vec3),
    Segment { start: Vec3, end: Vec3 },
}

fn polyline_len(pts: &[Vec3]) -> f64 {
    pts.windows(2).map(|w| w[0].dist(w[1])).sum()
}

fn densify(pts: &[Vec3]) -> Vec<Vec3> {
    let step = (polyline_len(pts) / 64.0).max(1e-9);
    let mut out = Vec::new();
    for w in pts.windows(2) {
        let n = ((w[0].dist(w[1]) / step).ceil() as usize).clamp(1, 64);
        for k in 0..n {
            out.push(w[0].lerp(w[1], k as f64 / n as f64));
        }
    }
    out.extend(pts.last().copied());
    out
}

fn polyline_dist(e: &[Vec3], point: Vec3) -> f64 {
    e.windows(2).map(|w| point.dist_to_segment(w[0], w[1])).fold(f64::INFINITY, f64::min)
}

fn edge_index(m: &Mesh, index: Option<usize>, point: Vec3) -> Option<usize> {
    let tol = m.bounds().diagonal().max(1.0) * 1e-6;
    if let Some(index) = index.filter(|&i| m.edges.get(i).is_some_and(|e| polyline_dist(e, point) < tol)) {
        return Some(index);
    }
    m.edges.iter().enumerate().min_by(|(_, a), (_, b)| polyline_dist(a, point).total_cmp(&polyline_dist(b, point))).map(|(i, _)| i)
}

fn face_tris(m: &Mesh, f: usize) -> Vec<[Vec3; 3]> {
    m.triangles.iter().zip(&m.tri_face).filter(|(_, tf)| **tf as usize == f).filter_map(|(t, _)| m.tri(t)).collect()
}

#[derive(Deserialize)]
struct Pick {
    body: String,
    #[serde(default)]
    point: Option<Vec3>,
    #[serde(default)]
    index: Option<usize>,
}

fn resolve_face_edge(host: &dyn MeasureHost, face: bool, value: &Value) -> Result<Value> {
    let Pick { body, point, index } = serde_json::from_value(value.clone()).map_err(|e| bad(e.to_string()))?;
    let b = host.body(&body).ok_or_else(|| bad(format!("no body named '{body}'")))?;
    let m = b.mesh.as_ref();
    let point = match (point, index) {
        (Some(p), _) => p,
        (None, Some(i)) if face => face_tris(m, i).first().map(|t| t[0]).ok_or_else(|| bad(format!("'{body}' has no face {i}")))?,
        (None, Some(i)) => m.edges.get(i).and_then(|e| e.get(e.len() / 2).copied()).ok_or_else(|| bad(format!("'{body}' has no edge {i}")))?,
        (None, None) => return Err(bad("give a `point` on the item or its `index`")),
    };
    if face {
        let index = match index {
            Some(i) => i,
            None => host.face_at_point(&body, point).ok_or_else(|| bad(format!("no face of '{body}' at the picked point")))?,
        };
        let index = m.surface_patch(index).first().copied().unwrap_or(index);
        return Ok(json!({"type": "face", "body": body, "index": index, "point": point}));
    }
    let resolved = edge_index(m, index, point)
        .filter(|&i| index.is_some() || m.edges.get(i).is_some_and(|e| polyline_dist(e, point) <= host.edge_pick_tolerance(&body)))
        .or(index)
        .ok_or_else(|| bad(format!("no edge of '{body}' at the picked point")))?;
    let index = m.circular_rim(resolved).first().copied().unwrap_or(resolved);
    Ok(json!({"type": "edge", "body": body, "index": index, "point": point}))
}

fn parse_item(value: &Value) -> Result<Value> {
    match value.get("type").and_then(Value::as_str) {
        Some("face" | "edge") => Ok(value.clone()),
        _ => Ok(value.clone()),
    }
}

/// A sketch item's sketch id and its point or curve id.
fn sketch_ref(value: &Value) -> Result<(u64, &str)> {
    let sketch = value.get("sketch").and_then(Value::as_u64).ok_or_else(|| bad("a sketch item needs `sketch`"))?;
    let id = value.get("id").and_then(Value::as_str).ok_or_else(|| bad("a sketch item needs `id`"))?;
    Ok((sketch, id))
}

/// A sketch curve measured on its own points: a line by its ends, a circle or arc by its centre,
/// radius and the angle it spans, all exact.
fn sketch_curve_item(id: &str, curve: SketchCurve) -> Result<Item> {
    let round = |center: Vec3, normal: Vec3, radius: f64, angle: f64| -> Result<Shape> {
        let axis = solidcraft_geom::UnitVec3::new(normal).ok_or_else(|| bad("the sketch plane has no normal"))?;
        Ok(Shape::Round { center, axis, radius, angle, planar: true, lo: 0.0, hi: 0.0 })
    };
    let (shape, pts, length) = match curve {
        SketchCurve::Line { a, b } => (Shape::Line { a, b }, vec![a, b], a.dist(b)),
        SketchCurve::Circle { center, normal, radius } => {
            let shape = round(center, normal, radius, std::f64::consts::TAU)?;
            (shape, vec![center], radius * std::f64::consts::TAU)
        }
        SketchCurve::Arc { center, normal, a, b } => {
            let radius = center.dist(a);
            let x = (a - center).normalized().ok_or_else(|| bad("an arc with no radius"))?;
            let y = normal.normalized().ok_or_else(|| bad("the sketch plane has no normal"))?.cross(x);
            let mut angle = (b - center).dot(y).det_atan2((b - center).dot(x));
            if angle <= 0.0 {
                angle += std::f64::consts::TAU;
            }
            (round(center, normal, radius, angle)?, vec![a, b], radius * angle)
        }
    };
    let mut json = json!({"type": "sketch_curve", "id": id, "length_mm": length});
    add_round(&mut json, &shape);
    let (dir, exact) = match shape {
        Shape::Line { a, b } => ((b - a).normalized(), Some(Exact::Segment { start: a, end: b })),
        _ => (None, None),
    };
    Ok(Item { geo: Geo::Points(densify(&pts)), dir, json, shape, exact })
}

fn describe(host: &dyn MeasureHost, value: &Value) -> Result<Item> {
    let ty = value.get("type").and_then(Value::as_str).unwrap_or("");
    match ty {
        "plane" => {
            let name = value.get("name").and_then(Value::as_str).ok_or_else(|| bad("`name` is required for a plane"))?;
            let (point, normal) = host.plane_named(name).ok_or_else(|| bad(format!("no plane `{name}`")))?;
            Ok(Item {
                geo: Geo::Points(vec![point]),
                dir: Some(normal),
                json: json!({"type": "plane", "point": point, "normal": normal}),
                shape: Shape::Plane { point, normal: solidcraft_geom::UnitVec3::new(normal).ok_or_else(|| bad("plane normal is zero"))? },
                exact: None,
            })
        }
        "axis" => {
            let name = value.get("name").and_then(Value::as_str).ok_or_else(|| bad("`name` is required for an axis"))?;
            let (origin, dir) = host.axis_named(name).ok_or_else(|| bad(format!("no axis `{name}`")))?;
            let (a, b) = (origin - dir * 1e6, origin + dir * 1e6);
            Ok(Item {
                geo: Geo::Points(vec![origin, a, b]),
                dir: Some(dir),
                json: json!({"type": "axis", "origin": origin, "direction": dir}),
                shape: Shape::Line { a, b },
                exact: None,
            })
        }
        "point" | "construction_point" => {
            let p = if ty == "construction_point" {
                let name = value.get("name").and_then(Value::as_str).ok_or_else(|| bad("construction point needs `name`"))?;
                host.construction_point(name).ok_or_else(|| bad(format!("no construction point `{name}`")))?
            } else {
                serde_json::from_value(value.get("position").cloned().unwrap_or(Value::Null)).map_err(|e| bad(e.to_string()))?
            };
            Ok(Item {
                geo: Geo::Points(vec![p]),
                dir: None,
                json: json!({"type": "point", "position": p}),
                shape: Shape::Point(p),
                exact: Some(Exact::Point(p)),
            })
        }
        "sketch_point" => {
            let (sketch, id) = sketch_ref(value)?;
            let p = host.sketch_point(sketch, id).ok_or_else(|| bad(format!("no sketch point `{id}`")))?;
            Ok(Item {
                geo: Geo::Points(vec![p]),
                dir: None,
                json: json!({"type": "sketch_point", "id": id, "position": p}),
                shape: Shape::Point(p),
                exact: Some(Exact::Point(p)),
            })
        }
        "sketch_curve" => {
            let (sketch, id) = sketch_ref(value)?;
            let curve = host.sketch_curve(sketch, id).ok_or_else(|| bad(format!("no sketch curve `{id}`")))?;
            sketch_curve_item(id, curve)
        }
        "vertex" => {
            let body = value.get("body").and_then(Value::as_str).unwrap_or("");
            let point: Vec3 = serde_json::from_value(value.get("point").cloned().unwrap_or(Value::Null)).map_err(|e| bad(e.to_string()))?;
            if !body.is_empty() {
                let _ = host.body(body).ok_or_else(|| bad(format!("no body named '{body}'")))?;
            }
            Ok(Item {
                geo: Geo::Points(vec![point]),
                dir: None,
                json: json!({"type": "vertex", "position": point}),
                shape: Shape::Point(point),
                exact: Some(Exact::Point(point)),
            })
        }
        "body" => {
            let name = value.get("body").or_else(|| value.get("name")).and_then(Value::as_str).ok_or_else(|| bad("body pick needs a name"))?;
            let b = host.body(name).ok_or_else(|| bad(format!("no body named '{name}'")))?;
            let m = b.mesh.as_ref();
            let vol = kernel::measure(b.body).ok().map(|x| x.volume);
            let mut json = json!({"type": "body", "body": name});
            if let Some(v) = vol {
                json["volume_mm3"] = json!(v);
            }
            let tris: Vec<_> = m.triangles.iter().filter_map(|t| m.tri(t)).collect();
            Ok(Item { geo: Geo::Tris(tris), dir: None, json, shape: Shape::Other, exact: None })
        }
        "edge" => {
            let pick: Pick = serde_json::from_value(value.clone()).map_err(|e| bad(e.to_string()))?;
            let b = host.body(&pick.body).ok_or_else(|| bad(format!("no body named '{}'", pick.body)))?;
            let m = b.mesh.as_ref();
            let point = pick.point.ok_or_else(|| bad("edge pick needs `point`"))?;
            let tol = host.edge_pick_tolerance(&pick.body);
            let index = pick.index.or_else(|| edge_index(m, None, point)).ok_or_else(|| bad("no edge at pick"))?;
            // The edge as the record has it: its points, its arc length measured on the exact
            // curve, and its circle when it is one. The display mesh, when there is one, only
            // gives the points.
            let chord = (b.body.size() * 1e-3).max(1e-6).min(tol);
            let info = b.body.edges(chord).ok().and_then(|edges| edges.into_iter().nth(index));
            let pts = m
                .edges
                .get(index)
                .cloned()
                .or_else(|| info.as_ref().map(|i| i.points.clone()))
                .filter(|p| p.len() >= 2)
                .ok_or_else(|| bad("edge index out of range"))?;
            let (a, z) = (*pts.first().ok_or_else(|| bad("empty edge"))?, *pts.last().ok_or_else(|| bad("empty edge"))?);
            let circle = kernel::edge_circle(b.body, index);
            let straight = match circle {
                Some(_) => None,
                None => (z - a).normalized().filter(|d| pts.iter().all(|p| (*p - a).cross(*d).len() < 1e-6 * (1.0 + a.dist(z)))),
            };
            let (shape, length) = match (&circle, straight) {
                (Some(c), _) => (
                    Shape::Round { center: c.center, axis: c.axis, radius: c.radius, angle: c.angle, planar: true, lo: 0.0, hi: 0.0 },
                    c.radius * c.angle,
                ),
                (None, Some(_)) => (Shape::Line { a, b: z }, a.dist(z)),
                (None, None) => {
                    (Shape::Other, info.as_ref().map(|i| i.length).filter(|l| l.is_finite() && *l > 0.0).unwrap_or_else(|| polyline_len(&pts)))
                }
            };
            let mut json = json!({"type": "edge", "length_mm": length});
            add_round(&mut json, &shape);
            Ok(Item {
                geo: Geo::Points(densify(&pts)),
                dir: straight,
                json,
                shape,
                exact: Some(Exact::Edges { body: pick.body, edges: vec![index] }),
            })
        }
        "face" => {
            let pick: Pick = serde_json::from_value(value.clone()).map_err(|e| bad(e.to_string()))?;
            let b = host.body(&pick.body).ok_or_else(|| bad(format!("no body named '{}'", pick.body)))?;
            let m = b.mesh.as_ref();
            let index = match pick.index {
                Some(i) => i,
                None => {
                    let p = pick.point.ok_or_else(|| bad("face pick needs `point` or `index`"))?;
                    host.face_at_point(&pick.body, p).ok_or_else(|| bad("no face at pick"))?
                }
            };
            let patch = if m.triangles.is_empty() { vec![index] } else { m.surface_patch(index) };
            let tris: Vec<[Vec3; 3]> = if m.triangles.is_empty() { Vec::new() } else { patch.iter().flat_map(|f| face_tris(m, *f)).collect() };
            let on_mesh: f64 = tris.iter().map(|[a, b, c]| (*b - *a).cross(*c - *a).len() * 0.5).sum();
            let area = b.body.face_area(index).ok().flatten().unwrap_or(on_mesh);
            let mut json = json!({"type": "face", "area_mm2": area});
            let normal = if tris.is_empty() {
                kernel::face_surface(b.body, index).and_then(|s| match s {
                    FaceSurface::Plane { normal, .. } => Some(Vec3::from(normal)),
                    _ => None,
                })
            } else {
                tris.first().and_then(|[a, b, c]| (*b - *a).cross(*c - *a).normalized())
            };
            if let Some(n) = normal {
                json["normal"] = json!(n);
            }
            Ok(Item { geo: Geo::Tris(tris), dir: normal, json, shape: Shape::Other, exact: Some(Exact::Faces { body: pick.body, faces: patch }) })
        }
        _ => Err(bad("unsupported item type for measurement")),
    }
}

fn triangle_set(item: &Item) -> TriangleSet {
    let tris: Vec<[Vec3; 3]> = match (&item.geo, item.shape) {
        (Geo::Tris(t), _) => t.clone(),
        (Geo::Points(_), Shape::Line { a, b }) => vec![[a, b, b]],
        (Geo::Points(p), _) => p.iter().map(|&p| [p, p, p]).collect(),
    };
    let positions: Vec<Vec3> = tris.iter().flatten().copied().collect();
    let triangles = (0..tris.len() as u32).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect();
    TriangleSet::new(&Mesh { positions, triangles, ..Mesh::default() })
}

fn closest(a: &Item, b: &Item) -> Option<(Vec3, Vec3)> {
    triangle_set(a).closest(&triangle_set(b), f64::INFINITY).map(|m| (m.a, m.b))
}

fn exact_closest(host: &dyn MeasureHost, a: &Item, b: &Item) -> Result<Option<BodyDistance>> {
    let body = |name: &str| host.body(name).map(|b| b.body).ok_or_else(|| bad(format!("no body named '{name}'")));
    let swap = |d: Option<BodyDistance>| d.map(|d| BodyDistance { from: d.to, to: d.from, ..d });
    match (&a.exact, &b.exact) {
        (Some(Exact::Faces { body: x, faces }), Some(Exact::Faces { body: y, faces: to })) => {
            kernel::faces_closest(body(x)?, faces, body(y)?, to).map_err(|e| bad(e.to_string()))
        }
        (Some(Exact::Point(p)), Some(Exact::Faces { body: y, faces })) => {
            kernel::point_closest(*p, body(y)?, Members::Faces(faces)).map_err(|e| bad(e.to_string()))
        }
        (Some(Exact::Faces { body: x, faces }), Some(Exact::Point(p))) => {
            kernel::point_closest(*p, body(x)?, Members::Faces(faces)).map(swap).map_err(|e| bad(e.to_string()))
        }
        // An edge is measured on its exact curve too, not on points along it.
        (Some(Exact::Edges { body: x, edges }), Some(Exact::Edges { body: y, edges: to })) => {
            kernel::edges_closest(body(x)?, edges, body(y)?, Members::Edges(to)).map_err(|e| bad(e.to_string()))
        }
        (Some(Exact::Edges { body: x, edges }), Some(Exact::Faces { body: y, faces })) => {
            kernel::edges_closest(body(x)?, edges, body(y)?, Members::Faces(faces)).map_err(|e| bad(e.to_string()))
        }
        (Some(Exact::Faces { body: x, faces }), Some(Exact::Edges { body: y, edges })) => {
            kernel::edges_closest(body(y)?, edges, body(x)?, Members::Faces(faces)).map(swap).map_err(|e| bad(e.to_string()))
        }
        (Some(Exact::Point(p)), Some(Exact::Edges { body: y, edges })) => {
            kernel::point_closest(*p, body(y)?, Members::Edges(edges)).map_err(|e| bad(e.to_string()))
        }
        (Some(Exact::Edges { body: x, edges }), Some(Exact::Point(p))) => {
            kernel::point_closest(*p, body(x)?, Members::Edges(edges)).map(swap).map_err(|e| bad(e.to_string()))
        }
        // A sketch line against a body's faces or edges, exactly.
        (Some(Exact::Segment { start, end }), Some(Exact::Faces { body: y, faces })) => {
            kernel::segment_closest(*start, *end, body(y)?, Members::Faces(faces)).map_err(|e| bad(e.to_string()))
        }
        (Some(Exact::Faces { body: x, faces }), Some(Exact::Segment { start, end })) => {
            kernel::segment_closest(*start, *end, body(x)?, Members::Faces(faces)).map(swap).map_err(|e| bad(e.to_string()))
        }
        (Some(Exact::Segment { start, end }), Some(Exact::Edges { body: y, edges })) => {
            kernel::segment_closest(*start, *end, body(y)?, Members::Edges(edges)).map_err(|e| bad(e.to_string()))
        }
        (Some(Exact::Edges { body: x, edges }), Some(Exact::Segment { start, end })) => {
            kernel::segment_closest(*start, *end, body(x)?, Members::Edges(edges)).map(swap).map_err(|e| bad(e.to_string()))
        }
        _ => Ok(None),
    }
}

/// Measure one or two items (same JSON as `inspect.measure` `items`).
pub fn measure_items(host: &dyn MeasureHost, items: &[Value]) -> Result<Value> {
    if items.is_empty() {
        return Err(bad(MEASURE_ITEM_COUNT));
    }
    if items.len() > 64 {
        return Err(bad(MEASURE_TOO_MANY));
    }
    let mut normalized = Vec::new();
    for value in items {
        let value = match value.get("type").and_then(Value::as_str) {
            Some("face" | "edge") => resolve_face_edge(host, value.get("type").and_then(Value::as_str) == Some("face"), value)?,
            _ => parse_item(value)?,
        };
        normalized.push(value);
    }
    let described: Vec<Item> = normalized.iter().map(|v| describe(host, v)).collect::<Result<_>>()?;
    let item_json: Vec<Map<String, Value>> = described.iter().map(|d| d.json.as_object().cloned().unwrap_or_default()).collect();
    let mut out = Map::new();
    out.insert("items".into(), Value::Array(item_json.into_iter().map(Value::Object).collect()));
    if let [one] = described.as_slice() {
        for k in ["diameter", "radius", "circumference", "angle_deg", "arc_length", "area_mm2", "volume_mm3", "length_mm"] {
            if let Some(v) = one.json.get(k) {
                out.insert(k.to_string(), v.clone());
            }
        }
    }
    if let [a, b] = described.as_slice() {
        let near = closest(a, b);
        let c = centre(&a.shape, &b.shape);
        if let Some((p, q)) = near {
            let d = p.dist(q);
            out.insert("distance_mm".into(), json!(d));
            out.insert("min".into(), json!(d));
            out.insert("from".into(), json!(p));
            out.insert("to".into(), json!(q));
        }
        if let Some(e) = exact_closest(host, a, b)? {
            out.insert("distance_mm".into(), json!(e.distance));
            out.insert("min".into(), json!(e.distance));
            out.insert("from".into(), json!(e.from));
            out.insert("to".into(), json!(e.to));
            out.insert("closest_exact".into(), json!(true));
        }
        if let Some(c) = c {
            out.insert("center_distance".into(), json!(c.distance));
            out.insert("center_from".into(), json!(c.from));
            out.insert("center_to".into(), json!(c.to));
        }
        if let (Some(da), Some(db)) = (a.dir, b.dir) {
            let cos = da.dot(db);
            out.insert("angle_deg".into(), json!(cos.clamp(-1.0, 1.0).det_acos().to_degrees()));
        }
        out.insert("measure".into(), json!(if c.is_some() { "center" } else { "min" }));
    }
    Ok(Value::Object(out))
}

fn vec3_field(reply: &Value, key: &str) -> Result<Vec3> {
    let a = reply.get(key).and_then(|v| v.as_array()).filter(|a| a.len() == 3).ok_or_else(|| bad(format!("no `{key}` in measurement")))?;
    Ok(Vec3::new(
        a[0].as_f64().ok_or_else(|| bad(format!("invalid `{key}`")))?,
        a[1].as_f64().ok_or_else(|| bad(format!("invalid `{key}`")))?,
        a[2].as_f64().ok_or_else(|| bad(format!("invalid `{key}`")))?,
    ))
}

/// What a measured number is: the unit its value is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeasuredKind {
    /// Millimetres.
    Length,
    /// Degrees.
    Angle,
    /// Square millimetres.
    Area,
    /// Cubic millimetres.
    Volume,
}

/// Distance between the measured pair, projected onto `direction` (absolute scalar).
pub fn measure_quantity_along_direction(reply: &Value, quantity: &str, between_center: bool, direction: Vec3) -> Result<(f64, MeasuredKind)> {
    let dir = direction.normalized().filter(|d| d.len() > 1e-12).ok_or_else(|| bad("direction is zero"))?;
    match quantity {
        "distance" | "auto" => {
            let (from_k, to_k) = if between_center { ("center_from", "center_to") } else { ("from", "to") };
            let from = vec3_field(reply, from_k)?;
            let to = vec3_field(reply, to_k)?;
            let along = (to - from).dot(dir).abs();
            if !along.is_finite() {
                return Err(bad("measurement along direction is not finite"));
            }
            Ok((along, MeasuredKind::Length))
        }
        other => measure_quantity_from_reply(reply, other, between_center),
    }
}

/// The kind of number a measure reply's field holds.
fn kind_of_field(key: &str) -> MeasuredKind {
    match key {
        "area_mm2" => MeasuredKind::Area,
        "volume_mm3" => MeasuredKind::Volume,
        "angle_deg" => MeasuredKind::Angle,
        _ => MeasuredKind::Length,
    }
}

/// Extract a numeric result for an associative measure feature from a measure reply, with the
/// kind of number it is (an area is not a length).
pub fn measure_quantity_from_reply(reply: &Value, quantity: &str, between_center: bool) -> Result<(f64, MeasuredKind)> {
    let first = |keys: &[&'static str]| keys.iter().find_map(|&k| reply.get(k).and_then(Value::as_f64).map(|v| (v, kind_of_field(k))));
    let (value, kind) = match quantity {
        "auto" => first(&["distance_mm", "center_distance", "length_mm", "area_mm2", "volume_mm3", "diameter", "radius", "angle_deg"])
            .ok_or_else(|| bad("could not determine a value from the measurement"))?,
        "distance" => {
            let key = if between_center { "center_distance" } else { "distance_mm" };
            first(&[key]).ok_or_else(|| bad("no distance in measurement"))?
        }
        "angle" => first(&["angle_deg"]).ok_or_else(|| bad("no angle in measurement"))?,
        "length" => first(&["length_mm", "arc_length"]).ok_or_else(|| bad("no length"))?,
        "radius" => first(&["radius"]).ok_or_else(|| bad("no radius"))?,
        "diameter" => first(&["diameter"]).ok_or_else(|| bad("no diameter"))?,
        "area" => first(&["area_mm2"]).ok_or_else(|| bad("no area"))?,
        "volume" => first(&["volume_mm3"]).ok_or_else(|| bad("no volume"))?,
        other => return Err(bad(format!("unknown measure quantity `{other}`"))),
    };
    if !value.is_finite() {
        return Err(bad("measurement is not finite"));
    }
    Ok((value, kind))
}
