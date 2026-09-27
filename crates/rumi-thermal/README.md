# rumi-thermal

Steady heat conduction on a Tet4 mesh: a STEP part in, nodal temperatures on tagged faces out, written as
a provenance run (ADR-0010). Walking skeleton of plan #4; the entry point returns `Error::NotImplemented`
until #13.

## Key types
- `run_steady_from_step(step, mesh_size, fixed, k, runs_root) -> Result<RunId, Error>`: mesh with Gmsh,
  fix T on faces picked by plane, solve, write `nodal.json`, `fields.json`, `reactions.json` (provisional
  formats, plan #4 Decisions).
- `FacePlane { axis, at }`: the axis-aligned plane whose boundary faces are selected. `Axis`: X, Y, Z.
- `RunId`: the run's directory name under `runs_root`.

## Test
`cargo test -p rumi-thermal`. The O1 acceptance test `tests/o1_bar_steady.rs` is ignored until #13; it
needs `gmsh` on `PATH` (`tools/oracle-gmsh/requirements.txt`). Tolerances: `tests/tolerances.rs`.
