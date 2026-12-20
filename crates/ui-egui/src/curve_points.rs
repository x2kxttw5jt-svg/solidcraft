//! The points of the standalone curve windows (3D Line, 3D Arc, 3D Spline, 3D Helix): one
//! section per point, and the tags the view shows beside each set point and beside the point
//! under the pointer.
//!
//! A section names the point and its state (picking, or set with a one-line summary), and holds
//! its Type (Predicted, Any snap, one kind of point, or Typed coordinates), its Reference (what
//! kind of point it is and the objects it lies on), how far along a curve it is, the coordinate
//! system its X, Y and Z are read in, X, Y and Z themselves (only once the point is set), and
//! whether it follows its reference. Typing X, Y and Z makes the point a typed one.
//!
//! Predicted, the default, guesses the kind from what is picked: a snap point under the pointer
//! is that kind; a circle or arc clicked away from its snap points is its centre; another curve
//! is the point on it; a face the point on it; and a second object added to a point on a curve
//! or face makes it where the two meet. The window and the tags say which kind it guessed.
//!
//! All of this is the window's own state: the command still gets one reference per point
//! (`dialogs::construct_ref`), so nothing new is saved.
//!
//! The Coordinate System window's Origin is such a point too: the same section, picks, tags and
//! snap grid, and its reference goes to the command as the origin ([`origin_reference`]).

use egui::Pos2;
use serde_json::{Map, Value, json};
use solidcraft_engine::Sel;
use solidcraft_engine::doc::construct::{ConstructGeom, GeoRef, SnapAt};
use solidcraft_engine::geom::prelude::*;
use solidcraft_kernel::api::record::Vec3;
use solidcraft_theme::Tokens;
use solidcraft_ui_text::{tr, tr_by_id};

use crate::SolveApp;
use crate::dialogs::tool_body::{ToolBody, render};
use crate::dialogs::{Dialog, Kind};
use crate::tool_form::{Accessory, Control, Field};
use crate::viewport::{Hit, Proj};
use solidcraft_ui_intent::form::PointTableRow;

/// Each type a point can be, in the Type list's order: its key (the snap filter's for a kind
/// of point), its icon (the snap grid's) and its label.
pub(crate) const TYPES: &[(&str, &str, &str)] = &[
    ("predicted", "snap", "ui.curve_point_type_predicted"),
    ("any", "snap_toggle", "ui.curve_point_type_any"),
    ("end", "snap_end", "ui.curve_point_kind_end"),
    ("middle", "snap_middle", "ui.curve_point_kind_middle"),
    ("centre", "snap_centre", "ui.curve_point_kind_centre"),
    ("quadrant", "snap_quadrant", "ui.curve_point_kind_quadrant"),
    ("intersection", "snap_intersection", "ui.curve_point_kind_intersection"),
    ("control", "snap_control", "ui.curve_point_kind_control"),
    ("point", "snap_existing", "ui.curve_point_kind_point"),
    ("on_curve", "snap_on_curve", "ui.curve_point_kind_on_curve"),
    ("on_face", "snap_on_face", "ui.curve_point_kind_on_face"),
    ("typed", "edit", "ui.curve_point_kind_typed"),
];
const PREDICTED: usize = 0;
const TYPED: usize = 11;

fn type_key(mode: usize) -> &'static str {
    TYPES.get(mode).map_or("predicted", |(key, ..)| key)
}

/// The icon of a kind of point (a [`TYPES`] key).
pub(crate) fn icon(kind: &str) -> &'static str {
    TYPES.iter().find(|(key, ..)| *key == kind).map_or("snap", |(_, icon, _)| icon)
}

/// The word for a kind of point (a [`TYPES`] key).
pub(crate) fn word(kind: &str) -> &'static str {
    TYPES.iter().find(|(key, ..)| *key == kind).map_or("", |(_, _, label)| tr_by_id(label))
}

/// What a set point is: its kind (a [`TYPES`] key), the objects it lies on, where it is now and,
/// on a curve, how far along it (0…1).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shown {
    pub kind: &'static str,
    pub objects: Vec<String>,
    pub at: Option<Vec3>,
    pub along: Option<Along>,
}

/// Where an On curve point is along its curve, as saved and as it is now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Along {
    /// The saved fraction (0…1), from the end it is measured from.
    pub t: f64,
    /// The saved arc length (mm), when it is measured by length.
    pub length: Option<f64>,
    pub from_end: bool,
    /// The curve's exact length now.
    pub total: Option<f64>,
    /// The end it is measured from, where it is now.
    pub zero: Option<Vec3>,
}

/// One point of the window.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Slot {
    /// The pick the point was made from: a new pick makes it again.
    from: Option<Sel>,
    /// What the command gets for this point; `None` while it is not set.
    reference: Option<Value>,
    /// The chosen type, as an index into [`TYPES`].
    pub(crate) mode: usize,
    /// Saved where it is now rather than following its reference.
    pub(crate) frozen: bool,
    /// Waiting for a second object, where the point meets it (Add a Reference).
    pub(crate) adding: bool,
    /// Intersection asked for object by object: the first one and where it was clicked.
    first: Option<(Value, Vec3)>,
    shown: Option<Shown>,
    shown_for: Option<(u64, Value)>,
    /// The coordinate system X, Y and Z are read in, by name; the design's own when `None`.
    frame: Option<String>,
    /// X, Y and Z as shown, and as they were last written from the point (a difference is typing).
    xyz: [String; 3],
    written: [String; 3],
    /// How far along its curve an On curve point is, as shown, and as last written.
    along: String,
    along_written: String,
    /// Why the Along value typed last was changed or not taken.
    along_note: Option<String>,
}

impl Default for Slot {
    fn default() -> Self {
        Slot {
            from: None,
            reference: None,
            mode: PREDICTED,
            frozen: false,
            adding: false,
            first: None,
            shown: None,
            shown_for: None,
            frame: None,
            xyz: Default::default(),
            written: Default::default(),
            along: String::new(),
            along_written: String::new(),
            along_note: None,
        }
    }
}

/// The window's points. UI state only: never saved or sent.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Points {
    slots: Vec<Slot>,
    /// The saved references of an edited curve were read.
    seeded: bool,
    /// 3D Spline: the through-point picked again by the next pick, rather than a new one.
    repick: Option<usize>,
    /// The point whose section was last opened for it.
    revealed: Option<usize>,
    /// 3D Spline: the point whose section shows under the table (the one being picked if none).
    table_open: Option<usize>,
}

impl Points {
    /// Point `k`.
    #[cfg(test)]
    pub(crate) fn slot_mut(&mut self, k: usize) -> Option<&mut Slot> {
        self.slots.get_mut(k)
    }
}

/// The command of the Coordinate System window, whose Origin is a point of this window's kind.
const CSYS: &str = "construct.coordinate_system";

/// The command and parameter keys of a window with points: a curve window's, or the Coordinate
/// System window of a method that has an Origin.
fn curve(d: &Dialog) -> Option<(&'static str, &[&'static str])> {
    let Kind::Construct { command, keys, .. } = &d.kind else { return None };
    let has_points = crate::model_curve_pick::is_curve_command(command) || (*command == CSYS && keys.contains(&"origin"));
    has_points.then_some((*command, keys.as_slice()))
}

/// Whether input `k` of the window is a point with a section: every input of a curve window, and
/// the Origin of a coordinate system.
fn is_point(d: &Dialog, k: usize) -> bool {
    match curve(d) {
        Some((CSYS, keys)) => keys.get(k) == Some(&"origin"),
        Some(_) => true,
        None => false,
    }
}

fn is_spline(d: &Dialog) -> bool {
    curve(d).is_some_and(|(command, _)| command == "curve.spline")
}

/// How many points the window has: 3D Spline's through-points and the next one.
fn count(d: &Dialog) -> usize {
    match curve(d) {
        Some(("curve.spline", _)) => d.inputs.first().map_or(0, |i| i.items.len()) + 1,
        Some(("curve.helix", _)) => 1,
        Some((_, keys)) => keys.len().min(d.inputs.len()),
        None => 0,
    }
}

/// The pick point `k` was made from.
fn pick_of(d: &Dialog, k: usize) -> Option<&Sel> {
    if is_spline(d) { d.inputs.first()?.items.get(k) } else { d.inputs.get(k)?.items.first() }
}

/// The point being picked now.
pub(crate) fn active(d: &Dialog) -> Option<usize> {
    curve(d)?;
    if is_spline(d) {
        return Some(d.curve_points.repick.unwrap_or_else(|| d.inputs.first().map_or(0, |i| i.items.len())));
    }
    (d.active < count(d) && is_point(d, d.active)).then_some(d.active)
}

fn active_slot(d: &Dialog) -> Option<&Slot> {
    d.curve_points.slots.get(active(d)?)
}

/// The type of the point being picked (a [`TYPES`] key).
pub(crate) fn active_mode(d: &Dialog) -> &'static str {
    active_slot(d).map_or("predicted", |s| type_key(s.mode))
}

/// The only kind of point the point being picked takes, while one is chosen: snapping takes no
/// other (the snap filter's grid does not apply). An object added to a point takes a crossing.
pub(crate) fn only_kind(d: &Dialog) -> Option<&'static str> {
    let slot = active_slot(d)?;
    if slot.adding || slot.first.is_some() {
        return Some("intersection");
    }
    (slot.mode > 1).then(|| type_key(slot.mode))
}

/// The object a crossing for the point being picked starts from: the first object of an
/// Intersection asked for object by object, or, for Add a Reference, the curve or face the
/// point lies on now.
pub(crate) fn first_object(app: &SolveApp, d: &Dialog) -> Option<Value> {
    let slot = active_slot(d)?;
    if let Some((first, _)) = &slot.first {
        return Some(first.clone());
    }
    if !slot.adding {
        return None;
    }
    let g = geo_of(app, slot.reference.as_ref()?)?;
    let of = match g {
        GeoRef::Snap { of, .. } | GeoRef::OnCurve { of, .. } => *of,
        _ => return None,
    };
    matches!(of, GeoRef::Edge { .. } | GeoRef::Face { .. } | GeoRef::ModelCurve { .. } | GeoRef::SketchCurve { .. })
        .then(|| serde_json::to_value(of).ok())
        .flatten()
}

/// Intersection asked for object by object: keep the first object picked.
pub(crate) fn set_first(d: &mut Dialog, object: Value, near: Vec3) {
    let Some(k) = active(d) else { return };
    if let Some(slot) = d.curve_points.slots.get_mut(k) {
        slot.first = Some((object, near));
    }
}

/// 3D Spline: a pick for a through-point picked again replaces it. Whether it took the pick.
pub(crate) fn take_pick(d: &mut Dialog, sel: &Sel) -> bool {
    if !is_spline(d) {
        return false;
    }
    // The table shows the newest point again.
    d.curve_points.table_open = None;
    let Some(j) = d.curve_points.repick else { return false };
    let Some(item) = d.inputs.first_mut().and_then(|i| i.items.get_mut(j)) else {
        d.curve_points.repick = None;
        return false;
    };
    *item = sel.clone();
    d.curve_points.repick = None;
    d.awaiting_pick = false;
    d.pick_refused = None;
    true
}

/// A reference from its JSON form: a saved one as it is, a short one as the command reads it.
fn geo_of(app: &SolveApp, v: &Value) -> Option<GeoRef> {
    serde_json::from_value::<GeoRef>(v.clone()).ok().or_else(|| solidcraft_engine::cmd::point_reference(&app.session, v).ok())
}

/// Where a point reference is in the model now.
pub(crate) fn resolve(app: &SolveApp, v: &Value) -> Option<Vec3> {
    let g = geo_of(app, v)?;
    let st = app.session.world_state().ok()?;
    solidcraft_engine::doc::construct::point_now(&app.session.doc, &st, &g).ok().filter(|p| p.is_finite()).or(match &g {
        GeoRef::Snap { at, .. } | GeoRef::Crossing { at, .. } => Some(*at),
        _ => None,
    })
}

/// The name of the object a reference lies on, as the window and the tags show it.
fn object_name(app: &SolveApp, st: &solidcraft_engine::doc::ModelState, g: &GeoRef) -> String {
    let doc = &app.session.doc;
    let sketch = |id: u64| doc.feature(id).map_or_else(|| id.to_string(), |f| f.name.to_string());
    match g {
        GeoRef::ModelCurve { feature } => doc.feature(*feature).map(|f| f.name.to_string()).unwrap_or_default(),
        GeoRef::Face { .. } => solidcraft_engine::doc::construct::picked_on(st, g)
            .map(|(body, i)| tr!("ui.curve_point_face", body = &body, number = &i.to_string()))
            .unwrap_or_default(),
        GeoRef::Edge { .. } => solidcraft_engine::doc::construct::picked_on(st, g)
            .map(|(body, i)| tr!("ui.curve_point_edge", body = &body, number = &i.to_string()))
            .unwrap_or_default(),
        GeoRef::Vertex { .. } => solidcraft_engine::doc::construct::picked_on(st, g).map(|(body, _)| body).unwrap_or_default(),
        GeoRef::SketchPoint { sketch: s, point: p } | GeoRef::SketchCurve { sketch: s, curve: p } => format!("{} {p}", sketch(*s)),
        GeoRef::ConstructPoint { feature } | GeoRef::Axis { feature } => {
            doc.feature(feature.0).map(|f| f.name.clone()).unwrap_or_else(|| feature.0.to_string())
        }
        GeoRef::World { axis } => axis.clone(),
        // A coordinate system's own item names the coordinate system ("Side O"), so two origins
        // in one design read apart; a placement's origin stays "Origin".
        GeoRef::Datum { datum } => match datum.source {
            solidcraft_engine::doc::construct::DatumSource::Frame(id) => {
                format!("{} {}", doc.feature(id).map_or_else(|| id.to_string(), |f| f.name.to_string()), datum.item.name())
            }
            solidcraft_engine::doc::construct::DatumSource::Origin => tr("ui.curve_point_origin").to_string(),
        },
        GeoRef::Origin => tr("ui.curve_point_origin").to_string(),
        GeoRef::Snap { of, .. } | GeoRef::OnCurve { of, .. } => object_name(app, st, of),
        _ => String::new(),
    }
}

/// What a point reference is: its kind, the objects it lies on and where it is now.
pub(crate) fn describe(app: &SolveApp, v: &Value) -> Option<Shown> {
    let g = geo_of(app, v)?;
    let st = app.session.world_state().ok()?;
    let name = |g: &GeoRef| object_name(app, &st, g);
    let (kind, objects, along) = match &g {
        GeoRef::Point { .. } => ("typed", Vec::new(), None),
        GeoRef::Vertex { .. } => ("end", vec![name(&g)], None),
        GeoRef::Snap { of, kind, .. } => {
            let kind = match kind {
                SnapAt::End => "end",
                SnapAt::Middle => "middle",
                SnapAt::Centre => "centre",
                SnapAt::Quadrant => "quadrant",
                SnapAt::OnFace => "on_face",
                SnapAt::Control => "control",
            };
            (kind, vec![name(of)], None)
        }
        GeoRef::OnCurve { of, t, length, from_end } => {
            let doc = &app.session.doc;
            let zero = GeoRef::OnCurve { of: of.clone(), t: if *from_end { 1.0 } else { 0.0 }, length: None, from_end: false };
            let along = Along {
                t: *t,
                length: *length,
                from_end: *from_end,
                total: solidcraft_engine::doc::construct::curve_length_now(doc, &st, of).ok().filter(|l| l.is_finite()),
                zero: solidcraft_engine::doc::construct::point_now(doc, &st, &zero).ok().filter(|p| p.is_finite()),
            };
            ("on_curve", vec![name(of)], Some(along))
        }
        GeoRef::Crossing { a, b, .. } => ("intersection", vec![name(a), name(b)], None),
        _ => ("point", vec![name(&g)], None),
    };
    let at = solidcraft_engine::doc::construct::point_now(&app.session.doc, &st, &g).ok().filter(|p| p.is_finite()).or(match &g {
        GeoRef::Snap { at, .. } | GeoRef::Crossing { at, .. } => Some(*at),
        _ => None,
    });
    Some(Shown { kind, objects: objects.into_iter().filter(|o| !o.is_empty()).collect(), at, along })
}

/// The one-line summary of a set point: its kind and its objects.
fn summary(shown: &Shown) -> String {
    let kind = word(shown.kind).to_string();
    if shown.objects.is_empty() { kind } else { format!("{kind} · {}", shown.objects.join(" × ")) }
}

/// A point's name: its pick's label (Start, End…), or its number in a spline.
fn point_name(d: &Dialog, k: usize) -> String {
    if is_spline(d) {
        return tr!("ui.curve_point_number", number = &(k + 1).to_string());
    }
    d.inputs.get(k).map(|i| solidcraft_ui_text::tr_label(i.label).to_string()).unwrap_or_default()
}

/// The saved references of an edited curve, once: each point keeps its reference as saved, and
/// one whose pick can't be shown is shown where it is.
fn seed(app: &SolveApp, d: &mut Dialog) {
    d.curve_points.seeded = true;
    let Some(keys) = curve(d).map(|(_, keys)| keys.to_vec()) else { return };
    if d.editing.is_none() {
        return;
    }
    let s = &app.session;
    let made = |v: &Value| -> Option<(Value, Sel)> {
        let g = serde_json::from_value::<GeoRef>(v.clone()).ok()?;
        let pick = crate::dialogs::saved_pick(s, &g)
            .filter(|p| matches!(p, Sel::Vertex { .. } | Sel::SketchPoint { .. } | Sel::ConstructionPoint { .. }))
            .or_else(|| resolve(app, v).map(|point| Sel::Vertex { body: String::new(), point }))?;
        Some((v.clone(), pick))
    };
    if is_spline(d) {
        let Some(saved) = d.extra.get("points").and_then(Value::as_array).filter(|a| a.iter().all(Value::is_object)) else { return };
        let made: Vec<(Value, Sel)> = saved.iter().filter_map(made).collect();
        if let Some(input) = d.inputs.first_mut() {
            input.items = made.iter().map(|(_, p)| p.clone()).collect();
        }
        d.curve_points.slots = made.into_iter().map(|(v, p)| Slot { from: Some(p), reference: Some(v), ..Slot::default() }).collect();
        d.curve_points.slots.push(Slot::default());
        return;
    }
    let n = count(d);
    d.curve_points.slots.resize_with(n, Slot::default);
    for (k, key) in keys.iter().enumerate().take(n) {
        if !is_point(d, k) {
            continue;
        }
        let Some((v, pick)) = d.extra.get(*key).filter(|v| v.is_object()).and_then(made) else { continue };
        if let Some(input) = d.inputs.get_mut(k) {
            input.items = vec![pick.clone()];
        }
        if let Some(slot) = d.curve_points.slots.get_mut(k) {
            *slot = Slot { from: Some(pick), reference: Some(v), ..Slot::default() };
        }
    }
}

/// Bring the points up to the picks: a new pick makes its point's reference, a removed one
/// clears it; and what each point is, as the model is now.
pub(crate) fn sync(app: &SolveApp, d: &mut Dialog) {
    if curve(d).is_none() {
        return;
    }
    if !d.curve_points.seeded {
        seed(app, d);
    }
    let n = count(d);
    if is_spline(d) {
        let items = d.inputs.first().map(|i| i.items.clone()).unwrap_or_default();
        let mut old = std::mem::take(&mut d.curve_points.slots);
        let next = old.iter().position(|s| s.from.is_none() && s.reference.is_none()).map(|i| old.remove(i));
        let mut slots: Vec<Slot> =
            items.iter().map(|item| old.iter().position(|s| s.from.as_ref() == Some(item)).map(|i| old.remove(i)).unwrap_or_default()).collect();
        slots.push(next.unwrap_or_default());
        d.curve_points.slots = slots;
        if d.curve_points.repick.is_some_and(|j| j >= items.len()) {
            d.curve_points.repick = None;
        }
    } else {
        d.curve_points.slots.resize_with(n, Slot::default);
    }
    let revision = app.session.revision;
    let points: Vec<usize> = (0..n).filter(|&k| is_point(d, k)).collect();
    for &k in &points {
        let pick = pick_of(d, k).cloned();
        let Some(slot) = d.curve_points.slots.get_mut(k) else { continue };
        if slot.from != pick {
            slot.reference = pick.as_ref().and_then(|p| crate::dialogs::construct_ref(app, p).ok());
            slot.from = pick;
            slot.first = None;
            slot.adding = false;
        }
        match &slot.reference {
            Some(v) => {
                if slot.shown_for.as_ref().is_none_or(|(r, w)| *r != revision || w != v) {
                    slot.shown = describe(app, v);
                    slot.shown_for = Some((revision, v.clone()));
                }
            }
            None => {
                slot.shown = None;
                slot.shown_for = None;
            }
        }
    }
    // A point that moved along its reference (a new Along, the other end) is marked where it
    // is now, not where it was clicked.
    let spline = is_spline(d);
    for &k in &points {
        let Some(at) = d.curve_points.slots.get(k).and_then(|s| s.shown.as_ref()).and_then(|s| s.at) else { continue };
        let item = if spline { d.inputs.first_mut().and_then(|i| i.items.get_mut(k)) } else { d.inputs.get_mut(k).and_then(|i| i.items.first_mut()) };
        if let Some(Sel::Vertex { body, point }) = item
            && body.is_empty()
            && *point != at
        {
            *point = at;
            if let Some(slot) = d.curve_points.slots.get_mut(k) {
                slot.from = Some(Sel::Vertex { body: String::new(), point: at });
            }
        }
    }
}

/// The command's reference for point `k`: the point's own, else the pick's; a point that does
/// not follow its reference is where it is now.
fn reference_now(app: &SolveApp, d: &Dialog, k: usize, key: &str) -> Result<Value, String> {
    let slot = d.curve_points.slots.get(k);
    let pick = pick_of(d, k);
    let made = match (slot, pick) {
        (Some(Slot { from: Some(from), reference: Some(r), .. }), Some(pick)) if from == pick => r.clone(),
        // A curve being edited, before its window showed: as saved.
        (_, _) if !d.curve_points.seeded && d.editing.is_some() => {
            let saved = if is_spline(d) { d.extra.get(key).and_then(Value::as_array).and_then(|a| a.get(k)) } else { d.extra.get(key) };
            match (saved.filter(|v| v.is_object()), pick) {
                (Some(v), _) => v.clone(),
                (None, Some(pick)) => crate::dialogs::construct_ref(app, pick)?,
                (None, None) => return Err(format!("pick the {}", label(d, k))),
            }
        }
        (_, Some(pick)) => crate::dialogs::construct_ref(app, pick)?,
        (_, None) => return Err(format!("pick the {}", label(d, k))),
    };
    if slot.is_some_and(|s| s.frozen) && made.get("point").is_none() {
        return resolve(app, &made).map(|p| json!({"point": [p.x, p.y, p.z]})).ok_or_else(|| "the point can't be found in the model".to_string());
    }
    Ok(made)
}

fn label(d: &Dialog, k: usize) -> String {
    d.inputs.get(k).map_or_else(String::new, |i| i.label.to_lowercase())
}

/// The reference for a coordinate system's Origin, as the command takes it. An error says what is
/// still to pick.
pub(crate) fn origin_reference(app: &SolveApp, d: &Dialog) -> Result<Value, String> {
    let k = curve(d).and_then(|(_, keys)| keys.iter().position(|k| *k == "origin")).ok_or_else(|| "this method has no origin".to_string())?;
    reference_now(app, d, k, "origin")
}

/// Where a coordinate system's Origin is now, once it is set.
pub(crate) fn origin_now(d: &Dialog) -> Option<Vec3> {
    let k = curve(d).and_then(|(_, keys)| keys.iter().position(|k| *k == "origin"))?;
    d.curve_points.slots.get(k)?.shown.as_ref()?.at
}

/// The window's points into the command's parameters.
pub(crate) fn params(app: &SolveApp, d: &Dialog, p: &mut Map<String, Value>) -> Result<(), String> {
    let Some((command, keys)) = curve(d) else { return Ok(()) };
    if command == "curve.spline" {
        let n = d.inputs.first().map_or(0, |i| i.items.len());
        if n < 2 {
            return Err("pick two or more points".into());
        }
        let refs = (0..n).map(|k| reference_now(app, d, k, "points")).collect::<Result<Vec<_>, _>>()?;
        p.insert("points".into(), Value::Array(refs));
        return Ok(());
    }
    for (k, key) in keys.iter().enumerate().take(count(d)) {
        p.insert((*key).to_string(), reference_now(app, d, k, key)?);
    }
    Ok(())
}

/// The keys [`params`] fills.
pub(crate) fn point_keys(command: &str) -> &'static [&'static str] {
    match command {
        "curve.line" => &["start", "end"],
        "curve.arc" => &["start", "through", "end"],
        "curve.spline" => &["points"],
        "curve.helix" => &["base"],
        _ => &[],
    }
}

/// The design's coordinate systems: name, origin and unit X, Y, Z.
fn frames(app: &SolveApp) -> Vec<(String, Vec3, [Vec3; 3])> {
    let Ok(st) = app.session.world_state() else { return Vec::new() };
    st.construct
        .iter()
        .filter_map(|c| match &c.geom {
            ConstructGeom::Frame { origin, x, y } => {
                let x = x.normalized()?;
                let z = x.cross(*y).normalized()?;
                let y = z.cross(x);
                Some((c.name.to_string(), *origin, [x, y, z]))
            }
            _ => None,
        })
        .collect()
}

fn to_frame(frame: Option<&(String, Vec3, [Vec3; 3])>, p: Vec3) -> Vec3 {
    match frame {
        Some((_, o, [x, y, z])) => {
            let d = p - *o;
            Vec3::new(d.dot(*x), d.dot(*y), d.dot(*z))
        }
        None => p,
    }
}

fn from_frame(frame: Option<&(String, Vec3, [Vec3; 3])>, p: Vec3) -> Vec3 {
    match frame {
        Some((_, o, [x, y, z])) => *o + *x * p.x + *y * p.y + *z * p.z,
        None => p,
    }
}

/// Make point `k` the typed point `p`, dropping its reference.
pub(crate) fn set_typed(d: &mut Dialog, k: usize, p: Vec3) {
    let sel = Sel::Vertex { body: String::new(), point: p };
    let spline = is_spline(d);
    if let Some(slot) = d.curve_points.slots.get_mut(k) {
        slot.reference = Some(json!({"point": [p.x, p.y, p.z]}));
        slot.from = Some(sel.clone());
        slot.mode = TYPED;
        slot.first = None;
        slot.adding = false;
        slot.shown_for = None;
    }
    if spline {
        if let Some(input) = d.inputs.first_mut() {
            match input.items.get_mut(k) {
                Some(item) => *item = sel,
                None => input.items.push(sel),
            }
        }
        d.curve_points.repick = None;
    } else {
        if let Some(input) = d.inputs.get_mut(k) {
            input.items = vec![sel];
        }
        if d.active == k
            && let Some(next) = (0..count(d)).find(|&i| d.inputs.get(i).is_some_and(|inp| inp.items.is_empty()))
        {
            d.active = next;
        }
    }
    d.awaiting_pick = false;
    d.pick_refused = None;
    d.error = None;
}

/// Make point `k` the one the next pick goes to.
fn pick_again(d: &mut Dialog, k: usize) {
    if is_spline(d) {
        let n = d.inputs.first().map_or(0, |i| i.items.len());
        d.curve_points.repick = (k < n).then_some(k);
        d.active = 0;
    } else {
        d.active = k;
    }
    d.awaiting_pick = true;
    d.pick_refused = None;
}

fn clear(d: &mut Dialog, k: usize) {
    if is_spline(d) {
        if let Some(input) = d.inputs.first_mut()
            && k < input.items.len()
        {
            input.items.remove(k);
        }
        d.curve_points.repick = None;
        d.active = 0;
        d.awaiting_pick = true;
    } else {
        crate::dialogs::clear_input(d, k);
    }
    if let Some(slot) = d.curve_points.slots.get_mut(k) {
        slot.first = None;
        slot.adding = false;
    }
}

/// A number as X, Y and Z show it: in the design's unit, to a millionth.
/// A length as the app shows lengths (the design's unit, the preferred decimals), without
/// its unit; never "-0".
fn number(app: &SolveApp, v: f64) -> String {
    let text = crate::prefs::show_mm_bare(app, v);
    match text.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| !c.is_ascii_digit() || c == '0') => rest.to_string(),
        _ => text,
    }
}

fn unit(app: &SolveApp) -> &'static str {
    crate::prefs::unit_scale(&app.session.doc.units).1
}

/// A coordinate for its field: [`number`] and the unit.
fn coord(app: &SolveApp, v: f64) -> String {
    format!("{} {}", number(app, v), unit(app))
}

/// A typed value, or `None` for an empty field or one that doesn't read as a length.
fn typed(app: &SolveApp, text: &str) -> Option<f64> {
    if text.trim().is_empty() {
        return None;
    }
    crate::model_curve_pick::eval_coord(&app.session.doc, &Value::String(text.to_string())).filter(|v| v.is_finite())
}

/// The point sections, one per point; then, for 3D Spline, the next point to pick.
pub(crate) fn rows(app: &SolveApp, d: &mut Dialog, host: &mut impl ToolBody) -> bool {
    sync(app, d);
    let n = count(d);
    let frames = frames(app);
    let frame_names: Vec<String> = std::iter::once(tr("ui.curve_point_absolute").to_string()).chain(frames.iter().map(|f| f.0.clone())).collect();
    let frame_options: Vec<&str> = frame_names.iter().map(String::as_str).collect();
    let along_options = [tr("ui.curve_point_along_percentage"), tr("ui.curve_point_along_length")];
    let type_options: Vec<(&str, &str)> = TYPES.iter().map(|(_, icon, label)| (tr_by_id(label), *icon)).collect();
    let now = active(d);
    let reveal = now.filter(|k| d.curve_points.revealed != Some(*k));
    d.curve_points.revealed = now;
    let mut enter = false;
    // 3D Spline: a table of its points, and under it the section of the one clicked.
    let only = if is_spline(d) {
        let (open, table_enter) = spline_table(app, d, host, n, now);
        enter |= table_enter;
        open
    } else {
        None
    };
    let now = if is_spline(d) { active(d) } else { now };
    let points: Vec<usize> = (0..n).filter(|&k| is_point(d, k)).collect();
    let first_point = points.first().copied();
    for k in points {
        if only.is_some_and(|o| o != k) {
            continue;
        }
        let name = point_name(d, k);
        let Some(slot) = d.curve_points.slots.get(k).cloned() else { continue };
        let picking = now == Some(k) && (slot.reference.is_none() || d.awaiting_pick || slot.adding || slot.first.is_some());
        let set = slot.reference.is_some();
        let shown = slot.shown.clone();
        let frame = slot.frame.as_ref().and_then(|f| frames.iter().find(|(n, ..)| n == f));
        // The heading stays short: what the point is goes on its Reference row.
        let second = slot.first.is_some() || slot.adding;
        let status = if set && !(picking && second) {
            tr!("ui.curve_point_set", point = &name)
        } else if picking {
            tr!("ui.curve_point_picking", point = &name)
        } else {
            tr!("ui.curve_point_unset", point = &name)
        };
        // X, Y and Z: written from the point unless they are being typed in.
        let ids: [String; 3] = ["x", "y", "z"].map(|a| format!("curve_point_{k}_{a}"));
        let mut slot = slot;
        let editing = ids.iter().any(|id| host.editing_value(id));
        if !editing {
            let written = match shown.as_ref().and_then(|s| s.at) {
                Some(at) => {
                    let p = to_frame(frame, at);
                    [coord(app, p.x), coord(app, p.y), coord(app, p.z)]
                }
                None if slot.mode == TYPED => slot.written.clone(),
                None => Default::default(),
            };
            if written != slot.written {
                slot.xyz = written.clone();
                slot.written = written;
            }
        }
        let kind = shown.as_ref().map_or("", |s| s.kind);
        let along = shown.as_ref().and_then(|s| s.along.clone());
        let along_ids: [String; 3] = ["along_by", "along_value", "along_end"].map(|w| format!("curve_point_{k}_{w}"));
        if !host.editing_value(&along_ids[1]) {
            let written = along.as_ref().map(|a| along_value(app, a)).unwrap_or_default();
            if written != slot.along_written {
                slot.along = written.clone();
                slot.along_written = written;
            }
        }
        let (mut along_by, mut from_end) = along.as_ref().map_or((0, false), |a| (usize::from(a.length.is_some()), a.from_end));
        let objects: Vec<String> = match (&slot.first, &shown) {
            (Some((first, _)), _) => {
                let first = geo_of(app, first).and_then(|g| app.session.world_state().ok().map(|st| object_name(app, &st, &g))).unwrap_or_default();
                vec![first, tr("ui.curve_point_second_object").to_string()]
            }
            (None, Some(s)) => s.objects.clone(),
            (None, None) => Vec::new(),
        };
        let reference_icon = if slot.first.is_some() { "snap_intersection" } else { icon(kind) };
        let kind_row = match (&slot.first, &shown) {
            (Some(_), _) => word("intersection").to_string(),
            (None, Some(s)) => word(s.kind).to_string(),
            (None, None) => String::new(),
        };
        let reference_ids: Vec<String> = (0..=objects.len()).map(|i| format!("curve_point_{k}_reference_{i}")).collect();
        let (mut mode, mut frame_index, mut follow) =
            (slot.mode, slot.frame.as_ref().and_then(|f| frames.iter().position(|(n, ..)| n == f)).map_or(0, |i| i + 1), !slot.frozen);
        let (mut pick, mut drop, mut add) = (false, false, false);
        let can_add = set
            && slot.first.is_none()
            && !slot.adding
            && kind != "typed"
            && slot.reference.as_ref().and_then(|r| r.get("type")).and_then(Value::as_str).is_some_and(|t| matches!(t, "snap" | "on_curve"));
        let ids_misc: [String; 6] = ["section", "type", "along", "frame", "follow", "actions"].map(|w| format!("curve_point_{k}_{w}"));
        let typed_mode = mode == TYPED;
        let mut children = vec![Field::accessory(
            &ids_misc[1],
            Accessory::IconChoice { label: "ui.curve_point_type", options: type_options.clone(), selected: &mut mode },
        )];
        // Reference: the kind of point with its icon, then the objects it lies on, one a row.
        if !kind_row.is_empty() {
            children.push(Field::accessory(
                &reference_ids[0],
                Accessory::IconValue { label: "ui.curve_point_reference", icon: reference_icon, text: &kind_row },
            ));
            for (object, id) in objects.iter().zip(&reference_ids[1..]) {
                children.push(Field::accessory(id, Accessory::IconValue { label: "", icon: "", text: object }));
            }
        }
        // On a curve: how far along it, as a percentage or an arc length, from either end.
        if along.is_some() && !slot.frozen {
            children.push(Field::choice(&along_ids[0], "ui.curve_point_along_by", &mut along_by, &along_options));
            children.push(Field::expr(&along_ids[1], "ui.curve_point_along", &mut slot.along, ""));
            children.push(Field::toggle(&along_ids[2], "ui.curve_point_from_end", &mut from_end));
            if let Some(note) = &slot.along_note {
                children.push(Field::warning(&ids_misc[2], note));
            }
        }
        // X, Y and Z only for a point that is typed in, or held where it is: a point on an object
        // shows where it is in its tag in the view.
        let [x, y, z] = &mut slot.xyz;
        if typed_mode || kind == "typed" || (set && slot.frozen) {
            if frame_options.len() > 1 {
                children.push(Field::choice(&ids_misc[3], "ui.curve_point_relative", &mut frame_index, &frame_options));
            }
            children.push(Field::expr(&ids[0], "X", x, ""));
            children.push(Field::expr(&ids[1], "Y", y, ""));
            children.push(Field::expr(&ids[2], "Z", z, ""));
        }
        if set && kind != "typed" {
            children.push(Field::toggle(&ids_misc[4], "ui.curve_point_follow", &mut follow));
        }
        let action_ids: [String; 3] = ["pick", "clear", "add"].map(|w| format!("dialog:curve_point_{k}_{w}"));
        let pick_label = if set { tr("ui.curve_point_pick_again") } else { tr("ui.curve_point_pick") };
        let mut buttons = vec![(action_ids[0].as_str(), pick_label, !picking, &mut pick)];
        if set {
            buttons.push((action_ids[1].as_str(), tr("ui.curve_point_clear"), true, &mut drop));
        }
        if can_add {
            buttons.push((action_ids[2].as_str(), tr("ui.curve_point_add_reference"), true, &mut add));
        }
        children.push(Field::control(&ids_misc[5], Control::Actions { buttons }));
        let open = now == Some(k) || (now.is_none() && first_point == Some(k));
        // The point being picked opens; the others fold when it changes, so the window stays short.
        let fold = reveal.is_some() && reveal != Some(k);
        enter |= render(host, [Field::section(&ids_misc[0], &status, open, children).reveal(reveal == Some(k)).fold(fold)]);
        // What the section changed.
        let typed_now = slot.xyz != slot.written;
        let choice = frame_index.checked_sub(1).and_then(|i| frames.get(i)).map(|f| f.0.clone());
        if let Some(s) = d.curve_points.slots.get_mut(k) {
            s.xyz = slot.xyz.clone();
            s.written = slot.written.clone();
            s.along = slot.along.clone();
            s.along_written = slot.along_written.clone();
            s.frozen = !follow;
            s.frame = choice;
            if mode != s.mode {
                s.mode = mode;
                s.first = None;
                s.adding = false;
            }
        }
        if mode != slot.mode {
            match shown.as_ref().and_then(|s| s.at) {
                // Typed coordinates for a set point: it stays where it is, as a typed point.
                Some(at) if mode == TYPED => set_typed(d, k, at),
                _ if mode == TYPED => {}
                _ => pick_again(d, k),
            }
        }
        if typed_now {
            let frame = d.curve_points.slots.get(k).and_then(|s| s.frame.clone()).and_then(|f| frames.iter().find(|(n, ..)| *n == f));
            let values: Vec<Option<f64>> = slot.xyz.iter().map(|t| typed(app, t)).collect();
            if let [Some(x), Some(y), Some(z)] = values.as_slice() {
                let p = from_frame(frame, Vec3::new(*x, *y, *z));
                if p.is_finite() {
                    set_typed(d, k, p);
                    if let Some(s) = d.curve_points.slots.get_mut(k) {
                        s.written = s.xyz.clone();
                    }
                }
            }
        }
        if let Some(a) = &along {
            let by_length = along_by == 1;
            if by_length != a.length.is_some() || from_end != a.from_end {
                // Another measure, or the other end: the same place by length, or the other
                // end's (a quarter along from the start is three quarters from the end).
                let from_zero = a.length.map_or(a.t * a.total.unwrap_or(0.0), |l| l.min(a.total.unwrap_or(l)));
                let fraction = a.length.map_or(a.t, |_| a.total.filter(|l| *l > 0.0).map_or(0.0, |l| from_zero / l));
                set_along(d, k, fraction, by_length.then_some(from_zero), from_end, None);
            } else if slot.along != slot.along_written {
                match along_typed(app, a, &slot.along) {
                    Ok((t, length, note)) => set_along(d, k, t, length, from_end, note),
                    Err(note) => {
                        if let Some(s) = d.curve_points.slots.get_mut(k) {
                            s.along = slot.along.clone();
                            s.along_note = Some(note);
                        }
                    }
                }
            }
        }
        if pick {
            pick_again(d, k);
        }
        if add {
            pick_again(d, k);
            if let Some(s) = d.curve_points.slots.get_mut(k) {
                s.adding = true;
            }
        }
        if drop {
            clear(d, k);
        }
    }
    enter
}

/// 3D Spline's points table ([`Accessory::PointTable`]): a row a point and the next one to pick.
/// Returns the point whose section shows under it, and whether Enter was pressed.
fn spline_table(app: &SolveApp, d: &mut Dialog, host: &mut impl ToolBody, n: usize, now: Option<usize>) -> (Option<usize>, bool) {
    let open = d.curve_points.table_open.filter(|k| *k < n).or(now);
    let rows: Vec<PointTableRow> = (0..n)
        .map(|k| {
            let slot = d.curve_points.slots.get(k);
            let shown = slot.and_then(|s| s.shown.as_ref());
            let typed = shown.is_some_and(|s| s.kind == "typed") || slot.is_some_and(|s| s.frozen && s.reference.is_some());
            let reference = match shown {
                None => tr("ui.curve_point_pick_a_point").to_string(),
                Some(s) if s.kind == "typed" => word("typed").to_string(),
                Some(s) if s.objects.is_empty() => word(s.kind).to_string(),
                Some(s) => format!("{} · {}", word(s.kind), s.objects.join(" × ")),
            };
            PointTableRow {
                number: (k + 1).to_string(),
                icon: shown.map_or("", |s| icon(s.kind)),
                reference,
                xyz: typed.then(|| shown.and_then(|s| s.at).map(|p| [number(app, p.x), number(app, p.y), number(app, p.z)])).flatten(),
                selected: open == Some(k),
                removable: shown.is_some(),
            }
        })
        .collect();
    let (mut clicked, mut removed, mut add) = (None, None, false);
    let enter = render(
        host,
        [Field::accessory(
            "curve_point_table",
            Accessory::PointTable {
                id: "curve_points",
                columns: ["ui.curve_point_column_number", "ui.curve_point_reference"],
                rows,
                clicked: &mut clicked,
                removed: &mut removed,
                add: (tr("ui.curve_point_add_point"), &mut add),
            },
        )],
    );
    let last = n.saturating_sub(1);
    if let Some(k) = removed {
        clear(d, k);
        d.curve_points.table_open = None;
    } else if add {
        pick_again(d, last);
        d.curve_points.table_open = Some(last);
    } else if let Some(k) = clicked {
        d.curve_points.table_open = Some(k);
        // The next point's row picks it.
        if k == last {
            pick_again(d, k);
        }
    }
    (open, enter)
}

/// An On curve point's Along value as its field shows it: the percentage, or the arc length in
/// the design's unit.
fn along_value(app: &SolveApp, a: &Along) -> String {
    match a.length {
        Some(l) => coord(app, l),
        None => format!("{:.1} %", a.t * 100.0),
    }
}

/// The Along value typed for `a`: the fraction (0…1) and the arc length (when measured by
/// length), and why it was changed (a length past the curve's end is its end); or why it is not
/// taken.
fn along_typed(app: &SolveApp, a: &Along, text: &str) -> Result<(f64, Option<f64>, Option<String>), String> {
    let refused = || tr("ui.curve_point_along_refused").to_string();
    if a.length.is_none() {
        let v: f64 = text.trim().trim_end_matches('%').trim().parse().map_err(|_| refused())?;
        return (0.0..=100.0).contains(&v).then_some((v / 100.0, None, None)).ok_or_else(refused);
    }
    let l = typed(app, text).filter(|l| *l >= 0.0).ok_or_else(refused)?;
    match a.total {
        Some(total) if l > total => Ok((1.0, Some(total), Some(tr!("ui.curve_point_along_past_end", length = &coord(app, total))))),
        Some(total) if total > 0.0 => Ok((l / total, Some(l), None)),
        _ => Ok((0.0, Some(l), None)),
    }
}

/// Point `k` on its curve at `t` (0…1) or, with `length`, that far by arc length, from its start
/// or its end.
fn set_along(d: &mut Dialog, k: usize, t: f64, length: Option<f64>, from_end: bool, note: Option<String>) {
    let Some(slot) = d.curve_points.slots.get_mut(k) else { return };
    let Some(Value::Object(r)) = slot.reference.as_mut() else { return };
    r.insert("t".into(), json!(t.clamp(0.0, 1.0)));
    match length {
        Some(l) => r.insert("length".into(), json!(l)),
        None => r.remove("length"),
    };
    match from_end {
        true => r.insert("from_end".into(), json!(true)),
        false => r.remove("from_end"),
    };
    slot.along_note = note;
    // Written again from the point as it now is.
    slot.along_written = String::new();
}

/// The points for `ui.inspect`: each one's name, whether it is set, its type, what it is and
/// where.
pub(crate) fn inspect(d: &Dialog) -> Value {
    if curve(d).is_none() {
        return Value::Null;
    }
    let now = active(d);
    Value::Array(
        d.curve_points
            .slots
            .iter()
            .enumerate()
            .filter(|(k, _)| is_point(d, *k))
            .map(|(k, s)| {
                json!({
                    "name": point_name(d, k),
                    "picking": now == Some(k),
                    "type": type_key(s.mode),
                    "set": s.reference.is_some(),
                    "kind": s.shown.as_ref().map(|x| x.kind),
                    "summary": s.shown.as_ref().map(summary),
                    "objects": s.shown.as_ref().map(|x| x.objects.clone()),
                    "at": s.shown.as_ref().and_then(|x| x.at).map(|p| [p.x, p.y, p.z]),
                    "follows": !s.frozen,
                    "along": s.shown.as_ref().and_then(|x| x.along.as_ref()).map(|a| json!({
                        "t": a.t, "length": a.length, "from_end": a.from_end, "total": a.total,
                        "zero": a.zero.map(|p| [p.x, p.y, p.z]), "shown": s.along, "note": s.along_note,
                    })),
                    "reference": s.reference,
                })
            })
            .collect(),
    )
}

/// A tag in the view: beside a set point, or the point under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tag {
    pub at: Vec3,
    pub kind: &'static str,
    pub text: String,
    /// X, Y and Z, when the tag is of a point.
    pub coords: Option<Vec3>,
}

/// The hover tag's last input: where the pointer was, the design's revision and the pick under it.
pub(crate) type HoverKey = (Pos2, u64, Option<Sel>, usize, bool);

/// What a click at the pointer would take for the point being picked, as a tag: a snap point
/// (`sel`, the pick under the pointer) or a point on a curve or face, or where two meet.
pub(crate) fn track_hover(app: &mut SolveApp, proj: &Proj, pos: Option<Pos2>, hits: &[Hit], sel: Option<&Sel>) {
    let Some(pos) = pos.filter(|_| crate::snap_filter::active(app)) else {
        app.viewport.curve_tag = None;
        app.viewport.curve_tag_key = None;
        return;
    };
    let Some(d) = app.dialog.as_ref() else { return };
    let slot = active_slot(d);
    let key: HoverKey = (pos, app.session.revision, sel.cloned(), slot.map_or(0, |s| s.mode), slot.is_some_and(|s| s.adding || s.first.is_some()));
    if let Some((was, revision, picked, mode, adding)) = &app.viewport.curve_tag_key
        && was.distance(pos) < 2.0
        && (*revision, picked.as_ref(), *mode, *adding) == (key.1, key.2.as_ref(), key.3, key.4)
    {
        return;
    }
    let tag = match sel {
        Some(sel) => crate::dialogs::construct_ref(app, sel).ok().and_then(|v| point_tag(app, &v)),
        None => match crate::model_curve_pick::on_geometry_at(app, d, proj, pos, hits) {
            Some(crate::model_curve_pick::Found::Point(_, v)) => point_tag(app, &v),
            Some(crate::model_curve_pick::Found::First(object, near)) => {
                let name = geo_of(app, &object).and_then(|g| app.session.world_state().ok().map(|st| object_name(app, &st, &g)));
                Some(Tag {
                    at: near,
                    kind: "intersection",
                    text: format!("{} · {} × {}", word("intersection"), name.unwrap_or_default(), tr("ui.curve_point_second_object")),
                    coords: None,
                })
            }
            None => None,
        },
    };
    app.viewport.curve_tag = tag;
    app.viewport.curve_tag_key = Some(key);
}

fn point_tag(app: &SolveApp, v: &Value) -> Option<Tag> {
    let shown = describe(app, v)?;
    let at = shown.at?;
    Some(Tag { at, kind: shown.kind, text: tag_text(app, &shown), coords: Some(at) })
}

/// A tag's first line: the summary and, on a curve, how far along it in the way it is measured.
fn tag_text(app: &SolveApp, shown: &Shown) -> String {
    let summary = summary(shown);
    let Some(a) = &shown.along else { return summary };
    let value = match a.length {
        Some(l) => coord(app, l),
        None => format!("{:.1} %", a.t * 100.0),
    };
    let along = if a.from_end { tr!("ui.curve_point_along_from_end", value = &value) } else { value };
    format!("{summary} · {along}")
}

/// The tags: one beside each set point, and the one under the pointer outlined in the accent.
pub(crate) fn draw_tags(app: &SolveApp, painter: &egui::Painter, proj: &Proj) {
    let Some(d) = app.dialog.as_ref().filter(|d| curve(d).is_some()) else { return };
    let hover = app.viewport.curve_tag.as_ref();
    for slot in &d.curve_points.slots {
        let Some(shown) = slot.shown.as_ref() else { continue };
        let Some(at) = shown.at else { continue };
        // The tag under the pointer says the same, outlined.
        if hover.is_some_and(|h| h.at.dist(at) <= 1e-9 * (1.0 + at.len())) {
            continue;
        }
        // The end an On curve point is measured from.
        if let Some(zero) = shown.along.as_ref().and_then(|a| a.zero).and_then(|z| proj.to_screen(z)) {
            let t = Tokens::get();
            painter.circle(zero, t.space_4, t.panel, egui::Stroke::new(2.0, t.accent));
        }
        let tag = Tag { at, kind: shown.kind, text: tag_text(app, shown), coords: Some(at) };
        paint_tag(app, painter, proj, &tag, false);
    }
    if let Some(tag) = hover {
        paint_tag(app, painter, proj, tag, true);
    }
}

/// X, Y and Z as a tag shows them, in the design's unit.
pub(crate) fn coords_text(app: &SolveApp, p: Vec3) -> String {
    format!("{}, {}, {} {}", number(app, p.x), number(app, p.y), number(app, p.z), unit(app))
}

fn paint_tag(app: &SolveApp, painter: &egui::Painter, proj: &Proj, tag: &Tag, lit: bool) {
    let Some(c) = proj.to_screen(tag.at) else { return };
    let t = Tokens::get();
    let font = egui::FontId::proportional(t.font_small);
    let line = painter.layout_no_wrap(tag.text.clone(), font.clone(), t.text);
    let coords = tag.coords.map(|p| painter.layout_no_wrap(coords_text(app, p), font.clone(), t.text_dim));
    let icon = t.font_small + t.space_4;
    let pad = t.space_4;
    let width = line.size().x.max(coords.as_ref().map_or(0.0, |g| g.size().x));
    let height = line.size().y + coords.as_ref().map_or(0.0, |g| g.size().y + t.space_2);
    let size = egui::vec2(pad * 3.0 + icon + width, pad * 2.0 + height.max(icon));
    let rect = egui::Rect::from_min_size(c + egui::vec2(t.space_12, -t.space_12 - size.y), size);
    let stroke = if lit { egui::Stroke::new(1.5, t.accent) } else { egui::Stroke::new(1.0, t.border) };
    painter.rect(rect, f32::from(t.radius_sm), t.panel, stroke, egui::StrokeKind::Inside);
    let icon_rect = egui::Rect::from_min_size(rect.min + egui::vec2(pad, pad), egui::vec2(icon, icon));
    crate::ui_kit::icons::paint_icon(painter, icon_rect, icon_of(tag.kind), 1.0);
    let text_at = egui::pos2(icon_rect.right() + pad, rect.top() + pad);
    let below = text_at.y + line.size().y + t.space_2;
    painter.galley(text_at, line, t.text);
    if let Some(coords) = coords {
        painter.galley(egui::pos2(text_at.x, below), coords, t.text_dim);
    }
    if lit {
        crate::scenario::publish_rect("viewport:curve_point_tag", rect);
    }
}

fn icon_of(kind: &str) -> &'static str {
    icon(kind)
}
