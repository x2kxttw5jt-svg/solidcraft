//! The Appearance window's curve section: one style panel for standalone curves, 3D curves,
//! sketch curves and the curve sets in a component's Curves folder. It opens with the picked
//! curves' stored look, shows Mixed where they differ, and sends only what the user changed, all
//! in one `curve.set_color` step. Each property's Default clears it rather than storing the
//! default value.

use serde_json::{Map, Value, json};
use solidcraft_engine::doc::FeatureKind;
use solidcraft_engine::doc::curve::ModelCurveDef;
use solidcraft_engine::sketch::{CurveEnds, CurveKind, CurveLineStyle, CurveMarks, CurveStrokeWeight, Sketch};
use solidcraft_engine::{Sel, Session};

/// A picked curve, or a whole curve set from the Curves folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A standalone curve: its feature id.
    Model(u64),
    /// One curve or 3D curve of a sketch.
    Curve { sketch: u64, curve: String },
    /// Every curve of a curve set (a 3D sketch listed in the Curves folder).
    Whole(u64),
}

/// The curves `items` name, each once, in pick order.
pub fn targets(items: &[Sel], session: &Session) -> Vec<Target> {
    let mut out = Vec::new();
    for sel in items {
        let target = match sel {
            Sel::ModelCurve { name } => crate::model_curve_color::model_curve_id(session, name).map(Target::Model),
            Sel::Feature { id } => session.doc.feature(*id).and_then(|f| match &f.kind {
                FeatureKind::ModelCurve { .. } => Some(Target::Model(f.id)),
                FeatureKind::Sketch { sketch, .. } if sketch.view.curve => Some(Target::Whole(f.id)),
                _ => None,
            }),
            _ => crate::sketch_curve_appearance::ref_from_sel(sel, session).map(|r| Target::Curve { sketch: r.sketch, curve: r.curve }),
        };
        if let Some(target) = target
            && !out.contains(&target)
        {
            out.push(target);
        }
    }
    out
}

/// True when every item is a curve this section styles and there is at least one.
pub fn items_are_curves(items: &[Sel], session: &Session) -> bool {
    !items.is_empty() && targets(items, session).len() == items.len()
}

/// One curve's stored look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stored {
    color: Option<[u8; 3]>,
    line_style: Option<CurveLineStyle>,
    stroke: Option<CurveStrokeWeight>,
    marks: CurveMarks,
    spline: bool,
    standalone: bool,
}

/// The looks of `sk`'s curves: `only` one, or all of them (as `curve.set_color` takes a whole
/// sketch: no spline guides, no brush strokes).
fn sketch_looks(sk: &Sketch, only: Option<&str>, out: &mut Vec<Stored>) {
    let wanted = |id: &str| only.is_none_or(|o| o == id);
    for c in sk.curves.iter().filter(|c| c.spline_guide_owner().is_none() && wanted(&c.id)) {
        out.push(Stored {
            color: c.color,
            line_style: c.line_style,
            stroke: c.stroke(),
            marks: c.marks,
            spline: matches!(c.kind, CurveKind::Spline { .. }),
            standalone: false,
        });
    }
    for w in sk.wires.iter().filter(|w| w.ink_diameter.is_none() && wanted(&w.id)) {
        out.push(Stored {
            color: w.color,
            line_style: w.line_style,
            stroke: w.stroke_weight,
            marks: w.marks,
            spline: w.arc.is_none() && (w.fit.len() > 2 || w.control.is_some()),
            standalone: false,
        });
    }
}

fn looks(targets: &[Target], session: &Session) -> Vec<Stored> {
    let mut out = Vec::new();
    for t in targets {
        match t {
            Target::Model(id) => {
                if let Some(FeatureKind::ModelCurve { def, color, line_style, stroke_weight, marks }) = session.doc.feature(*id).map(|f| &f.kind) {
                    out.push(Stored {
                        color: *color,
                        line_style: *line_style,
                        stroke: *stroke_weight,
                        marks: *marks,
                        spline: matches!(def, ModelCurveDef::Spline { .. }),
                        standalone: true,
                    });
                }
            }
            Target::Curve { sketch, curve } => {
                if let Ok(sk) = session.doc.sketch(*sketch) {
                    sketch_looks(sk, Some(curve), &mut out);
                }
            }
            Target::Whole(sketch) => {
                if let Ok(sk) = session.doc.sketch(*sketch) {
                    sketch_looks(sk, None, &mut out);
                }
            }
        }
    }
    out
}

/// `base`, with the properties the user changed from `was` to `chosen` kept.
fn overlay(base: Props, was: Props, chosen: Props) -> Props {
    fn pick<T: PartialEq>(base: T, was: T, chosen: T) -> T {
        if chosen != was { chosen } else { base }
    }
    Props {
        color: pick(base.color, was.color, chosen.color),
        line_style: pick(base.line_style, was.line_style, chosen.line_style),
        stroke: pick(base.stroke, was.stroke, chosen.stroke),
        opacity: pick(base.opacity, was.opacity, chosen.opacity),
        ends: pick(base.ends, was.ends, chosen.ends),
        end_points: pick(base.end_points, was.end_points, chosen.end_points),
        fit_points: pick(base.fit_points, was.fit_points, chosen.fit_points),
        in_front: pick(base.in_front, was.in_front, chosen.in_front),
    }
}

/// One property across the picked curves: `None` when they differ (Mixed).
type Shared<T> = Option<T>;

/// Every property of the panel. An inner `None` (or `false`, or no ends) is the default: the
/// property is not set on the curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Props {
    pub color: Shared<Option<[u8; 3]>>,
    pub line_style: Shared<Option<CurveLineStyle>>,
    pub stroke: Shared<Option<CurveStrokeWeight>>,
    pub opacity: Shared<Option<f32>>,
    pub ends: Shared<CurveEnds>,
    pub end_points: Shared<bool>,
    pub fit_points: Shared<bool>,
    pub in_front: Shared<bool>,
}

impl Default for Props {
    fn default() -> Self {
        Self {
            color: Some(None),
            line_style: Some(None),
            stroke: Some(None),
            opacity: Some(None),
            ends: Some(CurveEnds::None),
            end_points: Some(false),
            fit_points: Some(false),
            in_front: Some(false),
        }
    }
}

fn shared<T: PartialEq + Copy>(looks: &[Stored], f: impl Fn(&Stored) -> T) -> Shared<T> {
    let first = f(looks.first()?);
    looks.iter().all(|l| f(l) == first).then_some(first)
}

impl Props {
    fn of(looks: &[Stored]) -> Self {
        if looks.is_empty() {
            return Self::default();
        }
        Self {
            color: shared(looks, |l| l.color),
            line_style: shared(looks, |l| l.line_style),
            stroke: shared(looks, |l| l.stroke),
            opacity: shared(looks, |l| l.marks.opacity),
            ends: shared(looks, |l| l.marks.ends),
            end_points: shared(looks, |l| l.marks.end_points),
            fit_points: shared(looks, |l| l.marks.fit_points),
            in_front: shared(looks, |l| l.marks.in_front),
        }
    }

    /// The names of the properties that differ between the picked curves, for the hint row.
    pub fn mixed(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        let rows: [(bool, &'static str); 8] = [
            (self.color.is_none(), "Colour"),
            (self.line_style.is_none(), "Line type"),
            (self.stroke.is_none(), "Weight"),
            (self.opacity.is_none(), "Opacity"),
            (self.ends.is_none(), "Ends"),
            (self.end_points.is_none(), "End points"),
            (self.fit_points.is_none(), "Fit or control points"),
            (self.in_front.is_none(), "Draw in front of bodies"),
        ];
        for (mixed, name) in rows {
            if mixed {
                out.push(name);
            }
        }
        out
    }
}

/// The curve section's state in the Appearance window.
#[derive(Clone, Debug, PartialEq)]
pub struct CurveLook {
    /// The picks the stored look was read from; a new pick reads it again.
    pub picked: Vec<Target>,
    /// The picked curves' look when they were read.
    pub opened: Props,
    /// The look the user set; a property equal to `opened` is left alone.
    pub now: Props,
    /// The colour row's colour when the look was read (or Default was chosen): an `Ap::color`
    /// that differs from it is a colour the user picked.
    pub shown_rgb: [u8; 3],
    /// The width a Custom weight starts at.
    pub custom_px: f32,
    /// Some picked curve is a spline, so fit or control points can show.
    pub any_spline: bool,
    /// Every picked curve is a standalone curve, which is always drawn in front of bodies.
    pub all_standalone: bool,
}

impl Default for CurveLook {
    fn default() -> Self {
        Self {
            picked: Vec::new(),
            opened: Props::default(),
            now: Props::default(),
            shown_rgb: [0, 0, 0],
            custom_px: 3.0,
            any_spline: false,
            all_standalone: false,
        }
    }
}

impl CurveLook {
    /// A section for `items`, and the colour its colour row starts at. `default_rgb` is the
    /// colour a curve without its own colour shows.
    pub fn new(items: &[Sel], session: &Session, default_rgb: [u8; 3]) -> (Self, [u8; 3]) {
        let mut look = Self { shown_rgb: default_rgb, ..Self::default() };
        let rgb = look.read(items, session, default_rgb, default_rgb).unwrap_or(default_rgb);
        (look, rgb)
    }

    /// Read the stored look again when the picks changed, keeping what the user already set
    /// (`rgb` is the colour row's colour). Returns the colour the colour row should show then.
    pub fn read(&mut self, items: &[Sel], session: &Session, default_rgb: [u8; 3], rgb: [u8; 3]) -> Option<[u8; 3]> {
        let picked = targets(items, session);
        if picked == self.picked {
            return None;
        }
        let chosen = self.effective(rgb);
        let was = self.opened;
        let looks = looks(&picked, session);
        self.opened = Props::of(&looks);
        self.now = overlay(self.opened, was, chosen);
        self.any_spline = looks.iter().any(|l| l.spline);
        self.all_standalone = !looks.is_empty() && looks.iter().all(|l| l.standalone);
        if let Some(Some(CurveStrokeWeight::Pixels(px))) = self.now.stroke {
            self.custom_px = px;
        }
        self.picked = picked;
        self.shown_rgb = match self.now.color {
            Some(Some(c)) => c,
            Some(None) => default_rgb,
            None => looks.iter().find_map(|l| l.color).unwrap_or(default_rgb),
        };
        Some(self.shown_rgb)
    }

    /// Choose Default for the colour: the row shows `default_rgb` and the curves lose their own.
    pub fn colour_default(&mut self, default_rgb: [u8; 3]) {
        self.now.color = Some(None);
        self.shown_rgb = default_rgb;
    }

    /// The look as set, with the colour row's colour `rgb` counted as chosen when it moved.
    pub fn effective(&self, rgb: [u8; 3]) -> Props {
        let mut now = self.now;
        if rgb != self.shown_rgb {
            now.color = Some(Some(rgb));
        }
        now
    }

    /// The parameters for what the user changed: `None` when nothing changed or nothing is picked.
    pub fn changes(&self, rgb: [u8; 3]) -> Option<Map<String, Value>> {
        let now = self.effective(rgb);
        let was = self.opened;
        let mut p = Map::new();
        let mut put = |key: &str, changed: bool, value: Value| {
            if changed {
                p.insert(key.into(), value);
            }
        };
        let value = |v: Result<Value, serde_json::Error>| v.unwrap_or(Value::Null);
        if let Some(c) = now.color {
            put("color", now.color != was.color, c.map_or(Value::Null, |c| json!(c)));
        }
        if let Some(s) = now.line_style {
            put("line_style", now.line_style != was.line_style, s.map_or(Value::Null, |s| value(serde_json::to_value(s))));
        }
        if let Some(w) = now.stroke {
            put("stroke_weight", now.stroke != was.stroke, w.map_or(Value::Null, |w| value(serde_json::to_value(w))));
        }
        if let Some(o) = now.opacity {
            put("opacity", now.opacity != was.opacity, o.map_or(Value::Null, |o| json!(o)));
        }
        if let Some(e) = now.ends {
            put("ends", now.ends != was.ends, if e.is_none() { Value::Null } else { value(serde_json::to_value(e)) });
        }
        for (key, on, before) in
            [("end_points", now.end_points, was.end_points), ("fit_points", now.fit_points, was.fit_points), ("in_front", now.in_front, was.in_front)]
        {
            if let Some(on) = on {
                put(key, Some(on) != before, if on { json!(true) } else { Value::Null });
            }
        }
        (!p.is_empty()).then_some(p)
    }
}

/// Where `targets` go in `curve.set_color`'s parameters.
fn add_targets(p: &mut Map<String, Value>, targets: &[Target]) {
    let features: Vec<u64> = targets.iter().filter_map(|t| if let Target::Model(id) = t { Some(*id) } else { None }).collect();
    let curves: Vec<Value> = targets
        .iter()
        .filter_map(|t| if let Target::Curve { sketch, curve } = t { Some(json!({"sketch": sketch, "curve": curve})) } else { None })
        .collect();
    let sketches: Vec<u64> = targets.iter().filter_map(|t| if let Target::Whole(id) = t { Some(*id) } else { None }).collect();
    if !features.is_empty() {
        p.insert("features".into(), json!(features));
    }
    if !curves.is_empty() {
        p.insert("curves".into(), json!(curves));
    }
    if !sketches.is_empty() {
        p.insert("sketches".into(), json!(sketches));
    }
}

/// The one `curve.set_color` call for what the user changed on the picked curves.
pub fn params(look: &CurveLook, items: &[Sel], session: &Session, rgb: [u8; 3]) -> Option<Value> {
    let targets = targets(items, session);
    if targets.is_empty() {
        return None;
    }
    let mut p = look.changes(rgb)?;
    add_targets(&mut p, &targets);
    Some(Value::Object(p))
}

/// Every property of the picked curves back to its default, in one step.
pub fn clear_params(items: &[Sel], session: &Session) -> Option<Value> {
    let targets = targets(items, session);
    if targets.is_empty() {
        return None;
    }
    let mut p = Map::new();
    for key in ["color", "line_style", "stroke_weight", "opacity", "ends", "end_points", "fit_points", "in_front"] {
        p.insert(key.into(), Value::Null);
    }
    add_targets(&mut p, &targets);
    Some(Value::Object(p))
}

/// The line types in the order the Line type row lists them after Default.
pub const LINE_STYLES: [CurveLineStyle; 6] =
    [CurveLineStyle::Solid, CurveLineStyle::Dashed, CurveLineStyle::Dotted, CurveLineStyle::Center, CurveLineStyle::Phantom, CurveLineStyle::Hidden];
pub const LINE_STYLE_LABELS: [&str; 8] = ["Default", "Solid", "Dashed", "Dotted", "Center", "Phantom", "Hidden", "Mixed"];
pub const WEIGHT_LABELS: [&str; 6] = ["Default", "Thin", "Normal", "Thick", "Custom (px)", "Mixed"];
pub const ENDS: [CurveEnds; 4] = [CurveEnds::None, CurveEnds::Dot, CurveEnds::Arrow, CurveEnds::Both];
pub const ENDS_LABELS: [&str; 5] = ["None", "Dot", "Arrow", "Both", "Mixed"];
pub const COLOUR_LABELS: [&str; 3] = ["Default", "Custom color", "Mixed"];

/// The row index of a line type (Mixed last).
pub fn line_style_ix(v: Shared<Option<CurveLineStyle>>) -> usize {
    match v {
        Some(None) => 0,
        Some(Some(s)) => LINE_STYLES.iter().position(|x| *x == s).map_or(0, |i| i + 1),
        None => LINE_STYLE_LABELS.len() - 1,
    }
}

pub fn weight_ix(v: Shared<Option<CurveStrokeWeight>>) -> usize {
    match v {
        Some(None) => 0,
        Some(Some(CurveStrokeWeight::Thin)) => 1,
        Some(Some(CurveStrokeWeight::Normal)) => 2,
        Some(Some(CurveStrokeWeight::Thick)) => 3,
        Some(Some(CurveStrokeWeight::Pixels(_))) => 4,
        None => WEIGHT_LABELS.len() - 1,
    }
}

pub fn ends_ix(v: Shared<CurveEnds>) -> usize {
    v.and_then(|e| ENDS.iter().position(|x| *x == e)).unwrap_or(ENDS_LABELS.len() - 1)
}

/// The sample strip's dash pattern for a line type, in multiples of the line width.
pub fn dashes(style: Option<CurveLineStyle>) -> &'static [f32] {
    match style.unwrap_or_default() {
        CurveLineStyle::Solid => &[],
        CurveLineStyle::Dashed => &[6.0, 3.0],
        CurveLineStyle::Dotted => &[1.0, 2.5],
        CurveLineStyle::Center => &[10.0, 3.0, 2.0, 3.0],
        CurveLineStyle::Phantom => &[10.0, 3.0, 2.0, 3.0, 2.0, 3.0],
        CurveLineStyle::Hidden => &[3.5, 2.5],
    }
}

/// The sample strip's width in points for a weight.
pub fn sample_width(weight: Option<CurveStrokeWeight>) -> f32 {
    weight.unwrap_or_default().model_pixels(false)
}
