# rumi-mesh

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

Volume and surface meshes, the Gmsh MSH 4.1 ASCII and legacy VTK readers, and the VTK and `export.json` writers. Walking-skeleton subset of plan #4: Tet4, and Tet10 as mid-edge arrays (ADR-0024); VTK XML/OBJ
IO and the mesh checkers are E4-02.

## Key types

- `VolumeMesh`: `nodes` (`Point3`, mm), `tets` (`[usize; 4]`, VTK_TETRA order, each positively
  oriented), `hexes` (`[usize; 8]`, VTK_HEXAHEDRON), `wedges` (`[usize; 6]`, VTK_WEDGE) and `pyramids`
  (`[usize; 5]`, VTK_PYRAMID, ADR-0106) beside `tets`,
  `regions` (one per cell in ADR-0058's order: tets, then hexes, then wedges, then pyramids; `gmsh:<volume entity tag>` for a Gmsh mesh),
  `boundary` (Tri3 by face tag, `gmsh:<surface entity tag>` for a Gmsh mesh; interior surfaces left out),
  `boundary_quads` (Quad4, VTK_QUAD, by face tag, beside `boundary`),
  and for a Tet10 mesh `tet_mids` (`[usize; 6]` per tet, VTK_QUADRATIC_TETRA edge order 0-1, 1-2, 2-0, 0-3, 1-3,
  2-3) and `boundary_mids` (`[usize; 3]` per triangle, edges 0-1, 1-2, 2-0), parallel to `tets` and `boundary`;
  both empty for Tet4. `tets` and `boundary` keep the corners, so Tet4 consumers run unchanged.

- `SurfaceMesh`: a closed triangle surface. `nodes` (`Point3`, mm), `boundary` (outward Tri3 by face tag, in
  the shape of `VolumeMesh::boundary`), and `shells` (the face tags of each shell, outer shell first), and `genus` (each shell's genus, parallel to `shells`; a missing entry is 0).

- `VolumeMesh::cell_count() -> usize`: the cells of every kind, the length `regions` must have.
  `VolumeMesh::is_all_tets() -> bool`: no hex, wedge or pyramid. Use these two, never a sum or a per-kind test.

- Pyramids are written to VTK and `export.json` and read back from VTK. Of the solves steady conduction and the
  isotropic elastic solve take them, with its reactions and the stresses (`rumi-fem`; a Tet10 beside them needs
  `shared_edge_rows`): `split_interface`, `merge::drop_regions`, `write_export_modal`, `write_export_series` and
  `rumi-fem`'s tet-only features refuse them by name; the CalculiX deck writer takes them. The mesh checks of `rumi-validate` read them: its six mesh checks and
  `validate_cells` hold a mesh with pyramids as one (shared faces, outward skin, a right-handed corner at each of a
  pyramid's four base corners), while `constrained_delaunay` refuses it. Its tet measures (the dihedral histogram,
  `low_angles`, `folded`) read tets only.

- `VolumeMesh::face_nodes(tag, with_mids) -> Vec<usize>`: the distinct nodes of a boundary tag (triangles and quads), ascending; the
  mid-edge nodes too when `with_mids`. Empty for an unknown tag.

- `VolumeMesh::face_tags() -> Vec<&str>`: the union of `boundary`'s and `boundary_quads`' tags, sorted.

- `merge(a, b) -> Result<VolumeMesh, rumi_core::Error>`: `b`'s nodes, cells, regions, boundary tags (`boundary`, `boundary_quads`, `boundary_mids`) and
  mid-edge nodes appended after `a`'s, `b`'s node ids offset by `a`'s node count; `regions` is rebuilt in ADR-0058's cell order. A boundary
  tag or region name in both meshes is `Error::Failed { what: "merge" }` naming it; so is a mesh whose `regions` is not one per cell
  (the error names the mesh and both counts).

- `merge::weld(a, tag_a, b, tag_b, reach) -> Result<VolumeMesh, rumi_core::Error>` (ADR-0106): `merge` with `b`'s quad face `tag_b`
  joined to `a`'s `tag_a`. Each node of `b`'s face becomes the nearest node of `a`'s, whose position and id are kept; the two tags, now
  interior, are dropped. `Error::Failed { what: "weld" }`, naming both tags, when a tag has no quad or has triangles, the faces differ in
  quads or nodes, a node is over `reach` (a `Length`) from its nearest (the worst distance is named), two take the same node, or the
  quads are not carried onto `a`'s. Moving `b`'s nodes can fold a cell of `b`: the caller runs `rumi-validate`'s checks.

- `merge::drop_regions(mesh, regions) -> Result<VolumeMesh, rumi_core::Error>`: `mesh` without the cells of `regions`, the boundary faces
  only they bound and the nodes only they use (ids renumbered, `tet_mids` and `boundary_mids` with them). Each face a kept cell shared with a
  dropped one is tagged `<kept region>:<dropped region>`, wound outward from the kept cell, with mid-edge nodes when the mesh has them. An
  unknown region, or `regions` not one per cell, is `Error::Failed { what: "drop" }`; a tagged triangle or quad no cell owns (so any
  tagged quad) is `Error::Failed { what: "invalid mesh" }` naming the tag; a mesh with hexes, wedges or pyramids is
  `Error::NotImplemented`.

- `read_msh(text) -> Result<VolumeMesh, Error>`: parses MSH 4.1 ASCII (`$MeshFormat`, `$Entities`, `$Nodes`,
  `$Elements`; other sections skipped). Coordinates are taken as mm. A surface that `$Entities` lists as
  bounding two volumes (a bonded interface) is interior: its triangles are not in `boundary`. Points and lines are skipped; types 2
  (Tri3), 3 and 10 (4- and 9-node quad), 4 (Tet4), 7 and 14 (5- and 14-node pyramid), 9 (Tri6) and 11 (Tet10) are
  read, type 8 (3-node line) is skipped, and any other type is
  `Error::UnsupportedElement`. Type 11 and 9 mid-edge nodes go to `tet_mids` and `boundary_mids` in VTK order
  (Gmsh's tet nodes 8 and 9 swap, `agent_docs/knowledge/11-quirks.md`); an interior surface's type 9 is left
  out like its type 2. A mix of orders (types 4 and 11, 2 and 9 in one tag, a type 11 mesh with a type 2 tag, a
  type 4 mesh with a type 9 tag) is `Error::Parse`. Quads go to `boundary_quads` and pyramids to `pyramids`, both
  cut to their corners at either order; a quad that is a pyramid's base is wound outward from it, and a tet's
  mid-edge node on a pyramid's edge is moved to the middle (ADR-0106). In a file with quads or pyramids the nodes
  nothing then uses are dropped. A pyramid's orientation is not checked here.

- `Error::NonPositiveTet`: a tet (a Tet10's four corners) that `rumi_predicates::orient3d` does not find `Positive`. This is how a
  Gmsh/VTK node-order mismatch fails loudly at read time instead of in a solver.

- `FacePlane { axis, at }` and `Axis` (X, Y, Z): an axis-aligned plane; `contains(&Point3)` is true
  within `rumi_core::tolerance::COINCIDENT`. Solvers use it to select boundary faces.

- `per_region(mesh, map, what) -> Result<Vec<T>, rumi_core::Error>`: the value `map` (keyed by region) gives
  each cell in ADR-0058's order (tets, hexes, wedges, pyramids). Every region with no entry and every key naming no region (a typo) are named
  in one `Error::Failed { what: "material" }`, each once, sorted by name (not mesh order); `what` names the
  values in the message (e.g. `"conductivity"`).

- `write_vtk(mesh, temperature, displacement) -> String`: legacy VTK ASCII `UNSTRUCTURED_GRID`, per cell in ADR-0058's order (tets, hexes,
  wedges, pyramids): Tet4 as `VTK_TETRA` (10), Hex8 as `VTK_HEXAHEDRON` (12), Wedge6 as `VTK_WEDGE` (13), Pyramid5 as `VTK_PYRAMID` (14), in unchanged node order, point data scalar `T_K` and vector `u_mm` when given, no cell
  data. The solvers write it as `result.vtk`; `tools/render` turns it into a PNG.

- `read_vtk(text) -> Result<VolumeMesh, Error>`: reads back the Tet4, Hex8, Wedge6 and Pyramid5 geometry
  `write_vtk` wrote (legacy VTK ASCII `UNSTRUCTURED_GRID`): POINTS read back exactly, CELLS and CELL_TYPES into
  `tets`, `hexes`, `wedges` and `pyramids`; `regions`, `boundary` and the mid-edge tables are empty. Field data
  (`POINT_DATA` or `CELL_DATA`), a cell type other than 10, 12, 13 or 14, or a count that disagrees is
  `Error::Parse`. Unlike `read_msh`, it does not check orientation: no `Error::NonPositiveTet`.

- `write_vtk_surface(mesh) -> String`: legacy VTK ASCII `UNSTRUCTURED_GRID` of a `SurfaceMesh`, Tri3 as
  `VTK_TRIANGLE` (5) in `boundary` map order, `CELL_DATA` scalar `face` = the tag's index among the sorted tags.
  Panics when a triangle indexes past the nodes.

- `write_vtk_cells(mesh, cells) -> String`: the same geometry with a `CELL_DATA` block of named per-cell
  scalars (cells in ADR-0058's order: tets, hexes, wedges, pyramids), one `SCALARS` block per `(name, values)` in order; values are dimensionless `Ratio`s (an angle
  goes in rad and its name says so, e.g. `min_dihedral_rad`). No `CELL_DATA` block when `cells` is empty.
  Panics when a field's length is not the cell count.

- `write_export(mesh, run, upstream, temperature, displacement) -> String`: `export.json` text per ADR-0018:
  per boundary tag (triangles and quads) its node ids (ascending), `xyz_mm`, and `T_K` / `u_mm` when given; frame `step`; the run id
  and upstream chain as strings (no `rumi-jobs` edge). `FieldExport` and `FaceField` are the wire types
  (`serde`, `schemars::JsonSchema`); `schema/export.schema.json` is `schema_for!(FieldExport)`, committed. `FieldExport` rejects a `version` other
  than 1 on deserialise: `export.json version 2; this reader knows 1`.
  Panics when a field's length is not the node count, or when an exported `xyz_mm`, `T_K` or `u_mm` value is
  not finite (JSON has no NaN or Inf), naming the face and field: `export.json: face "glass:top" T_K is NaN`.
  `write_export_modal` and `write_export_series` panic on a mesh with hexes (`does not take hexes`) or pyramids
  (`does not take pyramids`).

- `write_export_fields(mesh, run, upstream, &ExportFields) -> String`: `export.json` with ADR-0062's optional
  keys, as much as `ExportFields::detail` asks. `ExportDetail::Faces` is `write_export`'s text exactly;
  `Stress` adds each face's `region` (the region of the cell it is a face of) and, given `stress`
  (`RegionStress`, the shape of `rumi_fem::nodal_stress`) and `peak_tensile`, each face's `sigma_Pa` and each
  region's `peak_tensile_Pa` and `peak_tensile_node`, and `reactions` (one `SupportForce { kind, index, force }`
  per roller and mount); `Regions` adds each region's `nodes` (every node of its
  cells, mid-edge nodes included), `xyz_mm`, `cells` (`tet4`, `tet10`, `hex8`, `wedge6` or `pyramid5`, global node ids in VTK order) and the
  given fields at those nodes. A face's `region` reads tet, hex, wedge and pyramid faces. `FullExport`, `FullFace`, `RegionField` and `SupportReaction` are its wire types;
  `schema/export-fields.schema.json` is `schema_for!(FullExport)`, committed. `FieldExport` reads every file it
  writes (`version` stays 1). Panics as `write_export` does, and when `stress` lacks a region or a node.

- `split_interface(mesh, a, b) -> Result<(VolumeMesh, Interface), Error>` (roadmap row `interface-layers`,
  ADR-0067): the mesh with region `b`'s own copy of every node of the conformal interface between regions `a` and
  `b` (corners and, on a Tet10 mesh, the interface triangles' mid-edge nodes), appended after the existing nodes in
  ascending order of the node each copies; `b`'s tets, and the boundary triangles (with their `boundary_mids`) that
  `b`'s tets own, use the copies; every other id, tet order, region and tag is unchanged. `Interface` holds the
  node-matched pairs: `a_side[i]` wound counter-clockwise seen from b (right-hand normal from a to b),
  `b_side[i]` its copies node for node, `a_mids`, `b_mids` (Tet10, edges 0-1, 1-2, 2-0; empty on Tet4) and
  `first`, the id of its first copy (the node count it was split from), and `copied` (copy `first + i` copies
  `copied[i]`). `Error::Interface` for an unknown region,
  `a == b`, regions that share no triangle, a third region's tet on an interface node, or regions that also
  touch outside their shared triangles (a node they would still share after the copy, along an edge or at a
  point, where a layer would be pinned). The split mesh has
  coincident nodes, so it passes the checkers region by region, not whole.

- `write_export_series(mesh, run, upstream, times: &[Time], fields: &[&[Temperature]]) -> String`: a transient
  run's `export_series.json` (spec E5-06 item 7): `version` 1, `run`, `upstream`, `frame`, `times_s` and per face
  `{nodes, xyz_mm, T_K_series}`, `T_K_series[i]` the `T_K` `write_export` writes for `fields[i]` (same builder, bit
  for bit). `ExportSeries` and `SeriesFace` are the wire types; `schema/export_series.schema.json` is
  `schema_for!(ExportSeries)`, committed; a `version` other than 1 is rejected on deserialise. Panics as
  `write_export` does, and when `times` and `fields` differ in length.

- `write_export_modal(mesh, run, upstream, &ModalFields) -> String` (roadmap row `modal`, ADR-0066):
  `export.json` version 1 with the top-level `modes` (per mode `frequency_Hz`, `participation`,
  `effective_mass_kg`) and, given `ModalFields::shake` (`ShakeFields`), `base_shake` (`direction`,
  `damping_ratio`, `band_Hz`, `input_rms_m_s2`); per face (the corner nodes `write_export` lists)
  `mode_shapes` and with a shake `u_rms_mm` and `u_mean_rms_mm`. `ModalExport`, `ModalFace`, `ModeRecord`
  and `BaseShakeRecord` are its wire types; `schema/export-modal.schema.json` is `schema_for!(ModalExport)`,
  committed. `FieldExport` and `FullExport` read every file it writes.

- `split_interfaces(mesh, pairs: &[[&str; 2]]) -> Result<(VolumeMesh, Vec<Interface>), Error>` (row
  `interface-layers`): `split_interface` for each pair in turn, each on the mesh the one before left, so the
  copies of a later split come after an earlier one's. `split_records(&interfaces) -> Vec<SplitRecord>`:
  what a run writes of each split (`a`, `b`, `first`, `copied`; serde), and what a later run checks its own split
  against.

## Test

`cargo test -p rumi-mesh`. `reads_one_tet10_msh41` hand-writes a Tet10, Tri6 and line `.msh` to the Gmsh manual's node ordering; `face_nodes_with_and_without_mids` checks the node sets. `reads_quads_and_pyramids_with_straight_shared_edges` hand-writes a pyramid beside a tet at both
orders. The other tests hand-write a one-tet `.msh` and a two-volume one to the Gmsh manual's MSH 4.1 section;
the VTK test compares a one-tet mesh against hand-written legacy VTK text. `per_region_names_every_missing_region` checks a map missing two regions, with two typo keys, fails naming all four. `per_region_names_each_missing_region_once` checks a region appearing twice is named once. `per_region_names_sorted_by_name` pins the whole message for regions not in name order: names come sorted, not in mesh order.
The export tests parse a two-tet
mesh's export back into `FieldExport`, check `version_2_is_rejected`, check a non-finite coordinate or field value panics, and check the committed schema equals `schema_for!(FieldExport)`: after
changing the type, regenerate the schema with `serde_json::to_string_pretty(&schemars::schema_for!(FieldExport))`.
`tests/export_fields.rs` (roadmap row `export-fields`, R13) writes generated meshes and fields at every detail,
reads each file back with both readers and compares every value exactly, and reads the exports recorded in
`fixtures/mirror/export/` with both; `committed_fields_schema_matches_type` holds the second schema to `FullExport`.
`src/interface.rs`'s unit tests (row `interface-layers`): a two-layer Kuhn box, Tet4 and Tet10, splits with exactly the
interface's nodes added, coincident pairs wound from a to b, positive tets, a skin of the tags plus both sides, the
rim tag on both sides, and merges back to the original; each refusal names its cause.
`tests/export_series.rs::time_series_round_trips_every_output_time` (spec E5-06 item 7) writes a series from a hand mesh and checks each time against `write_export`; `the_fixture_is_the_writers_text` holds the committed `tests/export_series.json` (the file phos-core reads) to `write_export_series`'s text; `committed_series_schema_matches_type` holds the schema to `ExportSeries`.
`tests/export_modal.rs` (row `modal`) round-trips a modal export with and without a shake, reads it with
`FieldExport` and `FullExport` (version 1's fields as `write_export` writes them), and checks the committed
modal schema.
