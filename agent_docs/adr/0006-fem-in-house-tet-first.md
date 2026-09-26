# 0006 — In-house FEM, Tet4/Tet10 first

- Status: accepted (pending E1-01 confirmation as ADR 0013)
- Date: 2026-09-24

## Context
Human prefers in-house solvers for API control and direct integration; wants E1-01 deep research first. Tet elements chosen first because the tet mesher is the first volume mesher.

## Decision
`sk-fem` implements Tet4 and Tet10 with standard Gauss quadrature; `sk-thermal` and `sk-structural` build on it. Hex8/Hex20 follow with `sk-mesh-axi`. Sparse direct via `faer`; CG fallback.

## Alternatives
- Wrap CalculiX/Code_Aster — GPL, subprocess only; retained as cross-check oracle (E6-06).
- Fork `fenris` (MIT/Apache) — evaluated in E1-01; may be used as reference or partial base.

## Consequences
We own verification: analytic benchmarks and MMS are mandatory (E5-05, E6-05).

## Verification
G5, G6.
