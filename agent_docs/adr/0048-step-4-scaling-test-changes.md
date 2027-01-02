# ADR-0048: Step 4's uv scaling on every path, and the rumi-mesh-tet values it moves

Status: accepted (the user, 2026-11-23: `tests-changed-approved` on PR #2363)
Date: 2026-11-22

Plan: [#2351] (In-house surface source), milestone M1, work item [#2354], with [#1178] (reused), [#1127] and [#1187].
Changes existing assertions and expected values in `crates/rumi-mesh-tet/tests/refinement.rs`, so the PR needs the
human's `tests-changed-approved` label (ADR-0011).

## Context

Spec E4-05 step 4 already says the CDT runs in a uv scaled per face, but the code runs it unscaled, so a stretched
face (a long cylinder, a B-spline) gets a triangulation that is poor in 3D. The sized surface of plan [#2351] needs the
scaling beside spade's angle limit. The plan keeps `sizing: None` on today's edges, so only step 4's scaling reaches
the default path, and the default path's meshes move with it. The spike ([#2352], part (b), comment on the plan issue,
debug `cargo test -p rumi-mesh-surf -p rumi-mesh-tet` with the scaling only) listed what moves.

## Decision

Step 4's scaling applies on every path. The `rumi-mesh-tet` expected values it moves are re-stated by the scaling
item ([#1178]), from a release build on the item's head. The values below are the spike's reading.

| Assertion | Old | New |
| -- | -- | -- |
| `refinement.rs:459` `cooke_lens_1_is_restored`, `solid order` (Lens 1 nodes) | 804 | 822 |
| `refinement.rs:461` `cooke_lens_1_is_restored`, `the faces recover leaves` | 12 | 6 |
| `TRIPLET`, `triplet_barrel` | 1504 | 1504 (unchanged) |
| `TRIPLET`, `triplet_lens1` | 4241 | 4585 |
| `TRIPLET`, `triplet_lens2` | 2139 | 2321 |
| `TRIPLET`, `triplet_lens3` | 3387 | 3640 |
| `COOKE`, `cooke_lens1` | 804 | 822 |
| `COOKE`, `cooke_lens3` | 598 | 629 |
| `COOKE`, `cooke_image_plane` | 256 | 256 (unchanged) |
| `COOKE`, `cooke_lens2` | 385 | 383 |
| `COOKE`, `cooke_barrel` | 2030 | 1326 |

Only the first row fails today: `cooke_lens_1_is_restored` stops at 804 against 822, so the 12 against 6 on the next
line was not reached and is read with the spike's `scale_probe`. The `TRIPLET` and `COOKE` columns feed
`fixture_solids_refine`, ignored for [#2233], so their new values are not exercised until [#2233]. No assertion under
`crates/rumi-mesh-surf` moves, so the kill row's clause ("a committed `rumi-mesh-surf` assertion needs a change") is not
triggered. A moved `rumi-mesh-surf` value found when the item runs is never entered here: it stops the item and is
escalated, as is any test that fails beyond the values above.

## Consequences

- The counts again pin the fixtures the tests were written against, now under the scaled step 4.
- The `COOKE` and `TRIPLET` values are re-read in release from the item's head; a figure that differs from this table
  stops the item and is escalated, as a moved value outside it is: the table is what the human accepted.
- Considered and rejected: scaling only when `sizing` is `Some`. Spec E4-05 says the scaling applies on every path, and
  two step-4 behaviours would be two paths to keep in step.
- Considered and rejected: deriving the counts from `recover` at run time, which drops that check (ADR-0046's reasoning).
- Revisit if the re-read finds a moved value outside this table.

[#1127]: https://github.com/ELEOptics/rumi/issues/1127
[#1178]: https://github.com/ELEOptics/rumi/issues/1178
[#1187]: https://github.com/ELEOptics/rumi/issues/1187
[#2233]: https://github.com/ELEOptics/rumi/issues/2233
[#2351]: https://github.com/ELEOptics/rumi/issues/2351
[#2352]: https://github.com/ELEOptics/rumi/issues/2352
[#2354]: https://github.com/ELEOptics/rumi/issues/2354
