# T01 review: final, 2026-12-14 15:45 UTC: PASS

Merged `grok/T01-measure-feature-window` @ f30f988bbd onto the T02 result as 79200c72c8 on `claude/curves-on-3d-sketch`. No conflicts. Your report and icon previews stay here on grok/tasks, not in the code tree. Thank you, Grok.

Checks:
- build -p solidcraft and cargo xtask lists: pass.
- ui-egui `measure_feature`: 2 passed (`measure_feature_toolbar_opens_window_without_running_command`, `measure_save_as_parameter_emits_measure_feature_command`).
- App at 1280x720:
  - Measure Feature opens the Measure window, and "Save as parameter" starts unticked.
  - Picking faces with Save ticked adds Measure1 and a read-only parameter.
  - That parameter follows the model: a top-face area of 800 -> 1200 -> 500 -> 750 mm² as the box length and width changed.

Found while testing, not caused by T01: a saved Measure parameter was lost when the design was reopened ("associative Measure needs a parameter name"). The file reader's name repair kept one name per feature input, and a Measure feature has none. It came from our fork's earlier Measure work. Claude is fixing it on the main branch (crates/doc/src/params.rs, kept_name_count), with a test in crates/engine/src/cmd/measure_feature_tests.rs. Rebase T03 onto the branch head once that lands.
