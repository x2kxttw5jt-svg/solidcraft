//! NX-style curve rule and face rule pickers over the viewport while a chaining command is active.
use crate::{SolveApp, dialogs::Kind, selection::ChainRuleCaps, ui_kit};
use egui::{Align2, Pos2, Rect};
use serde_json::{Map, Value, json};
use solidcraft_theme::Tokens;
use ui_kit::Container;

pub(crate) fn hides_geometry_pick_chain(d: &crate::dialogs::Dialog, input: usize) -> bool {
    let Some(caps) = d.inputs.get(input).and_then(|i| i.chain_rules) else {
        return false;
    };
    if !caps.curve {
        return false;
    }
    if d.active != input {
        return false;
    }
    if let Some(inp) = d.inputs.get(input)
        && inp.chain.is_some()
    {
        return true;
    }
    matches!(d.kind, Kind::Fillet { .. }) && input == 0
}

pub(crate) fn hides_shell_tangent_chain(d: &crate::dialogs::Dialog) -> bool {
    active_caps(d).is_some_and(|c| c.face)
}

fn active_caps(d: &crate::dialogs::Dialog) -> Option<ChainRuleCaps> {
    d.inputs.get(d.active).and_then(|i| i.chain_rules).filter(|c| c.active())
}

fn bar_caps(app: &SolveApp) -> Option<ChainRuleCaps> {
    if crate::render_workspace::active(app) {
        return None;
    }
    let d = app.dialog.as_ref()?;
    active_caps(d)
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
    CURVE_SEGMENTS.iter().position(|(name, .., on)| *on && rule == Some(*name)).unwrap_or(4)
}

fn face_segment_index(extra: &Map<String, Value>) -> usize {
    let rule = crate::dialogs::face_chain_rule_key(extra);
    FACE_SEGMENTS.iter().position(|(name, ..)| *name == rule).unwrap_or(0)
}

fn curve_chain_on(d: &crate::dialogs::Dialog, input: usize) -> bool {
    if let Some(inp) = d.inputs.get(input)
        && inp.chain.is_some()
    {
        return inp.chain == Some(true);
    }
    matches!(d.kind, Kind::Fillet { chain: true, .. }) && input == 0
}

fn apply_curve_segment(d: &mut crate::dialogs::Dialog, session: &solidcraft_engine::Session, input: usize, index: usize) {
    let name = CURVE_SEGMENTS.get(index).map(|(n, ..)| *n);
    let enabled = CURVE_SEGMENTS.get(index).is_some_and(|(_, _, _, on)| *on);
    if !enabled {
        return;
    }
    if matches!(d.kind, Kind::Fillet { .. }) && input == 0 {
        let Kind::Fillet { chain, .. } = &mut d.kind else { return };
        *chain = index != 0;
        if index == 0 {
            d.extra.remove("edge_chain_rule");
        } else if let Some(rule) = name {
            d.extra.insert("edge_chain_rule".into(), json!(rule));
        }
        d.extra.remove("tangent_chain");
        d.extra.remove("chain_between_on");
        crate::chain_between_ui::clear_pending(d);
        d.sync_fillet_chain(session);
        d.sync_chain_pick_highlight(session);
        return;
    }
    if index == 0 {
        d.set_input_chain(session, input, false);
        d.extra.remove("path_chain_rule");
        d.sync_input_chains(session);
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

fn apply_face_segment(d: &mut crate::dialogs::Dialog, session: &solidcraft_engine::Session, index: usize) {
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
    d.sync_fillet_chain(session);
    d.sync_chain_pick_highlight(session);
}

pub(crate) fn show(app: &mut SolveApp, ui: &mut egui::Ui) {
    let Some(caps) = bar_caps(app) else {
        app.shell.chain_rule_bar_rect = None;
        return;
    };
    let Some(viewport) = app.viewport.rect else { return };
    let content = crate::shell::workspace_content(app, crate::shell::panel_bounds(app, viewport));
    if !content.is_positive() {
        return;
    }
    let t = Tokens::get();
    let anchor = ribbon_anchor(app, content);
    let free = content;
    let ctx = ui.ctx().clone();
    let (input, mut curve_segment, mut face_segment, mut chain_between_on, mut chain_between_alt, status_hint, dual) = {
        let d = app.dialog.as_ref().expect("bar implies dialog");
        let input = d.active;
        let dual = caps.curve && caps.face;
        (
            input,
            curve_segment_index(&d.extra, "edge_chain_rule", "path_chain_rule", curve_chain_on(d, input)),
            face_segment_index(&d.extra),
            crate::chain_between_ui::is_on(d),
            crate::chain_between_ui::alt_path(d),
            crate::chain_between_ui::status_hint(d),
            dual,
        )
    };
    let scenario_curve = "chain:curve-intent";
    let scenario_face = "chain:face-intent";
    let d = app.dialog.as_ref().expect("bar implies dialog");
    let curve_segments: Vec<ui_kit::IconSegment> = CURVE_SEGMENTS
        .iter()
        .map(|(key, icon, tip, _)| ui_kit::IconSegment { key, icon, tip: solidcraft_ui_text::tr(*tip).to_string() })
        .collect();
    let curve_states: Vec<bool> = CURVE_SEGMENTS.iter().map(|(_, _, _, on)| !on).collect();
    let face_segments: Vec<ui_kit::IconSegment> = FACE_SEGMENTS
        .iter()
        .map(|(key, icon, tip)| ui_kit::IconSegment { key, icon, tip: solidcraft_ui_text::tr(*tip).to_string() })
        .collect();
    let face_states = vec![false; face_segments.len()];
    let mut curve_changed = false;
    let mut face_changed = false;
    let mut chain_between_changed = false;
    let card = Container::navigation_card_order(
        &ctx,
        egui::Id::new("edge_chain_bar"),
        anchor,
        Align2::CENTER_TOP,
        egui::Order::Foreground,
        |ui| {
        let max_w = if dual { free.width().min(t.form_card_width * 5.2) } else { free.width().min(t.form_card_width * 2.8) };
        ui.set_max_width(max_w.max(0.0));
        ui.horizontal(|ui| {
            if caps.curve {
                ui.vertical(|ui| {
                    ui.label(solidcraft_ui_text::tr("ui.curve_rule_title"));
                    ui_kit::row(ui, "", |ui| {
                        curve_changed = ui_kit::segmented_icons(ui, &mut curve_segment, &curve_segments, &curve_states)
                    });
                });
            }
            if caps.face {
                if caps.curve {
                    ui.add_space(t.space_4);
                }
                ui.vertical(|ui| {
                    ui.label(solidcraft_ui_text::tr("ui.face_rule_title"));
                    ui_kit::row(ui, "", |ui| {
                        face_changed = ui_kit::segmented_icons(ui, &mut face_segment, &face_segments, &face_states)
                    });
                });
            }
        });
        ui.add_space(t.space_2);
        chain_between_changed = chain_between_controls(
            ui,
            caps,
            &mut chain_between_on,
            &mut chain_between_alt,
            status_hint,
        );
        if let Some(d) = app.dialog.as_mut() {
            if crate::chain_between_ui::segments_panel(ui, d, &app.session, caps) {
                chain_between_changed = true;
            }
        }
    },
    );
    if curve_changed || face_changed || chain_between_changed {
        let session = &app.session;
        if let Some(d) = app.dialog.as_mut() {
            if curve_changed {
                apply_curve_segment(d, session, input, curve_segment);
            }
            if face_changed {
                apply_face_segment(d, session, face_segment);
            }
            if chain_between_changed {
                if chain_between_on {
                    d.extra.insert("chain_between_on".into(), json!(true));
                } else {
                    d.extra.remove("chain_between_on");
                    crate::chain_between_ui::clear_pending(d);
                }
                crate::chain_between_ui::set_alt(d, chain_between_alt);
            }
        }
    }
    let rect = card.response.rect;
    if caps.curve {
        let curve_rect = if dual {
            Rect::from_min_max(rect.min, egui::pos2(rect.min.x + rect.width() * 0.55, rect.max.y))
        } else {
            rect
        };
        crate::shell::register_panel(app, scenario_curve, Some(curve_rect));
        crate::scenario::publish_rect(scenario_curve, curve_rect);
    }
    if caps.face {
        let face_rect = if dual {
            Rect::from_min_max(egui::pos2(rect.min.x + rect.width() * 0.45, rect.min.y), rect.max)
        } else {
            rect
        };
        crate::shell::register_panel(app, scenario_face, Some(face_rect));
        crate::scenario::publish_rect(scenario_face, face_rect);
    }
    let shield = rect.expand(t.space_2);
    app.shell.chain_rule_bar_rect = shield.is_positive().then_some(shield);
}

fn chain_between_controls(
    ui: &mut egui::Ui,
    caps: ChainRuleCaps,
    on: &mut bool,
    alt: &mut bool,
    status: &'static str,
) -> bool {
    let mut changed = false;
    ui.separator();
    ui.horizontal(|ui| {
        let label = solidcraft_ui_text::tr("ui.chain_between");
        let tip = solidcraft_ui_text::tr(if *on { "ui.chain_between_on_tip" } else { "ui.chain_between_off_tip" });
        if ui.selectable_label(*on, label).on_hover_text(tip).clicked() {
            *on = !*on;
            changed = true;
        }
        if *on {
            ui.label(solidcraft_ui_text::tr(status));
            if caps.curve || caps.face {
                let flip_tip = solidcraft_ui_text::tr("ui.chain_between_alt_tip");
                if ui.selectable_label(*alt, solidcraft_ui_text::tr("ui.chain_between_alt")).on_hover_text(flip_tip).clicked() {
                    *alt = !*alt;
                    changed = true;
                }
            }
        }
    });
    changed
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
    use crate::dialogs::{self, Kind};
    use crate::scenario::Harness;
    use serde_json::json;

    #[test]
    fn fillet_dialog_shows_dual_rule_bars() {
        let mut h = Harness::new();
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(3);
        assert!(h.app.dialog.is_some());
        assert!(crate::scenario::rect_of("chain:curve-intent").is_some_and(|r| r.is_positive()));
        assert!(crate::scenario::rect_of("chain:face-intent").is_some_and(|r| r.is_positive()));
        h.app.dialog = None;
    }

    #[test]
    fn fillet_dialog_shows_chain_between_toggle() {
        let mut h = Harness::new();
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(3);
        let d = h.app.dialog.as_ref().unwrap();
        assert!(crate::chain_between_ui::is_on(d) == false);
        if let Some(d) = h.app.dialog.as_mut() {
            d.extra.insert("chain_between_on".into(), json!(true));
        }
        h.frames(2);
        assert_eq!(crate::chain_between_ui::status_hint(h.app.dialog.as_ref().unwrap()), "ui.chain_between_pick_start");
    }

    #[test]
    fn shell_dialog_shows_face_rule_bar_only() {
        let mut h = Harness::new();
        h.step(&json!({"call":"ui.start","params":{"command":"solid.shell"}})).unwrap();
        h.frames(3);
        assert!(crate::scenario::rect_of("chain:face-intent").is_some_and(|r| r.is_positive()));
        assert!(crate::scenario::rect_of("chain:curve-intent").is_none());
    }

    #[test]
    fn fillet_opens_with_face_edges_curve_rule() {
        let mut h = Harness::new();
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(2);
        let d = h.app.dialog.as_ref().unwrap();
        assert_eq!(d.extra.get("edge_chain_rule").and_then(Value::as_str), Some("face_edges"));
        assert_eq!(dialogs::fillet_rule_key(true, &d.extra), "face_edges");
    }

    #[test]
    fn fillet_curve_rule_bar_switches_rule_on_viewport_click() {
        let mut h = Harness::new();
        h.call("ui.resize", json!({"width": 1280, "height": 800})).unwrap();
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(4);
        let curve = crate::scenario::rect_of("chain:curve-intent").expect("curve rule bar");
        let seg = curve.width() / 7.0;
        let x = curve.min.x + seg * 3.5;
        let y = curve.center().y;
        h.step(&json!({"click": [f64::from(x), f64::from(y)]})).unwrap();
        h.frames(2);
        let d = h.app.dialog.as_ref().unwrap();
        assert_eq!(d.extra.get("edge_chain_rule").and_then(Value::as_str), Some("tangent"));
    }

    #[test]
    fn fillet_curve_rule_bar_switches_rule_on_click() {
        let mut h = Harness::new();
        h.call("ui.resize", json!({"width": 1280, "height": 800})).unwrap();
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(4);
        h.step(&json!({"widget":"connected"})).unwrap();
        h.frames(2);
        let d = h.app.dialog.as_ref().unwrap();
        assert_eq!(d.extra.get("edge_chain_rule").and_then(Value::as_str), Some("connected"));
        assert!(!crate::chain_between_ui::is_on(d));
        h.step(&json!({"widget":"single"})).unwrap();
        h.frames(2);
        let d = h.app.dialog.as_ref().unwrap();
        assert!(!matches!(d.kind, Kind::Fillet { chain: true, .. }));
        assert!(d.extra.get("edge_chain_rule").is_none());
    }
}