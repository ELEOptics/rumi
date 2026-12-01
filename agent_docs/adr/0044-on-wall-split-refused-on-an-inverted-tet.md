# ADR-0044: An on-wall split is refused when it would build a flat or inverted tet

Status: accepted 2026-11-12 (decided by the user on #2010; the scope narrowed by CR #2029)
Date: 2026-11-12

Plan: #1772 (Delaunay refinement); work item #1990; spec E4-08 steps 4 and 5. CR #2009 (option A) and CR #2029
(option b). Changes one existing assertion set, so the PR needs the human's `tests-changed-approved` label (ADR-0011).

## Context

An on-wall split (a subsegment or subfacet split) puts its point on the walls only up to `f64` rounding. The spec said
the facets of the seed tets that bound the cavity are in the star "by construction", with no `orient3d` test. On a
near-flat sliver the point can lie on the far side of a seed tet's facet, so the retriangulation built a flat or
inverted tet. In a debug build the exact hex prism then panicked on `orient3d`'s precondition at 89 nodes (CR #1989,
traced in CR #2009). Every later predicate (`insphere`, `locate`) trusts the store's orientation, so the inverted tet
must not be made. The user chose on #2010 to refuse and divert at `insert_on_walls`, where the tet is made.

## Decision

1. `insert_on_walls` tests every boundary facet of the cavity with `orient3d`, a seed tet's too. Only the open walls
   (the walls being split) pass by construction, and only to the extent the point is strictly on their positive side.
2. A wall the point is not strictly beyond (on or past it) is refused as unseen, naming that wall; the caller splits
   that wall instead (the diversion). Nothing changes on a refusal.
3. `retriangulate` always asserts every finite new tet is positive (the `positive` flag is gone).
4. The existing test `an_on_wall_split_on_a_sliver_is_accepted_whatever_the_rounding_sign` asserted the opposite
   (the split goes in, three faces replace the open wall). It is replaced by
   `an_on_wall_split_on_a_sliver_is_refused_and_diverted_to_the_wall_it_is_past`: the same fixture and point, now
   `Walled::Refused` naming the side wall, and the triangulation and walls unchanged.
5. Spec E4-08 steps 4 and 5 are amended: "by construction" holds only for the wall facets the point is on.

CR #2029 (option b): the diversion keeps the exact hex prism all-positive to 120 nodes, but its full run does not
terminate (it passes 1900 nodes). #1990 lands the diversion; termination stays with #1878, after #1968. The new
test `the_exact_hex_prism_refines_past_89_nodes_with_every_tet_positive` stops at 120 nodes.

## Consequences

- No inverted tet is built by an on-wall split, so the store stays valid for `locate` and `insphere`.
- More splits are refused and diverted to a wall; a flat sliver costs an extra wall split, not a panic.
- Revisit when #1878 settles termination of the full prism run.
