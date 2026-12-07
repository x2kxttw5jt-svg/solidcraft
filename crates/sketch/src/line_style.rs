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
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", untagged)]
pub enum CurveStrokeWeight {
    Thin,
    Normal,
    Thick,
    /// Explicit width in physical pixels on screen.
    Pixels(f32),
}

impl Default for CurveStrokeWeight {
    fn default() -> Self {
        Self::Normal
    }
}

impl CurveStrokeWeight {
    /// Multiplier relative to the default sketch stroke ([`super::model::Curve::weight`]).
    pub fn sketch_scale(self) -> f32 {
        match self {
            Self::Thin => 0.7,
            Self::Normal => 1.0,
            Self::Thick => 1.6,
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
            Self::Thick => base * 1.6,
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
