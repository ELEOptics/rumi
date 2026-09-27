# ADR-0006: In-house FEM, Tet4/Tet10 first

Status: proposed
Date: 2026-09-24

Proposed until a walking skeleton tests the premise (the first plan's M1 verdict) and E1-01's solver
research confirms in-house (a solver-sourcing ADR, E1-01).

## Context
The human prefers in-house solvers for API control and direct integration, and wants E1-01 deep research
first. Tet elements come first because the tet mesher is the first volume mesher.

## Decision
`rumi-fem` implements Tet4 and Tet10 with standard Gauss quadrature; `rumi-thermal` and `rumi-structural` build
on it. Hex8/Hex20 follow with `rumi-mesh-axi`. Sparse direct via `faer`; CG fallback.

## Alternatives
- Wrap CalculiX/Code_Aster: GPL, subprocess only; retained as cross-check oracle (E6-06).
- Fork `fenris` (MIT/Apache): evaluated in E1-01; may be used as reference or partial base.

## Consequences
- We own verification: analytic benchmarks and MMS are mandatory (E5-05, E6-05).
- Verified by: roadmap rows E5 and E6 exit criteria.

## Verdict (draft, plan #4 M2; go/no-go at the M2 demo)
The walking skeleton exercised the premise for Tet4 only. `rumi-fem` assembles Tet4 conduction and linear
thermo-elasticity and solves both with `faer`'s sparse Cholesky (no CG fallback was needed);
`rumi-thermal` and `rumi-structural` build on it. O1 (linear T along the bar, reactions) and O2 (free
thermal expansion u = α·ΔT·x on three rollers, exact for Tet4) pass on a Gmsh mesh of the bar, and the
structural run chains back through the thermal run to the mesh run. Not yet tested: Tet10, Gauss
quadrature beyond the constant-strain tet, and anything where Tet4's accuracy limits show.
Still owed before acceptance: E1-01's solver research (in-house vs `fenris` and others), which this
skeleton does not replace. Status stays `proposed` until the human's verdict.
