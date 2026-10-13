# Plan [#572]: Agents

Status: draft
Branch: `plan/572-agents` PR: none yet Depends on: plan [#472] Roadmap: `agent_docs/roadmap.md`, row L

## Problem

R7 needs a fresh agent to finish a thermal-structural run from `docs/agent-guide.md` alone. Today every
step (mesh, thermal, structural) is a Rust library call. An agent has no tool to call, no command to run
and no guide to read. Row L adds MCP tools over the pipeline (E8-01 to E8-03), a CLI that mirrors them
(E8-05), the guide and its contract tests (E8-06), and `inspect_mesh` (E4-03), the tool behind E8-02's
`inspect`.

## Ground truth (2026-10-12)

- Entry points, all synchronous and all writing through `rumi-jobs`:
  - `mesh_step` and `mesh_step_spec` (`crates/rumi-mesh-gmsh/src/lib.rs:132,163`)
  - `open_mesh` (`:269`), which runs every `rumi-validate` check
  - `run_steady_meshed` and `run_steady_with_convection` (`crates/rumi-thermal/src/lib.rs:84,64`). `steady_run_with` is private (`:168`).
  - `run_static_with` (`crates/rumi-structural/src/lib.rs:141`)
- How faces are selected: fixed temperatures by `FacePlane`, mounts and convection by face name.
- No input type derives `Deserialize` or `JsonSchema`. The only `schemars` use is `crates/rumi-mesh/src/export.rs:288` (0.8).
- `rumi-jobs` (`crates/rumi-jobs/src/lib.rs`):
  - `Run::create` and `Run::open` only: no submit, status or cancel.
  - No cache hits: an existing run is rewritten (`:86`).
  - No async anywhere in the workspace.
- `rumi_validate::Report` gives `violations()`, `dihedral_histogram()` and min and max dihedral.
  `write_vtk` (`crates/rumi-mesh/src/vtk.rs:12`) writes no cell data.
- `docs/` does not exist. `check.sh --fast` finds a new crate by its directory, so no script change is needed.
- `deny.toml` allows MIT, Apache-2.0, BSD, ISC and Unicode-3.0.
- `rmcp` 3.5.1 (crates.io, 2026-10-05, Apache-2.0):
  - `rust-version` 1.88. The workspace says 1.85; local rustc is 1.94.
  - Its default features include `server` and `macros`. It re-exports `schemars` 1.x as `rmcp::schemars` (`src/lib.rs:40`), so the workspace's `schemars = "0.8"` can stay.
  - Its `transport::io::stdio()` returns tokio's stdin and stdout, and it does not re-export tokio. A server binary therefore needs `tokio` (1.53.2, MIT) as a direct dependency, with features `rt`, `macros` and `io-std`.
  - `tokio` is not in `[workspace.dependencies]`, and adding a dependency is the user's decision (Decision rights). Escalated before scoping.

## Outcomes (draft, pending the dependency answer)

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `rumi-cli` runs mesh → thermal → structural on `bar.step`. Each step is a `rumi-jobs` run, in a scripted session in the local gate | given `bar.step`, R1's end temperatures and roller supports; when `rumi mesh`, `rumi thermal` and `rumi structural` run in turn, each taking the previous step's run id; then each prints its run id and the structural `nodal.json` has u = αΔT·x | `closed-form` free expansion u = αΔT·x (R1) | `crates/rumi-cli/tests/session.rs::bar_session` |
| O2 | The mesh, thermal and structural MCP servers list their tools with input schemas. A stdio client run gives the run ids the CLI gives | given the O1 inputs; when a client calls each server's tools over stdio; then `tools/list` gives every tool a schema and each call returns the CLI's run id | `property` same inputs, same content-hashed run id (ADR-0010) | `crates/rumi-mcp/tests/stdio.rs::bar_over_mcp` |
| O3 | `inspect_mesh` prints the worst elements, the dihedral histogram and the validate report. It writes dihedral and aspect ratio as VTK cell data | given hand-built tets of known shape; when inspected; then the report and the cell data give their dihedral angles | `closed-form` dihedral angles of a regular tet (arccos 1/3) and a right-corner tet | `crates/rumi-validate/tests/inspect.rs::known_tets` |
| O4 | `docs/agent-guide.md` names every tool, and contract tests hold it to the servers and the CLI | given the guide; when the contract test reads its tool table; then every tool exists in the servers and the CLI, and every listed failure returns its documented error. A fresh agent completes a run from the guide alone | `spec` the guide; `user` the human watches (R7) | `crates/rumi-cli/tests/contract.rs::guide_matches_tools` |

## Non-goals (draft)

- `rumi-mcp-geom`: v1 has no geometry code outside `mesh_step`, which imports and tags in one step. The B-rep core row in v2 adds it.
- Cache hits in `rumi-jobs` (E2-04's reuse): no outcome needs it.
- An HTTP or SSE transport: stdio is enough for an agent on the same machine.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#568] | absorb | the `CLAUDE.md` subprocess boundary and README layout lines, next to the Commands line E8-05 adds (Core, listed) |
| [#514] | absorb | `vtk.rs` header, which E4-03's cell data edits |
| [#525] | absorb | `Index` sites, which the `inspect_mesh` report prints |
| [#94] | related | the tools return run ids and file paths and never serialise `VolumeMesh`, so ADR-0024's `String` regions stand |
| [#530] | related | the tools call `run_static_with`, never `nodal_stress` directly |
| [#302] | related | no measurement shows it is the slowest test on the meshes inspected here |
| [#369] | related | the long-call helper's place is settled by the E8-01 spec; absorb only if that spec lists `crates/rumi-jobs` |
| [#563] | related | the tools wrap the public thermal entry points and leave `steady_run_with` as it is |

## Constraints and assumptions

- Every tool is a thin wrapper over a typed core function (ADR-0008). Its result is a `rumi-jobs` run (ADR-0010).
- E8-01 is `[SPEC]`: a spec work item comes first, and the human approves it on its issue (ADR-0012).

## Decisions

- ADR-0008 (one server per discipline, CLI mirrors every tool), ADR-0010, ADR-0012, ADR-0024.
- Core changes, pending the escalation: `Cargo.toml`
  - `[workspace.dependencies]`: pin `rmcp`, add `tokio`
  - `[workspace.package]`: `rust-version`
  - `members`: the new crates
- `CLAUDE.md` ([#568] and the CLI command).

## Milestones

Drafted after the dependency answer.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |

## Change log

- 2026-10-12 headless: draft published; escalated the `tokio` dependency and the `rust-version` bump that `rmcp` 3.5.1 needs (row: adding a dependency, user).
- 2026-10-13 [#573] (user): tokio

[#302]: https://github.com/ELEOptics/rumi/issues/302
[#369]: https://github.com/ELEOptics/rumi/issues/369
[#472]: https://github.com/ELEOptics/rumi/issues/472
[#514]: https://github.com/ELEOptics/rumi/issues/514
[#525]: https://github.com/ELEOptics/rumi/issues/525
[#530]: https://github.com/ELEOptics/rumi/issues/530
[#563]: https://github.com/ELEOptics/rumi/issues/563
[#568]: https://github.com/ELEOptics/rumi/issues/568
[#572]: https://github.com/ELEOptics/rumi/issues/572
[#573]: https://github.com/ELEOptics/rumi/issues/573
[#94]: https://github.com/ELEOptics/rumi/issues/94
