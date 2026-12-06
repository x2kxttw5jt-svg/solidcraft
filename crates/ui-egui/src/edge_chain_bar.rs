//! NX-style curve rule and face rule pickers over the viewport while a chaining command is active.
use crate::{SolveApp, dialogs::Kind, ui_kit};
use egui::{Align2, Pos2, Rect};
use serde_json::{Map, Value, json};
use solidcraft_theme::Tokens;
use ui_kit::Container;

#[derive(Clone, Copy, Debug)]
enum CurveMode {
    Fillet,
    Path { input: usize },
}

#[derive(Clone, Copy, Debug)]
enum FaceMode {
    Shell,
    Draft,
    DeleteFaces,
    OffsetFaces,
}

#[derive(Clone, Copy, Debug)]
enum BarKind {
    Curve(CurveMode),
    Face(FaceMode),
}

pub(crate) fn hides_geometry_pick_chain(d: &crate::dialogs::Dialog, input: usize) -> bool {
    active_bar(d).is_some_and(|bar| match bar {
        BarKind::Curve(CurveMode::Fillet) => input == 0,
        BarKind::Curve(CurveMode::Path { input: i }) => input == i,
        _ => false,
    })
}

pub(crate) fn hides_shell_tangent_chain(d: &crate::dialogs::Dialog) -> bool {
    matches!(active_bar(d), Some(BarKind::Face(FaceMode::Shell)))
}

fn active_bar(d: &crate::dialogs::Dialog) -> Option<BarKind> {
    if matches!(d.kind, Kind::Fillet { .. }) && d.active == 0 {
        return Some(BarKind::Curve(CurveMode::Fillet));
    }
    if let Some(input) = path_chain_input(d) {
        return Some(BarKind::Curve(CurveMode::Path { input }));
    }
    if matches!(d.kind, Kind::Shell { .. }) && d.active == 0 {
        return Some(BarKind::Face(FaceMode::Shell));
    }
    if matches!(d.kind, Kind::Draft { .. }) && d.active == 0 {
        return Some(BarKind::Face(FaceMode::Draft));
    }
    if matches!(d.kind, Kind::DeleteFaces { .. }) && d.active == 0 {
        return Some(BarKind::Face(FaceMode::DeleteFaces));
    }
    if matches!(d.kind, Kind::OffsetFaces { .. }) && d.active == 0 {
        return Some(BarKind::Face(FaceMode::OffsetFaces));
    }
    None
}

fn bar(app: &SolveApp) -> Option<BarKind> {
    if crate::render_workspace::active(app) {
        return None;
    }
  let d = app.dialog.as_ref()?;
    active_bar(d)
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

const CURVE_SEGMENTS: [(&str, &str, &str, bool); 7] = [
    ("single", "select", "ui.curve_rule_single_tip", true),
    ("adjacent", "corner_join", "ui.curve_rule_adjacent_tip", true),
    ("connected", "chain", "ui.curve_rule_connected_tip", true),
    ("tangent", "weld_tangent_chain", "ui.curve_rule_tangent_tip", true),
    ("face_edges", "select_faces_edges", "ui.curve_rule_face_edges_tip", true),
    ("feature_curves", "feature", "ui.curve_rule_feature_tip", true),
    ("sheet_boundary", "sheet", "ui.curve_rule_sheet_boundary_deferred_tip", false),
];

const FACE_SEGMENTS: [(&str, &str, &str); 5] = [
    ("single", "select", "ui.face_rule_single_tip"),
    ("adjacent", "corner_join", "ui.face_rule_adjacent_tip"),
    ("tangent", "weld_tangent_chain", "ui.face_rule_tangent_tip"),
    ("feature", "feature", "ui.face_rule_feature_tip"),
    ("body", "solid", "ui.face_rule_body_tip"),
];

fn curve_segment_index(extra: &Map<String, Value>, edge_key: &str, path_key: &str, chain_on: bool) -> usize {
    if !chain_on {
        return 0;
    }
    let rule = extra.get(edge_key).or_else(|| extra.get(path_key)).and_then(Value::as_str);
    CURVE_SEGMENTS.iter().position(|(name, .., on)| *on && rule == Some(*name)).unwrap_or(3)
}

fn face_segment_index(extra: &Map<String, Value>) -> usize {
    let rule = crate::dialogs::face_chain_rule_key(extra);
    FACE_SEGMENTS.iter().position(|(name, ..)| *name == rule).unwrap_or(0)
}

fn apply_curve_segment(d: &mut crate::dialogs::Dialog, session: &solidcraft_engine::Session, mode: CurveMode, index: usize) {
    let name = CURVE_SEGMENTS.get(index).map(|(n, ..)| *n);
    let enabled = CURVE_SEGMENTS.get(index).is_some_and(|(_, _, _, on)| *on);
    if !enabled {
        return;
    }
    match mode {
        CurveMode::Fillet => {
            let Kind::Fillet { chain, .. } = &mut d.kind else { return };
            *chain = index != 0;
            if index == 0 {
                d.extra.remove("edge_chain_rule");
            } else if let Some(rule) = name {
                d.extra.insert("edge_chain_rule".into(), json!(rule));
            }
            d.extra.remove("tangent_chain");
            d.sync_fillet_chain(session);
        }
        CurveMode::Path { input } => {
            if index == 0 {
                d.set_input_chain(session, input, false);
                d.extra.remove("path_chain_rule");
                return;
            }
            d.set_input_chain(session, input, true);
            if let Some(rule) = name {
                d.extra.insert("path_chain_rule".into(), json!(rule));
            }
            if let Some(inp) = d.inputs.get_mut(input)
                && inp.chain == Some(true)
            {
                inp.chain_written.clear();
            }
            d.sync_input_chains(session);
        }
    }
}

fn apply_face_segment(d: &mut crate::dialogs::Dialog, index: usize) {
    let Some((rule, ..)) = FACE_SEGMENTS.get(index) else { return };
    if *rule == "single" {
        d.extra.remove("face_chain_rule");
        d.extra.insert("tangent_chain".into(), json!(false));
    } else {
        d.extra.insert("face_chain_rule".into(), json!(rule));
        if *rule == "tangent" {
            d.extra.insert("tangent_chain".into(), json!(true));
        } else {
            d.extra.remove("tangent_chain");
        }
    }
    d.invalidate_face_chain_cache();
}

pub(crate) fn show(app: &mut SolveApp, ui: &mut egui::Ui) {
    let Some(kind) = bar(app) else { return };
    let Some(viewport) = app.viewport.rect else { return };
    let content = crate::shell::workspace_content(app, crate::shell::panel_bounds(app, viewport));
    if !content.is_positive() {
        return;
    }
    let t = Tokens::get();
    let anchor = ribbon_anchor(app, content);
    let free = content;
    let ctx = ui.ctx().clone();
    let scenario_key = match kind {
        BarKind::Curve(_) => "chain:curve-intent",
        BarKind::Face(_) => "chain:face-intent",
    };
    crate::shell::register_panel(app, scenario_key, None);
    let (title_key, mut segment, segments, states): (Option<&str>, usize, Vec<ui_kit::IconSegment>, Vec<bool>) = match kind {
        BarKind::Curve(mode) => {
            let d = app.dialog.as_ref().expect("bar implies dialog");
            let seg = match mode {
                CurveMode::Fillet => {
                    match &d.kind {
                        Kind::Fillet { chain, .. } => curve_segment_index(&d.extra, "edge_chain_rule", "path_chain_rule", *chain),
                        _ => 0,
                    }
                }
                CurveMode::Path { input } => {
                    let inp = d.inputs.get(input).expect("path input");
                    curve_segment_index(&d.extra, "edge_chain_rule", "path_chain_rule", inp.chain == Some(true))
                }
            };
            let states: Vec<bool> = CURVE_SEGMENTS.iter().map(|(_, _, _, on)| !on).collect();
            let segments: Vec<_> = CURVE_SEGMENTS
                .iter()
                .map(|(key, icon, tip, _)| ui_kit::IconSegment { key, icon, tip: solidcraft_ui_text::tr(*tip).to_string() })
                .collect();
            (Some("ui.curve_rule_title"), seg, segments, states)
        }
        BarKind::Face(_) => {
            let d = app.dialog.as_ref().expect("bar implies dialog");
            let segments: Vec<_> = FACE_SEGMENTS
                .iter()
                .map(|(key, icon, tip)| ui_kit::IconSegment { key, icon, tip: solidcraft_ui_text::tr(*tip).to_string() })
                .collect();
            let count = segments.len();
            (Some("ui.face_rule_title"), face_segment_index(&d.extra), segments, vec![false; count])
        }
    };
    let mut changed = false;
    let card = Container::navigation_card(&ctx, egui::Id::unique("edge_chain_bar"), anchor, Align2::CENTER_TOP, |ui| {
        ui.set_max_width(free.width().min(t.form_card_width * 2.8).max(0.0));
        if let Some(title) = title_key {
            ui.label(solidcraft_ui_text::tr(title));
        }
        ui_kit::row(ui, scenario_key, |ui| changed = ui_kit::segmented_icons(ui, &mut segment, &segments, &states));
    });
    if changed {
        let session = &app.session;
        if let Some(d) = app.dialog.as_mut() {
            match kind {
                BarKind::Curve(mode) => apply_curve_segment(d, session, mode, segment),
                BarKind::Face(_) => apply_face_segment(d, segment),
            }
        }
    }
    crate::shell::register_panel(app, scenario_key, Some(card.response.rect));
    crate::scenario::publish_rect(scenario_key, card.response.rect);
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
    fn fillet_dialog_shows_curve_rule_bar() {
        let mut h = Harness::new();
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(3);
        assert!(h.app.dialog.is_some());
        assert!(crate::scenario::rect_of("chain:curve-intent").is_some_and(|r| r.is_positive()));
        h.app.dialog = None;
    }

    #[test]
    fn shell_dialog_shows_face_rule_bar() {
        let mut h = Harness::new();
        h.step(&json!({"call":"ui.start","params":{"command":"solid.shell"}})).unwrap();
        h.frames(3);
        assert!(crate::scenario::rect_of("chain:face-intent").is_some_and(|r| r.is_positive()));
    }
}