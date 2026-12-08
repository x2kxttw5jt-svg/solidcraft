//! Model curves may be an **`intersection`**: where `entities` (face, plane, sketch curve and edge
//! references) and `entity_bodies` (body names) meet `tools` and `tool_bodies`, every entity
//! crossed with every tool. Faces, bodies and planes meet in curves; a curve or edge meets a face,
//! body or plane in points. `separate: true` keeps each piece its own curve. Empty lists and
//! `separate: false` are left out. Older designs have none. The last release opens a design with
//! one as the newer format, keeping the rest of the design.

#[cfg(test)]
mod tests {
    use crate::curve::ModelCurveDef;

    #[test]
    fn an_intersection_round_trips_and_leaves_out_its_defaults() {
        let def: ModelCurveDef =
            serde_json::from_value(serde_json::json!({"curve": "intersection", "entity_bodies": ["A"], "tool_bodies": ["B", "C"]})).unwrap();
        let ModelCurveDef::Intersection { entity_bodies, separate, .. } = &def else { panic!("{def:?}") };
        assert_eq!(entity_bodies.len(), 1);
        assert!(!separate);
        let saved = serde_json::to_value(&def).unwrap();
        assert!(saved.get("separate").is_none() && saved.get("entities").is_none(), "{saved}");
        assert_eq!(serde_json::from_value::<ModelCurveDef>(saved).unwrap(), def);
    }
}
