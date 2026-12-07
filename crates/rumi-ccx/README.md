# rumi-ccx

Client of the pinned CalculiX 2.23 oracle (ADR-0016; protocol `agent_docs/oracles/calculix.md`, setup
`tools/oracle-calculix/README.md`). CalculiX is GPL and runs only as a subprocess exchanging files
(ADR-0004); a solver crate never depends on this one.

## Key types

- `ThermalCase { fixed, convection, k }` and `StaticCase { t_ref, materials, body_force, rollers, mounts }`:
  owned copies of the inputs of `rumi_thermal::run_steady_meshed` and `rumi_structural::StaticInput`.
- `run_thermal(&VolumeMesh, &ThermalCase, runs_root) -> Result<ThermalResult, Error>` and
  `run_static(&VolumeMesh, &StaticCase, &[Temperature], runs_root) -> Result<StaticResult, Error>`: each
  result holds the `rumi-jobs` run (tool `calculix`, version `CCX_VERSION`, holding `job.inp` and `job.dat`)
  and the nodal values by rumi node id. `ccx` is `tools/oracle-calculix/.conda/bin/ccx` when it exists, else
  `ccx` on `PATH`; a version other than `CCX_VERSION` is `Error::CcxUnavailable`. A non-zero exit or an
  `*ERROR` line in stdout is `Error::CcxFailed` with the tail of stdout. `run_thermal` rejects a Tet10 mesh
  (`tet_mids` non-empty) as `Error::Model` before any run is created: rumi's conduction is Tet4 on the
  corners (ADR-0024), so a cross-check would compare elements, not round-off.
- `inp::write_model(&VolumeMesh, &Model) -> Result<String, Error>`: the model blocks of `job.inp` both
  analyses share. `inp::Model` carries what one analysis uses: a thermal run fills `k` and `fixed`, a static
  run `materials` and `constraints` (and `t_ref`). It writes `C3D4` or `C3D10`, `C3D8` for `hexes` and `C3D6`
  for `wedges` (VTK order unchanged), ids over ADR-0058's cell order, one card per kind under the region's `ELSET`.
- `inp::write_step(&VolumeMesh, &Step) -> Result<String, Error>`: the thermal or static step block
  (`inp::Step::Thermal` or `Step::Static`). It follows `write_model`'s blocks and repeats no `*BOUNDARY`.
- `Error`: `CcxUnavailable`, `CcxFailed { status, tail }`, `Dat`, `Model` (a mesh or case that cannot be
  written as a model: a node outside the mesh, a region with no material, a non-finite value, or a Tet10
  mesh for `run_thermal`), `Io`.

## Test

`cargo test -p rumi-ccx --test cross_check -- --nocapture`: O4 (the bar) and O5 (the triplet) run
rumi and CalculiX on one mesh and compare T and u within `XCHECK_T` and `XCHECK_U_REL`. They need Gmsh on `PATH`
and the CalculiX `.conda` env (`CLAUDE.md`, Commands), and fail, never skip, without them.

`cargo test -p rumi-ccx --test hex_cross_check -- --nocapture`: O3 runs rumi and CalculiX on a Hex8 (`C3D8`) and a
Wedge6 (`C3D6`) mesh and compares u within `XCHECK_U_REL`. It needs the CalculiX `.conda` env but not Gmsh, and
fails, never skips, without it.
