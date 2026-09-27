# ADR-0006: In-house FEM, Tet4/Tet10 first

Status: accepted
Date: 2026-09-26 (proposed 2026-09-24)

Accepted on the walking skeleton's verdict (plan #4, M2 demo). E1-01's solver research is still owed; a
solver-sourcing ADR that finds against in-house supersedes this one.

## Context
The human prefers in-house solvers for API control and direct integration, and wants E1-01 deep research
first. Tet elements come first because the tet mesher is the first volume mesher.

## Decision
`rumi-fem` implements Tet4 and Tet10 with standard Gauss quadrature; `rumi-thermal` and `rumi-structural` build
on it. Hex8/Hex20 follow with `rumi-mesh-axi`. Sparse direct via `faer` (sparse Cholesky, `faer` 0.24); CG
fallback. As built (plan #4): Tet4 conduction and linear thermo-elasticity; Tet10 not yet.

## Alternatives
- Wrap CalculiX/Code_Aster: GPL, subprocess only; retained as cross-check oracle (E6-06).
- Fork `fenris` (MIT/Apache): evaluated in E1-01; may be used as reference or partial base.

## Consequences
- We own verification: analytic benchmarks and MMS are mandatory (E5-05, E6-05).
- Verified by: roadmap rows E5 and E6 exit criteria.

## Verdict
Go (human, 2026-09-26, plan #4 M2 demo). The walking skeleton exercised the premise for Tet4:
`rumi-fem` assembles Tet4 conduction and linear thermo-elasticity and solves both with `faer`'s sparse
Cholesky; the CG fallback was not needed. `rumi-thermal` and `rumi-structural` build on it. O1 (linear T
along the bar, reactions k·A·ΔT/L) and O2 (free thermal expansion u = α·ΔT·x on three rollers, exact for
Tet4, within 1e-8 mm) pass on a Gmsh mesh of the bar, and the structural run chains back through the
thermal run to the mesh run. Not tested: Tet10, Gauss quadrature beyond the constant-strain tet, and
Tet4's accuracy limits (E5-05, E6-05). Decision changed: records the `faer` version and what was built.
Still owed: E1-01's solver research (in-house vs `fenris` and others), which the skeleton does not replace.
