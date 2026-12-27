//! Chain-between picking: two-click paths under the active curve or face rule.

use crate::dialogs::{self, Dialog, Kind};
use crate::selection::ChainRuleCaps;
use serde_json::{Map, Value, json};
use solidcraft_engine::Sel;
use solidcraft_engine::Session;
use solidcraft_kernel::api::record::Vec3;

pub(crate) fn is_on(d: &Dialog) -> bool {
    d.extra.get("chain_between_on").and_then(Value::as_bool).unwrap_or(false)
}

pub(crate) fn status_hint(d: &Dialog) -> &'static str {
    if !is_on(d) {
        return "ui.chain_between_off_tip";
    }
    if d.extra.contains_key("chain_between_start") {
        "ui.chain_between_pick_end"
    } else if d.extra.contains_key("chain_between_no_route") {
        "ui.chain_between_no_route"
    } else {
        "ui.chain_between_pick_start"
    }
}

pub(crate) fn alt_path(d: &Dialog) -> bool {
    d.extra.get("chain_between_alt").and_then(Value::as_bool).unwrap_or(false)
}

pub(crate) fn set_alt(d: &mut Dialog, on: bool) {
    if on {
        d.extra.insert("chain_between_alt".into(), json!(true));
    } else {
        d.extra.remove("chain_between_alt");
    }
}

pub(crate) fn clear_pending(d: &mut Dialog) {
    d.extra.remove("chain_between_start");
    d.chain_between_preview.clear();
}

/// If chain-between consumed the pick, returns true (caller should not apply normal pick logic).
pub(crate) fn try_pick(d: &mut Dialog, s: &Session, sel: Sel) -> bool {
    if !is_on(d) {
        return false;
    }
    let Some(caps) = d.inputs.get(d.active).and_then(|i| i.chain_rules) else {
        return false;
    };
    if !caps.active() {
        return false;
    }
    let start = d.extra.get("chain_between_start");
    if start.is_none() {
        d.extra.remove("chain_between_no_route");
        if let Ok(v) = serde_json::to_value(&sel) {
            d.extra.insert("chain_between_start".into(), v);
        }
        d.chain_between_preview.clear();
        return true;
    }
    let Some(start_v) = start.cloned() else { return false };
    let Ok(start_sel) = serde_json::from_value::<Sel>(start_v) else {
        clear_pending(d);
        return true;
    };
    match build_path(s, d, &start_sel, &sel, caps) {
        Some(path) if !path.is_empty() => {
            d.chain_between_preview = path.clone();
            commit_segment(d, &start_sel, &sel, caps);
            for item in path {
                dialogs::push_chain_between_item(d, s, item);
            }
        }
        // Said under the control, so a pair with no route does not just go back to Pick start.
        _ => {
            d.extra.insert("chain_between_no_route".into(), json!(true));
        }
    }
    clear_pending(d);
    d.extra.remove("chain_between_alt");
    true
}

fn commit_segment(d: &mut Dialog, start: &Sel, end: &Sel, caps: ChainRuleCaps) {
    let alt = alt_path(d);
    let key = if caps.curve && curve_pick(start) && curve_pick(end) {
        "curve_chain_between"
    } else if caps.face && matches!(start, Sel::Face { .. }) && matches!(end, Sel::Face { .. }) {
        "face_chain_between"
    } else {
        return;
    };
    let Some((start_p, end_p)) = endpoints(start, end) else { return };
    let mut seg = json!({"start": point_json(start_p), "end": point_json(end_p), "side": {"alt_path": alt}});
    // Each segment keeps the tolerances it was walked with, as it keeps its rule.
    let (curve, face) = if key == "curve_chain_between" {
        (Some(dialogs::fillet_rule_key(matches!(d.kind, Kind::Fillet { chain: true, .. }), &d.extra)), None)
    } else {
        (None, Some(dialogs::face_chain_rule_key(&d.extra)))
    };
    seg["rule"] = json!(curve.or(face));
    if let Some(options) = crate::edge_chain_bar::segment_options(&d.extra, curve, face) {
        seg["options"] = options;
    }
    let mut list = d.extra.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    list.push(seg);
    d.extra.insert(key.into(), Value::Array(list));
}

fn curve_pick(sel: &Sel) -> bool {
    matches!(sel, Sel::Edge { .. })
}

fn endpoints(start: &Sel, end: &Sel) -> Option<(Vec3, Vec3)> {
    match (start, end) {
        (Sel::Edge { point: a, .. }, Sel::Edge { point: b, .. }) => Some((*a, *b)),
        (Sel::Face { point: a, .. }, Sel::Face { point: b, .. }) => Some((*a, *b)),
        _ => None,
    }
}

fn point_json(p: Vec3) -> Value {
    json!([p.x, p.y, p.z])
}

fn build_path(s: &Session, d: &Dialog, start: &Sel, end: &Sel, caps: ChainRuleCaps) -> Option<Vec<Sel>> {
    let world = crate::open_meshing::session_world(s);
    if caps.curve && curve_pick(start) && curve_pick(end) {
        let Sel::Edge { body, .. } = edge_seed(start).or_else(|| edge_seed(end))? else { return None };
        let b = world.body(body.as_str())?;
        let rule = curve_rule(d);
        let (a, bpt) = endpoints(start, end)?;
        let indices =
            solidcraft_engine::doc::edge_chain_between(&b.body, a, bpt, rule, crate::edge_chain_bar::curve_options(&d.extra), alt_path(d)).ok()?;
        return Some(
            indices
                .into_iter()
                .filter_map(|i| {
                    solidcraft_kernel::edge_middle(&b.body, i).ok().flatten().map(|point| Sel::Edge { body: body.clone(), index: i, point })
                })
                .collect(),
        );
    }
    if caps.face {
        let (Sel::Face { body, .. }, Sel::Face { body: b2, .. }) = (start, end) else { return None };
        if body != b2 {
            return None;
        }
        let body = body.clone();
        let b = world.body(body.as_str())?;
        let rule = face_rule(d);
        let (a, bpt) = endpoints(start, end)?;
        let faces =
            solidcraft_engine::doc::face_chain_between_with(b, a, bpt, rule, crate::edge_chain_bar::face_options(&d.extra), alt_path(d)).ok()?;
        return Some(faces.into_iter().map(|(index, point)| Sel::Face { body: body.clone(), index, point }).collect());
    }
    None
}

fn edge_seed(sel: &Sel) -> Option<&Sel> {
    matches!(sel, Sel::Edge { .. }).then_some(sel)
}

fn curve_rule(d: &Dialog) -> solidcraft_engine::doc::EdgeChainRule {
    match dialogs::fillet_rule_key(matches!(d.kind, Kind::Fillet { chain: true, .. }), &d.extra) {
        "adjacent" => solidcraft_engine::doc::EdgeChainRule::Adjacent,
        "connected" => solidcraft_engine::doc::EdgeChainRule::Connected,
        "face_edges" => solidcraft_engine::doc::EdgeChainRule::FaceEdges,
        "tangent" => solidcraft_engine::doc::EdgeChainRule::Tangent,
        "feature_curves" => solidcraft_engine::doc::EdgeChainRule::FeatureCurves,
        _ => solidcraft_engine::doc::EdgeChainRule::Single,
    }
}

fn face_rule(d: &Dialog) -> solidcraft_engine::doc::FaceChainRule {
    match dialogs::face_chain_rule_key(&d.extra) {
        "tangent" => solidcraft_engine::doc::FaceChainRule::Tangent,
        "adjacent" => solidcraft_engine::doc::FaceChainRule::Adjacent,
        "feature" => solidcraft_engine::doc::FaceChainRule::Feature,
        "body" => solidcraft_engine::doc::FaceChainRule::Body,
        _ => solidcraft_engine::doc::FaceChainRule::Single,
    }
}

pub(crate) fn attach_to_fillet_params(extra: &Map<String, Value>, p: &mut Value) {
    if let Some(segs) = extra.get("curve_chain_between") {
        p["edge_chain_between"] = segs.clone();
    }
}

fn segments_key(caps: ChainRuleCaps) -> &'static str {
    if caps.curve && !caps.face {
        "curve_chain_between"
    } else if caps.face {
        "face_chain_between"
    } else {
        "curve_chain_between"
    }
}

pub(crate) fn store_curve_segments(extra: &mut Map<String, Value>, segs: &[solidcraft_engine::doc::CurveChainBetween]) {
    if segs.is_empty() {
        extra.remove("curve_chain_between");
        return;
    }
    if let Ok(v) = serde_json::to_value(segs) {
        extra.insert("curve_chain_between".into(), v);
    }
}

pub(crate) fn store_face_segments(extra: &mut Map<String, Value>, segs: &[solidcraft_engine::doc::FaceChainBetween]) {
    if segs.is_empty() {
        extra.remove("face_chain_between");
        return;
    }
    if let Ok(v) = serde_json::to_value(segs) {
        extra.insert("face_chain_between".into(), v);
    }
}

/// After loading seeds into `picked_edges` or face `items`, expand stored between-segments into the pick list.
pub(crate) fn resync_selection_items(d: &mut Dialog, s: &Session) {
    let active = d.active;
    let Some(caps) = d.inputs.get(active).and_then(|i| i.chain_rules).filter(|c| c.active()) else {
        return;
    };
    let key = segments_key(caps);
    let segments = d.extra.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    // Each segment walks with its own tolerances; the feature's come back after.
    let kept = crate::edge_chain_bar::take_tolerances(&mut d.extra);
    resync_segments(d, s, caps, &segments);
    crate::edge_chain_bar::put_tolerances(&mut d.extra, kept);
}

fn resync_segments(d: &mut Dialog, s: &Session, caps: ChainRuleCaps, segments: &[Value]) {
    let active = d.active;
    if caps.curve {
        let seeds = d.picked_edges.clone();
        if let Some(inp) = d.inputs.get_mut(active) {
            inp.items = seeds;
        }
        for seg in segments {
            let (Some(start), Some(end)) = (seg.get("start"), seg.get("end")) else { continue };
            let start_sel = point_to_edge_sel(s, start);
            let end_sel = point_to_edge_sel(s, end);
            let (Some(start_sel), Some(end_sel)) = (start_sel, end_sel) else { continue };
            apply_segment_rule(d, caps, seg);
            let alt = seg.get("side").and_then(|s| s.get("alt_path")).and_then(Value::as_bool).unwrap_or(false);
            if alt {
                d.extra.insert("chain_between_alt".into(), json!(true));
            } else {
                d.extra.remove("chain_between_alt");
            }
            if let Some(path) = build_path(s, d, &start_sel, &end_sel, caps) {
                for item in path {
                    dialogs::push_chain_between_item(d, s, item);
                }
            }
        }
        d.extra.remove("chain_between_alt");
        return;
    }
    if caps.face {
        let seeds = d.inputs.get(active).map(|i| i.items.clone()).unwrap_or_default();
        if let Some(inp) = d.inputs.get_mut(active) {
            inp.items = seeds;
        }
        for seg in segments {
            let (Some(start), Some(end)) = (seg.get("start"), seg.get("end")) else { continue };
            let start_sel = point_to_face_sel(s, start);
            let end_sel = point_to_face_sel(s, end);
            let (Some(start_sel), Some(end_sel)) = (start_sel, end_sel) else { continue };
            apply_segment_rule(d, caps, seg);
            let alt = seg.get("side").and_then(|s| s.get("alt_path")).and_then(Value::as_bool).unwrap_or(false);
            if alt {
                d.extra.insert("chain_between_alt".into(), json!(true));
            } else {
                d.extra.remove("chain_between_alt");
            }
            if let Some(path) = build_path(s, d, &start_sel, &end_sel, caps) {
                for item in path {
                    dialogs::push_chain_between_item(d, s, item);
                }
            }
        }
        d.extra.remove("chain_between_alt");
    }
}

fn apply_segment_rule(d: &mut Dialog, caps: ChainRuleCaps, seg: &Value) {
    crate::edge_chain_bar::put_tolerances(&mut d.extra, crate::edge_chain_bar::segment_tolerances(seg));
    let Some(rule) = seg.get("rule").and_then(Value::as_str) else { return };
    if caps.curve {
        d.extra.insert("edge_chain_rule".into(), json!(rule));
    }
    if caps.face {
        d.extra.insert("face_chain_rule".into(), json!(rule));
    }
}

fn point_to_edge_sel(s: &Session, pt: &Value) -> Option<Sel> {
    let p = solidcraft_engine::params::vec3(pt)?;
    // The saved point lies on the edge: find it on the exact edges, not the display mesh.
    crate::open_meshing::session_world(s).bodies.iter().find_map(|b| {
        let idx = solidcraft_kernel::edge_at_pick(&b.body, p).ok()?;
        Some(Sel::Edge { body: b.name.clone(), index: idx, point: p })
    })
}

fn point_to_face_sel(s: &Session, pt: &Value) -> Option<Sel> {
    let p = solidcraft_engine::params::vec3(pt)?;
    crate::open_meshing::session_world(s).bodies.iter().find_map(|b| {
        let idx = solidcraft_engine::doc::appearance::face_index_at(b, p)?;
        Some(Sel::Face { body: b.name.clone(), index: idx, point: p })
    })
}

pub(crate) fn remove_segment(d: &mut Dialog, s: &Session, index: usize) {
    let active = d.active;
    let Some(caps) = d.inputs.get(active).and_then(|i| i.chain_rules) else { return };
    let key = segments_key(caps);
    let mut list = d.extra.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    if index >= list.len() {
        return;
    }
    list.remove(index);
    if list.is_empty() {
        d.extra.remove(key);
    } else {
        d.extra.insert(key.into(), Value::Array(list));
    }
    resync_selection_items(d, s);
}

/// Whether [`segments_panel`] has anything to list.
pub(crate) fn has_segments(d: &Dialog, caps: ChainRuleCaps) -> bool {
    d.extra.get(segments_key(caps)).and_then(Value::as_array).is_some_and(|list| !list.is_empty())
}

/// Lists stored between-segments with remove buttons; returns true when a segment was removed.
pub(crate) fn segments_panel(ui: &mut egui::Ui, d: &mut Dialog, s: &Session, caps: ChainRuleCaps) -> bool {
    let key = segments_key(caps);
    let Some(list) = d.extra.get(key).and_then(Value::as_array).cloned() else {
        return false;
    };
    if list.is_empty() {
        return false;
    }
    let mut removed = None;
    ui.label(solidcraft_ui_text::tr("ui.chain_between_segments"));
    for (i, seg) in list.iter().enumerate() {
        let alt = seg.get("side").and_then(|s| s.get("alt_path")).and_then(Value::as_bool).unwrap_or(false);
        let start = seg.get("start").map(point_label).unwrap_or_default();
        let end = seg.get("end").map(point_label).unwrap_or_default();
        let rule = seg.get("rule").and_then(Value::as_str).unwrap_or("");
        let mut line = format!("{start} → {end}");
        if alt {
            line.push_str(&format!(" ({})", solidcraft_ui_text::tr("ui.chain_between_segment_alt")));
        }
        if !rule.is_empty() {
            line.push_str(&format!(" · {rule}"));
        }
        ui.horizontal(|ui| {
            ui.label(line);
            if crate::ui_kit::text_button(ui, solidcraft_ui_text::tr("ui.chain_between_segment_remove"), true).clicked() {
                removed = Some(i);
            }
        });
    }
    if let Some(i) = removed {
        remove_segment(d, s, i);
        return true;
    }
    false
}

fn point_label(v: &Value) -> String {
    let Some(arr) = v.as_array() else { return "?".into() };
    if arr.len() < 3 {
        return "?".into();
    }
    let fmt = |x: &Value| x.as_f64().map(|f| format!("{f:.2}")).unwrap_or_else(|| "?".into());
    format!("({}, {}, {})", fmt(&arr[0]), fmt(&arr[1]), fmt(&arr[2]))
}
