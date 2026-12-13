# T02 upstream sync report

Merge: `ca433fbab7` (curves fork) + upstream `7303a6e46d61ac3267dd994cf1aad729a31770d0` on `grok/T02-upstream-sync` (merge commit `827c7d37d9`). Integration head before this report: `fffbf542d4`.

## Fork features kept (curves / model geometry)

- 3D model curves (`curve.line`, `curve.arc`, `curve.spline`, `curve.helix`, intersection, set colour) in doc eval, engine commands, and ui-egui dialogs/viewport/browser.
- `ModelCurve` features, `Sel::ModelCurve` / `Hit::ModelCurve`, snap and sketch-pick integration.
- Curve point UI (`curve_points`), helix fields, coordinate-system construct dialog on upstream construct/coordinate-system module.
- Sketch curve appearance / `sketch.curve_colour` and appearance Apply To including Curves (sketch + model).
- Pending format notes and locale entries from the fork; fork-only fields on `FeatureKind`, sketch `Curve`, extents, delete-face chain rules, etc. wired through eval, IO, and tests.

## `// T02:` notes

None in the tree (no fork behaviour deliberately dropped without code).

## Conflicted files (resolution, one line each)

- `crates/doc/Cargo.toml` — upstream deps kept; fork curve/helix modules and deps merged in.
- `crates/doc/src/construct.rs` — upstream construct/GeoRef structure; fork model-curve refs and arc math via `DetMath`.
- `crates/doc/src/document.rs` — upstream document model; fork model-curve and curve-related feature kinds/fields preserved.
- `crates/doc/src/eval.rs` — upstream eval pipeline; fork model curves, colours, delete-face chain rule, placement reuse hooks restored.
- `crates/doc/src/eval_cost_tests.rs` — test literals updated for fork feature shapes on upstream types.
- `crates/doc/src/feature_refs.rs` — upstream refs; fork curve/model refs included.
- `crates/doc/src/format.rs` — upstream format version flow; fork pending notes and curve fields kept pending-compatible.
- `crates/doc/src/format_offsets.rs` — upstream offsets; fork field offsets merged.
- `crates/doc/src/model_cache.rs` — upstream cache; fork curve appearance/cache keys.
- `crates/doc/src/params.rs` — upstream params; fork curve/appearance params.
- `crates/doc/src/placement_reuse.rs` — upstream reuse rules; fork construct/placement behaviour.
- `crates/doc/src/profile_refs.rs` — upstream profile refs; fork 3d/profile hooks.
- `crates/doc/src/project.rs` — upstream projection; fork sketch/model curve projections in tests.
- `crates/doc/src/tests.rs` — upstream tests plus fork field expectations.
- `crates/engine/src/browser_find.rs` — upstream browser find; `ModelCurve` / feature naming.
- `crates/engine/src/cmd/browser.rs` — upstream browser cmds; model-curve selection paths.
- `crates/engine/src/cmd/component_matrix.rs` — upstream; fork selection types unchanged in spirit.
- `crates/engine/src/cmd/construct.rs` — upstream construct cmds; coordinate system + fork refs.
- `crates/engine/src/cmd/edit.rs` — upstream edit; fork curve colour / appearance commands.
- `crates/engine/src/cmd/features.rs` — upstream features; model curves and fork extent/delete rules.
- `crates/engine/src/cmd/features_more_tests.rs` — tests updated; `DetMath` in new curve/draft tests.
- `crates/engine/src/cmd/file.rs` — upstream file cmds; export/save keeps wire curves where fork added.
- `crates/engine/src/cmd/joints.rs` — upstream joints; merge corruption fixed, upstream structure kept.
- `crates/engine/src/cmd/mod.rs` — upstream command table; fork curve commands registered.
- `crates/engine/src/cmd/selection.rs` — upstream selection; `Sel::ModelCurve` and plane `feature` field.
- `crates/engine/src/cmd/sketch.rs` — upstream sketch cmds; fork 3d curve appearance fields.
- `crates/engine/src/cmd/sketch_3d_frame_tests.rs` — upstream 3d frame tests; fork curve command tests aligned.
- `crates/engine/src/cmd/sketch_modify.rs` — upstream modify; fork curve attrs in tests/commands.
- `crates/engine/src/lib.rs` — upstream exports; fork commands wired.
- `crates/engine/src/schema/construct.rs` — upstream schemas; coordinate system + fork construct params.
- `crates/engine/src/schema/features.rs` — upstream; model curve and fork feature params in schema.
- `crates/engine/src/schema/features_tests.rs` — schema tests for fork fields.
- `crates/engine/src/schema/file.rs` — upstream file schema; fork export fields.
- `crates/engine/src/schema/save_mesh_tests.rs` — upstream tests; fork mesh export keys.
- `crates/engine/tests/unit/construct_tests.rs` — upstream unit tests + fork construct cases.
- `crates/engine/tests/unit/schema/file_tests.rs` — file schema tests updated.
- `crates/engine/tests/unit/schema/sketch_3d_tests.rs` — 3d sketch schema tests updated.
- `crates/io/src/lib.rs` — upstream IO; fork native design fields.
- `crates/io/src/native_cad/design.rs` — upstream design IO; model curves and fork metadata.
- `crates/kernel-solidcore/src/lib.rs` — upstream solidcore bridge; fork kept behind upstream API.
- `crates/kernel-solidcore/src/step_in/mod.rs` — upstream step-in; no fork-only STEP behaviour dropped.
- `crates/render/src/lib.rs` — upstream render; model curve display hooks.
- `crates/sketch/src/link.rs` — upstream links; fork model/sketch link fields.
- `crates/sketch/src/model.rs` — upstream sketch model; `color`/`weight`/`line_style` on curves.
- `crates/sketch/src/offset_topology.rs` — upstream offset topology; fork tests/fields.
- `crates/sketch/src/pattern.rs` — upstream pattern; fork curve attrs in tests.
- `crates/sketch/src/profiles3d.rs` — upstream 3d profiles; fork wire/curve integration.
- `crates/ui-egui/src/browser.rs` — upstream browser UI; `ModelCurve` and construct picks.
- `crates/ui-egui/src/dialogs.rs` — upstream dialog framework; fork curve/appearance/coordinate-system wiring.
- `crates/ui-egui/src/dialogs_all_tests.rs` — dialog tests; fork command ids and picks.
- `crates/ui-egui/src/dialogs_appearance.rs` — upstream appearance; fork Curves Apply To and `sketch.curve_colour`.
- `crates/ui-egui/src/dialogs_dense.rs` — upstream dense layout; restored fork curve/coordinate-system rows.
- `crates/ui-egui/src/navigation_bar_view.rs` — upstream nav; selection filter module (icons via `selection_filter`).
- `crates/ui-egui/src/preview.rs` — upstream preview; model curve preview.
- `crates/ui-egui/src/selection.rs` — upstream selection masks; `MODEL_CURVES` and chain caps.
- `crates/ui-egui/src/selection_mode_tests.rs` — tests for fork pick modes/filters.
- `crates/ui-egui/src/snap_wake.rs` — upstream snap; `ModelCurve` and snap filter integration.
- `crates/ui-egui/src/timeline_2d/deps.rs` — upstream 2d timeline deps; fork curve kinds.
- `crates/ui-egui/src/tool_form.rs` — upstream tool form; geometry pick chain hide with edge rule bar.
- `crates/ui-egui/src/toolbar.rs` — upstream toolbar; curve commands in workspace.
- `crates/ui-egui/src/viewport.rs` — upstream viewport; model curve hits, snap filter `keeps`, sketch scope.
- `solidcore/Cargo.lock` — upstream lock regenerated (per brief).
- `tests/kernel-cases/EXEMPT` — upstream list kept; fork-only entries not added.
- `xtask/app-geometry.txt` — upstream shrink-only list kept.

## Our commits touched

All **68** commits on `claude/curves-on-3d-sketch` remain ancestors of this branch. Post-merge integration commits (non-exhaustive): `827c7d37d9` merge; `9f98dd9b4c` ui-egui compile fixes; `21f976dd5c` sketch.curve_colour / eval hashing; `9da9249c8d` test/clippy drift; `fffbf542d4` UI wiring + DetMath clippy fixes; this report commit.

## Check output

See `grok/T02-check-summary.txt` for exit codes. Full command logs are in `grok/check-output.txt` (includes failed combined clippy and ui-egui test runs due to **OOM SIGKILL** linking the `solidcraft-ui-egui` test crate on this VM; per-crate clippy with `-D warnings` succeeded for doc, engine lib+tests, and ui-egui lib+tests separately).