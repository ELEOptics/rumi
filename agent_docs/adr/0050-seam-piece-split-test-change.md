# ADR-0050: A split piece on a seam edge has one face's tag

Status: accepted (the user, 2026-11-25, in the `/orchestrate` session for plan [#2351]; `tests-changed-approved` on PR [#2363])
Date: 2026-11-25

Plan: [#2351] (In-house surface source), milestone M3, work item [#2456] (CR [#2449]), changing an assertion that
[#2386] added. Changes an existing assertion in `crates/rumi-mesh-surf/src/refine.rs`, so the PR needs the human's
`tests-changed-approved` label (ADR-0011).

## Context

`refine::tests::encroached_piece_splits_in_both_faces` checks step 6's boundary-piece split on the barrel at 20°. It
asserts that each split piece's midpoint node is a corner of triangles of two faces (`tags.len() >= 2`). Before
[#2456], every piece split on that input lay on a mated edge between two faces (4 pieces, on edges 10 and 15).

Spec E4-05 as amended by CR [#2449] gives a sized chord-bad triangle its circumcentre, placed and split as the 3D-angle
rule's. On the barrel this splits 12 pieces. 7 of them lie on seam edges: edges 2, 5 and 11, each with two `Seam` trims
in one face (brep:1, brep:3, brep:7). A seam edge has the same face on both sides, so its midpoint carries that face's
one tag, and the assertion cannot hold. The surface stays watertight, and no triangle uses an old piece.

## Decision

| Assertion | Old | New |
| -- | -- | -- |
| `refine.rs` `encroached_piece_splits_in_both_faces`, tags at a split piece's midpoint | `tags.len() >= 2` for every piece | `tags.len() >= 2` for a piece on an edge between two faces; exactly the face's one tag for a piece on a seam edge |

The watertight check, the no-old-piece check and `report.refused == 0` are unchanged.

## Consequences

- The test pins what the split means on both kinds of edge: shared by the two faces of a mated edge, kept in one face
  on a seam.
- Considered and rejected: a fallback to the centroid when a chord-bad circumcentre would split a seam piece. That keeps
  the assertion, but adds a code path only to serve it, and may bring back the close centroids [#2445] traced on the
  r 6 mm cylinders, which have seams.

[#2351]: https://github.com/ELEOptics/rumi/issues/2351
[#2363]: https://github.com/ELEOptics/rumi/issues/2363
[#2386]: https://github.com/ELEOptics/rumi/issues/2386
[#2445]: https://github.com/ELEOptics/rumi/issues/2445
[#2449]: https://github.com/ELEOptics/rumi/issues/2449
[#2456]: https://github.com/ELEOptics/rumi/issues/2456
