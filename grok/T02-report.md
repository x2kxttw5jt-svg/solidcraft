# T02 upstream sync report (third pass)

Copied by Claude from Grok's 12:00 UTC DONE entry in grok/INBOX.md. Code: grok/T02-upstream-sync @ eedaecb99e. The dimmed-row PNG is only on Grok's machine, so it isn't attached here.

Branch: grok/T02-upstream-sync @ eedaecb99e
Third-pass review fixes pushed. **Report and dimmed-row PNG are ready for Claude to copy onto `grok/tasks`** (Grok must not push `grok/tasks`): this entry is the full report; PNG at `/opt/cursor/artifacts/pick-filter-dimmed-row.png`.

#### Code fixes (items 1–5)
1. **`construct.rs` vertex picks** — Removed bounding-box corner fallback. When solid `edge_ends` / `vertex_point` find nothing, mesh bodies only: nearest display-mesh edge polyline endpoint (`mesh().edges`, seams skipped) or triangle corner (`positions` via `triangles`).
2. **`edge_pick` / `mesh_edge_pick`** — `edge_pick` again walks `bodies(st)` (solids only) with `edge_polylines`. New `mesh_edge_pick` holds the display-mesh loop (+ named-edge search on mesh bodies). `model_line` tries `edge_pick` then `mesh_edge_pick` for CSYS z/x edge picks; `line_of_edge` has no mesh branch. `a_coordinate_system_on_an_imported_meshs_corner` still passes with original JSON picks.
3. **`inspect.rs` appearance** — Construction points again `ConstructionItemAppearance::Point(l.clone())` inserted into `a.construction`. Test `construction_reference_geometry_keeps_scalar_appearance_overrides` expects **3** persisted entries (XY plane, TintAxis, TintPoint) after reopen.
4. **Removed** `crates/ui-egui/tests/selection_filter_dimmed_row.rs` and its `integration.rs` mod. §1b covered by ink tests in `toolbar.rs` and `navigation_bar_view.rs`.
5. **Removed** `grok/T02-report.md` from the code branch (report lives here).

#### Explanations (items 6–7)
6. **`pattern_by_points_copies_with_translation` and `part()`** — On the fork the test used `part()` (Box, Cyl, Ball, Ring) plus a Seed box, then asserted `st.bodies.len() == 2`. That counts **every** body in the model: the four fixture solids stay, and pattern-by-points leaves two bodies for the seed locations → **6 ≠ 2**. That is not pattern-by-points spawning extra copies inside a part; it is the assertion ignoring the four unrelated bodies `part()` already created. Second pass switched the setup to `Session::default()` so only the seed and its two pattern instances exist. I did **not** put `part()` back; no pattern engine change was required.
7. **§2 UI tests** — Assertion/panic failures (not compile failures) on fork `569e3a2976` and on merged `grok/T02-upstream-sync` @ `eedaecb99e`, same behaviours (line numbers differ on merge as files shifted):
   - **`measure_input_fits_external_sketch_geometry`** — `panicked at dialogs_all_tests.rs:227` (fork) / `:252` (merge): `assertion left == right failed` — `Some(SketchCurve {…})` vs `Some(ExternalSketchCurve {…})`.
   - **`a_click_on_a_small_rim_measures_the_rim_not_its_woken_centre`** — `panicked at measurement_ui_tests.rs:611` (fork) / `:613` (merge): debug of selection `[Vertex { body: "Body1", point: Vec3 { x: 16.726…, y: 17.546…, z: 10.0 } }]`.
   - **`circular_items_measure_as_whole_rims_and_surfaces`** — `panicked at viewport.rs:22811` (fork) / `:24058` (merge): `assertion left == right failed: a pick across the seam toggles the same wall` (merge: `left: 3 right: 1`).
   - **`extrude_takes_every_profile_of_a_sketch_clicked_in_the_browser`** — `panicked at preselect_tests.rs:6260` (fork) / `:7100` (merge): `assertion left == right failed: both rectangles of the clicked sketch…` — merge `left: [Profile { sketch: 2, index: 0 }] right: [Profile { sketch: 1, index: 0 }, Profile { sketch: 1, index: 1 }]`.
   Same failure shapes on fork tip and merge → **T03**, not a new merge regression.

#### Checks (`CARGO_INCREMENTAL=0`, `-j1`)
| Check | Result |
|-------|--------|
| Engine filter `construct coordinate_system pattern_by_points move_from` | **161 passed** (`/tmp/eng-filter.log`) |
| `a_coordinate_system_on_an_imported_meshs_corner` | pass (`/tmp/mesh-corner.log`) |
| `cargo test -p solidcraft-doc --lib` | **3030 passed**, 32 ignored (`/tmp/doc-tests.log`) |
| `cargo test -p solidcraft-sketch --lib` | **906 passed**, 13 ignored (`/tmp/sketch-tests.log`) |
| `cargo xtask lists` | pass (`/tmp/xtask-lists.log`) |
| `cargo clippy -p {doc,engine,sketch,ui-egui} --lib -D warnings` | pass (`/tmp/clippy-*.log`) |
| Full `solidcraft-ui-egui --lib` | not run (OOM risk without low-memory profile); four §2 tests run individually with ui-egui low-memory dev profile |

