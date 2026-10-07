# ADR-0019: Mount idealizations, by elimination of global components

Status: accepted
Date: 2026-10-06

Plan: [#186], milestone M2, outcomes O4 and O5. Accepted with the plan's approval: its premise, global
elimination, is the code rollers already run. Builds on ADR-0006 (in-house Tet4 FEM) and ADR-0009 (typed
boundaries).

## Context

A lens assembly is held by mounts: a seat face bonded or clamped, a retaining face pushed a known distance, a
kinematic 3-2-1 support that removes rigid-body motion and adds no stress. Today `rumi_structural::run_static`
supports only rollers (one global component zero on the faces in an axis-aligned plane), which
`rumi_fem::solve_elastic` applies by eliminating the fixed components (its `fixed` map) before a sparse
Cholesky solve. Plan [#186] needs mounts selected by face name and by point, with a prescribed value, so the
form a mount takes in the solver must be fixed before `run_static_with` is built.

## Decision

A mount is one of two kinds:

- `Face`: a boundary face tag (`names.json`'s name, or `gmsh:<id>`) and any of x, y, z given a value (mm).
  Every node of the tag gets those components.
- `Point`: a point (mm) and any of x, y, z given a value. The point must lie on a mesh node within
  `rumi_core::tolerance::COINCIDENT`; otherwise the run fails naming the point (no snap to the nearest node).

Both resolve to global displacement components at nodes and are eliminated, exactly as rollers are, through
`solve_elastic`'s `fixed`, so `rumi-fem` gains no mount code and K stays symmetric positive definite. A
component given two different values at one node (an edge shared by two mounts) fails naming both mounts;
equal values are fine. An unknown face tag fails listing the known ones.

The usual idealizations are compositions, not further kinds:

- Fixed (clamped, bonded to ground): a `Face` with x, y, z all zero.
- Prescribed displacement: a `Face` with the given components set to the given values.
- Kinematic 3-2-1: three `Point`s fixing x, y, z; then two components; then one, at non-collinear nodes.
- Pinned: solid Tet4 nodes carry no rotations, so a pinned face is a fixed face; there is no separate kind.

## Alternatives

- Penalty springs: a stiffness factor that is a tolerance with no physical value (`CLAUDE.md` wants every
  tolerance justified) and that ill-conditions K as it grows; the constraint holds only approximately.
- Lagrange multipliers: exact and general (they also give MPCs and reactions directly), but the system becomes
  indefinite, so faer's sparse Cholesky no longer applies and the solver changes.

## Consequences

- O4 and O5 need no change to `rumi-fem`; mounts and rollers share one code path and one solver.
- Only global x, y, z components can be constrained. A direction off the axes (a skewed roller, a radial
  constraint in a cylindrical barrel) extends this ADR by rotating that node's three components into a local
  frame before elimination (a rotated nodal frame, TᵀKT with T orthogonal), which keeps K symmetric positive
  definite and the same solver.
- No multi-point constraints (tying nodes of two meshes together): conformal meshes bond parts (plan [#60]).
- Reaction forces at mounts are not written; they are `K u − f` at the eliminated components when an outcome
  needs them.
- Revisit when a mount needs an MPC, a contact or a compliant (spring) support with a physical stiffness.

[#186]: https://github.com/ELEOptics/rumi/issues/186
[#60]: https://github.com/ELEOptics/rumi/issues/60
