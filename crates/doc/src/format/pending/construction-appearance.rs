//! Optional per-item appearance overrides on construction planes, axes and points
//! (`appearances.construction`: feature or origin name → a tagged look).
//!
//! Designs saved before this change have no `appearances.construction` map. They open with the
//! same default reference-geometry colours as before. A build without this change warns when a
//! design lists it in `format_pending` and keeps the map unread until a release that includes it.
