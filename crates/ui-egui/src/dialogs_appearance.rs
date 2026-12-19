//! The Appearance dialog: library swatches (named looks), the looks in this design, a colour
//! picker with opacity, and the objects to apply to (bodies, or faces). A swatch dragged onto a
//! body or face in the viewport, or onto a body's row in the Browser, applies at once; Apply
//! (and OK) gives the picked objects the current look.

use crate::dialogs::tool_body::ToolBody;
use crate::tool_form::{Accessory, Content, Field, Numeric, Swatch};
use serde_json::{Value, json};
use solidcraft_engine::Sel;
use solidcraft_engine::doc::pbr_appearance::PbrParameters;

use crate::SolveApp;
use crate::dialogs::Kind;
use crate::selection::{self, Accept, BODIES, FACES, MODEL_CURVES, SelInput};
use solidcraft_engine::doc::FeatureKind;

/// What the Reference geometry Apply To mode accepts in the viewport and Browser.
const REFERENCE_ACCEPT: Accept = selection::PLANES | selection::AXES | selection::CONSTRUCTION_POINTS | selection::FEATURES;
use crate::viewport::Hit;

/// A named look: colour and opacity.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub preset: Option<PresetMetadata>,
    pub name: String,
    pub category: String,
    pub color: [u8; 3],
    pub opacity: f64,
    pub pbr: Option<PbrParameters>,
}

/// Transient library admission metadata, never saved as a second catalog.
#[derive(Clone, Debug, PartialEq)]
pub struct PresetMetadata {
    pub id: String,
    pub available: bool,
    pub requirements: Vec<String>,
    pub preview_note: String,
}

fn library_look(x: &Value) -> Option<Look> {
    let preset = if let Some(id) = x.get("id") {
        let id = id.as_str()?;
        let note = x.get("preview_note")?.as_str()?;
        let requirements = x.get("requirements")?.as_array()?;
        if id.is_empty() || id.len() > 128 || note.len() > 1024 || requirements.len() > 8 {
            return None;
        }
        let requirements = requirements
            .iter()
            .map(|value| {
                let value = value.as_str()?;
                (value.len() <= 128).then(|| value.to_string())
            })
            .collect::<Option<Vec<_>>>()?;
        Some(PresetMetadata { id: id.to_string(), available: x.get("available")?.as_bool()?, requirements, preview_note: note.to_string() })
    } else {
        None
    };
    Some(Look {
        preset,
        name: x.get("name")?.as_str()?.to_string(),
        category: match x.get("category").and_then(Value::as_str).unwrap_or("Library") {
            "wood" => "Wood",
            "metal" => "Metal",
            "plastic" => "Plastic",
            "glass" => "Glass",
            "solar" => "Solar",
            "regolith" => "Regolith",
            other => other,
        }
        .to_string(),
        color: parse_color(x.get("color")?)?,
        opacity: x.get("opacity").and_then(Value::as_f64).unwrap_or(1.0),
        pbr: x.get("pbr").and_then(|p| serde_json::from_value(p.clone()).ok()),
    })
}

fn choose_look(k: &mut Ap, look: &Look) -> Result<(), String> {
    if let Some(preset) = &look.preset
        && !preset_available(look)
    {
        return Err(format!("{}: {} ({})", look.name, preset.preview_note, preset.requirements.join(", ")));
    }
    k.color = look.color;
    k.opacity = look.opacity;
    k.pbr = look.pbr;
    if let Some(parameters) = look.pbr {
        k.opaque_parameters = parameters;
    } else {
        k.translucent_opacity = look.opacity;
    }
    k.look = Some(look.name.clone());
    k.preset_id = look.preset.as_ref().map(|p| p.id.clone());
    k.note = look.preset.as_ref().map(|p| p.preview_note.clone()).filter(|note| !note.is_empty());
    k.remove_override = false;
    Ok(())
}

/// Whether a library swatch shows as the dialog's look: the whole look matches, not only its
/// name, so an imported "Steel - Satin" in another colour does not light up the library's (#14856).
fn library_swatch_picked(k: &Ap, l: &Look) -> bool {
    k.look.as_deref() == Some(l.name.as_str()) && k.color == l.color && k.opacity == l.opacity && k.pbr == l.pbr
}

fn preset_available(look: &Look) -> bool {
    look.preset.as_ref().is_none_or(|preset| {
        preset.available
            && preset.requirements.len() == 1
            && preset.requirements.first().is_some_and(|requirement| requirement == "opaque_pbr")
            && look.pbr.is_some()
            && look.opacity == 1.0
    })
}

/// Editing leaves a literal owned label, with no live recipe selection.
fn detach_preset(k: &mut Ap) {
    k.preset_id = None;
}

fn matches_library_filter(look: &Look, category: Option<&str>, query: &str, only_available: bool) -> bool {
    category.is_none_or(|category| look.category == category)
        && (look.name.to_lowercase().contains(query) || look.preset.as_ref().is_some_and(|p| p.id.to_lowercase().contains(query)))
        && (!only_available || preset_available(look))
}

/// The Library choice that shows the looks marked as favorites; after it, the categories.
pub(crate) const FAVORITES: usize = 1;

/// The id a favorite look is kept under in `Prefs::render_library_favorites`, as the Render
/// library and `appearance.favorite` key it (`render_workspace_library::appearance_id`): a preset's
/// id, else the look's name, colour, opacity and surface response.
pub(crate) fn favorite_id(look: &Look) -> String {
    look.preset.as_ref().map_or_else(|| json!([look.name, hex(look.color), look.opacity, look.pbr]).to_string(), |preset| preset.id.clone())
}

/// The looks of `lib` and of the loaded local library that are marked as favorites.
pub(crate) fn favorites(app: &SolveApp, lib: Vec<Look>, k: &Ap) -> Vec<Look> {
    let marked = |look: &Look| app.preferences.render_library_favorites.contains(&("appearances".to_owned(), favorite_id(look)));
    lib.into_iter().chain(crate::dialogs_library::local_looks(k)).filter(marked).collect()
}

/// Built-in looks, used until the engine offers a library (`appearance.library`).
pub(crate) fn builtin() -> Vec<Look> {
    let l =
        |cat: &str, name: &str, c: [u8; 3], o: f64| Look { preset: None, name: name.into(), category: cat.into(), color: c, opacity: o, pbr: None };
    vec![
        l("Metal", "Aluminum - Satin", [196, 199, 204], 1.0),
        l("Metal", "Steel - Brushed", [160, 164, 170], 1.0),
        l("Metal", "Stainless Steel", [182, 186, 190], 1.0),
        l("Metal", "Brass", [196, 160, 80], 1.0),
        l("Metal", "Copper", [184, 115, 72], 1.0),
        l("Metal", "Chrome", [222, 226, 232], 1.0),
        l("Metal", "Anodized Black", [42, 44, 48], 1.0),
        l("Plastic", "ABS - White", [236, 236, 232], 1.0),
        l("Plastic", "ABS - Black", [34, 34, 36], 1.0),
        l("Plastic", "ABS - Grey", [128, 130, 134], 1.0),
        l("Plastic", "Polycarbonate - Clear", [210, 226, 240], 0.35),
        l("Plastic", "Nylon - Natural", [228, 222, 204], 1.0),
        l("Plastic", "Rubber - Black", [26, 26, 26], 1.0),
        l("Paint", "Paint - Red", [196, 40, 36], 1.0),
        l("Paint", "Paint - Orange", [232, 120, 30], 1.0),
        l("Paint", "Paint - Yellow", [236, 196, 40], 1.0),
        l("Paint", "Paint - Green", [52, 140, 72], 1.0),
        l("Paint", "Paint - Blue", [36, 92, 180], 1.0),
        l("Paint", "Paint - Purple", [112, 64, 156], 1.0),
        l("Wood", "Oak", [190, 150, 100], 1.0),
        l("Wood", "Walnut", [110, 76, 50], 1.0),
        l("Glass", "Glass - Clear", [220, 236, 244], 0.25),
        l("Glass", "Glass - Smoked", [90, 96, 104], 0.5),
    ]
}

/// The library: the engine's when it has one, else the built-in looks.
pub fn library(app: &mut SolveApp) -> Vec<Look> {
    let from_engine = app.session.execute("appearance.library", &json!({})).ok().and_then(|v| {
        let list = v.get("appearances").or(v.get("library")).unwrap_or(&v).as_array()?.clone();
        let looks: Vec<Look> = list.iter().filter_map(library_look).collect();
        (!looks.is_empty()).then_some(looks)
    });
    from_engine.unwrap_or_else(builtin)
}

/// "#rrggbb" (the `#` may be left out) or [r, g, b].
pub fn parse_color(v: &Value) -> Option<[u8; 3]> {
    if let Some(s) = v.as_str() {
        let s = s.trim();
        return solidcraft_color::hex::parse_digits(s.strip_prefix('#').unwrap_or(s)).and_then(|(rgb, alpha)| alpha.is_none().then_some(rgb));
    }
    let a = v.as_array()?;
    let c = |i: usize| a.get(i).and_then(Value::as_u64).filter(|x| *x <= 255).map(|x| x as u8);
    Some([c(0)?, c(1)?, c(2)?])
}

pub fn hex(c: [u8; 3]) -> String {
    solidcraft_color::hex::format(c)
}

#[derive(Clone, Debug)]
pub struct Ap {
    pub preset_id: Option<String>,
    pub only_available: bool,
    pub local: crate::dialogs_library::LocalLibrary,
    /// Apply to faces instead of bodies.
    pub faces: bool,
    /// Apply to construction planes, axes, points and coordinate systems.
    pub reference: bool,
    /// Apply to curves (standalone curves, 3D curves, sketch curves and Curves-folder sets)
    /// instead of bodies or faces.
    pub curves: bool,
    /// The curve section's look, when [`Ap::curves`].
    pub curve: crate::curve_appearance::CurveLook,
    pub color: [u8; 3],
    pub opacity: f64,
    pub pbr: Option<PbrParameters>,
    translucent_opacity: f64,
    opaque_parameters: PbrParameters,
    /// The look picked last (its name), if the colour came from one.
    pub look: Option<String>,
    /// Library category shown (0: all, [`FAVORITES`]: the favorites, then the categories).
    pub category: usize,
    /// Library names can be searched without changing the selected look.
    pub search: String,
    /// A Browser component target, inherited by its bodies unless they have overrides.
    pub component: Option<String>,
    pub remove_override: bool,
    /// The last successful immediate Apply/drop, so OK does not duplicate its undo step.
    pub applied: Option<Value>,
    /// `applied` came from a live preview (a swatch or colour change): the next change replaces it
    /// and Cancel takes it back, so OK leaves one undo step.
    pub live: bool,
    /// What the last drop or Apply did.
    pub note: Option<String>,
}

/// The dialog for the Appearance command.
pub fn start(app: &SolveApp, id: &str) -> Option<(Kind, Vec<SelInput>)> {
    let curve_command = id == "curve.set_color";
    (id == "appearance.assign" || curve_command).then(|| {
        let reference = !curve_command
            && app.session.selection.iter().all(|s| matches!(s, Sel::Plane { .. } | Sel::Axis { .. } | Sel::ConstructionPoint { .. }))
            && !app.session.selection.is_empty();
        let has_bodies = app.session.selection.iter().any(|s| matches!(s, Sel::Body { .. }));
        let faces = !curve_command && !reference && app.session.selection.iter().any(|s| matches!(s, Sel::Face { .. })) && !has_bodies;
        let curves = curve_command
            || (!reference && !has_bodies && !faces && !crate::curve_appearance::targets(&app.session.selection, &app.session).is_empty());
        let state = crate::open_meshing::session_world(&app.session);
        let body_look = |body: &solidcraft_engine::doc::ModelBody| {
            app.session.doc.model_body_look(body).or_else(|| {
                (body.body.paint().is_some() || body.imported.is_some() || body.body.color().is_some()).then(|| {
                    let color =
                        app.session.doc.body_color(body).map(|rgb| rgb.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)).unwrap_or([196, 199, 204]);
                    solidcraft_engine::doc::appearance::Look::custom(color, app.session.doc.model_body_opacity(body))
                })
            })
        };
        let existing = app.session.selection.iter().find_map(|sel| match sel {
            Sel::Body { name } => state.body(name).and_then(body_look),
            Sel::Face { body, index, .. } => state
                .body(body)
                .and_then(|b| app.session.doc.face_colors(b).into_iter().find(|(i, _)| i == index).map(|(_, look)| look).or_else(|| body_look(b))),
            Sel::Plane { name, .. } | Sel::Axis { name, .. } | Sel::ConstructionPoint { name, .. } => {
                app.session.doc.appearances.construction.get(name).map(solidcraft_engine::doc::appearance::construction_primary_look)
            }
            _ => None,
        });
        let default_rgb = crate::model_curve_color::display_rgb(app, None);
        let picked_curves: Vec<Sel> = if curves { app.session.selection.clone() } else { Vec::new() };
        let (curve, curve_rgb) = crate::curve_appearance::CurveLook::new(&picked_curves, &app.session, default_rgb);
        let color = if curves { curve_rgb } else { existing.as_ref().map_or([196, 199, 204], |l| l.color) };
        (
            Kind::Appearance(Ap {
                preset_id: None,
                only_available: false,
                local: Default::default(),
                faces: faces && !reference,
                reference,
                curves,
                curve,
                color,
                opacity: existing.as_ref().map_or(1.0, |l| l.opacity),
                pbr: existing.as_ref().and_then(|l| l.pbr),
                translucent_opacity: existing.as_ref().map_or(1.0, |l| l.opacity),
                opaque_parameters: existing.as_ref().and_then(|l| l.pbr).unwrap_or_default(),
                look: if curves { None } else { existing.map(|l| l.name) },
                category: 0,
                search: String::new(),
                component: None,
                remove_override: false,
                applied: None,
                live: false,
                note: None,
            }),
            vec![SelInput::new(
                if reference {
                    "Reference geometry"
                } else if curves {
                    "Curves"
                } else if faces {
                    "Faces"
                } else {
                    "Bodies"
                },
                if reference {
                    crate::selection::PLANES | crate::selection::AXES | crate::selection::CONSTRUCTION_POINTS
                } else if curves {
                    CURVES_ACCEPT
                } else if faces {
                    FACES
                } else {
                    BODIES
                },
                true,
            )],
        )
    })
}

/// What the Curves mode picks: sketch curves and 3D curves, standalone curves, and curve sets
/// from a component's Curves folder.
const CURVES_ACCEPT: Accept = selection::SKETCH_LINES | MODEL_CURVES | selection::FEATURES;

fn run_assign(app: &mut SolveApp, k: &Ap, p: Value) -> Result<(), String> {
    if k.curves {
        // One command, so one undo step: it also shows a new colour on a sketch being edited.
        app.run("curve.set_color", p).map(|_| ())
    } else {
        app.run("appearance.assign", p).map(|_| ())
    }
}

fn coordinate_system_feature(session: &solidcraft_engine::Session, name: &str) -> bool {
    session.doc.find_feature(name).is_some_and(|f| matches!(f.kind, FeatureKind::CoordinateSystem { .. }))
}

fn reference_lists(targets: &[Sel], session: &solidcraft_engine::Session) -> (Vec<String>, Vec<String>, Vec<String>, Vec<String>) {
    let mut planes = Vec::new();
    let mut axes = Vec::new();
    let mut points = Vec::new();
    let mut coordinate_systems = Vec::new();
    for x in targets {
        match x {
            Sel::Plane { name, .. } if coordinate_system_feature(session, name) => coordinate_systems.push(name.clone()),
            Sel::Plane { name, .. } => planes.push(name.clone()),
            Sel::Axis { name, .. } => axes.push(name.clone()),
            Sel::ConstructionPoint { name, .. } => points.push(name.clone()),
            Sel::Feature { id } => {
                if let Some(f) = session.doc.feature(*id)
                    && matches!(f.kind, FeatureKind::CoordinateSystem { .. })
                {
                    coordinate_systems.push(f.name.clone());
                }
            }
            _ => {}
        }
    }
    (planes, axes, points, coordinate_systems)
}

/// The command giving `targets` (bodies or faces) a look.
pub(crate) fn apply_params(
    targets: &[Sel],
    session: &solidcraft_engine::Session,
    color: [u8; 3],
    opacity: f64,
    look: Option<&str>,
    pbr: Option<PbrParameters>,
) -> Option<Value> {
    let bodies: Vec<String> = targets.iter().filter_map(|x| if let Sel::Body { name } = x { Some(name.clone()) } else { None }).collect();
    let faces: Vec<Value> = targets
        .iter()
        .filter_map(|x| if let Sel::Face { body, point, .. } = x { Some(json!({"body": body, "point": [point.x, point.y, point.z]})) } else { None })
        .collect();
    let (planes, axes, points, coordinate_systems) = reference_lists(targets, session);
    if bodies.is_empty() && faces.is_empty() && planes.is_empty() && axes.is_empty() && points.is_empty() && coordinate_systems.is_empty() {
        return None;
    }
    let mut p = json!({"color": hex(color), "pbr": pbr});
    if !bodies.is_empty() {
        p["bodies"] = json!(bodies);
    }
    if !faces.is_empty() {
        p["faces"] = json!(faces);
        // An engine without face looks: their bodies.
        if bodies.is_empty() && solidcraft_engine::find_command("appearance.list").is_none() {
            let mut owners: Vec<String> =
                targets.iter().filter_map(|x| if let Sel::Face { body, .. } = x { Some(body.clone()) } else { None }).collect();
            owners.dedup();
            p["bodies"] = json!(owners);
        }
    }
    if !planes.is_empty() {
        p["planes"] = json!(planes);
    }
    if !axes.is_empty() {
        p["axes"] = json!(axes);
    }
    if !points.is_empty() {
        p["points"] = json!(points);
    }
    if !coordinate_systems.is_empty() {
        p["coordinate_systems"] = json!(coordinate_systems);
    }
    if (!planes.is_empty() || !axes.is_empty() || !points.is_empty() || !coordinate_systems.is_empty())
        && let Some(obj) = p.as_object_mut()
    {
        obj.remove("pbr");
    }
    p["opacity"] = json!(opacity);
    if let Some(n) = look {
        p["name"] = json!(n);
    }
    Some(p)
}

/// The commands OK runs: the current look on the picked objects (nothing when none are picked).
pub fn commands(k: &Ap, inputs: &[SelInput], session: &solidcraft_engine::Session) -> Vec<(String, Value)> {
    // Explicit library material imports only copy definitions. Closing their mode
    // must not also assign an unrelated appearance draft to the selected bodies.
    // Remove override already ran immediately, so it also has no second undo step.
    if k.remove_override || k.local.materials {
        return Vec::new();
    }
    let items = inputs.first().map(|i| i.items.as_slice()).unwrap_or(&[]);
    let p = selected_params(k, items, session);
    if p.as_ref().is_some_and(|p| k.applied.as_ref() == Some(p)) {
        return Vec::new();
    }
    let cmd = if k.curves { "curve.set_color" } else { "appearance.assign" };
    p.map(|p| vec![(cmd.to_string(), p)]).unwrap_or_default()
}

pub(super) fn selected_params(k: &Ap, items: &[Sel], session: &solidcraft_engine::Session) -> Option<Value> {
    if k.curves {
        return crate::curve_appearance::params(&k.curve, items, session, k.color);
    }
    let mut p = if let Some(component) = &k.component {
        Some(json!({"components": [component], "color": hex(k.color), "opacity": k.opacity, "name": k.look}))
    } else {
        apply_params(items, session, k.color, k.opacity, k.look.as_deref(), k.pbr)
    }?;
    // All entry points apply the complete owned response, including explicit clearing.
    p["pbr"] = json!(k.pbr);
    if let Some(id) = &k.preset_id {
        if let Some(object) = p.as_object_mut() {
            object.remove("name");
        }
        p["appearance"] = json!(id);
    }
    Some(p)
}

/// Removing an override restores the inherited component or material appearance.
fn clear_params(k: &Ap, items: &[Sel], session: &solidcraft_engine::Session) -> Option<Value> {
    if k.curves {
        return crate::curve_appearance::clear_params(items, session);
    }
    Some(without_look(selected_params(k, items, session)?))
}

/// Shared clear form for dialogs and the selection Inspector.
pub(crate) fn without_look(mut p: Value) -> Value {
    if let Some(obj) = p.as_object_mut() {
        obj.remove("appearance");
        obj.remove("name");
        obj.remove("color");
        obj.remove("opacity");
        obj.remove("pbr");
    }
    p
}

/// What a swatch dropped now would land on: the face or body under the cursor in the viewport,
/// or the bodies of the Browser row under it.
fn drop_target(app: &SolveApp, k: &Ap) -> Vec<Sel> {
    if k.reference {
        if let Some(hit) = &app.viewport.hover {
            let input = SelInput::new("Reference geometry", REFERENCE_ACCEPT, true);
            if let Some(sel) = input.accepts(hit, app.session.active_sketch, |_, _| true) {
                return vec![sel];
            }
        }
        return Vec::new();
    }
    match &app.viewport.hover {
        Some(Hit::Face { body, index, point }) if k.faces => vec![Sel::Face { body: body.clone(), index: *index, point: *point }],
        Some(Hit::Face { body, .. } | Hit::Edge { body, .. } | Hit::Vertex { body, .. }) => vec![Sel::Body { name: body.clone() }],
        _ => app.viewport.hover_bodies.iter().map(|n| Sel::Body { name: n.clone() }).collect(),
    }
}

/// The looks in this design (colour, how many items show it, and where it comes from:
/// `assigned`, `material`, `imported`): the engine's list when it has one, else the body colours.
fn in_design(app: &mut SolveApp) -> Vec<(Look, usize, Vec<String>)> {
    if let Ok(v) = app.session.execute("appearance.list", &json!({}))
        && let Some(list) = v.get("in_design").and_then(Value::as_array)
    {
        let count =
            |x: &Value| IN_DESIGN_USERS.iter().filter_map(|k| x.get(*k).and_then(Value::as_array)).map(Vec::len).fold(0, usize::saturating_add);
        return list
            .iter()
            .filter_map(|x| {
                Some((
                    Look {
                        preset: None,
                        name: x.get("name").and_then(Value::as_str).unwrap_or("Custom").to_string(),
                        category: "In This Design".into(),
                        color: parse_color(x.get("color")?)?,
                        opacity: x.get("opacity").and_then(Value::as_f64).unwrap_or(1.0),
                        pbr: x.get("pbr").and_then(|p| serde_json::from_value(p.clone()).ok()),
                    },
                    count(x),
                    x.get("sources").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect(),
                ))
            })
            .collect();
    }
    let mut out: Vec<(Look, usize, Vec<String>)> = Vec::new();
    for l in app.session.doc.appearances.bodies.values() {
        let look = Look { preset: None, name: l.name.clone(), category: "In This Design".into(), color: l.color, opacity: l.opacity, pbr: l.pbr };
        match out.iter_mut().find(|(x, ..)| *x == look) {
            Some(e) => e.1 += 1,
            None => out.push((look, 1, vec!["assigned".into()])),
        }
    }
    out
}

/// The lists of an `appearance.list` `in_design` entry that name the items showing its look.
pub(crate) const IN_DESIGN_USERS: [&str; 6] = ["bodies", "faces", "components", "material_bodies", "imported_bodies", "imported_faces"];

/// "Material, imported": where an In This Design look comes from, in the user's language.
pub(crate) fn sources_text(app: &SolveApp, sources: &[String]) -> String {
    let words: Vec<&str> = sources
        .iter()
        .filter_map(|s| match s.as_str() {
            "assigned" => Some(tr!(app, "appearance.source_assigned")),
            "material" => Some(tr!(app, "appearance.source_material")),
            "imported" => Some(tr!(app, "appearance.source_imported")),
            _ => None,
        })
        .collect();
    words.join(", ")
}

/// Replacement pickers share the dialog's design looks and admitted library recipes.
pub(crate) fn replacement_library(app: &mut SolveApp) -> Vec<Look> {
    let mut looks: Vec<_> = in_design(app).into_iter().map(|(look, ..)| look).collect();
    for look in library(app).into_iter().filter(preset_available) {
        if !looks.iter().any(|saved| saved.name == look.name && saved.color == look.color && saved.opacity == look.opacity && saved.pbr == look.pbr) {
            looks.push(look);
        }
    }
    looks
}

fn swatch_descriptor(key: String, look: &Look, selected: bool, tip: String) -> Swatch {
    let [r, g, b] = look.color;
    Swatch {
        key,
        rgba: [r, g, b, (look.opacity.clamp(0.0, 1.0) * 255.0) as u8],
        tip,
        selected,
        enabled: preset_available(look),
        target: look.preset.as_ref().map(|p| format!("appearance:preset:{}", p.id)),
    }
}

// Pass the exact appearance snapshot to the existing viewport/browser drop handler.
fn selected_swatches(host: &mut impl ToolBody, k: &mut Ap, chosen: Option<String>, dragged: Option<String>, looks: &[&Look]) {
    let lookup = |key: &str| key.parse::<usize>().ok().and_then(|i| looks.get(i)).copied();
    if let Some(look) = dragged.as_deref().and_then(lookup) {
        host.start_drag(look.clone());
    }
    if let Some(look) = chosen.as_deref().and_then(lookup)
        && let Err(error) = choose_look(k, look)
    {
        k.note = Some(error);
    }
}

/// What the user sets in the dialog: a change of it is previewed on the picked objects.
type LookState = (String, f64, Option<PbrParameters>, Option<String>, Option<String>);

fn look_state(k: &Ap) -> LookState {
    (hex(k.color), k.opacity, k.pbr, k.look.clone(), k.preset_id.clone())
}

/// Shows the look on the picked objects now: the earlier preview is taken back first, so the
/// whole dialog is one undo step.
fn live_apply(app: &mut SolveApp, k: &mut Ap, picked: &[Sel]) {
    let Some(p) = selected_params(k, picked, &app.session) else { return };
    if k.live {
        let _ = app.run("edit.undo", json!({}));
        k.live = false;
        k.applied = None;
    }
    k.note = Some(match run_assign(app, k, p.clone()) {
        Ok(_) => {
            k.applied = Some(p);
            k.live = true;
            if k.curves { "Curve look applied".into() } else { "Appearance applied".into() }
        }
        Err(e) => e,
    });
}

/// Cancel: takes back the live preview.
pub fn cancelled(app: &mut SolveApp, k: &mut Ap) {
    if std::mem::take(&mut k.live) {
        let _ = app.run("edit.undo", json!({}));
    }
}

/// Previews the look on the picked objects if the user changed it since `before`.
fn live_if_changed(app: &mut SolveApp, k: &mut Ap, inputs: &[SelInput], before: &LookState) {
    let changed = !k.curves && look_state(k) != *before;
    if changed && !k.remove_override && !k.local.materials {
        let picked: Vec<Sel> = inputs.first().map(|i| i.items.clone()).unwrap_or_default();
        if !picked.is_empty() || k.component.is_some() {
            live_apply(app, k, &picked);
        }
    }
}

/// What Apply To offers: the input takes what it names.
const APPLY_TO: &[&str] = &["Bodies", "Faces", "Reference geometry", "Curves"];
/// Apply To's Curves: sketch curves (3D curves too) and model curves.
const APPLY_TO_CURVES: usize = 3;

/// Apply To: what the input picks. Curves can be chosen with nothing picked yet, so a curve can be
/// coloured when the tool was opened first.
pub(crate) fn apply_to(app: &SolveApp, host: &mut impl ToolBody, k: &mut Ap, inputs: &mut [SelInput], drafts: &mut crate::dialogs::ModeDrafts) {
    let current = if k.curves {
        APPLY_TO_CURVES
    } else if k.reference {
        2
    } else if k.faces {
        1
    } else {
        0
    };
    let mut mode = current;
    host.show([Field::choice("ap_mode", "Apply To", &mut mode, APPLY_TO)]);
    if mode == current {
        return;
    }
    let was_curves = k.curves;
    k.curves = mode == APPLY_TO_CURVES;
    k.reference = mode == 2;
    k.faces = mode == 1;
    if (k.reference || k.curves) && k.pbr.is_some() {
        if let Some(parameters) = k.pbr.take() {
            k.opaque_parameters = parameters;
        }
        k.opacity = k.translucent_opacity;
    }
    if k.curves {
        k.color = crate::model_curve_color::display_rgb(app, None);
        k.curve = crate::curve_appearance::CurveLook::new(&[], &app.session, k.color).0;
        k.look = None;
    } else if was_curves {
        k.color = [196, 199, 204];
    }
    k.applied = None;
    k.live = false;
    k.note = None;
    if let Some(input) = inputs.first_mut() {
        let (label, accept) = match mode {
            APPLY_TO_CURVES => ("Curves", CURVES_ACCEPT),
            2 => ("Reference geometry", REFERENCE_ACCEPT),
            1 => ("Faces", FACES),
            _ => ("Bodies", BODIES),
        };
        drafts.replace_pick(input, label, accept);
    }
}

/// The curve style panel: colour, line type, weight, opacity, ends, points and drawing order,
/// a sample of the result, and Apply / Remove override. A change shows on the picked curves at
/// once; Cancel takes it back and OK leaves one undo step.
fn curve_rows(app: &mut SolveApp, host: &mut impl ToolBody, k: &mut Ap, inputs: &mut [SelInput]) -> bool {
    use crate::curve_appearance as ca;
    use solidcraft_engine::sketch::CurveStrokeWeight;
    let default_rgb = crate::model_curve_color::display_rgb(app, None);
    if let Some(input) = inputs.first_mut() {
        crate::model_curve_color::normalize_curve_items(&mut input.items, &app.session);
        input.label = "Curves";
        input.accept = CURVES_ACCEPT;
    }
    let picked: Vec<Sel> = inputs.first().map(|i| i.items.clone()).unwrap_or_default();
    if let Some(rgb) = k.curve.read(&picked, &app.session, default_rgb, k.color) {
        k.color = rgb;
    }
    let now = k.curve.effective(k.color);

    // Colour: Default (the curve's own colour cleared), a colour of its own, or Mixed.
    let mixed_colour = now.color.is_none();
    let colour_options: &[&str] = if mixed_colour { &ca::COLOUR_LABELS } else { &ca::COLOUR_LABELS[..2] };
    let shown = match now.color {
        Some(None) => 0,
        Some(Some(_)) => 1,
        None => 2,
    };
    let mut colour_ix = shown;
    host.show([Field::choice("curve_colour", "Colour", &mut colour_ix, colour_options)]);
    if colour_ix != shown {
        match colour_ix {
            0 => {
                k.curve.colour_default(default_rgb);
                k.color = default_rgb;
            }
            1 => k.curve.now.color = Some(Some(k.color)),
            _ => {}
        }
    }
    if colour_ix != 0 {
        let caption = if colour_ix == 2 { solidcraft_ui_text::tr_label("Mixed").to_owned() } else { hex(k.color) };
        host.show([Field::accessory("colour", Accessory::Paint { label: "Custom color", rgb: &mut k.color, alpha: None, caption: &caption })]);
    }

    // Line type.
    let style_ix = ca::line_style_ix(now.line_style);
    let style_options = if now.line_style.is_none() { &ca::LINE_STYLE_LABELS[..] } else { &ca::LINE_STYLE_LABELS[..7] };
    let mut ix = style_ix;
    host.show([Field::choice("line_style", "Line type", &mut ix, style_options)]);
    if ix != style_ix && ix < 7 {
        k.curve.now.line_style = Some(ix.checked_sub(1).and_then(|i| ca::LINE_STYLES.get(i).copied()));
    }

    // Weight, with a width of its own for Custom.
    let weight = ca::weight_ix(now.stroke);
    let weight_options = if now.stroke.is_none() { &ca::WEIGHT_LABELS[..] } else { &ca::WEIGHT_LABELS[..5] };
    let mut ix = weight;
    host.show([Field::choice("stroke_weight", "Weight", &mut ix, weight_options)]);
    if ix != weight && ix < 5 {
        k.curve.now.stroke = Some(match ix {
            1 => Some(CurveStrokeWeight::Thin),
            2 => Some(CurveStrokeWeight::Normal),
            3 => Some(CurveStrokeWeight::Thick),
            4 => Some(CurveStrokeWeight::Pixels(k.curve.custom_px)),
            _ => None,
        });
    }
    if let Some(Some(CurveStrokeWeight::Pixels(px))) = k.curve.now.stroke {
        let range = solidcraft_engine::sketch::line_style::STROKE_PIXELS;
        let mut v = f64::from(px);
        host.show([Field::numeric(
            "weight_px",
            Numeric::Number("Width (px)", &mut v, f64::from(*range.start())..=f64::from(*range.end()), 0.1, "px"),
        )]);
        let v = v as f32;
        if v.is_finite() && range.contains(&v) && v != px {
            k.curve.custom_px = v;
            k.curve.now.stroke = Some(Some(CurveStrokeWeight::Pixels(v)));
        }
    }

    // Opacity: fully opaque is the default.
    let shown_opacity = now.opacity.flatten().unwrap_or(1.0);
    let mut opacity = f64::from(shown_opacity);
    host.show([Field::numeric("curve_opacity", Numeric::Continuous("Opacity", &mut opacity, 0.05..=1.0))]);
    let opacity = (opacity as f32).clamp(0.05, 1.0);
    if opacity.is_finite() && (opacity - shown_opacity).abs() > 1e-4 {
        k.curve.now.opacity = Some((opacity < 1.0).then_some(opacity));
    }

    // Marks at the curve's own start and end.
    let ends = ca::ends_ix(now.ends);
    let ends_options = if now.ends.is_none() { &ca::ENDS_LABELS[..] } else { &ca::ENDS_LABELS[..4] };
    let mut ix = ends;
    host.show([Field::choice("curve_ends", "Ends", &mut ix, ends_options)]);
    if ix != ends
        && let Some(e) = ca::ENDS.get(ix)
    {
        k.curve.now.ends = Some(*e);
    }
    let (mut end_points, mut fit_points, mut in_front) =
        (now.end_points.unwrap_or(false), now.fit_points.unwrap_or(false), now.in_front.unwrap_or(false));
    let fit_help = solidcraft_ui_text::tr_label("Only splines have fit or control points");
    let front_help = solidcraft_ui_text::tr_label("Standalone curves are always drawn in front of bodies");
    host.show([
        Field::toggle("curve_end_points", "End points", &mut end_points),
        Field::toggle("curve_fit_points", "Fit or control points", &mut fit_points).enabled(k.curve.any_spline).with_help(fit_help),
        Field::toggle("curve_in_front", "Draw in front of bodies", &mut in_front).enabled(!k.curve.all_standalone).with_help(front_help),
    ]);
    // A Mixed switch shows off; turning it on or off sets it on every picked curve.
    if end_points != now.end_points.unwrap_or(false) {
        k.curve.now.end_points = Some(end_points);
    }
    if fit_points != now.fit_points.unwrap_or(false) {
        k.curve.now.fit_points = Some(fit_points);
    }
    if in_front != now.in_front.unwrap_or(false) {
        k.curve.now.in_front = Some(in_front);
    }
    let now = k.curve.effective(k.color);
    let mixed = now.mixed();
    if !mixed.is_empty() {
        let names: Vec<&str> = mixed.iter().map(|n| solidcraft_ui_text::tr_label(n)).collect();
        let text = format!("{}: {}", solidcraft_ui_text::tr_label("Differs between the picked curves"), names.join(", "));
        host.show([Field::hint("curve_mixed", &text)]);
    }

    // A sample of the look as set.
    let ends_now = now.ends.unwrap_or_default();
    host.show([Field::accessory(
        "curve_sample",
        Accessory::CurveSample {
            label: "Sample",
            rgb: match now.color {
                Some(Some(c)) => c,
                _ => k.color,
            },
            opacity: now.opacity.flatten().unwrap_or(1.0),
            dashes: ca::dashes(now.line_style.flatten()),
            width: ca::sample_width(now.stroke.flatten()),
            dots: ends_now.dot(),
            arrow: ends_now.arrow(),
            points: now.end_points.unwrap_or(false),
        },
    )]);

    let has_target = !picked.is_empty();
    let (mut apply, mut remove) = (false, false);
    let reset_help = solidcraft_ui_text::tr_label("Set every look of the picked curves back to its default");
    host.show([
        Field::action("apply_selection", "Apply to selection", has_target, &mut apply),
        Field::action("remove_override", "Remove override", has_target, &mut remove).with_help(reset_help),
    ]);
    if apply && let Some(p) = selected_params(k, &picked, &app.session) {
        k.remove_override = false;
        if k.applied.as_ref() == Some(&p) {
            k.live = false;
            k.note = Some("Curve look applied".into());
        } else {
            k.note = Some(match run_assign(app, k, p.clone()) {
                Ok(_) => {
                    k.applied = Some(p);
                    k.live = false;
                    "Curve look applied".into()
                }
                Err(e) => e,
            });
        }
    }
    if remove && let Some(p) = clear_params(k, &picked, &app.session) {
        if std::mem::take(&mut k.live) {
            let _ = app.run("edit.undo", json!({}));
        }
        k.note = Some(match run_assign(app, k, p) {
            Ok(_) => {
                k.remove_override = true;
                k.applied = None;
                k.color = default_rgb;
                // Read the cleared look again: every row shows Default.
                k.curve = crate::curve_appearance::CurveLook::new(&picked, &app.session, default_rgb).0;
                "Curve looks set back to their defaults".into()
            }
            Err(e) => e,
        });
    }
    // Preview the look as set on the picked curves whenever it differs from what is shown now;
    // going back to the stored look takes the preview back.
    let wanted = selected_params(k, &picked, &app.session);
    if wanted != k.applied && !remove && !k.local.materials {
        k.remove_override = false;
        if wanted.is_some() {
            live_apply(app, k, &picked);
            if !k.live {
                // Refused (the note says why): not tried again until the look changes.
                k.applied = wanted;
            }
        } else if std::mem::take(&mut k.live) {
            let _ = app.run("edit.undo", json!({}));
            k.applied = None;
            k.note = None;
        }
    }
    if let Some(n) = &k.note {
        host.show([Field::hint("appearance_status", n)]);
    }
    false
}

/// The dialog's rows (after the Objects input); applies drops and Apply at once, and previews a
/// changed look on the picked objects.
pub(crate) fn rows(
    app: &mut SolveApp,
    host: &mut impl ToolBody,
    k: &mut Ap,
    inputs: &mut [SelInput],
    _drafts: &mut crate::dialogs::ModeDrafts,
) -> bool {
    let picked: Vec<Sel> = inputs.first().map(|i| i.items.clone()).unwrap_or_default();
    if let Some(input) = inputs.first_mut() {
        crate::model_curve_color::normalize_curve_items(&mut input.items, &app.session);
        if k.component.is_none() && !k.curves && crate::curve_appearance::items_are_curves(&picked, &app.session) {
            k.curves = true;
            k.faces = false;
            k.reference = false;
            k.color = crate::model_curve_color::display_rgb(app, None);
            k.curve = crate::curve_appearance::CurveLook::new(&[], &app.session, k.color).0;
            input.label = "Curves";
            input.accept = CURVES_ACCEPT;
        }
    }
    let before = look_state(k);
    if k.curves {
        return curve_rows(app, host, k, inputs);
    }
    if let Some(component) = &k.component {
        let mut switch = false;
        host.show([
            Field::value("target", "Apply To", &format!("Component: {component}")).target(&format!("dialog:cell:Component: {component}")),
            Field::action("switch_target", "Select bodies or faces instead", true, &mut switch),
        ]);
        if switch {
            k.component = None;
        }
    }
    let previous = (k.color, k.opacity);
    let caption = k.look.clone().unwrap_or_else(|| hex(k.color));
    let pbr = k.pbr.is_some();
    host.show([Field::accessory(
        "colour",
        Accessory::Paint { label: "Colour", rgb: &mut k.color, alpha: (!pbr).then_some(&mut k.opacity), caption: &caption },
    )]);
    if (k.color, k.opacity) != previous {
        detach_preset(k);
        k.look = None;
        k.remove_override = false;
    }
    let opacity = k.opacity;
    let mut enabled = pbr;
    host.show([
        Field::numeric("opacity", Numeric::Continuous("Opacity", &mut k.opacity, 0.0..=1.0)).enabled(!pbr),
        Field::accessory(
            "response",
            Accessory::LabeledToggle {
                label: tr!(app, "appearance.surface_response"),
                caption: tr!(app, "appearance.pbr_opaque"),
                value: &mut enabled,
            },
        )
        .with_help(tr!(app, "appearance.pbr_help"))
        .target("appearance:pbr")
        .enabled(!k.reference),
    ]);
    if k.opacity != opacity {
        detach_preset(k);
        k.remove_override = false;
    }
    if enabled != pbr {
        detach_preset(k);
        if enabled {
            k.translucent_opacity = k.opacity;
            k.opacity = 1.0;
            k.pbr = Some(k.opaque_parameters);
        } else {
            if let Some(parameters) = k.pbr.take() {
                k.opaque_parameters = parameters;
            }
            k.opacity = k.translucent_opacity;
        }
        k.remove_override = false;
    }
    if let Some(parameters) = k.pbr {
        let mut metallic = parameters.metallic();
        let mut roughness = parameters.roughness();
        let mut ior = parameters.dielectric_ior();
        host.show([
            Field::numeric("metallic", Numeric::Number(tr!(app, "appearance.metallic"), &mut metallic, 0.0..=1.0, 0.01, ""))
                .target("appearance:metallic"),
            Field::numeric("roughness", Numeric::Number(tr!(app, "appearance.roughness"), &mut roughness, 0.045..=1.0, 0.01, ""))
                .target("appearance:roughness"),
            Field::numeric("ior", Numeric::Number(tr!(app, "appearance.dielectric_ior"), &mut ior, 1.0..=3.0, 0.01, "")).target("appearance:ior"),
        ]);
        if let Ok(updated) = PbrParameters::new(metallic, roughness, ior)
            && updated != parameters
        {
            detach_preset(k);
            k.pbr = Some(updated);
            k.remove_override = false;
        }
    }
    let picked: Vec<Sel> = inputs.first().map(|i| i.items.clone()).unwrap_or_default();
    {
        let has_target = !picked.is_empty() || k.component.is_some();
        let (mut apply, mut remove) = (false, false);
        host.show([
            Field::action("apply_selection", "Apply to selection", has_target, &mut apply),
            Field::action("remove_override", "Remove override", has_target, &mut remove)
                .with_help(solidcraft_ui_text::tr_label("Restore the inherited component or physical material appearance")),
        ]);
        let assign_p = apply.then(|| selected_params(k, &picked, &app.session)).flatten();
        if let Some(p) = assign_p {
            k.remove_override = false;
            if k.applied.as_ref() == Some(&p) {
                k.live = false;
                k.note = Some("Appearance applied".into());
            } else {
                k.note = Some(match run_assign(app, k, p.clone()) {
                    Ok(_) => {
                        k.applied = Some(p);
                        k.live = false;
                        "Appearance applied".into()
                    }
                    Err(e) => e,
                });
            }
        }
        let clear_p = remove.then(|| clear_params(k, &picked, &app.session)).flatten();
        if let Some(p) = clear_p {
            k.note = Some(match run_assign(app, k, p) {
                Ok(_) => {
                    k.remove_override = true;
                    k.applied = None;
                    k.live = false;
                    "Inherited appearance restored".into()
                }
                Err(e) => e,
            });
        }
    }
    live_if_changed(app, k, inputs, &before);
    crate::dialogs_library::rows(app, host, k, inputs);
    let before = look_state(k);
    // In this design.
    let used = in_design(app);
    if !used.is_empty() {
        let (mut chosen, mut dragged) = (None, None);
        let items = used
            .iter()
            .enumerate()
            .map(|(i, (look, count, sources))| {
                swatch_descriptor(
                    i.to_string(),
                    look,
                    k.color == look.color && k.opacity == look.opacity && k.pbr == look.pbr,
                    format!("{} · {count} item(s)\n{}", look.name, sources_text(app, sources)),
                )
            })
            .collect();
        let grid = Field::accessory("used_swatches", Accessory::Swatches { items, chosen: &mut chosen, dragged: &mut dragged });
        host.show([Field::accessory(
            "in_design",
            Accessory::CountedSection { label: "In This Design", expanded: true, count: used.len(), children: vec![grid] },
        )]);
        selected_swatches(host, k, chosen, dragged, &used.iter().map(|(look, ..)| look).collect::<Vec<_>>());
    }
    // The library, by category; after All, the looks marked as favorites (#20361).
    let lib = library(app);
    let mut cats: Vec<String> = vec!["All".into(), tr!(app, "appearance.favorites").to_owned()];
    for l in &lib {
        if !cats.contains(&l.category) {
            cats.push(l.category.clone());
        }
    }
    let refs: Vec<&str> = cats.iter().map(String::as_str).collect();
    host.show([
        Field::choice("ap_cat", "Library", &mut k.category, &refs),
        Field::content("ap_search", Content::Filter { label: "Search", query: &mut k.search, placeholder: "Appearance name" })
            .target("appearance:search"),
        Field::toggle("available", tr!(app, "appearance.only_available"), &mut k.only_available),
    ]);
    let lib = if k.category == FAVORITES { favorites(app, lib, k) } else { lib };
    let want = cats.get(k.category).cloned().unwrap_or_default();
    let query = k.search.trim().to_lowercase();
    let shown: Vec<(usize, &Look)> = lib
        .iter()
        .enumerate()
        .filter(|(_, l)| matches_library_filter(l, (k.category > FAVORITES).then_some(want.as_str()), &query, k.only_available))
        .collect();
    if shown.is_empty() {
        host.show([Field::hint("appearances_empty", solidcraft_ui_text::tr_label("No matching appearances"))]);
    }
    let (mut chosen, mut dragged) = (None, None);
    let items = shown
        .iter()
        .map(|(index, look)| {
            let tip = look.preset.as_ref().map_or_else(
                || format!("{} (drag onto a body or face)", look.name),
                |p| format!("{}\n{}\n{}", look.name, p.preview_note, p.requirements.join(", ")),
            );
            swatch_descriptor(index.to_string(), look, library_swatch_picked(k, look), tip)
        })
        .collect();
    host.show([Field::accessory("library_swatches", Accessory::Swatches { items, chosen: &mut chosen, dragged: &mut dragged })]);
    selected_swatches(host, k, chosen, dragged, &lib.iter().collect::<Vec<_>>());
    // A swatch dropped on the model or the Browser.
    if let Some(look) = host.take_drop::<Look>() {
        if let Err(error) = choose_look(k, &look) {
            k.note = Some(error);
            return false;
        }
        let targets = drop_target(app, k);
        if let Some(mut p) = apply_params(&targets, &app.session, look.color, look.opacity, k.look.as_deref(), look.pbr) {
            if let Some(pbr) = look.pbr {
                p["pbr"] = json!(pbr);
            }
            if let Some(id) = &k.preset_id {
                if let Some(object) = p.as_object_mut() {
                    object.remove("name");
                }
                p["appearance"] = json!(id);
            }
            k.note = Some(match app.run("appearance.assign", p.clone()) {
                Ok(_) => {
                    k.applied = Some(p);
                    k.live = false;
                    format!("{} on {}", look.name, target_names(&targets))
                }
                Err(e) => e,
            });
        }
    }
    live_if_changed(app, k, inputs, &before);
    if let Some(n) = &k.note {
        host.show([Field::hint("appearance_status", n)]);
    }
    false
}

fn target_names(targets: &[Sel]) -> String {
    targets
        .iter()
        .map(|x| match x {
            Sel::Body { name } => name.clone(),
            Sel::Face { body, .. } => format!("a face of {body}"),
            _ => String::new(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use cad_values::Vec3;
    use solidcraft_engine::Session;
    use solidcraft_engine::doc::FeatureKind;

    use super::*;
    use crate::Services;
    use crate::dialogs::apply_commands;

    fn app() -> SolveApp {
        let mut s = solidcraft_engine_app::session();
        s.execute("solid.box", &json!({"length": 10, "width": 10, "height": 10})).unwrap();
        s.execute("solid.box", &json!({"length": 5, "width": 5, "height": 5, "corner": [20, 0, 0]})).unwrap();
        SolveApp::new(s, Services::default())
    }

    fn ap_targets(faces: bool, reference: bool) -> Ap {
        Ap {
            preset_id: None,
            only_available: false,
            local: Default::default(),
            faces,
            reference,
            curves: false,
            curve: Default::default(),
            color: [0, 0, 0],
            opacity: 1.0,
            pbr: None,
            translucent_opacity: 1.0,
            opaque_parameters: PbrParameters::default(),
            look: None,
            category: 0,
            search: String::new(),
            component: None,
            remove_override: false,
            applied: None,
            live: false,
            note: None,
        }
    }

    #[test]
    fn clicked_pbr_editor_commits_once_and_reopens_without_changing_mass() {
        let mut h = crate::scenario::Harness::new();
        h.call("ui.resize", json!({"width":1600,"height":1400}));
        h.app.run("solid.box", json!({"length":10,"width":10,"height":10})).unwrap();
        h.app.session.selection = vec![Sel::Body { name: "Body1".into() }];
        let mass = h.app.session.execute("component.properties", &json!({})).unwrap();
        let before = h.app.session.undo.len();
        h.app.start("appearance.assign");
        h.frames(3);
        h.step(&json!({"click":{"handle":"appearance:pbr"}})).unwrap();
        h.step(&json!({"widget":"Apply to selection"})).unwrap();
        assert!(h.app.session.doc.appearances.bodies["Body1"].pbr.is_some());
        assert_eq!(h.app.session.undo.len(), before + 1);
        h.step(&json!({"widget":"OK"})).unwrap();
        assert_eq!(h.app.session.undo.len(), before + 1);
        assert_eq!(h.app.session.execute("component.properties", &json!({})).unwrap(), mass);
        h.app.session.selection = vec![Sel::Body { name: "Body1".into() }];
        h.app.start("appearance.assign");
        let Kind::Appearance(k) = &h.app.dialog.as_ref().unwrap().kind else { panic!("appearance editor") };
        assert_eq!(k.pbr, Some(PbrParameters::default()));
        assert_eq!(k.opacity, 1.0);
        let params = selected_params(k, &h.app.dialog.as_ref().unwrap().inputs[0].items, &h.app.session).unwrap();
        assert_eq!(params["pbr"]["roughness"], 0.5);
    }

    #[test]
    fn appearance_applies_curve_colour_by_model_curve_entity() {
        let mut h = crate::scenario::Harness::new();
        h.app
            .run(
                "curve.line",
                json!({
                    "name": "Path",
                    "start": {"point": [0.0, 0.0, 0.0]},
                    "end": {"point": [10.0, 0.0, 0.0]},
                }),
            )
            .unwrap();
        h.app.run("select.set", json!({"items": [{"type": "model_curve", "name": "Path"}]})).unwrap();
        h.app.start("appearance.assign");
        let mut d = h.app.dialog.clone().unwrap();
        let Kind::Appearance(k) = &d.kind else { panic!("appearance editor") };
        assert!(k.curves);
        assert_eq!(d.inputs[0].items, vec![Sel::ModelCurve { name: "Path".into() }]);
        if let Kind::Appearance(k) = &mut d.kind {
            k.color = [40, 80, 200];
        }
        let cmds = apply_commands(&h.app, &d).unwrap();
        assert_eq!(cmds.len(), 1);
        assert_eq!(cmds[0].0, "curve.set_color");
        assert!(cmds[0].1["features"][0].is_u64());
        h.app.run(&cmds[0].0, cmds[0].1.clone()).unwrap();
        assert!(h.app.status.as_ref().is_none_or(|(_, _, err)| !*err));
        match &h.app.session.doc.find_feature("Path").unwrap().kind {
            FeatureKind::ModelCurve { color: Some(c), .. } => assert_eq!(*c, [40, 80, 200]),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn curve_colour_command_opens_the_appearance_dialog_for_curves() {
        let mut h = crate::scenario::Harness::new();
        h.app
            .run(
                "curve.line",
                json!({
                    "name": "Path",
                    "start": {"point": [0.0, 0.0, 0.0]},
                    "end": {"point": [10.0, 0.0, 0.0]},
                }),
            )
            .unwrap();
        h.app.run("select.set", json!({"items": [{"type": "model_curve", "name": "Path"}]})).unwrap();
        h.app.start("curve.set_color");
        let d = h.app.dialog.as_ref().expect("Appearance opens, not Create Sketch");
        assert!(matches!(&d.kind, Kind::Appearance(k) if k.curves));
    }

    #[test]
    fn model_curve_selection_uses_curve_colour_commands() {
        let mut s = Session::default();
        s.execute("curve.line", &json!({"start": {"point": [0.0, 0.0, 0.0]}, "end": {"point": [10.0, 0.0, 0.0]}})).unwrap();
        let name = s.doc.features.last().unwrap().name.clone();
        let mut a = SolveApp::new(s, Services::default());
        a.session.selection = vec![Sel::ModelCurve { name }];
        a.start("appearance.assign");
        let d = a.dialog.clone().unwrap();
        let Kind::Appearance(k) = &d.kind else { panic!("appearance editor") };
        assert!(k.curves);
        let mut d = d;
        if let Kind::Appearance(k) = &mut d.kind {
            k.color = [200, 40, 80];
        }
        let cmds = apply_commands(&a, &d).unwrap();
        assert_eq!(cmds[0].0, "curve.set_color");
        a.run(&cmds[0].0, cmds[0].1.clone()).unwrap();
        let color = match &a.session.doc.features.last().unwrap().kind {
            FeatureKind::ModelCurve { color: Some(c), .. } => *c,
            _ => panic!("colour stored on curve"),
        };
        assert_eq!(color, [200, 40, 80]);
        let Kind::Appearance(k) = &d.kind else { panic!("appearance editor") };
        let clear = clear_params(k, &d.inputs[0].items, &a.session).unwrap();
        a.run("curve.set_color", clear).unwrap();
        assert!(matches!(a.session.doc.features.last().unwrap().kind, FeatureKind::ModelCurve { color: None, .. }));
    }

    /// A sketch `S` with lines `a` and `b`; returns its id.
    fn sketch_with_two_lines(h: &mut crate::scenario::Harness) -> u64 {
        let sketch = h.app.run("sketch.create", json!({"plane": "XY", "name": "S"})).unwrap()["sketch"].as_u64().unwrap();
        h.app.run("sketch.line", json!({"points": [[0, 0], [20, 0]], "ids": ["a"]})).unwrap();
        h.app.run("sketch.line", json!({"points": [[0, 10], [20, 10]], "ids": ["b"]})).unwrap();
        h.app.run("sketch.finish", json!({})).unwrap();
        sketch
    }

    fn sketch_curve(h: &crate::scenario::Harness, sketch: u64, id: &str) -> solidcraft_engine::sketch::Curve {
        let sk = h.app.session.doc.sketch(sketch).unwrap();
        sk.curves.iter().find(|c| c.id == id).unwrap().clone()
    }

    fn curve_look(h: &crate::scenario::Harness) -> crate::curve_appearance::CurveLook {
        let Kind::Appearance(k) = &h.app.dialog.as_ref().unwrap().kind else { panic!("appearance editor") };
        assert!(k.curves, "the window is in Curves mode");
        k.curve.clone()
    }

    /// A dashed, thick sketch curve opens as Dashed and Thick, and OK with nothing changed
    /// changes nothing and adds no undo step.
    #[test]
    fn a_curve_opens_with_its_stored_look_and_ok_unchanged_sends_nothing() {
        use solidcraft_engine::sketch::{CurveLineStyle, CurveStrokeWeight};
        let mut h = crate::scenario::Harness::new();
        h.call("ui.resize", json!({"width": 1280, "height": 720}));
        let sketch = sketch_with_two_lines(&mut h);
        h.app
            .run("curve.set_color", json!({"curves": [{"sketch": sketch, "curve": "a"}], "line_style": "dashed", "stroke_weight": "thick"}))
            .unwrap();
        let stored = sketch_curve(&h, sketch, "a");
        let before = h.app.session.undo.len();
        h.app.session.selection = vec![Sel::SketchCurve { id: "a".into(), sketch: Some(sketch) }];
        h.app.start("appearance.assign");
        h.frames(3);
        let look = curve_look(&h);
        assert_eq!(look.opened.line_style, Some(Some(CurveLineStyle::Dashed)));
        assert_eq!(look.opened.stroke, Some(Some(CurveStrokeWeight::Thick)));
        assert_eq!(look.now, look.opened);
        let d = h.app.dialog.clone().unwrap();
        assert!(apply_commands(&h.app, &d).unwrap().is_empty(), "nothing changed, nothing to send");
        h.step(&json!({"click": {"handle": "dialog:ok"}})).unwrap();
        assert!(h.app.dialog.is_none());
        assert_eq!(h.app.session.undo.len(), before);
        assert_eq!(sketch_curve(&h, sketch, "a"), stored);
    }

    /// A standalone curve, a sketch curve and a curve set from the Curves folder (with its 3D
    /// curve) are styled together by one command, which one undo takes back.
    #[test]
    fn every_kind_of_curve_is_styled_in_one_step() {
        use solidcraft_engine::sketch::CurveEnds;
        let mut h = crate::scenario::Harness::new();
        h.app.run("curve.line", json!({"name": "Path", "start": {"point": [0.0, 0.0, 0.0]}, "end": {"point": [10.0, 0.0, 0.0]}})).unwrap();
        let sketch = sketch_with_two_lines(&mut h);
        let set = h.app.run("sketch.create3d", json!({"curve": true})).unwrap()["sketch"].as_u64().unwrap();
        let wire = h.app.run("sketch.line3d", json!({"points": [[0, 0, 5], [0, 10, 15]]})).unwrap()["curves"][0].as_str().unwrap().to_owned();
        h.app.run("sketch.finish", json!({})).unwrap();
        let before = h.app.session.undo.len();
        let original = h.app.session.doc.clone();
        h.app.session.selection =
            vec![Sel::ModelCurve { name: "Path".into() }, Sel::SketchCurve { id: "b".into(), sketch: Some(sketch) }, Sel::Feature { id: set }];
        h.app.start("appearance.assign");
        let mut d = h.app.dialog.clone().unwrap();
        assert_eq!(d.inputs[0].items.len(), 3, "every pick is kept");
        let Kind::Appearance(k) = &mut d.kind else { panic!("appearance editor") };
        assert!(k.curves);
        k.color = [10, 120, 60];
        k.curve.now.ends = Some(CurveEnds::Arrow);
        let cmds = apply_commands(&h.app, &d).unwrap();
        assert_eq!(cmds.len(), 1, "{cmds:?}");
        assert_eq!(cmds[0].0, "curve.set_color");
        let p = &cmds[0].1;
        assert_eq!(p["color"], json!([10, 120, 60]));
        assert_eq!(p["ends"], json!("arrow"));
        for untouched in ["line_style", "stroke_weight", "opacity", "end_points", "fit_points", "in_front"] {
            assert!(p.get(untouched).is_none(), "{untouched} was not touched: {p}");
        }
        h.app.run(&cmds[0].0, p.clone()).unwrap();
        assert_eq!(h.app.session.undo.len(), before + 1, "one step");
        match &h.app.session.doc.find_feature("Path").unwrap().kind {
            FeatureKind::ModelCurve { color, marks, .. } => assert_eq!((*color, marks.ends), (Some([10, 120, 60]), CurveEnds::Arrow)),
            other => panic!("{other:?}"),
        }
        let b = sketch_curve(&h, sketch, "b");
        assert_eq!((b.color, b.marks.ends), (Some([10, 120, 60]), CurveEnds::Arrow));
        assert_eq!(sketch_curve(&h, sketch, "a").color, None, "a curve that was not picked keeps its look");
        let w = h.app.session.doc.sketch(set).unwrap().wires.iter().find(|w| w.id == wire).unwrap().clone();
        assert_eq!((w.color, w.marks.ends), (Some([10, 120, 60]), CurveEnds::Arrow));
        h.app.run("edit.undo", json!({})).unwrap();
        assert_eq!(h.app.session.doc.find_feature("Path").unwrap().kind, original.find_feature("Path").unwrap().kind);
        assert_eq!(h.app.session.doc.sketch(sketch).unwrap(), original.sketch(sketch).unwrap());
        assert_eq!(h.app.session.doc.sketch(set).unwrap(), original.sketch(set).unwrap());
    }

    /// A helix, an intersection curve and a 3D curve picked in the view (as an included curve of
    /// its sketch) take one look together: the window keeps every pick and sends one step.
    #[test]
    fn helix_intersection_and_picked_3d_curves_are_styled_together() {
        use solidcraft_engine::sketch::CurveLineStyle;
        let mut h = crate::scenario::Harness::new();
        h.app.run("solid.box", json!({"length": 10, "width": 10, "height": 10, "corner": [0, 0, 0], "body_name": "A"})).unwrap();
        h.app.run("solid.box", json!({"length": 2, "width": 2, "height": 20, "corner": [4, 4, -5], "body_name": "B", "operation": "new"})).unwrap();
        h.app
            .run(
                "curve.helix",
                json!({"name": "Coil", "base": {"point": [30.0, 0.0, 0.0]}, "axis_point": {"point": [30.0, 0.0, 10.0]}, "radius": 4, "pitch": 5, "turns": 2}),
            )
            .unwrap();
        h.app.run("curve.intersection", json!({"name": "Meet", "entity_bodies": ["A"], "tool_bodies": ["B"]})).unwrap();
        let set = h.app.run("sketch.create3d", json!({"curve": true})).unwrap()["sketch"].as_u64().unwrap();
        let wire = h.app.run("sketch.line3d", json!({"points": [[0, 0, 5], [0, 10, 15]]})).unwrap()["curves"][0].as_str().unwrap().to_owned();
        h.app.run("sketch.finish", json!({})).unwrap();
        h.app.session.selection = vec![
            Sel::ModelCurve { name: "Coil".into() },
            Sel::ModelCurve { name: "Meet".into() },
            Sel::ExternalSketchCurve { sketch: set, id: wire.clone() },
        ];
        h.app.start("appearance.assign");
        let mut d = h.app.dialog.clone().unwrap();
        assert_eq!(d.inputs[0].items.len(), 3, "every pick is kept");
        let Kind::Appearance(k) = &mut d.kind else { panic!("appearance editor") };
        assert!(k.curves);
        k.curve.now.line_style = Some(Some(CurveLineStyle::Phantom));
        let cmds = apply_commands(&h.app, &d).unwrap();
        assert_eq!(cmds.len(), 1, "{cmds:?}");
        h.app.run(&cmds[0].0, cmds[0].1.clone()).unwrap();
        for name in ["Coil", "Meet"] {
            match &h.app.session.doc.find_feature(name).unwrap().kind {
                FeatureKind::ModelCurve { line_style, .. } => assert_eq!(*line_style, Some(CurveLineStyle::Phantom), "{name}"),
                other => panic!("{other:?}"),
            }
        }
        let w = h.app.session.doc.sketch(set).unwrap().wires.iter().find(|w| w.id == wire).unwrap().clone();
        assert_eq!(w.line_style, Some(CurveLineStyle::Phantom));
    }

    /// Picks whose looks differ show Mixed, and only what the user changes is sent.
    #[test]
    fn mixed_looks_show_mixed_and_only_a_touched_property_is_sent() {
        use solidcraft_engine::sketch::CurveStrokeWeight;
        let mut h = crate::scenario::Harness::new();
        h.call("ui.resize", json!({"width": 1280, "height": 720}));
        let sketch = sketch_with_two_lines(&mut h);
        h.app.run("curve.set_color", json!({"curves": [{"sketch": sketch, "curve": "a"}], "line_style": "dotted", "color": "#c02030"})).unwrap();
        h.app.session.selection =
            vec![Sel::SketchCurve { id: "a".into(), sketch: Some(sketch) }, Sel::SketchCurve { id: "b".into(), sketch: Some(sketch) }];
        h.app.start("appearance.assign");
        h.frames(3);
        let look = curve_look(&h);
        assert_eq!(look.opened.line_style, None, "line type is Mixed");
        assert_eq!(look.opened.color, None, "colour is Mixed");
        assert!(look.opened.mixed().contains(&"Line type"));
        let Kind::Appearance(k) = &mut h.app.dialog.as_mut().unwrap().kind else { panic!("appearance editor") };
        k.curve.now.stroke = Some(Some(CurveStrokeWeight::Pixels(4.0)));
        let d = h.app.dialog.clone().unwrap();
        let cmds = apply_commands(&h.app, &d).unwrap();
        let p = cmds.first().map(|c| c.1.clone()).unwrap_or(Value::Null);
        assert_eq!(p["stroke_weight"], json!(4.0), "{p}");
        assert!(p.get("line_style").is_none() && p.get("color").is_none(), "Mixed properties are left alone: {p}");
        h.frames(2);
        h.step(&json!({"click": {"handle": "dialog:ok"}})).unwrap();
        let (a, b) = (sketch_curve(&h, sketch, "a"), sketch_curve(&h, sketch, "b"));
        assert_eq!(a.line_style, Some(solidcraft_engine::sketch::CurveLineStyle::Dotted));
        assert_eq!(a.color, Some([0xc0, 0x20, 0x30]));
        assert_eq!(b.line_style, None);
        assert_eq!((a.stroke(), b.stroke()), (Some(CurveStrokeWeight::Pixels(4.0)), Some(CurveStrokeWeight::Pixels(4.0))));
    }

    /// A change shows on the curve at once; Cancel takes it back and OK keeps one undo step. A
    /// property's Default clears it instead of storing the default value.
    #[test]
    fn a_curve_change_previews_and_default_clears_the_property() {
        use solidcraft_engine::sketch::CurveLineStyle;
        for cancel in [true, false] {
            let mut h = crate::scenario::Harness::new();
            h.call("ui.resize", json!({"width": 1280, "height": 720}));
            let sketch = sketch_with_two_lines(&mut h);
            h.app.run("curve.set_color", json!({"curves": [{"sketch": sketch, "curve": "a"}], "line_style": "phantom"})).unwrap();
            let before = h.app.session.undo.len();
            h.app.session.selection = vec![Sel::SketchCurve { id: "a".into(), sketch: Some(sketch) }];
            h.app.start("appearance.assign");
            h.frames(3);
            let Kind::Appearance(k) = &mut h.app.dialog.as_mut().unwrap().kind else { panic!("appearance editor") };
            k.curve.now.line_style = Some(None);
            h.frames(2);
            assert_eq!(sketch_curve(&h, sketch, "a").line_style, None, "Default shows at once, as no line type of its own");
            assert_eq!(h.app.session.undo.len(), before + 1);
            h.step(&json!({"click": {"handle": if cancel { "dialog:cancel" } else { "dialog:ok" }}})).unwrap();
            assert!(h.app.dialog.is_none());
            if cancel {
                assert_eq!(h.app.session.undo.len(), before);
                assert_eq!(sketch_curve(&h, sketch, "a").line_style, Some(CurveLineStyle::Phantom));
            } else {
                assert_eq!(h.app.session.undo.len(), before + 1);
                assert_eq!(sketch_curve(&h, sketch, "a").line_style, None);
            }
        }
    }

    /// Hostile looks are refused with an error, and the curve is left as it was.
    #[test]
    fn hostile_curve_looks_are_refused() {
        let mut h = crate::scenario::Harness::new();
        let sketch = sketch_with_two_lines(&mut h);
        let stored = sketch_curve(&h, sketch, "a");
        let target = json!([{"sketch": sketch, "curve": "a"}]);
        for bad in [
            json!({"opacity": 1.5}),
            json!({"opacity": 0.0}),
            json!({"opacity": -0.2}),
            json!({"opacity": "half"}),
            json!({"stroke_weight": 40.0}),
            json!({"stroke_weight": -1.0}),
            json!({"ends": "zigzag"}),
            json!({"end_points": "yes"}),
            json!({"color": [300, 0, 0]}),
            json!({}),
        ] {
            let mut p = bad.clone();
            p["curves"] = target.clone();
            assert!(h.app.session.execute("curve.set_color", &p).is_err(), "{bad} is refused");
        }
        assert!(h.app.session.execute("curve.set_color", &json!({"curves": [{"sketch": sketch, "curve": "nope"}], "ends": "dot"})).is_err());
        assert_eq!(sketch_curve(&h, sketch, "a"), stored);
    }

    #[test]
    fn colours_parse_both_ways() {
        assert_eq!(parse_color(&json!("#0a1B2c")), Some([10, 27, 44]));
        assert_eq!(parse_color(&json!([1, 2, 3])), Some([1, 2, 3]));
        assert_eq!(parse_color(&json!([1, 2, 300])), None);
        assert_eq!(parse_color(&json!("#12345")), None);
        // The `#` may be left out (preference fields), but only one, and only hex digits follow.
        assert_eq!(parse_color(&json!(" 0a1b2c ")), Some([10, 27, 44]));
        assert_eq!(parse_color(&json!("##0a1b2c")), None);
        assert_eq!(parse_color(&json!("#+a1b2c")), None);
        assert_eq!(parse_color(&json!("#0a1b2c80")), None);
        assert_eq!(hex([10, 27, 44]), "#0a1b2c");
    }

    /// Pre-selected bodies are the objects; OK gives them the picked look.
    #[test]
    fn ok_applies_the_look_to_the_objects() {
        let mut a = app();
        a.session.selection = vec![Sel::Body { name: "Body1".into() }, Sel::Body { name: "Body2".into() }];
        a.start("appearance.assign");
        let mut d = a.dialog.clone().unwrap();
        assert_eq!(d.inputs[0].items.len(), 2);
        if let Kind::Appearance(k) = &mut d.kind {
            k.color = [196, 40, 36];
            k.look = Some("Paint - Red".into());
        }
        let c = apply_commands(&a, &d).unwrap();
        assert_eq!(c[0].0, "appearance.assign");
        assert_eq!(c[0].1["color"], "#c42824");
        assert_eq!(c[0].1["bodies"], json!(["Body1", "Body2"]));
        for (id, p) in c {
            a.run(&id, p).unwrap();
        }
        assert_eq!(a.session.doc.appearances.bodies.get("Body2").map(|l| l.color), Some([196, 40, 36]));
        let used = in_design(&mut a);
        assert_eq!(used.len(), 1);
        assert_eq!(used[0].0.color, [196, 40, 36]);
        assert_eq!(used[0].0.name, "Paint - Red");
        assert_eq!(used[0].1, 2);
    }

    /// A swatch dropped on a face in face mode targets the face; otherwise its body.
    #[test]
    fn drops_land_on_what_is_under_the_cursor() {
        let mut a = app();
        let p = Vec3::new(5.0, 5.0, 10.0);
        a.viewport.hover = Some(Hit::Face { body: "Body1".into(), index: 0, point: p });
        assert_eq!(drop_target(&a, &ap_targets(false, false)), vec![Sel::Body { name: "Body1".into() }]);
        assert_eq!(drop_target(&a, &ap_targets(true, false)), vec![Sel::Face { body: "Body1".into(), index: 0, point: p }]);
        a.viewport.hover = None;
        a.viewport.hover_bodies = vec!["Body2".into()];
        assert_eq!(drop_target(&a, &ap_targets(false, false)), vec![Sel::Body { name: "Body2".into() }]);
        let face = apply_params(&[Sel::Face { body: "Body1".into(), index: 0, point: p }], &a.session, [1, 2, 3], 0.5, None, None).unwrap();
        assert_eq!(face["faces"][0]["body"], "Body1");
        assert_eq!(face["opacity"], 0.5);
        assert!(!library(&mut a).is_empty());
    }

    #[test]
    fn face_preselection_keeps_the_face_and_remove_survives_ok() {
        let mut a = app();
        let point = Vec3::new(5.0, 5.0, 10.0);
        let selected = vec![Sel::Face { body: "Body1".into(), index: 0, point }];
        a.session.selection = selected.clone();
        a.start("appearance.assign");
        let mut d = a.dialog.clone().unwrap();
        assert_eq!(d.inputs[0].items, selected);
        let Kind::Appearance(k) = &mut d.kind else { panic!("appearance dialog") };
        assert!(k.faces);
        k.color = [10, 20, 30];
        k.opacity = 0.25;
        for (id, p) in commands(k, &d.inputs, &a.session) {
            a.run(&id, p).unwrap();
        }
        assert_eq!(a.session.doc.appearances.faces.len(), 1);
        assert!(a.session.doc.appearances.bodies.is_empty());
        a.run("appearance.assign", clear_params(k, &d.inputs[0].items, &a.session).unwrap()).unwrap();
        k.remove_override = true;
        assert!(commands(k, &d.inputs, &a.session).is_empty());
        assert!(a.session.doc.appearances.faces.is_empty());
        a.run("edit.undo", json!({})).unwrap();
        assert_eq!(a.session.doc.appearances.faces.len(), 1);
    }

    #[test]
    fn reused_design_look_preserves_transparency_and_name() {
        let mut a = app();
        a.run("appearance.assign", json!({"bodies": ["Body1"], "color": "#abcdef", "appearance": "Tinted glass", "opacity": 0.25})).unwrap();
        let used = in_design(&mut a);
        let look = &used[0].0;
        assert_eq!(look.opacity, 0.25);
        assert_eq!(look.name, "Tinted glass");
        a.session.selection = vec![Sel::Body { name: "Body1".into() }];
        a.start("appearance.assign");
        let Kind::Appearance(k) = &a.dialog.as_ref().unwrap().kind else { panic!("appearance dialog") };
        assert_eq!(k.opacity, 0.25);
        assert_eq!(k.look.as_deref(), Some("Tinted glass"));
        let p = apply_params(&[Sel::Body { name: "Body2".into() }], &a.session, look.color, look.opacity, Some(&look.name), look.pbr).unwrap();
        a.run("appearance.assign", p).unwrap();
        assert_eq!(a.session.doc.appearances.bodies.get("Body1"), a.session.doc.appearances.bodies.get("Body2"));
    }

    /// In This Design lists a physical material's look with what shows it (#14856), and a look
    /// that only shares a library look's name does not select that library swatch.
    #[test]
    fn in_this_design_lists_a_material_look_and_a_namesake_is_not_the_library_look() {
        let mut a = app();
        a.run("material.assign", json!({"bodies": ["Body1"], "material": "Brass"})).unwrap();
        let used = in_design(&mut a);
        assert_eq!(used.len(), 1);
        assert_eq!((used[0].0.name.as_str(), used[0].0.color, used[0].1), ("Brass", [208, 172, 88], 1));
        assert_eq!(used[0].2, ["material"]);
        let lib = library(&mut a).into_iter().find(|l| l.preset.is_none()).unwrap();
        a.session.selection = vec![Sel::Body { name: "Body2".into() }];
        a.start("appearance.assign");
        let Kind::Appearance(k) = &mut a.dialog.as_mut().unwrap().kind else { panic!("appearance dialog") };
        choose_look(k, &lib).unwrap();
        assert!(library_swatch_picked(k, &lib));
        k.color = [lib.color[0] ^ 0xff, lib.color[1], lib.color[2]];
        assert!(!library_swatch_picked(k, &lib), "same name, another colour");
    }

    #[test]
    fn header_chevron_folds_and_restores_appearance_inputs() {
        let mut h = crate::scenario::Harness::new();
        h.app.run("solid.box", json!({"length":10,"width":10,"height":10})).unwrap();
        h.app.session.selection = vec![Sel::Body { name: "Body1".into() }];
        h.app.start("appearance.assign");
        h.frames(3);
        let before = h.app.dialog.clone().unwrap();
        h.step(&json!({"click":{"handle":"dialog:collapse"}})).unwrap();
        assert!(h.app.dialog.as_ref().unwrap().collapsed);
        assert!(h.widget("Appearance name").is_none());
        h.step(&json!({"click":{"handle":"dialog:collapse"}})).unwrap();
        let after = h.app.dialog.as_ref().unwrap();
        assert!(!after.collapsed);
        assert_eq!(format!("{:?}", after.inputs), format!("{:?}", before.inputs));
        let (Kind::Appearance(before), Kind::Appearance(after)) = (&before.kind, &after.kind) else { panic!("appearance dialog") };
        assert_eq!(before.color, after.color);
        assert_eq!(before.opacity, after.opacity);
        assert_eq!(before.search, after.search);
    }

    #[test]
    fn real_frames_and_unchanged_apply_keep_precise_opacity() {
        let mut h = crate::scenario::Harness::new();
        h.app.run("solid.box", json!({"length":10,"width":10,"height":10})).unwrap();
        h.app.run("appearance.assign", json!({"bodies":["Body1"],"color":"#abcdef","opacity":0.123456})).unwrap();
        for cancel in [true, false] {
            h.app.session.selection = vec![Sel::Body { name: "Body1".into() }];
            h.app.start("appearance.assign");
            h.frames(3);
            let Kind::Appearance(appearance) = &h.app.dialog.as_ref().unwrap().kind else { panic!("appearance dialog") };
            assert_eq!(appearance.opacity, 0.123456);
            h.step(&json!({"key":if cancel {"Escape"} else {"Enter"}})).unwrap();
            assert!(h.app.dialog.is_none(), "{:?}", h.app.dialog);
            assert_eq!(h.app.session.doc.appearances.bodies["Body1"].opacity, 0.123456);
        }
    }

    #[test]
    fn hex_picker_preserves_precise_opacity_and_applies_alpha_without_losing_rgb_or_pbr() {
        let mut h = crate::scenario::Harness::new();
        h.app.run("solid.box", json!({"length":10,"width":10,"height":10})).unwrap();
        h.app.run("appearance.assign", json!({"bodies":["Body1"],"color":"#abcdef","opacity":0.123456,"appearance":"Named tint"})).unwrap();
        h.app.session.selection = vec![Sel::Body { name: "Body1".into() }];
        h.app.start("appearance.assign");
        h.frames(3);
        h.step(&json!({"click":{"handle":"dialog:color:Colour"}})).unwrap();
        for mode in ["Hex", "F", "U8", "Hex"] {
            h.step(&json!({"click":{"handle":format!("color:format:{mode}")}})).unwrap();
            let Kind::Appearance(k) = &h.app.dialog.as_ref().unwrap().kind else { panic!("appearance editor") };
            assert_eq!((k.color, k.opacity, k.look.as_deref()), ([171, 205, 239], 0.123456, Some("Named tint")));
        }
        let paste = |h: &mut crate::scenario::Harness, text: &str| {
            h.step(&json!({"click":{"handle":"color:hex"}})).unwrap();
            h.step(&json!({"key":"A","cmd":true,"ctrl":true})).unwrap();
            h.frame_with(vec![egui::Event::Paste(text.into())]);
        };
        for text in ["#abc", "#abcdefz0"] {
            paste(&mut h, text);
            h.frames(2);
            let Kind::Appearance(k) = &h.app.dialog.as_ref().unwrap().kind else { panic!("appearance editor") };
            assert_eq!((k.color, k.opacity, k.look.as_deref()), ([171, 205, 239], 0.123456, Some("Named tint")));
            assert!(h.widget(text).is_some(), "invalid text remains editable");
        }
        for (text, color, opacity) in [
            ("#AbCdEf", [171, 205, 239], 0.123456),
            ("#AbCdEf80", [171, 205, 239], 128.0 / 255.0),
            ("#0102fe00", [1, 2, 254], 0.0),
            ("#fE8001", [254, 128, 1], 0.0),
        ] {
            paste(&mut h, text);
            let Kind::Appearance(k) = &h.app.dialog.as_ref().unwrap().kind else { panic!("appearance editor") };
            assert_eq!((k.color, k.opacity), (color, opacity), "{text} applies immediately without premultiplying RGB");
            if text == "#AbCdEf" {
                assert_eq!(k.look.as_deref(), Some("Named tint"), "re-entering unchanged RGB is not a manual colour change");
            }
            if text.len() == 9 {
                assert!(k.look.is_none() && k.preset_id.is_none(), "an alpha-only colour edit also detaches the named look");
            }
        }
        let copy = crate::scenario::handle_at("color:copy").unwrap();
        h.frame_with(crate::test_support::pointer(copy, true));
        h.frame_with(crate::test_support::pointer(copy, false));
        assert!(
            h.output.commands.iter().any(|command| matches!(command, egui::OutputCommand::CopyText(text) if text.eq_ignore_ascii_case("#fe8001")))
        );
        let Kind::Appearance(k) = &mut h.app.dialog.as_mut().unwrap().kind else { panic!("appearance editor") };
        k.opacity = 0.25;
        h.frames(2);
        assert!(h.widget("#fe800140").is_some(), "external opacity edits synchronise the displayed Hex text");
        h.step(&json!({"click":{"handle":"dialog:color:Colour"}})).unwrap();
        h.step(&json!({"click":{"handle":"appearance:pbr"}})).unwrap();
        h.step(&json!({"click":{"handle":"dialog:color:Colour"}})).unwrap();
        paste(&mut h, "#22334480");
        let Kind::Appearance(k) = &h.app.dialog.as_ref().unwrap().kind else { panic!("appearance editor") };
        assert_eq!((k.color, k.opacity, k.pbr), ([254, 128, 1], 1.0, Some(PbrParameters::default())));
        paste(&mut h, "#223344ff");
        let Kind::Appearance(k) = &h.app.dialog.as_ref().unwrap().kind else { panic!("appearance editor") };
        assert_eq!((k.color, k.opacity, k.pbr), ([34, 51, 68], 1.0, Some(PbrParameters::default())));
    }

    #[test]
    fn immediate_apply_then_ok_has_one_undo_and_retains_precise_opacity() {
        let mut a = app();
        a.run("appearance.assign", json!({"bodies": ["Body1"], "color": "#abcdef", "opacity": 0.123456})).unwrap();
        a.session.selection = vec![Sel::Body { name: "Body1".into() }];
        a.start("appearance.assign");
        let mut d = a.dialog.clone().unwrap();
        let Kind::Appearance(k) = &mut d.kind else { panic!("appearance dialog") };
        assert_eq!(commands(k, &d.inputs, &a.session)[0].1["opacity"], json!(0.123456));
        k.color = [1, 2, 3];
        let p = selected_params(k, &d.inputs[0].items, &a.session).unwrap();
        a.run("appearance.assign", p.clone()).unwrap();
        k.applied = Some(p);
        assert!(commands(k, &d.inputs, &a.session).is_empty());
        a.run("edit.undo", json!({})).unwrap();
        let restored = a.session.doc.appearances.bodies.get("Body1").unwrap();
        assert_eq!(restored.color, [171, 205, 239]);
        assert_eq!(restored.opacity, 0.123456);
        k.opacity = 0.5;
        assert_eq!(commands(k, &d.inputs, &a.session).len(), 1, "changed look still applies on OK");
        k.opacity = 0.123456;
        d.inputs[0].items = vec![Sel::Body { name: "Body2".into() }];
        assert_eq!(commands(k, &d.inputs, &a.session).len(), 1, "changed target still applies on OK");
    }

    #[test]
    fn inventory_rows_controls_sections_and_component_mode_remain_reachable() {
        let mut h = crate::scenario::Harness::new();
        h.call("ui.resize", json!({"width":1600,"height":2000}));
        h.app.run("solid.box", json!({"length":10,"width":10,"height":10})).unwrap();
        h.app.run("appearance.assign", json!({"bodies":["Body1"],"color":"#abcdef","opacity":0.25,"appearance":"Tinted glass"})).unwrap();
        h.app.session.selection = vec![Sel::Body { name: "Body1".into() }];
        h.app.start("appearance.assign");
        h.frames(5);
        for handle in [
            "dialog:Bodies",
            "dialog:clear:Bodies",
            "dialog:Apply To",
            "dialog:color:Colour",
            "dialog:slider:Opacity",
            "appearance:pbr",
            "appearance:search",
            "dialog:section:Local library",
            "dialog:section:In This Design",
            "dialog:Library",
            "dialog:button::Apply to selection",
            "dialog:button::Remove override",
            "library:export",
            "dialog:ok",
            "dialog:cancel",
            "dialog:collapse",
        ] {
            assert!(crate::scenario::handle_at(handle).is_some(), "missing {handle}");
        }
        for label in ["Bodies", "Apply To", "Colour", "Opacity", "Surface response", "Library", "Search"] {
            assert!(crate::scenario::rect_of(&format!("dialog:row:{label}")).is_some(), "missing row {label}");
        }
        // Apply To says what the selection below it takes, so it comes first (#29019).
        let top = |label: &str| crate::scenario::rect_of(&format!("dialog:row:{label}")).unwrap().min.y;
        assert!(top("Apply To") < top("Bodies"), "Apply To sits above the selection it changes");
        h.step(&json!({"click":{"handle":"dialog:Apply To"}})).unwrap();
        h.frames(2);
        for option in ["Bodies", "Faces", "Reference geometry"] {
            assert!(crate::scenario::handle_at(&format!("dialog:Apply To:{option}")).is_some());
        }
        let body_picks = h.app.dialog.as_ref().unwrap().inputs[0].items.clone();
        h.step(&json!({"click":{"handle":"dialog:Apply To:Faces"}})).unwrap();
        h.frames(2);
        let faces = &h.app.dialog.as_ref().unwrap().inputs[0];
        assert_eq!(faces.label, "Faces");
        assert!(faces.multi && faces.items.is_empty());
        h.step(&json!({"click":{"handle":"dialog:Apply To"}})).unwrap();
        h.step(&json!({"click":{"handle":"dialog:Apply To:Bodies"}})).unwrap();
        assert_eq!(h.app.dialog.as_ref().unwrap().inputs[0].items, body_picks);
        h.step(&json!({"click":{"handle":"appearance:pbr"}})).unwrap();
        for handle in ["appearance:metallic", "appearance:roughness", "appearance:ior"] {
            assert!(crate::scenario::handle_at(handle).is_some(), "missing {handle}");
        }
        let Kind::Appearance(k) = &mut h.app.dialog.as_mut().unwrap().kind else { panic!("Appearance") };
        k.component = Some("Example component".into());
        k.note = Some("Appearance applied".into());
        h.frames(4);
        assert!(h.widget("Appearance applied").is_some());
        assert!(crate::scenario::handle_at("dialog:button::Select bodies or faces instead").is_some());
        assert!(crate::scenario::handle_at("dialog:cell:Component: Example component").is_some());
        h.step(&json!({"widget":"Select bodies or faces instead"})).unwrap();
        assert!(crate::scenario::handle_at("dialog:Apply To").is_some());
        h.step(&json!({"click":{"handle":"dialog:clear:Bodies"}})).unwrap();
        assert!(h.app.dialog.as_ref().unwrap().inputs[0].items.is_empty());
        h.step(&json!({"click":{"handle":"dialog:color:Colour"}})).unwrap();
        h.frames(3);
        for handle in [
            "color:format:U8",
            "color:format:F",
            "color:copy",
            "color:channel:R",
            "color:channel:G",
            "color:channel:B",
            "color:sv",
            "color:hue",
            "color:current",
        ] {
            assert!(crate::scenario::handle_at(handle).is_some(), "missing {handle}");
        }
    }
    #[test]
    fn reference_geometry_mode_assigns_construction_plane_colours() {
        let mut h = crate::scenario::Harness::new();
        h.app.run("construct.plane.offset", json!({"base": "XY", "offset": 5, "name": "TintPlane"})).unwrap();
        let plane_id = h.app.session.doc.find_feature("TintPlane").map(|f| f.id);
        h.app.session.selection = vec![Sel::Plane { name: "TintPlane".into(), feature: plane_id }];
        h.app.start("appearance.assign");
        let Kind::Appearance(k) = &h.app.dialog.as_ref().unwrap().kind else { panic!("appearance") };
        assert!(k.reference);
        assert_eq!(h.app.dialog.as_ref().unwrap().inputs[0].label, "Reference geometry");
        let mut d = h.app.dialog.clone().unwrap();
        if let Kind::Appearance(k) = &mut d.kind {
            k.color = [51, 102, 204];
            k.opacity = 0.4;
        }
        let cmds = apply_commands(&h.app, &d).unwrap();
        assert_eq!(cmds[0].0, "appearance.assign");
        assert_eq!(cmds[0].1["planes"], json!(["TintPlane"]));
        h.app.run(&cmds[0].0, cmds[0].1.clone()).unwrap();
        let plane = h.app.session.doc.appearances.construction.get("TintPlane").unwrap();
        let solidcraft_engine::doc::appearance::ConstructionItemAppearance::Plane(look) = plane else {
            panic!("plane override");
        };
        assert_eq!(look.fill.color, [51, 102, 204]);
        assert!((look.fill.opacity - 0.4).abs() < 1e-9);
    }

    fn pack_entry(available: bool) -> Value {
        json!({"id":"starter.wood.test-preview","name":"Uniform wood preview","category":"Wood","color":[110,76,50],"opacity":1.0,
            "pbr":{"metallic":0.0,"roughness":0.6,"dielectric_ior":1.5},"available":available,
            "requirements":["opaque_pbr"],"preview_note":"Uniform color preview; no grain maps."})
    }

    #[test]
    fn pack_ui_filter_and_selection_keep_exact_id_and_explicit_preview_note() {
        let mut app = app();
        app.start("appearance.assign");
        let Kind::Appearance(k) = &mut app.dialog.as_mut().unwrap().kind else { panic!("appearance editor") };
        let look = library_look(&pack_entry(true)).unwrap();
        assert!(matches_library_filter(&look, Some("Wood"), "uniform", true));
        assert!(matches_library_filter(&look, None, "starter.wood", true));
        assert!(!matches_library_filter(&look, Some("Metal"), "", false));
        choose_look(k, &look).unwrap();
        assert_eq!(k.look.as_deref(), Some("Uniform wood preview"));
        assert!(k.note.as_ref().unwrap().contains("no grain maps"));
        let params = selected_params(k, &[Sel::Body { name: "Body1".into() }], &app.session).unwrap();
        assert_eq!(params["appearance"], "starter.wood.test-preview");
        assert_eq!(params["opacity"], 1.0);
        assert_eq!(params["pbr"]["roughness"], 0.6);
    }

    #[test]
    fn unavailable_pack_recipe_refuses_before_editor_document_or_history_mutation() {
        let mut app = app();
        app.start("appearance.assign");
        let doc = app.session.doc.clone();
        let history = (app.session.undo.len(), app.session.redo.len(), app.session.is_dirty());
        let Kind::Appearance(k) = &mut app.dialog.as_mut().unwrap().kind else { panic!("appearance editor") };
        let before = format!("{k:?}");
        let mut value = pack_entry(false);
        value["id"] = json!("starter.glass.test-recipe");
        value["requirements"] = json!(["refraction", "certified_thin_or_closed"]);
        value["preview_note"] = json!("Requires certified glass transport; alpha is not refraction.");
        let look = library_look(&value).unwrap();
        assert!(choose_look(k, &look).unwrap_err().contains("certified_thin_or_closed"));
        assert_eq!(format!("{k:?}"), before);
        assert!(!matches_library_filter(&look, None, "", true));
        assert!(matches_library_filter(&look, None, "", false));
        assert!(std::sync::Arc::ptr_eq(&doc, &app.session.doc));
        assert_eq!(history, (app.session.undo.len(), app.session.redo.len(), app.session.is_dirty()));
        let mut invalid = pack_entry(true);
        invalid.as_object_mut().unwrap().remove("available");
        assert!(library_look(&invalid).is_none(), "pack metadata cannot silently become a legacy look");
        value["available"] = json!(true);
        assert!(choose_look(k, &library_look(&value).unwrap()).is_err(), "unsupported optical requirements cannot masquerade as an opaque preset");
    }

    #[test]
    fn actual_opaque_pack_ui_selection_applies_once_and_undo_preserves_physics() {
        let mut app = app();
        let look = library(&mut app)
            .into_iter()
            .find(|look| look.preset.as_ref().is_some_and(|p| p.available && p.id.starts_with("starter.metal.")))
            .expect("opaque pack entry");
        app.session.selection = vec![Sel::Body { name: "Body1".into() }];
        let physical = app.session.execute("component.properties", &json!({})).unwrap();
        let before = app.session.undo.len();
        app.start("appearance.assign");
        let mut dialog = app.dialog.clone().unwrap();
        let Kind::Appearance(k) = &mut dialog.kind else { panic!("appearance editor") };
        choose_look(k, &look).unwrap();
        let params = selected_params(k, &dialog.inputs[0].items, &app.session).unwrap();
        assert_eq!(params["appearance"], look.preset.as_ref().unwrap().id);
        app.run("appearance.assign", params.clone()).unwrap();
        k.applied = Some(params);
        assert!(commands(k, &dialog.inputs, &app.session).is_empty(), "OK must not duplicate immediate Apply");
        assert_eq!(app.session.undo.len(), before + 1);
        assert_eq!(app.session.execute("component.properties", &json!({})).unwrap(), physical);
        app.run("edit.undo", json!({})).unwrap();
        assert!(!app.session.doc.appearances.bodies.contains_key("Body1"));
        assert_eq!(app.session.execute("component.properties", &json!({})).unwrap(), physical);
    }

    #[test]
    fn actual_pack_provider_all_ids_requirements_and_disabled_glass_survive_ui_parsing() {
        use solidcraft_engine::doc::appearance_pack::STARTER_PACK;
        let mut app = app();
        let looks = library(&mut app);
        for preset in STARTER_PACK {
            let matching: Vec<_> = looks.iter().filter(|look| look.preset.as_ref().is_some_and(|p| p.id == preset.id)).collect();
            assert_eq!(matching.len(), 1, "actual provider entry missing from UI: {}", preset.id);
            let look = matching[0];
            let metadata = look.preset.as_ref().unwrap();
            assert_eq!(metadata.preview_note, preset.preview_note);
            assert_eq!(serde_json::to_value(&metadata.requirements).unwrap(), serde_json::to_value(preset.requirements).unwrap());
            assert_eq!(preset_available(look), preset.is_opaque());
        }
        let pack: Vec<_> = looks.iter().filter(|look| look.preset.is_some()).collect();
        assert!(pack.len() >= 40);
        assert!(pack.iter().filter(|look| preset_available(look)).count() >= 34);
        assert!(pack.iter().filter(|look| !preset_available(look)).count() >= 6);
        for &(name, color, opacity) in solidcraft_engine::doc::appearance::LIBRARY {
            let look = looks.iter().find(|look| look.name == name).unwrap();
            assert_eq!((look.color, look.opacity, look.pbr, look.preset.as_ref()), (color, opacity, None, None));
        }
        // The six published finishes remain independent of starter metadata.
        for &(name, color, metallic, roughness) in solidcraft_engine::doc::appearance::OPAQUE_FINISHES {
            let matching: Vec<_> = looks.iter().filter(|look| look.name == name).collect();
            assert_eq!(matching.len(), 1);
            let look = matching[0];
            assert_eq!(look.color, color);
            assert_eq!(look.opacity, 1.0);
            assert_eq!(look.pbr, Some(PbrParameters::new(metallic, roughness, 1.5).unwrap()));
            assert!(look.preset.is_none() && preset_available(look));
        }
        assert!(!looks.is_empty());
        let mut names = std::collections::BTreeSet::new();
        assert!(looks.iter().all(|look| names.insert(look.name.to_ascii_lowercase())));
        assert!(looks.iter().filter(|look| preset_available(look)).count() >= 60);
        assert!(looks.iter().filter(|look| preset_available(look) && look.opacity == 1.0).count() >= 58);
        assert!(looks.iter().filter(|look| look.opacity != 1.0).count() >= 2);
    }

    #[test]
    fn manual_edit_of_selected_or_reopened_pack_look_does_not_resolve_preset_again() {
        use solidcraft_engine::doc::appearance_pack::STARTER_PACK;
        for reopened in [false, true] {
            let mut app = app();
            let preset = STARTER_PACK.iter().find(|p| p.is_opaque()).unwrap();
            app.run("appearance.assign", json!({"bodies":["Body1"],"appearance":preset.id})).unwrap();
            app.session.selection = vec![Sel::Body { name: "Body1".into() }];
            app.start("appearance.assign");
            let mut dialog = app.dialog.clone().unwrap();
            let Kind::Appearance(k) = &mut dialog.kind else { panic!("appearance editor") };
            if !reopened {
                k.preset_id = Some(preset.id.into());
            }
            assert_eq!(k.look.as_deref(), Some(preset.name));
            detach_preset(k);
            k.pbr = None;
            k.opacity = 0.5;
            let params = selected_params(k, &dialog.inputs[0].items, &app.session).unwrap();
            assert!(params.get("appearance").is_none());
            app.run("appearance.assign", params).unwrap();
            let result = app.session.doc.appearances.bodies.get("Body1").unwrap();
            assert!(result.pbr.is_none());
            assert_eq!(result.opacity, 0.5);
        }
    }

    #[test]
    fn manual_edit_of_published_finish_keeps_scalar_override_after_selection_and_editor_reopen() {
        for &(name, ..) in solidcraft_engine::doc::appearance::OPAQUE_FINISHES {
            for reopened in [false, true] {
                let mut app = app();
                let look = library(&mut app).into_iter().find(|look| look.name == name).unwrap();
                app.run("appearance.assign", json!({"bodies":["Body1"],"appearance":name})).unwrap();
                let physical = app.session.execute("component.properties", &json!({})).unwrap();
                app.session.selection = vec![Sel::Body { name: "Body1".into() }];
                app.start("appearance.assign");
                let mut dialog = app.dialog.clone().unwrap();
                let Kind::Appearance(k) = &mut dialog.kind else { panic!("appearance editor") };
                if !reopened {
                    choose_look(k, &look).unwrap();
                }
                assert_eq!(k.look.as_deref(), Some(name));
                assert!(k.pbr.is_some() && k.preset_id.is_none());
                detach_preset(k);
                assert_eq!(k.look.as_deref(), Some(name));
                assert!(k.preset_id.is_none());
                k.pbr = None;
                k.opacity = 0.5;
                let params = selected_params(k, &dialog.inputs[0].items, &app.session).unwrap();
                assert_eq!(params["name"], name);
                assert!(params.get("color").is_some());
                let undo = app.session.undo.len();
                app.run("appearance.assign", params).unwrap();
                let result = app.session.doc.appearances.bodies.get("Body1").unwrap();
                assert_eq!(result.name, name);
                assert!(result.pbr.is_none());
                assert_eq!(result.opacity, 0.5);
                assert_eq!(app.session.undo.len(), undo + 1);
                assert_eq!(app.session.execute("component.properties", &json!({})).unwrap(), physical);
            }
        }
    }
    /// MEJ-48: a colour touched in the dialog shows on the picked bodies or faces at once, without
    /// the selection's blue over it; Cancel takes it back and OK leaves one undo step.
    #[test]
    fn a_colour_touched_shows_on_the_picked_objects_and_cancel_or_ok_is_one_step() {
        let point = Vec3::new(5.0, 5.0, 10.0);
        for faces in [false, true] {
            for how in ["Escape", "dialog:cancel", "dialog:ok"] {
                let cancel = how != "dialog:ok";
                let mut h = crate::scenario::Harness::new();
                h.call("ui.resize", json!({"width":1600,"height":1400}));
                h.app.run("solid.box", json!({"length":10,"width":10,"height":10})).unwrap();
                h.app.session.selection =
                    vec![if faces { Sel::Face { body: "Body1".into(), index: 0, point } } else { Sel::Body { name: "Body1".into() } }];
                let before = h.app.session.undo.len();
                h.app.start("appearance.assign");
                h.frames(3);
                let Kind::Appearance(k) = &mut h.app.dialog.as_mut().unwrap().kind else { panic!("appearance editor") };
                k.search = "starter.metal.gold-warm".into();
                h.frames(3);
                h.step(&json!({"click":{"handle":"appearance:preset:starter.metal.gold-warm"}})).unwrap();
                let doc = &h.app.session.doc;
                let pbr = |d: &solidcraft_engine::doc::Document| {
                    if faces { d.appearances.faces.last().map(|f| f.look.pbr) } else { d.appearances.bodies.get("Body1").map(|l| l.pbr) }
                };
                assert!(pbr(doc).flatten().is_some(), "faces={faces}: the swatch shows on the object before OK");
                // A second change replaces the first one.
                h.step(&json!({"click":{"handle":"appearance:pbr"}})).unwrap();
                assert_eq!(pbr(&h.app.session.doc), Some(None), "faces={faces}: the second change shows too");
                assert_eq!(h.app.session.undo.len(), before + 1, "two changes, one undo step");
                assert!(h.app.highlighted().is_empty(), "no blue over the previewed colour");
                if how == "Escape" {
                    h.step(&json!({"key":"Escape"})).unwrap();
                } else {
                    h.step(&json!({"click":{"handle":how}})).unwrap();
                }
                assert!(h.app.dialog.is_none());
                if cancel {
                    assert_eq!(h.app.session.undo.len(), before, "Cancel takes it back");
                    assert!(h.app.session.doc.appearances.bodies.is_empty() && h.app.session.doc.appearances.faces.is_empty());
                } else {
                    assert_eq!(h.app.session.undo.len(), before + 1, "OK adds no second step");
                }
            }
        }
    }

    #[test]
    fn clicked_starter_swatch_applies_once_and_disabled_glass_cannot_replace_it() {
        let mut h = crate::scenario::Harness::new();
        h.call("ui.resize", json!({"width":1600,"height":1400}));
        h.app.run("solid.box", json!({"length":10,"width":10,"height":10})).unwrap();
        h.app.session.selection = vec![Sel::Body { name: "Body1".into() }];
        let mass = h.app.session.execute("component.properties", &json!({})).unwrap();
        let before = h.app.session.undo.len();
        h.app.start("appearance.assign");
        let Kind::Appearance(k) = &mut h.app.dialog.as_mut().unwrap().kind else { panic!("appearance editor") };
        k.search = "starter.metal.gold-warm".into();
        h.frames(3);
        h.step(&json!({"click":{"handle":"appearance:preset:starter.metal.gold-warm"}})).unwrap();
        h.step(&json!({"widget":"Apply to selection"})).unwrap();
        assert_eq!(h.app.session.doc.appearances.bodies["Body1"].name, "Metal - Warm Reflective Gold");
        assert_eq!(h.app.session.doc.appearances.bodies["Body1"].pbr.unwrap().metallic(), 1.0);
        assert_eq!(h.app.session.undo.len(), before + 1);
        let Kind::Appearance(k) = &mut h.app.dialog.as_mut().unwrap().kind else { panic!("appearance editor") };
        k.search = "starter.glass.clear-soda-lime".into();
        let selected = (k.preset_id.clone(), k.color, k.opacity, k.pbr);
        h.frames(3);
        h.step(&json!({"click":{"handle":"appearance:preset:starter.glass.clear-soda-lime"}})).unwrap();
        let Kind::Appearance(k) = &h.app.dialog.as_ref().unwrap().kind else { panic!("appearance editor") };
        assert_eq!((k.preset_id.clone(), k.color, k.opacity, k.pbr), selected);
        h.step(&json!({"widget":"OK"})).unwrap();
        assert_eq!(h.app.session.undo.len(), before + 1);
        assert_eq!(h.app.session.execute("component.properties", &json!({})).unwrap(), mass);
    }

    #[test]
    fn selectable_library_entries_exclude_unavailable_starter_glass_recipes() {
        let mut h = crate::scenario::Harness::new();
        let listed = h.app.session.execute("appearance.library", &json!({})).unwrap();
        let rows = listed["appearances"].as_array().unwrap();
        let available = rows.iter().filter(|row| row.get("available").and_then(Value::as_bool) != Some(false)).count();
        let selectable: Vec<_> = library(&mut h.app).into_iter().filter(preset_available).collect();
        assert_eq!(selectable.len(), available);
        for preset in solidcraft_engine::doc::appearance_pack::STARTER_PACK {
            assert_eq!(selectable.iter().any(|look| look.name == preset.name), preset.is_opaque());
        }
    }

    #[test]
    fn applying_and_clearing_owned_recipe_labels_never_resolves_the_recipe() {
        let mut h = crate::scenario::Harness::new();
        h.app.run("solid.box", json!({"body_name":"Owned","length":10,"width":10,"height":10})).unwrap();
        for name in ["starter.glass.clear-soda-lime", "Glass Recipe - Low Iron Clear", "Metal - Warm Reflective Gold"] {
            h.app.run("appearance.assign", json!({"bodies":["Owned"],"name":name,"color":[31,61,91],"pbr":null})).unwrap();
            let original = h.app.session.doc.appearances.bodies["Owned"].clone();
            h.app.session.selection = vec![Sel::Body { name: "Owned".into() }];
            h.app.start("appearance.assign");
            let dialog = h.app.dialog.as_ref().unwrap();
            let Kind::Appearance(state) = &dialog.kind else { panic!("appearance editor expected") };
            let params = selected_params(state, &dialog.inputs[0].items, &h.app.session).unwrap();
            let clear = clear_params(state, &dialog.inputs[0].items, &h.app.session).unwrap();
            assert_eq!(params["name"], name);
            assert!(params.get("appearance").is_none());
            assert_eq!(params["pbr"], Value::Null);
            h.app.run("appearance.assign", params).unwrap();
            assert_eq!(h.app.session.doc.appearances.bodies["Owned"], original);
            assert!(clear.get("name").is_none() && clear.get("appearance").is_none());
            h.app.run("appearance.assign", clear).unwrap();
            assert!(!h.app.session.doc.appearances.bodies.contains_key("Owned"));
        }
    }

    #[test]
    fn dropped_scalar_and_pbr_requests_match_ok_without_an_extra_undo() {
        for response in [None, Some(PbrParameters::new(0.7, 0.25, 1.5).unwrap())] {
            let mut a = app();
            a.session.selection = vec![Sel::Body { name: "Body1".into() }];
            a.start("appearance.assign");
            let mut dialog = a.dialog.clone().unwrap();
            let Kind::Appearance(state) = &mut dialog.kind else { panic!("appearance editor") };
            state.look = Some("Owned swatch".into());
            state.color = [31, 61, 91];
            state.opacity = 1.0;
            state.pbr = response;
            let params = apply_params(&dialog.inputs[0].items, &a.session, state.color, state.opacity, state.look.as_deref(), state.pbr).unwrap();
            assert!(params.get("pbr").is_some(), "the complete owned response is explicit");
            assert_eq!(params["pbr"], json!(response));
            let original = a.session.doc.clone();
            let undo = a.session.undo.len();
            a.run("appearance.assign", params.clone()).unwrap();
            state.applied = Some(params);
            assert_eq!(a.session.undo.len(), undo + 1);
            assert!(commands(state, &dialog.inputs, &a.session).is_empty(), "OK after a drop is not another edit");
            a.run("edit.undo", json!({})).unwrap();
            assert_eq!(a.session.doc, original);
        }
    }
}
