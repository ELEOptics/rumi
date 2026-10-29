# rumi-mesh-tet

The Delaunay tetrahedralization of a finite point set, made in-house (ADR-0005). Spec E4-06; plan #1220.

Status: skeleton. `tetrahedralize` returns `TetError::NotImplemented`; no algorithm yet.

## Key types

- `tetrahedralize(&[Point3]) -> Result<VolumeMesh, TetError>`: the tetrahedralization of the points as a
  `rumi_mesh::VolumeMesh`.
- `TetError`: `TooFewPoints` (under four points), `Coincident { a, b }` (input indices of two points within
  `COINCIDENT`), `Coplanar` (no volume), `NotImplemented`.

## Test

`cargo test -p rumi-mesh-tet`.
