//! The Helix curve's sizes in its dialog: radius, two of pitch, turns and height, the hand and
//! the start angle. Kept in the dialog's `extra` under the command's own keys.

use crate::dialogs::Dialog;
use crate::dialogs::tool_body::{ToolBody, render};
use crate::tool_form::Field;
use serde_json::{Map, Value, json};

/// The ways to size the helix, as the Coil dialog names them.
const SIZE_BY: &[&str] = &["ui.coil_by_revolutions_pitch", "ui.coil_by_height_pitch", "ui.coil_by_height_revolutions"];
/// The two values each way gives, in `SIZE_BY`'s order.
const GIVEN: [[&str; 2]; 3] = [["turns", "pitch"], ["height", "pitch"], ["height", "turns"]];

fn text(extra: &Map<String, Value>, key: &str, default: &str) -> String {
    extra.get(key).and_then(Value::as_str).map_or_else(|| default.to_string(), str::to_string)
}

/// Which way the saved values size the helix: the first whose two values are both there.
fn size_by(extra: &Map<String, Value>) -> usize {
    if let Some(n) = extra.get("helix_size_by").and_then(Value::as_u64) {
        return (n as usize).min(GIVEN.len() - 1);
    }
    GIVEN.iter().position(|pair| pair.iter().all(|k| extra.get(*k).is_some())).unwrap_or(0)
}

/// The size fields, under the picks.
pub fn rows(d: &mut Dialog, host: &mut impl ToolBody, session: &solidcraft_engine::Session) {
    let length = |v: &str| crate::length_input::default(&session.doc, v);
    let mut by = size_by(&d.extra);
    let mut radius = text(&d.extra, "radius", &length("10"));
    let mut pitch = text(&d.extra, "pitch", &length("5"));
    let mut turns = text(&d.extra, "turns", "5");
    let mut height = text(&d.extra, "height", &length("25"));
    let mut clockwise = d.extra.get("clockwise").and_then(Value::as_bool).unwrap_or(false);
    let mut start = text(&d.extra, "start_angle", "0 deg");
    render(host, [Field::choice("helix_size_by", "ui.coil_size_by", &mut by, SIZE_BY), Field::positive("helix_radius", "Radius", &mut radius, "")]);
    let given = GIVEN[by.min(GIVEN.len() - 1)];
    for key in given {
        match key {
            "pitch" => render(host, [Field::positive("helix_pitch", "Pitch", &mut pitch, "")]),
            "turns" => render(host, [Field::positive("helix_turns", "ui.revolutions", &mut turns, "")]),
            _ => render(host, [Field::positive("helix_height", "Height", &mut height, "")]),
        };
    }
    render(host, [Field::toggle("helix_clockwise", "Clockwise", &mut clockwise), Field::expr("helix_start_angle", "Start angle", &mut start, "")]);
    d.extra.insert("helix_size_by".into(), json!(by));
    d.extra.insert("radius".into(), json!(radius));
    for (key, value) in [("pitch", pitch), ("turns", turns), ("height", height)] {
        if given.contains(&key) {
            d.extra.insert(key.into(), json!(value));
        } else {
            d.extra.remove(key);
        }
    }
    d.extra.insert("clockwise".into(), json!(clockwise));
    d.extra.insert("start_angle".into(), json!(start));
}

/// The sizes into the command's parameters: the radius, the two values the way gives, the hand,
/// the start angle, and a saved axis reference kept as it was.
pub fn params(extra: &Map<String, Value>, p: &mut Map<String, Value>) {
    let given = GIVEN[size_by(extra)];
    p.insert("radius".into(), json!(text(extra, "radius", "10 mm")));
    for key in given {
        if let Some(v) = extra.get(key) {
            p.insert(key.into(), v.clone());
        }
    }
    p.insert("clockwise".into(), json!(extra.get("clockwise").and_then(Value::as_bool).unwrap_or(false)));
    if let Some(a) = extra.get("start_angle").and_then(Value::as_str).filter(|a| !a.trim().is_empty()) {
        p.insert("start_angle".into(), json!(a));
    }
    if let Some(axis) = extra.get("axis_ref") {
        p.insert("axis_ref".into(), axis.clone());
    }
}
