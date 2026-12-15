//! Chain rule tolerances: `edge_chain_options`, `path_chain_options` and each
//! `edge_chain_between[].options` may save `angle_tolerance` (degrees, 0.1 to 30; how far a
//! joint may turn and still chain under Tangent and Connected) and `gap_tolerance` (mm, at most
//! 1; how far apart two edge ends may lie and still join). Shell, draft, offset face and delete
//! face may save `face_chain_options.angle_tolerance`, and each `face_chain_between[]` its
//! `options.angle_tolerance`, for the Tangent face rule. Each is saved only when it differs from
//! the default, so an older design, and one that keeps the defaults, chains as before (2°, and
//! only ends the body joins). The last release warns about the newer format number and opens
//! the design, chaining with its fixed 2° and no gap; a value out of range is refused when the
//! chain is walked.
