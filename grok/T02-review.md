# T02 review: upstream sync

**Verdict: FAIL. The fixes below are needed, then re-submit.** Reviewed on 2026-12-13 against `grok/T02-upstream-sync` @ bc3a986188.

The merge itself is careful work. The app builds, the engine tests compile, the doc tests (281 in the chain, curve and format areas) and the sketch lib tests (906) pass, and `cargo xtask lists` passes. I also checked in the running app: our curve commands, coordinate systems, Pattern by points and Move from one coordinate system to another all work. Thank you.

## Start from `claude/t02-review`, not your own branch

Claude has added 4 commits on top of your branch. Fetch `claude/t02-review` (head 015fc34623), check out `grok/T02-upstream-sync` at that commit (a fast-forward), and work from there. The 4 commits:

- `1428f22a29`: merges our newest commit (569e3a2976, the curve appearance panel) into the sync.
- `e5512d6f64`: restores `vendor/winit/Cargo.toml.orig`. Both sides keep it, so don't delete it.
- `015fc34623`: adds `stroke_weight`/`marks` to four `Curve` literals.

Push the result to `grok/T02-upstream-sync` only.

## 1. Restore the dropped tests

About 27 of our tests are gone. They lived in `crates/engine/src/construct_tests.rs` (at ca433fbab7), which upstream doesn't have. Bring every one back, adapted to upstream's layout. Put them in the matching existing test file, probably `crates/engine/tests/unit/construct_tests.rs` or wherever upstream's coordinate system tests now live. Don't make a new per-bug file. Each must still check what it checked before. The missing tests:

a_construction_look_follows_rename_and_goes_on_delete, a_coordinate_system_colour_override_is_optional_and_round_trips, a_coordinate_system_of_a_part_placed_twice_resolves_per_placement, a_coordinate_system_on_a_vertex_follows_the_part, a_coordinate_system_on_an_imported_meshs_corner, a_joint_between_coordinate_systems_mates_whole_frames, a_sketch_on_a_coordinate_system_plane_survives_rename_and_reopen, a_typed_coordinate_system_is_square_and_flips, an_export_in_a_coordinate_system_is_in_its_frame, construction_reference_geometry_keeps_scalar_appearance_overrides, coordinate_system_absolute_method, coordinate_system_appearance_assign_sets_triad_tint_colour, coordinate_system_dynamic_absolute_translate, coordinate_system_offset_from_a_turned_reference, coordinate_system_offset_from_another_csys, coordinate_system_on_another_and_reopened, coordinate_system_origin_and_two_points_method, coordinate_system_refusals_change_nothing, coordinate_system_three_planes_method_refuses_parallel_planes, coordinate_system_z_and_y_axes_keep_y, move_from_one_coordinate_system_to_another, pattern_by_points_aligns_to_a_coordinate_system, pattern_by_points_copies_with_translation, pattern_by_points_keeps_the_offset_from_each_coordinate_system, pattern_by_points_places_copies_from_the_first_location, pattern_point_csys_command_is_registered.

To check for others, run this. Any name it lists that isn't one we removed on purpose (`curve_params`, `curve_refs_from_items`, `items_are_model_curves`, `stored_color`, `thin_wall_from_curves`) is also missing:

```
base=$(git merge-base ca433fbab7 7303a6e46d)
git diff $base ca433fbab7 -- crates | grep -oE '^\+\s*(pub(\(crate\))? )?fn [a-z0-9_]+' | awk '{print $NF}' | sort -u | while read f; do git grep -q -w "fn $f" HEAD -- crates || echo $f; done
```

Also add `from_csys`/`to_csys` back to `solid.move`'s params text and schema, if our version listed them there.

## 2. Fix the UI tests the merge broke

Run `cargo test -p solidcraft-ui-egui --lib` with the lightened settings so the link fits in memory:

```
CARGO_INCREMENTAL=0 cargo test -j1 -p solidcraft-ui-egui --lib --config profile.dev.package.solidcraft-ui-egui.opt-level=0 --config profile.dev.package.solidcraft-ui-egui.debug=0 --config profile.dev.package.solidcraft-ui-egui.codegen-units=256 -- <filter>
```

13 tests fail. 4 already fail on our branch before the merge, so leave them alone: `fillet_dialog_accepts_a_curved_display_triangle_hit`, `a_sketch_curve_in_the_viewport_offers_the_sketch_menu`, `appearance_popups_own_escape_restore_focus_and_leave_cancel_to_the_next_escape` and `curved_face_hover_selection_and_dialogs_cross_the_seam`.

The other 9 are new. For each one, first run it on upstream `7303a6e46d` if it exists there. If it fails on upstream too, say so in the report and leave it. Otherwise fix the merge, not the test. The failures:

    === standalone_curves_are_listed_in_the_curves_folder_not_construction
    thread 'browser::model_tests::standalone_curves_are_listed_in_the_curves_folder_not_construction' (32212) panicked at crates/ui-egui/src/browser_model_tests.rs:1223:9:
    built false
    === every_selection_field_label_is_translated
    thread 'dialogs::dense::all_tests::every_selection_field_label_is_translated' (32220) panicked at crates/ui-egui/src/dialogs_all_tests.rs:4818:5:
    selection fields without a message: {
        "curve.arc: Through",
    }
    === measure_input_fits_external_sketch_geometry
    thread 'dialogs::dense::all_tests::measure_input_fits_external_sketch_geometry' (32235) panicked at crates/ui-egui/src/dialogs_all_tests.rs:252:5:
    assertion `left == right` failed
      left: Some(SketchCurve { id: "line1", sketch: Some(17) })
     right: Some(ExternalSketchCurve { sketch: 17, id: "line1" })
    === inventory_rows_controls_sections_and_component_mode_remain_reachable
    thread 'dialogs_appearance::tests::inventory_rows_controls_sections_and_component_mode_remain_reachable' (32243) panicked at crates/ui-egui/src/dialogs_appearance.rs:1736:9:
    Apply To sits above the selection it changes
    === a_click_on_a_small_rim_measures_the_rim_not_its_woken_centre
    thread 'measurement_ui_tests::a_click_on_a_small_rim_measures_the_rim_not_its_woken_centre' (32253) panicked at crates/ui-egui/src/measurement_ui_tests.rs:613:5:
    [Vertex { body: "Body1", point: Vec3 { x: 16.726216836780523, y: 17.546395420526068, z: 10.0 } }]
    === an_off_pick_filter_row_is_muted
    thread 'navigation_bar_view::tests::an_off_pick_filter_row_is_muted' (32267) panicked at crates/ui-egui/src/navigation_bar_view.rs:396:9:
    assertion failed: filter("faces").muted && filter("faces").checked == Some(false)
    === curve_line_points_show_their_reference_and_only_set_coordinates
    thread 'sketch3d_frame_ui_tests::curve_line_points_show_their_reference_and_only_set_coordinates' (32272) panicked at crates/ui-egui/src/sketch3d_frame_ui_tests.rs:1346:5:
    assertion `left == right` failed: [{"along":null,"at":null,"follows":true,"kind":"end","name":"Start","objects":["Die"],"picking":false,"reference":{"at":[0.0,0.0,30.0],"end":1,"kind":"end","of":{"feature":1,"type":"model_curve"},"type":"snap"},"set":true,"summary":"Predicted: End point · Die","type":"predicted"},{"along":null,"at":null,"follows":true,"kind":null,"name":"End","objects":null,"picking":true,"reference":null,"set":false,"summary":null,"type":"predicted"}]
      left: Null
     right: Array [Number(0.0), Number(0.0), Number(30.0)]
    === an_off_selection_filter_row_is_muted
    thread 'toolbar::header_report_tests::an_off_selection_filter_row_is_muted' (32281) panicked at crates/ui-egui/src/toolbar.rs:4071:9:
    assertion failed: row("edges").muted && row("edges").checked == Some(false)
    === circular_items_measure_as_whole_rims_and_surfaces
    thread 'viewport::tests::circular_items_measure_as_whole_rims_and_surfaces' (32286) panicked at crates/ui-egui/src/viewport.rs:24058:9:
    assertion `left == right` failed: a pick across the seam toggles the same wall
      left: 3
     right: 1

These are ours and must pass:
- **The Curves folder** (`standalone_curves_are_listed_in_the_curves_folder_not_construction`).
- **Muted filter rows** (`an_off_pick_filter_row_is_muted`, `an_off_selection_filter_row_is_muted`). The merge lost the `muted = !on` wiring.
- **The curve point reference** (`curve_line_points_show_their_reference_and_only_set_coordinates`).
- **The arc's Through label** (`every_selection_field_label_is_translated`). The `curve.arc` "Through" field needs its message in the locale files.
- **Apply To above the selection** in the appearance window (`inventory_rows_controls_sections_and_component_mode_remain_reachable`).

The 3 measurement and pick ones (`measure_input_fits_external_sketch_geometry`, `a_click_on_a_small_rim_measures_the_rim_not_its_woken_centre`, `circular_items_measure_as_whole_rims_and_surfaces`) may be upstream behaviour that our pick code overrides. Keep upstream's behaviour unless one of our own tests needs ours.

## 3. Re-run and re-submit

- The UI tests above: all but the 4 known ones must pass, or the report must show they fail on upstream too.
- The doc and sketch lib tests.
- `cargo check --tests -p solidcraft-engine`.
- Per-crate clippy `-D warnings`.
- `cargo xtask lists`.

Then update `grok/T02-report.md`, push, and post DONE to the inbox.
