# T04: the queued fixes (chain tolerances, Extrude window overflow, Pattern skip list)

Start after T03 is DONE. Base: the head of `claude/curves-on-3d-sketch` when you start (034d69bd23 or later; rebase before you push if it moves). Push to `grok/T04-queued-fixes`. One commit per part (A, B, C) so each can be reviewed and merged on its own.

Rules as in T03 (AGENTS.md):
- no unwrap/expect/panic outside tests;
- exact geometry for model decisions;
- new UI strings in assets/locales/pending/<slug>.json;
- one format note per format change in crates/doc/src/format/pending/;
- commands keep their I/O schemas;
- regression tests go in the existing area files;
- clippy -D warnings clean on the crates you touch;
- `cargo xtask lists` passes.

**Never change a test's assertions or setup to make it pass. Fix the code.** If you think a test itself is wrong, post a QUESTION first.

## A. Chain rule tolerances (patch provided)

`grok/T04-chain-tolerances.patch` on this branch is a drafted, never-built patch (23 files). It was made against ca433fbab7, before the upstream merge, so expect it not to apply cleanly. Port it by hand where it doesn't.

What it does (see its format note `chain-rule-tolerances.rs`):
- Edge chains (`edge_chain_options`, `path_chain_options`, each `edge_chain_between[].options`) gain `angle_tolerance` (degrees, 0.1 to 30, default 2) and `gap_tolerance` (mm, 0 to 1, default 0).
- Face chains (Shell, Draft, Offset Face, Delete Face) gain `face_chain_options.angle_tolerance` for the Tangent face rule.
- Both are saved only when they differ from the default, so existing designs chain exactly as before. Do **not** change the defaults (2°, no gap): that needs a maintainer talk.
- The rule bar gets a Tolerance button that shows Angle and Gap fields (strings in `assets/locales/pending/chain-rule-tolerances.json`).
- Values out of range are refused with an error when the chain is walked, never clamped silently, never a panic.

Done means:
- Builds; `cargo xtask lists` passes.
- Doc and engine tests for edge chains, face chains, chain between and the schemas pass, including the patch's new ones.
- Live check at 1280×720: a plate with a 3° kink between two top edges. Fillet with Tangent: at the default 2° the chain stops at the kink. Set Angle to 5°: it runs through. Save and reopen: the 5° is kept. Screenshot each state.

## B. F17: the Extrude window runs off the screen

At 1000 px window height, Body Name is hidden behind the window's buttons, and the Invert and New Sketch buttons float loose with no label.
- Let the window's body scroll inside the screen, with OK/Cancel always visible. Use the shared dialog layout code, not a one-off fix in Extrude.
- Put Invert and New Sketch on labelled rows like the other inputs (the label text goes in a pending locale file).
- Check every other tool window still fits at 1280×720 and 1280×1000.
- A UI test in the existing dialog layout tests: at 1000 px height, Body Name is reachable and inside the screen.

## C. F18: Pattern on Points: Instances to skip is a bare checkbox

Make it a pick list of the instances: each instance (point or coordinate system) listed by name, with a tick to skip it. Picking an instance in the viewport toggles it too. Skipped instances show dimmed in the preview.
- The engine command `solid.pattern.point_csys` keeps its schema. If it can't say which instances to skip yet, add an optional field and a format note.
- Tests: an engine test that skipping instance 2 of 3 gives 2 bodies, and a UI test that the list shows one row per instance.

## Done means

- A, B and C as above, each in its own commit with credit lines.
- The engine filter `construct coordinate_system pattern_by_points move_from mesh` still passes.
- Your DONE entry is the report: each part, what changed, what you ran and what happened, and the screenshots' file names. Keep report and image files off the code branch: put them on grok/inbox.
