# rumi-mesh-inhouse

STEP to a Tet4 `VolumeMesh` with the in-house mesher (plan 2470, spec E4-09); it replaces `rumi-mesh-gmsh`
(ADR-0005). A separate crate because the pipeline needs `rumi-step`, `rumi-mesh-surf` and `rumi-jobs`,
which the Delaunay core `rumi-mesh-tet` must not depend on.

One solid per model. More than one solid is `Error::NotImplemented` until the M2 assembly item.

## Key types

- `Spec { max_edge, import_tolerance }`: what to mesh.
- `mesh_solids(&StepModel, &Spec) -> Result<VolumeMesh, rumi_core::Error>`: meshes the one solid: the sized surface
  (`max_edge` h, `min_angle` 20 degrees), `recover`, `refine_frozen`, `improve`, then every `Check::ALL`. The region
  is the product name, face tags are `brep:<i>`. Two or more solids is `Error::NotImplemented`. Before the checks it
  compares the boundary with the surface: the mesh's first nodes must be `recover`'s, bit for bit (they may differ
  from the surface's by up to `PLANAR_SNAP`, which `recover` snaps by design), and each tag's triangles must be the
  surface's, by node id and winding, with one exception: the triangles lost and gained of a tag may pair off two for two,
  each pair the same four nodes and the same directed outline edges, as a wall quad carrying its other diagonal (spec
  E4-09); else `Error::Failed { what: "boundary", .. }`.
- `mesh_step(step, &Spec, runs_root) -> Result<(Run, VolumeMesh), rumi_core::Error>`: reads `step` with the spec's
  import tolerance (a missing file is `Error::Failed { what: "io", .. }` naming the path), refuses a
  `<stem>.faces.json` or `<stem>.heal.json` beside it (`what: "sidecar"`, naming the file), meshes, and writes
  `input.step`, `params.json` and `mesh.vtk` into a `rumi-jobs` run (tool `inhouse`).
- `interface::overlay(&[SurfaceMesh], max_edge) -> Result<Overlaid, rumi_core::Error>`: for planar faces of two
  meshes that are coplanar with opposite normals (axis-aligned faces within `COINCIDENT` are first projected onto one
  coordinate, the lower mesh's, each node moving on that axis only and by at most `COINCIDENT`; other planes must be
  exactly coplanar by `orient3d`, a tilted near pair is unbonded), identical loops give the second face the first's
  triangles reversed; nested loops get one spade CDT of both faces' boundary edges (20 degree limit, the h area bound),
  split back by region on an axis-aligned plane. `Overlaid { meshes, bonds }`, `Bond { a, b, shared }`. A shared edge
  with different nodes, crossing boundaries, a face meeting two faces (or a node projected to two coordinates) or a nested plane off the axes is
  `NotImplemented`; an overlaid triangle under 20 degrees or the point budget run out is `Failed`, naming the faces.
  A projection or overlay that makes a mesh fail `Check::SURFACE` when it passed before is `Failed`
  (`what: "mesh-inhouse overlay"`), naming the mesh and the step; an input that never passed is not blamed.
  A pair of coplanar, opposite-normal faces whose interiors do not overlap (they only touch at common nodes or along
  identical edges, or only their bounding boxes meet) is not a bond: no triangles change and it is not in `bonds`.
  A node inside the other face's edge is still the `NotImplemented` above (a shared edge with different nodes).

## Test

`cargo test -p rumi-mesh-inhouse`
