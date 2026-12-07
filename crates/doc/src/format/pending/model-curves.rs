//! A design can hold model curves (`model_curve`: a line, a fit spline, a circular arc or a helix that
//! belongs to the timeline and to no sketch) and a sweep or loft can follow them (`path`,
//! `rails` and `centerline` entries `{"model_curve": <feature id>}`). Each model curve may store
//! an optional `color` as `[r, g, b]`; when it is absent the curve uses the default model-curve
//! colour. Optional `line_style` and `stroke_weight` (same options as sketch curves in Appearance)
//! control line type and width in the viewport; see [`curve-line-style`](curve-line-style.rs). An
//! older design has none of these, and reads as it did. A build that does not know this
//! change warns that the file is newer, opens what it can read and keeps the rest.

