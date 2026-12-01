# ADR-0049: The boundary-piece split supersedes one circumcentre-insert assertion

Status: accepted (the user, 2026-11-23, in the `/orchestrate` session for plan [#2351]; `tests-changed-approved` on PR [#2363])
Date: 2026-11-23

Plan: [#2351] (In-house surface source), milestone M1, work item [#2386], changing an assertion that [#2360] added.
Changes an existing assertion in `crates/rumi-mesh-surf/src/refine.rs`, so the PR needs the human's
`tests-changed-approved` label (ADR-0011).

## Context

[#2360] added step 6's 3D-angle rule and the test `refine::tests::bad_by_angle_inserts_the_circumcentre`. Its case (1b)
is a 20 mm square with an off-centre vertex at (11, 10) and a 20° floor: the bottom triangle's circumcentre (10, 0.05)
is inside the square, and the case asserted it is inserted (`cdt.num_vertices() > 5`). [#2360]'s scope left
encroachment to the split item, so the assertion was right for it.

Spec E4-05 as amended ([#2353], step 6, "Boundary-piece split") says a circumcentre inside the diametral sphere of one
of its triangle's boundary pieces asks for that piece to be split, instead of being inserted. The bottom piece's apex
angle at (10, 0.05) is 89°, so the circumcentre is inside the piece's sphere, and [#2386], which implements the split,
asks for the piece and inserts nothing.

## Decision

Case (1b) of `bad_by_angle_inserts_the_circumcentre` asserts the spec's behaviour:

| Assertion | Old | New |
| -- | -- | -- |
| `refine.rs` case (1b), vertices after `refine` | `cdt.num_vertices() > 5` ("an interior circumcentre was not inserted") | `cdt.num_vertices() == 5` ("an encroaching circumcentre was inserted") |
| `refine.rs` case (1b), asks | (none) | `cache.take_asks()` contains piece `[0, 1]` ("the bottom piece was not asked for") |

Case (2) of the same test (the cylinder at 20°) still checks that an interior circumcentre in no piece's sphere is
inserted, at its `Surface::invert` foot.

## Consequences

- The test pins the amended spec: encroachment splits, an interior circumcentre in no sphere inserts.
- Considered and rejected: keeping (1b)'s assertion by letting a direct `refine` call skip the ask, a code path only a
  test would use.
- Considered and rejected: moving (1b)'s vertex so its circumcentre leaves every sphere, which changes the fixture, a
  test change of the same kind, and drops the encroachment check the new assertion gives.

[#2351]: https://github.com/ELEOptics/rumi/issues/2351
[#2353]: https://github.com/ELEOptics/rumi/issues/2353
[#2360]: https://github.com/ELEOptics/rumi/issues/2360
[#2363]: https://github.com/ELEOptics/rumi/issues/2363
[#2386]: https://github.com/ELEOptics/rumi/issues/2386
