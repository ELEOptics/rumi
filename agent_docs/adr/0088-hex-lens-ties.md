# ADR-0088: The hex-lens tie

Status: proposed
Date: 2026-12-23

Plan: [#3390], milestone M1, outcome O1. Builds on ADR-0079 (linear MPCs by elimination, node-to-face ties) and
supersedes in part its Consequences clause "Ruled out here: a projection search distance" (the user's decision,
[#3391] `reach`). ADR-0079 is accepted and is not edited. Relies on ADR-0086 (R9's band), ADR-0058 (the hex and wedge
layout), ADR-0024 (a Tet10 thermal run is Tet4 on its corners), ADR-0007 (exact predicates), ADR-0011 (immutable
tests).

## Context

R9 wants the triplet's lenses meshed as structured hexahedra (`rumi-mesh-axi`) inside a tetrahedral barrel, with R3's
fields on the six optical faces `opt:0` to `opt:5`. AU's tie (ADR-0079) refuses a master face with quads
(`NotImplemented`, "row AX") and refuses a slave node more than `COINCIDENT` outside every master triangle. On a lens
seat that fails: the lens rim's master faces are chords of the true circle, so the barrel's nodes, which lie on the
true circle, sit outside the master by the sagitta `l²/(8ρ)`. The barrel's side must also be fixed: which mesh is the
slave, and what the barrel is.

## Decision

- **Sides.** The barrel's side of each interface (`barrel:<lens>`) is the slave and the lens's seat (`<lens>:seat0` or
  `<lens>:seat1`) the master. A master face is Quad4 (the hex lens's seat), Tri3 or Tri6 (where the master has
  triangles). Each face is interpolated by its own shape functions, so a slave follows the master's field. A planar
  Quad4 is inverted in closed form; the in/out decision goes through `rumi-predicates` (`orient3d` on the quad's two
  triangles). A quad off its plane by more than `COINCIDENT` is refused (row AY).
- **Reach.** The reach is measured in the master face's plane. A face whose plane the node is off by more than
  `COINCIDENT` is no candidate, inside the face or beside it, so a gap normal to the interface is never tied
  (ADR-0079). A slave node in no face, but off the nearest candidate face, in its plane, by at most `TIE_REACH` times
  the length of that face's nearest edge (`COINCIDENT` at least), goes to the nearest point of that face (clamped to
  it). Past it, the tie is refused as today. The reach is relative to the master's edge because the sagitta scales
  with it. `TIE_REACH` (dimensionless, parametric) lives in `rumi-core::tolerance`, justified from `l/(8ρ)` at the
  triplet's smallest rim radius and the coarsest `H`. This supersedes in part ADR-0079's ruled-out projection search
  distance.
- **The barrel** is the all-Tet10 Gmsh run's barrel with its lens cells dropped (`rumi_mesh::drop_regions`, which tags
  the exposed interface), so the two runs share the barrel's geometry and R9's band compares like with like.
- **Guard.** A hex lens whose largest node radius or z range differs from the dropped solid's nodes by more than the
  part's own sagitta at that size is refused, naming the solid, so the reach cannot hide a wrong lens.
- **A tied mesh is checked part by part** (CR [#3447]). `rumi-validate`'s six mesh checks run on the barrel and on the
  lenses, each as a mesh of its own, not on the whole. The parts share no node by design: a tie joins them. Where a
  barrel node and a lens node sit at the same point, conformity on the whole mesh reports a crack. `rumi-validate`
  does not change. What checks the interface between the parts is the tie's placement of every slave node and the
  guard.

## Alternatives

- **The lens as the slave**, its seat split at the shoulder's radius by a new node ring in `rumi-mesh-axi`. Ruled out:
  the split radius is a second input per lens, the lens's nodes are the coarser side, and the shoulder's inner circle
  needs the same reach.
- **Amend ADR-0079.** Ruled out: an accepted ADR is never edited.
- **Check the whole tied mesh.** Ruled out: conformity would need to know the ties to tell a tied pair of nodes from
  a crack.
- **Split each quad into two triangles.** Ruled out: the slave would follow a field the master does not have.
- **An absolute reach distance.** Ruled out: the sagitta scales with the master's edge.

## Consequences

- Hex lenses tie into a tet barrel in the `mesh`, `thermal_steady` and `structural_static` tools.
- A wrong interface within the reach, in the plane, is not caught by the tie itself; the guard and the R9 band catch it.
- Tests AX changes (ADR-0011), each a refusal that names row AX or reads a hex as "not a tet"; each item that builds
  the behaviour turns its refusal into a test of it, and the PR needs the user's `tests-changed-approved` label:
  - `tie.rs`: `a_master_tag_with_quads_is_not_implemented`
  - `vtk.rs`: `a_non_tet_cell_is_refused` (its cell becomes one `read_vtk` still refuses)
  - `rumi-thermal`: `fixed_nodes_refuses_quad_faces`
  - `stress.rs`: `hex_mesh_stress_is_not_implemented` (both `element_stress` and `nodal_stress`)
  - `hex_wedge_merge.rs`: `stress_at_nodes_refuses_hexes_and_wedges` and `reactions_refuse_hexes_and_wedges` (its
    `reactions_bonded` refusal kept)
  - `rumi-structural`: `static_run_refuses_hexes_and_wedges` (its body-force refusal kept)
- Revisit if M1's spike shows a mean temperature on an `opt:` face outside R9's band of the all-tet value, or rumi and
  CalculiX on the same mixed mesh differing at an `opt:` face corner node by more than `XCHECK_T`.

## Verdict

Given at M1's demo (plan [#3390]): go or no-go, what the spike measured, and what changed in the Decision.

[#3390]: https://github.com/ELEOptics/rumi/issues/3390
[#3391]: https://github.com/ELEOptics/rumi/issues/3391
[#3447]: https://github.com/ELEOptics/rumi/issues/3447
