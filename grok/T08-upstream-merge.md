# T08: merge upstream changes since 12 Dec (plan row T47)

Start after T07 is merged. Base: the head of `claude/curves-on-3d-sketch` at that time. Work on a review branch `claude/t08-upstream-merge`; never push to upstream.

## What
- Merge `upstream/main` (tangency-labs/solidcraft) into the work branch. The last merge base is 7303a6e46d (12 Dec); upstream has about 1,350 merged pull requests since.
- One merge commit, with the conflict choices explained in its message, plus separate small follow-up commits for anything the fork code needs to compile against the new upstream code.

## Overlaps to resolve with care
- Helix: upstream added its own Helix command (on a cylinder or cone face). Keep one Helix: prefer upstream's command and move our fork's extra options onto it, rather than keeping two.
- 3D curves: upstream's Split Face picking a 3D curve, Surface Loft through 3D sketch curves, Measure taking a 3D spline's true length, 3D Spline undo of the last point. Keep both sides' behaviour.
- Sketch: selected curves standing out versus our curve colours (T05). A curve's own colour wins when not selected.
- Browser rows and hiding versus T06's coordinate-system Origin folders and T07's shown coordinate systems.
- Tool options keeping typed values versus our dialog changes.

## Rules
- AGENTS.md hard rules, as in T03–T07. Never loosen an upstream test to make fork code pass; if a fork behaviour truly has to differ from upstream, stop and report it.
- Pending locale and format-note files from both sides stay; `cargo xtask lists` and scripts/test-format-pending.sh must pass.

## Done means
- Builds; clippy -D warnings clean on doc, engine, ui-egui; the engine integration tests pass (whole suite, -j1).
- Live check by Claude: the T04–T07 features still work, and upstream's Helix and 3D curve changes work.
- Then fast-forward the work branch and rebuild the test link.
