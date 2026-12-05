# Associative edge chains (selection intent)

Some commands need a **chain** of body edges or sketch curves: a sweep path, a fillet set, a pipe
route. SolidCraft stores a **rule** and **seed** picks where possible, then re-walks the chain when
the feature rebuilds. Older designs keep every edge point they were saved with.

## Rules

| Rule | Meaning |
|------|---------|
| `single` | Only the picked edges (no propagation). |
| `adjacent` | Each seed plus every edge that shares a vertex with it (one ring; not a full walk). |
| `connected` | G0 walk from each seed; stops at a branch. |
| `tangent` | Smooth curve chain (paths/rails) or blend tangent chain (fillet/chamfer). |
| `face_edges` | All edges of the face loop containing the seed. |

Options (when stored): `stop_at_intersection`, `follow_fillet` (reserved for future NX-style
fine tuning).

## Where it is stored

- **Sweep, Pipe, Pattern on Path**: `path_chain_rule`, `path_chain_options`; `path_edges` holds
  seeds when a rule is set.
- **Fillet, Chamfer**: `edge_chain_rule`, `edge_chain_options`; `edges` holds seeds. Legacy
  `tangent_chain: true` equals rule `tangent`.

## UI

While a command that uses associative edge chaining is open (fillet, chamfer, sweep/pipe/path
pattern paths, and any other input with `SelInput::chain`), a **floating chain bar** sits under the
ribbon, centred over the viewport. It offers five rules in one control: **Single** (legacy Tangent
Chain off), **Adjacent**, **Connected**, **Tangent**, and **Face edges**. Tooltips describe each
rule; changing
it updates the current selection immediately and writes the same `edge_chain_rule` /
`path_chain_rule` fields as before. The fillet/chamfer dialog **Options** section no longer shows a
separate Tangent Chain row or Chain rule combo when the bar is shown. Extrude/thin profiles from
model curves and sketch-only paths are follow-up work.

## When a seed disappears

Evaluation resolves seeds to edges on the current body. Missing seeds produce a clear feature error;
remaining seeds still expand under the rule.