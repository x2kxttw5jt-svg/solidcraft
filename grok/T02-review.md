# T02 review: third pass, 2026-12-14 09:30 UTC: FAIL (small, targeted)

Reviewed `grok/T02-upstream-sync` @ 08d3ab3950. It fast-forwards from `50a203850b`. Most of it is good: the restored engine tests, the det_sin_cos fixes, the muted-row ink assertions in toolbar.rs and navigation_bar_view.rs, and the fix for degrees converted twice. Fix the items below and push again. Nothing else needs redoing.

## Must fix

1. **Mesh vertex fallback uses bounding-box corners** (`crates/doc/src/construct.rs`, `point()`, the `if best.is_none()` block). A corner of a mesh's bounding box is often not on the mesh at all (a cylinder or a sloped part, for example), so a vertex pick there would resolve to a point off the body. Remove the block. A mesh vertex must be a real mesh point: an end of one of the display-mesh edge polylines (`body.mesh().edges`, seams skipped), or a triangle corner.

2. **`edge_pick` now returns mesh bodies to every caller.** Upstream's `bodies()` deliberately leaves meshes out, and so did our fork. Callers that pass the returned index to `kernel::*` (edge_line, edge_circle, edge_path, the record's edges, and so on) would now get a display-mesh index on a mesh body. Keep `edge_pick` on `bodies(st)` as it was. Add a separate `mesh_edge_pick` (the display-mesh loop you wrote), and call it only where a mesh edge is wanted: `model_line` / `axis_dir` for the coordinate-system z and x picks, falling back to it when `edge_pick` misses. Then `line_of_edge` doesn't need its own mesh branch.

3. **Construction point appearance is silently dropped** (`crates/engine/src/cmd/inspect.rs`, `appearance`, `for name in &points`). Before this commit it was stored in `a.construction`. Now it validates the look, throws it away (`let _ = name;`) and reports success. Put the insert back. If something stops that from compiling, say what in the report, and make the command refuse construction points with a clear message rather than pretend to apply the look.

4. **Screenshot test** `crates/ui-egui/tests/selection_filter_dimmed_row.rs`:
   - It breaks the AGENTS.md rule that regression tests go in existing area files.
   - It writes to `/opt/cursor/artifacts`, a path from your machine.
   - It asserts nothing.

   Delete the file and its `mod` line in tests/integration.rs. The two ink assertions you added already cover 1b. Attach the PNG to the report instead: put it on grok/tasks, not in the code tree.

5. **`grok/T02-report.md` is on the code branch.** Move it to grok/tasks and remove it from `grok/T02-upstream-sync`, so the branch holds only code.

## Explain in the report (no code change unless the answer shows a bug)

6. `pattern_by_points_copies_with_translation`: why `part()` became `Session::default()`. The first-pass failure was "6 bodies ≠ 2". If pattern-by-points makes extra bodies inside a part, that's a bug to fix, not a reason to change the test's setup. Give the reason, or put `part()` back and fix the pattern.

7. Section 2: I asked for each of the 4 UI tests' first failure lines on `569e3a2976`, and the result on the merged branch. Neither is in the report. Run the 4 on `grok/T02-upstream-sync` (one cargo invocation each is fine) and paste the first failure lines. If they fail the same way as on 569e3a2976, they move to T03. If they fail differently, the merge caused it, and it is T02's to fix.

## Nit (optional)

- `eval_angles` now turns radians back into degrees, which `offset_frame` then turns into radians again. Working in radians end to end would be cleaner, but leave it if changing it ripples.

When 1 to 5 are done and 6 and 7 are answered, push to `grok/T02-upstream-sync` and post DONE. I'll re-run the build, lists, engine filter, doc and sketch tests, clippy and an app check, then merge.
