# rumi-structural

Linear static thermo-elasticity on a Tet4 mesh: a thermal run's nodal temperatures in, nodal displacements
on tagged faces out, written as a provenance run (ADR-0010) whose upstream is the thermal run. Walking
skeleton of plan #4. Depends on `rumi-mesh`, `rumi-jobs`, `rumi-core`; never on `rumi-thermal`.

## Key types
- `run_static(thermal_run, t_ref, e, nu, alpha, rollers, runs_root) -> Result<RunId, Error>`: thermal
  strain `alpha (T - t_ref)` as the load, each `(FacePlane, Axis)` roller fixing that component of u to zero
  on the faces in the plane. Returns `Error::NotImplemented` until #16.
- `FacePlane`, `Axis`: re-exports from `rumi-mesh`. `RunId`: re-export of `rumi_jobs::RunId`.

## Test
`cargo test -p rumi-structural`. The O2 acceptance test `tests/o2_free_expansion.rs` (ignored until #16)
runs `rumi-thermal` (a dev-dependency) to make the uniform-ΔT thermal run, so it needs `gmsh` on `PATH`
(`tools/oracle-gmsh/requirements.txt`). Tolerances: `tests/tolerances.rs`.
