# E4-13 (roadmap row AW, R9): Axisymmetric mesher, a capped disc as Hex8 with Wedge6 on the axis

- Status: approved by the user 2026-12-09, "Approve E4-13" (to the director, relayed on PR #3115; drafted the
  same day on row AW, `engines/lane-2`).
- Amended 2026-12-09 (test plan, the area bound), approved by the user 2026-12-09, "Approve it" (to the director,
  relayed on PR #3115): a curved face's area is held to
  `2 s (P + A / rho)`, not `s P`, since a facet tilted on a curved surface also loses up to `s / rho` of its area
  (rumi-mesh-inhouse's `AREA_CHORD_FACTOR` bound).
- Amended 2026-12-09 (test plan, the band's problem), approved by the user 2026-12-09, "Approve it" (to the
  director, relayed on PR #3115): the approved problem held both
  caps and read their means, which are exact by construction, and a cap held next to the free seat meets it at about
  193 degrees, where the field is singular and Richardson's order 2 does not hold (measured: the hex and Tet4 runs
  approach different values). The rim is held instead, with a heat source; R9's band itself is unchanged.
  Its reason corrected after review (`6663c19b`: the held rim meets the free back cap at about 105 degrees and the free
  seat the free front cap at about 193, so the cap means converge at about order 1.7 and the band absorbs Richardson's
  misplacement), accepted by the user 2026-12-09, "It stands" (to the director): no third mesh size.
- 2026-12-09: R9's reference reworded by the user, "Reword R9 (Recommended)" (to the director; the roadmap edit is
  the director's, branch `roadmap/r9-tet-reference`): the all-tet value, Tet10 for displacement and Tet4 for
  temperature (ADR-0024), as this spec's test plan says since `13f7d8a1`; the band is unchanged.
- 2026-12-10: R9's band given R17's floor by the user, "Your R17 rule (Recommended)" (to the director; the
  roadmap edit is the director's, PR #3120): the band is the larger of twice the hex run's own change under one
  halving and the all-tet run's own change under its last halving, not twice the hex change alone. With the exact
  quad mean the hex run converges faster than the Tet10 run, and twice its change (0.71e-6 mm on the back cap's
  `u_z`) fell under the Tet10 run's own change; the back cap's `u_z` is 1.17e-6 mm off, against 2.0e-6 mm.
- 2026-12-19: R9's band widened by a stated rule by the user, "Widen by a stated rule" (to the director, CR [#3376],
  ADR-0086; the roadmap edit is the director's): twice the larger of the hex run's change and the Tet10 run's change,
  not the larger of twice the hex change and the Tet10 change. The flat-face rules (CR [#3375], ADR-0085) leave the
  hex runs bit-identical and move the Tet10 reference: its extrapolated back-cap `u_z` by 1.6e-9 mm (7 ppm), its change
  down 3.4% (1.3714e-6 to 1.3254e-6 mm). The back cap's `u_z`, already at 96.6% of its band (1.3249e-6 mm off), went
  0.08% past it. Under the rule it is 1.33e-6 mm off against 2.65e-6.
- Amended 2026-12-30 (plan #3571, row AY, approved with the plan): a lens read from a STEP solid, with a given row
  count (section below).
- Source: Gordon and Hall, "Construction of curvilinear co-ordinate systems and applications to mesh generation",
  Int. J. Numer. Meth. Eng. 7 (1973) 461-477 (transfinite interpolation, the bilinearly blended Coons map);
  Thompson, Soni and Weatherill (eds.), Handbook of Grid Generation, CRC 1999, ch. 3 (algebraic grids; a
  transfinite map folds when a side is far from its opposite, checked by the cell Jacobian); Zienkiewicz, Taylor
  and Zhu, 7th ed., ch. 6 (the Hex8 and Wedge6 Jacobians); ADR-0058 (cell layout), spec E4-18 (the parts and their
  tags). No code was read.
- Crate: `rumi-mesh-axi` (new; depends on `rumi-core`, `rumi-mesh`, `rumi-parts`, `rumi-validate`). Public entry point:
  `rumi_mesh_axi::mesh_capped_disc(&CappedDisc, &Sizes) -> Result<VolumeMesh, Error>`, with
  `Sizes { max_edge: Length, sectors: Option<usize> }`. Checkers in `rumi-validate`: `Check::CellJacobian`,
  `Check::CellFaces` (below).

## Purpose

R9 puts hexahedral lenses in a tetrahedral barrel. This spec covers the lens alone: a lens Phos generates is a
`rumi_parts::CappedDisc`, a solid of revolution, so its mesh is its half-section in `(r, z)` mapped onto structured
quads and revolved. Quads revolve into Hex8; the quads on the axis revolve into Wedge6, because their axis edge
collapses to a line. No triangulation, no Delaunay step: a structured map has no CDT to fail (the defect the
Cooke barrel found in `rumi-mesh-tet`, 2026-12-09, cannot occur here). Ties to the barrel are row AX's.

## Inputs and preconditions

- `disc: &CappedDisc` that `CappedDisc::build` accepts (spec E4-18): radius `a`, thickness `t`, each cap a
  `Profile` (`Flat` or `Sphere { radius }`) with an optional `cap_radius` `c < a` (a seat annulus from `c` to `a`).
  Its frame places the mesh; the section is built in the frame and every node mapped out through it.
- `sizes.max_edge = h > 0`, finite: the target edge, in the section and along the rim's circumference.
- `sizes.sectors`: the number of sectors about the axis; `None` is `4 ceil(2 pi a / (4 h))`, at least 8; given, a
  multiple of 4 and at least 8 (so a sector boundary falls on each quarter plane, where a mount or a symmetry plane
  goes).
- Tolerances by name: `COINCIDENT` (a node on the axis has `r` exactly 0, set, not computed).

## Outputs and postconditions

- A `VolumeMesh` of `hexes` and `wedges` only (`tets` empty), every cell's region the disc's `name`, nodes in mm.
- Boundary faces on the part's tags, as `mesh_parts` writes them (spec E4-18): `front_tag`, `back_tag`,
  `<name>:rim`, `<name>:seat0`, `<name>:seat1`. A hex's boundary face is a quad in `boundary_quads`. A
  wedge (a section quad with one side on the axis, revolved) has its two triangles where the quad's two sides that
  leave the axis sweep one sector: on a cap those triangles are boundary, in `boundary`; its three quads (two in
  sector planes, one swept by the side opposite the axis) are interior or, for the outer one, on the rim. Each cap
  tag thus has triangles (its innermost ring) in `boundary` and quads in `boundary_quads`, as ADR-0058 allows.
- Every node on a cap or the rim lies on its closed-form surface (sphere, plane or cylinder) to round-off: the
  section's boundary nodes are placed on the curves, and a revolved node keeps `r` and `z`.
- Each cell passes `Check::CellJacobian` (the Jacobian determinant positive at every corner, with each cell's own
  corner rule: Hex8 at its 8 corners, Wedge6 at its 6) and the mesh passes `Check::CellFaces` (every cell face shared
  by at most two cells, a face of one cell is on exactly one boundary tag, and the boundary is closed: each boundary
  edge on exactly two boundary faces).
- Errors (`rumi_mesh_axi::Error`): `InvalidInput` for `h` not positive and finite, `sectors` not a multiple of 4 or
  under 8; `Failed { what: "map", .. }` when a cell's Jacobian is not positive after the map (a section the
  transfinite map folds; the caller may lower `h` or none helps), naming the cell; the part's own `PartError` passed
  through.

## Algorithm

1. Section. In the frame's `(r, z)`, the region is bounded by the axis `r = 0` from `0` to `t`, the front cap from
   `(0, 0)` to `(c_f, z_f)` (its sphere or plane), the front seat from `(c_f, z_f)` to `(a, z_f)` when `c_f < a`,
   the rim from `(a, z_f)` to `(a, z_b)`, the back seat and the back cap back to `(0, t)`.
2. Blocks. One four-sided block with no seat: sides axis, front cap, rim, back cap. With a seat on either side, cut
   the section by the vertical line `r = c` at the smaller seat radius `c`, from cap to cap: block A (axis, front
   cap to `c`, the cut, back cap to `c`) and block B (the cut, the rest of the front boundary, the rim, the rest of
   the back boundary), each four-sided with its corners where the sides meet. With seats of two radii, block B's
   long side carries the corner of the larger seat as an interior node of that side.
3. Counts. Along each side, `n = max(1, ceil(L / h))` segments, `L` the side's arc length; opposite sides of a
   block take the larger of their two counts, and the cut is shared by A and B, so the blocks conform.
4. Side nodes: equal arc length along each side's curve, on the closed-form curve (a sphere side by angle about its
   centre, a line by length).
5. Interior nodes: the transfinite map of Gordon and Hall over the block's four sides, at the side nodes' parameters
   (bilinearly blended Coons: the sum of the two linear blends of opposite sides less the bilinear blend of the
   corners). Each block's map gives a structured grid of `n_r x n_z` quads.
6. Revolve. `s = sectors`; node `(r, z)` with `r > 0` becomes `s` nodes at `theta = 2 pi k / s`; a node with `r = 0`
   becomes one node. A quad with no axis node becomes `s` Hex8 (VTK_HEXAHEDRON order, the bottom quad in sector `k`,
   the top in sector `k + 1`, ordered so the volume is positive); a quad with its edge on the axis becomes `s` Wedge6
   (VTK_WEDGE: the triangle swept by the quad's lower side leaving the axis, then the one swept by its upper
   side, the axis node first in each).
7. Tags. A section side on a cap, seat or rim gives its revolved faces that tag: quads, or the triangles of the
   wedges' cap faces next to the axis.
8. Check every cell's Jacobian at its corners (exact sign through `rumi-predicates::orient3d` on the corner's three
   edge vectors, ADR-0007); a non-positive one is step 5's fold, an error.

## A lens read from a STEP solid

`rumi_mesh_inhouse::axi_step::mesh_step_lens(&Brep, name, points, max_edge) -> Result<StepLens, Error>`, with
`StepLens { mesh, sectors, rows, radius }` (plan #3571). `Brep` is one solid as `rumi_step::read` gives it, `points`
are named points (`<stem>.faces.json`).

- Precondition: the solid is two curved caps, each a face bounded by one closed edge, and a rim face holding both
  edges. Anything else, a flat cap too, is `InvalidInput`.
- Fit. Each rim edge is sampled as a circle: centre, radius and plane. The axis runs from the front circle's centre
  to the back one's, along the mean of their normals; `a` is the mean radius. The frame's `x` goes through the front
  edge's vertex, the rim's seam, where Gmsh starts its circle. Each cap gets the least-squares sphere centred on the
  axis through samples of its surface.
- Grid. `sectors = 4 ceil(2 pi a / (4 h))`, at least 8, and `rows = ceil(2 e / h)` cells cap to cap, at least 1,
  `e` the distance along the axis between the two seam vertices, less `COINCIDENT`. The rows are given to the mesher
  in place of step 3's count, which folds the pyramids a part around the lens stands on the rim (plan #3571, Ground
  truth). Without a given count, step 3 is unchanged.
- Nodes. A cap takes the name whose point is within `PROBE` of it (two such points are `InvalidInput`; none leaves
  `<name>:front` or `<name>:back`). The caps of the STEP are not exact spheres of one axis (a few um on the Cooke), so
  each cap node is moved to the closest point of its own face, a rim node onto the face's edge. The rim's rows
  between are then spaced evenly between the two moved nodes of their column, as Gmsh's transfinite quads are, so
  that the two grids weld. The cell checks of step 8 run again.
- Postcondition: a cap node is on its face of the STEP within `COINCIDENT`, a node on the face's edge within
  `IMPORT_COOKE` (the file's edges are off its faces, CR #3604). The mesh volume is the solid's within the chord
  bound below.
- Tests (`tests/axi_step.rs`): both lenses of the Cooke at 1 and 0.5 mm; the barrel refused.

## Conventions touched

Right-handed frames, `+z` the axis (CONVENTIONS.md); VTK node order for Hex8, Wedge6, Quad4, Tri3 (ADR-0058); face
tags as the parts' (spec E4-18), never renumbered. No new convention.

## Complexity and performance budget

`O(n_r n_z s)` nodes and cells, built in one pass; the checkers are linear. A triplet lens at `h` = 1 mm is about
`12 x 4 x 80` cells: well under a second in a debug build.

## Test plan

- Unit: a flat disc (no curvature, no seat) at `h = t`: `s` wedges and `0` hexes on one ring, then hexes on the next;
  the counts are the closed form `n_r n_z s`; every node on its plane or cylinder.
- Closed form (oracle `closed-form`): for each triplet lens as a `CappedDisc` (`triplet.py`'s `LENSES`) at two
  sizes, the mesh volume and each tag's area against the solid's closed forms (spherical caps, annuli, cylinder),
  within the chord bound: the polyhedron inscribed in the surface differs from it by at most the sagitta of its
  largest edge or diagonal, `s = l^2 / (8 rho)` (`rho` the smallest radius of curvature of the face or its edge
  circles), at most `2 s (P + A / rho)` for an area (`P` its edge length, `A` its area; no `A / rho` on a plane),
  and the volume by at most `2 s A` summed over the curved faces.
- Property: every cell passes `Check::CellJacobian`, the mesh `Check::CellFaces`; every boundary node on its
  surface to `COINCIDENT`; the tags are the part's, and `faces()` is `mesh_parts`' set for the same part.
- Metamorphic (R9's band, oracle `metamorphic`): one triplet lens, the rim held at 310 K and a uniform heat source,
  every other face insulated, solved with `rumi_fem::solve_conduction` on the hex mesh at `h` and `h / 2` and on
  `mesh_parts`' Tet10 at the same two sizes, which `solve_conduction` solves as Tet4 on its corners (ADR-0024: a
  thermal run on a Tet10 mesh has Tet4's accuracy), so the thermal reference is in effect Tet4; the mean temperature on each cap tag differs from the Tet10 value
  extrapolated (Richardson, order 2) by at most the band: twice the larger of the hex run's own change under the
  halving and the Tet10 run's own change under its last halving (ADR-0086, CR [#3376]; until then the larger of
  twice the hex change and the Tet10 change, R17's rule, the user 2026-12-08: "a run that barely changes otherwise gets
  a band below the reference's own error"). A cap's mean is area-weighted, a quad's value the
  mean of its four corners (exact for a bilinear field). The same with
  `rumi_fem::solve_elastic` (quadratic on the Tet10 mesh) from that field, the rim held in `z` and two nodes of the seat's outer circle held
  statically determinately in `x`/`y`, on each cap's mean `u_z`. The held rim meets the free seat at 90 degrees
  (no singular term) and the free back cap at about 105 degrees, where the field goes as `r^(pi / (2 omega))`, about
  `r^0.86`; the free seat meets the free front cap at about 193 degrees (`r^0.93`). So a cap mean converges at about
  order 1.7, not 2: Richardson at order 2 misplaces the Tet value by about a quarter of its change, which the band,
  no narrower than that change, covers (corrected 2026-12-09 after review; the first statement said 75 degrees and order 2). (`run_static` refuses hexes until row AX: this
  test calls `rumi-fem`, not the run.)
- Checkers run: the new two on every mesh the tests build; `Check::CellJacobian` also on AP's scripted bricks.
- Corpus impact: none (no STEP is read).

## Out of scope

A `Disc` with pads (not axisymmetric: refused as `InvalidInput`), a `Barrel`, a STEP solid other than the lens above,
Hex20 or Wedge15,
butterfly (O-grid) axis blocks, ties to a tet mesh (row AX), the MCP `mesh` tool (row AX), stress on hexes (row AX).

[#3375]: https://github.com/ELEOptics/rumi/issues/3375
[#3376]: https://github.com/ELEOptics/rumi/issues/3376
