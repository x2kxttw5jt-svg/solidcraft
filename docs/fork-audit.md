# Fork audit (T20)

What the fork adds on top of upstream (`git diff 201c9b5c48 HEAD`, the 90 fork commits), checked
against the rules in `AGENTS.md` and the skills it routes to. "Mechanical" rows are fixed in the
commits of this branch; "needs owner" rows are left open.

Checks run on the audited tree: `cargo xtask layers`, `ui-containers`, `lists`, `mesh-decisions`
and `kernel-stub` pass; `cargo xtask app-geometry` fails (rows 1–2).

| # | Where | Rule broken | Fix | Class |
|---|---|---|---|---|
| 1 | `crates/doc/src/construct.rs` (`arc_at`, `model_curve_helix_ends`, `point`), `curve.rs` (`CurveShape::mapped`), `curve_helix.rs` (`HelixGeometry::point_at`, `build`, `resolve_axis`, `resolve_axis_ref`), `curve_intersection.rs` (`edges_in_plane`), `project3d.rs` (`meeting`), `crates/engine/src/cmd/measure_sel.rs` (`plane_named`), `crates/sketch/src/wire.rs` (`arc_through_for_radius`, `tangent_arc_points`), `crates/kernel-solidcore/src/bridge.rs` (`bridge_chain_gaps`, `connected_chain_of_edges_within`) | Layers: app crates compute no geometry (`cargo xtask app-geometry`: 13 new sites, 2 gained) | Move the vector maths into `solidcore/` and call it; the ledger `xtask/app-geometry.txt` only shrinks, so it is not edited | needs owner |
| 2 | `crates/feature-measure/src/measure_sel.rs` (`describe`, `face_tris`, `measure_items`, `measure_quantity_along_direction`, `sketch_curve_item`), `measure_shape.rs` (`bulge`, `coverage`, `cylinder`, `from_round`, `line_line`, `parallel`, `plane_plane`, `slot_from_faces`, `slot_outline`); `crates/ui-egui/src/curve_marks.rs` (`draw`), `curve_points.rs` (`frames`, `from_frame`, `paint_tag`, `to_frame`, `track_hover`), `extrude_preview.rs` (`StraightPreview::compute`), `model_curve_pick.rs` (`crossing_at`), `tool_form/accessory.rs` (`curve_sample`), `viewport.rs` (`model_curve_line_at`, `pick_hits`) | Layers: same rule, new crate `feature-measure` and the UI crate (23 new sites, 2 gained) | Same: solidcore owns the maths, the feature and UI crates keep the choices | needs owner |
| 3 | `solidcore/crates/solidcore-step/src/wireframe.rs` (~349–369), `wireframe_helix.rs:61–78`, `solidcore/crates/solidcore-kernel/src/curve/circle_quadrants.rs:70–95` | Layers / kernel rules: one implementation of vector maths (each file carries its own `dot`, `cross`, `add`, `sub`, `scale`, `unit` on `[f64; 3]`) | `wireframe.rs` and `wireframe_helix.rs` use `solidcore-step`'s own `geom` helpers; `circle_quadrants.rs` uses `cad_geom::vector` (its `add` and `sub` made public). No new dependency edge; each keeps its own length threshold | fixed |
| 4 | `crates/sketch/src/model.rs:1118`, `crates/engine/src/schema/sketch_session.rs` (`custom_curve_colours`), `cmd/sketch.rs` (`sketch.options`) | Names: `colours` in a saved view field and a command parameter; upstream uses `color` in ids and keys | Renamed to `custom_curve_colors`. Legacy `custom_curve_colours` is read by a serde alias on the saved view and by `sketch.options`; new format-pending file `custom-curve-colors-rename.rs` with a read/write test | mechanical |
| 5 | `crates/engine/src/cmd/sketch.rs:507` | Names: command id `sketch.curve_colour` (UK spelling; sibling ids are `sketch.set_color`, `curve.set_color`) | Renamed to `sketch.curve_color` with its locale key, kernel-rig exemption line and tests. Designs do not store command ids, so no design alias is needed | mechanical |
| 6 | `crates/engine/src/schema/sketch_session.rs` (`CurveColourParams`, `CurveColourResult`), `cmd/sketch.rs` (`curve_colour`, `CURVE_COLOUR_CONTRACT`) | Names: UK spelling in Rust types; `CurveColorResult` already names the `curve.set_color` reply | `SketchCurveColorParams`, `SketchCurveColorResult`, `sketch_curve_color`, `SKETCH_CURVE_COLOR_CONTRACT` | mechanical |
| 7 | `assets/locales/pending/standalone-curves.json`, `sketch-curve-display.json`, `crates/ui-egui/src/context_menu.rs:2071` | Names: locale keys `ui.curve_colour`, `cmd.sketch.curve_colour` | `ui.curve_color`, `cmd.sketch.curve_color` in every locale | mechanical |
| 8 | ~100 comment and test-name lines in `crates/doc`, `engine`, `ui-egui`, `kernel`, `solidcore-step` (`construct.rs`, `curve_appearance.rs`, `curve_tests.rs`, the `format/pending/*.rs` test names, ...) | Names: "standalone curve" for what the feature, the `GeoRef` and every user-facing string call a model curve | Reworded to "model curve" (also the `Curves::standalone` test field and `Look::standalone` UI field) | mechanical |
| 9 | `crates/ui-egui/src/prefs/fields/appearance.rs:24`, `prefs.rs:5363`, `model_curve_color.rs`, locale keys `prefs.model_curve_colour*` | Names: preference `model_curve_colour` (UK) next to `color_vision`; but upstream also has `dimension_colour` and `drawing_*_colour` preferences, so both spellings exist | Pick one spelling for new preferences; renaming a stored preference needs a serde alias and a deliberate decision about the settings file | needs owner |
| 10 | `crates/ui-egui/src/edge_chain_bar.rs:268` | UI: raw `.on_hover_text` (ui-containers warning); tooltips go through the kit | `backing_on_hover_text` | mechanical |
| 11 | `assets/locales/pending/curves-tab.json` (`ui.heading_analyze`) | UI text: US spelling "ANALYZE" without an `en-GB` entry | Added `en-GB` "ANALYSE" | mechanical |
| 12 | `assets/locales/pending/*.json` added by the fork (83 keys without `de`, 144 without `ko`; e.g. `associative-measure.json`, `coordinate-system*.json`, `vector-picker.json`) | UI text: new labels need `de` and `ko` (the complete catalogs `ar`, `he`, `ja`, `vi`, `zh` are all present) | Added the 83 `de` and 144 `ko` messages to the fork's pending files | fixed |
| 13 | `ATTRIBUTION.md` (10 rows `crates/look/icons/design/svg/model/snap_*.svg`) | Assets: rows go in `attribution/pending/<slug>.md`, never into the table | Moved to `attribution/pending/snap-icons.md` | mechanical |
| 14 | `grok/check-output.txt` (4490 lines), `grok/T02-check-summary.txt`, `grok/run-checks.sh` | Repo hygiene: a captured tool log and run script committed at the root | Removed (owner approved, 25 Dec) | fixed |

## Checked, no finding

- **Crash safety:** the non-test code the fork added has no `unwrap`, `expect`, `panic!`,
  `unreachable!`, `todo!` or `unsafe` (the crates `doc`, `engine` and others also deny them by
  lint). Every runtime-length index (`arr[0..2]`, `faces[0]`, `pts[0]`, `d.inputs[i]`, dash
  patterns, preference indices) is behind a length check, a `min`, or an enumerate over the same
  collection.
- **Layers:** `cargo xtask layers` and `cargo xtask kernel-stub` pass; no truck or solidcore use
  outside the allowed crates.
- **Commands:** the ten fork commands (`construct.coordinate_system`, `curve.line`, `.spline`,
  `.arc`, `.helix`, `.intersection`, `.set_color`, `solid.pattern.point_csys`,
  `inspect.measure_feature`, `sketch.curve_color`) each have a contract and an output schema,
  `cmd.*` and (for ribbon commands) `help.*` messages and a `DOCUMENTED` entry;
  `schema/unconverted.txt` is untouched. No fork engine code opens a dialog.
- **UI:** no hard-coded colours in fork UI code (the one `[196, 199, 204]` is the default
  aluminium material of the Appearance dialog, data, not chrome); no second camera path; kit
  controls only. `cargo xtask ui-containers` has no fork violation after row 10.
- **Model decisions:** `cargo xtask mesh-decisions` passes, no new mesh decision site.
- **Other:** no commercial product or GPL project is named in fork text or code; fork tests live
  in area files (`curve_tests.rs`, `edge_chain_tests.rs`, ...), none is per bug.
