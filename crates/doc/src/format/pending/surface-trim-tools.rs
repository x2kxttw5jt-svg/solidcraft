//! [`FeatureKind::SurfaceTrim`] may list several [`TrimTool`] entries in `tools`, applied in order.
//! Older trims keep a single `plane`, `tool`, `tool_body` or `curves` and leave `tools` empty.

use crate::TrimTool;

#[test]
fn trim_tool_variants_deserialize() {
    let tools: Vec<TrimTool> = serde_json::from_str(
        r#"[
            {"kind": "plane", "plane": {"type": "origin", "name": "XY"}},
            {"kind": "body", "body": "Cutter"},
            {"kind": "face", "body": "Wall", "point": [1, 2, 3]},
            {"kind": "curves", "sketch": 1, "curves": ["a"]}
        ]"#,
    )
    .unwrap();
    assert_eq!(tools.len(), 4);
    assert!(matches!(tools[0], TrimTool::Plane { .. }));
    assert!(matches!(tools[1], TrimTool::Body { .. }));
    assert!(matches!(tools[2], TrimTool::Face(_)));
    assert!(matches!(tools[3], TrimTool::Curves { .. }));
}