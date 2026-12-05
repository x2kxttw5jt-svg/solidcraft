//! NX-style chain rule picker over the design viewport while a chaining command is active.
use crate::{SolveApp, dialogs::Kind, ui_kit};
use egui::{Align2, Pos2, Rect};
use serde_json::{Map, Value, json};
use solidcraft_theme::Tokens;
use ui_kit::Container;

#[derive(Clone, Copy, Debug)]
enum Mode {
    Fillet,
    Path { input: usize },
}

pub(crate) fn hides_geometry_pick_chain(d: &crate::dialogs::Dialog, input: usize) -> bool {
    mode_dialog(d).is_some_and(|m| match m {
        Mode::Fillet => input == 0,
        Mode::Path { input: i } => input == i,
    })
}

fn mode(app: &SolveApp) -> Option<Mode> {
    let d = app.dialog.as_ref()?;
    if crate::render_workspace::active(app) {
        return None;
    }
    mode_dialog(d)
}

fn mode_dialog(d: &crate::dialogs::Dialog) -> Option<Mode> {
    if matches!(d.kind, Kind::Fillet { .. }) {
        return Some(Mode::Fillet);
    }
    let input = path_chain_input(d)?;
    Some(Mode::Path { input })
}

fn path_chain_input(d: &crate::dialogs::Dialog) -> Option<usize> {
    if d.inputs.iter().enumerate().all(|(_, i)| i.chain.is_none()) {
        return None;
    }
    if d.inputs.get(d.active).is_some_and(|i| i.chain.is_some()) {
        return Some(d.active);
    }
    d.inputs.iter().position(|i| i.chain.is_some())
}

fn fillet_segment(chain: bool, extra: &Map<String, Value>) -> usize {
    if !chain {
        return 0;
    }
    match extra.get("edge_chain_rule").and_then(Value::as_str) {
        Some("connected") => 1,
        Some("face_edges") => 3,
        _ => 2,
    }
}

fn path_segment(inp: &crate::selection::SelInput, extra: &Map<String, Value>) -> usize {
    if inp.chain != Some(true) {
        return 0;
    }
    match extra.get("path_chain_rule").and_then(Value::as_str) {
        Some("connected") => 1,
        Some("face_edges") => 3,
        _ => 2,
    }
}

fn segment_to_edge_rule(index: usize) -> Option<&'static str> {
    match index {
        0 => None,
        1 => Some("connected"),
        2 => Some("tangent"),
        3 => Some("face_edges"),
        _ => None,
    }
}

fn apply_fillet_segment(d: &mut crate::dialogs::Dialog, session: &solidcraft_engine::Session, index: usize) {
    let Kind::Fillet { chain, .. } = &mut d.kind else { return };
    *chain = index != 0;
    if index == 0 {
        d.extra.remove("edge_chain_rule");
    } else if let Some(rule) = segment_to_edge_rule(index) {
        d.extra.insert("edge_chain_rule".into(), json!(rule));
    }
    d.extra.remove("tangent_chain");
    d.sync_fillet_chain(session);
}

fn apply_path_segment(d: &mut crate::dialogs::Dialog, session: &solidcraft_engine::Session, input: usize, index: usize) {
    if index == 0 {
        d.set_input_chain(session, input, false);
        d.extra.remove("path_chain_rule");
        return;
    }
    d.set_input_chain(session, input, true);
    let rule_ix = match index {
        1 => 1,
        3 => 2,
        _ => 0,
    };
    crate::dialogs_sweep::set_path_chain_rule_index(&mut d.extra, rule_ix);
    if let Some(inp) = d.inputs.get_mut(input)
        && inp.chain == Some(true)
    {
        inp.chain_written.clear();
    }
    d.sync_input_chains(session);
}

pub(crate) fn show(app: &mut SolveApp, ui: &mut egui::Ui) {
    crate::shell::register_panel(app, "chain:intent", None);
    let Some(mode) = mode(app) else { return };
    let Some(viewport) = app.viewport.rect else { return };
    let content = crate::shell::workspace_content(app, crate::shell::panel_bounds(app, viewport));
    if !content.is_positive() {
        return;
    }
    let t = Tokens::get();
    let anchor = ribbon_anchor(app, content);
    let free = content;
    let ctx = ui.ctx().clone();
    let mut segment = match mode {
        Mode::Fillet => {
            let d = app.dialog.as_ref().expect("mode implies dialog");
            match &d.kind {
                Kind::Fillet { chain, .. } => fillet_segment(*chain, &d.extra),
                _ => 0,
            }
        }
        Mode::Path { input } => {
            let d = app.dialog.as_ref().expect("mode implies dialog");
            let inp = d.inputs.get(input).expect("path input");
            path_segment(inp, &d.extra)
        }
    };
    let segments = [
        ui_kit::IconSegment {
            key: "single",
            icon: "select",
            tip: solidcraft_ui_text::tr("ui.edge_chain_single_tip").to_string(),
        },
        ui_kit::IconSegment {
            key: "connected",
            icon: "chain",
            tip: solidcraft_ui_text::tr("ui.edge_chain_connected_tip").to_string(),
        },
        ui_kit::IconSegment {
            key: "tangent",
            icon: "weld_tangent_chain",
            tip: solidcraft_ui_text::tr("ui.edge_chain_tangent_tip").to_string(),
        },
        ui_kit::IconSegment {
            key: "face_edges",
            icon: "select_faces_edges",
            tip: solidcraft_ui_text::tr("ui.edge_chain_face_edges_tip").to_string(),
        },
    ];
    let mut changed = false;
    let card = Container::navigation_card(&ctx, egui::Id::unique("edge_chain_bar"), anchor, Align2::CENTER_TOP, |ui| {
        ui.set_max_width(free.width().min(t.form_card_width * 2.0).max(0.0));
        ui_kit::row(ui, "chain:intent", |ui| changed = ui_kit::segmented_icons(ui, &mut segment, &segments, &[]));
    });
    if changed {
        let session = &app.session;
        if let Some(d) = app.dialog.as_mut() {
            match mode {
                Mode::Fillet => apply_fillet_segment(d, session, segment),
                Mode::Path { input } => apply_path_segment(d, session, input, segment),
            }
        }
    }
    crate::shell::register_panel(app, "chain:intent", Some(card.response.rect));
    crate::scenario::publish_rect("chain:intent", card.response.rect);
}

fn ribbon_anchor(app: &SolveApp, free: Rect) -> Pos2 {
    let t = Tokens::get();
    let y = app
        .shell
        .ribbon_overlay
        .filter(|r| r.is_positive())
        .map(|r| r.bottom() + t.space_4)
        .unwrap_or_else(|| free.top() + t.space_4);
    egui::pos2(free.center().x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::Harness;
    use serde_json::json;

    #[test]
    fn fillet_dialog_shows_chain_intent_bar() {
        let mut h = Harness::new();
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(3);
        assert!(h.app.dialog.is_some());
        assert!(crate::scenario::rect_of("chain:intent").is_some_and(|r| r.is_positive()));
        h.app.dialog = None;
    }
}