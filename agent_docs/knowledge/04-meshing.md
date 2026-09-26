# Meshing: what we learned

Last updated: 2026-09-24

## Why 3D is harder than 2D
1. Delaunay stops guaranteeing quality. 2D Delaunay maximizes the minimum angle and Ruppert
   refinement gives a provable bound. 3D Delaunay says nothing about dihedral angles;
   slivers are Delaunay-legal. Sliver removal is heuristic.
2. Boundary recovery can fail. Every polygon triangulates without extra points; not every
   polyhedron tetrahedralizes without Steiner points (Schönhardt). Minimum Steiner count is
   NP-hard. Most mesher bugs live here.
3. Numbers get worse: O(n²) worst-case tets; cospherical degeneracies are common in CAD
   (cylinders); exact predicates required; all-hex meshing of general volumes is unsolved.

## Revised effort estimates (after human challenge)
The algorithmic core is fully published. With AI-assisted development and a harness built
first:
- 3D tet mesher on clean triangulated input with refinement and sliver control: 1–3 months.
- Boundary recovery on arbitrary PLCs: +1–2 months plus a long tail.
- Surface mesher over a B-rep: depends on the kernel; this is the true bottleneck.
- Robustness on dirty CAD: unbounded; we control inputs.
Performance is a non-issue: 1M tets/minute suffices. HXT-class speed not needed.
Test corpus is no longer a decade of bug reports: ABC dataset (~1M STEP models from Onshape)
gives real CAD at scale on day one.

## Staged approach (roadmap row E4, `agent_docs/roadmaps/stopkit.md`)
Harness first (predicates, checkers, generators, scoreboard, minimizer) → Bowyer-Watson core
→ boundary recovery → refinement → slivers → Tet10 → axisymmetric hex mesher later.
Surface mesher: per-face parametric-space CDT with curvature sizing; sample trim boundaries
to chord tolerance; **mesh shared edges first** and reuse the samples on both faces so the
result is watertight by construction.

## Domain note
Lens assemblies are mostly bodies of revolution. An axisymmetric 2D CDT + revolve mesher
gives hexes with none of the 3D problems and better thermoelastic accuracy. It waits for
Hex8/Hex20 elements (ADR 0006).
