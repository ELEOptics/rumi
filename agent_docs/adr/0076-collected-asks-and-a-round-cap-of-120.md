# ADR-0076: A face that asks collects its asks across its passes, the round cap is 120, and the 5 mm tube and ftc_11 are re-recorded

Status: accepted (2026-12-11, by the user, in the director's session: "Both halves + ADR (Recommended)", their answer
after being shown that the 5 mm tube goes from 1771 / 6457 to 1756 / 6327, that `nist_ftc_11_asme1_rb` goes from refused
(2.2 s) to over budget, and that ftc_09, ftc_10 and ctc_03 improve; their first answer to CR [#3150] was "Both
(Recommended)")
Date: 2026-12-11

Branch `engines/lane-5` of the engines programme (rumi v1.1), row `split-rounds`. CR [#3150] amends E4-05 step 6 (an
approved spec, core). ADR-0011 says a committed expected value changes only with an ADR and the user's label. This is
that ADR, for two values: the 5 mm row of `crates/rumi-mesh-inhouse/tests/identity.rs`, and `nist_ftc_11_asme1_rb` in
`fixtures/step/nist/inhouse.baseline.json`. The `tests-changed-approved` label goes on PR [#3151].

## Context

E4-05 step 6's boundary-piece split abandoned a face at the first pass of `refine` in which a triangle asked for a piece.
Each round then settled only that pass's asks, and the pieces that refinement would reach later were asked one round at a
time. With ADR-0075's fix and CR [#3147]'s 75-degree limit, NIST ftc_08 ap242-e2, ftc_08 rc and stc_08 needed 102, 107
and 100 rounds against `SPLIT_ROUND_CAP` 60 (CR [#3150], measured 2026-12-11).

## Decision

1. A face that asks keeps running steps 5 and 6. The triangles that do not ask take their points; the ones that ask take
   none (a chord-bad one gets no centroid). It stops when a pass inserts nothing, or by the angle rule's "no lower" end,
   counted on the triangles under the floor that do not ask. Then it gives all its asks to the round and is abandoned
   for it, as before.
2. `SPLIT_ROUND_CAP` is 120, up from 60. With collected asks the three parts settle in 18 (ftc_08 ap242-e2), 18 (ftc_08
   rc) and 19 (stc_08) rounds (2026-12-11, release, a twentieth of the diagonal, a temporary round log never committed).
   120 is over six times that worst case, and past the 107 rounds the serial tail needed.
3. Two committed values are re-recorded:

   | Value | Before | After |
   | -- | -- | -- |
   | `identity.rs`, 5 mm tube | 1771 nodes, 6457 tets, `0xa0fe_9d4f_6992_6a8b` | 1756 nodes, 6327 tets, `0xfb72_bd6f_bd4e_89f2` |
   | `inhouse.baseline.json`, `nist_ftc_11_asme1_rb` | `refused:mesh-surf face` | `over-budget` |

   The 2 mm tube does not move (652 nodes, 2064 tets, `0x9362_1088_75b3_0eec`, ADR-0075's value).

## Consequences

The committed tier with both halves (2026-12-11, release, `cargo test --release -p rumi-mesh-score --test committed`,
load 10 to 36; budget 90 CPU s), against `inhouse.baseline.json`:

| Model | Baseline | Now | In R11's order |
| -- | -- | -- | -- |
| `nist_ftc_11_asme1_rb` | refused: `mesh-surf face` (2.2 s) | over budget (93.1 s) | worse: re-recorded here |
| `nist_ftc_09_asme1_rd` | over budget | refused: `mesh-tet` (9.4 s) | better |
| `nist_ftc_10_asme1_rb` | over budget | refused: `mesh-surf face` (3.7 s) | better |
| `nist_ctc_03_asme1_rc` | refused: `mesh-surf face` | refused: `mesh-tet` (49.2 s) | the same place; past the surface stage |
| the other four | as recorded | the same outcomes (ftc_06 rd's refusal is named "past a hemisphere", CR [#3147]) | the same |

The baseline records only ftc_11's change: the test asks that no model fall behind its baseline, and the three
improvements do not.

- ftc_11 was refused at the round cap of 60 after 2.2 s. With collected asks, or with a cap of 200 alone (both measured),
  it runs on and passes 90 CPU s. R11 ranks over budget below refused, so the baseline records the new outcome; the
  row `step6-speed` owns the time.
- The three round-cap parts now reach mesh-tet and are refused there ("patch ... cannot be recovered as one facet", 233
  to 491 CPU s): the later row `facet-recovery` (E4-07).
- The new unit test `a_face_that_asks_keeps_refining_and_asks_for_the_pieces_of_later_passes` (`refine.rs`) goes red on
  the old code (nothing inserted after the first ask) and green on the new.

[#3147]: https://github.com/ELEOptics/rumi/issues/3147
[#3150]: https://github.com/ELEOptics/rumi/issues/3150
[#3151]: https://github.com/ELEOptics/rumi/pull/3151
