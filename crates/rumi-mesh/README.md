# rumi-mesh

Volume meshes and the Gmsh MSH 4.1 ASCII reader. Walking-skeleton subset of plan #4: Tet4 only; VTK XML/OBJ
IO and the mesh checkers are E4-02.

## Key types
- `VolumeMesh`: `nodes` (`Point3`, mm), `tets` (`[usize; 4]`, VTK_TETRA order, each positively
  oriented), `regions` (one per tet, parallel to `tets`; `gmsh:<volume entity tag>` for a Gmsh mesh),
  `boundary` (Tri3 by face tag, `gmsh:<surface entity tag>` for a Gmsh mesh; interior surfaces left out).
- `read_msh(text) -> Result<VolumeMesh, Error>`: parses MSH 4.1 ASCII (`$MeshFormat`, `$Entities`, `$Nodes`,
  `$Elements`; other sections skipped). Coordinates are taken as mm. A surface that `$Entities` lists as
  bounding two volumes (a bonded interface) is interior: its triangles are not in `boundary`. Points and lines are skipped; any
  element type other than 2 (Tri3) and 4 (Tet4) is `Error::UnsupportedElement`.
- `Error::NonPositiveTet`: a tet that `rumi_predicates::orient3d` does not find `Positive`. This is how a
  Gmsh/VTK node-order mismatch fails loudly at read time instead of in a solver.
- `FacePlane { axis, at }` and `Axis` (X, Y, Z): an axis-aligned plane; `contains(&Point3)` is true
  within `rumi_core::tolerance::COINCIDENT`. Solvers use it to select boundary faces.
- `write_vtk(mesh, temperature, displacement) -> String`: legacy VTK ASCII `UNSTRUCTURED_GRID`, Tet4 as
  `VTK_TETRA` (10) in unchanged node order, point data scalar `T_K` and vector `u_mm` when given, no cell
  data. The solvers write it as `result.vtk`; `tools/render` turns it into a PNG.

## Test
`cargo test -p rumi-mesh`. The tests hand-write a one-tet `.msh` and a two-volume one to the Gmsh manual's MSH 4.1 section;
the VTK test compares a one-tet mesh against hand-written legacy VTK text.
