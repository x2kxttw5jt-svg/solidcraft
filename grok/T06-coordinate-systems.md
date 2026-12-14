# T06: coordinate systems work like movable origins (plan rows T45 and T46)

Start after T05 is DONE. Base: the head of `claude/curves-on-3d-sketch` when you start. Push to `grok/T06-coordinate-systems`. One commit for part A and one for part B.

Rules as in T03–T05 (AGENTS.md). In particular:
- **Reuse existing code; don't copy it.** If something you need is tied to one window or the origin, move it into shared code and use it from both places.
- Every saved change needs a format note in crates/doc/src/format/pending/.
- New strings go in a pending locale file.
- Exact geometry for model decisions.
- Regression tests go in the existing area files.
- Never change a test to make it pass.

## A. (T45) A coordinate system's 3 planes and 3 axes, like the origin's

Today each design (and each component) has one fixed origin, with X/Y/Z axes and XY/XZ/YZ planes that the Browser lists, that can be shown or hidden, and that you can pick. A coordinate system's own items can already be referenced in the model (`DatumRef::frame`, `DatumSource::Frame`, `PlaneRef::Datum`, `GeoRef::Datum`) and are saved. What's missing is the origin's behaviour around them.

- **Browser:** list each coordinate system's origin point, X/Y/Z axes and XY/XZ/YZ planes under it, the same way the origin lists its items, using the same code. They're hidden by default, with the same show/hide control and the same look.
- **Picking:** pick them in the view and in the Browser anywhere an origin plane or axis can be picked:
  - sketch placement (Create Sketch on a coordinate system's XY plane);
  - Extrude extents;
  - Mirror;
  - Pattern axes;
  - Move;
  - Measure;
  - the shared direction picker;
  - plane and axis construction.
- **Following:** they follow the coordinate system when it moves or its inputs change.
- **Saving:** show/hide is saved like the origin's.
- **Tests:**
  - a sketch on a coordinate system's XY plane follows it after the coordinate system is moved;
  - the Browser lists 7 hidden items under a new coordinate system;
  - showing one is kept after save and reopen.

## B. (T46) Set the origin and orientation from any mix of points, planes, axes and vectors

### Origin, in every method

Use **the same point selector as the 3D curve windows**: `crates/ui-egui/src/curve_points.rs`, not a new one. That gives:
- its Type (Predicted, Any snap, one kind of point, Typed coordinates);
- Reference;
- distance along a curve;
- the coordinate system X/Y/Z are read in;
- X/Y/Z you can edit once the point is set;
- Follow reference;
- the tags shown in the view.

So the origin can be:
- a snap point;
- an existing point: a construction point, sketch point, body vertex, or another coordinate system's origin;
- typed X/Y/Z, absolute or relative to a picked coordinate system.

If the selector is tied to the curve windows, move it to shared code and have both use it. The window shows the origin it worked out.

Fix from your T02 test: near a vertex, picks take the vertex, not the edge (in the Point tool too).

### Orientation, in every method

One shared section:
- Choose which two axes to set: Z and X, Z and Y, or X and Y.
- Give each axis with **the shared direction picker (VectorDef, the one Measure, Extrude and Draft use)**:
  - a plane or flat face (its normal);
  - an axis, edge or line;
  - two points;
  - another coordinate system's axis;
  - typed X/Y/Z components.
- Each axis can be flipped.
- The second axis is turned to sit at a right angle to the first. Refuse two parallel axes with an error, never a panic.
- Existing methods and saved designs keep working and read as before.

### Tests

Engine tests:
- Z from a slanted face's normal, with X along an edge of that face;
- X from a typed vector and Y from a plane's normal;
- origin from a typed X/Y/Z relative to another coordinate system;
- origin from a vertex snap;
- parallel axes are refused.

UI test: the coordinate system window shows the curve-point section for its origin.

## Done means

- A and B as above, each in its own commit with credit lines.
- The engine filter `construct coordinate_system pattern_by_points move_from mesh` still passes.
- `cargo xtask lists` passes, and clippy is clean on the crates you touch.
- Checked in the app at 1280×720, with screenshots on grok/inbox:
  - a coordinate system on a slanted face, with its planes shown and a sketch on its XY plane;
  - then the coordinate system moved, with the sketch following it.
- The DONE entry is the report: what changed, the root cause of the vertex/edge pick, what you ran and what happened.
