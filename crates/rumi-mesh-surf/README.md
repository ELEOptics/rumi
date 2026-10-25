# rumi-mesh-surf

The surface mesher: a watertight triangle surface of a `rumi-brep` solid, made in-house (ADR-0005), edge-first:
every B-rep edge is sampled once and every face is triangulated in its own (u, v) plane with those samples as
fixed boundary nodes. Spec `agent_docs/specs/E4-05-surface-mesher.md`. Plan #1077.

Status: walking skeleton. `mesh` returns `Error::NotImplemented`; the meshing lands in M2 and M3 of the plan.

## Key types

- `Params { chord: DistTol, angle: AngTol, max_points_per_face: usize }`: the largest distance from the true
  surface to a triangle, the largest angle between normals at two corners of one triangle, and the insertion
  budget of one face. `Params::default()` is `MESH_CHORD` (0.01 mm) and `MESH_ANGLE` (0.3 rad), both in
  `rumi_core::tolerance`, and `DEFAULT_FACE_BUDGET` (100 000 points, in this crate).
- `mesh(brep, solid, &Params) -> Result<SurfaceMesh, Error>`: the surface of one solid, triangles by face tag
  (`rumi_mesh::SurfaceMesh`).

## Test

`cargo test -p rumi-mesh-surf`. The O2 test is ignored until #1088 unskips it (`-- --include-ignored`).
Example: `cargo run -p rumi-mesh-surf --example mesh_fixture -- fixtures/step/bar.step target/bar-surf.vtk`
reads the STEP, meshes each solid and writes the VTK (`rumi_mesh::write_vtk_surface`).
