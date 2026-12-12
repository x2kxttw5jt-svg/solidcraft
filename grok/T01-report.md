# T01 report: Measure Feature window from toolbar

## What changed (file by file)

### `crates/ui-egui/src/dialogs.rs`
- Added `Dialog::for_command` handling for `inspect.measure_feature`, opening the existing Measure dialog with `default_measure_feature_kind()` (Save as parameter on by default).
- Added `default_measure_feature_kind()` helper so the feature command reuses the same form as `inspect.measure` but commits through `inspect.measure_feature` on OK.
- Registered `inspect.measure_feature` in the tool-modifier audit list (same selection-only behaviour as Measure).

### `crates/ui-egui/src/dialogs_dense.rs`
- When the Measure dialog has `save_param: true`, `Dialog::command()` reports `inspect.measure_feature` so the ribbon/search treat the open window as the Measure Feature command.

### `crates/ui-egui/src/lib.rs`
- Treat `inspect.measure_feature` like `inspect.measure` for ribbon tab selection: do not force a tab switch when starting the tool.

### `crates/ui-egui/src/measurement_ui_tests.rs`
- Added `measure_feature_toolbar_opens_window_without_running_command`: starting via `ui.start` opens the window with `save_param: true`, adds no timeline feature, shows no error status, and does not produce runnable command params until items are picked.

## Behaviour

- Toolbar, Curves Analyze panel, and command palette: `inspect.measure_feature` is interactive and opens the Measure window instead of `app.run(id, {})` (which failed on missing `items`).
- Scripts / control channel: calling `inspect.measure_feature` without `items` still goes through the engine and returns a validation error; no window is opened (`Dialog::for_command` is only used from `start_interactive`).
- OK stays disabled until picks satisfy `measure_feature_params` (existing logic via `measure_saves` and `apply_commands`).

## What I ran and results

```
cargo test -p solidcraft-ui-egui --lib measure_feature_toolbar
```
- Finished `test` profile in 29m 10s (first full link of the ui-egui test crate on this VM; later runs ~2s).
- `measurement_ui_tests::measure_feature_toolbar_opens_window_without_running_command ... ok`
- `test result: ok. 1 passed`

```
cargo test -p solidcraft-ui-egui --lib measure_save_as_parameter
```
- `measurement_ui_tests::measure_save_as_parameter_emits_measure_feature_command ... ok`
- `test result: ok. 1 passed`

```
cargo clippy -p solidcraft-ui-egui --all-targets -- -D warnings
```
- Exit code 0. Finished in 7m 39s. Only warning was deprecated `f32::EPSILON` in vendored `egui`, not in project code.

```
cargo xtask lists
```
- Exit code 1 with the known quarantine message for `theme_switches_refresh_cached_viewport_colours_without_remeshing` (ignored per brief).

An earlier parallel `cargo test` attempt was SIGKILL (exit 101) while two builds competed; the successful run used a single job.

Did not run `cargo build -p solidcraft` or manual app smoke test in this session.

## Unsure / notes

- Whether the open-window title should differ from plain Measure when started as Measure Feature (currently same `Kind::Measure` heading; ribbon command id differs via `save_param`).