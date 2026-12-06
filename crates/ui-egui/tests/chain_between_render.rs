//! Review PNG: Chain Between toggle on the fillet rule bar.
#[path = "support/raster.rs"]
mod raster;

use egui::{ColorImage, TextureId, vec2};
use serde_json::json;
use solidcraft_ui_egui::scenario::{self, Harness};
use std::collections::HashMap;

#[test]
fn chain_between_on_fillet_bar_png() {
    let mut h = Harness::new();
    h.app.home.open = false;
    h.call("ui.resize", json!({"width": 1280, "height": 800})).unwrap();
    h.app.run("solid.box", json!({"length": 60, "width": 40, "height": 30})).unwrap();
    h.step(&json!({"call": "ui.start", "params": {"command": "solid.fillet"}})).unwrap();
    if let Some(d) = h.app.dialog.as_mut() {
        d.extra.insert("chain_between_on".into(), json!(true));
    }
    h.frames(6);
    let mut textures = HashMap::new();
    let out = raster::paint_at(&mut h, &mut textures, vec![], vec2(1280., 800.));
    let png = raster::raster(&mut h, &textures, out);
    let dir = std::path::Path::new("/opt/cursor/artifacts");
    std::fs::create_dir_all(dir).ok();
    png.save(dir.join("chain-between-fillet.png")).unwrap();
    assert!(scenario::rect_of("chain:curve-intent").is_some_and(|r| r.is_positive()));
}