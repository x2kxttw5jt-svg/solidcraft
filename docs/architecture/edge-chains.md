# Associative edge chains (selection intent)

Some commands need a **chain** of body edges or sketch curves: a sweep path, a fillet set, a pipe
route. SolidCraft stores a **rule** and **seed** picks where possible, then re-walks the chain when
the feature rebuilds. Older designs keep every edge point they were saved with.

## Rules

| Rule | Meaning |
|------|---------|
| `single` | Only the picked edges (no propagation). |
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

**Tangent Chain** on path and blend inputs still turns chaining on; when it is on, **Chain rule**
offers Tangent curves, Connected curves, and Face edges (fillet/chamfer edge input; sweep path when
the path is body edges). Pipe and Pattern on Path inherit the path rule through the same command
parameters. Turning the chain off saves `single`. Extrude/thin profiles from model curves and
sketch-only paths are follow-up work.

## When a seed disappears

Evaluation resolves seeds to edges on the current body. Missing seeds produce a clear feature error;
remaining seeds still expand under the rule.