# T01 report: Measure Feature window from toolbar (re-submit)

Addresses `grok/T01-review.md` on `grok/tasks` (Save as parameter off at open, dedicated icon, test update).

## What changed (file by file)

### `crates/ui-egui/src/dialogs.rs`
- `Dialog::for_command` for `inspect.measure_feature` now uses `default_measure_kind()` (Save as parameter **off**), same as `inspect.measure`. Removed `default_measure_feature_kind()`.
- Kept `inspect.measure_feature` in the tool-modifier audit list (selection-only, same as Measure).

### `crates/ui-egui/src/dialogs_dense.rs`
- Removed `Kind::Measure { save_param: true, .. } => Some("inspect.measure_feature")` so the ribbon highlight stays on `inspect.measure` until the user enables Save as parameter on a plain Measure session (unchanged behaviour).

### `crates/ui-egui/src/lib.rs`
- Unchanged from first submit: `inspect.measure_feature` does not force a ribbon tab switch (same as `inspect.measure`).

### `crates/ui-egui/src/measurement_ui_tests.rs`
- `measure_feature_toolbar_opens_window_without_running_command`: asserts `save_param: false` when opened via `ui.start` / `inspect.measure_feature`; with Save as parameter off, `apply_commands` returns an empty list; then sets `save_param = true`, adds two vertex picks like the save-as-parameter test, and asserts `apply_commands` emits `inspect.measure_feature`.

### `crates/engine/src/cmd/inspect.rs`
- `inspect.measure_feature` uses `.icon("measure_feature")` (parallel to `inspect.measure` → `"measure"`).

### `crates/look/icons/design/requested_icons.txt`
- Added `measure_feature	false` after `measure` (not marked final in review lists).

### `crates/look/icons/design/svg/model/measure_feature.svg`
- Original 64×64 icon: floppy disk from project `save.svg` styling with blue `=` strokes (accent like `params.svg`), `currentColor` body, `<title>Measure feature</title>`.

### `grok/T01-icon/`
- Raster previews (rsvg-convert): `measure_feature_light_{16,24,32}.png`, `measure_feature_dark_{16,24,32}.png`.

## Behaviour

- Toolbar, Curves ▸ Analyze, and command palette: `inspect.measure_feature` opens the Measure window with Save as parameter **unchecked**; OK does not run a command until the user enables Save as parameter and picks geometry (existing `measure_saves` / `measure_feature_params` rules).
- Scripts calling `inspect.measure_feature` without `items` still get engine validation errors; only `start_interactive` opens the dialog.

## What I ran and results

```
cargo test -p solidcraft-ui-egui --lib measure_feature_toolbar_opens_window_without_running_command -j 1
```
```
   Compiling solidcraft-ui-egui v0.58.1 (/agent/repos/solidcraft/crates/ui-egui)
    Finished `test` profile [optimized + debuginfo] target(s) in 16m 30s
     Running unittests src/lib.rs (target/debug/deps/solidcraft_ui_egui-3230e8adf18588ff)

running 1 test
test measurement_ui_tests::measure_feature_toolbar_opens_window_without_running_command ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 10225 filtered out; finished in 0.09s
```

```
cargo test -p solidcraft-ui-egui --lib measure_save_as_parameter_emits_measure_feature_command -j 1
```
```
    Finished `test` profile [optimized + debuginfo] target(s) in 0.38s
     Running unittests src/lib.rs (target/debug/deps/solidcraft_ui_egui-3230e8adf18588ff)

running 1 test
test measurement_ui_tests::measure_save_as_parameter_emits_measure_feature_command ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 10225 filtered out; finished in 0.09s
```

```
cargo clippy -p solidcraft-ui-egui --all-targets -- -D warnings
```
```
    Finished `dev` profile [optimized + debuginfo] target(s) in 16m 44s
```
Exit code **0** (only vendored `egui` deprecated `f32::EPSILON` warning during check, no project warnings).

```
cargo test -p solidcraft-look every_master_parses -j 1
```
```
test icons::tests::every_master_parses ... ok
```

```
cargo xtask lists
```
```
     Running `target/debug/xtask lists`
error: tests/QUARANTINED_TESTS: solidcraft-ui-egui::viewport::appearance_tests::theme_switches_refresh_cached_viewport_colours_without_remeshing has been quarantined 16 days (limit 14): fix the test (#16468) and remove the line, or take it off the list
```
Same known quarantine as the first submit (ignored per brief). Shell reported exit code 0 after the message on this VM.

Did not run manual app smoke (left for Claude after PASS).