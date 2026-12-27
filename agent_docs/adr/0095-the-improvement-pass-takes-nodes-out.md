# ADR-0095: the improvement pass may take nodes out

Status: accepted (2026-12-26, by the user, relayed by the director, on CR [#3486]: "Approve proposed (Recommended)", for the spec text,
the four constants, this ADR and the two digests below)
Date: 2026-12-26

## Context

The refinement leaves clumps of nodes that are too close together at sound walls, and the worst tets of many parts sit in them
(`agent_docs/knowledge/16-under-bar-census.md`, cause 1). The improvement pass (spec E4-09) could move nodes and add them, never take
one out, so it could not thin a clump.

## Decision

1. **A new step, between the second smoothing and the insertion, merges an interior node into a neighbor** (E4-09, part 2, item 4). A
   merge is kept only if it raises the worst angle of what it touches.
2. **A merge that needs smoothing after it is tried only on tets under 15 degrees**, and so are the nodes around such a tet. Four
   constants: `IMPROVE_MERGE_TRY_BELOW` 15 degrees, `IMPROVE_MERGE_TRIES` 3, `IMPROVE_MERGE_AROUND_TRIES` 8,
   `IMPROVE_MERGE_AROUND_MAX` 2,000.
3. **An interior node's index may change; a boundary node's does not.** `Improved` promised before that no index changes.
4. **The two thin-tube digests in `crates/rumi-mesh-inhouse/tests/identity.rs` are re-recorded**:

| Tube | Before: nodes, tets, digest | After |
| -- | -- | -- |
| 2 mm | 1310, 6078, 0xd8e38605c38b25b2 | 1292, 5972, 0xc750c7317bf00114 |
| 5 mm | 4344, 22410, 0x5bea1d8d14b43be7 | 4331, 22341, 0xa4287e2858bd6c2d |

## What it gives

At 0.05 of the diagonal, from CR #3486's prototype (the full table, with the CPU times, is there; the PR has the same parts on the
final code).

- No failing part measured (6 of 18) gets over the 15 degree bar. The number of bad tets falls sharply: nist ftc_11 ap242-e2 goes
  from 3.96 degrees with 10,397 tets under 15 to 8.51 with 455, stc_08 ap242-e3 from 6.60 with 2,453 to 13.83 with 3.
- The 11 files that pass still pass, several with more margin (ctc_01 rd 15.18 to 19.50).
- **Losses:** ftc_11 rb 21.71 to 17.05 and ftc_10 rb 16.29 to 15.49, both passing. The fixture `seam_fillet`, under the bar before,
  2.46 to 2.38.

## Alternatives

- **The smoothing trial on every tet under 25 degrees.** Better on the worst parts (ftc_11 ap242-e2 13.65), but ftc_10 rb, which
  passes, falls to 13.91.
- **That variant only after the pass ends with a tet under 15.** Loses no passing part, but gains 0.75 degrees on ftc_11 ap242-e2,
  costs 8 to 180 percent more CPU, puts ctc_03 rc over the tier's budget in the suite, and breaks `stall_rule.rs`.
- **Fix the refinement so that it leaves no clump.** The step that leaves them is found, a fix is not.

## Consequences

- Most in-house meshes change: any with a tet under 25 degrees after the smoothing can. Boundaries do not.
- No outcome of the committed tier moves.
- ctc_02 rc and ctc_05 rd still need the thin corners of #3369 fixed to pass.

[#3486]: https://github.com/ELEOptics/rumi/issues/3486
