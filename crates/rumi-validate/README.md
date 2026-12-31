# rumi-validate

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

Invariant checkers (E2-05, E4-02). May depend on any data crate; no data crate depends on it except in
`dev-dependencies` (`README.md`, Rules).

## Key types
- `trait Validate { fn validate(&self) -> Report; }`: runs every check a structure has. Implemented for
  `rumi_mesh::VolumeMesh` (`src/mesh.rs`, `src/topology.rs`, `src/quality.rs`), in this order:
  - index: every cell (tet, hex, wedge, pyramid), triangle and quad index (mid-edge nodes included) within `nodes`,
    `regions` one per cell (ADR-0058's order: tets, hexes, wedges, pyramids), `tet_mids` and `boundary_mids` parallel to
    their corner arrays (`boundary_mids` is empty when `tet_mids` is; with wedges or pyramids, a tag with no tet's
    face needs none); a failure stops the rest.
  - orientation: every tet `rumi_predicates::orient3d` `Positive`, and every hex and wedge corner and pyramid base
    corner right-handed (the corner tables of `src/cells.rs`); every boundary triangle and quad owned by exactly one cell wound
    outward: a tet's fourth node, or for another cell the off-face neighbour of the face's second node (of its
    third when the second is a pyramid's apex),
    `Negative` against its first three nodes (that corner's own determinant permuted, so exact on a quad off its
    plane too). The faces of a cell that failed its corners are not checked. The two cells
    of a shared face wind it oppositely: positive cells that do not lie on the same side of it and overlap, with
    every volume positive (CR #3613). This is read off the cells' node order alone.
  - conformity: no two nodes within `COINCIDENT`, no cell repeated, no face in more than two cells. A failure
    stops the checks below it (they assume a conforming mesh).
  - watertightness: the tagged boundary triangles and quads, as node sets, are exactly the skin (the faces in
    exactly one cell).
  - manifoldness: the cells around each vertex, and around each edge, are connected through shared faces
    that contain it (union-find over each cell's corners and edges; two cells sharing a face join the slots of
    its nodes and edges). A vertex or edge with more than one group is a pinch. Criterion: the
    link condition of a combinatorial 3-manifold with boundary (each vertex link a disk or sphere, each edge
    link an arc or circle), of which connectedness through shared faces is the part checked here.
  - Euler: 2·(V − E + F − C) of the cells equals V − E + F of the skin, counted in integers. Derivation:
    doubling M along ∂M gives a closed odd-dimensional manifold DM with χ(DM) = 0 (Hatcher, *Algebraic
    Topology*, Corollary 3.37), and χ(DM) = 2χ(M) − χ(∂M), so 2χ(M) = χ(∂M); components add.

  Sites name a tet as `Site::Tet` and a hex, wedge or pyramid as `Site::Cell`. `Site::Face` names a tagged triangle only:
  an inward quad, or a skin quad on no tag, is sited at its cell, and a tagged quad off the skin, tagged twice or
  out of range at `Site::Mesh`, the reason naming the quad and its tag.

  Parts joined by a tie (`rumi_fem::Tie`) share no node, but their nodes can coincide where the parts meet.
  `conformity` reports each such pair when the whole tied mesh is given. The six mesh checks run on each tied
  part, as a mesh of its own (ADR-0088, CR #3447).

  Not a stopping check: the dihedral histogram and range in the `Report` (`src/quality.rs`) are filled
  once index passed, whatever orientation or conformity found, from every tet whose faces all have area (hexes,
  wedges and pyramids are not measured). A
  degenerate tet (a zero-area face; orientation flags it) is left out, so a mesh of only such tets leaves the
  histogram empty and the range `None`.

  A mesh with no cell runs no check and is not a pass.

  Also implemented for `rumi_brep::Brep` (`src/brep/`, spec E1-06): `referential` (`src/brep/topology.rs`: every
  id resolves; a loop and its face, a trim and its loop list each other; an edge's `trims` and a vertex's `edges`
  match the trims' and edges' fields; stored trim kinds agree with the edge's trim count, `Slit` excepted), then
  `euler-poincare` if it passed: per shell V − E + F − R = 2 (1 − genus) in integers (Mäntylä 1988, ch. 2), then
  `loop-closure` (`src/brep/trims.rs`): for consecutive trims of each loop (the last back to the first) the end
  vertex of one is the start vertex of the next, the pcurve gap is within the larger trim `ParamTol` in u and in
  v (at the closing joint of a loop that turns once in a direction, `rumi_brep::query::turns`, one period less), and the edge curve's end (by `reversed`) is within max(vertex, edge) `DistTol` of the vertex point; then
  `trim-sense` (same file): each edge has exactly two trims, one of each sense (`reversed`), a seam being twice in one
  loop, and each `Singular` trim has equal vertices (E1-06); a missing face leaves its edges with one trim, which fails here as well as in `euler-poincare`;
  then `vertex-on-edge` (`src/brep/tolerance.rs`): each edge's curve at the two ends of its domain is within
  max(vertex, edge) `DistTol` of the vertices it names; then `pcurve-on-edge` (same file): each trim's pcurve, mapped
  through its surface, is within the edge's `DistTol` of the edge curve at `s_k = k/8`, `k = 0..=8`, through the
  trim-to-edge map (reversed trims run the edge backwards); singular trims (no edge) are skipped. A `Brep` with no
  shell runs all six checks over nothing, and passes.
- Also implemented for `rumi_mesh::SurfaceMesh` (`src/surface.rs`): runs `Check::SURFACE`, in order
  `closed-manifold` (each undirected edge in exactly two triangles, one in each direction), then, only if it
  passed, `surface-orientation` (the signed volume of each shell is positive, outward winding), then
  `surface-coincident` (no two nodes within `COINCIDENT`; always runs), then, only if closed-manifold passed,
  `surface-euler` (per shell V - E + F = 2 (1 - genus), the genus from `SurfaceMesh::genus`, in integers). Orientation and Euler assume a closed surface, so
  an open mesh gets only the other two. A mesh with no triangle runs no check and is not a pass.
- `BrepChecks`: the `rumi_brep::BrepChecker` that runs `Check::BREP` and fails with the first violation (check, site, why); pass it to `BrepBuilder::new` (ADR-0026).
- `Report`: the checks that ran (`ran()`, in order), their violations (`violations()`), and the dihedral
  statistics (`dihedral_histogram()`, `min_dihedral()`, `max_dihedral()`; empty until computed). `is_pass()` is
  true only when at least one check ran and none found a violation: a report from no check is not a pass
  (No fake numbers). Displays as `no check ran`, `ran index, orientation, ...; no violation`, or each violation.
- `folded(&VolumeMesh, SolveFor) -> Option<Folded>` (`src/folded.rs`, ADR-0099): the Tet10 elements a curved edge folds (det J ≤ 0)
  at a point that a solve for a `Displacement`, a `Frequency` or the `NodalStress` reads; `None` when there is none, and on a Tet4 mesh.
  `Folded` gives their indices (`tets()`), the first one's most bent mid-edge node (`at()`) and the face tags that hold it (`faces()`), and
  displays as a sentence; `union` joins what two solves find on one mesh. Not a `Check`: whether a fold matters depends on what is solved,
  so the caller refuses, warns or repairs. The points are those of `rumi-fem`'s rules, and det J is computed step for step as there, so that both round
  alike. They are copied here because this crate does not depend on that one; two tests there keep them the same.
- `inspect(&VolumeMesh) -> Inspection` (`src/inspect.rs`): runs `validate()` for the `Report` and, when the
  index check passed, gives every tet's min and max dihedral and aspect ratio (`tets()`, `TetQuality`), the
  worst `WORST` (10) tets (`worst()`, lowest aspect ratio first, ties by tet index), the dihedral histogram
  (`histogram()`) and the `Report` unchanged (`report()`, ADR-0021). `AspectRatio` is the normalised radius
  ratio 3·r_in/R_circ (Shewchuk 2002, "What is a good linear finite element?"): 1 for a regular tet, towards
  0 for a sliver, 0 for a zero-volume tet. A tet with a zero-area face is left out. `Display` prints the
  report, the worst tets and the histogram.
- `low_angles(&VolumeMesh, AngTol) -> Option<LowAngles>` (`src/quality.rs`): how many tets have a dihedral angle under a bound, and the worst
  one's index, angle and centroid; `None` when there is none. The `mesh` tool warns with it at R6's 15 degrees.
- `Check`: one invariant check (`Index`, `Orientation`, `Conformity`, `Watertightness`, `Manifoldness`,
  `Euler`, and the B-rep `Referential`, `EulerPoincare`, `LoopClosure`, `TrimSense`, `VertexOnEdge`,
  `PcurveOnEdge`, and the surface-mesh `ClosedManifold`, `SurfaceOrientation`, `SurfaceCoincident`,
  `SurfaceEuler`, `ConstrainedDelaunay`, run by `constrained_delaunay`, and the hex, wedge and pyramid `CellJacobian` and
  `CellFaces`, run by `validate_cells`), displayed lower-case (`orientation`, `euler-poincare`, `closed-manifold`); `Check::ALL`
  lists the six volume-mesh checks in check order and stays so (ADR-0021); `Check::BREP` lists the six B-rep
  checks; `Check::SURFACE` lists the four surface checks, not in `Check::ALL` (ADR-0021).
- `region_mesh(&VolumeMesh, &[Interface], region) -> VolumeMesh` and
  `validate_regions(&VolumeMesh, &[Interface]) -> Vec<(String, Report)>` (`src/regions.rs`, ADR-0067): a region
  as a mesh of its own (its tets and the nodes they use, renumbered in ascending order; every tagged triangle of
  the mesh that is a face of its tets, on its skin or not, under its tag; and its side of each interface that
  `rumi_mesh::split_interfaces` returned under `INTERFACE_TAG`, `interface`: `a_side` as given, `b_side` reversed
  with its mid-edge nodes `[m2, m1, m0]`, both wound outward of the region; and each face of the region that a tet of another region shares in the
  mesh, a conforming unsplit interface, under `INTERFACE_TAG` too, wound outward with its mid-edge nodes), and
  `validate()` of each region in name order. Nothing else is tagged, so a skin triangle in no tag, on no
  interface side and on no shared face fails the region's
  `Watertightness`, as a tagged triangle inside the region does. A side node the region does not use is written
  out of range for its `Index` check to name. `failing_region(&VolumeMesh, &[Interface])
  -> Option<(String, Report)>` is the first of those regions whose report fails a check or did not run every
  check of `Check::ALL`; `rumi-thermal` and `rumi-structural` map it to `Error::Failed` (`split mesh`). A split mesh (`rumi_mesh::split_interfaces`) fails `Conformity` as a
  whole by design; `rumi-thermal` and `rumi-structural` run `failing_region` after a split in debug builds. An
  index out of range cuts no region: one entry named `""` holding the whole mesh's `Index` check.
- `constrained_delaunay(&VolumeMesh) -> Report` (`src/delaunay.rs`) runs `Check::ConstrainedDelaunay`, displayed
  `constrained-delaunay`: every face of two tets that is not a boundary face is locally Delaunay (`insphere`;
  cospherical passes). Not in `Check::ALL` and not run by `validate` (ADR-0021): Gmsh's meshes need not be Delaunay.
- `validate_cells(&VolumeMesh) -> Report` (`src/cells.rs`, spec E4-13) runs `Check::CellJacobian`
  (`cell-jacobian`: every Hex8 and Wedge6 corner and Pyramid5 base corner right-handed, decided by `orient3d`) and
  `Check::CellFaces` (`cell-faces`: no repeated cell, no face in more than two cells, two cells sharing a face on
  opposite sides of it, the one-cell faces exactly the tagged triangles and quads, each once and a hex's, wedge's
  or pyramid's wound outward, and the tagged boundary closed). Not in `Check::ALL`; a mesh of tets alone runs
  neither (not a pass). `constrained_delaunay` refuses a mesh with pyramids. Sites name cells in ADR-0058's order (`Site::Cell`).
- `Violation { check, site, why }`, `Site` (`Node`, `Tet`, `Edge`, `Triangle`, `Mesh`, `Face { tag, triangle }`, `Cell` (ADR-0058's cell order), and `BrepVertex`, `BrepEdge`, `BrepTrim`, `BrepLoop`, `BrepFace`,
  `BrepShell` by arena index, `Brep`; `#[non_exhaustive]`):
  displayed as `orientation: face "gmsh:1" triangle 0 is wound inward`.
- `Dihedral`: an angle in radians (`radians()`); `DIHEDRAL_BINS` (18) bins of 10° in the histogram.

## Test
`cargo test -p rumi-validate`. `tests/toolchain.rs` checks that `rustc` and `cargo clippy` are the release
`rust-toolchain.toml` pins. It runs by default (no `--include-ignored`) and fails naming both releases when an
override or a non-rustup `cargo` runs a release other than the pinned one.
The fixture-mesh acceptance tests are in
`crates/rumi-mesh-gmsh/tests/validated_meshes.rs` (they mesh with Gmsh).
