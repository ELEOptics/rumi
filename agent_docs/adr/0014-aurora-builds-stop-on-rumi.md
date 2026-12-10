# ADR-0014: aurora depends on rumi; rumi knows no optics

Status: superseded in part by ADR-0060 (Phos runs the STOP pipeline; Phos and phos-core both call rumi directly)
Date: 2026-09-26

Supersedes ADR-0008 in part: the optics and STOP MCP servers live in aurora. Resolves roadmap OQ-9.

## Context
Both repos need NURBS, B-rep and STEP import, and only aurora needs optics. The original plan had
rumi drive aurora through an `OpticalSystem` trait (`rumi-optics-api`, `rumi-optics-aurora`, `rumi-stop`).
With aurora as a dependency of rumi, aurora could not use rumi's geometry without the two repos
depending on each other. The human decided that STOP analyses are written in aurora, calling the tooling
rumi exposes.

## Decision
The dependency runs one way: aurora → rumi, never the reverse. No rumi crate depends on any ELEO
crate. rumi owns geometry (`rumi-nurbs`, moved here from `aurora_tools`; `rumi-brep`; `rumi-step`), meshing,
FEM, thermal and structural solvers, provenance, and their MCP servers and CLI. Its output ends at fields
on tagged faces and elements: temperatures and displacements, with frames and provenance. aurora owns
everything optical: rigid-body and Zernike/grid fits of optical surfaces, dn/dT, applying perturbations,
evaluation, the STOP pipeline, and its optics and STOP MCP servers.

## Alternatives
- rumi drives aurora through an `OpticalSystem` trait: the original plan; it forces the two repos to
  depend on each other once aurora wants STEP or B-rep.
- rumi also owns the surface fits (RBM, Zernike): pure math, but Zernike conventions (normalization,
  Noll vs Fringe, clear aperture) belong to aurora's surface types. One owner avoids two conventions.
- One repo: see roadmap OQ-9. Merging later by git subtree stays cheap, because rumi depends on
  nothing of aurora's.

## Consequences
- `rumi-optics-api`, `rumi-optics-null`, `rumi-optics-aurora`, `rumi-stop`, `rumi-mcp-optics` and `rumi-mcp-stop` leave
  rumi's target architecture. Backlog items E7-01, E7-02, E7-04 to E7-08 and E8-04 move to aurora.
- rumi builds, tests and demos with no aurora: its walking skeleton ends at fields on tagged faces.
- rumi's public API is aurora's input. Changes to it are core, and a breaking change needs an aurora
  follow-up.
- rumi can be open-sourced later without untangling anything (ADR-0013 still decides that).
