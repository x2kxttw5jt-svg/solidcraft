//! A 3D sketch can stand for its curves: its view saves `"curve": true` (`SketchView::curve`),
//! and the Browser lists it in a component's Curves folder and the History shows it as a curve
//! instead of a sketch. Its curves are ordinary 3D sketch curves. An older design has no such flag
//! and opens unchanged. The last release ignores the unknown flag and shows the sketch as an
//! ordinary 3D sketch, with the same curves.
