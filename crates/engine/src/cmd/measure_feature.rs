//! Associative Measure: a timeline feature that keeps geometry picks and exposes a read-only parameter.

use serde_json::{Value, json};
use solidcraft_doc::FeatureKind;
use solidcraft_doc::construct::AxisDef;
use solidcraft_doc::{MeasureBetween, MeasureDirection, MeasureQuantity};

use super::construct::geo;
use crate::params::bad;
use crate::schema::inspect::{MEASURE_MAX_ITEMS, MEASURE_TOO_MANY};
use crate::{Result, Session};

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[schemars(deny_unknown_fields)]
pub(super) struct Params {
    /// Selections to measure (same JSON as `inspect.measure` `items`).
    items: Vec<Value>,
    #[serde(default)]
    quantity: Option<String>,
    #[serde(default, rename = "between")]
    between: Option<String>,
    /// Read-only parameter name (a new `dN` when omitted).
    #[serde(default)]
    param: Option<String>,
    #[serde(default)]
    feature: Option<String>,
    /// Optional direction for a projected distance (edge, face normal, two points, or `{ "axis": "Z" }`).
    #[serde(default)]
    direction: Option<Value>,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
pub(super) struct Reply {
    feature: u64,
    param: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    preview: Option<Value>,
}

const CMD: &str = "inspect.measure_feature";

fn parse_quantity(s: &str) -> Result<MeasureQuantity> {
    Ok(match s {
        "auto" => MeasureQuantity::Auto,
        "distance" => MeasureQuantity::Distance,
        "angle" => MeasureQuantity::Angle,
        "length" => MeasureQuantity::Length,
        "radius" => MeasureQuantity::Radius,
        "diameter" => MeasureQuantity::Diameter,
        "area" => MeasureQuantity::Area,
        "volume" => MeasureQuantity::Volume,
        _ => return Err(bad(CMD, format!("unknown quantity `{s}`"))),
    })
}

fn parse_direction(s: &Session, v: &Value) -> Result<MeasureDirection> {
    if let Some(name) = v.as_str() {
        return Ok(MeasureDirection::Named { axis: name.into() });
    }
    if let Some(name) = v.get("axis").and_then(|x| x.as_str()) {
        return Ok(MeasureDirection::Named { axis: name.into() });
    }
    if v.get("edge").is_some() {
        let edge = super::construct::geo(s, v.get("edge"), CMD, "direction.edge")?;
        return Ok(MeasureDirection::Definition(AxisDef::Edge { edge }));
    }
    if let (Some(face), Some(point)) = (v.get("face"), v.get("point")) {
        return Ok(MeasureDirection::Definition(AxisDef::NormalToFace {
            face: super::construct::geo(s, Some(face), CMD, "direction.face")?,
            point: super::construct::geo(s, Some(point), CMD, "direction.point")?,
        }));
    }
    if let Some(face) = v.get("face") {
        return Ok(MeasureDirection::Definition(AxisDef::ThroughFace { face: super::construct::geo(s, Some(face), CMD, "direction.face")? }));
    }
    if let (Some(a), Some(b)) = (v.get("a"), v.get("b")) {
        return Ok(MeasureDirection::Definition(AxisDef::TwoPoints {
            a: super::construct::geo(s, Some(a), CMD, "direction.a")?,
            b: super::construct::geo(s, Some(b), CMD, "direction.b")?,
        }));
    }
    serde_json::from_value(v.clone())
        .map(MeasureDirection::Definition)
        .map_err(|e| bad(CMD, format!("`direction`: {e}")))
}

/// `inspect.measure` preview expects `items` in selection JSON; stored measure picks use `{vertex|face|edge: …}` or `GeoRef`.
fn preview_measure_items(items: &[Value]) -> Vec<Value> {
    items
        .iter()
        .map(|v| {
            for (key, ty) in [("vertex", "vertex"), ("face", "face"), ("edge", "edge")] {
                if let Some(point) = v.get(key) {
                    return json!({"type": ty, "body": "", "point": point});
                }
            }
            if let (Some(ty), Some(at)) = (v.get("type").and_then(Value::as_str), v.get("at")) {
                return json!({"type": ty, "body": "", "point": at});
            }
            v.clone()
        })
        .collect()
}

fn parse_between(s: &str) -> Result<MeasureBetween> {
    Ok(match s {
        "min" => MeasureBetween::Min,
        "center" => MeasureBetween::Center,
        _ => return Err(bad(CMD, format!("`between` must be `min` or `center`, not `{s}`"))),
    })
}

pub(super) fn run(s: &mut Session, v: &Value) -> Result<Value> {
    let p: Params = serde_json::from_value(v.clone()).map_err(|e| bad(CMD, e.to_string()))?;
    if p.items.is_empty() {
        return Err(bad(CMD, "give at least one item to measure"));
    }
    if p.items.len() > MEASURE_MAX_ITEMS {
        return Err(bad(CMD, MEASURE_TOO_MANY));
    }
    let items: Vec<_> = p
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| geo(s, Some(item), CMD, &format!("items[{i}]")))
        .collect::<Result<_>>()?;
    let quantity = match p.quantity.as_deref() {
        None | Some("auto") => MeasureQuantity::Auto,
        Some(s) => parse_quantity(s)?,
    };
    let between = match p.between.as_deref() {
        None | Some("min") => MeasureBetween::Min,
        Some(s) => parse_between(s)?,
    };
    let direction = match p.direction.as_ref() {
        None => None,
        Some(v) => Some(parse_direction(s, v)?),
    };
    if direction.is_some() && p.items.len() != 2 {
        return Err(bad(CMD, "a measurement direction needs exactly two items"));
    }
    let preview = super::measure_items(s, &json!(preview_measure_items(&p.items)))?;
    let editing = s.pattern_edit;
    let kept_param = editing.and_then(|id| s.doc.feature(id)).and_then(|f| f.param_names.first().cloned());
    let doc = s.doc_mut();
    let param = match p.param.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) => {
            if let Some(why) = solidcraft_doc::Document::param_name_problem(name) {
                return Err(bad(CMD, why));
            }
            let owned_by_edit = kept_param.as_deref() == Some(name);
            if !owned_by_edit
                && (doc.params.iter().any(|p| p.name == name)
                    || doc.is_driven_param(name)
                    || doc.features.iter().flat_map(|f| &f.param_names).any(|n| n == name))
            {
                return Err(bad(CMD, format!("there is already a parameter `{name}`")));
            }
            name.to_string()
        }
        None => kept_param.unwrap_or_else(|| doc.next_d_name()),
    };
    let id = doc.add_feature(
        FeatureKind::Measure { items, quantity, between, direction },
        p.feature.as_deref().map(str::trim).filter(|n| !n.is_empty()),
    )?;
    doc.feature_mut(id).map(|f| f.param_names = vec![param.clone()]);
    Ok(json!({ "feature": id, "param": param, "preview": preview }))
}
