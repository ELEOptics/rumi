# Plan [#572]: Agents

Status: done 2026-10-13
Branch: `plan/572-agents` PR: [#586] Depends on: plan [#472] Roadmap: `agent_docs/roadmap.md`, row L

## Problem

R7 needs a fresh agent to finish a thermal-structural run from `docs/agent-guide.md` alone. Today every
step (mesh, thermal, structural) is a Rust library call. An agent has no tool to call, no command to run
and no guide to read. Row L adds MCP tools over the pipeline (E8-01 to E8-03), a CLI that mirrors them
(E8-05), the guide and its contract tests (E8-06), and `inspect_mesh` (E4-03), the tool behind E8-02's
`inspect`.

## Ground truth (2026-10-13)

- Entry points, all synchronous and all writing through `rumi-jobs`:
  - `mesh_step` and `mesh_step_spec` (`crates/rumi-mesh-gmsh/src/lib.rs:132,163`)
  - `open_mesh` (`:269`), which runs every `rumi-validate` check
  - `run_steady_meshed` and `run_steady_with_convection` (`crates/rumi-thermal/src/lib.rs:84,64`). `steady_run_with` is private (`:168`).
    Both take the STEP and a `MeshSpec` and mesh it themselves through `mesh_step_spec`, so the mesh run is
    their upstream and has the id a separate mesh call with the same STEP and spec gets (ADR-0010).
  - `run_static_with(thermal_run, &StaticInput, runs_root)` (`crates/rumi-structural/src/lib.rs:141`);
    `StaticInput` holds `t_ref`, materials by region, body force, rollers, mounts and `nodal_stress` (`:36`).
- How faces are selected: fixed temperatures and rollers by `FacePlane`, mounts and convection by face name.
- No input type derives `Deserialize` or `JsonSchema`. The only `schemars` use is `crates/rumi-mesh/src/export.rs:288` (0.8).
- `rumi-jobs` (`crates/rumi-jobs/src/lib.rs`):
  - `Run::create` and `Run::open` only: no submit, status or cancel (ADR-0008 asks for them on long calls).
  - No cache hits: an existing run is rewritten (`:86`).
  - No async anywhere in the workspace.
- `rumi_validate::Report` gives `violations()`, `dihedral_histogram()` and min and max dihedral; the per-tet
  dihedrals are computed in `crates/rumi-validate/src/quality.rs:46` (private). No aspect ratio exists.
- `write_vtk` (`crates/rumi-mesh/src/vtk.rs:12`) writes no cell data; `tools/render/render.py` reads point data only.
- The bar free-expansion run in code: `crates/rumi-structural/tests/o2_free_expansion.rs` (both ends at
  T0 + ΔT, three rollers, region `gmsh:1`).
- `docs/` does not exist. `check.sh --fast` finds a new crate by its directory, so no script change is needed.
- `deny.toml` allows MIT, Apache-2.0, BSD, ISC and Unicode-3.0.
- `rmcp` 3.5.1 (crates.io, 2026-10-05, Apache-2.0):
  - `rust-version` 1.88. The workspace says 1.85; local rustc is 1.94.
  - Its default features include `server` and `macros`. It re-exports `schemars` 1.x as `rmcp::schemars` (`src/lib.rs:40`), so the workspace's `schemars = "0.8"` can stay.
  - Its `transport::io::stdio()` returns tokio's stdin and stdout, and it does not re-export tokio. A server binary therefore needs `tokio` (1.53.2, MIT) as a direct dependency, with features `rt`, `macros` and `io-std`.
  - `tokio` added and `rust-version` raised to 1.88 by the user's answer on [#573].
- No argument-parsing crate in the workspace (`clap` would be a new dependency).

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `rumi` (crate `rumi-cli`) runs mesh → thermal → structural on `bar.step`, each step a `rumi-jobs` run, in a scripted session in the local gate | given `bar.step`, both ends at T0 + ΔT and three rollers (as `o2_free_expansion.rs`) as request JSON files; when `rumi mesh`, `rumi thermal_steady` and `rumi structural_static` run in turn; then each prints a run id, the thermal manifest's upstream holds the mesh run id, the structural request takes the thermal run id, and the structural `nodal.json` has u = αΔT·x at every node | `closed-form` free expansion u = αΔT·x (R1) | `crates/rumi-cli/tests/session.rs::bar_session` |
| O2 | The mesh, thermal and structural MCP servers list their tools with input schemas over stdio, and a client run gives the run ids the CLI gives | given the O1 request files; when an `rmcp` client spawns each server and calls its tools, directly and through `submit`, `status` and `result`; then `tools/list` gives every tool an input schema and each result is the CLI's run id for the same request | `property` same inputs, same content-hashed run id (ADR-0010) | `crates/rumi-mcp/tests/stdio.rs::bar_over_mcp` |
| O3 | `inspect` prints the worst elements, the dihedral histogram and the validate report of a mesh run, and writes per-tet dihedral and aspect ratio as VTK cell data | given a regular tet and a right-corner tet built in the test; when inspected; then the per-tet values and the report give their dihedral angles and the regular tet's aspect ratio is 1 (the VTK cell data is checked by M3's tool item) | `closed-form` regular tet: six dihedrals arccos(1/3); right-corner tet (0,0,0),(1,0,0),(0,1,0),(0,0,1): three 90° and three arccos(1/√3) | `crates/rumi-validate/tests/inspect.rs::known_tets` |
| O4 | `docs/agent-guide.md` names every tool, and contract tests hold it to the servers and the CLI; a fresh agent completes a run from the guide alone | given the guide; when the contract test reads its tool and error tables; then every tool exists in `rumi-mcp`'s tool table (the one `rumi tools` and the three servers' `tools/list` read; O2 proves the servers list it over stdio) and in `rumi tools`' output, and every listed failure (missing STEP, unknown face name, unknown region) makes `rumi` print its documented error kind. Then the human watches a fresh agent run (R7) | `spec` the guide; `user` the human watches (R7) | `crates/rumi-cli/tests/contract.rs::guide_matches_tools` |

## Non-goals

- `rumi-mcp-geom`: v1 has no geometry code outside `mesh_step`, which imports and tags in one step. The B-rep core row in v2 adds it.
- Cache hits in `rumi-jobs` (E2-04's reuse): no outcome needs it. A repeated call rewrites the same run directory.
- An HTTP or SSE transport: stdio is enough for an agent on the same machine.
- `render.py` drawing cell data: an agent reads the text report; the cell data opens in ParaView. Next plan that touches `tools/render/`.
- A CLI job queue: `rumi` runs each tool to completion in its process; `status`, `result` and `cancel` are MCP-only, where the server process outlives a call.
- Cancelling a solve mid-way: no solver has a cancellation point. `cancel` drops the job; the thread finishes and its run directory stays valid.
- E4-03's "cell data that `tools/render/render.py` draws": E4-03 lands without the render part; the plan's last commit notes it on the roadmap's E4-03 row.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#568] | absorb | reuse as M4's `CLAUDE.md` and `README.md` item, beside the Commands line E8-05 adds (Core, listed) |
| [#514] | absorb | `vtk.rs` header, rewritten by M3's cell-data item |
| [#525] | absorb | reuse as M3's `Index` sites item: the `inspect` report prints those sites |
| [#94] | related | the tools return run ids and file paths and never serialise `VolumeMesh`, so ADR-0024's `String` regions stand |
| [#530] | related | the tools call `run_static_with`, never `nodal_stress` directly |
| [#302] | related | no measurement shows it is the slowest test on the meshes inspected here |
| [#369] | absorb | reuse as M2's guard item: the long-call helper lives in `rumi-jobs` (row L: absorb if it lists `crates/rumi-jobs`); `scripts/tests/no-temp-dir-roots.test.sh` is Core, listed |
| [#563] | related | the tools wrap the public thermal entry points and leave `steady_run_with` as it is |

## Constraints and assumptions

- Every tool is a thin wrapper over a typed core function (ADR-0008). Its result is a `rumi-jobs` run (ADR-0010).
- E8-01 is `[SPEC]`: its spec item comes first and the human approves it on its issue (ADR-0012). The spec
  fixes the tool names, request fields with units, error kinds, the job lifecycle and the CLI invocation;
  M1's later items and everything after run `After` it.
- Request types are new DTOs in `rumi-mcp` (`serde` plus `rmcp::schemars`) that convert to the core types,
  so no core or phos-consumed type gains a derive. Units sit in field names (`at_mm`, `t_k`), as `nodal.json` does.
- The CLI takes the same JSON the MCP tool takes: `rumi <tool> <request.json> [--runs <dir>]`. One schema
  per tool for both, and no argument-parsing dependency.
- `rumi-mcp`'s lib holds one tool table (name, description, schema, call). `rumi` dispatches over it and
  `rumi tools` prints it, so a new tool never edits `main.rs`; the servers' routers wrap the same calls.
- Every discipline tool is synchronous and returns its run id, in the CLI and over MCP. Each server also
  has `submit {tool, request}` → job id, `status`, `result` and `cancel` for long calls (ADR-0008); the
  spec fixes the names.
- `rmcp` features are written out: `server`, `macros` and `transport-io` for the servers (`transport-io` is
  not a default), `client` and `transport-child-process` as `rumi-mcp`'s dev-dependency. Servers run on
  `#[tokio::main(flavor = "current_thread")]`, so tokio needs no `rt-multi-thread`.
- A crate quirk a worker finds (rmcp's features, its `schemars` re-export, MSRV) goes in
  `agent_docs/knowledge/11-quirks.md` in the same item (`CLAUDE.md`, Workflow).
- Tests that mesh need Gmsh on `PATH` and fail without it (`CLAUDE.md`). The session runs `bar.step` at
  5 mm, as `o2_free_expansion.rs` does, so the gate gains seconds, not minutes.

## Decisions

- ADR-0008 (one server per discipline, CLI mirrors every tool, long calls through submit, status, result
  and cancel), ADR-0009, ADR-0010, ADR-0012, ADR-0021, ADR-0024. No new ADR: the spec item records the tool contract.
- The long-call job table sits in `rumi-jobs`, as ADR-0008 and row L say, as an in-process table keyed by
  a `JobId`: the run id exists only once the core call hashes its inputs, so a job is not a run directory.
- Core changes (approved with the plan):
  - `Cargo.toml` `[workspace.dependencies]`: pin `rmcp = "3.5.1"`, add `tokio` 1 (`rt`, `macros`, `io-std`); `[workspace.package]` `rust-version = "1.88"`; `members`: `crates/rumi-mcp`, `crates/rumi-cli`.
  - `scripts/tests/no-temp-dir-roots.test.sh` ([#369]).
  - `CLAUDE.md`: a Commands line for `rumi` and the MCP servers; the Subprocess boundary names CalculiX ([#568]).
  - Additive public API in `rumi-mesh` (VTK cell data) and `rumi-validate` (`inspect`): nothing phos-core calls changes.

## Milestones

### M1: CLI session on the bar ✅ done 2026-10-13 GitHub: `P572 M1: CLI session on the bar`

Demo: `scripts/check.sh` runs `bar_session`; by hand, `rumi mesh mesh.json --runs runs/` prints a run id, and
`rumi thermal_steady` and `rumi structural_static` chain onto it. Proves: O1

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#574] | E8-01 spec: tools, request fields with units, error kinds, job lifecycle, CLI invocation | forced (ADR-0012: E8-01 is `[SPEC]`; the human approves it on the issue) | `agent_docs/specs/E8-01-mcp-tools.md` | none (spec) | none |
| [#588] | Collapse `rumi-mesh-gmsh`'s two nested `if`s for clippy at MSRV 1.88 (CR [#587]) | clippy's let-chain suggestion, because `rust-version` 1.88 turns on `collapsible_if` in edition 2024; considered allowing the lint workspace-wide, ruled out: a lint-config change to hide a two-line fix | `crates/rumi-mesh-gmsh/src/lib.rs` | none (refactor; clippy at 1.88 is the red) | none |
| [#575] | Workspace and crate skeletons; O1 acceptance test skipped | forced (`workflow.md`, TDD: the first item writes them skipped; Core `Cargo.toml` lines listed above; rmcp 3.5.1 needs 1.88, [#573]) | `Cargo.toml`, `crates/rumi-mcp/Cargo.toml` (+ `src/lib.rs`, `README.md`), `crates/rumi-cli/Cargo.toml` (+ `src/main.rs`, `README.md`), `crates/rumi-cli/tests/session.rs`, `agent_docs/knowledge/11-quirks.md` | `crates/rumi-cli/tests/session.rs::bar_session` (ignored) | [#588] |
| [#576] | `mesh` and `thermal_steady` requests and tool functions | DTOs converting to `MeshSpec`, `FacePlane`, `Convection` and the conductivity map, calling `mesh_step_spec` and `run_steady_meshed`, registered in the tool table, because no core type gains a derive (ADR-0009 newtypes stay serde-free); considered `Deserialize` on the core types, ruled out: `rumi-mesh` and `rumi-thermal` types are phos-consumed API (Core) | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/src/lib.rs`, `crates/rumi-mcp/Cargo.toml`, `crates/rumi-mcp/README.md` (CR [#590]), `crates/rumi-mcp/tests/tools.rs` | `crates/rumi-mcp/tests/tools.rs::requests_match_core_calls`: a request JSON gives the run id of the direct core call | [#574], [#575] |
| [#577] | `structural_static` request and tool function | a DTO for every `StaticInput` field (rollers, mounts, materials, body force, `nodal_stress`) calling `run_static_with`, because R7's agent runs mounted parts too; considered rollers only, ruled out: the guide would document a tool that cannot hold a lens | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/src/lib.rs`, `crates/rumi-mcp/Cargo.toml`, `crates/rumi-mcp/README.md` (CR [#591]), `crates/rumi-mcp/tests/tools.rs` | `crates/rumi-mcp/tests/tools.rs::structural_request_matches_core_call` | [#576] |
| [#578] | `rumi` CLI; unskip O1 | dispatch over `rumi-mcp`'s tool table: `rumi thermal_steady thermal.json --runs runs/` prints the 64-hex run id and a newline on stdout; `rumi tools` prints each tool's name and JSON schema; an error prints `error: <kind>: <detail>` on stderr and exits 1; hand-parsed `std::env::args` because three arguments need no parser; considered `clap`, ruled out: a new dependency (user's) for three arguments | `crates/rumi-cli/src/main.rs`, `crates/rumi-cli/README.md`, `crates/rumi-cli/tests/bar/*.json`, `crates/rumi-cli/tests/session.rs` | `crates/rumi-cli/tests/session.rs::bar_session` (unskipped) | [#577] |
| [#605] | A singular thermal solve maps to `solve_failed` (CR [#592]) | forced (spec E8-01, Error kinds: `solve_failed` is "a singular or non-finite solve") | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/tests/tools.rs` | `crates/rumi-mcp/tests/tools.rs::singular_thermal_is_solve_failed` | none |
| [#606] | Drop `finite`, `component` and `fn linear` (CRs [#594], [#595]) | delete the dead checks and use `#[default]` on `OrderDto`, because serde_json already refuses non-finite numbers and the file already uses `#[serde(default)]`; considered keeping `finite` as defence, ruled out: no input can reach it | `crates/rumi-mcp/src/tools.rs` | none (refactor; the M1 tests stay green) | [#605] |
| [#596] | A directory or unreadable `step_path` gives `step_not_found` (review M1 finding 5) | forced (spec E8-01: `step_not_found` covers "does not exist or cannot be read") | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/tests/tools.rs` | `crates/rumi-mcp/tests/tools.rs::step_path_directory_is_step_not_found` | [#606] |
| [#597] | `thermal_run_id` accepts only lowercase hex (review M1 finding 7) | accept only `0-9a-f` because lowercase is how run ids are written, and an uppercase id on a case-insensitive filesystem changes the downstream run id (ADR-0010); considered lowercasing the input, ruled out: it accepts a spelling no tool ever prints | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/tests/tools.rs` | `crates/rumi-mcp/tests/tools.rs::uppercase_run_id_is_invalid_request` | [#596] |
| [#598] | The usage line says `usage:` once (review M1 finding 10) | forced (the finding's fix) | `crates/rumi-cli/src/main.rs`, `crates/rumi-cli/tests/cli.rs` | `crates/rumi-cli/tests/cli.rs::usage_says_usage_once` | none |
| [#599] | An unknown tool is reported before the request file is read (review M1 finding 11) | forced (spec E8-01 puts `invalid_request` first) | `crates/rumi-cli/src/main.rs`, `crates/rumi-cli/tests/cli.rs` | `crates/rumi-cli/tests/cli.rs::unknown_tool_before_reading_file` | [#598] |
| [#600] | A non-UTF-8 argument is a usage error, not a panic (review M1 finding 12) | forced (`args_os`, the finding's fix) | `crates/rumi-cli/src/main.rs`, `crates/rumi-cli/tests/cli.rs` | `crates/rumi-cli/tests/cli.rs::non_utf8_argument_is_usage_error` | [#599] |
| [#608] | `CLAUDE.md` Gotchas names only `ruststep` as unpinned (CR [#593]) | forced (the CR's fix: [#575] pinned `rmcp`; `CLAUDE.md` Core, accepted by the user on [#607]) | `CLAUDE.md` | none (doc fix) | none |
| [#609] | An unreadable `step_path` gives `step_not_found`, tested (review M1 round 2, finding 2) | forced (the finding's fix: a `#[cfg(unix)]` mode-000 file pins the `File::open` branch [#596] added to `tools.rs`) | `crates/rumi-mcp/tests/tools.rs` | `crates/rumi-mcp/tests/tools.rs::unreadable_step_is_step_not_found` | none |
| [#610] | `singular_thermal_is_solve_failed` names its oracle (review M1 round 2, finding 3) | forced (the finding's fix; `workflow.md`, TDD, Oracles) | `crates/rumi-mcp/tests/tools.rs` | none (a doc comment line) | [#609] |
| [#612] | The unreadable-STEP test removes a stale `locked.step` before writing it (review M1 round 3, finding 1) | forced (the finding's fix: an existing mode-000 file can be deleted but not written, so a panicked run must not wedge the next) | `crates/rumi-mcp/tests/tools.rs` | `crates/rumi-mcp/tests/tools.rs::unreadable_step_is_step_not_found` passes with a mode-000 `locked.step` already present | none |

### M2: MCP servers over stdio ✅ done 2026-10-13 GitHub: `P572 M2: MCP servers over stdio`

Demo: `bar_over_mcp` in the gate; by hand, `npx @modelcontextprotocol/inspector target/debug/rumi-mcp-thermal`
lists `thermal_steady`, `submit`, `status`, `result` and `cancel` with their schemas. Proves: O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#579] | Long-call jobs (`submit`, `status`, `result`, `cancel`); O2 acceptance test skipped | an in-process job table in `rumi-jobs` keyed by `JobId` (a thread per job, status `running`, `done` with the run id, `failed` with the error kind, or `cancelled`), because the run id is known only when the core call hashes its inputs and only the server process outlives a call, and ADR-0008 and row L put long calls on `rumi-jobs`; considered `status.json` in a run directory, ruled out: no run directory exists until the core call creates it; considered the table in `rumi-mcp`, ruled out: a deviation from ADR-0008's text | `crates/rumi-jobs/src/jobs.rs`, `crates/rumi-jobs/src/lib.rs`, `crates/rumi-jobs/tests/jobs.rs`, `crates/rumi-mcp/tests/stdio.rs` | `crates/rumi-jobs/tests/jobs.rs::job_lifecycle`; `crates/rumi-mcp/tests/stdio.rs::bar_over_mcp` (ignored) | [#578] |
| [#614] | `rumi-jobs` README names the job table (CR [#613]) | forced (the CR's fix; `CLAUDE.md`, Workflow: a crate's README lists its key types) | `crates/rumi-jobs/README.md` | none (doc fix) | [#579] |
| [#369] reuse | The temp-dir guard also catches `TMPDIR"` and names the `CARGO_TARGET_DIR` limit in its header | forced ([#369]'s fix; `scripts/` Core, listed) | `scripts/tests/no-temp-dir-roots.test.sh` | the script's own case for a `TMPDIR"` line (run by `scripts/test-scripts.sh`) | [#579] |
| [#580] | Three stdio servers; unskip O2 | one crate with three binaries (`rumi-mcp-mesh`, `rumi-mcp-thermal`, `rumi-mcp-structural`), each an `rmcp` `#[tool_router]` over `tools.rs` plus the shared job tools, because they share the request types and job table; the bins are five-line `main`s naming their discipline; considered a crate per server (E8-02's names), ruled out: three manifests and READMEs for five-line `main`s, and ADR-0008 asks for a server per discipline, not a crate | `crates/rumi-mcp/src/server.rs`, `crates/rumi-mcp/src/bin/*.rs` (five lines each), `crates/rumi-mcp/src/lib.rs`, `crates/rumi-mcp/Cargo.toml`, `crates/rumi-mcp/README.md` (CR [#615]), `crates/rumi-mcp/tests/stdio.rs`, `agent_docs/knowledge/11-quirks.md` | `crates/rumi-mcp/tests/stdio.rs::bar_over_mcp` (unskipped) | [#579] |
| [#625] | `stdio.rs` spawns the `CARGO_BIN_EXE_*` servers (CR [#616]) | forced (the CR's fix: cargo sets `CARGO_BIN_EXE_<name>` for each bin, as `rumi-cli`'s tests use) | `crates/rumi-mcp/tests/stdio.rs` | none (harness fix; `bar_over_mcp` stays green) | none |
| [#626] | `new_id` uses the `RandomState` hash directly (CR [#619]) | forced (the CR's fix: the hash alone is the random suffix the spec asks for) | `crates/rumi-jobs/src/jobs.rs` | none (refactor; `job_lifecycle` stays green) | none |
| [#627] | `tools/list` gives every tool an input schema, tested (CR [#617]) | a new test beside `bar_over_mcp`, because O2's "then" names the schemas and editing the acceptance test's assertions needs an ADR; considered an assertion inside `tool_names`, ruled out: it edits an existing test | `crates/rumi-mcp/tests/stdio.rs` | `crates/rumi-mcp/tests/stdio.rs::tools_list_gives_input_schemas` | [#625] |
| [#628] | A direct call of an unknown tool gives `invalid_request` (CR [#618]) | forced (spec E8-01, Error kinds; `rumi_mcp::call` already does) | `crates/rumi-mcp/src/server.rs`, `crates/rumi-mcp/tests/stdio.rs` | `crates/rumi-mcp/tests/stdio.rs::direct_unknown_tool_is_invalid_request` | [#627] |
| [#621] | Job error paths tested over MCP (review M2 round 1, finding 6) | forced (the finding's fix; spec E8-01's job lifecycle and Error kinds) | `crates/rumi-mcp/tests/stdio.rs` | `crates/rumi-mcp/tests/stdio.rs::job_errors_over_mcp` | [#628] |
| [#622] | `bar_over_mcp`'s status polling has a deadline (review M2 round 1, finding 7) | forced (the finding's fix: panic once polling passes `SILENCE`, so a job stuck in `running` fails the gate instead of hanging it) | `crates/rumi-mcp/tests/stdio.rs` | none (harness guard; no assertion changes) | [#621] |
| [#632] | `direct_unknown_tool_is_invalid_request` reads its error through `call_err` (CR [#629]) | forced (the CR's fix: `call_err` already does the parse) | `crates/rumi-mcp/tests/stdio.rs` | none (refactor; the test stays green) | none |
| [#631] | `jobs.rs`'s doc names `RandomState`'s keys as per thread, not per process (review M2 round 2, finding 3) | forced (the finding's fix: std seeds `RandomState` keys per thread and bumps them per call) | `crates/rumi-jobs/src/jobs.rs` | none (doc comment) | none |

### M3: Inspect a mesh ✅ done 2026-10-13 GitHub: `P572 M3: Inspect a mesh`

Demo: `rumi inspect inspect.json` on the bar's mesh run prints the worst 10 tets, the dihedral histogram and
the validate report, and writes `quality.vtk` with `min_dihedral_rad` and `aspect_ratio` cell data in an
inspect run. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#581] | `inspect(&VolumeMesh)`: per-tet min and max dihedral and aspect ratio, worst 10, histogram, the `Report`; O3 acceptance test skipped | a new `rumi-validate` module reusing `quality.rs`'s `tet_dihedrals`, aspect ratio as the normalised radius ratio (Shewchuk 2002, "What is a good linear finite element?", 1 for a regular tet), because the checker crate already holds the geometry and `Report` stays a check list (ADR-0021); considered per-tet values on `Report`, ruled out by ADR-0021; considered the edge-ratio aspect, ruled out: it misses slivers, the tets inspection is for | `crates/rumi-validate/src/inspect.rs`, `crates/rumi-validate/src/quality.rs`, `crates/rumi-validate/src/lib.rs`, `crates/rumi-validate/README.md` (CR [#633]), `crates/rumi-validate/tests/inspect.rs`, `crates/rumi-validate/tests/tolerances.rs` (CR [#634]) | `crates/rumi-validate/tests/inspect.rs::known_tets` (ignored); `crates/rumi-validate/tests/inspect.rs::worst_first` | none |
| [#525] reuse | `Index` sites a surplus `boundary_mids` entry at the tag, not a missing triangle | forced ([#525]'s fix: `take` as [#517] did for `tet_mids`) | `crates/rumi-validate/src/mesh.rs`, `crates/rumi-validate/tests/broken_meshes.rs` | `crates/rumi-validate/tests/broken_meshes.rs::surplus_boundary_mids_site` | none |
| [#582] | VTK cell data; [#514]'s header | a new `write_vtk_cells(mesh, cells)` beside `write_vtk`, because `write_vtk`'s three callers and its phos-visible signature stay; considered a parameter on `write_vtk`, ruled out: a breaking change to an API phos-core may call (Core) | `crates/rumi-mesh/src/vtk.rs`, `crates/rumi-mesh/tests/vtk_cells.rs` | `crates/rumi-mesh/tests/vtk_cells.rs::cell_data_block` | none |
| [#636] | `rumi-mesh` README names `write_vtk_cells` (CR [#635]) | forced (the CR's fix; `CLAUDE.md`, Workflow: a crate's README lists its key types) | `crates/rumi-mesh/README.md` | none (doc fix) | none |
| [#583] | `inspect` tool, CLI and mesh server; unskip O3 | an inspect run (`rumi-jobs`, upstream the mesh run) with `report.txt` and `quality.vtk`, returned as the run id plus the report text; `rumi inspect inspect.json` needs no `main.rs` edit (the tool table), because every result goes through `rumi-jobs` (ADR-0010); considered printing only, ruled out by ADR-0010 | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/src/server.rs`, `crates/rumi-mcp/src/lib.rs`, `crates/rumi-mcp/Cargo.toml`, `crates/rumi-mcp/README.md` (CR [#637]), `crates/rumi-mcp/tests/tools.rs`, `crates/rumi-validate/tests/inspect.rs` | `crates/rumi-mcp/tests/tools.rs::inspect_writes_report_and_cells` (the cell data's dihedrals on the bar); `known_tets` unskipped | [#581], [#582], [#580], [#525] |
| [#639] | `rumi inspect` prints the report after the run id (CR [#638]) | forced (spec E8-01, CLI: "for `inspect`, the `run_id` line, then the report text"; the M3 demo prints it) | `crates/rumi-cli/src/main.rs`, `crates/rumi-cli/README.md`, `crates/rumi-cli/tests/cli.rs` | `crates/rumi-cli/tests/cli.rs::inspect_prints_report` | [#583] |
| [#641] | `rumi` prints a result's `report` with no tool-name check (CR [#640]) | forced (the CR's fix; plan Constraints: a new tool never edits `main.rs`) | `crates/rumi-cli/src/main.rs`, `crates/rumi-cli/tests/cli.rs` | `crates/rumi-cli/tests/cli.rs::report_is_passed_through` (the tests-touched hook needs a test, as for [#606] and [#626]) | none |
| [#642] | `Index` sites a mids-only boundary tag at the mesh (review M3 round 1, finding 4) | forced (the finding's fix: `Site::Mesh` naming the tag, since the tag has no triangle to site) | `crates/rumi-validate/src/mesh.rs`, `crates/rumi-validate/tests/broken_meshes.rs` | `crates/rumi-validate/tests/broken_meshes.rs::mids_only_tag_site` | none |
| [#643] | A run-id error names its field (review M3 round 1, finding 6) | forced (the finding's fix: `existing_run` takes the field name) | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/tests/tools.rs` | `crates/rumi-mcp/tests/tools.rs::run_id_error_names_field` | none |
| [#644] | `write_vtk_cells` rejects a field name with whitespace (review M3 round 1, finding 7) | forced (the finding's fix: an assert beside the length check) | `crates/rumi-mesh/src/vtk.rs`, `crates/rumi-mesh/tests/vtk_cells.rs` | `crates/rumi-mesh/tests/vtk_cells.rs::cell_name_with_space_panics` | none |
| [#649] | `run_not_found` names its field, tested; `run_id_error_names_field`'s oracle line names [#643] (review M3 round 2, findings 1 and 2) | forced (the findings' fixes; the existing test's assertions are unchanged, only its oracle comment) | `crates/rumi-mcp/tests/tools.rs` | `crates/rumi-mcp/tests/tools.rs::run_not_found_names_field` | none |

### M4: Agent guide ✅ done 2026-10-13 GitHub: `P572 M4: Agent guide`

Demo: the contract test in the gate; then the human starts a fresh agent with only `docs/agent-guide.md`
and watches it finish the bar's thermal-structural run (R7). Proves: O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#584] | Contract test, skipped | parses the guide's tool and error tables and checks them against `rumi-mcp`'s tool table in process and `rumi tools` (`CARGO_BIN_EXE_rumi`), runs each failure request and matches its error kind, because a table the test reads cannot drift silently; considered a hand-kept tool list in the test, ruled out: it drifts with the guide | `crates/rumi-cli/tests/contract.rs`, `crates/rumi-cli/tests/fail/*.json` (missing STEP, unknown face name, unknown region) | `crates/rumi-cli/tests/contract.rs::guide_matches_tools` (ignored) | [#583] |
| [#585] | `docs/agent-guide.md`; unskip O4 | sequencing (mesh, inspect, thermal, structural), what to check after each step, the failure table, one worked bar session with its exact invocations and output lines (`rumi mesh mesh.json --runs runs/` → the run id), because R7's agent reads nothing else; considered a page under `dev_docs/`, ruled out: the guide is for users of the tools (`workflow.md`, Docs) and R7 names `docs/agent-guide.md` | `docs/agent-guide.md` | `guide_matches_tools` (unskipped) | [#584] |
| [#651] | `rumi-cli` README names the contract test (CR [#650]) | forced (the CR's fix; `CLAUDE.md`, Workflow: a crate's README says how to test) | `crates/rumi-cli/README.md` | none (doc fix) | none |
| [#568] reuse | `CLAUDE.md` Commands line for `rumi` and the servers; Subprocess boundary names CalculiX; `README.md` layout lists `rumi-mcp`, `rumi-cli` and `tools/oracle-calculix/` | forced ([#568]'s fix; `CLAUDE.md` Core, listed above; `workflow.md`, Docs: the Commands line is the agent entry) | `CLAUDE.md`, `README.md`, `crates/rumi-cli/tests/contract.rs` | `crates/rumi-cli/tests/contract.rs::claude_md_names_cli` | [#585] |
| [#654] | The guide's Errors table lists `unknown_tool` and limits `invalid_request`'s unknown tool to the CLI (review M4 round 1, finding 2) | forced (the finding's fix; `server.rs` returns `unknown_tool` over MCP, spec E8-01:38) | `docs/agent-guide.md`, `crates/rumi-mcp/tests/stdio.rs` | `crates/rumi-mcp/tests/stdio.rs::guide_lists_unknown_tool` | none |
| [#655] | `README.md`'s front door names CalculiX in the subprocess boundary and its Layout lists `docs/agent-guide.md` (CR [#653], review M4 round 1, findings 1 and 3) | forced (the findings' fixes; `CLAUDE.md`'s Subprocess boundary, changed by [#568]) | `README.md`, `crates/rumi-cli/tests/contract.rs` | `crates/rumi-cli/tests/contract.rs::readme_names_boundary_and_guide` | none |
| [#657] | The guide gives an unknown tool as `invalid_request` on the CLI or a direct MCP call, `unknown_tool` only through `submit` (CR [#656], review M4 round 2, finding 1) | forced (the finding's fix; `server.rs` answers a direct unknown call `invalid_request`, spec E8-01:94) | `docs/agent-guide.md`, `crates/rumi-mcp/tests/stdio.rs` | `crates/rumi-mcp/tests/stdio.rs::guide_direct_unknown_tool` | none |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| `cargo deny` refuses a license among `rmcp`'s or `tokio`'s transitive crates | M1 skeleton item cannot go green | the skeleton item stops and returns a CR naming the crate and license; widening `deny.toml` is the user's |
| `rmcp` 3.5.1's feature names differ from Ground truth (`transport-io`, `client`, `transport-child-process`) | skeleton or server item builds red | the skeleton item reads `rmcp`'s `Cargo.toml` at 3.5.1 before writing features (`05-ai-failure-modes.md`, item 8) |
| The spec waits on the human | M1 stalls after its first wave | the skeleton runs beside the spec in the first wave; the orchestrator asks for approval at its end (ADR-0012) |
| An MCP stdio test hangs on a server that never answers | gate hangs | the client call in `bar_over_mcp` has a timeout and kills the child on drop |

## Change log

- 2026-10-12 headless: draft published; escalated the `tokio` dependency and the `rust-version` bump that `rmcp` 3.5.1 needs (row: adding a dependency, user).
- 2026-10-13 [#573] (user): tokio
- 2026-10-13 headless: drafted from row L, its absorbs and the code; scope inside the row decided (row: Choose, add or reorder rows, milestone acceptance within the plan): [#568], [#514], [#525] and [#369] absorbed; [#94], [#530], [#302] and [#563] related; `rumi-mcp-geom`, cache hits, HTTP transport, `render.py` cell data, a CLI job queue and mid-solve cancel to Non-goals.
- 2026-10-13 headless: plan critic (fable) applied: contract test reads the shared tool table in process, not the server binaries (finding 1); the skeleton runs beside the spec, the M3-first claim dropped (finding 2); discipline tools synchronous plus `submit` (finding 3); the job table moved to `rumi-jobs` per ADR-0008 and row L, which absorbs [#369] (finding 4); `current_thread` and the non-default `rmcp` features in Constraints (finding 5); failure fixtures in the contract item (finding 6); E4-03's render part noted (finding 7); `rumi` dispatches over the tool table (finding 8); test files and `11-quirks.md` in Files (findings 9, 10); `known_tets` checks the report, the tool item the cell data (finding 12). Rejected: one bin source for three servers (finding 11), since a five-line `main` per server is clearer than an `argv[0]` switch and adds no logic (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-13 headless: approved (row: Choose, add or reorder rows, milestone acceptance within the plan): 4 outcomes and their oracles, 15 work items in 4 milestones; no contested Approach cells.
- 2026-10-13 headless: CR [#587] accepted (row: Split, CR triage, commit order, wave dispatch): `rust-version` 1.88 makes clippy `collapsible_if` fail twice in `rumi-mesh-gmsh`; new item [#588] fixes it and [#575] runs after it.
- 2026-10-13 [#589] (user): approve
- 2026-10-13 headless: E8-01 spec Status set to approved, recording the user's approval on [#589] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-13 headless: CR [#590] accepted (row: Split, CR triage, commit order, wave dispatch): [#576] also needs `rumi-mcp`'s `lib.rs`, `Cargo.toml` and `README.md`; its Files widen, no new item.
- 2026-10-13 headless: CR [#591] accepted (row: Split, CR triage, commit order, wave dispatch): [#577] needs `rumi-structural` in `rumi-mcp`'s `Cargo.toml` and its tool table entry in `lib.rs` (and `README.md`'s tool list); its Files widen, no new item.
- 2026-10-13 headless: review M1 round 1 (4 blocking, 9 backlog). CRs [#592], [#594] and [#595] accepted (row: Split, CR triage, commit order, wave dispatch); they become new items [#605] and [#606]. CR [#593] (a stale `rmcp` line in `CLAUDE.md`, Core) goes to the user.
- 2026-10-13 headless: backlog [#596], [#597], [#598], [#599], [#600] into M1 (row: Split, CR triage, commit order, wave dispatch): each is small and named, and touches a file M1 already changed. [#601], [#602], [#604] stay backlog. [#603] changes the O1 acceptance test, which is the user's call, so it stays backlog too.
- 2026-10-13 [#607] (user): accpet
- 2026-10-13 headless: CR [#593] accepted on [#607]'s answer `accpet`, read as `accept` (a transposition; rejecting with "accpet" as the reason would contradict it) (row: Split, CR triage, commit order, wave dispatch); new item [#608] fixes `CLAUDE.md`'s Gotchas line.
- 2026-10-13 headless: review M1 round 2 (0 blocking, 3 backlog). Backlog [#609] and [#610] into M1 (row: Split, CR triage, commit order, wave dispatch): each is small and named, and touches `crates/rumi-mcp/tests/tools.rs`, a file M1 already changed. [#611] stays backlog: it edits the approved E8-01 spec, which is Core and needs a CR.
- 2026-10-13 headless: review M1 round 3 (0 blocking, 1 backlog). Backlog [#612] into M1 (row: Split, CR triage, commit order, wave dispatch): small and named, in `crates/rumi-mcp/tests/tools.rs`, which M1 already changed.
- 2026-10-13 headless: review M1 round 4: 0 blocking, 0 backlog, nothing pulled in; M1 ticked. The full `scripts/check.sh` is green on c62eae9 (through `scripts/push.sh`), and there are no CI checks (row: milestone acceptance within the plan).
- 2026-10-13 headless: M1 accepted (row: milestone acceptance within the plan): O1's oracle is a machine oracle (`closed-form` u = αΔT·x; `bar_session` green, and by hand the 190 nodes match it to 2.1e-15 mm). M1 exercised no `proposed` ADR: it meshes through the existing Gmsh subprocess and does not test the premises of ADR-0003, -0004 or -0005, all scoped to the first plan's skeleton.
- 2026-10-13 headless: [#579]'s Files widen to `crates/rumi-jobs/src/lib.rs` (`mod jobs` and the re-export, the only way to expose the module) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-13 headless: CR [#613] accepted (row: Split, CR triage, commit order, wave dispatch): the `rumi-jobs` README, not Core, still calls the job table future E2-04 work; new item [#614] fixes it.
- 2026-10-13 headless: CR [#615] accepted (row: Split, CR triage, commit order, wave dispatch): [#580] needs `rumi-jobs` in `rumi-mcp`'s `Cargo.toml`, `mod server` and `serve` in `lib.rs`, and the servers in `README.md`; its Files widen, no new item. `bar_over_mcp` keeps its raw JSON-RPC client, so no `rmcp` client dev-dependency.
- 2026-10-13 headless: review M2 round 1 (4 blocking, 5 backlog). CRs [#616], [#617], [#618] and [#619] accepted (row: Split, CR triage, commit order, wave dispatch); they become new items [#625], [#627], [#628] and [#626]. [#617] is a new test, not an edit of `bar_over_mcp`'s assertions.
- 2026-10-13 headless: backlog [#621] and [#622] into M2 (row: Split, CR triage, commit order, wave dispatch): each is small and named, in `crates/rumi-mcp/tests/stdio.rs`, which M2 already changed. [#620] (an E8-01 spec contradiction, Core) and [#623] (a job limit, which needs a spec kind) stay backlog.
- 2026-10-13 headless: [#624]: [#580] built the servers as a hand-written `rmcp` `ServerHandler`, not `#[tool_router]` (its commit says why); the Approach cell and Constraints' `macros` "for the servers" describe the plan, not the code. `macros` stays on through `rmcp`'s defaults.
- 2026-10-13 headless: review M2 round 2 (1 blocking, 2 backlog). CR [#629] accepted (row: Split, CR triage, commit order, wave dispatch); it becomes new item [#632].
- 2026-10-13 headless: backlog [#631] into M2 (row: Split, CR triage, commit order, wave dispatch): small and named, a doc comment in `crates/rumi-jobs/src/jobs.rs`, which M2 already changed. [#630] (a blocking test-only job) stays backlog.
- 2026-10-13 headless: review M2 round 3: 0 blocking, 0 backlog, nothing pulled in; M2 ticked. The full `scripts/check.sh` is green on 0b4c7a7 (through `scripts/push.sh`), and there are no CI checks (row: milestone acceptance within the plan).
- 2026-10-13 headless: M2 accepted (row: milestone acceptance within the plan): O2's oracle is a machine oracle (`property`: the same inputs give the same content-hashed run id, ADR-0010). `bar_over_mcp` is unskipped and green, and `tools_list_gives_input_schemas` covers O2's input schemas.
- 2026-10-13 headless: CR [#633] accepted (row: Split, CR triage, commit order, wave dispatch): [#581] also needs `rumi-validate`'s `lib.rs` (the `mod` and the re-export) and `README.md` (Key types). Its Files widen; no new item. The aspect test's tolerance comes from `rumi-core::tolerance`.
- 2026-10-13 headless: CR [#634] accepted (row: Split, CR triage, commit order, wave dispatch): [#581]'s Files widen by `crates/rumi-validate/tests/tolerances.rs` for `ASPECT_REL`, a dimensionless test tolerance. `agent_docs/testing/README.md` allows a crate's `tests/tolerances.rs`, and no `rumi-core::tolerance` constant fits. This corrects the [#633] line above.
- 2026-10-13 headless: CR [#635] accepted (row: Split, CR triage, commit order, wave dispatch): `rumi-mesh`'s README, not Core, does not list [#582]'s `write_vtk_cells`. New item [#636] fixes it.
- 2026-10-13 headless: CR [#637] accepted (row: Split, CR triage, commit order, wave dispatch): [#583] needs `rumi-mcp`'s `lib.rs` (the tool table and dispatch), `Cargo.toml` (path dependencies on `rumi-validate` and `rumi-mesh`) and `README.md` (the tool list). Its Files widen; no new item.
- 2026-10-13 headless: CR [#638] accepted (row: Split, CR triage, commit order, wave dispatch): `rumi-cli` prints only the run id, but spec E8-01 has `rumi inspect` print the report after it. New item [#639], after [#583].
- 2026-10-13 headless: review M3 round 1 (1 blocking, 7 backlog). CR [#640] accepted (row: Split, CR triage, commit order, wave dispatch): `main.rs` branched on the tool name. It becomes new item [#641].
- 2026-10-13 headless: backlog [#642], [#643] and [#644] into M3 (row: Split, CR triage, commit order, wave dispatch): each is small and named, in a file M3 changed. [#645] (a `rumi-validate` API change) and [#646] (a double validate) stay backlog. So do [#647] (its error kind is a spec question) and [#648] (it renames a test tolerance, ADR-0011).
- 2026-10-13 headless: [#641]'s Files widen to `crates/rumi-cli/tests/cli.rs` for a pinning test (row: Split, CR triage, commit order, wave dispatch): the pre-commit tests-touched hook refuses a source change with no test.
- 2026-10-13 headless: review M3 round 2 (0 blocking, 2 backlog); carried CRs [#633], [#634], [#635], [#637], [#638] and [#640] resolved. Backlog into M3 as one item, [#649] (row: Split, CR triage, commit order, wave dispatch): both findings are small and named, in `crates/rumi-mcp/tests/tools.rs`, which M3 changed.
- 2026-10-13 headless: review M3 round 3: 0 blocking, 0 backlog, nothing pulled in; M3 ticked. The full `scripts/check.sh` is green on 834620b (through `scripts/push.sh`), and there are no CI checks (row: milestone acceptance within the plan).
- 2026-10-13 headless: M3 accepted (row: milestone acceptance within the plan): O3's oracle is a machine oracle (`closed-form`: the regular tet's six dihedrals arccos(1/3) and aspect 1, and the right-corner tet's 90° and arccos(1/√3) dihedrals and aspect √3−1). `known_tets` is unskipped and green. On the bar, `rumi inspect` reports 434 tets with no violation, and the histogram's bins sum to 6 × 434.
- 2026-10-13 headless: CR [#650] accepted (row: Split, CR triage, commit order, wave dispatch): `rumi-cli`'s README, not Core, does not name [#584]'s contract test. New item [#651] fixes it.
- 2026-10-13 headless: review M4 round 1 (1 blocking, 2 backlog). CR [#653] accepted (row: Split, CR triage, commit order, wave dispatch): `README.md`'s front door, not Core, still names only OCCT and Gmsh in the subprocess boundary. Backlog [#654] and [#655] into M4 (row: Split, CR triage, commit order, wave dispatch): each is small and named, in a file M4 changed; [#655] also fixes [#653]. [#652] (`CLAUDE.md` over its 80-line target, Core) stays a plain issue for the user.
- 2026-10-13 headless: review M4 round 2 (1 blocking, 0 backlog); carried CRs [#650] and [#653] resolved. CR [#656] accepted (row: Split, CR triage, commit order, wave dispatch): [#654]'s transport wording in the guide is wrong for a direct MCP call. It becomes new item [#657].
- 2026-10-13 headless: review M4 round 3: 0 blocking, 0 backlog, nothing pulled in; carried CRs [#650], [#653] and [#656] resolved; M4 ticked. The full `scripts/check.sh` is green on 16c51e1 (through `scripts/push.sh`), and there are no CI checks (row: milestone acceptance within the plan). O4's oracle is part `user` (the human watches a fresh agent, R7), so M4 waits on a demo escalation, not accepted headless.
- 2026-10-13 [#658] (user): go
- 2026-10-13 headless: `CLAUDE.md` commands re-verified on MacMini2: `core.hooksPath` is `.githooks`; `cargo-deny` 0.20.2 and `uv` 0.12.23 present; the Gmsh venv imports `gmsh` 4.15.2; `tools/oracle-calculix/.conda/bin/ccx` present; `rumi tools` lists `mesh`, `inspect`, `thermal_steady` and the rest with their schemas; the `rumi-mcp-mesh`, `rumi-mcp-thermal` and `rumi-mcp-structural` binaries and `docs/agent-guide.md` exist; the full `scripts/check.sh` runs through `scripts/push.sh` on this commit
- 2026-10-13 headless: plan done; every work item `done`, M1–M3 accepted, M4 demoed (go on [#658]); Status done, row L done in the roadmap
- 2026-10-13 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts)

[#302]: https://github.com/ELEOptics/rumi/issues/302
[#369]: https://github.com/ELEOptics/rumi/issues/369
[#472]: https://github.com/ELEOptics/rumi/issues/472
[#514]: https://github.com/ELEOptics/rumi/issues/514
[#517]: https://github.com/ELEOptics/rumi/issues/517
[#525]: https://github.com/ELEOptics/rumi/issues/525
[#530]: https://github.com/ELEOptics/rumi/issues/530
[#563]: https://github.com/ELEOptics/rumi/issues/563
[#568]: https://github.com/ELEOptics/rumi/issues/568
[#572]: https://github.com/ELEOptics/rumi/issues/572
[#573]: https://github.com/ELEOptics/rumi/issues/573
[#574]: https://github.com/ELEOptics/rumi/issues/574
[#575]: https://github.com/ELEOptics/rumi/issues/575
[#576]: https://github.com/ELEOptics/rumi/issues/576
[#577]: https://github.com/ELEOptics/rumi/issues/577
[#578]: https://github.com/ELEOptics/rumi/issues/578
[#579]: https://github.com/ELEOptics/rumi/issues/579
[#580]: https://github.com/ELEOptics/rumi/issues/580
[#581]: https://github.com/ELEOptics/rumi/issues/581
[#582]: https://github.com/ELEOptics/rumi/issues/582
[#583]: https://github.com/ELEOptics/rumi/issues/583
[#584]: https://github.com/ELEOptics/rumi/issues/584
[#585]: https://github.com/ELEOptics/rumi/issues/585
[#586]: https://github.com/ELEOptics/rumi/pull/586
[#587]: https://github.com/ELEOptics/rumi/issues/587
[#588]: https://github.com/ELEOptics/rumi/issues/588
[#589]: https://github.com/ELEOptics/rumi/issues/589
[#590]: https://github.com/ELEOptics/rumi/issues/590
[#591]: https://github.com/ELEOptics/rumi/issues/591
[#592]: https://github.com/ELEOptics/rumi/issues/592
[#593]: https://github.com/ELEOptics/rumi/issues/593
[#594]: https://github.com/ELEOptics/rumi/issues/594
[#595]: https://github.com/ELEOptics/rumi/issues/595
[#596]: https://github.com/ELEOptics/rumi/issues/596
[#597]: https://github.com/ELEOptics/rumi/issues/597
[#598]: https://github.com/ELEOptics/rumi/issues/598
[#599]: https://github.com/ELEOptics/rumi/issues/599
[#600]: https://github.com/ELEOptics/rumi/issues/600
[#601]: https://github.com/ELEOptics/rumi/issues/601
[#602]: https://github.com/ELEOptics/rumi/issues/602
[#603]: https://github.com/ELEOptics/rumi/issues/603
[#604]: https://github.com/ELEOptics/rumi/issues/604
[#605]: https://github.com/ELEOptics/rumi/issues/605
[#606]: https://github.com/ELEOptics/rumi/issues/606
[#607]: https://github.com/ELEOptics/rumi/issues/607
[#608]: https://github.com/ELEOptics/rumi/issues/608
[#609]: https://github.com/ELEOptics/rumi/issues/609
[#610]: https://github.com/ELEOptics/rumi/issues/610
[#611]: https://github.com/ELEOptics/rumi/issues/611
[#612]: https://github.com/ELEOptics/rumi/issues/612
[#613]: https://github.com/ELEOptics/rumi/issues/613
[#614]: https://github.com/ELEOptics/rumi/issues/614
[#615]: https://github.com/ELEOptics/rumi/issues/615
[#616]: https://github.com/ELEOptics/rumi/issues/616
[#617]: https://github.com/ELEOptics/rumi/issues/617
[#618]: https://github.com/ELEOptics/rumi/issues/618
[#619]: https://github.com/ELEOptics/rumi/issues/619
[#620]: https://github.com/ELEOptics/rumi/issues/620
[#621]: https://github.com/ELEOptics/rumi/issues/621
[#622]: https://github.com/ELEOptics/rumi/issues/622
[#623]: https://github.com/ELEOptics/rumi/issues/623
[#624]: https://github.com/ELEOptics/rumi/issues/624
[#625]: https://github.com/ELEOptics/rumi/issues/625
[#626]: https://github.com/ELEOptics/rumi/issues/626
[#627]: https://github.com/ELEOptics/rumi/issues/627
[#628]: https://github.com/ELEOptics/rumi/issues/628
[#94]: https://github.com/ELEOptics/rumi/issues/94
[#629]: https://github.com/ELEOptics/rumi/issues/629
[#630]: https://github.com/ELEOptics/rumi/issues/630
[#631]: https://github.com/ELEOptics/rumi/issues/631
[#632]: https://github.com/ELEOptics/rumi/issues/632
[#633]: https://github.com/ELEOptics/rumi/issues/633
[#634]: https://github.com/ELEOptics/rumi/issues/634
[#635]: https://github.com/ELEOptics/rumi/issues/635
[#636]: https://github.com/ELEOptics/rumi/issues/636
[#637]: https://github.com/ELEOptics/rumi/issues/637
[#638]: https://github.com/ELEOptics/rumi/issues/638
[#639]: https://github.com/ELEOptics/rumi/issues/639
[#640]: https://github.com/ELEOptics/rumi/issues/640
[#641]: https://github.com/ELEOptics/rumi/issues/641
[#642]: https://github.com/ELEOptics/rumi/issues/642
[#643]: https://github.com/ELEOptics/rumi/issues/643
[#644]: https://github.com/ELEOptics/rumi/issues/644
[#645]: https://github.com/ELEOptics/rumi/issues/645
[#646]: https://github.com/ELEOptics/rumi/issues/646
[#647]: https://github.com/ELEOptics/rumi/issues/647
[#648]: https://github.com/ELEOptics/rumi/issues/648
[#649]: https://github.com/ELEOptics/rumi/issues/649
[#650]: https://github.com/ELEOptics/rumi/issues/650
[#651]: https://github.com/ELEOptics/rumi/issues/651
[#652]: https://github.com/ELEOptics/rumi/issues/652
[#653]: https://github.com/ELEOptics/rumi/issues/653
[#654]: https://github.com/ELEOptics/rumi/issues/654
[#655]: https://github.com/ELEOptics/rumi/issues/655
[#656]: https://github.com/ELEOptics/rumi/issues/656
[#657]: https://github.com/ELEOptics/rumi/issues/657
[#658]: https://github.com/ELEOptics/rumi/issues/658
