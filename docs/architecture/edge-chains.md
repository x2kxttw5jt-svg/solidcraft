# Associative curve and face chains (selection intent)

Some commands need a **chain** of body edges or faces: a sweep path, a fillet set, faces to shell
open, a draft set. SolidCraft stores a **rule** and **seed** picks where possible, then re-walks the
chain when the feature rebuilds. Older designs keep every stored point they were saved with.

## Curve rules (edges)

| Rule | Meaning |
|------|---------|
| `single` | Only the picked edges (no propagation). |
| `adjacent` | Each seed plus every edge that shares a vertex with it (one ring; not a full walk). |
| `connected` | G0 walk from each seed; stops at a branch. |
| `tangent` | Smooth curve chain (paths/rails) or blend tangent chain (fillet/chamfer). |
| `face_edges` | All edges of the face loop containing the seed. |
| `feature_curves` | Every edge the same feature made as a seed (persistent edge names). |
| `sheet_boundary` | **Deferred:** enum and API only; expansion returns seeds until sheet topology is wired. |
| `region_boundary` | **Deferred:** sketch region boundaries on bodies; seeds only for now. |

Options (when stored): `stop_at_intersection`, `follow_fillet`.

### Where curve rules are stored

- **Sweep, Pipe, Pattern on Path**: `path_chain_rule`, `path_chain_options`; `path_edges` holds
  seeds when a rule is set.
- **Fillet, Chamfer**: `edge_chain_rule`, `edge_chain_options`; `edges` holds seeds. Legacy
  `tangent_chain: true` equals rule `tangent`.

Implementation: `crates/doc/src/edge_chain.rs` (`expand_edge_chain_on_model` for feature curves).

## Face rules

| Rule | Meaning |
|------|---------|
| `single` | Only the picked faces. |
| `adjacent` | Each seed plus every face that shares an edge with it (one ring). |
| `tangent` | Every face joined smoothly to a seed across tangent edges. |
| `feature` | Every face the same feature made as a seed (persistent face names). |
| `body` | Every face of the body the seeds lie on. |
| Boss/cavity faces | **Deferred:** needs dedicated face classification. |
| Region faces | **Deferred:** needs sketch/body region topology. |

### Where face rules are stored

- **Shell, Draft, Delete Face, Offset Face**: `face_chain_rule` on the feature. Legacy shell
  `tangent_chain: true` equals rule `tangent`.

Implementation: `crates/doc/src/face_chain.rs` (`expand_face_chain`).

## UI

While a command that uses associative chaining is open, a **floating rule bar** sits under the
ribbon, centred over the viewport:

- **Curve rule** on fillet/chamfer edge picks and on path inputs (sweep, pipe, path pattern) with
  tangent chain. Segments: Single, Adjacent, Connected, Tangent, Face edges, Feature curves; sheet
  boundary is shown disabled with a “planned” tooltip.
- **Face rule** on shell, draft, delete face, and offset face while the faces input is active.
  Segments: Single, Adjacent, Tangent, Feature, Body.

Changing a rule updates the viewport highlight immediately and writes the same JSON fields the
engine stores on OK. The fillet/chamfer dialog no longer duplicates chain controls when the curve
bar is visible; shell no longer shows a separate Tangent Chain row when the face bar is visible.

Press-pull and other face tools without a face-rule dialog are follow-up work.

## When a seed disappears

Evaluation resolves seeds to topology on the current body. Missing seeds produce a clear feature
error; remaining seeds still expand under the rule.