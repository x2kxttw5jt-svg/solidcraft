//! Per-curve line type for sketches (and shared with model curves in the document).

use serde::{Deserialize, Serialize};

/// How a curve is stroked when no construction or centreline default applies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveLineStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
    Center,
    Phantom,
    Hidden,
}

impl CurveLineStyle {
    /// Screen-space dash mode used by the viewport and scene line builders.
    pub fn segment_mode(self) -> u8 {
        match self {
            Self::Solid => 0,
            Self::Dashed => 1,
            Self::Dotted => 4,
            Self::Center => 2,
            Self::Phantom => 5,
            Self::Hidden => 6,
        }
    }

    pub fn from_segment_mode(mode: u8) -> Option<Self> {
        Some(match mode {
            0 => Self::Solid,
            1 | 3 => Self::Dashed,
            2 => Self::Center,
            4 => Self::Dotted,
            5 => Self::Phantom,
            6 => Self::Hidden,
            _ => return None,
        })
    }
}

/// Stroke width preset or a custom pixel width on screen.
/// Saved as `"thin"`, `"normal"`, `"thick"` or a number of pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "StrokeWeightRepr", into = "StrokeWeightRepr")]
pub enum CurveStrokeWeight {
    Thin,
    #[default]
    Normal,
    Thick,
    /// Explicit width in physical pixels on screen.
    Pixels(f32),
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StrokeWeightName {
    Thin,
    Normal,
    Thick,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(untagged)]
enum StrokeWeightRepr {
    Name(StrokeWeightName),
    Pixels(f32),
}

impl From<StrokeWeightRepr> for CurveStrokeWeight {
    fn from(r: StrokeWeightRepr) -> Self {
        match r {
            StrokeWeightRepr::Name(StrokeWeightName::Thin) => Self::Thin,
            StrokeWeightRepr::Name(StrokeWeightName::Normal) => Self::Normal,
            StrokeWeightRepr::Name(StrokeWeightName::Thick) => Self::Thick,
            StrokeWeightRepr::Pixels(px) => Self::Pixels(px),
        }
    }
}

impl From<CurveStrokeWeight> for StrokeWeightRepr {
    fn from(w: CurveStrokeWeight) -> Self {
        match w {
            CurveStrokeWeight::Thin => Self::Name(StrokeWeightName::Thin),
            CurveStrokeWeight::Normal => Self::Name(StrokeWeightName::Normal),
            CurveStrokeWeight::Thick => Self::Name(StrokeWeightName::Thick),
            CurveStrokeWeight::Pixels(px) => Self::Pixels(px),
        }
    }
}

/// The pixel widths a custom curve weight may take, for every kind of curve.
pub const STROKE_PIXELS: std::ops::RangeInclusive<f32> = 0.5..=8.0;

impl CurveStrokeWeight {
    /// A weight a command may store: a preset, or a pixel width within [`STROKE_PIXELS`].
    pub fn is_valid(self) -> bool {
        match self {
            Self::Pixels(px) => px.is_finite() && STROKE_PIXELS.contains(&px),
            _ => true,
        }
    }

    /// The weight an older sketch curve's width multiple ([`super::model::Curve::weight`])
    /// stands for: the preset it is exactly, else that many times the default 2 px stroke.
    /// `None` for a multiple that is not a positive number.
    pub fn from_sketch_scale(scale: f32) -> Option<Self> {
        if !(scale.is_finite() && scale > 0.0) {
            return None;
        }
        Some(match scale {
            s if s == Self::Thin.sketch_scale() => Self::Thin,
            s if s == Self::Normal.sketch_scale() => Self::Normal,
            s if s == Self::Thick.sketch_scale() => Self::Thick,
            s => Self::Pixels((s * 2.0).clamp(*STROKE_PIXELS.start(), *STROKE_PIXELS.end())),
        })
    }

    /// Multiplier relative to the default sketch stroke ([`super::model::Curve::weight`]).
    pub fn sketch_scale(self) -> f32 {
        match self {
            Self::Thin => 0.7,
            Self::Normal => 1.0,
            Self::Thick => 2.5,
            Self::Pixels(px) if px.is_finite() && px > 0.0 => (px / 2.0).clamp(0.25, 4.0),
            Self::Pixels(_) => 1.0,
        }
    }

    /// Width in physical pixels for model curves (default stroke ≈ 1.8 px).
    pub fn model_pixels(self, selected: bool) -> f32 {
        let base = if selected { 3.0 } else { 1.8 };
        match self {
            Self::Thin => base * 0.7,
            Self::Normal => base,
            Self::Thick => base * 2.5,
            Self::Pixels(px) if px.is_finite() && px > 0.0 => px,
            Self::Pixels(_) => base,
        }
    }
}

/// Line type for display: explicit override, else construction / centreline / solid.
pub fn sketch_stroke_mode(construction: bool, centerline: bool, infinite: bool, line_style: Option<CurveLineStyle>) -> u8 {
    if let Some(style) = line_style {
        return style.segment_mode();
    }
    if centerline {
        return 2;
    }
    if construction || infinite {
        return if infinite { 3 } else { 1 };
    }
    0
}

/// What a curve draws at its two ends, in its own direction: a dot where it starts, an arrow
/// where it ends, or both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveEnds {
    #[default]
    None,
    Dot,
    Arrow,
    Both,
}

impl CurveEnds {
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }

    /// A dot at the curve's start.
    pub fn dot(self) -> bool {
        matches!(self, Self::Dot | Self::Both)
    }

    /// An arrow at the curve's end, pointing the way the curve runs.
    pub fn arrow(self) -> bool {
        matches!(self, Self::Arrow | Self::Both)
    }
}

/// How a curve is shown beyond its colour, line type and weight. Every part is off by default
/// and a curve saves only the parts that are set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CurveMarks {
    /// How opaque the curve is drawn, above 0 and up to 1. `None` draws it opaque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    #[serde(default, skip_serializing_if = "CurveEnds::is_none")]
    pub ends: CurveEnds,
    /// A point drawn at each end.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub end_points: bool,
    /// A spline's fit points, or its control points for a control point spline.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fit_points: bool,
    /// Drawn over bodies instead of hidden where they are in front.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_front: bool,
}

impl CurveMarks {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The opacity to draw with: the stored one when it is a number above 0 and up to 1, else 1.
    pub fn alpha(&self) -> f32 {
        self.opacity.filter(|a| a.is_finite() && *a > 0.0 && *a <= 1.0).unwrap_or(1.0)
    }

    /// Whether `opacity` is one a command may store.
    pub fn opacity_valid(opacity: f32) -> bool {
        opacity.is_finite() && opacity > 0.0 && opacity <= 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_width_multiple_reads_as_the_same_weight() {
        assert_eq!(CurveStrokeWeight::from_sketch_scale(1.0), Some(CurveStrokeWeight::Normal));
        assert_eq!(CurveStrokeWeight::from_sketch_scale(0.7), Some(CurveStrokeWeight::Thin));
        assert_eq!(CurveStrokeWeight::from_sketch_scale(2.5), Some(CurveStrokeWeight::Thick));
        assert_eq!(CurveStrokeWeight::from_sketch_scale(1.5), Some(CurveStrokeWeight::Pixels(3.0)));
        for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(CurveStrokeWeight::from_sketch_scale(bad), None);
        }
        for w in [CurveStrokeWeight::Thin, CurveStrokeWeight::Normal, CurveStrokeWeight::Thick, CurveStrokeWeight::Pixels(3.0)] {
            assert_eq!(CurveStrokeWeight::from_sketch_scale(w.sketch_scale()), Some(w));
        }
        assert!(!CurveStrokeWeight::Pixels(f32::NAN).is_valid());
        assert!(!CurveStrokeWeight::Pixels(40.0).is_valid());
        assert!(CurveStrokeWeight::Pixels(8.0).is_valid());
    }

    #[test]
    fn marks_save_only_what_is_set() {
        assert_eq!(serde_json::to_value(CurveMarks::default()).unwrap(), serde_json::json!({}));
        let marks = CurveMarks { opacity: Some(0.5), ends: CurveEnds::Both, end_points: true, fit_points: false, in_front: true };
        let v = serde_json::to_value(marks).unwrap();
        assert_eq!(v, serde_json::json!({"opacity": 0.5, "ends": "both", "end_points": true, "in_front": true}));
        assert_eq!(serde_json::from_value::<CurveMarks>(v).unwrap(), marks);
        assert_eq!(CurveMarks { opacity: Some(f32::NAN), ..CurveMarks::default() }.alpha(), 1.0);
        assert!(!CurveMarks::opacity_valid(1.5) && !CurveMarks::opacity_valid(0.0) && CurveMarks::opacity_valid(0.25));
    }
}
