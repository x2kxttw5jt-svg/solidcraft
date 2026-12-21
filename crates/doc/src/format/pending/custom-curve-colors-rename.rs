//! Sketch display: `view.custom_curve_colours` is renamed `view.custom_curve_colors`, the
//! spelling every other saved colour key of a sketch and every command parameter uses. A design
//! that has the earlier key still reads it (the sketch's view accepts both), and saving writes the
//! new one. A build that does not know this change warns that the file is newer, opens what it can
//! read and keeps the rest: its sketches show constraint-status colours while they are edited.

#[cfg(test)]
mod tests {
    use solidcraft_sketch::SketchView;

    #[test]
    fn the_earlier_spelling_still_reads_and_saves_as_the_new_one() {
        let old: SketchView = serde_json::from_value(serde_json::json!({"custom_curve_colours": true})).expect("an earlier design's view reads");
        assert!(old.custom_curve_colors);
        let saved = serde_json::to_value(&old).expect("the view saves");
        assert_eq!(saved["custom_curve_colors"], true);
        assert!(saved.get("custom_curve_colours").is_none(), "the earlier key is not written again");
    }
}
