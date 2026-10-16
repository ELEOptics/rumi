# Research backlog for E1-01 (deep research) and follow-ups

Answer for each candidate: license (verify), API surface and ergonomics for agents, Rust
binding feasibility, element library, mesh formats, parallelism, maintenance activity
(last commit, open issues, bus factor), correctness evidence (verification suite), and
integration cost with `phos-core`.

## FEM frameworks
MFEM (BSD-3), deal.II (LGPL), FEniCSx (LGPL), CalculiX (GPL), Code_Aster (GPL), Elmer,
fenris (Rust), any other Rust FEM crates on crates.io (search "finite element", "fem").
Also: Rust sparse solver landscape — faer sparse LU/Cholesky, sprs, russell, suitesparse
bindings (license), and iterative solvers with preconditioners.

## Meshing
Gmsh (GPL, subprocess), Netgen, TetGen (AGPL, do not read), MMG, HXT papers; Rust crates:
spade (2D CDT), delaunator, tritet, any tet crates; Triangle (Shewchuk; license is
non-commercial — do not use).

## CAD / STEP
~~ruststep coverage of AP242 entities~~ (answered: ADR-0028, no AP214 or AP242 schema); foxtrot's STEP handling; truck-stepio; OCCT via
pythonocc: STEP import fidelity, ShapeFix healing, BRepMesh parameters (linear/angular
deflection), exporting tessellation with face ids.

## Optics coupling references (phos-core's side, ADR-0014, ADR-0017)
Which Zernike normalizations `phos-core` uses; SigFit conventions (Doyle et al.) for RBM and
figure fitting; interpolation from FEA nodes to optical grid (RBF vs barycentric).

## Corpus
ABC dataset access and terms; selection criteria (size, solid count, has cylinders/torus,
avoids assemblies >50 faces for v1); checksum manifest.

## Output
`agent_docs/knowledge/10-solver-options.md` (new file) with comparison tables and a recommendation, and
a solver-sourcing ADR confirming or changing ADR-0006.
