//! Model curve display colour: the preference default and resolving overrides for the viewport.

use egui::Color32;
use solidcraft_engine::Sel;
use solidcraft_engine::doc::{Feature, FeatureKind};
use solidcraft_engine::Session;
use solidcraft_theme::Tokens;
use solidcraft_ui_text::tr;

use serde_json::json;

use crate::SolveApp;
use crate::dialogs_appearance;
use crate::ui_kit;

fn is_model_curve(f: &Feature) -> bool {
    matches!(f.kind, FeatureKind::ModelCurve { .. })
}

/// The timeline feature id for a model curve named in the viewport or browser.
pub fn model_curve_id(session: &Session, name: &str) -> Option<u64> {
    if let Some(f) = session.doc.find_feature(name).filter(|f| is_model_curve(f)) {
        return Some(f.id);
    }
    solidcraft_engine::view::model_curves(session)
        .into_iter()
        .find(|(_, n, _, _, _, _)| n == name)
        .map(|(id, _, _, _, _, _)| id)
}

fn id_from_sel(sel: &Sel, session: &Session) -> Option<u64> {
    match sel {
        Sel::Feature { id } => session.doc.feature(*id).filter(|f| is_model_curve(f)).map(|f| f.id),
        Sel::ModelCurve { name } => model_curve_id(session, name),
        _ => None,
    }
}

/// Model-curve feature ids from a selection list (viewport, browser or Appearance objects).
pub fn feature_ids_from_items(items: &[Sel], session: &Session) -> Vec<u64> {
    let mut ids = Vec::new();
    for s in items {
        if let Some(id) = id_from_sel(s, session)
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    ids
}

/// True when every item is a model curve and at least one resolves to a feature id.
pub fn items_are_model_curves(items: &[Sel], session: &Session) -> bool {
    !items.is_empty() && items.iter().all(|s| id_from_sel(s, session).is_some())
}

/// Prefer stable `Feature` ids for Appearance object rows.
pub fn normalize_curve_items(items: &mut [Sel], session: &Session) {
    for sel in items.iter_mut() {
        if let Some(id) = id_from_sel(sel, session) {
            *sel = Sel::Feature { id };
        }
    }
}

/// Model-curve feature ids from the current selection (viewport and browser).
pub fn selected_curve_features(app: &SolveApp) -> Vec<u64> {
    feature_ids_from_items(&app.session.selection, &app.session)
}

/// Stored per-curve override, when the feature has one.
pub fn stored_color(feature: &Feature) -> Option<[u8; 3]> {
    match &feature.kind {
        FeatureKind::ModelCurve { color, .. } => *color,
        _ => None,
    }
}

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
    use super::*;
    use crate::scenario::Harness;

    fn point(p: [f64; 3]) -> serde_json::Value {
        serde_json::json!({"point": p})
    }

    #[test]
    fn preference_default_overrides_theme_when_curve_has_no_colour() {
        let mut h = Harness::new();
        h.call("ui.prefs", json!({"model_curve_colour": [10, 20, 30]}));
        assert_eq!(display_rgb(&h.app, None), [10, 20, 30]);
        assert_eq!(display_rgb(&h.app, Some([1, 2, 3])), [1, 2, 3]);
    }

    #[test]
    fn feature_ids_from_model_curve_and_feature_selection() {
        let mut s = Session::default();
        s.execute(
            "curve.line",
            &serde_json::json!({"start": point([0.0, 0.0, 0.0]), "end": point([10.0, 0.0, 0.0]), "name": "Rail"}),
        )
        .unwrap();
        let id = s.doc.find_feature("Rail").unwrap().id;
        assert_eq!(feature_ids_from_items(&[Sel::ModelCurve { name: "Rail".into() }], &s), vec![id]);
        assert_eq!(feature_ids_from_items(&[Sel::Feature { id }], &s), vec![id]);
        assert!(items_are_model_curves(&[Sel::Feature { id }], &s));
    }
}