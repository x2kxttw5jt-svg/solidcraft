//! Review PNG: a switched-off pick filter row draws dimmed in the selection-filter menu.
use crate::raster;

use egui::vec2;
use serde_json::json;
use solidcraft_ui_egui::scenario::Harness;
use std::collections::HashMap;

#[test]
fn off_selection_filter_row_dimmed_png() {
    let mut h = Harness::new();
    h.app.home.open = false;
    h.call("ui.resize", json!({"width": 960, "height": 600}));
    h.app.ui.pick_off = vec!["edges".into()];
    h.frames(2);
    for handle in ["nav:slot:selection_mode", "nav:selection:pick_filters"] {
        h.step(&json!({"click": {"handle": handle}})).unwrap();
    }
    h.frames(4);
    let mut textures = HashMap::new();
    let out = raster::paint_at(&mut h, &mut textures, vec![], vec2(960., 600.));
    let png = raster::raster(&mut h, &textures, out);
    let dir = std::path::Path::new("/opt/cursor/artifacts");
    std::fs::create_dir_all(dir).ok();
    png.save(dir.join("pick-filter-dimmed-row.png")).unwrap();
}