//! Associative Measure timeline features (`FeatureKind::Measure`): persistent geometry picks,
//! optional measurement direction, quantity settings, and a read-only driven parameter name on
//! the feature.
//!
//! Designs saved before this change have no Measure features. A release that does not include this
//! file warns when opening a design that lists it in `format_pending`, keeps unread fields, and
//! drops Measure features on the next save until that release ships.
