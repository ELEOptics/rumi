# rumi-mesh-tet

The Delaunay tetrahedralization of a finite point set, made in-house (ADR-0005). Spec E4-06; plan #1220.

Status: sets in general position are meshed (Bowyer-Watson insertion). The tets are Tet4 in one region
`tet:delaunay`; the hull is the boundary, under the tag `tet:hull`. The `rumi-validate` debug hook runs once per
call. `TooFewPoints` and `Coplanar` (a coplanar first four points) are returned. `Coincident` and degenerate sets
(cospherical, collinear, a point on a facet) are M3's of plan #1220.

## Key types

- `tetrahedralize(&[Point3]) -> Result<VolumeMesh, TetError>`: the tetrahedralization of the points as a
  `rumi_mesh::VolumeMesh`.
- `TetError`: `TooFewPoints` (under four points), `Coplanar` (the first four points have no volume), and
  `Coincident { a, b }` (input indices of two points within `COINCIDENT`), which `tetrahedralize` does not yet
  return (M3). `NotImplemented` stays in the enum; `tetrahedralize` no longer returns it.

## Test

`cargo test -p rumi-mesh-tet`.
