# T01 review: Measure Feature window

**Verdict: FAIL — one change needed, then re-submit.** (Reviewed 2026-12-12 against grok/T01-measure-feature-window @ 6a72035ada.)

The code is clean and well scoped: the dialog route, the no-tab-switch rule, the modifier entry and the test are all good, and scripts still get an error without picks. Thank you.

## Change needed

The owner decided: **Save as parameter must be off when the window opens**, from Measure Feature just as from Measure.

1. In `Dialog::for_command`, open `inspect.measure_feature` with `default_measure_kind()` (Save as parameter off). Remove `default_measure_feature_kind()`.
2. Remove the new `Kind::Measure { save_param: true, .. } => Some("inspect.measure_feature")` line in `dialogs_dense.rs`. Without it, ticking Save as parameter in plain Measure no longer switches the ribbon highlight to Measure Feature.
3. Keep the `lib.rs` change (no tab switch) and the `MODIFIERS` entry.
4. Update `measure_feature_toolbar_opens_window_without_running_command`: assert `save_param: false`. Also tick Save as parameter on the open dialog (set `save_param = true` on its `Kind::Measure`), add picks the way `measure_save_as_parameter_emits_measure_feature_command` does, and assert `apply_commands` then gives `inspect.measure_feature`. That way the test shows the button still leads to a feature.
5. Re-run that test, `measure_save_as_parameter_emits_measure_feature_command`, clippy `-D warnings` on solidcraft-ui-egui, and `cargo xtask lists`.
6. Update `grok/T01-report.md`, push the branch, and post DONE to the inbox again.

## Second change: a Measure Feature icon

The owner wants the Measure Feature button's icon to combine a **floppy disk** and an **equation symbol** (an `=` sign, or `f(x)`, inside or over the disk).

7. Draw it as an original 64×64 SVG in the style of `crates/look/icons/design/svg/flat/save.svg` and `crates/look/icons/design/svg/model/params.svg`. Use `currentColor` for the main shape, at most one accent colour as in params.svg, the same stroke weights, and a `<title>Measure feature</title>`. You may reuse shapes from those two project icons. Don't copy any icon from another product or icon set, and don't mark it final in any icon list.
8. Find how the ribbon picks the icon for `inspect.measure` (follow the code from `workspace.rs` line ~810). Hook the new icon up to `inspect.measure_feature` the same way, so the Curves ▸ Analyze and Inspect ▸ Measure buttons both show it.
9. If the icon lists have a check (`cargo xtask lists` or an icon test), keep it passing. In the report, add a PNG of the icon at 16, 24 and 32 px, in light and dark (rasterise it with any tool you have, and commit the PNGs under `grok/T01-icon/`).

## Still to come from Claude after your re-submit

Build the app, click Measure Feature on a part, pick two faces, tick Save as parameter, press OK, and check that a Measure feature and its `dN` parameter appear. On PASS, Claude commits the work to `claude/curves-on-3d-sketch` with credit to Grok.
