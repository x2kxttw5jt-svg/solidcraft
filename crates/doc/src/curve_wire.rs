//! Unified curve references ([`CurveRef`]) and wire resolution: sketch curves, model curves,
//! and model edges chained end to end in one place.

use solidcraft_kernel::{self as kernel};
use solidcore_record::{Plane, Seg2, Vec3};

use crate::{CurveRef, DocError, Document, ModelState, Result, SketchId};

/// A ordered list of [`CurveRef`] in the home sketch's frame.
#[derive(Clone, Debug, PartialEq)]
pub struct CurveWire {
    pub home_sketch: SketchId,
    pub entries: Vec<CurveRef>,
}

impl CurveWire {
    pub fn new(home_sketch: SketchId, entries: Vec<CurveRef>) -> Self {
        Self { home_sketch, entries }
    }

    /// Legacy `{sketch, curves: [ids]}` as a wire.
    pub fn from_sketch_ids(home_sketch: SketchId, curves: &[String]) -> Self {
        Self {
            home_sketch,
            entries: curves.iter().map(|id| CurveRef::OfPathSketch(id.clone())).collect(),
        }
    }

    /// When `entries` is empty, every non-construction curve of `sketch` in the model state.
    pub fn with_default_sketch_curves(
        home_sketch: SketchId,
        entries: Vec<CurveRef>,
        st: &ModelState,
    ) -> Result<Self> {
        if !entries.is_empty() {
            return Ok(Self { home_sketch, entries });
        }
        let ss = st
            .sketch(home_sketch.0)
            .ok_or_else(|| DocError::Unknown(format!("sketch {home_sketch} (it must come earlier in the timeline)")))?;
        let ids: Vec<CurveRef> = ss
            .sketch
            .curves
            .iter()
            .filter(|c| !c.construction)
            .map(|c| CurveRef::OfPathSketch(c.id.clone()))
            .collect();
        Ok(Self { home_sketch, entries: ids })
    }
}

/// Why a curve chain is being resolved (wording for errors).
#[derive(Clone, Copy, Debug)]
pub enum WireRole {
    SweepPath,
    GuideRail,
    Centerline,
    TrimTool,
    PipePath,
    PatternPath,
    Generic,
}

impl WireRole {
    pub fn disconnected(self) -> &'static str {
        match self {
            Self::SweepPath => "the path curves are not connected end to end",
            Self::GuideRail => "a guide rail's curves are not connected end to end",
            Self::Centerline => "the centerline's curves are not connected end to end",
            Self::TrimTool => "the trim curves are not connected end to end",
            Self::PipePath | Self::PatternPath => "the path curves are not connected end to end",
            Self::Generic => "the curves are not connected end to end",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SweepPath | Self::PipePath | Self::PatternPath => "the path",
            Self::GuideRail => "a guide rail",
            Self::Centerline => "the centerline",
            Self::TrimTool => "the trim tool",
            Self::Generic => "the wire",
        }
    }
}

/// Resolved geometry for a closed planar loop made only of sketch/model curves (no edges).
#[derive(Clone, Debug)]
pub struct PlanarLoop {
    pub plane: solidcore_record::Plane,
    pub chains: Vec<Vec<Seg2>>,
}

/// Chain [`wire`] into a 3D point path in `consumer`'s frame, from the end nearest `start`.
pub fn resolve_point_path(
    doc: &Document,
    st: &ModelState,
    wire: &CurveWire,
    consumer: u64,
    start: Vec3,
    role: WireRole,
) -> Result<kernel::PointPath> {
    crate::eval_curve_wire::point_path(doc, st, &wire.entries, wire.home_sketch, consumer, start, role)
}

/// Path segments for a sweep/pipe when the wire has no 3D sketch splines.
pub fn resolve_path_segments(
    doc: &Document,
    st: &ModelState,
    wire: &CurveWire,
    consumer: u64,
    start: Vec3,
    profile_plane: Option<&solidcore_record::Plane>,
) -> Result<Vec<kernel::PathSeg>> {
    crate::eval_curve_wire::path_segments(doc, st, &wire.entries, wire.home_sketch, consumer, start, profile_plane)
}

/// Planar trim chains on a sketch plane (sketch curves only in the wire's home sketch frame).
pub fn resolve_planar_trim_chains(
    doc: &Document,
    st: &ModelState,
    wire: &CurveWire,
    consumer: u64,
) -> Result<(Plane, Vec<Vec<Seg2>>)> {
    crate::eval_curve_wire::planar_trim_chains(doc, st, &wire.entries, wire.home_sketch, consumer)
}

/// A closed planar loop from non-sketch curves only, for profile-based features.
pub fn closed_planar_loop(
    doc: &Document,
    st: &ModelState,
    wire: &CurveWire,
    consumer: u64,
) -> Result<PlanarLoop> {
    crate::eval_curve_wire::closed_planar_loop(doc, st, &wire.entries, wire.home_sketch, consumer)
}