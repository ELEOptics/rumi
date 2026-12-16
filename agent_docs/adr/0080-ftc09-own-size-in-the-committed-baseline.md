# ADR-0080: nist ftc_09 is scored at its own size in the committed baseline, and records a pass

Status: accepted (2026-12-15, by the user: "I accept c for ftc_09" for the option, and "Tests changed approved" for
this fixture change, shown the exact baseline diff, the 1.76784 mm rule, this ADR and the laptop kill under load; relayed
by the director; CR [#3319]; the `tests-changed-approved` label is on PR #3320)
Date: 2026-12-15

ADR-0011 says an expected value of a test on `main` changes only with an ADR and the user's label. This is that ADR,
for one fixture that `crates/rumi-mesh-score/tests/committed.rs` reads: `fixtures/step/nist/inhouse.baseline.json`.

## Context

The committed tier meshes each part at 0.05 of its bounding box's diagonal, under 90 CPU s in the debug scorer.
- **nist ftc_09** is a 190 × 279 × 3.04 mm plate. Its pocket floors (brep:144, brep:145) are planar at y = 1.76784 mm,
  over its bottom face (brep:0) at y = 0. At the tier's 16.909 mm the surface is too coarse for those walls, so it
  meshes under R6's bar: its worst dihedral is 0.0° (one nearly flat tet, read as 0.9° by `rumi-validate` before
  [#3318]), with rule B (CR [#3299]) and CR [#3300] in.
- The user approved changing the rule so that ftc_09 meshes ("I approve rumi's two CRs", 2026-12-15). From the option
  table in [#3293] they chose (c): a per-part size in the baseline.

Measured in the debug scorer under 90 CPU s, rule B and CR #3300 in:

| size | outcome |
| -- | -- |
| 16.909 mm (the tier) | under-bar, 58,352 tets, 7.9 s |
| 1.77 mm | pass, 273,667 tets, 21.3°, max aspect 11.4, 49.6 s (mini) |
| 1.90 mm | pass, 246,296 tets, 21.7°, max aspect 14.6: 40.0 s alone, 58.4 to 59.0 s with eight copies at once (12-core mini) |
| **1.76784 mm** | pass, 273,910 tets, 21.3°, max aspect 18.7: 41.1 s alone, 59.9 to 60.4 s with eight copies at once (12-core mini); on a 12-core laptop at load average 95 to 96, 94.9 s CPU (pass) and once over budget (killed at 90 s) |

## Decision

1. **The field.** The baseline may carry `"sizes": {"<model>": {"mm": <size>, "rule": "<the rule>"}}`.
   - A model named there is scored at that size, in place of `per_diagonal`.
   - The rule is required, so a size reads as a rule applied, not a number chosen. Any other key, or a model the
     baseline does not list, is refused.
   - `Baseline::options()` carries the sizes. `committed.rs` is unchanged.
2. **ftc_09's size** is 1.76784 mm, 1 × its thinnest wall, read from the B-rep (the pocket floors over the bottom face).
3. **ftc_09's entry** goes from `over-budget` (recorded before rule B) to `pass`, so a later change that makes it fail
   at that size fails `committed.rs`. That is the one test of ftc_09's pass, run once per gate. It was red before
   the size existed: with the entry at `pass` and no size, ftc_09 is meshed at the tier's 16.909 mm and is `under-bar`,
   which ranks after `pass`. A separate ftc_09 test in `tests/sized.rs` was dropped, because it repeated this and doubled
   the gate's exposure to the load below. `tests/sized.rs` tests the field itself.
4. **ftc_11 gets no size** until the user decides. Every other model keeps `per_diagonal`.

## Consequences

- **`tests/stall.rs`** (CR #3299) keeps the tier's size for ftc_09 explicitly. At 1.76784 mm `improve` converges and
  rule B never fires, so only the tier's size tests the rule.
- **The scorer** records each model's size in the board, as before, and the board's options list `sizes`.
- **Gate time:** ftc_09 now runs about 41 s alone in the debug scorer on a mini instead of about 8 s, and about
  60 s with eight copies at once. On a laptop with efficiency cores at load average near 95 its CPU time reaches the
  90 s budget, so there `committed.rs` can report it over budget.
- **A sized model's result** says nothing about the tier's size. The option table's other choices stay in [#3293]:
  (a) a size rule for every part, (b) grading by local feature size.

[#3293]: https://github.com/ELEOptics/rumi/issues/3293
[#3299]: https://github.com/ELEOptics/rumi/issues/3299
[#3300]: https://github.com/ELEOptics/rumi/issues/3300
[#3318]: https://github.com/ELEOptics/rumi/issues/3318
[#3319]: https://github.com/ELEOptics/rumi/issues/3319
