# ADR-0034: `recover` pre-flips same-tag surface diagonals to the convex hull's

Status: accepted 2026-10-30 (decided by the user on #1483, option d)
Date: 2026-10-30

Plan: #1310 (Boundary recovery), milestone M2; spec E4-07. CR #1482, from the diagnosis in #1472. Builds on
[ADR-0033](0033-steiner-points-on-protected-tags.md), whose surface contract it changes.

## Context

CR #1482's evidence (#1472's diagnosis): 5101 of triplet solid 1's 12717 surface edges are missing after `delaunay`.
They are same-tag cap diagonals chosen opposite to the convex hull's, so each crosses facets of a hull layer that no
E4-07 step 3 move (2-3 flip, edge removal, 3-2, 4-4) can change, and ADR-0033's Steiner last resort does not
help them. Flipping those diagonals over the same nodes before `delaunay` leaves 1 missing edge on solid 1, 3 on
solid 2 and 2 on solid 3. The user decided on #1483.

## Decision

Before `delaunay`, `recover` flips a surface edge shared by two triangles of the same tag to the other diagonal of
their quad when the two triangles lie on the convex hull's wrong side of it, decided by `orient3d` through
`rumi-predicates`. It repeats until no such edge is left, over the same nodes. A coplanar quad is not flipped.
`Recovered` reports the flips so a caller, and O3's replay, can reproduce them.

## Consequences

- Solids whose cap diagonals oppose the hull's recover without the step 3 moves having to change a hull layer.
- For flipped pairs the recovered boundary is no longer the input triangles; the geometry moves by the quad's sag
  (about 1e-4 mm on the triplet's caps).
- ADR-0033's surface contract (the boundary is the input surface plus Steiner points) changes: it is the surface
  after the flips, then the splits. O3's replay oracle changes (ADR-0011: needs the user's `tests-changed-approved`
  label on the plan PR).
- Spec E4-07 step 1 and its Outputs and degenerate table change (the next item, #1485); `recover` implements them
  after.
- The pre-flip turns a single-tag Schönhardt side quad's reflex diagonal into the hull's, so a Schönhardt prism with
  single-tag side quads needs no Steiner point; step 6's oracle is a prism with one tag per triangle.
- The test is local, so it also flips a reflex (valley) edge of a nonconvex solid, not only an edge on the convex
  hull's wrong side. Existing units that assert every input surface edge survives check against the surface after
  the flips (ADR-0011, `tests-changed-approved` on #1323).
- A consumer that reads `recover`'s boundary as the input surface reads the flip list.
- Revisit if `rumi-mesh-surf` emits the hull diagonal itself, or if a step 3 move that changes a hull layer is found.

## Alternatives

| Option | Trade-off |
| -- | -- |
| a, b, c (CR #1470) | Rejected on #1472's diagnosis: none changes a hull layer. |
| e: `rumi-mesh-surf` emits the hull diagonal | Fixes only this surface source; `recover` still meets any other. |
| flip after `delaunay` | Needs a move that folds the hull, which no step 3 move is. |
| reject | The CR stays open and the plan stalls at M2 on solid 1. |
