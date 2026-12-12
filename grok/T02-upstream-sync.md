# T02: Bring the fork up to date with the upstream project

## The situation

- The fork's work branch `claude/curves-on-3d-sketch` holds **68 commits** of our own work, listed at the end of this brief.
- They sit on upstream commit `c135bd7709`, from 8 December.
- Since then, upstream `tangency-labs/solidcraft` `main` has moved on by about **8,800 commits**, and 4,635 files have changed, many of them refactored.
- A trial merge gives **64 files in conflict** (listed below).

## Pinned commits (use exactly these)

- **Our side:** `ca433fbab7`, the head of `claude/curves-on-3d-sketch` when this brief was written.
  - Work in progress (curve appearance and chain tolerances) will be merged on top later by Claude.
  - Don't try to include it.
- **Upstream side:** `7303a6e46d61ac3267dd994cf1aad729a31770d0`, which was upstream `main` when this brief was written.
  - Fetch it read-only: `git fetch https://github.com/tangency-labs/solidcraft.git 7303a6e46d61ac3267dd994cf1aad729a31770d0`.
  - **Never push anything to upstream.**

## What to do

1. **Make your branch:**
   `git switch -c grok/T02-upstream-sync ca433fbab7`
2. **Merge, don't rebase:**
   `git merge 7303a6e46d61ac3267dd994cf1aad729a31770d0`
   One merge commit keeps our 68 commits as they are and puts every conflict in one place.
3. **Resolve each conflict by this rule:**
   - **Keep upstream's code structure.** Their renames, moved modules, new APIs and deleted code win.
   - **Then re-apply our behaviour on top of it.** Every feature in our commit list must still work after the merge.
   - **Never drop an upstream change** to make ours fit, and never drop one of our features to make the merge easy.
   - Where upstream deleted or replaced something our feature used, move our feature onto the replacement.
   - **If you can't keep one of our features working, don't guess.** Leave a clear `// T02: ...` note and list it in your report.
4. **Watch these spots:**
   - **Pending format notes** (`crates/doc/src/format/pending/*.rs`):
     - ours must still compile and pass their round-trip tests;
     - if upstream folded pending notes into a released format version, keep ours pending and adjust them to the new format code.
   - **Pending locale files** (`assets/locales/pending/*.json`): keep ours, and drop any key upstream has since added to the main catalogs.
   - **Schemas** (`crates/engine/src/schema/`): our command params and results must still be described.
   - **`Cargo.lock` and `solidcore/Cargo.lock`:** take upstream's, then let cargo update them. Don't hand-merge them.
   - **Lists:** `tests/kernel-cases/EXEMPT` and `xtask/app-geometry.txt`. These shrink-only lists must keep upstream's entries; add ours only if our code still needs them.
5. **Check it:**
   - `cargo build -p solidcraft`
   - `cargo test -p solidcraft-doc --lib`
   - `cargo test -p solidcraft-sketch --lib`
   - `cargo check --tests -p solidcraft-engine`
   - `cargo clippy -p solidcraft-doc -p solidcraft-engine -p solidcraft-ui-egui --all-targets -- -D warnings`
   - `cargo xtask lists`
   - If your machine can, also `cargo test -p solidcraft-ui-egui --lib`.
6. **Push and report:**
   - Push `grok/T02-upstream-sync`.
   - Your report (`grok/T02-report.md`, the last commit) must list every conflicted file with one line on how you resolved it.
   - It must also list every one of our commits it touched, and the real output of the checks above.
   - **No conflict markers may be left in any file.**

## Files in conflict (trial merge of ca433fbab7 with 7303a6e46d61ac3267dd994cf1aad729a31770d0)

- `crates/doc/Cargo.toml`
- `crates/doc/src/construct.rs`
- `crates/doc/src/document.rs`
- `crates/doc/src/eval.rs`
- `crates/doc/src/eval_cost_tests.rs`
- `crates/doc/src/feature_refs.rs`
- `crates/doc/src/format.rs`
- `crates/doc/src/format_offsets.rs`
- `crates/doc/src/model_cache.rs`
- `crates/doc/src/params.rs`
- `crates/doc/src/placement_reuse.rs`
- `crates/doc/src/profile_refs.rs`
- `crates/doc/src/project.rs`
- `crates/doc/src/tests.rs`
- `crates/engine/src/browser_find.rs`
- `crates/engine/src/cmd/browser.rs`
- `crates/engine/src/cmd/component_matrix.rs`
- `crates/engine/src/cmd/construct.rs`
- `crates/engine/src/cmd/edit.rs`
- `crates/engine/src/cmd/features.rs`
- `crates/engine/src/cmd/features_more_tests.rs`
- `crates/engine/src/cmd/file.rs`
- `crates/engine/src/cmd/joints.rs`
- `crates/engine/src/cmd/mod.rs`
- `crates/engine/src/cmd/selection.rs`
- `crates/engine/src/cmd/sketch.rs`
- `crates/engine/src/cmd/sketch_3d_frame_tests.rs`
- `crates/engine/src/cmd/sketch_modify.rs`
- `crates/engine/src/lib.rs`
- `crates/engine/src/schema/construct.rs`
- `crates/engine/src/schema/features.rs`
- `crates/engine/src/schema/features_tests.rs`
- `crates/engine/src/schema/file.rs`
- `crates/engine/src/schema/save_mesh_tests.rs`
- `crates/engine/tests/unit/construct_tests.rs`
- `crates/engine/tests/unit/schema/file_tests.rs`
- `crates/engine/tests/unit/schema/sketch_3d_tests.rs`
- `crates/io/src/lib.rs`
- `crates/io/src/native_cad/design.rs`
- `crates/kernel-solidcore/src/lib.rs`
- `crates/kernel-solidcore/src/step_in/mod.rs`
- `crates/render/src/lib.rs`
- `crates/sketch/src/link.rs`
- `crates/sketch/src/model.rs`
- `crates/sketch/src/offset_topology.rs`
- `crates/sketch/src/pattern.rs`
- `crates/sketch/src/profiles3d.rs`
- `crates/ui-egui/src/browser.rs`
- `crates/ui-egui/src/dialogs.rs`
- `crates/ui-egui/src/dialogs_all_tests.rs`
- `crates/ui-egui/src/dialogs_appearance.rs`
- `crates/ui-egui/src/dialogs_dense.rs`
- `crates/ui-egui/src/navigation_bar_view.rs`
- `crates/ui-egui/src/preview.rs`
- `crates/ui-egui/src/selection.rs`
- `crates/ui-egui/src/selection_mode_tests.rs`
- `crates/ui-egui/src/snap_wake.rs`
- `crates/ui-egui/src/timeline_2d/deps.rs`
- `crates/ui-egui/src/tool_form.rs`
- `crates/ui-egui/src/toolbar.rs`
- `crates/ui-egui/src/viewport.rs`
- `solidcore/Cargo.lock`
- `tests/kernel-cases/EXEMPT`
- `xtask/app-geometry.txt`

## Our 68 commits (oldest first). Each must still work after the merge

- `9ec7cd8028` Fork-only: browser Pages preview and skip upstream Pages/Flatpak on forks (#11)
- `13a59a694d` Browser: Add to New Group on item context menus (#2)
- `1ab7e364cc` Extrude: optional Along direction with distance measured along it (#7)
- `67bd2bd30c` Measure: save a live distance or size from the Measure dialog as a read-only timeline parameter (#5)
- `4faa2d05de` Fork-only: fix Pages concurrency and preserve edge/preview on deploy (#14)
- `4a16a2e997` Fork integration: NX chaining (#13)
- `dee9dc9fbe` Fork integration: extrude model edges (#15)
- `a21a01caef` Extrude: Join auto-operation for model-edge profiles outward (#18)
- `4f21a340cb` Fix fillet curve rule bar clicks and default face_edges chaining (#21)
- `336d1bfbe7` Fork integration: Appearance colors (#16) + NX coordinate systems (#17) (#25)
- `55efbf1cc8` Pages: non-planar edge extrude for browser testing (#24)
- `33bec568b1` Fork integration: CSYS Dynamic/Offset (#19) + Pattern at points/CSYS (#20) (#27)
- `810801d2f7` Fork integration: STEP import/export for 3D curves (#22) (#28)
- `3ee43e343b` Measure: fix Save as parameter preview for grouped bodies and construct refs (#26)
- `0cb17219e3` Fix open model-edge extrude defaulting to ruled sheet bodies (#33)
- `0ac9ada8c2` UI: add Curves ribbon tab for model curve commands (#31)
- `44044d8266` Fix pattern by point/CSYS missing from Arrange ribbon and Type dropdown (#34)
- `210836b95a` Appearance: wire Reference geometry Apply To for construction and CSYS (#35)
- `3106b540b1` Fix curve rule bar clicks before viewport input (#32)
- `b9648055f4` Fork integration: Helix model curve with STEP spline export (#30)
- `0b9baff97e` STEP export: give component exports an empty curve list so the desktop build compiles
- `ba1543b54a` Standalone curves: curve-flagged 3D sketches in a Curves folder, slotted 3D arcs
- `7d2efc5713` Fix engine test compile errors: Measure tests' Session, arc test float type
- `68ee97eb0e` Run cargo fmt on the app and solidcore workspaces
- `5e94e6e788` Fix fork CI: kernel Clippy lints, wire_curves in solidcore STEP tests
- `3a97b7d20a` Audit fixes: no panics, kernel paths through approved crates, neutral comments
- `bcb970436b` Quadrant snaps on circles and arcs
- `0dd438ac3c` Extrude from skew model edges: honour direction, sides and start offset
- `128a58216c` Saved Measure: one shared measure module, exact edges, sketch items
- `a036a9e34a` Extrude Along: test a round profile leaned off the normal
- `cb1c45d2b0` Vector picker: one way to give a direction, for Measure and Extrude
- `93df396430` Fix CI builds broken by earlier fork changes
- `ef0dba3b56` Clear CI lint failures in the kernel and doc crates
- `abedd87546` Merge upstream main into the curves branch
- `cc748743c0` Move the fork's app-side vector maths onto kernel calls
- `a08ea99280` Clear the remaining CI lint failures from earlier fork code
- `a75dd15ae3` Fix coordinate systems, helix, Pattern on Points and STEP splines
- `525f21dc2b` Move between coordinate systems; chain rule schemas
- `563369e5af` Sweep along a model helix exactly
- `200c3ff800` Honour or refuse chain settings; fix CI test, lint and translation gaps
- `b83e1d1f8c` Sample STEP splines without a flagged capacity call
- `ee18267c57` Fork CI: build two crates at a time
- `dd9537fe84` CI: free disk space on standard runners before heavy builds
- `4eab698891` Remove unused curve code; move helix maths; exact chain edge lookup
- `e7a128a0d5` Put the helix maths back in the doc crate for now
- `4ad5ad5ef3` Add a standalone Intersection Curve tool
- `0d1c67d1f0` CI: add swap on standard runners
- `852bccc59f` Show 3D curves in the dialog preview
- `4d57e18511` Draw dialog preview curves on the preview's own line layer
- `3b588f9ce3` Show previewed 3D curves over the bodies
- `55af22b698` Intersection Curve: pick standalone curves as entities and tools
- `3f9c6067e2` Browser: list standalone curves in a Curves folder, not Construction
- `f4873d6f6d` Standalone curves as one shared reference
- `592f5d0be8` Live-test fixes: coordinate system picks, rule bar, sheet extrude, line types
- `02bf50098c` Feature-curves fillet, helix edge axis, Curves tab opens curve dialogs
- `c099efcdc4` Draft pull along a shared vector: follow a 3D line, edge, axis or plane
- `17700405bb` Intersection Curve: return edges that lie in the cutting plane
- `4043c0250e` Standalone curve windows: point snap filter and on/off button
- `1a562b88ac` Point snapping: quadrants that follow their curve, and standalone arcs' centres
- `1e38ee63a3` Snap to a point on a curve or a face for 3D curves
- `b2e86eb280` Snap to where curves cross, or a curve meets a face, for 3D curves
- `3212a366f4` Snap to a curve's control points for 3D curves
- `7628fbfc9a` Show each 3D curve point's reference, predicted type and arc length
- `0cd4d8647e` Give the selection filters and edge and face rules their own icons
- `2ac0fd1338` Let the selection filters narrow a tool window's picks
- `1a84ab8853` Drop a needless conversion in Intersection Curve's in-plane edge check
- `9b90c57e48` Dim a pick filter that is switched off
- `ca433fbab7` Fix Feature curves, Chain between and Connected on solids

## Done means

- The branch builds, and the checks above pass. Old failures that also fail on upstream's own `main` are listed as such, not fixed.
- No conflict markers are left, and no upstream change was dropped.
- Every feature in the list above still works. Claude will check them in the app.
- The report is complete.
