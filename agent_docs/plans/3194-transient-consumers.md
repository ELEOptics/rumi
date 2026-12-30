# Plan [#3194]: Transient consumers: `structural_static` at a time, the time-series export, phos-core's follow-up

Status: done 2026-12-13
Branch: `plan/3194-transient-consumers` PR: the draft PR from `plan/3194-transient-consumers` Depends on: plan [#3128] (row AS, done) Roadmap: `agent_docs/roadmap.md`, row AT
Course check: M1 — M1 is the first code that reads a transient run from outside `rumi-thermal`: the time lookup sits between the run lookup and the stale check (spec E5-06 item 6), an ordering spec E8-01 fixes for every tool, and M1's triplet transient is the plan's costliest test. Switch signals: M1 needs a change to `rumi-jobs` or to spec E2-04's run layout to read `t/<key>/nodal.json` (row AQ, AS, AT's kill signal); M1's review raises more than 2 blocking findings on the time lookup or its error order; or `at_time.rs` takes over 120 s in a debug `cargo test` on the triplet

## Problem

R8 (transient thermal) is half delivered: row AS's `thermal_transient` stores a lens barrel's temperature at each
output time the caller names, but nothing can use it. `structural_static` refuses a transient run (it wants a
`rumi-thermal` run and a top-level `nodal.json`), so an engineer gets no distortion of an optical face at a time after
a heater turns on, and phos-core has no single file holding every time's face temperatures. Spec E5-06 (approved
2026-12-08) fixes both contracts, items 6 and 7, and names AT's tests in its Test plan; row AT builds them and files
phos-core's follow-up issue, R8's `user` oracle.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles). The tests
and oracles are spec E5-06's Test plan rows for AT (`agent_docs/specs/E5-06-thermal-transient.md:290-293`).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `structural_static` takes a transient thermal run and a time, and its result at a stored time is the solve on that time's stored temperature field | given the triplet (`fixtures/step/triplet.step` with its `triplet.faces.json`, Gmsh Tet4 at 2 mm) and a transient run (`rumi_thermal::run_transient_meshed`: barrel bottom `z = -1.914` held at 313.15 K from 293.15 K, the other faces insulated, `triplet_run.rs` O2's conductivities with 6061-T6 and N-BK7 densities and specific heats, dt 1 s, outputs at 5 and 20 s); when `run_static` runs on it with `time` 5 s and with 20 s (`triplet_run.rs` O1's roller and mounts, O2's materials); then each run's `nodal.json` `u` equals `rumi_fem::solve_elastic` fed the `T_K` of `t/<key>/nodal.json` (the same parser, one `f64` per node) and the same constraints, on every node, `opt:0`–`opt:5` included; the two runs have different ids and different fields; 5 s again is the same id | spec E5-06 Test plan "structural at a time": `solve_elastic` fed the stored `T_K`, exact, no tolerance | `crates/rumi-structural/tests/at_time.rs::structural_at_a_time_equals_the_run_on_its_stored_result` |
| O1 | (errors) | given that transient run and a steady run of the same mesh; when `run_static` runs with no time, with 7 s, and on the steady run with 5 s; then each is `Error::Failed { what: "time" }` whose detail contains `thermal run <id> is transient: time_s is required` and `time_s 7 is not stored`, each with `stored: 5, 20`, and `time_s given to a steady thermal run`; with the transient run's mesh file changed, 7 s is still the `time` error, not `stale run` | spec E5-06 item 6 (texts and order) | `crates/rumi-structural/tests/at_time.rs::a_transient_run_needs_a_time`, `::a_time_not_stored_is_refused`, `::a_time_on_a_steady_run_is_refused` |
| O2 | A transient run writes `export_series.json`, every output time's face temperatures in one file, additive to ADR-0018, and rumi commits the file phos-core's reader is tested on | given a hand tet mesh with `opt:0` and one other tag and exact-decimal temperatures at two times; when `write_export_series` writes the series and `write_export` each time's export; then the series is `version` 1 with `run`, `upstream`, `frame` `step`, `times_s`; for each time `i` and tag, `nodes` and `xyz_mm` equal that time's export and `T_K_series[i]` equals its `T_K` bit for bit; text to `ExportSeries` to text is the identity; the text equals the committed fixture `crates/rumi-mesh/tests/export_series.json` byte for byte; no `export.json` schema or test changed (`scripts/check-immutable.sh`) | property spec E5-06 item 7 and its Test plan row (`user` R8, rumi side): one source, exact equality, no tolerance | `crates/rumi-mesh/tests/export_series.rs::time_series_round_trips_every_output_time` |
| O3 | phos-core has its follow-up issue | given the issue body committed in the plan folder; when the orchestrator files it; then `Read rumi's time-series export (export_series.json) for transient STOP runs` is open in `ELEOptics/phos-core`, naming the format, `crates/rumi-mesh/schema/export_series.schema.json` and the fixture (both exist), its URL in this plan's Change log | user R8 (spec E5-06 item 7's follow-up; phos-core's own acceptance test reads the fixture) | the URL in the Change log; `test -f` on both paths |

## Non-goals

- ADR-0018's note on per-time `export.json` ([#3074]): adding a note to an accepted ADR is an amendment, the user's
  (`workflow.md`: an accepted ADR is never edited; roadmap-history Deferred, [#2765], the same kind). Spec E5-06 item 5
  already states how ADR-0018's sentence reads for a transient run, and the agent guide and `rumi-mesh`'s docs name
  `export_series.json`. [#3074] stays open beside [#2765] for the user's ADR batch.
- [#3160] (`thermal_transient` and `thermal_steady` share their `fixed` and `convection` conversions): the issue's own
  trigger is "the next time either tool's conversions change", and AT changes neither; today the extraction adds two
  functions to remove one copy (the issue's words).
- `time_s` on `modal`, or a transient run as `thermal_steady`'s input: spec E5-06 names only `structural_static`.
- Loads by face, tensors, joints and hexes on a transient run: AS's run carries spec E5-06's five steady fields only
  (PR [#3143]'s For the roadmap). Next plan if a v1.2 row asks.
- A `time_s` key in the structural run's `export.json`: spec E5-06 item 6 keeps it ADR-0018's version 1; the time is in
  the run's inputs and manifest.
- phos-core's reader: phos-core's issue, filed here, not built here (ADR-0014).
- A CLI fail-file for the new errors: `guide_matches_tools` counts the fail files (CR [#3148], rejected); the core and MCP
  tests cover the errors.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#3074] | related | ADR-0018 note: an ADR amendment is the user's (Non-goals; Decisions) |
| [#3160] | related | its trigger (a change to either tool's conversions) is not met by AT (Non-goals; Decisions) |
| [#2765] | related | ADR-0018's faces row: the user's ADR, as [#3074] |
| [#3165] | related | AS's step-cap test needle: `rumi-thermal` tests, not a consumer |
| [#3182] | related | `rumi-ccx`'s transient step cap: not a consumer |
| [#3192] | related | AS's `nodal_t` test helper: not a consumer |
| [#3193] | related | spec E5-06's first-order row wording: AS's Test plan, not items 6 and 7 |

## Constraints and assumptions

- Spec E5-06 items 5 to 7 and its Test plan rows for AT are the contract (approved, Core). Its Crate bullet lets AT
  rename entry points; item 1 says so in the spec in the same commit (ADR-0012).
- `time` goes on `StaticOptions` (ADR-0074, every field optional, `Default`), not `StaticInput` as spec E5-06 says
  (`:24`, `:151`): all 40 `StaticOptions` literals end in `..` (default or another options value), while `StaticInput`
  has no default and is built field by field in 27 test files, which a new field would force to change (tests are
  immutable, ADR-0011).
- `rumi-structural`'s library never depends on `rumi-thermal` (its crate doc): it names the transient tool by its
  manifest string `rumi-thermal-transient`, makes the key as `rumi_thermal`'s `key_of` does (`format!("{}", t)`, spec
  E5-06 item 5) and checks it against `times.json`'s `keys` (spec `:157`: "the stored times from `times.json`").
- The time check comes after the run lookup and before the stale check (spec E5-06 item 6). In the core, `open_thermal`
  (`crates/rumi-structural/src/lib.rs:346`) does `Run::open` then `check_upstream`: it takes the time and calls
  `stored_time` between the two. The MCP tool does its own lookup and `check_upstream` (`tools.rs:1754`, `:1772`) and
  calls the same `stored_time` between them.
- A run input `time` is added only when `time` is `Some`, so every steady structural run keeps its id (as `pressure`
  and `gravity` do, `lib.rs:771`).
- A structural run at one time records every file of the transient run as its upstream outputs
  (`rumi-jobs/src/lib.rs:158`), so a change to another time's files makes it stale; correct (the transient run is one
  upstream, spec E5-06 item 6), and the guide's `structural_static` row says so.
- `rumi-jobs` needs no change: `hash_tree` recurses into `t/<key>/` (`rumi-jobs/src/lib.rs:362`).
- Adding `export_series.json` to a transient run changes no AS test: they assert the per-time files and named absences
  (`crates/rumi-thermal/tests/transient.rs:154-165`, `crates/rumi-mcp/tests/transient.rs:75`).
- "Bit for bit": the series and each export are written by `serde_json` from the same `f64`s (`build_export` per
  time), so their number texts are equal; the tests compare parsed values of equal texts, which `serde_json`'s inexact
  float parse (`11-quirks.md`, 2026-12-01) cannot split.
- Items 1, 2, 4 and 5 list three or four files: one or two source files plus the README, spec and guide that describe
  the behaviour and must change in the same commit (`workflow.md`, Docs). No split gains anything.
- Gmsh tests fail, never skip, without the tools (`scripts/setup.sh`). Parallel waves off.
- Assumption: the orchestrator can file an issue in `ELEOptics/phos-core` with
  `gh api repos/ELEOptics/phos-core/issues -f title=... -F body=@<file>` (no `--repo`, no URL). If the headless hook
  refuses it, item 8 stops and escalates; the user files the committed body. Item 8 is last, so a refusal leaves no
  acceptance test skipped.

## Decisions

- ADRs relied on: ADR-0018 (export, version 1, unchanged), ADR-0010 (provenance; `rumi-jobs` unchanged), ADR-0011
  (tests immutable), ADR-0012 (spec revisions), ADR-0014 (rumi knows no optics; phos-core reads files), ADR-0074 (one
  static run entry point, `StaticOptions`). No new ADR: the export's form, an addition, is the director's (Decision
  rights), and spec E5-06 item 7 fixes it with the user's approval.
- Roadmap deviation, the director's (scope inside the row, Decision rights `Choose, add or reorder rows`): row AT's
  Scope says "Takes [#3074] and [#3160]"; this plan takes neither (Non-goals). The publish commit drops that sentence from
  row AT and adds both to `roadmap-history.md`'s Deferred, [#3074] beside [#2765] (the user's ADR batch), [#3160] on its own
  trigger. The plan PR's Summary says so.
- Core changes, approved with this plan:
  - Spec E5-06 (approved spec): `StaticOptions::time` for `StaticInput::time` in the Crate bullet (`:24`) and item 6
    (`:151`) (item 1).
  - Spec E8-01 (approved spec): `structural_static`'s `time_s` field, its three errors in the `invalid_request` row,
    the ordering paragraph's time check after the run lookup and before `stale_run` (item 2); the transient run's file
    list gains `export_series.json` (item 5).
  - Public API phos-core or phos consumes, additive only: `rumi_structural::StaticOptions` gains `time`;
    `rumi_mesh` gains `ExportSeries`, `SeriesFace` and `write_export_series`; `structural_static` gains `time_s`; a
    transient run gains `export_series.json`. No existing key, field or type changes.

## Milestones

### M1: `structural_static` at a time ✅ done 2026-12-13 GitHub: `P3194 M1: structural_static at a time`

Demo: `rumi thermal_transient` on the triplet, then `rumi structural_static` with `"time_s": 5` and `"time_s": 20` on
its run id: two run ids whose `export.json` `u_mm` on `opt:0` differ; the same request without `time_s` prints
`invalid_request: time: thermal run <id> is transient: time_s is required; stored: 5, 20`. Proves: O1

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#3195] | `rumi_structural`: `StaticOptions::time: Option<Time>`; `pub fn stored_time(thermal: &Run, time: Option<Time>) -> Result<Option<String>, Error>` (a `rumi-thermal-transient` run needs a time whose `{}` key is in `times.json`'s `keys`; any other run refuses one; each `Error::Failed { what: "time" }` with spec E5-06 item 6's texts; a `times.json` that does not read or parse is `Error::Failed { what: "io" }`); `open_thermal` takes the time and calls it between `Run::open` and `check_upstream`; `static_run` reads `t/<key>/nodal.json` and adds the run input `time` (the key) only when given; O1's acceptance tests written skipped in the same item (they set the new field, so they cannot compile before it) | one checked function because the MCP tool must call it between its own lookup and `check_upstream` and a library caller must get the same errors in the same order; considered the stored keys from `thermal.manifest.outputs` (already in memory, no parse error path), ruled out by spec E5-06 `:157` ("the stored times from `times.json`", the index AS wrote for this reader) | `crates/rumi-structural/src/lib.rs`, `crates/rumi-structural/README.md`, `agent_docs/specs/E5-06-thermal-transient.md` (`:24`, `:151`), `crates/rumi-structural/tests/at_time.rs` (spec E5-06 Test plan's file: `structural_at_a_time_equals_the_run_on_its_stored_result`, `a_transient_run_needs_a_time`, `a_time_not_stored_is_refused`, `a_time_on_a_steady_run_is_refused`, each `#[ignore = "#3195: ..."]`) | `lib.rs` unit: `stored_time_keys_a_half_second` (a 0.5 s key), `a_bad_times_json_is_io` (runs made with `rumi_jobs::Run`) |  |
| [#3196] | `structural_static`: request field `time_s` (seconds, optional); the thermal lookup takes `rumi-thermal` or `rumi-thermal-transient` (any other tool stays `run_not_found`); `stored_time` between the lookup and `check_upstream`; `what: "time"` maps to `invalid_request`. Invocation: `rumi structural_static req.json` with `"time_s": 5` prints the run id; without it on a transient run, `invalid_request: time: thermal run <id> is transient: time_s is required; stored: 5, 20` | forced (spec E5-06 item 6 and spec E8-01's ordering paragraph, which AT amends: `invalid_request` for the time, after the run lookup, before `stale_run`) | `crates/rumi-mcp/src/tools.rs`, `docs/agent-guide.md` (the `structural_static` row with `time_s` and its staleness on any file of the transient run, the `invalid_request` row), `agent_docs/specs/E8-01-mcp-tools.md` (the field, the ordering paragraph, the error row) | `tools.rs` unit (runs made with `Run::create`, as `tools.rs:2541`): `a_transient_thermal_run_needs_time_s`, `time_s_on_a_steady_run_is_invalid`, `a_time_error_comes_before_stale_run`, `a_mesh_run_as_thermal_run_id_is_run_not_found` | 1 |
| [#3197] | Unskip O1 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-structural/tests/at_time.rs` | O1's four tests green | 2 |
| [#3205] | `rumi-mcp` README: a row-AT paragraph on `structural_static`'s `time_s` (review M1 round 1, finding 1) | forced (CLAUDE.md: a crate's README is updated in the item that changes it; the row-AT paragraph beside `loads-by-face`, `materials-2`, `interface-layers`) | `crates/rumi-mcp/README.md` | none (doc only); `scripts/check.sh --fast` | 3 |
| [#3206] | The guide's `run_not_found` Fix and spec E8-01's `invalid_request` Core source name the transient run and `stored_time` (review M1 round 1, findings 2 and 3) | forced (the two cells [#3196] left; within the plan's approved Core change to spec E8-01, item 2) | `docs/agent-guide.md`, `agent_docs/specs/E8-01-mcp-tools.md` | none (doc only); `scripts/check.sh --fast` | 3 |
| [#3207] | `rumi-mcp` README: the blank line before [#3205]'s row-AT paragraph (review M1 round 2, finding 1) | forced (Markdown joins two paragraphs with no blank line between them) | `crates/rumi-mcp/README.md` | none (doc only); `scripts/check.sh --fast` | 4 |

### M2: The time-series export and phos-core's follow-up ✅ done 2026-12-13 GitHub: `P3194 M2: time-series export and phos-core follow-up`

Demo: `rumi thermal_transient` on the triplet; `jq '.times_s, (.faces["opt:0"].T_K_series | map(.[0]))' <run>/export_series.json` prints `[5, 20]` and the first `opt:0` node's temperature at each time, equal to
`jq '.faces["opt:0"].T_K[0]' <run>/t/5/export.json` and `t/20/`; phos-core's issue linked. Proves: O2, O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#3198] | `rumi_mesh`: `ExportSeries` and `SeriesFace` (wire types, `version` checked as `FieldExport`'s), `write_export_series(mesh, run, upstream, times: &[Time], fields: &[&[Temperature]]) -> String`, each time's `T_K` taken from `build_export`; the schema generated and committed; O2's acceptance test written skipped in the same item (it calls the new function, so it cannot compile before it) | one source because spec E5-06 item 7 wants `T_K_series[i]` bit for bit each time's `T_K`, and `build_export` is what `write_export` and `write_export_fields` with `Faces` serialise (`export.rs:88`, `:362`); considered a second gather of each face's nodes (two orderings to keep equal, the bug the spec rules out) | `crates/rumi-mesh/src/export.rs` (and its `lib.rs` re-export), `crates/rumi-mesh/schema/export_series.schema.json`, `crates/rumi-mesh/README.md`, `crates/rumi-mesh/tests/export_series.rs` (skipped) | `export.rs` unit: `committed_series_schema_matches_type`, `series_schema_pins_version_1`, `a_series_of_version_2_is_refused` | 3 |
| [#3199] | `rumi_thermal::run_transient_on_mesh` writes `export_series.json` from the solved fields (spec E5-06 algorithm step 5); the guide's transient paragraph and spec E8-01's file list name it | forced (spec E5-06 items 5 and 7 and algorithm step 5: the transient run writes its own top-level export; writing it in `rumi-mcp` would leave a library caller's run without it) | `crates/rumi-thermal/src/transient.rs`, `docs/agent-guide.md` (the `thermal_transient` paragraph), `agent_docs/specs/E8-01-mcp-tools.md` (the run's files), `crates/rumi-thermal/README.md` | `crates/rumi-thermal/tests/transient.rs::the_series_export_holds_every_output_time` (bar: each time's `T_K` on every face equals its `t/<key>/export.json`'s) | 4 |
| [#3200] | The fixture phos-core reads: `crates/rumi-mesh/tests/export_series.json`, the text O2's test writes from its hand mesh, committed | forced (spec E5-06 item 7: "a fixture AT commits under `crates/rumi-mesh/tests/`" that AT's round-trip test writes; phos-core's acceptance test reads it); the values short exact decimals as `export_fields.rs`' generator | `crates/rumi-mesh/tests/export_series.json` | `crates/rumi-mesh/tests/export_series.rs::the_fixture_is_the_writers_text` (oracle: fixture, recorded from `write_export_series` at this item's commit; the values the test gives) | 4 |
| [#3201] | Unskip O2's acceptance test | forced (`workflow.md`, TDD: the last test item unskips them) | `crates/rumi-mesh/tests/export_series.rs` | `time_series_round_trips_every_output_time` green | 5, 6 |
| [#3202] | phos-core's follow-up issue: its body committed in the plan folder from spec E5-06 item 7 (title, the format, the schema path, the fixture path, `T_K_series[i]` per time, each `t/<key>/export.json` as the fallback, no rumi crate linked), then filed by the orchestrator in `ELEOptics/phos-core`, its URL in the Change log | forced (spec E5-06 item 7 and the row's exit: "phos-core's issue filed"); committed first so the filed text is reviewable and a refused filing leaves the user a ready body; last, so a refusal leaves no test skipped | `agent_docs/plans/3194-transient-consumers/phos-core-issue.md` | `test -f` on the schema and fixture the body names; the issue's URL in the Change log | 7 |
| [#3213] | `rumi-mesh` README: the series test runs, and the fixture test is named (stale-doc CR [#3212]) | forced (CLAUDE.md: a crate's README is updated in the item that changes it; [#3201] left `:111` saying the test is ignored) | `crates/rumi-mesh/README.md` | none (doc only); `grep -n "ignored until"` prints nothing; `scripts/check.sh --fast` | 7 |
| #3217 | `run_transient_on_mesh`'s rustdoc and the `rumi-mcp` README name `export_series.json` (review M2 round 1, CRs #3214 and #3215) | forced (CLAUDE.md: a crate's README is updated in the item that changes it; #3199 left both lists of the run's files) | `crates/rumi-thermal/src/transient.rs` (doc comment), `crates/rumi-mcp/README.md` | none (doc only); `scripts/check.sh --fast` | 8 |
| #3216 | `rumi_mesh`: `export_series.json`'s version has its own `SERIES_VERSION` and check (review M2 round 1, finding 3) | its own constant because the series and `export.json` are separate formats (spec E5-06 item 7) and one shared check would refuse every series once `export.json` moves on; considered a const-generic `known_version` (one function for two formats, an error naming neither) | `crates/rumi-mesh/src/export.rs` | `export.rs` unit: `a_series_version_error_names_export_series_json` | 8 |
| #3220 | `rumi-thermal`: rewrap `run_transient_on_mesh`'s rustdoc line #3217 left at 181 characters (review M2 round 2, finding 1) | forced (the file's doc comments wrap at about 110; rustfmt does not wrap comments) | `crates/rumi-thermal/src/transient.rs` (doc comment) | none (doc only); `awk 'length>120'` prints nothing; `scripts/check.sh --fast` | 13 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The triplet transient plus its structural runs are slow in debug | `at_time.rs` dominates `cargo test` | one transient run shared by the file's tests (built once, `OnceLock`, as other test files share a mesh), Tet4 at 2 mm, two output times, 20 steps; over 120 s is a course-check switch signal, and the error tests move to the bar |
| The headless hook refuses filing in another repo | O3's issue unfiled | item 8's body is committed; the stop escalates and the user files it |
| A key's text differs between `rumi-thermal` and `rumi-structural` | a stored time reads as unstored | `stored_time` matches against `times.json`'s `keys`; item 1's unit test covers a 0.5 s key |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-12-12 headless: plan critic (fable) applied: the spec's Test plan names (`at_time.rs`, `export_series.rs`) and
  oracle (`solve_elastic` fed the stored `T_K`) replace the draft's own; `open_thermal` takes the time so a library
  caller's time error also precedes `stale run`; error texts carry the `time: ` prefix `Error::Failed` displays; the
  phos-core filing moved last; a `run_not_found` test for a non-thermal run; the `times.json` read cited to spec `:157`;
  a wall-time switch signal; the staleness note in the guide row. (row: Choose, add or reorder rows)
- 2026-12-12 headless: [#3074] and [#3160] left out of row AT (Decisions, roadmap deviation). (row: Choose, add or reorder rows)
- 2026-12-12 headless: approved (step 5); no contested Approach cell. (row: Choose, add or reorder rows)
- 2026-12-13 headless: backlog [#3205] into M1 (row: milestone acceptance within the plan)
- 2026-12-13 headless: backlog [#3206] into M1 (row: milestone acceptance within the plan)
- 2026-12-13 headless: backlog [#3207] into M1 (row: milestone acceptance within the plan)
- 2026-12-13 headless: M1 accepted: every O1 oracle is a machine oracle (spec E5-06), no `proposed` ADR (row: milestone acceptance within the plan)
- 2026-12-13 headless: review M1 round 3 backlog [#3208] (row [#3207]'s `After` cell named an issue): fixed here, the plan file is the orchestrator's (row: milestone acceptance within the plan)
- 2026-12-13 course check M1 planned (user, [#3209]): continue
- 2026-12-13 headless: stale-doc CR [#3212] (`crates/rumi-mesh/README.md:111`, left by [#3201]) accepted as [#3213] in M2; not Core (row: milestone acceptance within the plan)
- 2026-12-13 headless: phos-core's follow-up filed from `3194-transient-consumers/phos-core-issue.md` (#3202): https://github.com/ELEOptics/phos-core/issues/5726 (row: milestone acceptance within the plan)
- 2026-12-13 headless: review M2 round 1 CRs #3214 and #3215 (stale docs, not Core) accepted as #3217 (row: milestone acceptance within the plan)
- 2026-12-13 headless: backlog #3216 into M2 (row: milestone acceptance within the plan)
- 2026-12-13 headless: backlog #3220 into M2 (row: milestone acceptance within the plan)
- 2026-12-13 #3222 (user): go
- 2026-12-13 headless: Plan end catch-up with `origin/main`: `catchup.sh` printed `clean` (merge e59c66e3).
- 2026-12-13 headless: re-verified `CLAUDE.md`'s commands: every script and path it names exists, `scripts/check.sh` takes `--fast` and `--full`, `DOCS_RE` is in `scripts/workflow.env`, `rumi tools` lists the tools (`thermal_transient` among them), the three `rumi-mcp-*` binaries are declared, Gmsh is in `tools/oracle-gmsh/.venv/bin`; the full `scripts/check.sh` was green at the start of this run.
- 2026-12-13 headless: Status done; roadmap row AT done. (row: milestone acceptance within the plan)
- 2026-12-13 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts)

[#2765]: https://github.com/ELEOptics/rumi/issues/2765
[#3074]: https://github.com/ELEOptics/rumi/issues/3074
[#3128]: https://github.com/ELEOptics/rumi/issues/3128
[#3143]: https://github.com/ELEOptics/rumi/issues/3143
[#3148]: https://github.com/ELEOptics/rumi/issues/3148
[#3160]: https://github.com/ELEOptics/rumi/issues/3160
[#3165]: https://github.com/ELEOptics/rumi/issues/3165
[#3182]: https://github.com/ELEOptics/rumi/issues/3182
[#3192]: https://github.com/ELEOptics/rumi/issues/3192
[#3193]: https://github.com/ELEOptics/rumi/issues/3193
[#3194]: https://github.com/ELEOptics/rumi/issues/3194
[#3195]: https://github.com/ELEOptics/rumi/issues/3195
[#3196]: https://github.com/ELEOptics/rumi/issues/3196
[#3197]: https://github.com/ELEOptics/rumi/issues/3197
[#3198]: https://github.com/ELEOptics/rumi/issues/3198
[#3199]: https://github.com/ELEOptics/rumi/issues/3199
[#3200]: https://github.com/ELEOptics/rumi/issues/3200
[#3201]: https://github.com/ELEOptics/rumi/issues/3201
[#3202]: https://github.com/ELEOptics/rumi/issues/3202
[#3205]: https://github.com/ELEOptics/rumi/issues/3205
[#3206]: https://github.com/ELEOptics/rumi/issues/3206
[#3207]: https://github.com/ELEOptics/rumi/issues/3207
[#3208]: https://github.com/ELEOptics/rumi/issues/3208
[#3209]: https://github.com/ELEOptics/rumi/issues/3209
[#3212]: https://github.com/ELEOptics/rumi/issues/3212
[#3213]: https://github.com/ELEOptics/rumi/issues/3213
