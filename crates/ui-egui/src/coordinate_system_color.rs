//! Viewport colours for coordinate system triads: theme axes, or a user tint that keeps X/Y/Z distinct.

/// RGB for one axis of a coordinate system triad.
///
/// With no user tint, `theme_axis` is used as-is (the theme's X, Y or Z token). With a tint, each
/// axis is mixed toward the user's colour while keeping enough of the theme axis hue to tell them
/// apart.
pub fn axis_rgb(tint: Option<[u8; 3]>, theme_axis: [u8; 3]) -> [u8; 3] {
    let Some(t) = tint else {
        return theme_axis;
    };
    const MIX: f32 = 0.65;
    let blend = |a: u8, b: u8| (a as f32 * MIX + b as f32 * (1.0 - MIX)).round().clamp(0.0, 255.0) as u8;
    [blend(t[0], theme_axis[0]), blend(t[1], theme_axis[1]), blend(t[2], theme_axis[2])]
}

#[cfg(test)]
mod tests {
    use super::axis_rgb;

    #[test]
    fn without_a_tint_the_theme_axis_colour_is_used() {
        let theme = [40, 120, 200];
        assert_eq!(axis_rgb(None, theme), theme);
    }

    #[test]
    fn a_tint_blends_with_the_theme_so_axes_stay_distinct() {
        let theme_x = [255, 80, 80];
        let tint = [40, 200, 40];
        let mixed = axis_rgb(Some(tint), theme_x);
        assert_ne!(mixed, theme_x);
        assert_ne!(mixed, tint);
        assert!(mixed[0] > tint[0] && mixed[0] < theme_x[0]);
    }
}
