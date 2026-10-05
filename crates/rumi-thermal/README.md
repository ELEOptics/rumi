# rumi-thermal

Steady heat conduction on a Tet4 mesh: a STEP part in, nodal temperatures on tagged faces out, written as
a provenance run (ADR-0010). Walking skeleton of plan #4.

## Key types
- `run_steady_from_step(step, mesh_size, fixed, k, q, runs_root) -> Result<RunId, Error>`: mesh with Gmsh,
  fix T on faces picked by plane, solve, write `nodal.json`, `fields.json`, `reactions.json` (provisional
  formats, plan #4 Decisions). A tag is fixed when all its boundary nodes lie in a plane; `reactions.json`
  holds each fixed tag's heat flow into the body (W), a node on several fixed tags split equally among them.
  Run inputs `fixed` and `k`; upstream the mesh run. A non-zero uniform source `q` (`HeatGeneration`)
  returns `Error::NotImplemented` until #31 wires it.
- `FacePlane { axis, at }`: the axis-aligned plane whose boundary faces are selected. `Axis`: X, Y, Z.
  Both are defined in `rumi-mesh` and re-exported here.
- `RunId`: re-export of `rumi_jobs::RunId`, the run's directory name under `runs_root`.

## Test
`cargo test -p rumi-thermal`. Unit tests use a hand-built cube (no Gmsh). The O1 acceptance test `tests/o1_bar_steady.rs`
needs `gmsh` on `PATH` (`tools/oracle-gmsh/requirements.txt`). Tolerances: `tests/tolerances.rs`.
