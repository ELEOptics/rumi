# ADR-0005: In-house clean-room tet and surface meshers; Gmsh only as temporary subprocess fallback

Status: proposed
Date: 2026-09-24

Proposed until a walking skeleton tests the premise (the first plan's M1 verdict).

## Context
The human challenged the assumption that 3D meshing takes years; the revised estimate with AI-assisted
development is months for the algorithmic core (`agent_docs/knowledge/04-meshing.md`). Surface meshing
over a B-rep is the true bottleneck. Gmsh is GPL.

## Decision
Build `rumi-mesh-surf` (parametric-space CDT per face, edge-first for watertightness) and `rumi-mesh-tet`
(Bowyer-Watson + Si 2015 boundary recovery + Shewchuk refinement + sliver pass) clean-room.
`rumi-mesh-gmsh` wraps the Gmsh CLI as a subprocess behind the `Mesher` trait, marked temporary, to unblock
solver work. `rumi-mesh-axi` (2D CDT + revolve → hex) follows once hex elements exist.

## Alternatives
- Port Gmsh: GPL derivative, and hundreds of thousands of lines.
- Only Gmsh forever: license boundary and no ownership of quality.

## Consequences
- The harness (predicates, checkers, adversarial generators, corpus scoreboard, minimizer) must exist
  before the mesher (E2-06, E4-02, E4-11, E4-12).
- Verified by: roadmap row E4 exit criterion.
