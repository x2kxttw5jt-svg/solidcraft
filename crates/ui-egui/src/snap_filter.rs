//! Point snap filter for the standalone curve windows (3D Line, 3D Arc, 3D Spline, Helix): while
//! one of them waits for a point, a bar over the viewport turns each kind of point it may snap to
//! on or off. Points of a kind that is off are neither drawn nor picked. The kinds turned off are
//! a preference (`snap_types_off`), so the choice is kept between sessions; all are on by default.
//!
//! A body's corner counts as an end point (it is where its edges end). Points of the kinds on
//! are found from the exact model ([`solidcraft_engine::snap`]), and a pick of one is saved as
//! a reference that follows the model where the kind allows (`dialogs::snap_ref`).

use egui::Align2;
use solidcraft_engine::snap::SnapKind;
use solidcraft_theme::Tokens;

use crate::SolveApp;
use crate::ui_kit::Container;
use crate::viewport::Hit;

/// Each kind of point the grid offers, row by row: its key (as saved in the preference), its
/// icon, its tooltip, and whether snapping to it works yet (the others show greyed out).
pub(crate) const TYPES: [(&str, &str, &str, bool); 9] = [
    ("end", "snap_end", "ui.snap_type_end", true),
    ("middle", "snap_middle", "ui.snap_type_middle", true),
    ("centre", "snap_centre", "ui.snap_type_centre", true),
    ("quadrant", "snap_quadrant", "ui.snap_type_quadrant", true),
    ("intersection", "snap_intersection", "ui.snap_type_intersection", true),
    ("control", "snap_control", "ui.snap_type_control", true),
    ("point", "snap_existing", "ui.snap_type_point", true),
    ("on_curve", "snap_on_curve", "ui.snap_type_on_curve", true),
    ("on_face", "snap_on_face", "ui.snap_type_on_face", true),
];

/// The key of a snap point's kind. A vertex is a body corner, where its edges end; a flat face's
/// centre is a centre.
pub(crate) fn key_of(kind: SnapKind) -> &'static str {
    match kind {
        SnapKind::End | SnapKind::Vertex => "end",
        SnapKind::Middle => "middle",
        SnapKind::Centre | SnapKind::FaceCentre => "centre",
        SnapKind::Quadrant => "quadrant",
        SnapKind::Control => "control",
    }
}

/// Whether a standalone curve window waits for a point, so the filter applies.
pub(crate) fn active(app: &SolveApp) -> bool {
    let Some(d) = app.dialog.as_ref() else { return false };
    crate::model_curve_pick::active_param_key(d).is_some() && d.active_input().is_some_and(|i| i.accept & crate::selection::SNAP_POINTS != 0)
}

/// The only kind of point the point being picked takes, when its Type names one
/// (`curve_points::only_kind`): then the grid does not apply.
fn only(app: &SolveApp) -> Option<&'static str> {
    app.dialog.as_ref().filter(|_| active(app)).and_then(crate::curve_points::only_kind)
}

/// Whether point snapping is on and kind `key` is not turned off, whatever window is open; in
/// a standalone curve window whose point being picked takes one kind, whether `key` is it.
pub(crate) fn on(app: &SolveApp, key: &str) -> bool {
    match only(app) {
        Some(only) => only == key,
        None => grid_on(app, key),
    }
}

/// [`on`] for window `d` while it is taken out of the app (a viewport click hands it on).
pub(crate) fn on_in(app: &SolveApp, d: &crate::dialogs::Dialog, key: &str) -> bool {
    match crate::curve_points::only_kind(d) {
        Some(only) => only == key,
        None => grid_on(app, key),
    }
}

fn grid_on(app: &SolveApp, key: &str) -> bool {
    !app.preferences.curve_snap_off && !app.preferences.snap_types_off.iter().any(|k| k == key)
}

/// Whether points of kind `key` may be snapped to (always, outside a standalone curve window):
/// point snapping is on and the kind is not turned off, or it is the one kind the point takes.
pub(crate) fn allows(app: &SolveApp, key: &str) -> bool {
    !active(app) || on(app, key)
}

/// Whether a viewport hit stays a candidate under the filter: a woken snap point by its kind, a
/// body corner as an end point, a sketch, 3D or construction point as an existing point.
pub(crate) fn keeps(app: &SolveApp, h: &Hit) -> bool {
    match h {
        Hit::Vertex { point, .. } => match crate::snap_wake::woken_at(app, *point) {
            Some(p) => crate::snap_wake::pickable(app, p.kind),
            None => allows(app, "end"),
        },
        Hit::SketchMidpoint { .. } => allows(app, "middle"),
        Hit::SketchPoint { .. } | Hit::SketchPoint3d { .. } | Hit::PlacedSketchPoint { .. } | Hit::ConstructionPoint { .. } => allows(app, "point"),
        _ => true,
    }
}

/// Turn kind `key` on or off.
pub(crate) fn set(app: &mut SolveApp, key: &str, on: bool) {
    let off = &mut app.preferences.snap_types_off;
    off.retain(|k| k != key);
    if !on {
        off.push(key.to_string());
        off.sort();
    }
}

/// The grid, under the ribbon, while a standalone curve window waits for a point: a button that
/// turns point snapping on and off, and over it three rows of three kinds of point.
pub(crate) fn show(app: &mut SolveApp, ui: &mut egui::Ui) {
    if !active(app) || app.shell.chain_rule_bar_rect.is_some() {
        return;
    }
    let Some(viewport) = app.viewport.rect else { return };
    let content = crate::shell::workspace_content(app, crate::shell::panel_bounds(app, viewport));
    if !content.is_positive() {
        return;
    }
    let t = Tokens::get();
    let y = app.shell.ribbon_overlay.filter(|r| r.is_positive()).map(|r| r.bottom() + t.space_4).unwrap_or_else(|| content.top() + t.space_4);
    // Beside the browser and any other panel at the left, so the grid never covers their rows.
    let cell = t.control_height * 1.25;
    let size = egui::vec2(cell * 3.0 + t.space_2 * 2.0 + t.space_4 * 2.0, cell * 3.9 + t.space_2 * 4.0 + t.space_4 * 2.0);
    let covered: Vec<egui::Rect> = crate::shell::covered_rects(app).into_iter().chain(app.shell.browser).filter(|r| r.is_positive()).collect();
    let mut left = content.left() + t.space_8;
    for _ in 0..covered.len() {
        let at = egui::Rect::from_min_size(egui::pos2(left, y), size);
        match covered.iter().filter(|r| r.intersects(at)).map(|r| r.right()).fold(None, |m: Option<f32>, x| Some(m.map_or(x, |m| m.max(x)))) {
            Some(right) => left = right + t.space_4,
            None => break,
        }
    }
    let anchor = egui::pos2(left, y);
    let ctx = ui.ctx().clone();
    let mut snapping = !app.preferences.curve_snap_off;
    let mut on: Vec<bool> = TYPES.iter().map(|(key, ..)| !app.preferences.snap_types_off.iter().any(|k| k == key)).collect();
    let before = (snapping, on.clone());
    let card =
        Container::navigation_card_order(&ctx, egui::Id::unique("snap_filter_grid"), anchor, Align2::LEFT_TOP, egui::Order::Foreground, |ui| {
            let width = cell * 3.0 + t.space_2 * 2.0;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(width, cell * 0.9), egui::Sense::hover());
            let tip = solidcraft_ui_text::tr(if snapping { "ui.snap_toggle_on" } else { "ui.snap_toggle_off" });
            let toggle = lit_button(ui, rect, "snap_toggle", tip, snapping, true);
            crate::scenario::publish_rect("snap:toggle", rect);
            if toggle.clicked() {
                snapping = !snapping;
            }
            ui.add_space(t.space_2);
            for row in 0..3 {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(width, cell), egui::Sense::hover());
                for col in 0..3 {
                    let i = row * 3 + col;
                    let Some(((key, icon, tip, works), flag)) = TYPES.get(i).zip(on.get_mut(i)) else { continue };
                    let x = rect.left() + col as f32 * (cell + t.space_2);
                    let r = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(cell, cell));
                    let mut text = solidcraft_ui_text::tr(*tip).to_string();
                    if !works {
                        text = format!("{text} ({})", solidcraft_ui_text::tr("ui.snap_type_coming"));
                    }
                    let b = lit_button(ui, r, icon, &text, *flag && *works && snapping, *works && snapping);
                    crate::scenario::publish_rect(&format!("snap:{key}"), r);
                    if b.clicked() && *works && snapping {
                        *flag = !*flag;
                    }
                }
                ui.add_space(t.space_2);
            }
        });
    if (snapping, on.clone()) != before {
        app.preferences.curve_snap_off = !snapping;
        for ((key, ..), flag) in TYPES.iter().zip(&on) {
            set(app, key, *flag);
        }
    }
    crate::scenario::publish_rect("snap:grid", card.response.rect);
}

/// An icon button in `rect`, lit while `lit`, greyed out and inert unless `enabled`.
fn lit_button(ui: &mut egui::Ui, rect: egui::Rect, icon: &str, tip: &str, lit: bool, enabled: bool) -> egui::Response {
    let t = Tokens::get();
    if lit {
        ui.painter().rect_filled(rect, t.control_radius, t.accent_soft);
    }
    let ink = if enabled { None } else { Some(t.text_dim.gamma_multiply(0.5)) };
    let response = crate::ui_kit::icon_button_colored(ui, rect, icon, tip, ink);
    if lit {
        ui.painter().rect_stroke(rect, t.control_radius, egui::Stroke::new(2.0, t.accent), egui::StrokeKind::Inside);
    }
    crate::ui_kit::BackingTooltipExt::backing_on_hover_text(response, tip)
}
