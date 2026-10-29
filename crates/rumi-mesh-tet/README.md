# rumi-mesh-tet

The Delaunay tetrahedralization of a finite point set, made in-house (ADR-0005). Spec E4-06; plan #1220.

Status: sets in general position are meshed (Bowyer-Watson insertion). The tets are Tet4 in one region
`delaunay`; the hull is the boundary, under the tag `hull`. The `rumi-validate` debug hook runs once per
call. `TooFewPoints` and `Coplanar` (a coplanar first four points) are returned. `Coincident` and degenerate sets
(cospherical, collinear, a point on a facet) are M3's of plan #1220.

## Key types

- `tetrahedralize(&[Point3]) -> Result<VolumeMesh, TetError>`: the tetrahedralization of the points as a
  `rumi_mesh::VolumeMesh`.
- `TetError`: `TooFewPoints` (under four points), `Coplanar` (the first four points have no volume), and
  `Coincident { a, b }` (input indices of two points within `COINCIDENT`), which `tetrahedralize` does not yet
  return (M3). `NotImplemented` stays in the enum; `tetrahedralize` no longer returns it.

## Throughput and the Gmsh comparison

`cargo run --release -p rumi-mesh-tet --example random_points -- <n> <seed> <out-dir>` meshes `n` uniform random
points in a 50 mm cube and prints `points <n> tets <m> seconds <s> tets/min <r>` (the seconds cover
`tetrahedralize` only). It writes `points.txt` (one `x y z` per line) and `tets.txt` (four 0-based point indices
per line) to `<out-dir>`.

The manual cross-check against Gmsh 4.15.2 (not gated), from the repo root, with the pinned venv first on `PATH`
(`tools/oracle-gmsh/README.md`): read `points.txt`, call `gmsh.algorithm.tetrahedralize(coordinates)` with the
coordinates as concatenated `x, y, z` triplets (it returns 1-based point indices), and compare both tet lists as
sets of sorted quadruples:

```python
import gmsh
pts = [float(v) for line in open(f"{d}/points.txt") for v in line.split()]
mine = {tuple(sorted(map(int, l.split()))) for l in open(f"{d}/tets.txt")}
gmsh.initialize()
tets, steiner = gmsh.algorithm.tetrahedralize(pts)
gmsh.finalize()
theirs = {tuple(sorted(i - 1 for i in tets[k:k + 4])) for k in range(0, len(tets), 4)}
print(mine == theirs, len(mine), len(theirs), len(steiner))
```

Run it with `python3 -I`. Equal sets and no Steiner points is agreement.

Measured line: not yet measured (the orchestrator records it at the M3 demo, with its date).
Gmsh comparison result: not yet measured.

## Test

`cargo test -p rumi-mesh-tet`.
