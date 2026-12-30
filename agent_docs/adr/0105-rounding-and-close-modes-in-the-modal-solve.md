# ADR-0105: The modal solve allows for rounding, searches a wider space once it is slow, and never reads a held part as free

Status: proposed (built in the pull request that adds this file; issues [#3528] and [#3606])
Date: 2026-12-30

Amends ADR-0066 (Eigen-solver, steps 3 and 4, and Rigid-body modes). Builds on ADR-0104 (more than 100 modes).

## Context

`modal` refuses some ordinary parts with "modes did not converge in 300 iterations", for two separate reasons, and reports some others wrongly, for
a third.

1. **Rounding.** The solve stops when each wanted mode's residual is at most 1e-6 and its eigenvalue λ moved by at most 1e-9 of itself in the last
   iteration. In a mesh of one material and one element size, a computed λ carries an error of about ε · tr(K)/tr(M), with
   ε = 2.2e-16, whatever λ is. For a λ under 2.2e-7 of tr(K)/tr(M) that is more
   than 1e-9 of λ, so the second condition is met only by luck. Slender parts and fine meshes have such modes. A cantilever of 10 × 10 × 1300 mm is
   refused with a residual a hundred times better than asked.
2. **Modes that lie close together.** The block carries eight vectors more than the modes wanted, and a mode converges quickly only if λ rises
   clearly within those eight. A plate of 20 × 20 × 1 mm held over its lower face has its first twelve modes within 3% of each other in frequency, and
   is refused.

3. **A real mode read as free motion.** A mode is reported at 0 Hz, as a rigid-body mode, when λ is at most `MODAL_RIGID` (1.8e-12) of tr(K)/tr(M),
   whatever holds the part. A held rod 10 mm thick and 4 m long vibrates at 0.445 Hz and is reported at 0 Hz, with no warning. The solver had found the
   right value. Curing the first two causes alone would let more such runs through: the same rod with four modes is refused today.

The old message advised "ask for fewer modes or refine the mesh". One mode is the fewest there is, and a finer mesh makes the first and the third cause worse.

## Decision

The user accepts these four sentences:

1. **An eigenvalue has settled when it moved, in the last iteration, by at most the larger of 1e-9 of itself (`MODAL_EIGENVALUE`) and
   ε · s (the new `rumi_core::tolerance::MODAL_ROUND_OFF`).** Here s is the mode's scale: tr(K)/tr(M) with every component weighted by its square in
   the mode, and never less than the whole mesh's tr(K)/tr(M). A light, finely meshed part beside a heavy, coarse one rounds by its own scale, which
   the whole mesh's can be far below. The condition on the residual stays as it is.
2. **After 20 iterations, each further one searches the last block, the newly solved vectors and the direction in which the last step moved, and
   solves only for the modes that are not found yet.** This is the search space of A. V. Knyazev, "Toward the Optimal Preconditioned Eigensolver", SIAM J. Sci. Comput. 23, 2001,
   with the factored `K + μ M` as the preconditioner. It takes no more solves with the factor. A vector that adds nothing
   to the search is dropped. An iteration that did not lower the largest residual this way is followed by one that searches one block, as before.
3. **The error of a solve that did not converge names the condition that failed, and advises fewer modes only when more than one was asked for and
   the residual is what failed.**
4. **At most as many modes are reported at 0 Hz as the supports leave rigid-body motions; every other mode gets the frequency that was found, and one
   whose λ is at most 64 ε · s (the new `MODAL_LEAST`) is refused as too low to tell from rounding.** Tets that share a face move together as
   one body. The motions left are six for each body less the rank of what the held components and the nodes shared between bodies take away
   (to 1.9e-6 of the body's size, the new `MODAL_MOTION_RANK`), so a loose part, a hinge along an edge and a ball joint at a corner count as what they are.

A solve that ends within 20 iterations and whose eigenvalues lie above the rounding gives the same modes as before, bit for bit.

## What was measured

BASE is the base of this change, commit `2a331eb6`. All meshes and numbers are from tests or from runs of `rumi`.

**Refused before, solved now**

| Part | Modes | Before | Now | Reference |
| -- | -- | -- | -- | -- |
| Cantilever 10 × 10 × 1300 mm | 2 | refused after 300 iterations | 4.872 Hz | beam theory 4.867 Hz |
| Cantilever 10 × 10 × 2000 mm | 2 | refused after 300 | 2.058 Hz in 8 iterations | beam theory 2.056 Hz |
| Plate 20 × 20 × 1 mm, lower face held | 1 | refused after 300 | 774.6 kHz in 40 iterations | a wide layer 789.4 kHz |
| `nist_ftc_09_asme1_rd` at 11 mm, linear | 1 | refused after 300 | 291.8 kHz in 58 iterations | none |

**0 Hz before**: a bar of 10 × 10 mm, held at one end, in cells of 10 mm.

| Length | Before | Now | Beam theory |
| -- | -- | -- | -- |
| 4 m, 2 modes | 0 Hz | 0.5143 Hz | 0.5141 Hz |
| 4 m, 4 modes | refused after 300 iterations | 0.5143 and 3.2229 Hz | 0.5141 and 3.2217 Hz |
| 10 m, 2 modes | 0 Hz | 0.0823 Hz | 0.0823 Hz |
| 13 m, 2 modes | not run | refused as too low | 0.0487 Hz |

**What works today** — @@COMPARE@@

@@TIMES@@

## Alternatives

- **The allowance for rounding alone.** Cures the slender parts, not the plate.
- **The allowance by the whole mesh's scale.** Built first. A 1 mm aluminum bar beside a clamped cube of 600 mm was then refused where the base
  sometimes found it, because the cube brings the scale down. By the mode's own scale, all of 54 such pairs converge, in at most 23 iterations.
- **The rank limit of the mount calculation, 1e-9, for the motions left.** Built first. Nodes on a hinge line that are off it by 3e-9 to 1e-6 of the
  part, as rounded coordinates are, then count as a support whose stiffness rounding hides, and the solve is refused.
- **More vectors in the block from the start.** The cost of every solve grows with it, and no fixed number is enough: how many modes lie close
  together depends on the part.
- **The wider search from iteration 10, or from 40.** From 10 it saves iterations but showed no steady gain in time, and changes the last digits of
  more solves that work today. From 40 it takes longer where it is needed.
- **Random vectors in place of the ones that add nothing.** Tried first. They bring in the highest modes of the mesh, whose rounding then disturbs
  the lowest: the 2 m cantilever took 39 iterations for 100 modes in place of 22.
- **The wider search in every iteration after the 20th.** Built first. On matrices without a zero entry whose lowest modes are close together and
  eight decades under the top, it stalls at a residual of about 7e-6, where one block converges: it divides by the little that the new vectors add,
  and so brings in rounding. With the plain iteration in between, all of 112 such cases converge, in at most 46 iterations; one block alone fails 48.
- **A lower `MODAL_RIGID`.** Only moves the length at which a held part reads as free, towards the rounding of a free one.
- **Lanczos.** ADR-0066 names it for more than a hundred modes. It is a new solver to verify, and these cases don't need one.

## Consequences

- The allowance for rounding costs accuracy only for very low modes: an error of ε · s in λ is 1e-9 of it at 2.2e-7 of that scale, 1.2e-4
  at the old limit for rigid-body modes, and 1.6% at the new lowest one, which is half of that in the frequency.
- The count of free motions takes 0.3 s for 511,000 tets. It grows with the cube of the number of bodies that meet only at edges or corners: 4 s for
  400 in a chain.
- Between iteration 20 and the end, the solve holds up to eleven blocks of vectors over the free components, not six. The blocks are now freed
  as soon as they are used, so the measured peak is not higher.
- ADR-0104 says that up to 100 modes nothing changes. That now holds only for solves that end within 20 iterations.
- A held part that was reported at 0 Hz now gets a frequency, or a refusal when that is too low. `rigid_modes` is 0 for it, and base shake runs.
- When this is accepted, ADR-0066 gets a line under Eigen-solver and under Rigid-body modes that points here.

[#3528]: https://github.com/ELEOptics/rumi/issues/3528
[#3606]: https://github.com/ELEOptics/rumi/issues/3606
