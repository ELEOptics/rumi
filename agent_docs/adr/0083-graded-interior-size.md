# ADR-0083: the in-house mesher grades its interior size from the surface, at a slope of 0.35

Status: accepted (2026-12-17, by the user, relayed by the director: "Split it, 15% bar" for the oracle and "0.35" for
the slope, on CR [#3370]; the `tests-changed-approved` label for the two thin-tube digests is the user's to put on this
PR)
Date: 2026-12-17

## Context

ADR-0071 sized the interior by one bound: `refine_frozen_sized` takes a tet with an edge over sqrt 2 `h` as bad.

**When the surface is much finer than `h`,** for example a thin wall, a small hole or a lens rim on a large part:

- the bound lets one layer of tets span from the fine surface to the coarse interior;
- that layer is flat;
- the improvement pass then works for hours.

**On nist stc_08 ap242-e3** at the fetched tier's size (19.301 mm):

- 36.7% of the refined tets are under 25° (`IMPROVE_INSERT_BELOW`);
- `improve` did not finish within 2 CPU hours.

**Row graded-size** was proposed by the director from restore-flatten's CR [#3223]. The user set its oracle on
2026-12-17, "Split it, 15% bar":

1. stc_08's refined mesh (the frozen driver's output, before `improve`) has under 15% of its tets under 25°.
2. The triplet stays above R6's bar.
3. The committed tier is no worse.

`improve`'s time on stc_08 became its own row, `improve-time`. A census of stc_08's bad tets put the hours in
`improve`'s interior insertions, not at the surface.

## Decision

1. **The size field.** A new public function, `rumi_mesh_tet::refine_frozen_graded(recovered, bound, max_edge, slope, max_nodes)`. It is the sized frozen driver with a size field in place of the one bound. A tet is bad, too, when its
   longest edge is over:

   h(c) = min(`max_edge`, min_i (s_i + slope |c − p_i|))

   - c is the tet's centroid, its nodes summed in ascending id order.
   - p_i runs over the boundary nodes of the patches the driver received.
   - s_i is the mean length of p_i's boundary edges. The edges are taken in ascending node order, and a node's lengths
     are summed in that order, so no hash order reaches the mesh.

   So the interior's size grows from the surface's to `max_edge` by at most `slope` per unit of distance.

   - A tet over the field whose circumcentre doesn't go in joins the exception, as a size-bad tet does under ADR-0071.
   - No tet outside the exception has an edge over the field at its centroid.
   - The field is an `f64` sizing decision, like the size bound itself. No topological decision reads it.
   - The driver finds the minimum on a uniform grid of the boundary nodes, searching rings of cells until no farther
     node can lower it. That gives the same value as a scan of every node.
   - `refine_frozen_sized` is unchanged.

2. **The slope** is `rumi_core::tolerance::GRADE_SLOPE` = 0.35, the user's choice from the ladder below.

3. **The in-house mesher** (`volume_of`, and so `mesh_solids`, `mesh_parts` and their runs) calls
   `refine_frozen_graded` at sqrt 2 `h` and `GRADE_SLOPE`, where it called `refine_frozen_sized`.

4. **The two thin-tube digests** of `crates/rumi-mesh-inhouse/tests/identity.rs` (`thin_tubes_mesh_as_before_the_speed_up`)
   are re-recorded. They are this ADR's expected values under ADR-0011:

   - 2 mm: (652 nodes, 2,064 tets, `0x9362108875b30eec`) to (1,310, 6,078, `0xd8e38605c38b25b2`);
   - 5 mm: (1,756, 6,327, `0xfb72bd6fbd4e89f2`) to (4,335, 22,360, `0x89e38b6289d147d2`).

   Each was the same in two processes. They stay the bit-for-bit guard for later speed-ups.

## The ladder the slope was chosen from

**Setup:**

- Measured on 4b20f5f2 plus the prototype, with the slope as a switch. The prototype differs from decision 1 only in
  how `s_i` is summed, and the 2 mm tube's digest at 0.35 is the same under both.
- stc_08 columns: release, local, by `graded_stc08.rs`'s measurement.
- Triplet, tier and tube columns: farm jobs rumi-896ff16-1217-203310 (none, 0.5, 0.35, 0.3) and
  rumi-b07b0cb-1217-203227 (0.4). Both were green on counted results: `r6.rs` 5 passed, `committed.rs` 1 passed, at
  each slope.

| slope | stc_08 refined, under 25° | stc_08 nodes | triplet min dihedral | triplet nodes | committed tier | 2 mm tube nodes |
| -- | -- | -- | -- | -- | -- | -- |
| none (ADR-0071) | 36.67% | 202,209 | 25.19° | 21,980 | pass | 652 |
| 0.5 | 15.58% (misses) | 619,389 | 25.73° | 26,246 | pass | 1,060 |
| 0.4 | 14.98% | 765,857 | 25.80° | 28,609 | pass | 1,192 |
| **0.35** | **14.71%** | **875,296** | **26.48°** | **30,621** | **pass** | **1,310** |
| 0.3 | 14.32% | 1,022,510 | 25.89° | 33,517 | pass | 1,452 |

**What the ladder shows:**

- The fraction flattens near 14%, about 0.25 points per 100,000 nodes, with no knee. Below that is likely the radius-edge
  driver's slivers, which it doesn't target; lowering it further is `improve`'s work (row `improve-time`).
- 0.4 clears the bar by 0.02 points; 0.35 by 0.29; 0.3 by 0.68.
- The triplet's margin over R6's bar is 10.2° to 11.5° at every slope.
- The tier's outcomes and time are unchanged.

## Alternatives

- **Keep the single bound (ADR-0071):** stc_08 stays at 36.7%.
- **A steeper slope:** 0.5, the first value measured, misses the bar at 15.58%. 0.4 meets it by 0.02 points.
- **A gentler slope:** 0.3 costs 17% more nodes than 0.35 for 0.39 points.
- **Size each node from its shortest boundary edge, not its mean:** 15.65% at 0.5, at 813,207 nodes. Worse at more
  nodes.
- **Grade on the distance to the surface alone (h = s_min + g d):** finer everywhere on a part with one small
  feature. The local s_i keeps a coarse face's interior coarse.
- **Grade inside `refine_frozen_sized`:** it changes that function's promise that a bound no edge reaches gives the
  unsized driver's mesh (`frozen_sized.rs`). A separate function keeps it.

## Consequences

- **More interior nodes.** Every in-house mesh whose surface is finer than `h` gets more:
  - 2.0 and 2.5 times on the thin tubes;
  - 1.4 times on the triplet;
  - 4.3 times on stc_08 (refined).
  - Any other recorded in-house node count moves too. `NODES_PER_SURFACE_NODE`'s cap held at every slope.
- **Two acceptance tests.**
  - `crates/rumi-mesh-tet/tests/frozen_graded.rs` checks the field's promise on `fixtures/repro/triplet-2816` at
    5 mm: no tet outside the exception over the field, and the sized driver's mesh over it.
  - `crates/rumi-mesh-inhouse/tests/graded_stc08.rs` holds the user's 15% bar on stc_08. It is ignored as a fetched-tier
    test, run by hand (ADR-0034, [#3370]).
- **`improve` on stc_08 still doesn't finish.** That is row `improve-time`.

[#3223]: https://github.com/ELEOptics/rumi/issues/3223
[#3370]: https://github.com/ELEOptics/rumi/issues/3370
