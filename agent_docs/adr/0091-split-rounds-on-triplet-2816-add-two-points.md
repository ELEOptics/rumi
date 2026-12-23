# ADR-0091: the split rounds' test on triplet-2816 adds two points, not three

Status: accepted (2026-12-23, by the director under the user's delegation of 2026-12-23, "Keep working and go with your
recommended decisions until I'm back", on CR [#3419]; the `tests-changed-approved` label is for the three tests below)
Date: 2026-12-23

ADR-0011 says an existing test on `main` changes only with an ADR and the label. This is that ADR, for three tests of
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

A third test, `ftc_08_e2_restores_after_split_rounds`, is run by hand on a fetched part's surface, so no gate shows when it goes out
of date. It was out of date on `main` whichever rule is used: on the surface it was written for (lane-10, 028de28a) recovery now
leaves no face where it expects 1, so no round runs and 1 point is added where it expects 3. On the surface `main` makes at 9b433a4b,
recovery leaves 11 faces, and one round clears them with 22 points under the old rule and 11 under the new one.

## Decision

1. **`tests/split_rounds.rs`, `triplet_2816_restores_after_split_rounds`:** "points added" is 2, still an exact count.
2. **`src/refine.rs`, `an_insertion_that_breaks_a_new_face_is_refused_and_changes_nothing`:** its tet exists only after the old
   rounds' three splits, so the test now names those splits (6-1001, then 6-1186 and 6-1228) in place of calling
   `recover_split`. Its tet, its point and its assertions are unchanged, word for word.
3. **`tests/split_rounds.rs`, `ftc_08_e2_restores_after_split_rounds`:** it reads the surface `rumi-mesh-score dump` writes today, and
   expects 11 faces left by recovery and 11 points added, both exact. It stays a test run by hand.

## Alternatives

- **Keep the old rule for this fixture.** Two rules for one step.
- **Choose another tet for the refused insertion.** That would change what the test checks.
- **Leave the ftc_08 e2 test for an issue.** It would keep failing for whoever runs it by hand.

## Consequences

- The second test no longer follows the split rule, so a later change of the rule leaves it alone.
- The third test's counts belong to one surface, so a change to the surface mesher that moves ftc_08 e2's mesh outdates them again.
- `fixtures/repro/triplet-2816.repro.json` still records a pass (ADR-0078), and `repro.rs` still checks it.

[#3419]: https://github.com/ELEOptics/rumi/issues/3419
