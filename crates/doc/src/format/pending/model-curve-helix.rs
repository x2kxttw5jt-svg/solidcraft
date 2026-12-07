//! Model curves may be a **`helix`**: `base` on the axis, `axis_ref` or `axis_point`, `radius`,
//! and exactly two of `pitch`, `turns` and `height`, with optional `clockwise` and `start_angle`.
//! The design may set `helix_step_fit_tolerance_mm` (default 0.001) for STEP export. The optional
//! `taper` field is reserved for a future variable-pitch helix and must stay unset.