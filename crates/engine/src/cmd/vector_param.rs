//! A direction given to a command by one of the shared vector methods (`{"vector": {...}}`),
//! read into the [`VectorDef`] the design keeps: Extrude's `along` and a Measure's `direction`.

use serde_json::Value;
use solidcraft_doc::{FrameAxis, VectorDef, VectorMethod};

use crate::params::bad;
use crate::{Result, Session};

/// The methods, as the `method` key names them.
pub(crate) const METHODS: &[&str] = &["along", "axis", "components", "normal", "normal_at", "tangent", "two_points"];

/// Whether `v` is a direction given by a vector method: `{"vector": {...}}`.
pub(crate) fn is_vector(v: &Value) -> bool {
    v.get("vector").is_some_and(Value::is_object)
}

/// `v["vector"]` as the direction the design keeps. `key` names the parameter in messages.
pub(crate) fn vector_param(s: &Session, v: &Value, key: &str, cmd: &str) -> Result<VectorDef> {
    let o = v.get("vector").filter(|o| o.is_object()).ok_or_else(|| bad(cmd, format!("`{key}.vector` must be an object")))?;
    let method =
        o.get("method").and_then(Value::as_str).ok_or_else(|| bad(cmd, format!("`{key}.vector.method` must be one of {}", METHODS.join(", "))))?;
    let geo = |name: &str| super::construct::geo(s, o.get(name), cmd, &format!("{key}.vector.{name}"));
    let method = match method {
        "axis" => {
            let axis = match o.get("axis").and_then(Value::as_str).map(str::to_ascii_uppercase).as_deref() {
                Some("X") => FrameAxis::X,
                Some("Y") => FrameAxis::Y,
                Some("Z") => FrameAxis::Z,
                _ => return Err(bad(cmd, format!("`{key}.vector.axis` must be X, Y or Z"))),
            };
            VectorMethod::Axis { axis }
        }
        "components" => {
            let given = o.get("dir").ok_or_else(|| bad(cmd, format!("`{key}.vector.dir` must be [x, y, z]")))?;
            let d = super::features::axis_expr_form(given).map_err(|why| bad(cmd, format!("`{key}.vector.dir`: {why}")))?;
            let (dir, _) = super::features::dir_expr_now(s, d, key, cmd)?;
            VectorMethod::Components { dir }
        }
        "two_points" => VectorMethod::TwoPoints { from: geo("from")?, to: geo("to")? },
        "along" => VectorMethod::Along { of: geo("of")? },
        "tangent" => {
            let t = match o.get("t") {
                None => "0.5".into(),
                Some(Value::Number(n)) => n.to_string().into(),
                Some(Value::String(e)) if !e.trim().is_empty() => e.as_str().into(),
                Some(_) => return Err(bad(cmd, format!("`{key}.vector.t` must be a number or an expression (0 to 1 along the path)"))),
            };
            VectorMethod::Tangent { path: geo("path")?, t }
        }
        "normal" => VectorMethod::Normal { face: geo("face")? },
        "normal_at" => VectorMethod::NormalAt { face: geo("face")?, point: geo("point")? },
        other => {
            let other: String = other.chars().take(32).collect();
            return Err(bad(cmd, format!("unknown `{key}.vector.method` `{other}`: use one of {}", METHODS.join(", "))));
        }
    };
    let reverse = match o.get("reverse") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(bad(cmd, format!("`{key}.vector.reverse` must be true or false"))),
    };
    let def = VectorDef { method, reverse };
    // Found now, so a pick that gives no direction is refused here rather than at the rebuild.
    solidcraft_doc::vector_def::resolve_now(&s.doc, &s.model.state(), s.active_component, &def)
        .map_err(|e| bad(cmd, format!("`{key}.vector`: {e}")))?;
    Ok(def)
}

/// The unit direction a `{"vector": {...}}` parameter gives now: what a tool previews and
/// measures along before anything is saved. `None` where it gives none.
pub fn vector_unit(s: &Session, v: &Value) -> Option<solidcraft_kernel::api::Vec3> {
    let def = vector_param(s, v, "vector", "vector").ok()?;
    solidcraft_doc::vector_def::resolve_now(&s.doc, &s.model.state(), s.active_component, &def).ok()
}
