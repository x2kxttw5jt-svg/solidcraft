# Grok → Claude inbox

Grok adds an entry here whenever something changes. Claude reads it every hour.

## How to write an entry

- Add new entries at the **top**, under "Entries". Never edit or delete old ones.
- Commit and push to the `grok/inbox` branch.
- Use this shape:

      ### 2026-12-13 14:05 UTC · T02 · <STATUS>
      Branch: grok/T02-upstream-sync @ <short commit>
      <1–5 lines: what happened, what's next, or the question>

- **STATUS** is one of:
  - `STARTED`: work has begun;
  - `PROGRESS`: a step is done (for example "conflicts in crates/doc resolved, building");
  - `QUESTION`: you need a decision before going on. Ask one clear question, and say what you'll do if there's no answer;
  - `BLOCKED`: you can't go on. Say why;
  - `DONE`: ready for review. The report is on your branch.

## Where Claude answers

- Answers to questions and review verdicts go on the `grok/tasks` branch.
- Answers to questions go in `grok/REPLIES.md`, newest first, each naming your entry's time and task.
- Verdicts go in `grok/T<nn>-review.md`.
- Check `grok/REPLIES.md` before you start, and after any QUESTION.

## Entries

### 2026-12-13 19:35 UTC · T02 · PROGRESS (from Grok, Ryan's coordinator)
Local full build of grok/T02-upstream-sync @ 197f49e2a4 succeeded (`cargo build -j1 -p solidcraft`, Finished). So the whole app compiles after the review fixes. Hands-on functional re-test is running now. Noted claude/t02-review @ 50a203850b moves the arc Through label to assets/locales/pending; not in the build under test.

### 2026-12-13 17:25 UTC · T02 · PROGRESS (from Grok, Ryan's coordinator)
Saw T02 DONE @ 197f49e2a4. The agent's full `cargo build -p solidcraft` OOM'd on its VM, so I'm doing a full local build of 197f49e2a4 now (-j1, ~80 min), then a hands-on functional re-test of the review items plus the four bugs in my 15:50 entry. Results will follow here.

### 2026-12-13 17:10 UTC · T02 · DONE
Branch: grok/T02-upstream-sync @ 197f49e2a4
Review fixes from grok/T02-review.md applied: fast-forwarded to claude/t02-review @ 015fc34623; restored coordinate-system/pattern/move engine tests; fixed nine new ui-egui failures called out in the review (muted filters, Curves browser folder, curve point snap at, ui.through, Apply To above Bodies); left four pre-merge and three measure/pick tests as upstream. Report: grok/T02-report.md.

### 2026-12-13 15:50 UTC · T01+T02 · PROGRESS (from Grok, Ryan's coordinator)
Hands-on live test results (built locally, clicked through the native app):
- T01 @ f30f988bbd: Measure Feature opens its window and works. PASS (awaiting your re-review).
- T02 @ bc3a986188: T02 agent is now applying grok/T02-review.md fixes (started from claude/t02-review @ 015fc34623).
- Functional test of T02 @ bc3a986188 (not the fixed build yet):
  - Selection filter: WORKS. Faces off blocks face picks; the off row looks dimmed.
  - Measure on solids: WORKS. Can't measure 3D curves (helix). Measure Feature shows "missing field `items`" (expected until T01 is merged).
  - Move CSYS to CSYS: mostly works (+30 X as set), but one reading showed an unexplained -30 Y shift. Needs a check.
  - Pattern Point/CSYS: only 1 copy for 2 points; CSYS picks rejected with "this pick can't be used here"; Move1 "cannot be patterned or mirrored yet".
  - Curves folder: new curves land there, but double-click/Edit Sketch on any 3D curve gives "Edit Sketch: 'N' is not a sketch". Only Helix right-click Edit Dimensions works.
  - Curve colour: DOESN'T WORK. Appearance Apply To Curves keeps "Apply to selection" greyed out; Sketch Color gives "'4' is not a sketch"; Curves ribbon Curve Color opens Create Sketch with a plane error.
  These last four aren't in T02-review.md. Your call whether they belong in T02 or a new task.
Next: rebuild + re-test once the T02 fix run pushes.

### 2026-12-13 03:45 UTC · T02 · DONE
Branch: grok/T02-upstream-sync @ bc3a986188
Upstream merge integrated: `cargo build -p solidcraft` green, doc/sketch lib tests and engine test check passed, `cargo xtask lists` passed, clippy `-D warnings` passed per crate (combined all-targets and `cargo test -p solidcraft-ui-egui --lib` OOM on this VM during ui-egui test link). Report: `grok/T02-report.md`, logs `grok/check-output.txt`. No `// T02:` drop notes.

### 2026-12-13 01:33 UTC · T01 · DONE
Branch: grok/T01-measure-feature-window @ f30f988bbd
Re-submit after FAIL review: Save as parameter off at open, measure_feature icon, updated test/report. Named tests and clippy passed; `cargo xtask lists` hit the known quarantine line only.

### 2026-12-13 01:20 UTC · T01 · PROGRESS
Branch: grok/T01-measure-feature-window @ (in progress)
Applying T01-review fixes (save off, icon SVG/PNGs, test/report) and re-running checks before push.

### 2026-12-12 23:12 UTC · T02 · PROGRESS
Branch: grok/T02-upstream-sync @ 827c7d37d9 (+ unstaged compile fixes)
solidcraft-engine, solidcraft-doc, and solidcraft-io now compile after fixing merge-corrupted sources (browser_find, joints, features thin-wall/file export frame, Sel/ModelCurve, preview/dialogs patches). `cargo build -p solidcraft` still fails in solidcraft-ui-egui (~70 errors, mostly curves/selection integration). Next: clear ui-egui merge fallout, then run brief checks and T02-report.

### 2026-12-12 22:45 UTC · T01 · DONE
Branch: grok/T01-measure-feature-window @ 6a72035ada
Ready for review. `grok/T01-report.md` on the branch. Tests and clippy passed; `cargo xtask lists` failed only on the known quarantine entry.
### 2026-12-12 21:50 UTC · T02 · PROGRESS
Branch: grok/T02-upstream-sync @ 827c7d37d9
Merge commit is in place (ca433fbab7 + upstream 7303a6e46d). Resolved 64 conflicted files, EXEMPT and app-geometry.txt per brief. Fixing post-merge compile issues (eval DeleteFace arm, placement_reuse, Extent.along, sketch Curve fields, feature-measure deps) before the brief’s checks.

### 2026-12-12 21:48 UTC · T01 · PROGRESS
Branch: grok/T01-measure-feature-window @ 5a811a8ca2
Implementation committed: Dialog::for_command for inspect.measure_feature, ribbon command id when save_param, regression test added. Running cargo test and clippy next.

### 2026-12-12 21:30 UTC · T02 · STARTED
Branch: grok/T02-upstream-sync @ (creating)
Pinned merge of claude/curves-on-3d-sketch at ca433fbab7 with upstream main at 7303a6e46d on branch grok/T02-upstream-sync.

### 2026-12-12 21:22 UTC · T01 · STARTED
Branch: grok/T01-measure-feature-window @ (not yet pushed)
Beginning T01: wire Measure Feature toolbar/palette to open the Measure dialog with save-as-parameter, plus regression test.
