//! Reference-geometry (`appearance.assign` planes, axes and points) name checks and overrides.

use solidcraft_doc::FeatureKind;
use solidcraft_doc::appearance::{ConstructionAppearanceKind, ConstructionItemAppearance, ConstructionPlaneAppearance, Look};

use crate::Session;

const ROOT_PLANES: [&str; 3] = ["XY", "XZ", "YZ"];
const ROOT_AXES: [&str; 3] = ["X", "Y", "Z"];

pub(crate) fn plane_kind(s: &Session, name: &str) -> Option<ConstructionAppearanceKind> {
    if ROOT_PLANES.contains(&name) || s.origin_plane(name).is_some() {
        return Some(ConstructionAppearanceKind::Plane);
    }
    s.doc
        .find_feature(name)
        .filter(|f| matches!(f.kind, FeatureKind::ConstructionPlane { .. }))
        .map(|_| ConstructionAppearanceKind::Plane)
        .or_else(|| {
            crate::view::construction_planes(s)
                .into_iter()
                .any(|(_, n, _)| n == name)
                .then_some(ConstructionAppearanceKind::Plane)
        })
}

pub(crate) fn axis_kind(s: &Session, name: &str) -> Option<ConstructionAppearanceKind> {
    if ROOT_AXES.contains(&name) {
        return Some(ConstructionAppearanceKind::Axis);
    }
    if s.origin_geometry(name).is_some_and(|g| matches!(g, solidcraft_doc::construct::ConstructGeom::Axis { .. })) {
        return Some(ConstructionAppearanceKind::Axis);
    }
    s.doc
        .find_feature(name)
        .filter(|f| matches!(f.kind, FeatureKind::ConstructionAxis { .. }))
        .map(|_| ConstructionAppearanceKind::Axis)
        .or_else(|| {
            crate::view::construction_axes(s)
                .into_iter()
                .any(|(_, n, _, _)| n == name)
                .then_some(ConstructionAppearanceKind::Axis)
        })
}

pub(crate) fn coordinate_system_kind(s: &Session, name: &str) -> Option<()> {
    s.doc
        .find_feature(name)
        .filter(|f| matches!(f.kind, FeatureKind::CoordinateSystem { .. }))
        .map(|_| ())
}

pub(crate) fn point_kind(s: &Session, name: &str) -> Option<ConstructionAppearanceKind> {
    if name == "O" {
        return Some(ConstructionAppearanceKind::Point);
    }
    if s.origin_geometry(name).is_some_and(|g| matches!(g, solidcraft_doc::construct::ConstructGeom::Point(_))) {
        return Some(ConstructionAppearanceKind::Point);
    }
    s.doc
        .find_feature(name)
        .filter(|f| matches!(f.kind, FeatureKind::ConstructionPoint { .. }))
        .map(|_| ConstructionAppearanceKind::Point)
        .or_else(|| {
            crate::view::construction_points(s)
                .into_iter()
                .any(|(_, n, _)| n == name)
                .then_some(ConstructionAppearanceKind::Point)
        })
}

pub(crate) fn plane_override(fill: Look, edge: Option<Look>) -> solidcraft_doc::Result<ConstructionItemAppearance> {
    let item = ConstructionItemAppearance::Plane(ConstructionPlaneAppearance { fill, edge });
    item.check()?;
    Ok(item)
}