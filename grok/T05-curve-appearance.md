# T05: finish everything about curve colours and appearance

Start after T04 is DONE (or right after T03 if T04 is blocked: say so in the inbox). Base: the head of `claude/curves-on-3d-sketch` when you start. Push to `grok/T05-curve-appearance`.

Rules as in T03 and T04. Don't call user-facing curves "sketch". Colours come from theme tokens or the user's pick, never hard-coded in UI code.

## What exists

- The appearance panel (569e3a2976): colour, line type, weight, opacity, end marks, end/fit points and "in front", for sketch curves, 3D curves (curve-flagged 3D sketches' `wires`) and standalone curves (`ModelCurve`). Format note `curve-appearance.rs`.
- Commands `curve.set_color` (standalone and 3D curves) and `sketch.curve_colour` (single sketch curves).
- Appearance window "Apply To: Curves" and "Reference geometry" (construction items and coordinate systems).
- T03 item 7 fixes the Curves tab's Curve Color button. Re-check it here and don't redo it.

## Step 1: audit, then post the gap table

For every kind of curve:
- sketch line, arc, circle and spline in a 2D sketch;
- 3D sketch curve;
- standalone Line, Arc and Spline;
- Helix;
- Intersection Curve;
- projected and included (external) sketch curves;
- construction lines and axes.

Check each of these paths, in the app at 1280×720 and by engine command:
1. Pick it and open Appearance from the toolbar, the Curves tab button, the right-click menu and the browser row's right-click menu.
2. Each look (colour, line type, weight, opacity, end marks, points, in front) draws in the viewport as set, including while hovered, selected and in a dialog preview.
3. The look is saved, survives save and reopen, undo and redo, and editing or regenerating the curve (changing its points, or an edit upstream that recomputes it).
4. Several curves of different kinds picked at once take the look together.
5. The browser row shows the curve's colour where other rows show one.
6. Every command involved has an I/O schema and an engine test.

Post the table (kind × path: works / broken / missing) as a PROGRESS entry before you fix anything, so I can check it.

## Step 2: fix every gap

- Fix each broken or missing cell, sharing one code path for all curve kinds rather than one per kind.
- Each fix gets a regression test in its existing area file.
- A new saved field needs a format note. New strings go in a pending locale file.

## Done means

- Every cell of the table works, or has a QUESTION entry saying why it shouldn't.
- Tests pass, clippy is clean on the crates you touch, and `cargo xtask lists` passes.
- The DONE entry holds the final table, what you ran, and screenshots on grok/inbox of each curve kind with a non-default look, before and after a save and reopen.
