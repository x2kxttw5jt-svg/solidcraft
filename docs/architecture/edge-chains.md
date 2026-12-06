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
ribbon, centred over the viewport. Each selection step declares what it accepts via
[`SelInput::chain_rules`](../../crates/ui-egui/src/selection.rs): curve only, face only, or **both**
side by side (independent rules). The bar follows the **active** step when a command has several
inputs.

- **Curve rule** — path inputs with tangent chain; edge/curve picks on dual steps (fillet, chamfer,
  measure, thin extrude curves). Segments: Single … Feature curves; sheet boundary disabled.
- **Face rule** — face-only steps (shell, draft, delete/offset face, extrude profiles). On dual
  steps, face picks expand under the face rule and edge-consuming commands resolve them to edges
  associatively. Segments: Single, Adjacent, Tangent, Feature, Body.

Changing a rule updates the viewport highlight immediately and writes the same JSON fields the
engine stores on OK. The fillet/chamfer dialog no longer duplicates chain controls when the curve
bar is visible; shell no longer shows a separate Tangent Chain row when the face bar is visible.

Press-pull and other face tools without a face-rule dialog are follow-up work.

### Chain between

The rule bar includes a **Chain between** toggle. With it on, each pair of picks (start, then end)
adds the shortest connected path between them to the active selection:

- **Curves** — edges between the two picks under the active **curve rule** (BFS on the rule graph).
  On a closed loop (e.g. `face_edges` around one face), **Alternate path** chooses the longer route.
- **Faces** — faces between two picks along adjacency under the active **face rule**.

Several segments can be added in one selection set and mixed with ordinary picks (turn Chain
between off for single picks). Each segment is stored as `edge_chain_between` or
`face_chain_between` on the feature (start/end positions, rule, `side.alt_path`) and re-walked on
rebuild. While the end pick is pending, the viewport shows a **preview** of the path and the bar
shows **Pick start** / **Pick end**.

Implementation: `crates/doc/src/chain_between.rs`, UI in `chain_between_ui.rs` and `edge_chain_bar.rs`.

## When a seed disappears

Evaluation resolves seeds to topology on the current body. Missing seeds produce a clear feature
error; remaining seeds still expand under the rule.