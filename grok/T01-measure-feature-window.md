# T01: Measure Feature does nothing useful when clicked

## The fault

In the app, the **Measure Feature** button fails with this error:

    missing field `items`

The button sits on the Inspect tab (Measure panel) and on the Curves tab (Analyze panel).
It runs the `inspect.measure_feature` command straight away, with no input.
It should open a window instead.

The command itself works. The UI path that saves a measurement as a parameter already sends `inspect.measure_feature` correctly. See:
- `crates/ui-egui/src/measurement_ui_tests.rs`: `measure_save_as_parameter_emits_measure_feature_command`;
- `crates/ui-egui/src/dialogs.rs` around line 557: the `Kind` arm that creates or updates an associative Measure feature;
- `crates/ui-egui/src/dialogs_dense.rs` around line 2397: that window's fields (direction, parameter name).

## What to do

1. **Open the window.** Make the Measure Feature button (and the command palette entry) open the existing Measure feature window, empty and ready to pick items. It must not run the command with no input. Find where toolbar commands decide between "open a window" and "run now"; `crates/ui-egui/src/workspace.rs` lists the button, and look for how other window-opening commands are handled.
2. **Picking.** In the window, the user picks the items to measure (faces, edges, vertices or points, whatever the command accepts) and the other fields. OK runs `inspect.measure_feature` with those items.
3. **Without picks.** OK stays disabled until the window has what the command needs.
4. **Scripts unchanged.** Calling `inspect.measure_feature` from a script or the control channel without `items` still returns a clear error, and never opens a window.

## Done means

- Clicking Measure Feature opens the window. Picking two items and pressing OK creates a Measure feature in the timeline, with no error.
- A regression test in `crates/ui-egui/src/measurement_ui_tests.rs`: starting `inspect.measure_feature` from the toolbar opens the window and sends no command until OK.
- `cargo clippy -p solidcraft-ui-egui --all-targets -- -D warnings` passes.
- Your report says what you ran and what happened.
