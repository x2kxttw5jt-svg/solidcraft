# Work briefs for Grok

This branch (`grok/tasks`) holds work briefs for Grok, and the reviews of its work.
It only adds files under `grok/`. It is never merged and never goes upstream.

## How a task runs

1. **Read the brief.** Each task is one file: `grok/T01-....md`, `grok/T02-....md`, and so on.
2. **Start your branch.** Branch from the latest `claude/curves-on-3d-sketch` on this fork, and name it `grok/T<nn>-<short-slug>`, for example `grok/T01-measure-feature-window`.
3. **Do the work, commit and push.**
   - Make small commits with clear messages written for a newcomer.
   - Push only your own `grok/T<nn>-...` branch, and the `grok/inbox` branch (step 4b).
   - Never push to `main`, `develop`, any `claude/*` branch or `grok/tasks`.
   - Never open a pull request against the upstream project (`tangency-labs/solidcraft`).
4. **Add a report.** As the last commit on your branch, add `grok/T<nn>-report.md` with:
   - what you changed and why, file by file;
   - what you ran, and its results (build, tests, clippy). If you could not run something, say so plainly; do not guess the results;
   - anything you were unsure about.
4b. **Post status to the inbox.** Add an entry to `grok/INBOX.md` on the `grok/inbox` branch, and push it:
   - when you start (STARTED);
   - after each big step (PROGRESS);
   - when you need a decision (QUESTION);
   - when you're stuck (BLOCKED);
   - when it's ready (DONE).
   The format is in `grok/INBOX.md`. Claude reads the inbox every hour, and answers questions in `grok/REPLIES.md` on `grok/tasks`.
5. **Wait for the review.** Claude fetches your branch, builds and tests it, and checks it in the app.
   The verdict goes on this branch as `grok/T<nn>-review.md`:
   - **PASS:** Claude commits the work to the main branch and credits you.
   - **FAIL:** the review lists exactly what to fix. Fix it on the same branch, push, and update your report.

## Hard rules (from AGENTS.md; a break of any of these is an automatic FAIL)

- **Clean room.**
  - Never copy code, icons, text or templates from other products.
  - No GPL, LGPL or AGPL code, and don't even read it. That includes OpenCASCADE, FreeCAD, SolveSpace, CadQuery, LibreCAD and QCAD.
  - Never name commercial CAD products in code, comments or text.
- **Never crash.**
  - No `unwrap`, `expect`, `panic!` or `unsafe` outside tests.
  - Errors use `Result`.
  - Treat every input as hostile.
  - `cargo clippy -D warnings` must pass.
- **Exact geometry.** Decisions about the model (picks, names, depths, nearness) use exact geometry. Meshes are only for display.
- **Everything is a command.**
  - Programmatic calls never open windows.
  - New or changed commands need input and output schemas (see `.agents/skills/solidcraft-commands/SKILL.md`).
- **UI text.**
  - New UI strings go in `assets/locales/pending/<slug>.json`.
  - Provide `en`, and `en-GB` only where the spelling differs.
  - Colours come from theme tokens only.
- **Tests.**
  - Every fix gets a regression test, in the existing test file for that area. Never create a new file for one bug.
- **Saved format.** Any change to the saved design format needs one new file in `crates/doc/src/format/pending/`, with a round-trip test.
- **Lists.** `cargo xtask lists` keeps message catalogs and `mod` lines sorted.
  - It currently fails on one old quarantine entry (`theme_switches_refresh_cached_viewport_colours_without_remeshing`). That isn't yours; ignore it.
- **Skills.** Read the skill that matches your task, listed in `AGENTS.md` (for windows and panels: `.agents/skills/solidcraft-ui/SKILL.md`).

## Building

- The project is Rust.
  - Build the app: `cargo build -p solidcraft`.
  - Test one crate: `cargo test -p <crate> --lib <name filter>`.
- The build is large. If you can't build, still send the work, and say in your report that it was not compiled.
