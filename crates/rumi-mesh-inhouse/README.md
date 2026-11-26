# rumi-mesh-inhouse

STEP to a Tet4 `VolumeMesh` with the in-house mesher (plan 2470, spec E4-09); it replaces `rumi-mesh-gmsh`
(ADR-0005). A separate crate because the pipeline needs `rumi-step`, `rumi-mesh-surf` and `rumi-jobs`,
which the Delaunay core `rumi-mesh-tet` must not depend on.

Scaffold: nothing is meshed yet.

## Key types

- `Spec { max_edge, import_tolerance }`: what to mesh.
- `mesh_step(step, &Spec, runs_root) -> Result<(Run, VolumeMesh), rumi_core::Error>`: reads `step`
  (a missing file is `Error::Failed { what: "io", .. }` naming the path), then returns
  `Error::NotImplemented`.

## Test

`cargo test -p rumi-mesh-inhouse`
