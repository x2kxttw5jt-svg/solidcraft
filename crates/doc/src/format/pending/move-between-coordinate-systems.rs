//! Move from one coordinate system to another: a `Move` feature can have `"frames": {"from":
//! <ref>, "to": <ref>}`, each a coordinate system's datum (`{"type": "datum", "datum": "cs:17/O"}`)
//! or `{"type": "origin"}`. The bodies keep where they are relative to `from`, relative to `to`
//! instead; both are found again on each evaluation, and the translation, turn and angle are left
//! at zero. Left out when unset, so older designs read as before. The last release warns about
//! the newer format number, opens what it can read and keeps the rest.
