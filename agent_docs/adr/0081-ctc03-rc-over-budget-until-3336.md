# ADR-0081: nist ctc_03 rc is recorded over-budget in the committed baseline until [#3336] is fixed

Status: accepted (2026-12-16, by the user: "P, re-record ctc_03 rc", relayed by the director; the option read "Land P
now; the baseline's ctc_03 rc becomes over-budget with [#3336] named as why; it returns to refused or better when [#3336] is
fixed"; CR [#3332]; the `tests-changed-approved` label is the user's to put on this PR)
Date: 2026-12-16

ADR-0011 says an expected value of a test on `main` changes only with an ADR and the user's label. This is that ADR,
for one entry of one fixture that `crates/rumi-mesh-score/tests/committed.rs` reads:
`fixtures/step/nist/inhouse.baseline.json`.

## Context

CR [#3332] ("P") changes spec E4-05 step 6's angle loop: its "no lower" end needs `MESH_FLOOR_PATIENCE` (3) rounds in a
row with no fewer triangles under the floor, not one. On main, ctc_03 rc's planar face brep:7 left the loop with 3,091
of its 6,422 triangles under 20 degrees, and `recover` refused that patch ("cannot be recovered as one facet"), so the
committed tier records it refused (rank 3).

Under P, brep:7 reaches the floor and `recover` gets past it. It then changes the flat patch of brep:17 without
refusing ([#3336]), and the boundary check refuses the mesh at the end, after refine and improve. Measured on the
release scorer, `one step-at`, alone on one machine with no budget:

| | outcome | time |
| -- | -- | -- |
| main | refused:mesh-tet, brep:7 | 58.6 s |
| P | refused:boundary, brep:17 ([#3336]), failing the check right after `recover` | 165.9 s |

So under the tier's 90 CPU s, ctc_03 rc is over-budget (rank 4), and `the_committed_tier_has_not_regressed` fails on it
(farm rumi-87b8256-1216-084321: 1,861 passed, 1 failed). With no budget it is refused in both, at a later stage under P.

## Decision

1. **ctc_03 rc's entry** goes from `refused:mesh-surf face` to `over-budget`. No other entry changes.
2. **The reason is [#3336]**, a defect of `recover` that P exposes and does not cause: main never reaches brep:17 because
   it refuses brep:7 first.
3. **The entry returns** to `refused` or better when [#3336] is fixed; the fix's PR re-records it (a comment on [#3336] says
   so).

## Consequences

- **The tier still catches a worse ctc_03 rc**: only `crashed` ranks after `over-budget`.
- **It no longer catches ctc_03 rc moving from refused to over-budget** for another reason, until [#3336]'s fix restores
  the entry.
- **The fetched corpus** (in no committed baseline) has one other budget-only move under P: ctc_02 ap242-e2, refused to
  over-budget at 120 s, the same refusal on the same patch (brep:154) reached at 121 s instead of 108 s.

[#3332]: https://github.com/ELEOptics/rumi/issues/3332
[#3336]: https://github.com/ELEOptics/rumi/issues/3336
