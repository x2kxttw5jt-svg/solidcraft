//! Curve rule and face rule pickers over the viewport while a chaining command is active.
use crate::{SolveApp, dialogs::Kind, selection::ChainRuleCaps, ui_kit};
use egui::{Align2, Rect};
use serde_json::{Map, Value, json};
use solidcraft_theme::Tokens;
use ui_kit::{BackingTooltipExt as _, Container};

fn active_caps(d: &crate::dialogs::Dialog) -> Option<ChainRuleCaps> {
    let input = d.inputs.get(d.active)?;
    let caps = input.chain_rules.filter(|c| c.active())?;
    // An Extrude's face rules matter once a face is picked: a sketch's profiles have none, and
    // the bar would stand over the view's top, where the arrows and picks are.
    let faces_only = caps.face && !caps.curve;
    // Press Pull is about its arrow, which the bar would stand over.
    if faces_only && matches!(d.kind, Kind::Extrude { .. }) && d.press_pull {
        return None;
    }
    if faces_only && matches!(d.kind, Kind::Extrude { .. }) && !input.items.iter().any(|x| matches!(x, solidcraft_engine::Sel::Face { .. })) {
        return None;
    }
    Some(caps)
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

/// Where a dialog keeps the chain tolerances: the keys the commands take them under.
pub(crate) const ANGLE_KEY: &str = "chain_angle_tolerance";
pub(crate) const GAP_KEY: &str = "chain_gap_tolerance";
/// Whether the tolerance fields, when they do not fit in the card, are open below it.
const TOLERANCE_OPEN_KEY: &str = "chain_tolerance_open";

/// Which tolerances the lit rules use, `(angle, gap)`: Tangent and Connected curve rules walk
/// by both, the Tangent face rule by the angle.
pub(crate) fn tolerance_fields(curve: Option<&str>, face: Option<&str>) -> (bool, bool) {
    let curve = matches!(curve, Some("tangent" | "connected"));
    (curve || face == Some("tangent"), curve)
}

/// A tolerance the dialog keeps, if it is one a rule takes.
fn tolerance(extra: &Map<String, Value>, key: &str, check: fn(f64) -> Result<(), String>) -> Option<f64> {
    extra.get(key).and_then(Value::as_f64).filter(|v| check(*v).is_ok())
}

/// The curve rule's options in the dialog: its tolerances.
pub(crate) fn curve_options(extra: &Map<String, Value>) -> solidcraft_engine::doc::EdgeChainOptions {
    solidcraft_engine::doc::EdgeChainOptions {
        angle_tolerance: tolerance(extra, ANGLE_KEY, solidcraft_engine::doc::check_chain_angle),
        gap_tolerance: tolerance(extra, GAP_KEY, solidcraft_engine::doc::check_chain_gap),
        ..Default::default()
    }
}

/// The face rule's options in the dialog: its angle tolerance.
pub(crate) fn face_options(extra: &Map<String, Value>) -> solidcraft_engine::doc::FaceChainOptions {
    solidcraft_engine::doc::FaceChainOptions { angle_tolerance: tolerance(extra, ANGLE_KEY, solidcraft_engine::doc::check_chain_angle) }
}

/// Tells chains walked with other tolerances apart; empty at the defaults.
pub(crate) fn tolerance_key(extra: &Map<String, Value>) -> String {
    match curve_options(extra) {
        solidcraft_engine::doc::EdgeChainOptions { angle_tolerance: None, gap_tolerance: None, .. } => String::new(),
        o => format!("|{:?}|{:?}", o.angle_tolerance, o.gap_tolerance),
    }
}

/// Puts the tolerances the given rules use into a command's params.
pub(crate) fn attach_tolerances(extra: &Map<String, Value>, p: &mut Value, curve: Option<&str>, face: Option<&str>) {
    let (angle, gap) = tolerance_fields(curve, face);
    let o = curve_options(extra);
    if let (true, Some(a)) = (angle, o.angle_tolerance) {
        p[ANGLE_KEY] = json!(a);
    }
    if let (true, Some(g)) = (gap, o.gap_tolerance) {
        p[GAP_KEY] = json!(g);
    }
}

/// A chain-between segment's `options`: the tolerances its rule uses, if any is set.
pub(crate) fn segment_options(extra: &Map<String, Value>, curve: Option<&str>, face: Option<&str>) -> Option<Value> {
    let mut p = json!({});
    attach_tolerances(extra, &mut p, curve, face);
    let mut out = Map::new();
    for (key, name) in [(ANGLE_KEY, "angle_tolerance"), (GAP_KEY, "gap_tolerance")] {
        if let Some(v) = p.get(key) {
            out.insert(name.into(), v.clone());
        }
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

/// The tolerances a stored chain-between segment was walked with.
pub(crate) fn segment_tolerances(seg: &Value) -> (Option<f64>, Option<f64>) {
    let at = |name: &str| seg.get("options").and_then(|o| o.get(name)).and_then(Value::as_f64);
    (at("angle_tolerance"), at("gap_tolerance"))
}

/// Takes the dialog's tolerances out, to put back with [`put_tolerances`].
pub(crate) fn take_tolerances(extra: &mut Map<String, Value>) -> (Option<f64>, Option<f64>) {
    (extra.remove(ANGLE_KEY).and_then(|v| v.as_f64()), extra.remove(GAP_KEY).and_then(|v| v.as_f64()))
}

/// Sets the dialog's tolerances: none is the default.
pub(crate) fn put_tolerances(extra: &mut Map<String, Value>, (angle, gap): (Option<f64>, Option<f64>)) {
    for (key, v) in [(ANGLE_KEY, angle), (GAP_KEY, gap)] {
        match v {
            Some(v) => extra.insert(key.into(), json!(v)),
            None => extra.remove(key),
        };
    }
}

/// An edited feature's curve rule tolerances, into its dialog.
pub(crate) fn load_curve_options(extra: &mut Map<String, Value>, o: &solidcraft_engine::doc::EdgeChainOptions) {
    put_tolerances(extra, (o.angle_tolerance, o.gap_tolerance));
}

/// An edited feature's face rule tolerance, into its dialog.
pub(crate) fn load_face_options(extra: &mut Map<String, Value>, o: &solidcraft_engine::doc::FaceChainOptions) {
    put_tolerances(extra, (o.angle_tolerance, None));
}

/// Walks the dialog's chains again after a tolerance changed, and lights them.
fn rerun_chains(d: &mut crate::dialogs::Dialog, session: &solidcraft_engine::Session, input: usize) {
    d.invalidate_face_chain_cache();
    if matches!(d.kind, Kind::Fillet { .. }) && input == 0 {
        d.sync_fillet_chain(session);
    } else {
        if let Some(inp) = d.inputs.get_mut(input)
            && inp.chain == Some(true)
        {
            inp.chain_written.clear();
        }
        d.sync_input_chains(session);
    }
    d.sync_chain_pick_highlight(session);
}

/// The tolerance fields the lit rules use, each a title beside its field: Angle in degrees and
/// Gap in the design's units (0, off). True when one changed.
fn tolerance_controls(
    ui: &mut egui::Ui,
    field_w: f32,
    (show_angle, show_gap): (bool, bool),
    angle: &mut f64,
    gap: &mut f64,
    units: &str,
    decimals: u8,
) -> bool {
    let t = Tokens::get();
    let mut changed = false;
    let field = |ui: &mut egui::Ui, salt: &str, title: &str, tip: &str, add: &mut dyn FnMut(&mut egui::Ui) -> egui::Response| {
        ui.push_id(salt, |ui| {
            ui.label(solidcraft_ui_text::tr(title));
            ui.allocate_ui(egui::vec2(field_w, t.control_height), |ui| {
                ui.set_width(field_w);
                add(ui).backing_on_hover_text(solidcraft_ui_text::tr(tip)).changed()
            })
            .inner
        })
        .inner
    };
    if show_angle {
        let range = solidcraft_engine::doc::CHAIN_ANGLE_RANGE;
        changed |=
            field(ui, "chain_angle", "ui.chain_angle", "ui.chain_angle_tip", &mut |ui| ui_kit::number_field(ui, angle, range.clone(), 0.1, " deg"));
    }
    if show_gap {
        if show_angle {
            ui.add_space(t.space_4);
        }
        let max = solidcraft_engine::doc::CHAIN_GAP_MAX;
        changed |= field(ui, "chain_gap", "ui.chain_gap", "ui.chain_gap_tip", &mut |ui| {
            ui_kit::bounded_length_field(ui, gap, units, decimals, 0.0..=max, 0.001)
        });
    }
    changed
}

/// The tolerances, as typed into the fields, back into the dialog: the default angle and a
/// gap of 0 are kept as nothing.
fn store_tolerances(extra: &mut Map<String, Value>, angle: f64, gap: f64) {
    let angle = (solidcraft_engine::doc::check_chain_angle(angle).is_ok() && (angle - solidcraft_engine::doc::CHAIN_ANGLE_DEFAULT).abs() > 1e-9)
        .then_some(angle);
    let gap = solidcraft_engine::doc::check_chain_gap(gap).is_ok().then_some(gap);
    put_tolerances(extra, (angle, gap));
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
    let (mut angle, mut gap, mut tolerance_open) = {
        let Some(d) = app.dialog.as_ref() else { return };
        let o = curve_options(&d.extra);
        (
            o.angle_tolerance.unwrap_or(solidcraft_engine::doc::CHAIN_ANGLE_DEFAULT),
            o.gap_tolerance.unwrap_or(0.0),
            d.extra.get(TOLERANCE_OPEN_KEY).and_then(Value::as_bool).unwrap_or(false),
        )
    };
    let units = app.session.doc.units.clone();
    let decimals = app.preferences.length_decimals;
    // The card keeps to the room beside the Browser: the fields fold in only where they fit.
    let (y, room_left, room_right) = ribbon_band(app, content);
    // Less the card's margins and outline.
    let room = room_right - room_left - t.space_4 * 2.0 - 2.0;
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
    // One row: titles beside their buttons where the room allows, else the buttons alone (their
    // tooltips name them), narrowed if even those do not fit.
    let groups = [
        (caps.curve, "ui.curve_rule_title", curve_segments.len()),
        (caps.face, "ui.face_rule_title", face_segments.len()),
        (true, "ui.chain_between", if chain_between_on { 2 } else { 1 }),
    ];
    let font = egui::TextStyle::Body.resolve(ui.style());
    let groups: Vec<(f32, usize)> = groups
        .iter()
        .filter(|(shown, ..)| *shown)
        .map(|(_, title, count)| (ui.painter().layout_no_wrap(solidcraft_ui_text::tr(*title).to_string(), font.clone(), t.text).size().x, *count))
        .collect();
    let (titles, segment_w) = strip_fit(&groups, room);
    // Centred in the room; where it is wider than the room it still starts beside the Browser.
    let half = strip_width(&groups, titles, segment_w) / 2.0 + t.space_4 + 1.0;
    let anchor = egui::pos2(((room_left + room_right) / 2.0).max(room_left + half), y);
    let (mut curve_changed, mut curve_rect) = (false, None);
    let (mut face_changed, mut face_rect) = (false, None);
    let mut chain_between_changed = false;
    let (mut tolerance_changed, mut tolerance_button) = (false, None);
    let field_w = t.control_height * 2.5;
    let card =
        Container::navigation_card_order(&ctx, egui::Id::unique("edge_chain_bar"), anchor, Align2::CENTER_TOP, egui::Order::Foreground, |ui| {
            ui.set_max_width((free.width() - t.space_8 * 2.0).max(0.0));
            // Each rule in its own id scope: two `vertical`s of one parent share an id in egui,
            // so their segments would share widget ids and the second would take the clicks.
            let group = |ui: &mut egui::Ui, salt: &str, title: &str, selected: &mut usize, segments: &[ui_kit::IconSegment]| {
                titled(ui, salt, titles.then_some(title), |ui| {
                    let w = (segment_w * segments.len() as f32).min(ui.available_width());
                    let bar = ui.allocate_ui(egui::vec2(w, t.control_height), |ui| {
                        ui.set_width(w);
                        ui_kit::segmented_icons(ui, selected, segments, &[])
                    });
                    (bar.inner, bar.response.rect)
                })
            };
            // One row: the rules, then Chain between, so the card is only as wide and tall as
            // its controls and never a band across the view.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = t.space_2;
                if caps.curve {
                    let (changed, rect) = group(ui, "curve_rule", "ui.curve_rule_title", &mut curve_segment, &curve_segments);
                    (curve_changed, curve_rect) = (changed, Some(rect));
                }
                if caps.face {
                    if caps.curve {
                        ui.add_space(t.space_8);
                    }
                    let (changed, rect) = group(ui, "face_rule", "ui.face_rule_title", &mut face_segment, &face_segments);
                    (face_changed, face_rect) = (changed, Some(rect));
                }
                ui.add_space(t.space_8);
                chain_between_changed = chain_between_controls(ui, titles, segment_w, &mut chain_between_on, &mut chain_between_alt);
                // The rules lit now, so a field shows as soon as its rule is picked.
                let curve = caps.curve.then(|| CURVE_SEGMENTS.get(curve_segment).map(|(key, ..)| *key)).flatten();
                let face = caps.face.then(|| FACE_SEGMENTS.get(face_segment).map(|(key, ..)| *key)).flatten();
                let shown = tolerance_fields(curve, face);
                let count = usize::from(shown.0) + usize::from(shown.1);
                if count > 0 {
                    ui.add_space(t.space_8);
                    // Each field with its title beside it.
                    let wanted = (field_w + t.control_height * 2.0) * count as f32;
                    if ui.min_rect().width() + wanted <= room {
                        let fields = ui.horizontal(|ui| tolerance_controls(ui, field_w, shown, &mut angle, &mut gap, &units, decimals));
                        tolerance_changed = fields.inner;
                        crate::scenario::publish_rect("chain:tolerance", fields.response.rect);
                    } else {
                        let button = ui
                            .push_id("chain_tolerance", |ui| {
                                ui_kit::compact_toggle(ui, ui_kit::MOVE_DOWN, solidcraft_ui_text::tr("ui.chain_tolerance_tip"), true, tolerance_open)
                            })
                            .inner;
                        if button.clicked() {
                            tolerance_open = !tolerance_open;
                        }
                        crate::scenario::publish_rect("chain:tolerance", button.rect);
                        tolerance_button = Some((button.rect, shown));
                    }
                }
            });
        });
    // What is not a button (Chain between's hint and its segments) has its own small card under
    // the strip, so the strip stays one row.
    let has_segments = app.dialog.as_ref().is_some_and(|d| crate::chain_between_ui::has_segments(d, caps));
    let notes = (chain_between_on || has_segments).then(|| {
        Container::navigation_card_order(
            &ctx,
            egui::Id::unique("edge_chain_notes"),
            card.response.rect.center_bottom() + egui::vec2(0.0, t.space_2),
            Align2::CENTER_TOP,
            egui::Order::Foreground,
            |ui| {
                if chain_between_on {
                    ui.label(solidcraft_ui_text::tr(status_hint));
                }
                if let Some(d) = app.dialog.as_mut()
                    && crate::chain_between_ui::segments_panel(ui, d, &app.session, caps)
                {
                    chain_between_changed = true;
                }
            },
        )
        .response
        .rect
    });
    // Fields that do not fit open in a card of their own under their button.
    let popup = tolerance_button.filter(|_| tolerance_open).map(|(button, shown)| {
        Container::navigation_card_order(
            &ctx,
            egui::Id::unique("edge_chain_tolerance"),
            egui::pos2(button.center().x, notes.map_or(button.bottom(), |n| n.bottom().max(button.bottom()))),
            Align2::CENTER_TOP,
            egui::Order::Foreground,
            |ui| {
                ui.horizontal(|ui| tolerance_changed |= tolerance_controls(ui, field_w, shown, &mut angle, &mut gap, &units, decimals));
            },
        )
        .response
        .rect
    });
    if let Some(d) = app.dialog.as_mut() {
        if tolerance_open && tolerance_button.is_some() {
            d.extra.insert(TOLERANCE_OPEN_KEY.into(), json!(true));
        } else {
            d.extra.remove(TOLERANCE_OPEN_KEY);
        }
        if tolerance_changed {
            store_tolerances(&mut d.extra, angle, gap);
            rerun_chains(d, &app.session, input);
        }
    }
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
    let shield = notes.into_iter().chain(popup).fold(rect, Rect::union).expand(t.space_2);
    app.shell.chain_rule_bar_rect = shield.is_positive().then_some(shield);
}

/// A group of the strip: its title, where shown, beside what `add` draws.
fn titled<R>(ui: &mut egui::Ui, salt: &str, title: Option<&str>, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.push_id(salt, |ui| {
        ui.horizontal(|ui| {
            match title {
                Some(title) => {
                    ui.label(solidcraft_ui_text::tr(title));
                }
                // The buttons keep their ids with and without the title.
                None => ui.skip_ahead_auto_ids(1),
            }
            add(ui)
        })
        .inner
    })
    .inner
}

/// Chain between and, while it is on, the other way round: two toggles in the shared segmented
/// control, so they show their state like the rules beside them.
fn chain_between_controls(ui: &mut egui::Ui, title: bool, segment_w: f32, on: &mut bool, alt: &mut bool) -> bool {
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
    let changed = titled(ui, "chain_between", title.then_some("ui.chain_between"), |ui| {
        let w = (segment_w * segments.len() as f32).min(ui.available_width());
        ui.allocate_ui(egui::vec2(w, t.control_height), |ui| {
            ui.set_width(w);
            ui_kit::segmented_icons(ui, &mut picked, &segments, states.get(..segments.len()).unwrap_or(&states))
        })
        .inner
    });
    match (changed, picked) {
        (true, 0) => *on = !*on,
        (true, 1) => *alt = !*alt,
        _ => return false,
    }
    true
}

/// The width of the strip's controls: each group's buttons, with its title beside them when
/// `titles`, and the tolerance button's room at the end. `groups` is (title width, buttons).
fn strip_width(groups: &[(f32, usize)], titles: bool, segment_w: f32) -> f32 {
    let t = Tokens::get();
    let each: f32 = groups.iter().map(|(title, n)| segment_w * *n as f32 + if titles { title + t.space_2 } else { 0.0 }).sum();
    let gaps = (t.space_8 + t.space_2 * 2.0) * groups.len() as f32;
    each + gaps + t.control_height
}

/// How the strip fits `room` on one row: whether titles show, and the width of one button. The
/// buttons narrow before the titles go.
fn strip_fit(groups: &[(f32, usize)], room: f32) -> (bool, f32) {
    let t = Tokens::get();
    let full = t.control_height * 1.5;
    let buttons: usize = groups.iter().map(|(_, n)| n).sum();
    let spare = |titles: bool| (room - strip_width(groups, titles, 0.0)) / buttons.max(1) as f32;
    let titled = spare(true);
    if titled >= t.control_height {
        return (true, titled.min(full));
    }
    (false, spare(false).clamp(t.control_height, full))
}

/// The top of the card's band, below the ribbon, and the free span the Browser and the other
/// panels leave across it (the card itself is left out of what covers the view).
fn ribbon_band(app: &SolveApp, free: Rect) -> (f32, f32, f32) {
    let t = Tokens::get();
    let y = app.shell.ribbon_overlay.filter(|r| r.is_positive()).map(|r| r.bottom() + t.space_4).unwrap_or_else(|| free.top() + t.space_4);
    // One row of controls and the card's margins.
    let height = t.control_height + t.space_4 * 2.0;
    let band = egui::Rect::from_min_max(egui::pos2(free.left(), y), egui::pos2(free.right(), y + height));
    let own = app.shell.chain_rule_bar_rect;
    // The dialog's column too, though it starts below the band: its body scrolls up under it.
    let mid = free.center().x;
    let dialog = app.viewport.dialog_rect.filter(|r| r.left() > mid || r.right() < mid);
    let covers: Vec<Rect> = crate::shell::covered_rects(app)
        .into_iter()
        .chain(app.shell.browser)
        .filter(|r| r.intersects(band))
        .chain(dialog)
        .filter(|r| r.is_positive() && Some(*r) != own)
        .collect();
    let (left, right) = room_between(free, &covers);
    (y, left, right)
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

    /// The rule strip stays right of the Browser, one row tall, whatever it offers: Chain
    /// between on (with its hint underneath, on its own card) does not stack or widen it.
    #[test]
    fn the_rule_strip_never_covers_the_browser() {
        for (width, height) in [(1280, 720), (1600, 900)] {
            let mut h = Harness::new();
            h.call("ui.resize", json!({"width": width, "height": height}));
            h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
            h.frames(4);
            let t = Tokens::get();
            for between in [false, true] {
                if between {
                    h.step(&json!({"widget":"chain_between"})).unwrap();
                    h.frames(3);
                    assert!(crate::chain_between_ui::is_on(h.app.dialog.as_ref().unwrap()));
                }
                let browser = h.app.shell.browser.filter(|r| r.is_positive()).expect("Browser");
                for handle in ["chain:curve-intent", "chain:face-intent"] {
                    let bar = crate::scenario::rect_of(handle).expect(handle);
                    assert!(!bar.intersects(browser), "{width}: {handle} {bar:?} covers the Browser {browser:?}");
                    assert!(bar.height() <= t.control_height + 1.0, "{width}: {bar:?}");
                }
                let curve = crate::scenario::rect_of("chain:curve-intent").unwrap();
                let face = crate::scenario::rect_of("chain:face-intent").unwrap();
                assert!((curve.center().y - face.center().y).abs() < 1.0, "{width}: one row: {curve:?} {face:?}");
                let shield = h.app.shell.chain_rule_bar_rect.expect("rule strip");
                assert!(!shield.intersects(browser), "{width}: {shield:?} covers the Browser {browser:?}");
            }
        }
    }

    #[test]
    fn a_narrow_room_drops_the_titles_then_narrows_the_buttons() {
        let t = Tokens::get();
        let groups = [(60.0, 6), (60.0, 5), (80.0, 1)];
        let full = t.control_height * 1.5;
        assert_eq!(strip_fit(&groups, 4000.0), (true, full));
        let (titles, w) = strip_fit(&groups, strip_width(&groups, true, t.control_height + 1.0));
        assert!(titles && (w - t.control_height - 1.0).abs() < 0.01, "{w}");
        let (titles, w) = strip_fit(&groups, strip_width(&groups, false, full));
        assert!(!titles && w == full, "{w}");
        let (titles, w) = strip_fit(&groups, 100.0);
        assert!(!titles && w == t.control_height, "{w}");
    }

    /// The tolerance fields show only while a rule that uses them is lit: Angle and Gap with
    /// the Tangent and Connected curve rules, Angle with the Tangent face rule; and a command
    /// gets only the tolerances its rule uses, the defaults as nothing.
    #[test]
    fn tolerance_fields_show_only_for_the_rules_that_use_them() {
        for (curve, face, shown) in [
            (Some("tangent"), Some("single"), (true, true)),
            (Some("connected"), None, (true, true)),
            (Some("single"), Some("tangent"), (true, false)),
            (None, Some("tangent"), (true, false)),
        ] {
            assert_eq!(tolerance_fields(curve, face), shown, "{curve:?} {face:?}");
        }
        for rule in ["single", "adjacent", "face_edges", "feature_curves"] {
            assert_eq!(tolerance_fields(Some(rule), Some("single")), (false, false), "{rule}");
        }
        for rule in ["single", "adjacent", "feature", "body"] {
            assert_eq!(tolerance_fields(None, Some(rule)), (false, false), "{rule}");
        }
        let mut extra = Map::new();
        store_tolerances(&mut extra, 2.0, 0.0);
        assert!(extra.is_empty(), "the defaults are kept as nothing: {extra:?}");
        store_tolerances(&mut extra, 5.0, 0.02);
        let mut p = json!({});
        attach_tolerances(&extra, &mut p, Some("adjacent"), None);
        assert_eq!(p, json!({}));
        attach_tolerances(&extra, &mut p, None, Some("tangent"));
        assert_eq!(p, json!({"chain_angle_tolerance": 5.0}));
        attach_tolerances(&extra, &mut p, Some("tangent"), None);
        assert_eq!(p, json!({"chain_angle_tolerance": 5.0, "chain_gap_tolerance": 0.02}));
        extra.insert(ANGLE_KEY.into(), json!(-1.0));
        assert_eq!(curve_options(&extra).angle_tolerance, None, "a value out of range is not used");

        let mut h = Harness::new();
        h.call("ui.resize", json!({"width": 1280, "height": 720}));
        h.step(&json!({"call":"ui.start","params":{"command":"solid.fillet"}})).unwrap();
        h.frames(4);
        let shown = || crate::scenario::rect_of("chain:tolerance").is_some_and(|r| r.is_positive());
        assert!(shown(), "Tangent, the rule a round opens with, chains by tolerance");
        // Each curve rule as its button sets it (the face rules share some of their names).
        for (rule, on) in
            [("single", false), ("adjacent", false), ("connected", true), ("face_edges", false), ("feature_curves", false), ("tangent", true)]
        {
            let index = CURVE_SEGMENTS.iter().position(|(key, ..)| *key == rule).unwrap();
            let s = &h.app.session;
            apply_curve_segment(h.app.dialog.as_mut().unwrap(), s, 0, index);
            h.frames(2);
            assert_eq!(shown(), on, "{rule}");
        }
        let card = h.app.shell.chain_rule_bar_rect.expect("rule card");
        assert!(card.height() < Tokens::get().control_height * 4.0, "still one row: {card:?}");
        h.app.dialog = None;
        h.step(&json!({"call":"ui.start","params":{"command":"solid.shell"}})).unwrap();
        h.frames(4);
        assert!(shown(), "a shell opens with the Tangent face rule, which chains by angle");
        h.step(&json!({"widget":"adjacent"})).unwrap();
        h.frames(2);
        assert!(!shown(), "Adjacent faces take no tolerance");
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
