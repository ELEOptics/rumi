# ADR-0104: More than 100 modes, when the caller asks for them

Status: accepted (2026-12-30, the user's choice, on CR [#3550]; built in #3566)
Date: 2026-12-27

## Context

ADR-0066 finds the lowest modes of a body by subspace iteration on a block of the wanted modes and eight more, the guard. It refuses more than
100 modes (`MODAL_MAX_MODES`). That limit becomes a setting, `max_modes`, because the user's rule is that a caller can set any such number.
Raising it alone did not work: 130 to 300 modes failed after 300 iterations on each of eleven models of 246 to 2,094 free displacement
components. There are two causes.

1. **The small eigenproblem of each iteration loses accuracy.** It has a row for each vector of the block. Over 128 rows, faer 0.24.4 solves it
   by divide and conquer, which is accurate against the matrix's norm only. The lowest modes lie many decades below that norm, and come out wrong.
   On a test matrix over seven decades, the lowest pair's residual, relative to itself, is 3e-10 at 128 rows, 1e-5 at 129 and 0.8 at 300.
2. **Eight guard vectors are too few.** Mode `i` converges at the rate `λ_i / λ_(q+1)` for a block of `q`. With eight more vectors than modes, that
   ratio nears 1 as the count grows.

Two small cases show them apart:

- A free bar of 570 components: 120 modes (128 rows) take 129 iterations. 150 modes (158 rows) never converge, with a residual near 1. With the first
  cause removed they take 179 iterations, and 200 modes take 279, close to the limit of 300.
- A cube of 343 components whose eigenvalues span less than two decades, so that the first cause does no harm: 150 modes take 260 iterations,
  and 200 fail because of the second cause alone.

## Decision

- **The small eigenproblem is solved by QR iteration at every size** (`recursion_threshold` in faer's parameters). The lowest pair of the test
  matrix of 300 rows then has a residual of 5e-9.
- **Over 100 modes the block has twice as many vectors as modes.** This is the rule of K.-J. Bathe, "The subspace iteration method – Revisited",
  Computers and Structures 2013, doi 10.1016/j.compstruc.2012.06.002, eq. 19: `q = max(p + 8, 2p)` for `p` modes. The paper finds the least
  arithmetic near `2p`, and gives it in place of the older `min(p + 8, 2p)`, which comes from a time when fewer than 20 modes were asked for.
  ADR-0066's eight is from that older rule. The reason is in the rate above: with `q` in proportion to `p` it hardly depends on the count.

**Up to 100 modes nothing changes**, also when the caller gives a larger `max_modes`. The block keeps its eight guard vectors, so the small problem has
at most 108 rows, for which faer already used QR iteration. Nothing else in rumi calls this solver: the principal stresses and the check of hexahedra
use another function of faer's, for eigenvalues alone. Solves of 10 and of 100 modes gave the same run ids and the same files, byte for byte,
on six models: a bar held at one end, the same bar free, the bar with Tet10 elements, a free boss, a free sphere and a slab of two materials.

## What was measured

Iterations of a free bar (Tet4, 570 components):

| Modes | 8 guard vectors | a quarter of the modes | half | as many as the modes |
| -- | -- | -- | -- | -- |
| 120 | 129 | 50 | 30 | 19 |
| 150 | 179 | 54 | 32 | 19 |
| 200 | 279 | 59 | 29 | 15 |

Time and memory of a held bar (Tet4), on one machine. "8" is with the first cause removed:

| Free components | Modes | 8 guard vectors | a quarter | half | as many as the modes |
| -- | -- | -- | -- | -- | -- |
| about 5,000 | 100 | 28 s, 0.13 GB | | | |
| about 5,000 | 200 | 126 s, 0.20 GB | 49 s, 0.24 GB | 35 s, 0.26 GB | 35 s, 0.30 GB |
| about 5,000 | 500 | fails after 825 s | 271 s, 0.50 GB | 209 s, 0.56 GB | 220 s, 0.69 GB |
| about 20,000 | 100 | 113 s, 0.38 GB | | | |
| about 20,000 | 200 | | 211 s, 0.69 GB | 160 s, 0.69 GB | 157 s, 0.95 GB |
| about 20,000 | 500 | | 1,235 s, 1.49 GB | | 912 s, 2.02 GB |

Half as many guard vectors take about the same time, on 5,000 components from 400 modes on somewhat less, and less memory. The published rule was chosen because
it needs no number of our own and leaves the most room under the limit of 300 iterations.

**The high modes are right, not only converged.** The eigenvalues of a cube of trilinear elements are known in closed form, and most of them come
three or six times. A test finds the lowest 100 and 200 of a cube with 512 free components and holds each to a relative 1e-9 of the closed form.
A copy that is missed would shift all the later ones. By hand, 500 modes of a cube with 1,728 components agree to 1e-12.

## Alternatives

- **No setting for modes.** Then 100 stays a fixed limit, which the user's rule is against.
- **Lanczos iteration**, which ADR-0066 names for more than 100 modes. It should be faster for several hundred, but it is a new solver with new ways to
  fail (lost orthogonality, missed copies of a repeated mode). The setting doesn't need it; it stays open.
- **The larger guard for every count.** Faster below 100 too, but it changes every modal result in its last digits.

## Consequences

- Time and memory still grow quickly with the count. The agent guide gives measured figures.
- 101 modes take a block of 202 vectors where 100 take 108: more memory, and less time.
- A new version of faer can change which sizes it divides; the parameter keeps QR iteration whatever it is. A test holds 100, 129 and 300 rows to the
  residual that the solve asks of a mode.

[#3550]: https://github.com/ELEOptics/rumi/issues/3550
