# ADR-0070: In-house Tet10 of more than one part or solid, so the four tests that pin its refusal change

Status: accepted (2026-12-08, by the user); amended 2026-12-09 by the user's choice: the cutoff across parts is
`MID_NODE_SAG` (twice `MESH_CHORD`), not `MESH_CHORD` (below); amended 2026-12-16 by B1 of #3325 (the user's "Approve all four", 2026-12-16): on a sized
mesh it is twice the chord the surface was meshed at, of which `MID_NODE_SAG` is the default chord's case
Date: 2026-12-08

Branch `engines/bonded-parts` of the engines programme (rumi v1.2, roadmap rows `own-meshers` and `step-faces`, R17),
lifted on `engines/lane`. Builds on ADR-0011 (tests are immutable), ADR-0064 (in-house Tet10 mid-edge nodes, "One
part only, as offered") and ADR-0068 (in-house quadratic from a STEP). Changing an existing assertion needs this ADR
and the user's `tests-changed-approved` label on the pull request that carries the change (`scripts/check-immutable.sh`
passes only with it); the user approved lifting the refusal on 2026-12-08 ("Yes, all three") and adds the label.

## Context

ADR-0064 offered an in-house Tet10 of one part or one STEP solid only. An edge where two bonded parts meet on a curve
(a capped disc's rim circle on a barrel's seat) carries a tag of each part, and the two-tag rule of `Geometry::mid`
took only a curve two tags of one part share, so such a node would have been the straight midpoint on a curved
B-rep edge. Branch `engines/bonded-parts` built the rule across parts (when an edge's tags span two parts, every curved
edge of every tag's faces, in either part, that both end nodes lie on within `COINCIDENT`, and whose nearest point is within `MESH_CHORD` of the midpoint, is a
candidate; ADR-0064; amended 2026-12-09 to `MID_NODE_SAG`, twice `MESH_CHORD`, since the surface mesher measures a
piece's sag at its own parameters and a rational circle's middle parameter is not its arc's middle, so a piece just under
`MESH_CHORD` there could be over it at the arc middle and fall back to its straight midpoint; review round 3 of the
lift; `across_parts_a_mid_node_with_a_sag_over_the_mesh_chord_goes_on_the_arc`)
and the Tet4 bond it starts from (`interface::overlay` step 2 gives two solids' samplings of a shared curve their
union). `tet10::promote_bonded` promotes the triplet's lens 1 on its barrel's seat, a retainer on a spacer and the
whole triplet from parameters with every boundary mid-edge node on its faces' closed forms and `det J` positive.
The public calls still refused, because four immutable tests hold the refusal.

## Decision

`promote`, `promote_solids`, `mesh_parts_run` with `Order::Quadratic`, and `mesh_step_ordered` with
`Order::Quadratic` take more than one part or solid: the guard in `tet10::promote_breps`, the one in
`mesh_parts_run` and the one in `mesh_step_ordered` go, with the constant `MORE_THAN_ONE`, and `promote_breps` is
`promote_bonded`. Over MCP, `mesh` with `mesher: inhouse` and `order: quadratic` takes `parts` of several parts and a
`step_path` of several solids (no `spec()` refusal exists for either). Two solids of one product stay
`NotImplemented` (`mesh_assembly`, unchanged).

**The assertions that change**, each test renamed (a rename is a removal and an addition for the check), its old
assertion replaced by the new behaviour on the same input:

| Test | File | Now | Becomes |
| -- | -- | -- | -- |
| `a_quadratic_mesh_of_two_parts_is_not_implemented` | `crates/rumi-mesh-inhouse/tests/tet10.rs` | `mesh_parts_run` and `promote` of a spacer with a retainer on its end are `NotImplemented` naming more than one part; the runs root is not made | `a_quadratic_mesh_of_two_parts_is_tet10`: `mesh_parts_run` gives a Tet10 run of both regions passing every mesh check, every boundary mid-edge node on its tags' faces' closed forms within `ON_SURFACE_MM`, and `promote` of the Tet4 mesh gives the same nodes |
| `a_quadratic_mesh_of_two_parts_is_not_implemented` | `crates/rumi-mcp/tests/parts.rs` | `mesh` of a spacer and a retainer, `order: quadratic`, is `not_implemented`, no run written | `a_quadratic_mesh_of_two_parts_is_tet10`: the same request is a Tet10 run (ten nodes per tet, `boundary_mids` present, every mesh check passed, `params.json` names the order) |
| `a_tet10_of_two_solids_is_not_implemented` | `crates/rumi-mesh-inhouse/tests/tagged_step.rs` | `promote_solids` of `two_slab.step` at 5 mm is `NotImplemented` | `a_tet10_of_two_solids_is_tet10`: it is a Tet10 mesh passing every mesh check, each mid-edge node at its edge's midpoint within `COINCIDENT` (every face of the two slabs is planar) |
| `a_quadratic_inhouse_mesh_of_two_solids_is_not_implemented` | `crates/rumi-mcp/tests/inhouse_quadratic_step.rs` | `mesh` of `two_slab.step`, `order: quadratic`, is `not_implemented`, no run written | `a_quadratic_inhouse_mesh_of_two_solids_is_tet10`: the same request is a Tet10 run passing every mesh check, mid-edge nodes at their edges' midpoints within `COINCIDENT` |

The fourth came with ADR-0068 on `engines/lane` after ADR-0064 named three.

New, not a change: `the_triplet_from_parameters_meshes_as_tet10` (`crates/rumi-mcp/tests/bonded_parts.rs`) meshes the
triplet from parameters through `mesh` with `order: quadratic` and finds every mesh check passed, its corner tets
above R6's 15 degrees, and every mid-edge node of a boundary triangle on its face's closed form within `ON_SURFACE_MM`
(the caps' spheres, the rims', bores' and outside's cylinders, the ends' and seats' planes; reviewed 2026-12-08: it
checked structure only before). `a_tagged_step_lens_on_its_barrel_promotes_with_its_bonded_edges_on_their_circles`
(`crates/rumi-mesh-inhouse/tests/tagged_step.rs`) checks the same on a STEP's `brep:<k>:<i>` tags: lens 1 and the
barrel of `triplet.step` at 1.5 mm (1 mm with `RUMI_STEP_SIZES=1`, the user's choice of 2026-12-09), every mid-edge node
on its own tag's closed-form face and each of the 156 edges across the solids on the circle they meet along. Amended
2026-12-09 (the user's second answer on its gate time): by default lens 1 on the barrel's lower section,
`fixtures/lens_seat/lens_seat.step` (the same seat and circles; 12,027 tets against 35,380), the whole barrel when
`RUMI_STEP_SIZES` is set.

## Alternatives

- Keep the refusal: the rule is built and tested, and Phos's triplet needs a Tet10 of its parts for R17's
  mirror-grade fields; the library call `promote_bonded` would stay private.
- Lift it for parts only: the STEP path uses the same `promote_breps`, and a STEP's solids are tagged as parts are
  (`faces::tag_copies`), so the two refusals have one reason.
- Edit the old tests' assertions under their old names: the names would say the opposite of what they check
  (ADR-0055's reasoning).

## Consequences

- Four requests that were `not_implemented` are now runs: a caller that relied on the refusal gets a Tet10 mesh.
- A linear run's id does not change; a quadratic run of several parts or solids is a new run.
- `MORE_THAN_ONE` goes; `agent-guide.md`, spec E8-01's `order` line, specs E4-18 and E3-09, `rumi-mcp`'s and
  `rumi-mesh-inhouse`'s READMEs and ADR-0064's "One part only, as offered" say so with the change.
- A tet folded by a curved bonded edge is the `tet10` error naming it, as for one part: mesh finer.
- Revisit if a bonded edge's mid-edge node is found off one of its parts' faces by more than `ON_SURFACE_MM`.
