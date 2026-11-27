# rumi-mesh-inhouse

STEP to a Tet4 `VolumeMesh` with the in-house mesher (plan 2470, spec E4-09); it replaces `rumi-mesh-gmsh`
(ADR-0005). A separate crate because the pipeline needs `rumi-step`, `rumi-mesh-surf` and `rumi-jobs`,
which the Delaunay core `rumi-mesh-tet` must not depend on.

One solid per model. More than one solid is `Error::NotImplemented` until the M2 assembly item.

## Key types

- `Spec { max_edge, import_tolerance }`: what to mesh.
- `mesh_solids(&StepModel, &Spec) -> Result<VolumeMesh, rumi_core::Error>`: meshes the one solid: the sized surface
  (`max_edge` h, `min_angle` 20 degrees), `recover`, `refine_frozen`, `improve`, then every `Check::ALL`. The region
  is the product name, face tags are `brep:<i>`. Two or more solids is `Error::NotImplemented`.
- `mesh_step(step, &Spec, runs_root) -> Result<(Run, VolumeMesh), rumi_core::Error>`: reads `step` with the spec's
  import tolerance (a missing file is `Error::Failed { what: "io", .. }` naming the path), refuses a
  `<stem>.faces.json` or `<stem>.heal.json` beside it (`what: "sidecar"`, naming the file), meshes, and writes
  `input.step`, `params.json` and `mesh.vtk` into a `rumi-jobs` run (tool `inhouse`).

## Test

`cargo test -p rumi-mesh-inhouse`
