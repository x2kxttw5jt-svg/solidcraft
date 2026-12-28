# Handoff: cloud session → local session (28 Dec 2026)

Read with: `git fetch origin claude/handoff && git show origin/claude/handoff:HANDOFF.md`

## Where things are
- Fork: `x2kxttw5jt-svg/solidcraft` (remote `origin`). Upstream: `tangency-labs/solidcraft` (remote `upstream`); last merged upstream main 201c9b5c48.
- Work branch: **`claude/curves-on-3d-sketch`**, tip **67ece310a5**, pushed. Everything below is on it.
- `claude/handoff` = work branch + this file only. Never merge it.
- `claude/f14-filter-scroll` = a backup of 67ece310a5; delete it (the cloud session got HTTP 403 deleting it).
- `ci/ui-tests` and `ci/ui-tests-base`: fork-only CI commits; never merge.
- Test link (web build): https://x2kxttw5jt-svg.github.io/solidcraft/app-preview/

## Rules from the owner (keep them)
- Push only to the fork. No upstream PR, issue or comment without asking.
- Keep the owner's email private. No screenshots of other products in commits.
- Never copy other products' code/icons/text; don't name commercial CAD in the repo; no GPL code. AGENTS.md hard rules apply.
- User-facing curves are never called "sketch".
- Commit only after it compiles and passes its live check. Short, plain replies.
- Never create swap files; stop only processes you started; leave the fork's failing nightly CI on.
- The owner said: stop starting new work near 50 % of total usage, and ask before resuming after a usage limit.

## Just finished (last cloud period)
- **T10** – picking points on model curves (ends, middle, arc centre, spline through-points) in Measure and dialog point inputs; saved as `{type: snap}` on the curve. Merged; CI on 3ba3a20d94 vs baseline: engine lib failures identical (38 old ones), ui-egui had one new failure in T10's own test, fixed in 25696f15c6 (it read `items` instead of `params.items` from `timeline.redefine`).
- **F14 filter "clicks not working"** – found by real clicks on the test link: in the navigation bar's selection button → **Pick filters ›** list, *after the screen has been touched once* (touch laptops), each mouse click also drag-scrolled the list by one row, so the next click hit the wrong filter. Also the flyout scrolled even when it fitted (height measured 4 px above the edge it was placed against). Fixed in **67ece310a5** (`crates/ui-kit/src/menu.rs` `scroll_rows_reveal`: no drag-scroll while a mouse button is down; `menu_popup.rs`: same bottom edge for placement and height). Two new tests in `menu.rs`'s tests module.
  - Not yet checked live with the fix. Other scroll lists outside `scroll_rows` (choice dropdowns, grid menus) may have the same touch-then-mouse drag; not checked.

## Running when the cloud session stopped (check them)
- `fork-pages.yml` run **52207528332**: test link build of 67ece310a5.
- `fork-ui-tests.yml` run **52185743677** — FINISHED CLEAN (same failures as baseline): T10 is done. Details: on `ci/ui-tests` (25696f15c6 + a CI commit that also runs the engine lib tests).
  - Expected ui-egui failures (6, all old): `menu_tests::construction_plane_row_opens_its_menu`, `update::tests::a_running_mcp_server_holding_the_installation_is_closed_and_a_window_is_left_alone`, `workspace::tests::construct_groups_keep_every_command_in_planes_axes_points_order`, `workspace::tests::every_tab_keeps_its_accent_ramp_and_icon_accent_and_unknown_tabs_take_model`, `workspace::tests::specialty_tabs_show_by_default_and_stay_hidden_for_features`, `workspace::tests::standard_tabs_show_until_hidden_and_every_tab_can_be_hidden`.
  - Expected engine lib result: 38 failed (same set as baseline run 52158711488). Anything else is new.
  - Log: `gh api repos/x2kxttw5jt-svg/solidcraft/actions/jobs/<job>/logs | sed -E 's/^.{29}//'`; failure names are lines matching `^    [a-z_:0-9]+$`.
- After a push to the work branch, push-triggered workflow runs were cancelled by hand to save minutes; the preview was built by dispatch:
  `gh workflow run fork-pages.yml -R x2kxttw5jt-svg/solidcraft --ref claude/curves-on-3d-sketch -f ref=claude/curves-on-3d-sketch -f deploy_main_edge=false`
  Its concurrency group cancels in-progress builds of the same ref, so don't push while one runs. "Runner lost communication" = out of memory; `rerun-failed-jobs` fixes it.
- A twice-daily scheduled rebuild of the test link exists in the cloud account (it does nothing if the tip is already built).

## Next steps for the local session
1. Build and run locally: `cargo run --release -p solidcraft` (or `--sample`). Check the F14 fix with real clicks: Sample Plate → selection button (cube, bottom bar) → Pick filters › → toggle Faces/Edges/Vertices several times; the list must not move, and each click must hit the row under the pointer. If the laptop has a touchscreen: touch the screen once, then repeat with the mouse.
2. CI 52185743677 was clean: mark T10 Done; mark F14 Done once step 1 passes in the plan (below). If not, fix the new failures.
3. Then pick from the open list with the owner.

## Open questions for the owner
- **T44**: pick A, B or C for the 3D curve point window (three proposals on the design canvas).
- **T21** row in the plan is misleading; needs rewording.
- **F6**: comment about separate entity types still open.
- **T48** (colour-coded folders/groups, any user colour, favourite and recent colours) not started.
- T10 side notes: the snap-points preference turns these points off too; a model curve along a body edge now offers its points in Measure; Pattern on Points still loses non-curve snap references on Edit Feature (old); `curve_tests.rs`'s existing redefine test passes start/end at the top level, not in params, so it may not test what it means to.

## Plan dashboard
- Artifact "plan": https://claude.ai/artifact/YDBcmbXW5VWjgkKL3rVjQW (dataset `datasets/tasks`, version 43). Edited from the cloud session with the artifact tools; T10 and F14 still show their old status there.
- Open rows (status, %): T01 85, T02 70, T03 30, T04 20, T05 0, T06 40, T07/T08 on hold (upstream), T10 0 (now done), T11 0, T12 15, T13 85, T15 10, T16 50, T17–T19 0, T24 60, T26 75, T28 60, T30–T37 0, T39 85, T41 85, T44 0, T48 0, F8, F11, F12, F13, F18 not started, M12–M20 (mould acceptance run) not started.

## Machine notes (cloud only)
The cloud machine had 15 GB RAM: the ui-egui and engine lib test binaries couldn't build there, hence GitHub CI as proof. A laptop can run `cargo test -p solidcraft-ui-egui --lib` and `-p solidcraft-engine --lib` directly. solidcore has stricter clippy: run `cargo clippy -p cad-geom --lib --tests -- -D warnings` from `solidcore/`.
