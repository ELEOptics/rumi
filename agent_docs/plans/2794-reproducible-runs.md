# Plan #2794: Reproducible runs

Status: draft
Branch: `plan/2794-reproducible-runs` PR: #<pr> Depends on: none Roadmap: `agent_docs/roadmap.md`, row AM
Course check: M1 — M1 builds the build identity and the hit rule that every M2 writer rests on. Switch signal: M1's review raises more than 2 blocking findings on the build identity or the hit rule, or any test sees a hit across two commits (an older build's run handed back)

## Problem

A repeated `mesh` call, and the mesh `thermal_steady` makes in step 3 of `docs/agent-guide.md`, rewrites the run
directory under the same id: the run `inspect` judged in step 2 is rewritten before the solve reads it, and a later
`mesh` rewrites it again under the thermal and structural runs that cite it. Nothing records what a downstream run
read, so a rewritten upstream that came out different is not refused: a wrong field with no error. ADR-0010 promises
"cache hits skip recomputation" and the roadmap's Goal says every result reproducible; neither is built
(`Run::create`, `crates/rumi-jobs/src/lib.rs:90`, overwrites).

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A repeated tool call of the same build reuses its run and never rewrites it; a run of another build, or one from before this plan (no outputs listed), is rebuilt | given an empty runs root and `bar.step`; when `mesh` runs twice with one request; then the second result says `hit: true` with the same `run_id`, and every file of the run directory has the same bytes and mtime before and after. Given that run with its manifest's `build` changed (another build) or its `outputs` removed (a run from before AM); when `mesh` runs again; then `hit: false` and the manifest lists every output with its SHA-256 | spec E2-04 (the hit rule, written by #<spec>); property: the directory's bytes equal before and after | `crates/rumi-mcp/tests/cache.rs::a_repeated_mesh_is_a_hit`, `::another_builds_run_is_rebuilt`, `::a_run_listing_no_outputs_is_rebuilt` |
| O2 | The guide's pipeline meshes once, and a run whose upstream changed under it is refused with a typed kind | given `mesh` then `thermal_steady` on the same `mesh` object (guide steps 1 and 3), with Gmsh and with `mesher: inhouse`; then the mesh run's files are unchanged by `thermal_steady` and the thermal manifest records the mesh run's output hashes. Given a thermal run whose mesh run's `mesh.msh` was rewritten since; when `structural_static` runs on it; then the error kind is `stale_run`, naming the mesh run and the file | spec E2-04 and spec E8-01's kind table (amended by #<spec>) | `crates/rumi-mcp/tests/cache.rs::thermal_steady_reuses_the_mesh_run`, `::an_inhouse_pipeline_meshes_once`, `::a_stale_mesh_under_a_thermal_run_is_refused` |
| O3 | The meshers' determinism is known | two `mesher: inhouse` runs of `bar.step` and of `triplet.step`, and two Gmsh runs of `bar.step`, each in its own empty runs root, compared byte for byte (every output file); the result recorded in the roadmap's Facts, a difference filed as an issue (AI's when its cause is in `rumi-mesh-surf` or `rumi-step`) | measurement (this plan's spike, recorded with head and Gmsh version) | spike #<spike>: its issue comment and the Facts entry |
| O4 | The guide and README read as built | given `docs/agent-guide.md`; then step 3 says the mesh run is reused (no "meshes again"), the rules say how to recompute (delete `<runs>/<id>`) and that a runs root from before AM is rebuilt once (no "nothing is cached"), and the Errors table has `stale_run`; `README.md`'s `rumi-jobs` line names the reuse rule | spec E8-01 (the guide is its user doc, E8-06) | `crates/rumi-cli/tests/contract.rs::guide_says_runs_are_reused` |

## Non-goals

- A fix for any nondeterminism O3 finds: the row measures, a difference becomes an issue (roadmap review 2026-12-03, finding 4).
- `hit` in the `thermal_steady` and `structural_static` results: their core functions return a bare `RunId`, and their reuse is shown by O2's byte checks. Next plan, if an agent needs it.
- Reuse for the oracle runs (`rumi-ccx`'s `calculix` and `rumi-mesh-gmsh`'s `gmsh-step-import`): they keep `Run::create`, which lists no outputs and so is rebuilt every call, as today. Not tools; no outcome reads them twice.
- Two concurrent jobs of the same run id (two `submit`s at once): both miss and write one directory, as today. A row that runs many jobs per server (#623).
- Garbage collection of a runs root, a `--no-cache` flag: deleting `<runs>/<id>` recomputes (O4).
- The build in the run id: the id stays a hash of the request and its upstream ("same id, anywhere"); the build is a hit condition, not a key (roadmap review finding 1; the kill criterion's first clause).
- PR #2730's move of the Gmsh reader out of `rumi-thermal` and `rumi-structural`: a refactor with no behaviour; no item here needs it.
- `job_errors_over_mcp`'s reliance on mesh timing (#630): unchanged by a fresh root; its fix is a test-only blocking job, not this row's outcome.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #740 | absorb | spec E8-01's kind table gains `Error::RegionName` (`gmsh_failed`) and `Error::Names` (`io`) in the spec item (M1) |
| #867 | absorb | `Error::Summary` maps to `io` and `gmsh_kind` gains its prefix, in the M2 kind-map item beside `stale_run` |
| #623 | related | the job table's bounds; concurrent same-id jobs are a Non-goal here |
| #630 | related | a test-only blocking job; this plan only clears `stdio.rs`'s roots |

## Constraints and assumptions

- ADR-0010: run directories keyed by input hash, immutable, cache hits skip recomputation. This plan builds the last clause; the run id is unchanged.
- ADR-0011: no existing assertion changes. Clearing a test's runs root at its start is setup, not an assertion; every root a test takes is already per-test (one directory name per test), so clearing it races nothing.
- ADR-0012: spec E2-04 is a `[SPEC]` item; the items that implement it run `After` it and its approval on the issue.
- Additive `rumi-jobs` API: `Run::create` keeps its signature and behaviour (lists no outputs, so never a hit). No phos or phos-core code reads `rumi-jobs`, `rumi-mesh-gmsh`, `rumi-thermal` or `rumi-structural` (searched the local checkouts `../phos`, `../phos-core`, 2026-12-03), so the new `Run` field `hit` breaks no consumer.
- Assumption, measured in M1's build-identity item: a `rumi-jobs` build script with `cargo:rerun-if-changed` on `crates/`, `tools/` and git's HEAD and ref files reruns on every source edit, so the baked build is never stale, and adds under 10 s to an incremental `cargo test -p rumi-thermal --no-run` after a one-line edit in `rumi-thermal` (it rebuilds anyway). Over that: a CR.
- Assumption (the escalation's recommended answer, pending): a dirty tree's build is HEAD plus the SHA-256 of `git diff HEAD`, so it hits only runs made from the same uncommitted source and never a clean build's run. See Change log.
- `git diff HEAD` leaves untracked files out: a new file enters a build only through a tracked edit (a `mod` line, a `Cargo.toml`), except a new integration test file, which changes no tool's output.

## Decisions

- Spec E2-04 (new, `agent_docs/specs/E2-04-run-cache.md`, M1's first item, approved by the user on its issue): the hit rule (a complete run of this build whose own outputs and recorded upstream outputs still hash as listed), the build identity, the manifest's `build`, `outputs` and `upstream_outputs`, the upstream check and its error. Chosen over an ADR-0010 amendment because ADR-0010 already decides "cache hits skip recomputation" and the row leaves the vehicle to the planner; the spec fills in how.
- Core changes approved with this plan: spec E8-01 amended in the same spec item (the `stale_run` kind; the `hit` field of the `mesh` and `inspect` results; "A repeated call rewrites the run directory" and "cache hits" out of Out of scope replaced; #740's two Core sources; #867's `Summary`); `rumi-jobs`'s public API, additive (`Run::start`, `Run::finish`, `Run::hit`, `rumi_jobs::check_upstream`, `Manifest`'s new fields with `serde(default)`).
- No new dependency (`sha2`, `serde_json` are already `rumi-jobs`'s).

## Milestones

### M1: a repeated `mesh` is a hit GitHub: `P2794 M1: a repeated mesh is a hit`

Demo: on an empty runs root, `rumi mesh mesh.json --runs r/` twice prints the same id; `ls -l --time-style=full-iso r/<id>` is identical before and after the second call; over MCP the second result has `"hit": true`. Edit `r/<id>/manifest.json`'s `build` and run again: `"hit": false`, the manifest rewritten with `outputs`. Proves: O1, O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| # | [SPEC] Spec E2-04 (run reuse) and the E8-01 amendment | forced (ADR-0012: a `[SPEC]` backlog item writes its spec from `agent_docs/specs/TEMPLATE.md` first; E8-01's table is Core and the row names it amended) | `agent_docs/specs/E2-04-run-cache.md`, `agent_docs/specs/E8-01-mcp-tools.md` | none (spec; approved on its issue) |  |
| # | O1 acceptance tests, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-mcp/tests/cache.rs` | `a_repeated_mesh_is_a_hit`, `another_builds_run_is_rebuilt`, `a_run_listing_no_outputs_is_rebuilt` (ignored, `#<this>`) | spec |
| # | Spike: mesher determinism, two runs byte for byte | a throwaway script run outside the tree (two empty roots per case, `cmp` on every file) because the row asks for a measurement, not an assertion (review finding 4); considered a committed `#[ignore]`d test, which would need an issue that removes it and asserts nothing | `agent_docs/roadmap.md` (Facts) | none (spike: the issue comment, with head, Gmsh version and the `cmp` output) |  |
| # | Build identity baked at compile time | a `build.rs` in `rumi-jobs` that bakes `RUMI_BUILD` (HEAD, plus `-dirty-<12 hex of SHA-256 of git diff HEAD>` when tracked files differ) with `rerun-if-changed` on `crates/`, `tools/`, git's HEAD and ref files, because the run-time `git rev-parse` of today reads the tree, not the build (review finding 1); considered `env!("CARGO_PKG_VERSION")`, `0.1.0` in every crate and never bumped. Records the incremental-build cost (Assumptions) in the issue | `crates/rumi-jobs/build.rs`, `crates/rumi-jobs/src/lib.rs` | `rumi-jobs` lib `the_build_names_head_and_marks_a_dirty_tree` (oracle: reference `git rev-parse HEAD`, `git diff HEAD`) | spec |
| # | `Run::start` (hit or rebuild) and `Run::finish` (outputs listed last) | `Run::start` returns a `Run` whose `hit` is true only for a complete run of this build whose files hash as listed; a miss empties the directory; `finish` hashes every file but `manifest.json` and writes the manifest last through a rename, because a run that stopped half-way then has no complete manifest and is rebuilt; considered a hit flag on `Run::create`, which every caller that writes after it would turn into a rewrite. `Manifest` gains `build`, `outputs`, `upstream_outputs`, each `serde(default)`, so a manifest from before AM parses and lists no outputs | `crates/rumi-jobs/src/lib.rs`, `crates/rumi-jobs/README.md` | `rumi-jobs` `tests/cache.rs`: `a_finished_run_of_this_build_is_a_hit_and_unchanged`, `a_run_of_another_build_is_rebuilt`, `a_run_with_no_outputs_is_rebuilt`, `a_hit_whose_file_changed_is_rebuilt` (oracle: spec E2-04) | build identity |
| # | Every `rumi-mcp` and `rumi-cli` test starts from an empty runs root | one `remove_dir_all` before each root a test takes, because a hit from an earlier run of the same build would pass a regression (review finding 2); considered a shared helper crate, a new workspace member for one line per test | `crates/rumi-mcp/tests/stdio.rs`, `crates/rumi-mcp/tests/tools.rs`, `crates/rumi-cli/tests/session.rs`, `crates/rumi-cli/tests/cli.rs`, `crates/rumi-cli/tests/contract.rs` (tests only) | the files' own tests, green; `rumi-cli` `tests/session.rs::bar_session` named by the row | start/finish |
| # | Gmsh `mesh_step_spec` reuses a hit | `Run::start` before Gmsh runs; on a hit, `open_mesh(&run.dir)` and return, no file written; on a miss, run `mesh.py` then `finish`, because the inputs (and so the id) are known before meshing; considered hashing the mesh after the run, which still runs Gmsh | `crates/rumi-mesh-gmsh/src/lib.rs` | `rumi-mesh-gmsh` `tests/mesh_step_isolation.rs::mesh_step_twice_is_a_hit` (oracle: spec E2-04) | start/finish, empty roots |
| # | `mesh` result says `hit`; the guide's rules say runs are reused | `"hit": <bool>` in the `mesh` result JSON from `Run::hit`; the CLI still prints only the id (spec E8-01 Outputs). `rumi_mcp::call("mesh", ...)` twice gives `{"run_id": "<id>", "hit": true, ...}` the second time. The guide's "nothing is cached" rule becomes the reuse rule; considered a line on the CLI's stderr, which the spec leaves silent on success and no test reads | `crates/rumi-mcp/src/tools.rs`, `docs/agent-guide.md` | `rumi-mcp` `tests/tools.rs::mesh_result_says_hit` | Gmsh hit |
| # | Unskip O1 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-mcp/tests/cache.rs` | O1's three | all above |

### M2: the pipeline meshes once and refuses a stale upstream GitHub: `P2794 M2: the pipeline meshes once and refuses a stale upstream`

Demo: the guide's worked session on an empty root, Gmsh and `mesher: inhouse`: after step 3, the mesh run's files are untouched (`ls -l` as in M1) and the thermal manifest's `upstream_outputs` lists `mesh.msh`'s SHA-256. Append a byte to `r/<mesh id>/mesh.msh`, then run step 4: `error: stale_run: ...` naming the mesh run and `mesh.msh`. Proves: O2, O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| # | O2 and O4 acceptance tests, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-mcp/tests/cache.rs`, `crates/rumi-cli/tests/contract.rs` | `thermal_steady_reuses_the_mesh_run`, `an_inhouse_pipeline_meshes_once`, `a_stale_mesh_under_a_thermal_run_is_refused`, `guide_says_runs_are_reused` (ignored) | M1 |
| # | Upstream outputs recorded, and one check refuses a stale one | `Run::start` copies each upstream's listed `outputs` into `upstream_outputs` and a hit needs them still to hash as recorded; `rumi_jobs::check_upstream(root, &run)` re-hashes each upstream's recorded files and returns `Stale { upstream, file }` on the first mismatch or missing file, because one function is the row's "one check"; considered re-hashing on every `Run::open`, which every reader pays and the test fakes (`Run::create` with no outputs) would trip | `crates/rumi-jobs/src/lib.rs`, `crates/rumi-jobs/README.md` | `rumi-jobs` `tests/cache.rs::a_changed_upstream_output_is_stale`, `::a_hit_whose_upstream_changed_is_rebuilt` | M1 |
| # | Every `rumi-thermal`, `rumi-structural`, `rumi-ccx` and `rumi-fem` test starts from an empty runs root | as M1's item, for the crates whose writers change next | the `tests/*.rs` of those crates that take a `CARGO_TARGET_TMPDIR` root (18 files: `rumi-thermal` 5, `rumi-structural` 11, `rumi-ccx` 2; `rumi-fem`'s `mms_*` write no run, left alone) (tests only) | the files' own tests, green | M1 |
| # | In-house `mesh_step` reuses a hit | `Run::start` after the sidecar refusal and before `rumi_step::read`; a hit returns `open_mesh(&run.dir)`, because today the mesh is made before the run exists, so even a hit would mesh; considered keeping the order and skipping only the writes, which still meshes | `crates/rumi-mesh-inhouse/src/lib.rs` | `rumi-mesh-inhouse` `tests/run.rs::mesh_step_twice_is_a_hit` | upstream, empty roots |
| # | Thermal runs reuse a hit and record their mesh run's outputs | the input bytes built before the solve, then `Run::start` with the mesh run upstream; a hit returns its id unsolved, because the inputs alone fix the id; considered solving first, which costs the solve on every hit | `crates/rumi-thermal/src/lib.rs` | `rumi-thermal` lib `a_repeated_steady_run_is_a_hit` | upstream, empty roots |
| # | Structural runs reuse a hit and refuse a stale thermal run | `check_upstream` on the thermal run where `run_static_with` and `run_static_on_mesh` open it, mapped to `Error::Failed { what: "stale run" }`, then `Run::start`/`finish` as thermal, because the thermal run's recorded mesh hashes are what the structural run is about to read; considered checking in `rumi-mcp`, which a direct Rust caller would skip | `crates/rumi-structural/src/lib.rs` | `rumi-structural` `tests/on_mesh.rs::a_rewritten_mesh_under_a_thermal_run_is_stale` | thermal |
| # | `stale_run` kind, `inspect` reuses a hit and says `hit`; #867's `Summary` | `"stale run"` maps to `stale_run`, `rumi_mesh_gmsh::Error::Summary` to `io` with its prefix in `gmsh_kind` (#867); `inspect` through `start`/`finish` with `hit` in its result; the guide's Errors table gains the `stale_run` row (cause: an upstream rewritten since; fix: run the upstream tool and this one again), because the kind and its guide row land together; considered a separate #867 item in the same file, a second serial pass over one map | `crates/rumi-mcp/src/tools.rs`, `docs/agent-guide.md` | `rumi-mcp` `tests/tools.rs::stale_upstream_is_stale_run`, `::summary_error_is_io`, `::inspect_twice_is_a_hit` | structural |
| # | Guide step 3 and README read as built | the guide's step 3 says the mesh run of step 1 is reused, not meshed again; the rules say delete `<runs>/<id>` to recompute and a runs root from before AM is rebuilt once; `README.md`'s `rumi-jobs` line becomes "run dirs, manifests, reuse of a same-build run, provenance DAG", because O4 lists these sentences; considered leaving README's "content-hash cache", which is now true but names no rule | `docs/agent-guide.md`, `README.md` | `rumi-cli` `tests/contract.rs::guide_says_runs_are_reused` (unskipped by the next item) | kind map, in-house |
| # | Unskip O2 and O4 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-mcp/tests/cache.rs`, `crates/rumi-cli/tests/contract.rs` | O2's three, O4's one | all above |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The baked build goes stale in an incremental build (a source edit that does not rerun the build script) | an older build's run handed back as a hit: the fail-open case the row exists to close | `rerun-if-changed` on whole directories (Cargo scans them recursively); the build-identity test compares the baked value with `git` at test time; the course check's switch signal |
| The build script's rerun makes every edit rebuild `rumi-jobs` and its dependents | slower inner loop | measured in the build-identity item (Assumptions); its dependents are the top layer, which an edit below rebuilds anyway |
| A test reads a run another test of the same binary wrote | a hit passes a regression | every root is per-test and cleared at its start (M1, M2) |
| The meshers turn out nondeterministic (O3) | a rebuild across builds rewrites with other bytes | that is the case `stale_run` refuses (O2); a fix is an issue, not this row |
| Rows of this shape ran four times their planned items | the kill criterion's last clause | 17 planned; the kill fires past 68 |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-12-03 headless: plan on row AM; spec E2-04 chosen over an ADR-0010 amendment (the row leaves it to the planner); #740 and #867 absorbed, #623 and #630 related; `hit` only on the `mesh` and `inspect` results (row: Choose, add or reorder rows).
- 2026-12-03 headless: escalated the dirty-tree rule. The row says "a dirty tree is never a hit", but every worker and the per-item `check.sh --fast` run on an uncommitted tree, so O1's and O2's hit tests could never pass there (only the pushed head's gate would see a hit). Recommended: a dirty build is HEAD plus the hash of its diff, hitting only runs of the same uncommitted source.
- 2026-12-03 #2795 (user): diff
