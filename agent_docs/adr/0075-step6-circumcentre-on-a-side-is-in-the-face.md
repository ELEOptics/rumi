# ADR-0075: Step 6 reads a circumcentre on a triangle's side as in the face, and the 2 mm tube's digest is re-recorded

Status: accepted (2026-12-11, by the user, in the director's session: "Approve (Recommended)", their answer to "The
hypotenuse fix in step 6, with an ADR that re-records the 2 mm and 5 mm digests (2385 nodes / 7738 tets becoming
652 / 2064)")
Date: 2026-12-11

Branch `engines/lane-5` of the engines programme (rumi v1.1). ADR-0011 says a committed test changes only with an ADR
and the user's label. This is that ADR, for one expected value in `crates/rumi-mesh-inhouse/tests/identity.rs`; the
`tests-changed-approved` label goes on PR [#3151].

## Context

E4-05 step 6, "Boundary-piece split", asks for a piece when a bad triangle's circumcentre `c` is outside the face. The
spec defines outside as: the point of `c` "is in no kept triangle". `refine.rs` tested this with `in_live_face`, which
is true only when spade's `locate` gives `OnFace` in a kept triangle. That is the insertion test of step 6d. Used here,
it reads a point on a side of a kept triangle as outside.

A right triangle's circumcentre is the midpoint of its hypotenuse. A structured grid of boundary samples gives right
triangles: a cylinder's (u, v) rectangle is one. So on such faces a bad right triangle asked for its nearest boundary
piece instead of getting a point. The new halves made right triangles again, and the faces asked round after round.

- NIST ftc_08 rc, face 49 (a cylinder along y), with #3147's trial 75-degree limit: 2549 of its 2785 asks were of
  this kind. They halved seam pieces down to `MESH_MIN_PIECE`, and the part met `SPLIT_ROUND_CAP` (row `round-cap`,
  split by the director on 2026-12-11).
- The 2 mm thin tube of `identity.rs` takes the same path. Its recorded mesh of 2385 nodes and 7738 tets was refined
  by these false asks.

## Decision

1. The boundary-piece split's test reads "in no kept triangle" on the closed triangle. `in_kept_triangle` is true
   `OnFace` in a kept triangle, and also `OnEdge` of a side that is not a boundary piece when either triangle of that
   side is kept. On a boundary piece or a vertex it is false, as before. Its walk starts at a corner of the bad
   triangle, as the inside test's does since `470b4e9d`; both sides of the edge are read, so the direction spade
   names the edge in does not matter.
2. Insertion is unchanged: `OnFace` only (step 6d). A chord-bad triangle whose circumcentre is in the face but not
   `OnFace` gets its centroid, as the spec says for a circumcentre that "neither inserts nor asks".
3. `identity.rs` re-records the 2 mm tube, with no other change to the test:

   | Tube | Before | After |
   | -- | -- | -- |
   | 2 mm | 2385 nodes, 7738 tets, `0x52e8_c65e_fe46_7d21` | 652 nodes, 2064 tets, `0x9362_1088_75b3_0eec` |
   | 5 mm | 1771 nodes, 6457 tets, `0xa0fe_9d4f_6992_6a8b` | unchanged: re-checked, the same three values |

   The 5 mm tube was re-checked and does not move, so its row is left as it is. The test failed with the fix on the
   2 mm values before they were changed, and passes after (2026-12-11, release; the full gate runs it in debug).

## Consequences

- The committed tier (`crates/rumi-mesh-score/tests/committed.rs`) passes with the fix (2026-12-11, release, 103 s):
  no committed model regresses.
- The unit test `a_point_on_an_edge_between_two_kept_triangles_is_in_the_face` (new, in `refine.rs`) goes red before
  the fix and green after.
- ftc_08 x2 and stc_08 still meet the round cap with the fix (100 to 107 rounds are needed): CR #3150, row
  `split-rounds`.
- No spec text changes: the spec already says "in no kept triangle".

[#3151]: https://github.com/ELEOptics/rumi/pull/3151
