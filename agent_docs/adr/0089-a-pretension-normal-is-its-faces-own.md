# ADR-0089: a CalculiX pretension section's normal is its faces' own, within 1e-5 rad

Status: accepted (2026-12-23, by the user, relayed by the director, on CR [#3413]: "Approve, 1e-4 rad", then,
with the sideways error below in front of them, "Tighten to 1e-5 rad"; the `tests-changed-approved` label for the assertion
below goes on the PR on the first answer)
Date: 2026-12-23

## Context

`rumi-ccx` writes `*PRE-TENSION SECTION` from a cut's element faces and a normal that the caller gives. It refused only a
normal that points into the faces' cells. CalculiX 2.23 runs a tilted normal with exit 0 and no warning, and answers wrong
(#3388).

Measured with the pinned binary on a 10 x 10 x 20 mm bar of 5 mm `C3D8`, cut at mid-length, 1000 N, the ends free to move
sideways:

| Tilt, rad | Stress error | Largest sideways error, as a share of the opening |
| -- | -- | -- |
| 0.6435, the normal (0.6, 0, 0.8) | 25% (12.5 MPa for 10) | 98% |
| 0.1 | 5.0e-3 | 1.0e-1 |
| 0.01 | 5.0e-5 | 1.0e-2 |
| 0.001 | 6e-7 | 1.0e-3 |
| 0.0001 | below the print's seven digits (5.0e-9 by the closed form) | 1.0e-4 |
| 0.00001 | below the print's seven digits (5.0e-11 by the closed form) | 1.0e-5 |

The stress error is `1/cos - 1` of the tilt. The sideways error is its tangent: the cut's sides move across each other.

## Decision

1. **`write_model` refuses a section whose normal is tilted by more than `PRETENSION_TILT` (1e-5 rad) from the outward normal
   of any listed face**, naming the face and the angle. So a section's faces lie in parallel planes, within the same angle.
   - **Why 1e-5:** the slide is then at most 1e-5 of the opening, the figure `XCHECK_U_REL` holds two solvers' displacements to.
     The stress alone would allow far more.
   - **By `XCHECK_U_REL`'s own measure**, the relative L2 over all nodes, the bar above is 2.0e-5 off at the limit, twice the
     constant: the opening is larger than the displacements around it. How much larger depends on the model.
   - **A correct normal meets it.** On 0.1 mm faces turned to no axis and 10 m from the origin, a normal computed in `f64` was at
     most 9.6e-12 rad off (`inp::tests::a_normal_computed_on_a_small_turned_cut_far_from_the_origin_is_accepted`).
2. **One existing test changes** (ADR-0011), `inp::tests::pretension_section_card_on_hex_faces` in `crates/rumi-ccx/src/inp.rs`:
   - before: its second section is faces 1 and 6 of one hex, at right angles, with the normal (-0.6, 0, -0.8), which no flat cut
     has;
   - after: it is face 6 of two stacked hexes, one plane, with the normal (-1, 0, 0), and the expected card follows.
   - The first section, the reference nodes and the card's form are as before.

## Alternatives

- **1e-4 rad**, the user's first answer: it was given on the stress error alone (5e-9), before the slide (1e-4 of the opening) was
  measured.
- **Compute the normal from the faces and drop the field:** a public API change, not asked for.

## Consequences

- Where the parts are held sideways, the slide is strain, so at the limit their stress can be off by about 1e-5 (reasoned, not
  measured).
- A normal or a mesh rounded to a few digits can be refused.
- A hex face warped by more than 1e-5 rad from the cut's plane is refused, since its normal is the cross product of its
  diagonals.

[#3413]: https://github.com/ELEOptics/rumi/issues/3413
