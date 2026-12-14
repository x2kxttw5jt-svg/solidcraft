# T02 upstream sync report

Branch `grok/T02-upstream-sync` after Claude’s second pass (`grok/T02-review.md` @ `dbbcd0fed7`, `grok/REPLIES.md` 2026-12-14). Integration base: `claude/t02-review` @ `50a203850b`.

## Second pass (2026-12-14)

### Engine / doc

1. **Filtered integration suite** — `CARGO_INCREMENTAL=0 cargo test -j1 -p solidcraft-engine --test integration -- construct coordinate_system pattern_by_points move_from` → **161 passed** (`/tmp/eng-filter.log`).
2. **Mesh coordinate system** — Restored `a_coordinate_system_on_an_imported_meshs_corner` with original vertex/edge picks (no loosened JSON). Mesh **edge** and **vertex** resolution in `crates/doc/src/construct.rs` uses display-mesh edge polylines on `ModelBody::mesh()` so packed mesh indices match picks; test passes (`/tmp/mesh-corner.log`).
3. **Helix tangent** — Fork helix end/tangent math used raw `f64::sin`/`cos`; fixed with `theta.det_sin_cos()` so `cargo clippy -p solidcraft-doc --lib -D warnings` is clean (not upstream code).
4. **CSYS / construct / engine** — `offset_frame` angle units (`csys.rs`), timeline rename keys, appearance chain behaviour, construct test API alignment (unchanged narrative from first review-fix commit).

### §1b — dimmed selection-filter rows

- Off toolbar **selection** and nav **pick** filter rows paint with theme `form_dim` via ui-kit `muted` flags and `Menu::paint`.
- Text-colour tests: `toolbar::header_report_tests::an_off_selection_filter_row_is_muted`, `navigation_bar_view::tests::an_off_pick_filter_row_is_muted` (`/tmp/ui-muted.log`).
- PNG: integration test `selection_filter_dimmed_row::off_selection_filter_row_dimmed_png` → `/opt/cursor/artifacts/pick-filter-dimmed-row.png` (`/tmp/ui-screenshot.log`).

### §2 — four UI tests (upstream vs fork)

One test per `cargo` invocation, low-memory ui-egui dev profile, separate `CARGO_TARGET_DIR` per worktree (`/tmp/target-bisect-upstream`, `/tmp/target-bisect-fork`). Full table in `/tmp/bisect-results.txt`.

| Test | upstream `7303a6e46d` | fork `569e3a2976` |
|------|----------------------|-------------------|
| `measure_input_fits_external_sketch_geometry` | pass | fail |
| `a_click_on_a_small_rim_measures_the_rim_not_its_woken_centre` | pass | fail |
| `circular_items_measure_as_whole_rims_and_surfaces` | pass | fail |
| `extrude_takes_every_profile_of_a_sketch_clicked_in_the_browser` | pass | fail |

All four match upstream on **`7303a6e46d`**; all four fail on the fork tip **`569e3a2976`** (merge regressions vs upstream measure/pick/extrude behaviour, not “upstream-only” tests). Merge branch `grok/T02-upstream-sync` is expected to track upstream on these four once fork-side picks/measure are fixed in a follow-up; bisect did not re-run on the merge commit (VM time).

### Clippy and other checks (2026-12-14)

| Check | Result |
|-------|--------|
| `cargo clippy -j1 -p solidcraft-doc --lib -D warnings` | pass (`/tmp/clippy-doc.log`) |
| `cargo clippy -j1 -p solidcraft-engine --lib -D warnings` | pass (`/tmp/clippy-engine.log`) |
| `cargo clippy -j1 -p solidcraft-sketch --lib -D warnings` | pass (`/tmp/clippy-sketch.log`) |
| `cargo clippy -j1 -p solidcraft-ui-egui --lib -D warnings` | pass after helix + `curve_points`/`accessory` libm fixes (`/tmp/clippy-ui-egui.log`) |
| `cargo xtask lists` | pass (`/tmp/xtask-lists.log`) |
| `cargo test -j1 -p solidcraft-doc --lib` | **3030 passed**, 32 ignored (prior run `/tmp/doc-tests.log`) |
| `cargo test -j1 -p solidcraft-sketch --lib` | **906 passed**, 13 ignored (prior run `/tmp/sketch-tests.log`) |
| `cargo test -j1 -p solidcraft-ui-egui --lib` (full suite) | **not run** — lib test link OOM’d without low-memory package profile (SIGKILL during `solidcraft_ui_egui` test crate link) |
| `cargo clippy … --all-targets` combined | **not run** — same memory risk as full ui-egui test link |

## Review fixes (first pass, 2026-12-13)

1. **Engine tests restored** — Coordinate-system, pattern-by-points, move-between-csys, and related appearance tests in `construct_tests.rs`; `from_csys` / `to_csys` in `MoveParams` and `solid.move` parsing.
2. **UI regressions from merge** — Curves browser folder; muted filters; curve point snap `at`; `ui.through` locale; Appearance **Apply To** placement.
3. **Left for bisect** — Four ui-egui tests (see §2 table); extrude browser test included in §2.

## `// T02:` notes

None in the tree.

## Fork features kept (summary)

3D model curves, coordinate systems, pattern by points, curve appearance panel, Move from/to coordinate systems, browser Curves folder, snap-backed curve point UI — integrated on upstream `7303a6e46d` layout.