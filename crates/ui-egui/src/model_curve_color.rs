//! Per-model-curve colour: the construct dialog, the viewport/browser menu, and the default in
//! Preferences › Appearance.

use egui::Color32;
use serde_json::{Value, json};
use solidcraft_engine::doc::FeatureKind;
use solidcraft_engine::Sel;
use solidcraft_theme::Tokens;
use solidcraft_ui_text::tr;

use crate::SolveApp;
use crate::context_menu::act;
use crate::dialogs::tool_body::{ToolBody, render};
use crate::dialogs::{Dialog, Kind};
use crate::dialogs_appearance;
use crate::model_curve_pick::is_curve_command;
use crate::tool_form::{Accessory, Field};
use crate::ui_kit::{self, Action, Confirm, Item};

const EXTRA: &str = "curve_color";

/// The colour a model curve draws when not selected: preference override, else theme construction.
pub fn display_rgb(app: &SolveApp, override_color: Option<[u8; 3]>) -> [u8; 3] {
    if let Some(c) = override_color {
        return c;
    }
    if let Some(c) = app.preferences.model_curve_colour {
        return c;
    }
    let t = Tokens::get().construction_geom;
    [t.r(), t.g(), t.b()]
}

pub fn color32(app: &SolveApp, override_color: Option<[u8; 3]>) -> Color32 {
    let [r, g, b] = display_rgb(app, override_color);
    Color32::from_rgb(r, g, b)
}

fn feature_color(feature: &solidcraft_engine::doc::Feature) -> Option<[u8; 3]> {
    match &feature.kind {
        FeatureKind::ModelCurve { color, .. } => *color,
        _ => None,
    }
}

/// Model-curve feature ids from the current selection (and browser picks of curve rows).
pub fn selected_curve_features(app: &SolveApp) -> Vec<u64> {
    let mut ids = Vec::new();
    for s in &app.session.selection {
        if let Sel::ModelCurve { name } = s
            && let Some(f) = app.session.doc.features.iter().find(|f| f.name == *name && matches!(f.kind, FeatureKind::ModelCurve { .. }))
            && !ids.contains(&f.id)
        {
            ids.push(f.id);
        }
    }
    for s in &app.session.selection {
        if let Sel::Feature { id } = s
            && let Some(f) = app.session.doc.feature(*id)
            && matches!(f.kind, FeatureKind::ModelCurve { .. })
            && !ids.contains(id)
        {
            ids.push(*id);
        }
    }
    ids
}

fn merge_extra_color(extra: &mut serde_json::Map<String, Value>, color: Option<[u8; 3]>) {
    match color {
        Some(c) => extra.insert(EXTRA.into(), json!(c)),
        None => extra.remove(EXTRA),
    };
}

pub(crate) fn fill_dialog_from_feature(d: &mut Dialog, feature: &solidcraft_engine::doc::Feature) {
    merge_extra_color(&mut d.extra, feature_color(feature));
}

pub(crate) fn color_for_command(d: &Dialog) -> Option<Value> {
    let Kind::Construct { command, .. } = &d.kind else {
        return None;
    };
    if !is_curve_command(command) {
        return None;
    }
    Some(d.extra.get(EXTRA).cloned().unwrap_or(Value::Null))
}

pub(crate) fn dialog_rows(host: &mut impl ToolBody, app: &mut SolveApp, d: &mut Dialog) -> bool {
    let Kind::Construct { command, .. } = &d.kind else {
        return false;
    };
    if !is_curve_command(command) {
        return false;
    }
    let theme = Tokens::get().construction_geom;
    let theme_rgb = [theme.r(), theme.g(), theme.b()];
    let default_rgb = app.preferences.model_curve_colour.unwrap_or(theme_rgb);
    let mut rgb = d
        .extra
        .get(EXTRA)
        .and_then(|v| serde_json::from_value::<[u8; 3]>(v.clone()).ok())
        .unwrap_or(default_rgb);
    let mut custom = d.extra.contains_key(EXTRA);
    let label = tr!("dialog.model_curve_colour");
    let mut enter = false;
    let mode_labels = [tr!("prefs.model_curve_colour_theme"), tr!("prefs.model_curve_colour_custom")];
    let mut mode = usize::from(custom);
    enter |= render(host, [Field::segments("curve_colour_mode", &label, &mut mode, &mode_labels, &[])]);
    if mode == 0 && custom {
        d.extra.remove(EXTRA);
        custom = false;
        enter = true;
    } else if mode == 1 && !custom {
        merge_extra_color(&mut d.extra, Some(default_rgb));
        rgb = default_rgb;
        custom = true;
        enter = true;
    }
    if custom {
        let mut activated = false;
        let before = rgb;
        enter |= render(host, [Field::accessory("curve_colour_picker", Accessory::ColorWheel { label: &label, rgb: &mut rgb, activated: &mut activated })]);
        if rgb != before {
            merge_extra_color(&mut d.extra, Some(rgb));
            enter = true;
        }
        let mut reset = false;
        enter |= render(host, [Field::action("curve_colour_reset", tr!("dialog.model_curve_colour_reset"), true, &mut reset)]);
        if reset {
            d.extra.remove(EXTRA);
            enter = true;
        }
    }
    enter
}

/// A viewport or browser menu entry: Curve Colour…
pub fn menu_item(_app: &SolveApp, features: &[u64]) -> Item {
    act("ui.curveColor", tr!("ui.curve_colour"), "construction")
        .with(json!({ "features": features }))
        .on(!features.is_empty())
}

#[derive(Clone)]
pub(crate) struct Prompt {
    session: u64,
    features: Vec<u64>,
    rgb: [u8; 3],
    custom: bool,
}

pub(crate) fn ask(app: &mut SolveApp, features: Vec<u64>) {
    if features.is_empty() {
        app.set_status(tr!("ui.curve_colour_select_first"), true);
        return;
    }
    let theme = Tokens::get().construction_geom;
    let theme_rgb = [theme.r(), theme.g(), theme.b()];
    let default_rgb = app.preferences.model_curve_colour.unwrap_or(theme_rgb);
    let rgb = features
        .iter()
        .filter_map(|id| app.session.doc.feature(*id))
        .find_map(|f| feature_color(f))
        .unwrap_or(default_rgb);
    let custom = features.iter().filter_map(|id| app.session.doc.feature(*id)).any(|f| feature_color(f).is_some());
    app.menu.curve_color = Some(Prompt { session: app.session.uid, features, rgb, custom });
}

pub(crate) fn asking(app: &SolveApp) -> bool {
    app.menu.curve_color.is_some()
}

pub(crate) fn show(app: &mut SolveApp, ctx: &egui::Context) {
    let Some(mut prompt) = app.menu.curve_color.take().filter(|p| p.session == app.session.uid) else {
        return;
    };
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        return;
    }
    let title = tr!("ui.curve_colour");
    let (closed, action) = Confirm::new(egui::Id::unique("sc_curve_colour"), "construction", &title)
        .actions("OK", "Cancel", None)
        .show(ctx, true, |ui| {
            let labels = [tr!("prefs.model_curve_colour_theme"), tr!("prefs.model_curve_colour_custom")];
            let mut mode = usize::from(prompt.custom);
            if ui_kit::settings_segments(ui, &title, &mut mode, &labels) {
                prompt.custom = mode == 1;
            }
            if prompt.custom {
                let response = ui_kit::color_field(ui, &mut prompt.rgb);
                let _ = response;
            }
            if ui.button(tr!("dialog.model_curve_colour_reset")).clicked() {
                prompt.custom = false;
            }
        });
    if closed || action == Action::Cancel {
        return;
    }
    if action == Action::Ok {
        let color = if prompt.custom { Some(prompt.rgb) } else { None };
        let params = json!({ "features": prompt.features, "color": color });
        if let Err(error) = app.run("curve.set_color", params) {
            app.set_status(crate::friendly_error("curve.set_color", &error), true);
        }
        return;
    }
    app.menu.curve_color = Some(prompt);
}

pub(crate) fn appearance_settings(app: &mut SolveApp, ui: &mut egui::Ui, label_width: f32) {
    let theme = Tokens::get().construction_geom;
    let theme_rgb = [theme.r(), theme.g(), theme.b()];
    let colour_label = tr!(app, "prefs.model_curve_colour").to_string();
    ui_kit::settings_block_hint(ui, &colour_label, tr!(app, "prefs.model_curve_colour_note"), label_width, |ui| {
        let labels = [tr!(app, "prefs.model_curve_colour_theme"), tr!(app, "prefs.model_curve_colour_custom")];
        let mut selected = usize::from(app.preferences.model_curve_colour.is_some());
        if ui_kit::settings_segments(ui, &colour_label, &mut selected, &labels) {
            app.preferences.model_curve_colour = (selected == 1).then_some(theme_rgb);
        }
        let enabled = app.preferences.model_curve_colour.is_some();
        let mut rgb = app.preferences.model_curve_colour.unwrap_or(theme_rgb);
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(enabled, |ui| {
                let response = ui_kit::color_field(ui, &mut rgb);
                if response.changed() {
                    app.preferences.model_curve_colour = Some(rgb);
                }
            });
            let saved = app.preferences.model_curve_colour;
            let key = ui.make_persistent_id("model_curve_colour_hex");
            let (last, mut hex) = ui
                .data(|data| data.get_temp::<(Option<[u8; 3]>, String)>(key))
                .unwrap_or_else(|| (saved, dialogs_appearance::hex(saved.unwrap_or(theme_rgb))));
            if last != saved {
                hex = dialogs_appearance::hex(saved.unwrap_or(theme_rgb));
            }
            ui.add_enabled_ui(saved.is_some(), |ui| {
                ui_kit::settings_control_width(ui, Tokens::get().space_24 * 4.0, |ui| {
                    let response = ui_kit::cell_editor(ui, key.with("edit"), &mut hex, tr!(app, "color.hex_hint"), false);
                    if response.changed()
                        && let Some(colour) = dialogs_appearance::parse_color(&json!(hex))
                    {
                        app.preferences.model_curve_colour = Some(colour);
                    }
                });
            });
            ui.data_mut(|data| data.insert_temp(key, (app.preferences.model_curve_colour, hex)));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::display_rgb;
    use crate::scenario::Harness;
    use serde_json::json;

    #[test]
    fn preference_default_overrides_theme_when_curve_has_no_colour() {
        let mut h = Harness::new();
        h.call("ui.prefs", json!({"model_curve_colour": [10, 20, 30]}));
        assert_eq!(display_rgb(&h.app, None), [10, 20, 30]);
        assert_eq!(display_rgb(&h.app, Some([1, 2, 3])), [1, 2, 3]);
    }
}