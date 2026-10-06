# rumi-thermal

Steady heat conduction on a Tet4 mesh: a STEP part in, nodal temperatures on tagged faces out, written as
a provenance run (ADR-0010). Walking skeleton of plan #4.

## Key types
- `run_steady_from_step(step, mesh_size, fixed, k, q, runs_root) -> Result<RunId, Error>`: mesh with Gmsh,
  fix T on faces picked by plane, solve, write `nodal.json`, `fields.json`, `reactions.json` (provisional
  formats, plan #4 Decisions), `export.json` (ADR-0018: per face tag `nodes`, `xyz_mm`, `T_K`, with `run`,
  `upstream` and `frame`; `rumi_mesh::write_export`) and `result.vtk` (point data `T_K`). A tag is fixed when all its boundary nodes lie in a plane; `reactions.json`
  holds each fixed tag's heat flow into the body (W), a node on several fixed tags split equally among them.
  `k` is a `&BTreeMap<String, Conductivity>` keyed by region (`VolumeMesh::regions`: the STEP part name, e.g.
  `metal`, else `gmsh:<volume tag>`, so a one-part STEP is `{"gmsh:1": k}`); a region with no entry is
  `Error::Failed` naming it, never a default. Run inputs `fixed`, `k` and `q`; upstream the mesh run. The uniform source `q` (`HeatGeneration`, W/m³) is
  applied at every node as a consistent load (`rumi_fem::solve_conduction`), so the reactions include the heat
  generated.
- `FacePlane { axis, at }`: the axis-aligned plane whose boundary faces are selected. `Axis`: X, Y, Z.
  Both are defined in `rumi-mesh` and re-exported here.
- `RunId`: re-export of `rumi_jobs::RunId`, the run's directory name under `runs_root`.

## Test
`cargo test -p rumi-thermal`. Unit tests use a hand-built cube (no Gmsh). The acceptance tests `tests/o1_bar_steady.rs` (plan #4)
and `tests/o2_rod_generation.rs` (plan #25 O2: uniform `q`, both ends at 300 K, the parabola q·z·(L − z)/(2k)),
and `tests/two_slab.rs` (plan #60 O1: `metal` under `glass`, series conduction through a composite wall),
need `gmsh` on `PATH` (`tools/oracle-gmsh/requirements.txt`). Tolerances: `tests/tolerances.rs`.
