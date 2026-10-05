# rumi-structural

Linear static thermo-elasticity on a Tet4 mesh: a thermal run's nodal temperatures in, nodal displacements
on tagged faces out, written as a provenance run (ADR-0010) whose upstream is the thermal run. Walking
skeleton of plan #4. Depends on `rumi-fem`, `rumi-mesh`, `rumi-jobs`, `rumi-core`; never on `rumi-thermal`.

## Key types
- `run_static(thermal_run, t_ref, e, nu, alpha, body_force, rollers, runs_root) -> Result<RunId, Error>`: thermal
  strain `alpha (T - t_ref)` and the uniform body force `body_force` (`[BodyForce; 3]`, N/m³, ρg for gravity;
  a consistent load at every node, `rumi_fem::solve_elastic`) as the loads, each `(FacePlane, Axis)` roller fixing that component of u to zero
  on the faces in the plane. Reads the mesh from the thermal run's upstream run's `mesh.msh` and T from the
  thermal run's `nodal.json`; writes `nodal.json` (`id`, `xyz_mm`, `u_mm`) and `fields.json` (per face tag:
  `nodes`, `xyz_mm`, `u_mm`) and `result.vtk` (point data `T_K`, `u_mm`). Run inputs `rollers`, `material`
  and `body_force`; upstream the thermal run.
- `FacePlane`, `Axis`: re-exports from `rumi-mesh`. `RunId`: re-export of `rumi_jobs::RunId`.

## Test
`cargo test -p rumi-structural`. The acceptance tests `tests/o2_free_expansion.rs` (plan #4) and
`tests/o4_gravity_column.rs` (plan #25 O4: the bar on three rollers, ν = 0, under b = (0, 0, −ρ|g|), against
the column sag −ρ|g|·(L·z − z²/2)/E) run `rumi-thermal` (a dev-dependency) to make the thermal run, so they need `gmsh` on `PATH`
(`tools/oracle-gmsh/requirements.txt`). Tolerances: `tests/tolerances.rs`.
