# ADR-0082: nist ftc_11 rb is recorded `pass` and ctc_03 rc `under-bar` in the committed baseline

Status: accepted (2026-12-16, by the user: "Both, on [#3354]", relayed by the director: ftc_11 rb from `over-budget` to
`pass`, and ctc_03 rc from `over-budget` to `under-bar`, on [#3354]; ctc_01 rd stays as it is; the
`tests-changed-approved` label is the user's to put on this PR)
Date: 2026-12-16

ADR-0011 says an expected value of a test on `main` changes only with an ADR and the user's label. This is that ADR,
for two entries of one fixture that `crates/rumi-mesh-score/tests/committed.rs` reads:
`fixtures/step/nist/inhouse.baseline.json`.

## Context

The committed tier fails only when a model's outcome is *later* in R11's order than its entry (pass, under-bar,
checks, refused, over-budget, crashed). An entry left `over-budget` lets a model that does better today slip back to
over-budget unnoticed.

At [#3354]'s head (837a79b3, the top of the mesh-quality stack: [#3352], [#3353] B1 of [#3325], [#3354] [#3342]), the
tier was measured in debug, the gate's own profile, twice on farm job rumi-837a79b-1216-185622 (mini1):

| model | entry | run 1 | run 2 |
| -- | -- | -- | -- |
| ftc_11 rb | over-budget | pass at 4.457 mm, 38.2 s, 129,628 tets, min dihedral 19.5 deg | pass, 38.5 s, the same mesh |
| ctc_01 rd | over-budget | pass at 46.503 mm, 62.0 s, 262,608 tets, min dihedral 19.1 deg | pass, 57.7 s, the same mesh |
| ctc_03 rc | over-budget (ADR-0081) | under-bar at 29.745 mm, 44.9 s, min dihedral 4.0 deg | under-bar, 41.2 s, the same mesh |

Both runs gave the same mesh for each model, so the outcomes are deterministic. The tier's budget is 90 CPU s a model.

ADR-0081 recorded ctc_03 rc `over-budget` until [#3336] was fixed, and said the fix's PR re-records it. [#3336]'s fix
([#3340]) is merged, and on this stack ctc_03 rc meshes, under R6's bar.

## Decision

1. **ftc_11 rb's entry** goes from `over-budget` to `pass`.
2. **ctc_03 rc's entry** goes from `over-budget` to `under-bar`. This is ADR-0081's decision 3: the entry returns to
   `refused` or better now that [#3336] is fixed.
3. **ctc_01 rd stays `over-budget`.** At 62 s it has 1.45 times headroom under 90 CPU s, and a loaded machine could
   tip it over, which would fail the gate on a change that did not cause it.
4. **They are recorded on [#3354]**, the top of the stack, where they are measured. On main before the stack, ftc_11
   rb is over-budget.

## Consequences

- **A change that makes ftc_11 rb under-bar or worse fails the gate**, and so does one that makes ctc_03 rc show
  checks, refuse, run over budget or crash.
- **The tier does not yet catch ctc_03 rc's flat cap** ([#3341], min dihedral 4.0 deg): it is under the bar today,
  and the entry records that.
- **A slower machine is the risk**: in debug on mini1, ftc_11 rb has 2.3 times headroom under 90 CPU s, and ctc_03 rc
  2 times.

[#3325]: https://github.com/ELEOptics/rumi/issues/3325
[#3336]: https://github.com/ELEOptics/rumi/issues/3336
[#3340]: https://github.com/ELEOptics/rumi/pull/3340
[#3341]: https://github.com/ELEOptics/rumi/issues/3341
[#3342]: https://github.com/ELEOptics/rumi/issues/3342
[#3352]: https://github.com/ELEOptics/rumi/pull/3352
[#3353]: https://github.com/ELEOptics/rumi/pull/3353
[#3354]: https://github.com/ELEOptics/rumi/pull/3354
