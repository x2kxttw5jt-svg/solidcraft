//! Measure values in the saved model: each state record of a design's model cache may hold
//! `measure_params`, the value of every Measure feature's parameter up to that state, by name, as
//! `[number, length power, angle power, mass power]` (`{"gap": [20.0, 1, 0, 0]}`).
//!
//! A design saved without it opens with its Measure parameters unvalued until the timeline is
//! evaluated again (any edit does that). The field is left out when a state has no Measure value,
//! so other designs save as before. A release that does not know this change warns that the file
//! is newer, opens its model as saved and keeps the field it does not read.
