//! Chain-between picking: two-click paths under the active curve or face rule.

use crate::dialogs::{self, Dialog, Kind};
use crate::selection::ChainRuleCaps;
use solidcraft_engine::Sel;
use serde_json::{Map, Value, json};
use solidcraft_engine::Session;

pub(crate) fn is_on(d: &Dialog) -> bool {
    d.extra.get("chain_between_on").and_then(Value::as_bool).unwrap_or(false)
}

pub(crate) fn status_hint(d: &Dialog) -> &'static str {
    if !is_on(d) {
        return "ui.chain_between_off_tip";
    }
    if d.extra.contains_key("chain_between_start") {
        "ui.chain_between_pick_end"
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

pub(crate) fn preview_highlight(d: &Dialog) -> &[Sel] {
    &d.chain_between_preview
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
    if let Some(path) = build_path(s, d, &start_sel, &sel, caps) {
        d.chain_between_preview = path.clone();
        commit_segment(d, &start_sel, &sel, caps);
        for item in path {
            dialogs::push_chain_between_item(d, s, item);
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
    if key == "curve_chain_between" {
        seg["rule"] = json!(dialogs::fillet_rule_key(matches!(d.kind, Kind::Fillet { chain: true, .. }), &d.extra));
    } else {
        seg["rule"] = json!(dialogs::face_chain_rule_key(&d.extra));
    }
    let mut list = d.extra.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    list.push(seg);
    d.extra.insert(key.into(), Value::Array(list));
}

fn curve_pick(sel: &Sel) -> bool {
    matches!(sel, Sel::Edge { .. })
}

fn endpoints(start: &Sel, end: &Sel) -> Option<(solidcore_record::Vec3, solidcore_record::Vec3)> {
    match (start, end) {
        (Sel::Edge { point: a, .. }, Sel::Edge { point: b, .. }) => Some((*a, *b)),
        (Sel::Face { point: a, .. }, Sel::Face { point: b, .. }) => Some((*a, *b)),
        _ => None,
    }
}

fn point_json(p: solidcore_record::Vec3) -> Value {
    json!([p.x, p.y, p.z])
}

fn build_path(s: &Session, d: &Dialog, start: &Sel, end: &Sel, caps: ChainRuleCaps) -> Option<Vec<Sel>> {
    let world = crate::open_meshing::session_world(s);
    if caps.curve && curve_pick(start) && curve_pick(end) {
        let Sel::Edge { body, .. } = edge_seed(start).or_else(|| edge_seed(end))? else { return None };
        let b = world.body(body.as_str())?;
        let mesh = b.mesh();
        let rule = curve_rule(d);
        let (a, bpt) = endpoints(start, end)?;
        let indices = solidcraft_engine::doc::edge_chain_between(
            mesh.as_ref(),
            &b.body,
            a,
            bpt,
            rule,
            solidcraft_engine::doc::EdgeChainOptions::default(),
            alt_path(d),
        )
        .ok()?;
        let m = b.mesh();
        return Some(
            indices
                .into_iter()
                .filter_map(|i| m.edges.get(i).map(|e| Sel::Edge { body: body.clone(), index: i, point: poly_mid(e) }))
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
        let faces = solidcraft_engine::doc::face_chain_between(b, a, bpt, rule, alt_path(d)).ok()?;
        return Some(
            faces
                .into_iter()
                .map(|(index, point)| Sel::Face { body: body.clone(), index, point })
                .collect(),
        );
    }
    None
}

fn edge_seed(sel: &Sel) -> Option<&Sel> {
    matches!(sel, Sel::Edge { .. }).then_some(sel)
}

fn poly_mid(ep: &[solidcore_record::Vec3]) -> solidcore_record::Vec3 {
    ep.iter().fold(solidcore_record::Vec3::ZERO, |s, p| s + *p) / ep.len().max(1) as f64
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