//! Curve rule and face rule pickers over the viewport while a chaining command is active.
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
    ("single", "curve_rule_single", "ui.curve_rule_single_tip", true),
    ("adjacent", "curve_rule_adjacent", "ui.curve_rule_adjacent_tip", true),
    ("connected", "curve_rule_connected", "ui.curve_rule_connected_tip", true),
    ("tangent", "curve_rule_tangent", "ui.curve_rule_tangent_tip", true),
    ("face_edges", "curve_rule_face_edges", "ui.curve_rule_face_edges_tip", true),
    ("feature_curves", "curve_rule_feature", "ui.curve_rule_feature_tip", true),
    ("sheet_boundary", "sheet", "ui.curve_rule_sheet_boundary_deferred_tip", false),
];

const FACE_SEGMENTS: [(&str, &str, &str); 5] = [
    ("single", "face_rule_single", "ui.face_rule_single_tip"),
    ("adjacent", "face_rule_adjacent", "ui.face_rule_adjacent_tip"),
    ("tangent", "face_rule_tangent", "ui.face_rule_tangent_tip"),
    ("feature", "face_rule_feature", "ui.face_rule_feature_tip"),
    ("body", "face_rule_body", "ui.face_rule_body_tip"),
];

/// The lit curve rule: the one the chain walk uses, read through the same keys, so an input
/// without a stored rule lights Tangent as the walk does rather than another segment.
fn curve_segment_index(d: &crate::dialogs::Dialog, input: usize) -> usize {
    if !curve_chain_on(d, input) {
        return 0;
    }
    let rule = if matches!(d.kind, Kind::Fillet { .. }) && input == 0 {
        crate::dialogs::fillet_rule_key(true, &d.extra)
    } else {
        crate::dialogs_sweep::path_chain_rule_key(&d.extra)
    };
    let at = |name: &str| CURVE_SEGMENTS.iter().position(|(key, .., on)| *on && *key == name);
    at(rule).or_else(|| at("tangent")).unwrap_or(0)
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
        d.extra.remove("chain_between_no_route");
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
    let Some(viewport) = app.viewport.rect else {
        app.shell.chain_rule_bar_rect = None;
        return;
    };
    let content = crate::shell::workspace_content(app, crate::shell::panel_bounds(app, viewport));
    if !content.is_positive() {
        app.shell.chain_rule_bar_rect = None;
        return;
    }
    let t = Tokens::get();
    let anchor = ribbon_anchor(app, content);
    let free = content;
    let ctx = ui.ctx().clone();
    let (input, mut curve_segment, mut face_segment, mut chain_between_on, mut chain_between_alt, status_hint) = {
        let Some(d) = app.dialog.as_ref() else { return };
        let input = d.active;
        (
            input,
            curve_segment_index(d, input),
            face_segment_index(&d.extra),
            crate::chain_between_ui::is_on(d),
            crate::chain_between_ui::alt_path(d),
            crate::chain_between_ui::status_hint(d),
        )
    };
    let scenario_curve = "chain:curve-intent";
    let scenario_face = "chain:face-intent";
    if app.dialog.is_none() {
        return;
    }
    // Only the rules that work are offered (the deferred ones come last, so the indices match
    // CURVE_SEGMENTS), and the picked rule is the one lit.
    let curve_segments: Vec<ui_kit::IconSegment> = CURVE_SEGMENTS
        .iter()
        .filter(|(.., on)| *on)
        .map(|(key, icon, tip, _)| ui_kit::IconSegment { key, icon, tip: solidcraft_ui_text::tr(*tip).to_string() })
        .collect();
    let face_segments: Vec<ui_kit::IconSegment> =
        FACE_SEGMENTS.iter().map(|(key, icon, tip)| ui_kit::IconSegment { key, icon, tip: solidcraft_ui_text::tr(*tip).to_string() }).collect();
    // Each rule's buttons are as wide as their icons need, not the whole bar, so the curve and
    // face rules sit side by side inside the window.
    let segment_w = t.control_height * 1.5;
    let (mut curve_changed, mut curve_rect) = (false, None);
    let (mut face_changed, mut face_rect) = (false, None);
    let mut chain_between_changed = false;
    let card =
        Container::navigation_card_order(&ctx, egui::Id::unique("edge_chain_bar"), anchor, Align2::CENTER_TOP, egui::Order::Foreground, |ui| {
            ui.set_max_width((free.width() - t.space_8 * 2.0).max(0.0));
            // Each rule in its own id scope: two `vertical`s of one parent share an id in egui,
            // so their segments would share widget ids and the second would take the clicks.
            let group = |ui: &mut egui::Ui, salt: &str, title: &str, selected: &mut usize, segments: &[ui_kit::IconSegment]| {
                ui.push_id(salt, |ui| {
                    ui.vertical(|ui| {
                        ui.label(solidcraft_ui_text::tr(title));
                        let w = (segment_w * segments.len() as f32).min(ui.available_width());
                        let bar = ui.allocate_ui(egui::vec2(w, t.control_height), |ui| {
                            ui.set_width(w);
                            ui_kit::segmented_icons(ui, selected, segments, &[])
                        });
                        (bar.inner, bar.response.rect)
                    })
                    .inner
                })
                .inner
            };
            // One row: the rules, then Chain between, so the card is only as wide and tall as
            // its controls and never a band across the view.
            ui.horizontal(|ui| {
                if caps.curve {
                    let (changed, rect) = group(ui, "curve_rule", "ui.curve_rule_title", &mut curve_segment, &curve_segments);
                    (curve_changed, curve_rect) = (changed, Some(rect));
                }
                if caps.face {
                    if caps.curve {
                        ui.add_space(t.space_4);
                    }
                    let (changed, rect) = group(ui, "face_rule", "ui.face_rule_title", &mut face_segment, &face_segments);
                    (face_changed, face_rect) = (changed, Some(rect));
                }
                ui.add_space(t.space_4);
                chain_between_changed = chain_between_controls(ui, segment_w, &mut chain_between_on, &mut chain_between_alt, status_hint);
            });
            if let Some(d) = app.dialog.as_mut()
                && crate::chain_between_ui::segments_panel(ui, d, &app.session, caps)
            {
                chain_between_changed = true;
            }
        });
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
                d.extra.remove("chain_between_no_route");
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
    // Each rule's own buttons, as drawn.
    for (scenario, bar) in [(scenario_curve, curve_rect), (scenario_face, face_rect)] {
        if let Some(bar) = bar {
            crate::shell::register_panel(app, scenario, Some(bar));
            crate::scenario::publish_rect(scenario, bar);
        }
    }
    let shield = rect.expand(t.space_2);
    app.shell.chain_rule_bar_rect = shield.is_positive().then_some(shield);
}

/// Chain between and, while it is on, the other way round: two toggles in the shared segmented
/// control, so they show their state like the rules beside them. Its hint follows underneath.
fn chain_between_controls(ui: &mut egui::Ui, segment_w: f32, on: &mut bool, alt: &mut bool, status: &'static str) -> bool {
    let t = Tokens::get();
    let mut segments = vec![ui_kit::IconSegment {
        key: "chain_between",
        icon: "chain_between",
        tip: solidcraft_ui_text::tr(if *on { "ui.chain_between_on_tip" } else { "ui.chain_between_off_tip" }).to_string(),
    }];
    if *on {
        segments.push(ui_kit::IconSegment {
            key: "chain_between_flip",
            icon: "chain_between_flip",
            tip: solidcraft_ui_text::tr("ui.chain_between_alt_tip").to_string(),
        });
    }
    let states = [*on, *alt];
    let mut picked = usize::MAX;
    let changed = ui
        .push_id("chain_between", |ui| {
            ui.vertical(|ui| {
                ui.label(solidcraft_ui_text::tr("ui.chain_between"));
                let w = (segment_w * segments.len() as f32).min(ui.available_width());
                let clicked = ui
                    .allocate_ui(egui::vec2(w, t.control_height), |ui| {
                        ui.set_width(w);
                        ui_kit::segmented_icons(ui, &mut picked, &segments, states.get(..segments.len()).unwrap_or(&states))
                    })
                    .inner;
                if *on {
                    ui.label(solidcraft_ui_text::tr(status));
                }
                clicked
            })
            .inner
        })
        .inner;
    match (changed, picked) {
        (true, 0) => *on = !*on,
        (true, 1) => *alt = !*alt,
        _ => return false,
    }
    true
}

/// Below the ribbon, centred in the room the Browser and the other panels leave at that height
/// (the card itself is left out of what covers the view).
fn ribbon_anchor(app: &SolveApp, free: Rect) -> Pos2 {
    let t = Tokens::get();
    let y = app.shell.ribbon_overlay.filter(|r| r.is_positive()).map(|r| r.bottom() + t.space_4).unwrap_or_else(|| free.top() + t.space_4);
    let height = app.shell.chain_rule_bar_rect.map_or(t.control_height * 3.0, |r| r.height());
    let band = egui::Rect::from_min_max(egui::pos2(free.left(), y), egui::pos2(free.right(), y + height));
    let own = app.shell.chain_rule_bar_rect;
    let covers: Vec<Rect> = crate::shell::covered_rects(app)
        .into_iter()
        .chain(app.shell.browser)
        .filter(|r| r.is_positive() && Some(*r) != own && r.intersects(band))
        .collect();
    let (left, right) = room_between(free, &covers);
    egui::pos2((left + right) / 2.0, y)
}

/// The free span of `free` between the covers left and right of its centre.
fn room_between(free: Rect, covers: &[Rect]) -> (f32, f32) {
    let gap = Tokens::get().space_8;
    let mid = free.center().x;
    let left = covers.iter().filter(|r| r.center().x < mid).map(|r| r.right() + gap).fold(free.left(), f32::max);
    let right = covers.iter().filter(|r| r.center().x >= mid).map(|r| r.left() - gap).fold(free.right(), f32::min);
    if right > left { (left, right) } else { (free.left(), free.right()) }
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
        assert!(!crate::chain_between_ui::is_on(d));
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
    fn fillet_opens_with_tangent_curve_rule() {
        let mut h = Harness::new();
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(2);
        let d = h.app.dialog.as_ref().unwrap();
        assert_eq!(d.extra.get("edge_chain_rule").and_then(Value::as_str), Some("tangent"));
        assert_eq!(dialogs::fillet_rule_key(true, &d.extra), "tangent");
    }

    #[test]
    fn fillet_curve_rule_bar_switches_rule_on_viewport_click() {
        let mut h = Harness::new();
        h.call("ui.resize", json!({"width": 1280, "height": 800}));
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(4);
        let curve = crate::scenario::rect_of("chain:curve-intent").expect("curve rule bar");
        // The rules offered: CURVE_SEGMENTS less the deferred ones.
        let seg = curve.width() / CURVE_SEGMENTS.iter().filter(|(.., on)| *on).count() as f32;
        // The fifth segment, away from the starting rule.
        let x = curve.min.x + seg * 4.5;
        let y = curve.center().y;
        h.step(&json!({"click": [f64::from(x), f64::from(y)]})).unwrap();
        h.frames(2);
        let d = h.app.dialog.as_ref().unwrap();
        assert_eq!(d.extra.get("edge_chain_rule").and_then(Value::as_str), Some("face_edges"));
    }

    #[test]
    fn fillet_curve_rule_bar_switches_rule_on_click() {
        let mut h = Harness::new();
        h.call("ui.resize", json!({"width": 1280, "height": 800}));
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

    /// Chain between with the Single rule routes through connected edges, and a pair
    /// with no route between them says so under the control instead of going quietly back.
    #[test]
    fn chain_between_with_single_routes_and_says_when_there_is_no_route() {
        use solidcraft_engine::Sel;
        let mut h = Harness::new();
        h.call("ui.resize", json!({"width": 1280, "height": 800}));
        h.app.run("solid.box", json!({"length": 40, "width": 30, "height": 20, "body_name": "Base"})).unwrap();
        h.app.run("solid.box", json!({"length": 5, "width": 5, "height": 5, "corner": [80, 0, 0], "body_name": "Far"})).unwrap();
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(4);
        h.step(&json!({"widget":"single"})).unwrap();
        h.frames(2);
        h.step(&json!({"widget":"chain_between"})).unwrap();
        h.frames(2);
        let edge = |h: &Harness, body: &str, point: [f64; 3]| {
            let world = crate::open_meshing::session_world(&h.app.session);
            let point = solidcraft_kernel::api::record::Vec3::new(point[0], point[1], point[2]);
            let index = solidcraft_kernel::edge_at_pick(&world.body(body).unwrap().body, point).unwrap();
            Sel::Edge { body: body.into(), index, point }
        };
        let pick = |h: &mut Harness, sel: Sel| {
            let s = &h.app.session;
            h.app.dialog.as_mut().unwrap().pick(s, sel);
        };
        let (a, b) = (edge(&h, "Base", [20.0, 0.0, 20.0]), edge(&h, "Base", [40.0, 15.0, 20.0]));
        pick(&mut h, a);
        pick(&mut h, b);
        let d = h.app.dialog.as_ref().unwrap();
        assert!(d.inputs[0].items.len() >= 2, "the route between two rim edges: {:?}", d.inputs[0].items);
        assert_eq!(crate::chain_between_ui::status_hint(d), "ui.chain_between_pick_start");
        // Two faces on different bodies have no route between them: handed to the chain-between
        // step directly, as the input itself keeps to one body.
        let face = |body: &str, point: [f64; 3]| Sel::Face {
            body: body.into(),
            index: 0,
            point: solidcraft_kernel::api::record::Vec3::new(point[0], point[1], point[2]),
        };
        let s = &h.app.session;
        let d = h.app.dialog.as_mut().unwrap();
        assert!(crate::chain_between_ui::try_pick(d, s, face("Base", [20.0, 15.0, 20.0])));
        assert_eq!(crate::chain_between_ui::status_hint(d), "ui.chain_between_pick_end");
        assert!(crate::chain_between_ui::try_pick(d, s, face("Far", [82.5, 2.5, 5.0])));
        assert_eq!(crate::chain_between_ui::status_hint(d), "ui.chain_between_no_route");
        crate::chain_between_ui::try_pick(d, s, face("Base", [20.0, 15.0, 20.0]));
        assert_eq!(crate::chain_between_ui::status_hint(d), "ui.chain_between_pick_end", "a new start clears the note");
    }

    #[test]
    fn a_chain_without_a_stored_rule_lights_the_rule_the_walk_uses() {
        let mut h = Harness::new();
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(2);
        let d = h.app.dialog.as_mut().unwrap();
        if let Kind::Fillet { chain, .. } = &mut d.kind {
            *chain = true;
        }
        d.extra.remove("edge_chain_rule");
        let tangent = CURVE_SEGMENTS.iter().position(|(key, ..)| *key == "tangent").unwrap();
        assert_eq!(curve_segment_index(h.app.dialog.as_ref().unwrap(), 0), tangent);
        assert_eq!(dialogs::fillet_rule_key(true, &h.app.dialog.as_ref().unwrap().extra), "tangent");
    }

    #[test]
    fn the_rule_card_is_one_row_beside_the_browser() {
        let mut h = Harness::new();
        h.call("ui.resize", json!({"width": 1280, "height": 720}));
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(4);
        let card = h.app.shell.chain_rule_bar_rect.expect("rule card");
        let t = Tokens::get();
        assert!(card.height() < t.control_height * 4.0, "one row, not a band: {card:?}");
        if let Some(browser) = h.app.shell.browser.filter(|r| r.is_positive()) {
            assert!(!card.intersects(browser), "card {card:?} covers the Browser {browser:?}");
        }
        let viewport = h.app.viewport.rect.unwrap();
        assert!(card.width() < viewport.width() * 0.9, "not a full-width band: {card:?}");
    }

    #[test]
    fn chain_between_is_a_toggle_in_the_bar() {
        let mut h = Harness::new();
        h.call("ui.resize", json!({"width": 1280, "height": 800}));
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(4);
        h.step(&json!({"widget":"chain_between"})).unwrap();
        h.frames(2);
        assert!(crate::chain_between_ui::is_on(h.app.dialog.as_ref().unwrap()));
        h.step(&json!({"widget":"chain_between_flip"})).unwrap();
        h.frames(2);
        assert!(crate::chain_between_ui::alt_path(h.app.dialog.as_ref().unwrap()));
        h.step(&json!({"widget":"chain_between"})).unwrap();
        h.frames(2);
        assert!(!crate::chain_between_ui::is_on(h.app.dialog.as_ref().unwrap()));
    }
}
