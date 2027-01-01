# ADR-0108: The modal solve judges a light part by its own scale

Status: accepted (2026-12-31, by the user, on CR [#3662]; built in the pull request that adds this file; issue [#3607])
Date: 2026-12-31

## Context

`modal` refused many models in which a thin or finely meshed part is beside, or on, a heavy and coarsely meshed one, although it solved each part
alone
in a few iterations. The solve accepts a mode when its residual ‖Kφ − λMφ‖ is at most 1e-6 of the larger of ‖Kφ‖ and μ‖Mφ‖. The shift μ came from the
whole mesh's tr(K)/tr(M), and a heavy, coarse part makes that small. In [#3607]'s example, a 1 × 1 mm bar beside a 600 mm cube, the bar's own value is
230,000 times the mesh's. The bar's rounding alone is then more than 1e-6 of what it is compared with, and no number of iterations helps.

## Decision

Amends ADR-0066 (Eigen-solver, steps 2 to 4, and Rigid-body modes) and ADR-0105 (sentence 4).

1. The rigid-body motions that the supports leave are built from the geometry, made M-orthonormal and reported at exactly 0 Hz. The solve keeps its
   block M-orthogonal to them and looks only for the other modes. If a motion built this way has an eigenvalue above `MODAL_RIGID` · s, it isn't free:
   the solve then looks for all modes, as before this ADR.
2. In the residual's denominator, max(‖Kφ‖, μ‖Mφ‖), μ is `MODAL_SHIFT` · s, where s is the mode's own scale (ADR-0105). The shift of the factored
   matrix stays the mesh's.
3. A mode whose residual is small enough only because of sentence 2 must also satisfy ‖φ − (λ+μ)(K+μM)⁻¹Mφ‖_M · (λ+μ)/λ ≤ r, with the mesh's μ. Here r
   is `mode_residual`, or `MODAL_ROUND_OFF` · s/λ, the mode's own rounding, where that is larger, but at most 10 · `mode_residual` (the new
   `rumi_core::tolerance::MODAL_INVERSE_RESIDUAL`, 1e-5 for the default; its ratio to the residual stays when a caller gives another one).
4. The search works on each mode until its residual with the mesh's μ is small enough, as before this ADR. Modes that pass only because of sentences 2
   and 3 are taken once the largest of those residuals has reached no new lowest value for 10 iterations (the new `rumi_core::tolerance::MODAL_WAIT`),
   or at the limit on the iterations.

Reason: rounding in Kφ goes with the stiffness of the finest part, and is spread over the highest modes, which the inverse makes small. What the
inverse leaves is the share of neighboring modes, which is what makes a mode unfinished. While the residual with the mesh's μ still falls, the modes
still get better.

## What was measured

1,018 models, each solved before and after. Separate parts are compared with each part solved alone, and joined ones with the same model solved with
many more iterations. All at the default residual, mostly linear elements.

| Models | Cases | Solved before | Solved now |
| -- | -- | -- | -- |
| Two or three separate parts, one light and one heavy | 341 | 142 | 330 |
| A loose light bar beside a slow, heavy rod | 20 | 0 | 20 |
| Realistic separate parts: shims, blade, washer, pin, lens blank beside a block | 144 | 99 | 144 |
| Realistic joined parts: blade, spacer or thin plate on or near a block | 150 | 134 | 147 |
| A light bar that hangs by one corner on a slow, heavy rod | 50 | 0 | 50 |
| One part alone | 28 | 28 | 28 |
| 2, 5 or 20 bars of 80 to 200 mm beside a cube, each 0.001 to 0.1% longer than the one before | 243 | 229 | 231 |
| 20 bars of 200 to 800 mm beside a cube, each 0.001 to 1% longer than the one before | 42 | 6 | 38 |
| **All** | **1,018** | **638** | **988** |

- Nothing that was solved before is refused, and nothing is less accurate. The largest rise of a shape's error is 0.0002%.
- Frequencies of a part with free motions change by up to 1.2e-8 of themselves. Of the 539 models without free motions, two change, by up to 2.3e-9.
- In the models solved only now, the largest error is 0.0014% in frequency and 1.6% in shape. Two shapes are off by more than 0.1%, both of 20 bars
  whose lengths differ by 0.001%. A residual of 1e-6 promises no better than 2.5% there.
- 30 refusals stay: 7 bars 400 or 800 times as long as thick (a residual of 1e-5 solves those), 16 models of 20 bars nearly alike, one blade whose
  frequency is too low to tell from rounding (3 cases), and four models whose matrix cannot be factored.

Why the parts of sentences 3 and 4 are as they are:

| Rule | Solved | Of the 638 solved before, less accurate |
| -- | -- | -- |
| 10 times the residual for every mode in sentence 3, and no sentence 4 | 991 | 38, the worst shape 1.0% off instead of 0.2% |
| Sentence 3, but no wait in sentence 4 | 988 | 16, by up to 1.9 times |
| Sentences 3 and 4, with a wait of 5 iterations | 988 | 1, by 1.1 times |
| **Sentences 3 and 4, with a wait of 10 iterations** | **988** | **0** |
| Sentence 4, and 10 times the residual for every mode in sentence 3 | 993 | 5, the worst shape 1.0% off instead of 0.2% |
| Sentence 4, and no more than the residual in sentence 3 | 966 | 0 |

## Considered

- **Sentence 2 alone.** It gave 13 of the 50 hanging bars false or wrong modes, and one shape of 20 bars was off by 46%.
- **A larger shift.** With one 100, 10,000 or about 200,000 times larger, all the refused cases tried stay refused.
- **Scaling the unknowns.** By the mass, it refuses 40 models that were solved, and changes the last digits of every result. By the stiffness, it
cures
  nothing.
- **Solving each part on its own.** It does nothing for parts that are joined, such as a blade on its block.

## Consequences

- No request, run id or function signature changes.
- The error of a solve whose residual failed also advises a larger `mode_residual`.
- ADR-0066 has a line under Eigen-solver that points here, and ADR-0105 one under Decision.

[#3607]: https://github.com/ELEOptics/rumi/issues/3607
[#3662]: https://github.com/ELEOptics/rumi/issues/3662
