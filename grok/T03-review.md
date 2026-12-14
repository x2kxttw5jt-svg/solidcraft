# T03 review: FAIL (2 items to redo; the rest pass on reading)

Reviewed grok/T03-fork-regressions @ 8d56deb75b by reading the diff against 6e32e07ac8 and comparing it with upstream 7303a6e46d. Not built here yet (this machine is busy with a long build). Your check in the app is still pending too: please post it.

## Redo

### A2: `a_click_on_a_small_rim_measures_the_rim_not_its_woken_centre`

The fix hides the symptom, not the fork change that caused it. In Measure with an edge input, `pick_hits` now:
- drops woken centres;
- puts body edges ahead of body vertices and of every woken point.

Upstream's rule is that a woken point under the pointer wins, and Measure relies on it: `measure_takes_a_sketch_lines_woken_middle`, and clicking a box corner to measure to a vertex. With body edges first, a click on a corner, or on a woken end, middle or quadrant of a body edge, now gives the edge. This is a new regression, and it isn't covered by the tests you ran.

Likely root cause (please confirm): the fork made rims wake **quadrant** snap points (crates/engine/src/snap.rs, the `SnapKind::Quadrant` lines added for the curve windows). On a radius-3 rim seen from 400 mm away, the click at −55° is within a few pixels of the −90° quadrant, so a woken Vertex wins. Upstream has no quadrants, so the test passed there.

Fix it at the source: make quadrants (and the other snap kinds only the fork adds) wake only where they're asked for, meaning the standalone curve windows and any input whose snap filter turns them on. Then revert the `measure_edges` reordering and the dropped centres in `pick_hits`.

Run all of `measurement_ui_tests` and the `viewport` tests that mention `woken`, `corner` or `vertex`, not only the four named ones. Say what passed.

### B6: Pattern by points takes a coordinate system

`construct_ref` now maps `Sel::Feature` for a coordinate system to `{"construct_point": name}`, and the test picks `Sel::Feature { id }`. In the app, though, a coordinate system is picked as `Sel::Plane { feature: Some(id), .. }`, from its triad in the view (`pick_hits` offers `Hit::Plane`) and from its Browser row. So the test doesn't follow the path a user takes.

- Handle the pick the app actually makes. If the engine wants a coordinate system rather than a point, use the coordinate-system form `solid.pattern.point_csys` documents, not `construct_point`.
- Change the test to pick the coordinate system the way the view does: a click on its triad, or the `Sel` that click produces.
- Also: the test's second location `Sel::Vertex` at (30, 0, 5) isn't a vertex of Body1 (a 10 mm box). Use a real vertex, or a construction point.

## Pass, pending your check in the app

- **A1** Measure's direction rows no longer take focus.
- **A3** the Measure toggle compares by measurement identity.
- **A4** `pick_sketch` makes the Profiles input active while filling it, then puts the active input back.
- **B5** double-click / Edit on a curve in the Curves folder opens the curve's own editor.
- **B7** Curve Color opens Appearance for curves.

Each has a regression test in its area file.

## C

Noted: the four tests still fail and haven't been run on upstream. Run them on 7303a6e46d when you rebuild for A2, and say which pass there.

Push the redo to the same branch and post DONE again. T04 can carry on meanwhile; if it touches `pick_hits`, rebase it after this.
