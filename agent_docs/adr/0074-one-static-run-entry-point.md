# ADR-0074: One static run entry point, `run_static(thermal_run, input, options, runs_root)`

Status: accepted (2026-12-09, by the user, the second interview on the PR's open questions: "Fold run entry points")
Date: 2026-12-09

Branch `engines/lane` of the engines programme (rumi v1.2). Changes `rumi-structural`'s public API (Core: a breaking
change). Changes the calls in committed tests, not what any of them asserts (ADR-0011; the `tests-changed-approved`
label is on PR [#3039]).

## Context

`rumi-structural` grew one public function per feature, each kept so that no earlier signature changed: `run_static`
(the first, taking `t_ref`, materials, a body force and rollers loose), `run_static_with` (mounts and nodal stress, in a
`StaticInput`), `run_static_exporting` (ADR-0062), `run_static_opts` (pressure and gravity, in a `StaticOptions`),
`run_static_general` (ADR-0065), `run_static_bonded` (ADR-0067), and each again as `run_static_on_mesh*` for a mesh
the caller opened by its own mesher: eleven entry points onto one private `static_run`. Review rounds of
`loads-by-face` and `interface-layers` carried "fold them at the next breaking change". No file of phos-core
(`phos-core-engines-wt`, read 2026-12-09) calls any of them: phos-core and Phos run rumi through its requests.

## Decision

1. **One function**, `run_static(thermal_run: &RunId, input: &StaticInput, options: &StaticOptions, runs_root: &Path)`.
   The other ten are removed.
2. **`StaticOptions` holds every optional input**, each defaulting to the run the old function without it made:
   `export` (`ExportDetail::Faces`), `pressure` (none), `gravity` (none), `general` (`None`: every region
   isotropic), `bonds` (none) and `mesh` (`None`: the thermal run's mesh read with `rumi_mesh_gmsh::open_mesh`;
   `Some` is the caller's opened mesh, as the `_on_mesh` forms took it).
3. **Runs are unchanged.** A run's inputs, id and files depend on the values, not on which function was called, so
   every old call has its new form with the same run; the tests that compared two entry points
   (`run_static_on_mesh_is_run_static_with` and the like) now compare a run with and without `mesh`.

Considered: keeping `run_static_with` and `run_static_on_mesh` as the two common forms (fewer call sites change, but
two ways to make one run stay); `mesh` as a separate argument (a second function or an `Option` every caller passes).

## Consequences

- Callers outside the workspace move to `run_static` with a `StaticOptions`; none is known.
- The docs that named the old functions (`README.md`, the READMEs of `rumi-structural`, `rumi-mcp`, `rumi-fem` and `rumi-ccx`, spec E8-01, and the rustdoc and test comments) name
  `run_static` and the option; earlier ADRs keep the names they were written with.

[#3039]: https://github.com/ELEOptics/rumi/issues/3039
