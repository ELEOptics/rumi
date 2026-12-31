# ADR-0106: Pyramids at a round rim

Status: accepted 2026-12-31 (by the user at plan [#3571]'s M1 demo, [#3650]: `continue`)
Date: 2026-12-30

Plan: [#3571], milestone M1, outcome O1; M1 exercises it. For a round rim only, it reverses the last words of ADR-0079's
Verdict, "Rejected at the same demo: [...] and pyramids at the interface" (the user, [#3572]: `pyramids`; turned down on
[#3122] for the triplet's flat contact). The rest of that sentence and of ADR-0079 stands, and so does ADR-0088.
Extends ADR-0058 (the cell layout). Relies on ADR-0079 (rows by elimination), ADR-0024 (conduction on the corners),
ADR-0086 (R9's band), ADR-0007 (exact predicates) and ADR-0011 (immutable tests). No accepted ADR is edited.

## Context

R9's last step meshes the Cooke's Lens 1 and Lens 3 in hexahedra and wedges inside the tetrahedral barrel. The scripted
triplet's lenses sit on flat shoulders and are tied there (ADR-0088). The Cooke's have no flat seat: they touch the
barrel along their round rims, where a hex lens has flat facets and the barrel's nodes lie on the true circle. A layer
of pyramids lets lens and barrel share nodes, so there is no tie.

## Decision

- **The cell.** `VolumeMesh` gains `pyramids: Vec<[usize; 5]>`, empty on a mesh without them. Nodes are in VTK_PYRAMID
  (14) order: the base 0-1-2-3 counter-clockwise seen from the apex 4, so the signed volume is positive
  (`CONVENTIONS.md`, Meshes). One cell order: tets, hexes, wedges, pyramids; `regions` and every per-cell input follow
  it. No new face map: a pyramid's faces are triangles and a quad, the two kinds ADR-0058's maps hold. The export names
  the kind `pyramid5`, an addition an older reader ignores.
- **The element** is the 8-node hexahedron with its top four nodes in the apex: its top four shape functions are summed
  (and so its top four rows), with the same 2x2x2 rule. The result is the linear pyramid. Its five shape functions are
  those of VTK's `vtkPyramid` (BSD-3-Clause, consulted, not ported): with `r, s, t` in [0, 1], the base has the
  bilinear functions of `r, s` times `1 - t` and the apex has `t`. CalculiX solves the same element as `DC3D8` or `C3D8`
  with the apex listed four times. A cell's stress is taken at the pyramid's centroid, a quarter of the height above the
  base, not at the 8-node element's middle.
- **The layer.** Each lens's rim is meshed in quads, `sectors` by `rows`, with two rows per mesh size of rim height.
  rumi's Gmsh driver builds one pyramid per quad, its apex half the quad's size out from the lens's axis, and Gmsh
  meshes only the tets, against the pyramids' triangles (CR [#3613]). The pyramids are cells of the barrel's region.
- **The lens's rim nodes are the barrel's.** The two meshes are welded at the rim quads, one node to one node, and the
  barrel's positions are kept. A weld that is not one to one, or that would move a node by more than the sagitta
  `h²/(8ρ)` (mesh size `h`, rim radius `ρ`), is refused. The lens's cap nodes, the rim's among them, are moved onto the
  STEP's own surfaces before the weld.
- **Shared edges.** On an edge that a Tet10 shares with a linear cell, the tet's mid-edge node sits at the edge's middle
  and moves as the mean of the edge's two ends, as a row of ADR-0079. The row is added by the run, not by the caller.
  Conduction needs none: it solves a Tet10 mesh on its corners (ADR-0024). The elastic solve refuses a mesh whose shared
  edges have no such row. The mid-edge node is no node of the pyramid, so ADR-0058's refusal of a shared one stands.
- **Only there.** The triplet and `capped_disc` parts stay tied to a flat seat (ADR-0088). A lens that touches two
  parts, or whose contact is not four-sided faces around a rim, is refused by name. A joined mesh is checked as one.

## Alternatives

- **Tie along the round rim**, measured against the true circle. Offered on [#3572]; the user chose pyramids.
- **Gmsh's own pyramids.** Ruled out: its barrel had overlapping tets at 1 and 0.5 mm (CR [#3613]).
- **A pyramid stored as a hex with repeated nodes.** Ruled out: the mesh checks read a repeated node as a broken cell,
  and an element's lower triangle would lose half of the repeated node's terms.
- **A quadrature rule of the pyramid's own.** Ruled out: the CalculiX comparison would need another matched rule
  (CR [#3448]).
- **Two tets per pyramid in CalculiX.** Ruled out: their faces do not match the hex's quad.
- **Tets of 7 to 9 nodes at the shared edges.** Ruled out: CalculiX has none.
- **Amend ADR-0058, ADR-0079 or ADR-0088.** Ruled out: an accepted ADR is never edited.

## Consequences

- Every solver, checker, writer and reader has a new cell kind to take or to refuse by name. Convection, flux and power
  on a face with quads (a lens's face) are refused; on a barrel face they are solved. Transient and modal runs, pressure
  and gravity by region on a mesh with pyramids are refused. Quadratic pyramids are not built.
- A consumer that lists every field of `VolumeMesh` no longer compiles.
- Revisit if a mean temperature on an `opt:` face is outside R9's band of the all-tet value, if rumi and CalculiX differ
  at an `opt:` corner node by more than `XCHECK_T` on the same mesh, or if the layer is refused or invalid on another
  part.

## What is measured, and what is not

From plan [#3571] and the spike [#3575] (`ccx` 2.23; scripts, not rumi), but for the two rows that name rumi, which are
M1's acceptance tests (`crates/rumi-cli/tests/hex_cooke.rs`).

| Question | Answer |
| -- | -- |
| Does `ccx` take the collapsed pyramid? | On a cube of six, a linear displacement and temperature come back exactly, and under load the displacements equal a hand solve with the last four rows summed, to every printed digit |
| Are Gmsh's own pyramids valid on the Cooke? | No: at 1 / 0.5 mm, 112 / 348 faces have both cells on one side, and a linear temperature is off by up to 0.085 / 0.040 K |
| Is our layer valid there? | 216 / 864 pyramids, one per rim quad; no such face; linear temperature off by 5e-6 K, the print precision |
| Mean temperature, joined at 0.5 mm, against the extrapolated all-tet value | `opt:0` 0.081 K off (band 0.099), `opt:4` 0.001 K (0.155) |
| The same mean, solved by rumi | `opt:0` 0.078 K off (band 0.099), `opt:4` 0.001 K (0.155) |
| rumi against CalculiX on the joined mesh at 1 mm, the largest difference at an `opt:` corner node | 5.9e-5 K (`XCHECK_T` is 1e-3 K) |
| The pyramid element's own share of a mean | At most 3.7e-4 K (each pyramid replaced by two tets) |

`opt:0` is close: against an all-tet reference improved by Gmsh's Netgen optimiser it is outside (0.050 K off, band
0.016), and no finer run says which reference is right. Not known: why Gmsh's pyramids overlap. The height rule of the
apex is tried on the Cooke only. Not yet run: anything structural on the joined Cooke.

## Verdict

Go (the user, 2026-12-31, on [#3650], at the M1 demo of plan [#3571]).

| Question | Answer | Where |
| -- | -- | -- |
| Are the optical faces' mean temperatures inside R9's band of the all-tet value? | Yes: `opt:0` 0.078 K off (band 0.099), `opt:4` 0.001 K (0.155). `opt:1` and `opt:5` are held by the load case and exact. `opt:0` is close, and which all-tet reference is right is not settled | [#3650] |
| Do rumi and CalculiX agree on the same joined mesh? | Yes: within 6e-5 K at every `opt:` corner node, against `XCHECK_T` 1e-3 K | [#3650] |
| Do the mesh checks pass on lens and barrel as one mesh? | Yes, with one pyramid per rim quad: 216 at 1 mm, 864 at 0.5 mm | [#3650] |

What changed in the Decision during M1: rumi's Gmsh driver builds the pyramid layer, where the plan had left it to Gmsh
(CR [#3613]). Accepted but not exercised by M1: the shared-edge rows in the elastic solve and the stress at the pyramid's
centroid. Plan [#3571]'s M2 builds and tests both.

[#3122]: https://github.com/ELEOptics/rumi/issues/3122
[#3448]: https://github.com/ELEOptics/rumi/issues/3448
[#3571]: https://github.com/ELEOptics/rumi/issues/3571
[#3572]: https://github.com/ELEOptics/rumi/issues/3572
[#3575]: https://github.com/ELEOptics/rumi/issues/3575
[#3613]: https://github.com/ELEOptics/rumi/issues/3613
[#3650]: https://github.com/ELEOptics/rumi/issues/3650
