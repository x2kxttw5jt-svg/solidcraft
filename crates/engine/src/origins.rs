//! The reference geometry of an exact assembly placement, without timeline features.

use cad_values::{Plane, Vec3};
use solidcraft_doc::FeatureKind;
use solidcraft_doc::construct::{ConstructGeom, DatumItem, DatumRef, DatumSource};

use crate::Session;

pub const ITEMS: [&str; 7] = ["O", "X", "Y", "Z", "XY", "XZ", "YZ"];
pub const MAX_SHOWN: usize = 10_000;

/// A component Origin folder uses the same scope as its Bodies and Sketches folders.
pub fn folder(path: &[u64]) -> String {
    format!("{}/origin", Session::folder_scope(path))
}

/// Parse a bounded, canonical placement folder key. The design's origin has its own controls.
pub fn folder_path(key: &str) -> Option<Vec<u64>> {
    if key.len() > 2048 {
        return None;
    }
    let ids = key.strip_prefix("o:")?.strip_suffix("/origin")?;
    if ids.is_empty() || ids.split('/').count() > 64 {
        return None;
    }
    ids.split('/').map(|id| id.parse::<u64>().ok().filter(|n| *n != 0 && n.to_string() == id)).collect()
}

/// A coordinate system's Origin folder, as the Browser keys it: its placement's scope, then
/// `cs:` and its feature id (`c0/cs:17`, `o:2/cs:17`). It lists the same seven items as a
/// placement's Origin folder, and is shown and hidden the same way.
pub fn frame_folder(path: &[u64], feature: u64) -> String {
    format!("{}/cs:{feature}", Session::folder_scope(path))
}

/// Parse a bounded, canonical coordinate system folder key into its placement path (empty for
/// the design's own) and its feature id.
pub fn frame_folder_path(key: &str) -> Option<(Vec<u64>, u64)> {
    if key.len() > 2048 {
        return None;
    }
    let canonical = |id: &str| id.parse::<u64>().ok().filter(|n| *n != 0 && n.to_string() == id);
    let (scope, feature) = key.rsplit_once("/cs:")?;
    let feature = canonical(feature)?;
    if scope == "c0" {
        return Some((Vec::new(), feature));
    }
    let ids = scope.strip_prefix("o:")?;
    if ids.is_empty() || ids.split('/').count() > 64 {
        return None;
    }
    Some((ids.split('/').map(canonical).collect::<Option<Vec<_>>>()?, feature))
}

/// The coordinate system an item key belongs to (`cs:17/XY`, `o:2/cs:17/XY`), as its placement
/// path and feature id. `None` for an origin item and for anything that is no datum key.
pub fn frame_of_item(name: &str) -> Option<(Vec<u64>, u64)> {
    match DatumRef::parse_key(name)? {
        DatumRef { path, source: DatumSource::Frame(feature), .. } => Some((path, feature)),
        _ => None,
    }
}

/// An item key carries the complete path: a shared child in two parents has two origins. The
/// item reads the way the document's datum grammar parses it — case-insensitively, answered in
/// the canonical spelling (`yz` answers `YZ`) — so a resolver that takes a key in any spelling
/// and one that matches the stored spelling agree about what a key names, and a key no datum
/// grammar accepts is no datum anywhere (#7313).
pub fn item(name: &str) -> Option<(Vec<u64>, &'static str)> {
    // A coordinate system's items are listed, shown and picked as an origin's are: the same seven
    // names under their own keys (`cs:17/XY`).
    if let Some((path, _)) = frame_of_item(name) {
        return DatumRef::parse_key(name).map(|d| (path, d.item.name()));
    }
    let (key, item) = name.rsplit_once('/')?;
    let item = ITEMS.iter().find(|known| known.eq_ignore_ascii_case(item))?;
    Some((folder_path(key)?, *item))
}

/// The Browser key of a placement's origin item: the folder path, then the item
/// (`o:2/origin/XY`). Resolvers and the saved visibility speak these keys.
pub fn key(path: &[u64], item: &str) -> String {
    format!("{}/{item}", folder(path))
}

/// The datum an item key names, by the document's shared datum grammar: `o:<ids>/origin/<item>`,
/// or a coordinate system's `cs:<id>/<item>`, with its strict bounds. Resolvers save it, so the
/// reference follows the placement or the coordinate system.
pub fn datum(name: &str) -> Option<DatumRef> {
    DatumRef::parse_key(name)
}

impl Session {
    /// Resolve a Browser pick even when its origin is hidden. Includes pending placement moves.
    pub fn origin_geometry(&self, name: &str) -> Option<ConstructGeom> {
        let d = datum(name)?;
        match d.source {
            DatumSource::Origin => {
                let placement = self.occurrence_placement(&d.path).ok()?;
                Some(d.item.geom().placed(&placement.world))
            }
            DatumSource::Frame(feature) => self.frame_item_geometry(&d.path, feature, d.item, false),
        }
    }

    /// An item of coordinate system `feature`, seen through the placement `path` (empty for the
    /// design's own), where the model has it now: the frame it was evaluated to, moved by its
    /// placement. `shown` reads the placement as the view shows it (a drag in progress).
    /// `None` when the feature is no coordinate system of that placement, is suppressed, or has
    /// not been evaluated.
    fn frame_item_geometry(&self, path: &[u64], feature: u64, item: DatumItem, shown: bool) -> Option<ConstructGeom> {
        let f = self.doc.feature(feature).filter(|f| matches!(f.kind, FeatureKind::CoordinateSystem { .. }) && !f.suppressed)?;
        let world = if path.is_empty() {
            (f.component == 0).then_some(solidcraft_doc::IDENTITY)?
        } else {
            let placement = if shown { self.shown_occurrence_placement(path) } else { self.occurrence_placement(path) }.ok()?;
            (placement.component == f.component).then_some(placement.world)?
        };
        let local = self.model.state().frame_of(feature)?;
        Some(item.geom().placed(&solidcraft_doc::mat_mul(&world, &local)))
    }

    /// The plane a component origin key names, placed where its component now stands:
    /// `None` for the axes and the point, and for a key whose placement is gone.
    pub fn origin_plane(&self, name: &str) -> Option<Plane> {
        match self.origin_geometry(name)? {
            ConstructGeom::Plane(p) => Some(p),
            _ => None,
        }
    }

    /// The axis a component origin key names, placed where its component now stands:
    /// `None` for the planes and the point, and for a key whose placement is gone.
    pub fn origin_axis(&self, name: &str) -> Option<(Vec3, Vec3)> {
        match self.origin_geometry(name)? {
            ConstructGeom::Axis { origin, dir } => Some((origin, dir)),
            _ => None,
        }
    }

    /// The point a component origin key names, placed where its component now stands:
    /// `None` for the planes and axes, and for a key whose placement is gone.
    pub fn origin_point(&self, name: &str) -> Option<Vec3> {
        match self.origin_geometry(name)? {
            ConstructGeom::Point(p) => Some(p),
            _ => None,
        }
    }

    /// Reference geometry explicitly shown by the user. No assembly expansion on every frame.
    pub fn shown_component_origins(&self) -> Vec<(String, ConstructGeom)> {
        let mut out = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for path in self.visibility.shown_component_origins.iter().take(MAX_SHOWN) {
            if path.is_empty() || path.len() > 64 || !seen.insert(path) || !self.occurrence_visible(path) {
                continue;
            }
            let Ok(placement) = self.shown_occurrence_placement(path) else { continue };
            for item in ITEMS {
                let name = key(path, item);
                if !self.visibility.hidden_origin.contains(&name)
                    && let Some(geom) = DatumItem::parse(item).map(|d| d.geom())
                {
                    out.push((name, geom.placed(&placement.world)));
                }
            }
        }
        // A shown coordinate system's items, listed the same way.
        let mut seen = std::collections::BTreeSet::new();
        for (path, feature) in self.visibility.shown_frames.iter().take(MAX_SHOWN) {
            if !seen.insert((path, feature)) || !self.frame_shown(path, *feature) {
                continue;
            }
            for item in ITEMS.iter().filter_map(|i| DatumItem::parse(i)) {
                let name = DatumRef::frame(path.clone(), *feature, item).key();
                if !self.visibility.hidden_origin.contains(&name)
                    && let Some(geom) = self.frame_item_geometry(path, *feature, item, true)
                {
                    out.push((name, geom));
                }
            }
        }
        out
    }

    /// Whether coordinate system `feature` of placement `path` has its Origin folder shown, and
    /// can show it: it exists unsuppressed and its placement is in the world.
    pub fn frame_shown(&self, path: &[u64], feature: u64) -> bool {
        self.visibility.shown_frames.iter().any(|(p, f)| p == path && *f == feature)
            && self.doc.feature(feature).is_some_and(|f| !f.suppressed && matches!(f.kind, FeatureKind::CoordinateSystem { .. }))
            && (path.is_empty() || self.occurrence_visible(path))
    }
}
