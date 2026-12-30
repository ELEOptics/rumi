# rumi-predicates

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

Exact geometric predicates (ADR-0007). Every topological decision (orientation, in-circle, in-sphere,
intersection side) goes through this crate; no raw `f64` comparisons elsewhere. Wraps `robust`
(adaptive-precision Shewchuk predicates, MIT OR Apache-2.0).

## Key types
- `Orientation`: the exact sign, `Positive`, `Negative` or `Zero`.
- `orient3d(a, b, c, d)`: sign of the tet's signed volume `(b - a) × (c - a) · (d - a)`. `Positive` is a
  positively oriented Tet4 in VTK and Gmsh node order. Note: this is the negation of `robust::orient3d`.

- `insphere(a, b, c, d, e)`: `Positive` when `e` is strictly inside the circumsphere of the positively
  oriented tet `abcd` (`orient3d` not `Negative`; debug-asserted), `Negative` outside, `Zero` cospherical.
- `insphere_sos(points, ids)`: the plain `insphere` sign when it is non-zero, otherwise the sign of the
  lifting-map perturbation (Simulation of Simplicity) ordered by `ids`. `Zero` only for a flat `abcd`.

incircle comes later (E4-13).

## Test
`cargo test -p rumi-predicates`. The property suite `tests/insphere_props.rs` checks `insphere` and
`insphere_sos` against an exact `BigRational` reference (`insphere_sos_matches_exact_or_perturbation`,
`insphere_sos_matches_exact_sos`, `insphere_matches_exact`).
