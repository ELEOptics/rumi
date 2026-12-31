# ADR-0107: The caller may choose how accurate the modes are

Status: accepted (2026-12-31, by the user, on CR [#3636]; built in the pull request that adds this file)
Date: 2026-12-31

## Decision

Amends ADR-0066 (Eigen-solver, step 4). The two limits of step 4, `MODAL_RESIDUAL` (1e-6) and `MODAL_EIGENVALUE` (1e-9), stay the defaults. A caller
may give another residual r above 0 and below 1. The limit on the eigenvalue's change is then r / 1000, the ratio of the two defaults.
`MODAL_ROUND_OFF` (ADR-0105) and the limit on the iterations are unchanged. Reason: the user's rule of 2026-12-26 that any parameter can be set, with a
documented default, and the measurements in this ADR.

The setting is `mode_residual` of `modal` (spec E8-01).

## What was measured

12 cases (8 parts, NIST and two of our own, some at several mesh sizes; quadratic elements), each free and held by one face, each with 10 and with
40 modes. The times are totals over the 12 cases. The changes are the largest of all cases, compared with 1e-6.

| Residual | Time, held parts | Time, free parts | Frequency | Mode shape | Effective mass, of the total | Shake displacement |
| -- | -- | -- | -- | -- | -- | -- |
| 1e-6 (default) | 1,030 s | 309 s | | | | |
| 1e-4 | 540 s | 266 s | 0.00002% | 0.008% | 0.03% | 0.35% |
| 1e-3 | 422 s | 228 s | 0.001% | 0.1% | 0.2% | 1.7% |
| 1e-2 | 390 s | 200 s | 0.05% | 1.2% | 3.4% | 22% |

The shapes are compared at the nodes of the part's faces, for modes at least 1% in frequency from their neighbors: closer ones may mix. The shake is a
flat spectrum over all modes, on the held parts.

- Almost all of the gain, and all of the larger changes, are on one part, NIST ftc_09. Many of its modes lie close together, and it needs up to 257
  iterations at 1e-6. The seven other parts need at most 23. Held, they gain about 14% at 1e-3, and their shake changes by at most 3e-5.
- 1e-6 is a good default. On seven of the cases its shake is within 0.008% of the one at 1e-7.
- Tighter values begin to fail: at 1e-7 one of 28 solves runs out of its 300 iterations, at 3e-8 three of 28. The one is ftc_09, which was slow
  already. The two others stay just under 1e-7, where rounding is the likely cause.

## Considered

- **A second setting for the eigenvalue's limit.** It only guards the first against a slow iteration. An eigenvalue's error goes with the square of the
  residual, so with its limit left at 1e-9 a solve would go on until the residual is near 3e-5, and a looser setting would do nothing more. That is an
  estimate; only solves with the ratio kept were measured.
- **A looser default.** The shake of ftc_09 would move by 0.35% at 1e-4, and results and run ids would no longer be comparable with older ones.

## Consequences

- A request without the setting gives the same modes, bit for bit, and the same run id as before.
- The error of a solve that does not converge names `mode_residual` and its value.
- ADR-0066 has a line under Eigen-solver that points here.

[#3636]: https://github.com/ELEOptics/rumi/issues/3636
