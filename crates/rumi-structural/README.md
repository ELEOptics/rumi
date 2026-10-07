# rumi-structural

Linear static thermo-elasticity on a Tet4 mesh: a thermal run's nodal temperatures in, nodal displacements
on tagged faces out, written as a provenance run (ADR-0010) whose upstream is the thermal run. Walking
skeleton of plan #4. Depends on `rumi-fem`, `rumi-mesh`, `rumi-mesh-gmsh`, `rumi-jobs`, `rumi-core`; never on `rumi-thermal`.

## Key types
- `run_static(thermal_run, t_ref, materials, body_force, rollers, runs_root) -> Result<RunId, Error>`: `materials`
  is a `&BTreeMap<String, ElasticMaterial>` keyed by region name (the part's STEP name, or `gmsh:<volume tag>`
  for an unnamed part), as `rumi_thermal::run_steady_from_step` takes conductivity; a region with no material,
  or a material for no region, is `Error::Failed`. Thermal
  strain `alpha (T - t_ref)` per region and the uniform body force `body_force` (`[BodyForce; 3]`, N/m³, ρg for gravity;
  a consistent load at every node, `rumi_fem::solve_elastic`) as the loads, each `(FacePlane, Axis)` roller fixing that component of u to zero
  on the faces in the plane. Reads the mesh from the thermal run's upstream mesh run with `rumi_mesh_gmsh::open_mesh` (so regions carry
  `names.json`'s names) and T from the
  thermal run's `nodal.json`; writes `nodal.json` (`id`, `xyz_mm`, `u_mm`) and `fields.json` (per face tag:
  `nodes`, `xyz_mm`, `u_mm`), `stress.json` (per tet, in tet id order: `id`, `region`, `sigma_Pa` (Voigt
  `[xx, yy, zz, xy, yz, zx]`, `rumi_fem::element_stress`), `von_mises_Pa` and `principal_Pa` (ascending); Tet4
  stress is constant per element, so it is not averaged to nodes; a non-finite value is `Error::Failed`, `element stress`; a non-finite u component is `Error::Failed`, `elastic solve`, naming its node and component), `export.json` (ADR-0018: the same per face, with `run`, `upstream` (the thermal
  and mesh runs) and `frame`; `rumi_mesh::write_export`) and `result.vtk` (point data `T_K`, `u_mm`). Run inputs `rollers`, `material`
  and `body_force`; upstream the thermal run.
- `ElasticMaterial`: re-export of `rumi_fem::ElasticMaterial` (`e`, `nu`, `alpha`).
- `FacePlane`, `Axis`: re-exports from `rumi-mesh`. `RunId`: re-export of `rumi_jobs::RunId`.

## Test
`cargo test -p rumi-structural`. The acceptance tests `tests/o2_free_expansion.rs` (plan #4) and
`tests/o4_gravity_column.rs` (plan #25 O4: the bar on three rollers, ν = 0, under b = (0, 0, −ρ|g|), against
the column sag −ρ|g|·(L·z − z²/2)/E) run `rumi-thermal` (a dev-dependency) to make the thermal run, so they need `gmsh` on `PATH`
(`tools/oracle-gmsh/requirements.txt`). `tests/bimaterial_column.rs` (plan #60 O2: the `two_slab.step` `metal` under
`glass` column at uniform ΔT on rollers at the base and all four sides, ν = 0, against the piecewise-linear
u_z with each part at its own α) needs it too, as does `tests/bimaterial_stress.rs` (plan #133 O4: the same set-up,
reading `stress.json` against σ_xx = σ_yy = −EαΔT per part, σ_zz = 0, no shear). Tolerances: `tests/tolerances.rs`.
