//! An extrude may save `along` on its extent: a direction vector, or a reference to an edge,
//! a round face, a sketch line or an axis, so the extrusion runs along that direction instead of
//! the profile normal. An older design has no `along` and keeps extruding along the normal.
//! The last release opens a design that has the field with a newer-format warning, ignores the
//! field, and extrudes along the normal.
