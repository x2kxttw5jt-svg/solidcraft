//! Model curves: optional `start_condition` and `end_condition` on `FeatureKind::ModelCurve` with G0/G1/G2 continuity,
//! a corner `anchor` (`GeoRef`), and for G1/G2 a stored `reference` (edge, sketch curve, model
//! curve, or face with optional `tangent_mode`). Older designs omit both ends (free point refs only).
//! A newer release without this reader warns on open and keeps what it cannot interpret.
