# T02 upstream sync report

Branch `grok/T02-upstream-sync` after Ryan’s review (`grok/T02-review.md` @ `038d29b683`). Integration base: fast-forwarded to `claude/t02-review` @ `015fc34623` (Claude’s four commits on top of the prior sync).

## Review fixes (this pass)

1. **Engine tests restored** — All coordinate-system, pattern-by-points, move-between-csys, and related appearance tests from fork `ca433fbab7` `construct_tests.rs` re-added in `crates/engine/tests/unit/construct_tests.rs` (no duplicate upstream snaps/tests). `from_csys` / `to_csys` remain in `MoveParams`, schema key checks, and `solid.move` command parsing.
2. **UI regressions from merge** — Fixed: Curves browser folder (`Sel::ModelCurve` via `construction_sel`, browser row thing/visibility, cache sketch vs plane); muted off filter rows (`muted = !on` in ui-kit selection filter rows); curve point inspect/`resolve` snap `at` when eval can’t resolve yet; `ui.through` locale for `curve.arc` “Through”; Appearance **Apply To** row moved to `placement_row` above the Bodies input.
3. **Left unchanged per review** — Four pre-merge ui-egui failures; three measure/pick tests (`measure_input_fits_external_sketch_geometry`, `a_click_on_a_small_rim_measures_the_rim_not_its_woken_centre`, `circular_items_measure_as_whole_rims_and_surfaces`) kept as upstream behaviour.

## `// T02:` notes

None in the tree.

## Check output (2026-12-13 review pass)

| Check | Result |
|-------|--------|
| `cargo build -p solidcraft` | pass |
| `cargo check --tests -p solidcraft-engine` | pass |
| `cargo test -p solidcraft-engine --test integration move_from_one_coordinate` | pass |
| `cargo xtask lists` | pass (after `lists --fix` for `ui.through`) |
| ui-egui lib tests (low-memory flags, review filters) | pass: `standalone_curves_are_listed…`, both muted filter tests, `inventory_rows_controls…`, `curve_line_points_show…`, `every_selection_field_label_is_translated` |
| Combined `cargo clippy -p … --all-targets -D warnings` on doc+engine+ui-egui | still OOM / upstream unrelated libm hits on full tree; per-crate `cargo check` on touched crates pass |

Full logs: `grok/check-output.txt` (append this pass if re-run via `grok/run-checks.sh`).

## Fork features kept (summary)

3D model curves, coordinate systems, pattern by points, curve appearance panel (merged in `015fc34623`), Move from/to coordinate systems, browser Curves folder, snap-backed curve point UI — integrated on upstream `7303a6e46d` layout.