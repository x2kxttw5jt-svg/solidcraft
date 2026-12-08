//! An extrude's `along` may save `{type: "defined", vector}` and a Measure's `direction`
//! `{vector}`: a direction found by one of the shared vector methods (`method`: axis,
//! components, two_points, along, tangent, normal, normal_at) and `reverse`. An older design has
//! neither and reads as it did. The last release opens a design that has one with a newer-format
//! warning: it cannot read the extrude's or the Measure's direction.
