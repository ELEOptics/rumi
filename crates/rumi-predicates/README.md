# rumi-predicates

Exact geometric predicates (ADR-0007). Every topological decision (orientation, in-circle, in-sphere,
intersection side) goes through this crate; no raw `f64` comparisons elsewhere. Wraps `robust`
(adaptive-precision Shewchuk predicates, MIT OR Apache-2.0).

## Key types
- `Orientation`: the exact sign, `Positive`, `Negative` or `Zero`.
- `orient3d(a, b, c, d)`: sign of the tet's signed volume `(b - a) × (c - a) · (d - a)`. `Positive` is a
  positively oriented Tet4 in VTK and Gmsh node order. Note: this is the negation of `robust::orient3d`.

incircle, insphere and the `rug` property tests come with E2-06.

## Test
`cargo test -p rumi-predicates`
