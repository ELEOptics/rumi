# ADR-0091: the split rounds' test on triplet-2816 adds two points, not three

Status: accepted (2026-12-23, by the director under the user's delegation of 2026-12-23, "Keep working and go with your
recommended decisions until I'm back", on CR [#3419]; the `tests-changed-approved` label is for the two tests below)
Date: 2026-12-23

ADR-0011 says an existing test on `main` changes only with an ADR and the label. This is that ADR, for two tests of
`rumi-mesh-tet`.

## Context

E4-08 step 1's split rounds split every encroached subsegment at a stuck face's nodes. CR [#3419] changes that: a round splits
only the subsegments that pin a stuck face, the edges of it that the segment between its two tets' apexes does not pass strictly
inside. The encroached ones are split only when no subsegment pins a face. Two tests depend on which points the rounds add on
`fixtures/repro/triplet-2816.txt`:

| | Round 1 | Round 2 | Points |
| -- | -- | -- | -- |
| encroached subsegments (before) | 1 split | 2 splits | 3 |
| pinning subsegments (now) | 1 split | 1 split | 2 |

Both ways, 4 faces are left before the first round, and none after the second.

## Decision

1. **`tests/split_rounds.rs`, `triplet_2816_restores_after_split_rounds`:** "points added" is 2, still an exact count.
2. **`src/refine.rs`, `an_insertion_that_breaks_a_new_face_is_refused_and_changes_nothing`:** its tet exists only after the old
   rounds' three splits, so the test now names those splits (6-1001, then 6-1186 and 6-1228) in place of calling
   `recover_split`. Its tet, its point and its assertions are unchanged, word for word.

## Alternatives

- **Keep the old rule for this fixture.** Two rules for one step.
- **Choose another tet for the refused insertion.** That would change what the test checks.

## Consequences

- The second test no longer follows the split rule, so a later change of the rule leaves it alone.
- `fixtures/repro/triplet-2816.repro.json` still records a pass (ADR-0078), and `repro.rs` still checks it.

[#3419]: https://github.com/ELEOptics/rumi/issues/3419
