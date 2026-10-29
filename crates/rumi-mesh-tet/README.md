# rumi-mesh-tet

The Delaunay tetrahedralization of a finite point set, made in-house (ADR-0005). Spec E4-06; plan #1220.

Status: every finite set that passes the refusals below is meshed (Bowyer-Watson insertion), degenerate ones
included (cospherical, a point on a facet or edge): ties are broken by `insphere_sos`, ordered by input index.
The tets are Tet4 in one region `delaunay`; the hull is the boundary, under the tag `hull`. The `rumi-validate`
debug hook runs once per call. `TooFewPoints`, `Coincident` and `Coplanar` are returned before insertion.

## Key types

- `tetrahedralize(&[Point3]) -> Result<VolumeMesh, TetError>`: the tetrahedralization of the points as a
  `rumi_mesh::VolumeMesh`.
- `TetError`: `TooFewPoints` (under four points), `Coincident { a, b }` (input indices of two points
  within `COINCIDENT`, found by a hash grid) and `Coplanar` (every point in one plane or line), all returned
  before insertion. `NotImplemented` stays in the enum; `tetrahedralize` no longer returns it.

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
import sys
import gmsh
d = sys.argv[1]
pts = [float(v) for line in open(f"{d}/points.txt") for v in line.split()]
mine = {tuple(sorted(map(int, l.split()))) for l in open(f"{d}/tets.txt")}
gmsh.initialize()
tets, steiner = gmsh.algorithm.tetrahedralize(pts)
gmsh.finalize()
theirs = {tuple(sorted(i - 1 for i in tets[k:k + 4])) for k in range(0, len(tets), 4)}
print(mine == theirs, len(mine), len(theirs), len(steiner))
```

Save it as `compare.py` and run `python3 -I compare.py <out-dir>`. Equal sets and no Steiner points is agreement.

Measured line: not yet measured (the orchestrator records it at the M3 demo, with its date).
Gmsh comparison result: not yet measured.

## Test

`cargo test -p rumi-mesh-tet`.
