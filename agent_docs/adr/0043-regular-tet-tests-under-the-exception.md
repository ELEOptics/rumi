# ADR-0043: Four regular-tet assertions change under the input-derived exception

Status: accepted 2026-11-11 (decided by the user on #1965; the fourth assertion on #1977)
Date: 2026-11-11

Plan: #1772 (Delaunay refinement), milestone M2; work item #1788; spec E4-08. CR #1959 (three assertions, option A) and
CR #1976 (the fourth). Numbered 0043: 0042 is taken on `main` (`0042-import-topology-analytic-surfaces-measured-gaps`).
Changes existing assertions, so the PR needs the human's `tests-changed-approved` label (ADR-0011).

## Context

The approved spec's input-derived exception (a feature segment whose two faces meet below 90 degrees, and an acute
vertex) covers every tet of the regular tetrahedron: each dihedral is about 70.5 degrees and each face has its own tag,
so all six edges are acute dihedral segments. `Refined.exception` is then `[0]`, the queue skips the tet, and the
final check skips it. Four existing inline tests in `crates/rumi-mesh-tet/src/refine.rs` were written before the
exception and assume the regular tet is refined or refusable like any other. Option B (enforce `max_edge` inside the
exception) amends the spec and leaves the first test failing, so it was not chosen.

## Decision

The spec's rule stays as written. These four assertions change, and nothing else in existing tests:

1. `a_regular_tet_needs_no_point`: `refined.exception` is `[0]`, not empty. No point, one tet, nodes unchanged, as before.
2. `a_refined_tet_passes_the_debug_hook`: with a 1.5 mm size bound the regular tet gets no Steiner point
   (`steiner` is empty), not at least one. The constrained-Delaunay assertion stays.
3. `a_point_over_the_cap_is_node_cap`: with a 1 mm size bound and a cap of 4, `refine` returns `Ok`, not `NodeCap`.
   The cap-3 assertion (the input is over the cap) stays.
4. `the_final_check_refuses_a_result_with_a_bad_interior_tet`: the refused case (1 mm bound, a driver that has run
   nothing) moves to the 2 mm box, whose dihedrals are all 90 degrees (exception empty); the regular tet with a 1 mm
   bound is now an `Ok` case; the no-size-bound `Ok` assertion stays.

The intent of 2, 3 and 4 is carried by new tests on a fixture whose dihedrals are all at least 90 degrees:
`a_refined_box_passes_the_debug_hook` (a refined mesh passes the debug hook with a Steiner point),
`a_box_point_over_the_cap_is_node_cap` (a cap below the needed nodes gives `NodeCap`), and the box case of 4 itself.
The exception's own tests are `the_exception_is_empty_on_a_box` and `the_exception_holds_the_tets_on_a_sixty_degree_edge`.

## Consequences

- The regular tet no longer exercises refinement in these tests; the box does.
- A solid whose every edge is acute (a regular tet) is returned unrefined, with `exception` holding all its tets. The
  plan's kill criterion (an exception above 5% of a solid's tets) is how that is judged on real solids.
- Revisit if the spec's exception rule is amended (option B).
