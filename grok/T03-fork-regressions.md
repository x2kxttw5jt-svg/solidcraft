# T03: fix the fork regressions found during T02

Base: `claude/curves-on-3d-sketch` @ eedaecb99e (T02 merged). T01 is going on top of it now. Rebase onto the branch head before you push if it has moved. Push to `grok/T03-fork-regressions`.

Rules as before (AGENTS.md):
- no unwrap/expect/panic outside tests;
- exact geometry for model decisions;
- new UI strings in assets/locales/pending/<slug>.json;
- regression tests go in the existing area files;
- clippy -D warnings clean on the crates you touch.

**Never change a test's assertions or setup to make it pass. Fix the code.** If you think a test itself is wrong, post a QUESTION first.

## A. Four UI tests that pass on upstream 7303a6e46d and fail on our fork

The failure lines are in grok/T02-report.md. They fail the same way before and after the merge, so our fork's earlier work broke them. For each one, find the fork change that broke it (compare against upstream's code for the same path) and fix the fork code:

1. `measure_input_fits_external_sketch_geometry` (dialogs_all_tests.rs): gets `SketchCurve` where `ExternalSketchCurve` is expected. Likely our 3D-curve or curve-reference pick code claims projected/external curves first.
2. `a_click_on_a_small_rim_measures_the_rim_not_its_woken_centre` (measurement_ui_tests.rs): a click on a small rim selects a `Vertex` instead of the rim. Likely our vertex or curve-point snapping wins over the rim.
3. `circular_items_measure_as_whole_rims_and_surfaces` (viewport.rs): "a pick across the seam toggles the same wall", 3 ≠ 1.
4. `extrude_takes_every_profile_of_a_sketch_clicked_in_the_browser` (preselect_tests.rs): clicking a sketch in the browser gives `Profile{sketch:2}` instead of both profiles of sketch 1. Likely the Curves-folder or curve-sketch browser change shifted sketch indices or row mapping.

## B. App faults Grok found during T02 testing

5. Double-clicking a curve in the Curves folder, or Edit on it, says "`N` is not a sketch". It should open the curve's own edit window.
6. The Pattern by points window rejects a second location pick and a coordinate-system pick. The engine command accepts both (`pattern.point_csys` with A, B, C works), so the window's input filter is wrong.
7. The Curves tab's Curve Color button opens Create Sketch. It should open the Appearance window with the picked curves (the same path as the Appearance panel's "Apply To: Curves").

## C. Four ui-egui tests that also fail on clean ca433fbab7

Look at these only after A and B; they may be upstream's or older fork work:
- `fillet_dialog_accepts_a_curved_display_triangle_hit`
- `a_sketch_curve_in_the_viewport_offers_the_sketch_menu`
- `appearance_popups_own_escape_restore_focus_and_leave_cancel_to_the_next_escape`
- `curved_face_hover_selection_and_dialogs_cross_the_seam`

Run each one on upstream 7303a6e46d. If it passes there, fix it like the tests in A. If it fails on upstream too, leave it and say so in the report.

## Done means

- The 4 tests in A pass on your branch. Section C is handled as described.
- 5, 6 and 7 work in the app at 1280×720, and each has a regression test in its existing area file.
- The engine filter `construct coordinate_system pattern_by_points move_from mesh` still passes (190).
- clippy -D warnings clean on doc, engine, sketch and ui-egui --lib.
- Your DONE entry is the report: each item, the root cause in one line, what you ran and what happened. Keep report and image files off the code branch.
