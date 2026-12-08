//! Pattern on Points: a `Pattern` feature's `pattern` can be `{"type": "point_csys", "locations":
//! [...], "orientation": "keep_original" | "align_to_target_csys", "skip": [...], "skip_members":
//! [...]}`. `locations` are references, the first where the original is taken from and one for
//! each copy: a point keeps the copy's turn, a coordinate system's datum gives its whole frame.
//! `orientation` defaults to `keep_original`; empty skips are left out. Older designs have no
//! such pattern: nothing new. The last release warns about the newer format number and keeps the
//! pattern as a feature it can't read, opening what it can read and keeping the rest.
