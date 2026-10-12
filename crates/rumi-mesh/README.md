# rumi-mesh

Volume meshes, the Gmsh MSH 4.1 ASCII reader, and the VTK and `export.json` writers. Walking-skeleton subset of plan #4: Tet4 only; VTK XML/OBJ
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
- `per_region(mesh, map, what) -> Result<Vec<T>, rumi_core::Error>`: the value `map` (keyed by region) gives
  each tet, parallel to `tets`. Every region with no entry and every key naming no region (a typo) are named
  in one `Error::Failed { what: "material" }`, each once, sorted by name (not mesh order); `what` names the
  values in the message (e.g. `"conductivity"`).
- `write_vtk(mesh, temperature, displacement) -> String`: legacy VTK ASCII `UNSTRUCTURED_GRID`, Tet4 as
  `VTK_TETRA` (10) in unchanged node order, point data scalar `T_K` and vector `u_mm` when given, no cell
  data. The solvers write it as `result.vtk`; `tools/render` turns it into a PNG.
- `write_export(mesh, run, upstream, temperature, displacement) -> String`: `export.json` text per ADR-0018:
  per boundary tag its node ids (ascending), `xyz_mm`, and `T_K` / `u_mm` when given; frame `step`; the run id
  and upstream chain as strings (no `rumi-jobs` edge). `FieldExport` and `FaceField` are the wire types
  (`serde`, `schemars::JsonSchema`); `schema/export.schema.json` is `schema_for!(FieldExport)`, committed. `FieldExport` rejects a `version` other
  than 1 on deserialise: `export.json version 2; this reader knows 1`.
  Panics when a field's length is not the node count, or when an exported `xyz_mm`, `T_K` or `u_mm` value is
  not finite (JSON has no NaN or Inf), naming the face and field: `export.json: face "glass:top" T_K is NaN`.

## Test
`cargo test -p rumi-mesh`. The tests hand-write a one-tet `.msh` and a two-volume one to the Gmsh manual's MSH 4.1 section;
the VTK test compares a one-tet mesh against hand-written legacy VTK text. `per_region_names_every_missing_region` checks a map missing two regions, with two typo keys, fails naming all four. `per_region_names_each_missing_region_once` checks a region appearing twice is named once. `per_region_names_sorted_by_name` pins the whole message for regions not in name order: names come sorted, not in mesh order.
The export tests parse a two-tet
mesh's export back into `FieldExport`, check `version_2_is_rejected`, check a non-finite coordinate or field value panics, and check the committed schema equals `schema_for!(FieldExport)`: after
changing the type, regenerate the schema with `serde_json::to_string_pretty(&schemars::schema_for!(FieldExport))`.
