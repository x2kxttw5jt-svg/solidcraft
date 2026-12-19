//! A Pattern on Points can name the point or coordinate system it is measured from, saved as
//! `reference` in its `point_csys` pattern. Older designs have none and keep measuring from the
//! first location, which makes no copy of its own, so they read and rebuild exactly as before.
//! The last release warns about the newer format number, opens what it can read and ignores
//! `reference` (a pattern that has one is measured from its first location there).
