//! Curves kept as 3D sketches that stand for their curves (`SketchView::curve`). The model curve buttons'
//! 3D Line, 3D Arc and 3D Spline open the standalone curve dialogs; only in an open 3D sketch (a
//! curve opened from the Browser to edit it) do they run the 3D sketch tools there. The Browser
//! lists such a sketch in the Curves folder; a double-click opens it again to edit its curves.

use crate::SolveApp;
use crate::i18n::LocaleNames as _;

/// The 3D sketch tool a model curve button runs.
pub(crate) fn tool_for(id: &str) -> Option<&'static str> {
    match id {
        "curve.line" => Some("sketch.line3d"),
        "curve.arc" => Some("sketch.arc3d"),
        "curve.spline" => Some("sketch.spline3d"),
        _ => None,
    }
}

/// The tools the Curve panel offers while a curve is open.
const CURVE_TOOLS: [&str; 4] = ["sketch.line3d", "sketch.arc3d", "sketch.spline3d", "sketch.spline3d.control_point"];

/// How the 3D Arc tool takes its slots in a curve: each slot one input, so the arc is never
/// over-defined (start: a point or tangent to a curve's end; middle: a through point or a size).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ArcOptions {
    /// 0: the start is a point; 1: the start continues the curve end clicked, tangent (G1) to it.
    pub start: usize,
    /// 0: a through point; 1: a radius; 2: a diameter.
    pub size: usize,
    /// The radius or diameter as typed: a length or an expression.
    pub value: String,
}

impl ArcOptions {
    /// The size the arc command takes, when one is set and typed: `("radius" | "diameter", text)`.
    pub(crate) fn size_param(&self) -> Option<(&'static str, &str)> {
        let text = self.value.trim();
        if text.is_empty() {
            return None;
        }
        match self.size {
            1 => Some(("radius", text)),
            2 => Some(("diameter", text)),
            _ => None,
        }
    }

    /// The radius the preview draws, when the typed size is a plain number.
    pub(crate) fn preview_radius(&self) -> Option<f64> {
        let (key, text) = self.size_param()?;
        let value: f64 = text.trim_end_matches("mm").trim().parse().ok()?;
        let r = if key == "diameter" { value * 0.5 } else { value };
        (r.is_finite() && r > 0.0).then_some(r)
    }
}

/// Is a curve open for drawing: the active sketch stands for its curves?
pub(crate) fn active(app: &SolveApp) -> bool {
    app.session.active_sketch.and_then(|id| app.session.doc.feature(id)).and_then(|f| f.kind.sketch_folder()) == Some("curves")
}

/// The Curve panel's header: the curve's name, with a curve icon.
pub(crate) fn presentation(app: &SolveApp) -> Option<crate::panel_runtime::PanelPresentation> {
    let feature = app.session.active_sketch.and_then(|id| app.session.doc.feature(id))?;
    Some(crate::panel_runtime::PanelPresentation {
        title: solidcraft_ui_text::Locale::for_language(&app.preferences.language).given_name(&feature.name),
        icon: "spline".into(),
        status: None,
        attention: false,
        actions: Vec::new(),
        menu_heading: None,
    })
}

/// The Curve panel: which curve tool draws, the 3D Arc's slots, and Done, which puts the tool
/// down and so finishes the curve.
pub(crate) fn body(app: &mut SolveApp, ui: &mut egui::Ui) {
    let current = app.tool.as_ref().map_or("", |t| t.cmd);
    let mut start_tool = None;
    let mut done = false;
    let mut options = app.curve_arc.clone();
    crate::ui_kit::scope(ui, |ui| {
        let top = ui.cursor().top();
        let choices: Vec<_> = CURVE_TOOLS
            .iter()
            .filter_map(|id| solidcraft_engine::find_command(id))
            .map(|spec| crate::ui_kit::ToolChoice { key: spec.id, icon: spec.icon, label: app.tr_command(spec.id, spec.label), enabled: true })
            .collect();
        start_tool = crate::ui_kit::tool_choices(ui, app.tr_label("Curves"), current, &choices);
        if current == "sketch.arc3d" {
            let starts = [app.tr_label("Point"), app.tr_label("Tangent")];
            crate::ui_kit::choice_row(ui, app.tr_label("Start"), "curve_arc_start", &mut options.start, &starts);
            let sizes = [app.tr_label("Through point"), app.tr_label("Radius"), app.tr_label("Diameter")];
            crate::ui_kit::choice_row(ui, app.tr_label("Size"), "curve_arc_size", &mut options.size, &sizes);
            if options.size > 0 {
                let label = if options.size == 1 { app.tr_label("Radius") } else { app.tr_label("Diameter") };
                crate::ui_kit::expr_row_positive(ui, label, &mut options.value);
            } else if options.start == 1 {
                // A tangent start and an end set the arc: nothing is left for a through point.
                crate::ui_kit::value_row(ui, app.tr_label("Size"), app.tr_label("From the end"));
            }
        }
        let button = crate::ui_kit::button(ui, tr!(app, "ui.dialog_done"), crate::ui_kit::Button::Primary);
        crate::panel_runtime::register_content_focus(ui.ctx(), &button);
        crate::scenario::publish_handle("curve_panel:done", button.rect.center());
        crate::panel_runtime::report_content_extent(ui, top, button.rect.bottom() - top, false);
        done = button.clicked();
    });
    if options != app.curve_arc {
        app.curve_arc = options;
        crate::sketch3d::reset_chain();
    }
    if let Some(id) = start_tool {
        app.start(id);
    }
    if done {
        crate::tools::finish(app);
    }
}
