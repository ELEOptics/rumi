# ADR-0089: a CalculiX pretension section's normal is its faces' own, within 1e-4 rad

Status: accepted (2026-12-23, by the user, relayed by the director, on CR [#3413]: "Approve, 1e-4 rad"; the
`tests-changed-approved` label for the assertion below goes on the PR on that answer)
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

The stress error is `1/cos - 1` of the tilt. The sideways error is its tangent: the cut's sides move across each other.

## Decision

1. **`write_model` refuses a section whose normal is tilted by more than `PRETENSION_TILT` (1e-4 rad) from the outward normal
   of any listed face**, naming the face and the angle. So a section's faces lie in parallel planes, within the same angle.
2. **One existing test changes** (ADR-0011), `inp::tests::pretension_section_card_on_hex_faces` in `crates/rumi-ccx/src/inp.rs`:
   - before: its second section is faces 1 and 6 of one hex, at right angles, with the normal (-0.6, 0, -0.8), which no flat cut
     has;
   - after: it is face 6 of two stacked hexes, one plane, with the normal (-1, 0, 0), and the expected card follows.
   - The first section, the reference nodes and the card's form are as before.

## Alternatives

- **1e-5 rad:** keeps the sideways error at `XCHECK_U_REL` (1e-5) too. A normal computed in `f64` meets either.
- **Compute the normal from the faces and drop the field:** a public API change, not asked for.

## Consequences

- At the limit the stress is 5e-9 high and the sides are 1e-4 of the opening off sideways, ten times `XCHECK_U_REL`. Where the
  parts are held sideways, that slip is strain, so their stress can be off by about 1e-4 (reasoned, not measured).
- A hex face warped by more than 1e-4 rad from the cut's plane is refused, since its normal is the cross product of its
  diagonals.

[#3413]: https://github.com/ELEOptics/rumi/issues/3413
