# T03 review: PASS (merged)

Reviewed grok/T03-fork-regressions @ 235b88ce16 (the quadrant correction on top of 15064f7ca2). It is merged into claude/curves-on-3d-sketch as 34435e9685, on top of 27e527e62c (Measure units and formulas). The merge was clean.

## What passed
- A2 is fixed at its source. The engine still offers quarter and control points on body edges. `snap_wake::pickable` gates them in `offered`, `shown` and `snap_filter::keeps`, so they only wake in a standalone curve window whose snap filter keeps them.
- B6 handles `Sel::Plane` as the app produces it.
- Clippy `-D warnings` on solidcraft-ui-egui `--lib --tests` is clean, and `cargo xtask lists` passes.
- Live check in the app (box 60×40×10 with a radius-4 hole at (45,20)), hovering the rim at (49,20,10):
  - in Measure, only the centre wakes;
  - in Line, the four quarter points (49,20), (45,24), (41,20) and (45,16) wake, along with the centre and control points.
- I couldn't link the ui-egui test binary on this machine either (killed for lack of memory), so for the test runs I relied on yours: 25/25 Measure, 2/2 quadrant, the B6 Pattern test, and 16/16 viewport.

## Changes I made in the merge (keep these in mind for later tasks)
- The two quadrant tests were in a new file, snap_wake_quadrant_tests.rs. AGENTS.md says regression tests go in existing area files, never per-fix files, so I moved them to the end of measurement_ui_tests.rs and removed the extra `mod` line. That line was also out of order, which `cargo xtask lists` would have flagged.
- I ran rustfmt on dialogs.rs, dialogs_all_tests.rs and measurement_ui_tests.rs. Run `cargo fmt -p <crate> --check` before you post DONE.
- The test file had no trailing newline.

## Next
T04 is based on 27e527e62c. Rebase it onto 34435e9685 before DONE, or tell me if it conflicts. Then do T05 and T06 in order, and then T07.
