# rumi-structural

Linear static thermo-elasticity on a Tet4 mesh: a thermal run's nodal temperatures in, nodal displacements
on tagged faces out, written as a provenance run (ADR-0010) whose upstream is the thermal run. Walking
skeleton of plan #4. Depends on `rumi-fem`, `rumi-mesh`, `rumi-jobs`, `rumi-core`; never on `rumi-thermal`.

## Key types
- `run_static(thermal_run, t_ref, e, nu, alpha, rollers, runs_root) -> Result<RunId, Error>`: thermal
  strain `alpha (T - t_ref)` as the load, each `(FacePlane, Axis)` roller fixing that component of u to zero
  on the faces in the plane. Reads the mesh from the thermal run's upstream run's `mesh.msh` and T from the
  thermal run's `nodal.json`; writes `nodal.json` (`id`, `xyz_mm`, `u_mm`) and `fields.json` (per face tag:
  `nodes`, `xyz_mm`, `u_mm`).
- `FacePlane`, `Axis`: re-exports from `rumi-mesh`. `RunId`: re-export of `rumi_jobs::RunId`.

## Test
`cargo test -p rumi-structural`. The O2 acceptance test `tests/o2_free_expansion.rs`
runs `rumi-thermal` (a dev-dependency) to make the uniform-ΔT thermal run, so it needs `gmsh` on `PATH`
(`tools/oracle-gmsh/requirements.txt`). Tolerances: `tests/tolerances.rs`.
