# T02 review: upstream sync (second pass)

**Verdict: FAIL. Nearly there.** Reviewed on 2026-12-13 against `grok/T02-upstream-sync` @ 197f49e2a4. Claude has added one commit on top, so start from `claude/t02-review` @ 50a203850b. It moves `ui.through` out of `en.json`/`ja.json` into `assets/locales/pending/curve-arc-through.json`. New strings never go in the main catalogs.

## What passes now

- The app builds, and `cargo xtask lists` passes.
- UI lib tests: 1390 pass and 8 fail. Your fixes for the Curves folder, the muted filters, the curve point reference, the Through label and Apply To all work.
- In the running app: Pattern by points (3 locations give 2 copies, in the right places), Move between coordinate systems, `curve.set_color`, and the Appearance panel's Curves mode with a picked curve.

## 1. The restored engine tests: 10 of them fail

You restored them but couldn't run them. They do build and run here. Use this command, where `-j1` keeps the link within memory:

```
CARGO_INCREMENTAL=0 cargo test -j1 -p solidcraft-engine --test integration -- construct coordinate_system pattern_by_points move_from
```

151 pass and these 10 fail:

    === a_coordinate_system_on_a_vertex_follows_the_part
    thread 'unit::construct_tests::a_coordinate_system_on_a_vertex_follows_the_part' (15809) panicked at crates/engine/tests/unit/construct_tests.rs:2964:5:
    Vec3 { x: -0.033116533414554214, y: 0.010842288366625997, z: -0.9993926855833886 } Vec3 { x: -0.7998400479840057, y: -0.599880035988004, z: 0.019996001199600145 }
    === a_coordinate_system_on_an_imported_meshs_corner
    thread 'unit::construct_tests::a_coordinate_system_on_an_imported_meshs_corner' (15817) panicked at crates/engine/tests/unit/construct_tests.rs:16:19:
    construct.coordinate_system {"name":"Foot","origin":{"vertex":[40,60,100]},"x":{"edge":[55,60,100]},"z":{"edge":[40,60,120]}}: there is no vertex
    === a_construction_look_follows_rename_and_goes_on_delete
    thread 'unit::construct_tests::a_construction_look_follows_rename_and_goes_on_delete' (15825) panicked at crates/engine/tests/unit/construct_tests.rs:16:19:
    construct.plane.offset {"name":"Shelf","offset":"5 mm"}: invalid parameters for `construct.plane.offset`: `plane` must be XY, XZ, YZ, a construction plane name or id, or {origin, normal} (origin coordinates may be length expressions)
    === coordinate_system_appearance_assign_sets_triad_tint_colour
    thread 'unit::construct_tests::coordinate_system_appearance_assign_sets_triad_tint_colour' (15839) panicked at crates/engine/tests/unit/construct_tests.rs:3479:5:
    the tint shows in the chain: {"active":"face","steps":[{"look":{"color":"#c42824","name":"Custom","opacity":1.0},"step":"face"},{"look":null,"step":"body"},{"look":null,"step":"component"},{"look":null,"step":"material"}]}
    === construction_reference_geometry_keeps_scalar_appearance_overrides
    thread 'unit::construct_tests::construction_reference_geometry_keeps_scalar_appearance_overrides' (15847) panicked at crates/engine/tests/unit/construct_tests.rs:3460:5:
    assertion `left == right` failed
      left: 3
     right: 2
    === coordinate_system_offset_from_another_csys
    thread 'unit::construct_tests::coordinate_system_offset_from_another_csys' (15865) panicked at crates/engine/tests/unit/construct_tests.rs:3257:5:
    Vec3 { x: 0.9996242168594814, y: 0.02741213359204429, z: 0.0 }
    === coordinate_system_offset_from_a_turned_reference
    thread 'unit::construct_tests::coordinate_system_offset_from_a_turned_reference' (15879) panicked at crates/engine/tests/unit/construct_tests.rs:3284:5:
    Vec3 { x: 5.0, y: 10.0, z: 0.0 } Vec3 { x: -0.02741213359204429, y: 0.9996242168594814, z: 0.0 } Vec3 { x: -0.9996242168594814, y: -0.02741213359204429, z: 0.0 } Vec3 { x: 0.0, y: 0.0, z: 1.0 }
    === coordinate_system_three_planes_method_refuses_parallel_planes
    thread 'unit::construct_tests::coordinate_system_three_planes_method_refuses_parallel_planes' (15893) panicked at crates/engine/tests/unit/construct_tests.rs:16:19:
    construct.plane.offset {"name":"A","offset":"0 mm"}: invalid parameters for `construct.plane.offset`: `plane` must be XY, XZ, YZ, a construction plane name or id, or {origin, normal} (origin coordinates may be length expressions)
    === coordinate_system_origin_and_two_points_method
    thread 'unit::construct_tests::coordinate_system_origin_and_two_points_method' (15907) panicked at crates/engine/tests/unit/construct_tests.rs:16:19:
    construct.coordinate_system {"method":"origin_x_point_y_point","name":"Corner","origin":[0,0,0],"x_point":[10,0,0],"y_point":[0,10,0]}: invalid parameters for `construct.coordinate_system`: `x_point` must be {face|edge|vertex|point: [x,y,z]} | {plane: XY|name|{origin, normal}} | {axis: X|Y|Z|name} |
    === pattern_by_points_copies_with_translation
    thread 'unit::construct_tests::pattern_by_points_copies_with_translation' (15922) panicked at crates/engine/tests/unit/construct_tests.rs:3148:5:
    assertion `left == right` failed: expected two bodies after pattern-by-point
      left: 6
     right: 2

All of them passed on our branch before the merge. For each one, work out which kind of failure it is:
- **The test calls an upstream API that has since changed.** Examples: `construct.plane.offset` now needs `plane`, the `x_point` format, and the `part()` fixture making more bodies. Adapt the test call. Keep what the test checks.
- **Our behaviour was lost in the merge.** Examples: frames built on a vertex or a turned reference come out with the wrong axes, a mesh corner isn't found as a vertex, and the tint doesn't reach the coordinate system's look chain. Fix the code so the original assertion passes again.

Don't loosen an assertion to make it pass. If you think a check itself is wrong after the merge, ask a QUESTION in the inbox first.

## 1b. The off filter row must look dimmed in the app

Your coordinator's 19:50 live test found that a switched-off pick filter row only loses its tick. It isn't drawn dimmed. Before the merge it was dimmed: commit 9b90c57e48 draws a muted, unhighlighted row in the `form_dim` token in `crates/ui-kit/src/menu.rs`. The tests pass because they only check the `muted` flag. Find where upstream now draws these rows (the filter dropdown in the navigation bar and the toolbar's selection-filter menu) and make a muted row draw in `form_dim` there too. Add an assertion on the drawn text colour to the existing test `a_muted_row_draws_its_label_dimmed`, or to the nearest one, and attach a screenshot of the dimmed row.

## 2. The 4 remaining UI failures: prove they're upstream's

These are `measure_input_fits_external_sketch_geometry`, `a_click_on_a_small_rim_measures_the_rim_not_its_woken_centre`, `circular_items_measure_as_whole_rims_and_surfaces` and `extrude_takes_every_profile_of_a_sketch_clicked_in_the_browser`. All four exist both on upstream and on our branch.

Run each one on upstream `7303a6e46d` and on our `569e3a2976`, using the lightened ui-egui command from the first review, and put the result in the report:
- **Fails on upstream too:** leave it.
- **Passes on both but fails after the merge:** the merge broke it, so fix it.
- **Fails only on ours:** note it, and it becomes a follow-up task.

The other 4 UI failures (`fillet_dialog_accepts_a_curved_display_triangle_hit`, `a_sketch_curve_in_the_viewport_offers_the_sketch_menu`, `appearance_popups_own_escape_restore_focus_and_leave_cancel_to_the_next_escape`, `curved_face_hover_selection_and_dialogs_cross_the_seam`) already failed before the merge. Leave them.

## 3. The coordinator's app findings (15:50 to 20:00 entries)

"Measure Feature: missing field items" is expected until T01 is merged after T02. T01 fixes it.

These are not part of T02, so don't fix them here:
- **Curve colour:** it works on the merged build. Your 15:50 build was made before the appearance panel was merged in.
- **Pattern by points, "only 1 copy for 2 points":** that's by design. The first location is where the original is taken from.
- **Still open, from Claude's live checks:**
  - double-click or Edit on a standalone curve says it "is not a sketch";
  - the Pattern by points window rejects coordinate system picks;
  - the Curves ribbon's Curve Color opens Create Sketch;
  - Move between coordinate systems once showed a −30 Y shift. In the engine, Move between coordinate systems gives the exact expected result.

  Claude will write these up as a new task, T03, once T02 passes.

## 4. Re-submit

Re-run the engine command above, the UI tests, the doc and sketch tests, `cargo xtask lists`, and per-crate clippy. Update the report, push `grok/T02-upstream-sync`, and post DONE.
