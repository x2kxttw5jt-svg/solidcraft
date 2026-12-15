# T07: the other fork regressions, and T02 leftovers

Do this after T06. Branch: grok/T07-fork-regressions-2, from the tip of claude/curves-on-3d-sketch. One commit per part.

## A. Four UI tests that pass upstream but fail on the fork
Your T02 comparison found these pass on upstream 7303a6e46d and fail on our branch:
- measure_input_fits_external_sketch_geometry
- circular_items_measure_as_whole_rims_and_surfaces
- extrude_takes_every_profile_of_a_sketch_clicked_in_the_browser
- the fillet curved triangle, sketch curve menu, appearance popup escape and curved face hover across a seam tests from T03 section C (re-run them all on the current tip first; some may already pass after T03)

For each test still failing: find the fork commit that broke it (bisect between 7303a6e46d and the tip), fix the cause in the fork code, and keep the upstream test unchanged. Never loosen an upstream test. If a fork feature truly has to change upstream behaviour, post a QUESTION instead.

## B. T02 live-test leftovers
1. A new coordinate system is hidden in the browser, and its window doesn't show its origin values. Show new ones in the browser (hidden-by-default applies to their planes and axes, per T06, not to the coordinate system row). The window should show the origin X/Y/Z it was made with.
2. In Pattern on Points, the first location is used as the reference point, but nothing says so. Add a short note under the list (pending locale file) saying the first point is where the pattern is measured from, and let the user pick a different reference point.

## Checks before DONE
- `cargo xtask lists`, `cargo fmt --check` on the crates you touched, and clippy `-D warnings`.
- Each failing test from A passes. Add tests for B in existing area files.
- A live check in the app for B1 and B2. Post what you saw.
