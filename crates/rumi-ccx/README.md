# rumi-ccx

Client of the pinned CalculiX 2.23 oracle (ADR-0016; protocol `agent_docs/oracles/calculix.md`, setup
`tools/oracle-calculix/README.md`). CalculiX is GPL and runs only as a subprocess exchanging files
(ADR-0004); a solver crate never depends on this one.

## Key types

- `ThermalCase { fixed, convection, k }` and `StaticCase { t_ref, materials, body_force, rollers, mounts }`:
  owned copies of the inputs of `rumi_thermal::run_steady_meshed` and `rumi_structural::StaticInput`.
- `run_thermal(&VolumeMesh, &ThermalCase, runs_root) -> Result<ThermalResult, Error>` and
  `run_static(&VolumeMesh, &StaticCase, &[Temperature], runs_root) -> Result<StaticResult, Error>`: each
  result holds the `rumi-jobs` run and the nodal values by rumi node id. Both are `Error::NotImplemented`
  until plan #472's C7 (#494).
- `Error`: `CcxUnavailable`, `CcxFailed { status, tail }`, `Dat`, `Io`, `NotImplemented`.

## Test

`cargo test -p rumi-ccx --test cross_check -- --nocapture --ignored`: O4 (the bar) and O5 (the triplet) run
rumi and CalculiX on one mesh and compare T and u within `XCHECK_T` and `XCHECK_U_REL`. They stay
`#[ignore]`d until #495 (C8).
