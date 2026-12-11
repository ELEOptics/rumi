# Plan #3128: Transient thermal: implicit Euler, the `thermal_transient` tool and its oracles

Status: approved 2026-12-10
Branch: `plan/3128-transient-thermal` PR: #3143 Depends on: plan #3050 (spec E5-06, done) Roadmap: `agent_docs/roadmap.md`, row AS
Course check: M2 — the riskiest assumption is the lumped capacity matrix (spec E5-06 item 2), and its hardest test is CalculiX on every node of the bar at t = 10 s next to the stepped face, where lumped and consistent differ most; M1's closed form is exact for a lumped matrix and cannot show it. Switch signals: M2's measured largest rumi-to-CalculiX difference at dt = 1 s above 1 K (the spec's trigger for a CR to the consistent matrix), or above 0.5 K at dt = 0.25 s (the spatial part alone, since the temporal part shrinks with dt)

## Problem

R8 (transient thermal) is v1.1's first outcome. An optical engineer wants a lens barrel's temperature at chosen times after a
heater turns on or the ambient steps, not only its steady state, and today rumi solves steady conduction only. Spec E5-06
(approved 2026-12-08, plan #3050) fixes the contract: implicit Euler at a fixed dt with a lumped capacity matrix, a
`thermal_transient` tool whose run stores each output time as a steady-form result, and a CalculiX transient step as the
reference. Row AS builds it; row AT (the structural read at a time, the time-series export) and the v1.2 rows that edit
`rumi-thermal` and `rumi-fem` wait on it.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | An agent runs `rumi thermal_transient <request.json>` (or the MCP tool) and gets a run whose every output time is a steady-form result (`t/<key>/nodal.json`, `fields.json`, `export.json`, `result.vtk`, and `times.json`), matching lumped-capacitance cooling; the same request again returns the same run id without rewriting it; an output time off the dt grid is refused | given `fixtures/step/bar.step` (Gmsh, Tet4, 5 mm) with every face a film `h` to `T_inf`, k = 1e6 W/(m K) (Bi <= 1e-5), rho and cp chosen so lambda dt = 0.01, outputs at 25, 50 and 100 steps; when `rumi_mcp::call("thermal_transient", ...)` runs it; then every node of each `t/<key>/nodal.json` is within check (2)'s rule `0.6 lambda^2 t dt exp(-lambda t) abs(T0 - T_inf)` of `T_inf + (T0 - T_inf) exp(-lambda t)`, `times.json` lists the three keys ascending, the run has no top-level `nodal.json`; a second identical call returns the same id with the run directory's bytes and mtimes unchanged; a request with an output time 1.5 dt is `invalid_request` naming the time and the nearest multiples | closed-form lumped-capacitance cooling and its backward-Euler error rule (spec E5-06 Test plan, check (2); Hughes 1987 ch. 8); spec E2-04 (reuse) | `crates/rumi-mcp/tests/transient.rs::thermal_transient_cools_the_bar_as_the_closed_form`, `::a_repeated_thermal_transient_is_a_hit`, `::an_output_time_off_the_step_grid_is_refused` |
| O2 | rumi's transient field agrees with CalculiX's `*HEAT TRANSFER, DIRECT` on the same mesh | given the bar's `C3D4` deck with real `*DENSITY` and `*SPECIFIC HEAT`, the z = 0 face stepped, the lateral faces under a film; when `rumi_ccx::run_thermal_transient` and `run_transient_on_mesh` run at dt = 1 s and dt = 0.25 s; then at t = 10, 20 and 40 s every node is within `TRANSIENT_XCHECK_T`, set by the spec's rule (3 times the measured largest difference at dt = 1 s, rounded up to 1, 2 or 5 times a power of ten, never below 1e-4 K); a difference above 1 K at dt = 1 s stops with a CR to the consistent matrix (spec E5-06 Test plan) | reference CalculiX 2.23 (`tools/oracle-calculix`, ADR-0016; cards from spike #3054) | `crates/rumi-ccx/tests/cross_check.rs::bar_transient_matches_calculix` |
| O3 | The lumped scheme is right on the bar beyond the closed form: it matches the slab series, converges first order in dt, tends to `thermal_steady`, and never undershoots | given the bar (Tet4, 5 mm, k 167, rho 2330, cp 700), the z = 0 face stepped by 100 K and the rest insulated; when `run_transient_on_mesh` runs at the spec's dt; then (a) the Richardson value `2 T_{dt/2} - T_dt` at the insulated end at t = 40 s is within `TRANSIENT_SLAB_T` of the 400-term series; (b) `(T_dt - T_dt/2)/(T_dt/2 - T_dt/4)` at dt = 4, 2, 1 s is inside `TRANSIENT_ORDER_RATIO` (1.7, 2.3); (c) with z = 0 fixed, a film and a source, at t_end = 30 slowest time constants and dt <= tau/10 every node is within `TRANSIENT_STEADY_T` of `run_steady_on_mesh`'s `nodal.json`; (d) at dt = 0.01 s no node leaves [T0, T1] by more than `TRANSIENT_STEADY_T` | closed-form Carslaw and Jaeger 1959 §3.3 (slab series); property first order in dt (metamorphic: halve dt); property long-time limit = `thermal_steady`; property bounded field (spec E5-06 item 2) | `crates/rumi-thermal/tests/transient.rs::bar_matches_the_slab_series_after_richardson`, `::error_is_first_order_in_dt`, `::long_time_limit_equals_thermal_steady`; `crates/rumi-fem/tests/transient.rs::lumped_field_stays_between_its_extremes` |

Also green by the end (spec E5-06's Test plan, written by the items that build the code they test):
`crates/rumi-fem/tests/transient.rs::lumped_cooling_matches_the_closed_form` (checks (1) and (2)),
`::doubling_capacity_and_time_changes_nothing`, `::a_run_factorizes_once`; `crates/rumi-thermal/tests/transient.rs::a_second_call_is_a_hit_with_the_same_id`, `::a_time_off_the_step_grid_is_refused`.

## Non-goals

- `structural_static` at a time, `export_series.json` and the phos-core follow-up issue: row AT (spec E5-06 items 6 and 7; #3074).
- The loads by face (`fixed_faces`, `flux`, `power`), `heat_source`, `conductivity_tensors`, `joints` and `export` on a transient
  run: spec E5-06 item 4 takes the five steady fields that existed when it was approved (`mesh`, `fixed`, `convection`,
  `conductivity_w_per_m_k`, `heat_generation_w_per_m3`); `deny_unknown_fields` refuses the others. Next plan, if a v1.2 row
  (`loads-by-face`, `interface-layers`, `materials-2`) asks for them on a transient run.
- Hex8 and Wedge6 cells in a transient run: `not_implemented` (`rumi_fem::tets_only`), no outcome of R8 names them. Next plan
  with AW's hex lenses if R9 asks.
- Time-varying loads, adaptive dt, checkpoints and restart, a steady field as the start, Crank-Nicolson, a consistent capacity
  matrix, reactions of a transient run, Tet10 capacity, time 0 as an output time: spec E5-06's Out of scope.
- A `hit` field in the tool's result: spec E8-01's Out of scope; the hit test reads the run directory.
- A `rumi-cli` change: `rumi` dispatches over `rumi_mcp::tools()` (`crates/rumi-cli/src/main.rs:74`), so the new tool reaches the
  CLI with the table entry; `guide_matches_tools` proves it.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #2968 | absorb | `tolerance.rs`'s over-long doc lines (153, 215 and 506 today); M1 item, `reuse`, since this plan adds constants to that file |
| #3069 | supersede | check (2)'s lambda dt, dt and n are stated since #3116 (PR #3062, merged): "lambda dt = 0.01 and 100 steps" at `agent_docs/specs/E5-06-thermal-transient.md:250` |
| #3070 | absorb | M1 spec item: the long-time-limit test keeps z = 0 fixed, dt <= tau/10, the margin restated |
| #3071 | absorb | M1 spec item states the Richardson dt pair and calls 0.0154 K the spike's Richardson residual; M3's measure item sets `TRANSIENT_SLAB_T` from rumi's own residual |
| #3072 | absorb | M1 spec item splits the constant: `TRANSIENT_STEP_REL` (the grid check) and `TRANSIENT_CCX_TIME_REL` (matching a `job.dat` table time), each with a value and its reason |
| #3073 | absorb | M1 spec item: an output time whose key is longer than 64 bytes is `invalid_request`; the run item implements it |
| #3075 | absorb | M1 spec item keeps `times.json` and says why: the index AT's structural reader and its "stored: ..." error read without the series file, written by AS before AT's export exists |
| #3076 | absorb | M1 spec item: `TRANSIENT_ALGEBRA_REL` justified from steps times eps times the system's condition number |
| #3077 | absorb | M1 spec item: "K + H", not "K" |
| #3118 | absorb | M1 spec item: check (2) "pins its step, lambda dt = 0.01 and 100 steps (check (1) also runs 100 steps)" |
| #3074 | related | ADR-0018's note on per-time `export.json`: row AT's |
| #542 | related | `inp.rs`'s manual attribution; the transient cards cite spike #3054, the old attribution stays with #542 |
| #565 | related | two copies of the finite check in `inp.rs`; not this row's behaviour |
| #567 | related | `rumi-ccx` `Error::Model` docs; the transient runner documents its own causes |

## Constraints and assumptions

- Spec E5-06 is the contract (approved, Core). ADR-0012 lets AS revise it saying so in its commit; the M1 spec item does the
  backlog revisions first, so every later item implements the revised text.
- `solve_conduction_with`'s assembly (`crates/rumi-fem/src/assemble.rs:256`, `solve_elements`) already builds K, H and f with
  Dirichlet by elimination and one faer sparse Cholesky; the transient reuses it. A steady result must not change by a bit:
  the existing steady tests are the guard.
- `rumi_ccx::inp::Model` already takes `density` per region (row `modal`, ADR-0066) and writes `*INITIAL CONDITIONS` from
  `t_ref` (`inp.rs:443`), so the spec's density convention needs no new card; only `*SPECIFIC HEAT`, the transient step and the
  multi-table reader are new.
- `rumi-jobs`' `finish` hashes every file under the run recursively (`crates/rumi-jobs/src/lib.rs:362`), so `t/<key>/` needs no
  `rumi-jobs` change (spec E5-06 item 5).
- Gmsh and CalculiX tests fail, never skip, without the tools (`scripts/setup.sh`).
- Parallel waves off: one item at a time. AR (plan #3052) and the user's lane PR #3115 run beside this plan with no shared
  file (AS touches no `rumi-fem` `Cargo.toml` and not `tests/hex_cells_valid.rs`); whichever merges second re-runs the gate.
- Assumption: a run of the bar at dt = 0.01 s over 1 s (100 steps) and the long-time run (about 300 steps) each take seconds
  in debug, since each step is one back-substitution (spec's cost rule). If not, the item says so and the test runs fewer steps
  with its reason.

## Decisions

Relies on: ADR-0002 (clean room: CalculiX cards from the manual and spike #3054 only), ADR-0009 (no bare `f64`: `Time`),
ADR-0010 (provenance through `rumi-jobs`), ADR-0011 (tests immutable: no existing test changes), ADR-0012 (spec revisions by AS),
ADR-0016 (CalculiX as the reference), ADR-0018 (each `t/<key>/export.json` is version 1, unchanged), ADR-0024 (Tet10 solved on
corners), ADR-0058 (`tets_only`). No new ADR: every choice with an alternative is decided in spec E5-06.

Core changes approved with this plan:

- `rumi-core` units: `Time` (seconds) in `crates/rumi-core/src/lib.rs`; `CONVENTIONS.md` Units gains the row `Time \| s \| Time`. `CONVENTIONS.md` asks an ADR for a change; the decision record here is spec E5-06 item 4, which the user approved on #3066 and which names this line ("time in s", Core, listed in AS's plan), as unit rows came in with the user's decision commit 2e136acf; no separate ADR.
- `rumi-core::tolerance`: `TRANSIENT_ALGEBRA_REL`, `TRANSIENT_SCALE_REL`, `TRANSIENT_STEP_REL`, `TRANSIENT_CCX_TIME_REL`,
  `TRANSIENT_SLAB_T`, `TRANSIENT_ORDER_RATIO`, `TRANSIENT_STEADY_T`, `TRANSIENT_XCHECK_T`, each with unit, kind and reason; the
  wraps of #2968.
- Spec E5-06 (`agent_docs/specs/E5-06-thermal-transient.md`): the backlog revisions above, and M2's and M3's measured constants.
- Spec E8-01 (`agent_docs/specs/E8-01-mcp-tools.md`): the `thermal_transient` tool, its request fields, the `_s` suffix, its errors.
- The CalculiX protocol (`agent_docs/oracles/calculix.md`): `*SPECIFIC HEAT` with real `*DENSITY` in a transient deck, the
  `*HEAT TRANSFER, DIRECT` step and the multi-table `job.dat`.
- Public API: `rumi_fem::solve_transient`, `rumi_thermal::run_transient_on_mesh` and `run_transient_meshed`,
  `rumi_ccx::run_thermal_transient`, `rumi_ccx::dat::read_series`, `rumi_ccx::inp::Model::specific_heat` and
  `Step::Transient`: additions only; phos calls rumi through the tools, and a new tool is additive.

## Milestones

### M1: `rumi thermal_transient` end to end, on lumped cooling GitHub: `P3128 M1: thermal_transient end to end`

Demo: from `crates/rumi-mcp`, `cargo run -q -p rumi-cli --bin rumi -- thermal_transient tests/demo/bar_cooling.json --runs "$TMPDIR/as-demo"` prints the run id; `ls "$TMPDIR/as-demo/<id>/t"` shows the three output
times; opening `t/<key>/result.vtk` of each in ParaView shows the bar cooling uniformly; the test prints each time's largest
error against the closed form beside its bound. Proves: O1

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2968 reuse | Wrap `tolerance.rs`'s doc lines over 120 characters (153, 215, 506); row AS takes it (roadmap row AS's Scope) | doc-only wrap because rustfmt does not reflow comments and this plan adds eight constants to the file; considered leaving it to the backlog, ruled out since the next reader of the file is this plan's workers | `crates/rumi-core/src/tolerance.rs` | `cargo fmt --check` and rustdoc (`scripts/check.sh --fast`) |  |
| #3129 | Spec E5-06 revisions from the backlog: #3070 (long-time test keeps z = 0 fixed, dt <= tau/10, margin restated), #3071 (the Richardson dt pair, 1 s and 0.5 s, and 0.0154 K named the spike's Richardson residual), #3072 (`TRANSIENT_STEP_REL` 1e-9 for the grid check, `TRANSIENT_CCX_TIME_REL` for a `job.dat` time printed to 8 digits, each with its reason), #3073 (a key over 64 bytes is `invalid_request`), #3075 (`times.json` kept, its reason), #3076, #3077, #3118; and two notes the code since the spec makes true: a mesh with hexes or wedges is `not_implemented` (ADR-0058), and the request takes the five steady fields only | one spec item first because the approved spec is the contract every later item implements and ADR-0012 lets AS revise it saying so in its commit; considered fixing each finding in the item whose test it touches, ruled out since the step-grid constant, the key rule and `times.json` are each read by two items (the run, the tool, M2's reader) | `agent_docs/specs/E5-06-thermal-transient.md` | none (spec text; the M1 review reads it against the issues it closes) | #2968 |
| #3130 | `rumi-core` additions M1 needs: `Time` (seconds), the `CONVENTIONS.md` units row and `crates/rumi-core/README.md`'s unit list; the constants `TRANSIENT_ALGEBRA_REL`, `TRANSIENT_SCALE_REL` and `TRANSIENT_STEP_REL` with the values and reasons the revised spec gives | forced (spec E5-06 item 4, which the user approved on #3066, names the newtype and the `CONVENTIONS.md` line; ADR-0009: no bare `f64` in a public signature). The three constants here, not in the items whose tests read them, because one Core commit keeps `tolerance.rs` out of the fem and thermal items' Files; considered each constant in its first user's item, ruled out since that puts four or five files in those items | `crates/rumi-core/src/lib.rs`, `crates/rumi-core/src/tolerance.rs`, `CONVENTIONS.md`, `crates/rumi-core/README.md` | `rumi-core` unit test `time_is_stored_in_seconds`; rustdoc | #3129 |
| #3131 | O1 acceptance tests, skipped: the three of O1 through `rumi_mcp::call("thermal_transient", <json>)`, with the closed form and check (2)'s rule computed in the test | through `rumi_mcp::call` with a JSON request, the cooling test reading the committed demo request so the demo cannot rot, because it compiles before the tool exists and runs the whole chain the user calls (`rumi` dispatches over the same table); considered the spec's per-crate tests as O1's acceptance tests, ruled out since they need the solver's and the run's signatures before the first item | `crates/rumi-mcp/tests/transient.rs`, `crates/rumi-mcp/tests/demo/bar_cooling.json` (the request the cooling test reads, `step_path` `../../fixtures/step/bar.step`) | the three O1 tests, ignored (`#[ignore = "#3131: ..."]`) | #3129 |
| #3132 | `rumi_fem::solve_transient(mesh, &TransientInput, steps) -> Transient { temperature: Vec<Vec<Temperature>>, factorizations }`: lumped C (`rho cp V/4` per tet corner, V in m^3), `A = C/dt + K + H` factorized once, `T_0 = t0` everywhere, fixed nodes at their value from step 1, one back-substitution per step, the field copied at each requested step (Tet10: mid-edge nodes the edge mean); hexes or wedges `NotImplemented`; `solve_elements`' assembly split into one private function both solves call; README | the assembly split out of `solve_elements` because the spec's scheme is K, H and f "exactly as `solve_conduction_with` builds them" and a copy would drift; considered a `C/dt` option on `solve_elements`, ruled out since the steady solve would then carry a time loop and reactions the transient has no meaning for. `factorizations` a field of the result, counted where `sp_cholesky` is called, because the spec's cost rule asks an exact count; considered a global atomic counter, ruled out since parallel tests share it | `crates/rumi-fem/src/transient.rs` (new; `mod` line in `lib.rs`), `crates/rumi-fem/src/assemble.rs`, `crates/rumi-fem/README.md` | `crates/rumi-fem/tests/transient.rs`: `lumped_cooling_matches_the_closed_form` (checks (1) on one equifacial tet and (2) on a 10 mm cube, k 1e6), `doubling_capacity_and_time_changes_nothing`, `a_run_factorizes_once`; every steady test in `rumi-fem` unchanged | #3130 |
| #3133 | `rumi_thermal::run_transient_on_mesh` and `run_transient_meshed`: the request checks of spec items 3 and 4 (dt, t0, rho, cp finite and > 0; output times non-empty, ascending, > 0, on the dt grid within `TRANSIENT_STEP_REL`, key <= 64 bytes; one rho and cp per region), run tool `rumi-thermal-transient` upstream `[mesh]`, inputs hashed with `dt` and each time as `{}` text; `t/<key>/{nodal,fields,export}.json` and `result.vtk` as the steady run writes them, `times.json`, no `reactions.json` and nothing top-level; the request checks exposed as `TransientRunInput::check()` so the tool calls the same rule before meshing (as `HeatField::check`, `crates/rumi-thermal/src/lib.rs:164`); the steady run's convection loop (`lib.rs:665`) and its nodal, fields, export and VTK writer moved into functions both runs call, `fixed_selection` reused as it is; README | a module beside the steady run sharing its convection check and writer because a transient face must be checked exactly as a steady one (both fixed and convective, a negative h); considered a `time` option on `steady_run_general`, ruled out since that function also carries flux, power, tensors and joints, which the transient refuses (Non-goals). Per-time files written by the steady writer's code moved into a function both call, so `t/<key>/nodal.json` parses with the steady reader (AT's precondition) | `crates/rumi-thermal/src/transient.rs` (new; `mod` and re-exports in `lib.rs`), `crates/rumi-thermal/src/lib.rs`, `crates/rumi-thermal/README.md` | `crates/rumi-thermal/tests/transient.rs`: `a_second_call_is_a_hit_with_the_same_id`, `a_time_off_the_step_grid_is_refused`, `each_bad_transient_request_is_refused` (one table: dt, t0, rho, cp not positive or not finite; times empty, unordered or <= 0; a key over 64 bytes; a missing or extra region), `each_output_time_is_a_steady_form_result` (each `t/<key>/nodal.json` equals `solve_transient`'s field at that step, bit for bit); every steady test unchanged | #3132 |
| #3134 | The `thermal_transient` tool: a `ThermalTransientRequest` DTO (`deny_unknown_fields`; the five steady fields plus `t0_k`, `dt_s`, `output_times_s`, `density_kg_per_m3`, `specific_heat_j_per_kg_k`), `TransientRunInput::check()` called before meshing (`invalid_request`; a region error `unknown_region`), both meshers, the table entry and dispatch, `rumi-mcp-thermal` lists it; spec E8-01 amended (tool table, fields, `_s` suffix, error rows); the guide's Tools row and a paragraph on the run layout. `rumi thermal_transient req.json --runs runs` prints `<64 hex run id>`; `rumi thermal_transient bad.json` prints `error: invalid_request: output_times_s[0] = 1.5 s is not a multiple of dt_s = 1 s (nearest: 1 s, 2 s)` and exits 1 | a new tool, not a `time` field on `thermal_steady`, because spec E5-06 item 5 gives the run its own tool name so a reader tells the two apart by manifest; considered a mode flag on `thermal_steady`, ruled out by that item. The checks through `check()` because one rule and one message serve the API and the tool; considered the DTO's own checks, as `thermal_steady` does for h, ruled out since they would copy the grid and key rules. Table, guide and E8-01 in one item because `guide_matches_tools` (`crates/rumi-cli/tests/contract.rs:44`) fails on any one alone | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/src/lib.rs` (and `server.rs`'s thermal line and its doc at `:26`), `agent_docs/specs/E8-01-mcp-tools.md`, `docs/agent-guide.md`, `crates/rumi-mcp/README.md`, `crates/rumi-cli/README.md` (its tool list) | unit tests in `tools.rs`: an off-grid time is `invalid_request` and a missing region `unknown_region`, before meshing (as `thermal_steady`'s at `tools.rs:2190`); new `crates/rumi-mcp/tests/stdio.rs::the_thermal_server_lists_thermal_transient` (`Server::tool_names`) (no CLI fail file: CR #3148 rejected) | #3133 |
| #3135 | Unskip O1 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-mcp/tests/transient.rs` | the three O1 tests | all above |
| #3155 | CR #3153 (review M1 round 1): the guide's and E8-01's Gmsh lines name `thermal_transient`; the guide's `unknown_region` fix names `density_kg_per_m3` and `specific_heat_j_per_kg_k` | doc edit at the three lines the review names because the tool meshes through `run_transient_meshed` like `thermal_steady`; considered a general "every meshing tool" phrase, ruled out since the lines list tools by name | `docs/agent-guide.md`, `agent_docs/specs/E8-01-mcp-tools.md` | `cargo test -p rumi-cli --test contract` stays green | |
| #3156 | CR #3154 (review M1 round 1): `k_input` generalised in place to `region_input<T: Copy>(m, value: fn(T) -> f64)`, called for k, rho and cp; the `by_region` closure and inline map blocks gone | one function for every by-region hash input because the bytes are identical and a second copy would drift; considered leaving the closure, ruled out by the review (no reason recorded for it) | `crates/rumi-thermal/src/lib.rs`, `crates/rumi-thermal/src/transient.rs` | every `rumi-thermal` test unchanged and green (run ids are the guard) | |
| #3157 | Review M1 round 1 finding 3 (backlog, pulled in): `check()` refuses more than 1e8 steps to the last output time as `invalid_request`; spec E5-06 item 3 states the cap | 1e8 because it is the range `TRANSIENT_STEP_REL`'s reason already claims; considered no cap (the spec's 64-byte key rule bounds the key only), ruled out since 1e18 steps hang the server | `crates/rumi-thermal/src/transient.rs`, `agent_docs/specs/E5-06-thermal-transient.md` | `crates/rumi-thermal/tests/transient.rs::a_run_over_the_step_cap_is_refused` | |
| #3158 | Review M1 round 1 finding 4 (backlog, pulled in): two output times on one step are `invalid_request` naming both | in `check()` because the request rule belongs there and `solve_transient`'s own check reports `solve_failed`; considered mapping the solver's error, ruled out since its message names neither time | `crates/rumi-thermal/src/transient.rs` | `crates/rumi-thermal/tests/transient.rs::two_times_on_one_step_are_refused` | |
| #3159 | Review M1 round 1 finding 5 (backlog, pulled in): a time below dt/2 names one nearest multiple | one multiple when floor and ceil (both at least 1) agree because the message then repeats itself; considered dropping the `.max(1.0)`, ruled out since time 0 is not an output time | `crates/rumi-thermal/src/transient.rs` | `crates/rumi-thermal/tests/transient.rs::a_time_below_half_a_step_names_one_multiple` | |

### M2: CalculiX's transient step on the same mesh GitHub: `P3128 M2: CalculiX transient reference`

Demo: `cargo test -p rumi-ccx --test cross_check bar_transient -- --nocapture` prints, per dt and time, the largest node
difference between rumi and CalculiX beside `TRANSIENT_XCHECK_T`; the job directory's `job.inp` shows the spike's cards. Proves: O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3136 | `inp::Model` gains `specific_heat` by region (`*SPECIFIC HEAT`, given only for a transient deck); `inp::Step::Transient { convection, dt, total }` writes `*HEAT TRANSFER, DIRECT, SOLVER=SPOOLES`, `<dt>, <total>`, the films as the steady step, and `*NODE PRINT, NSET=NALL, FREQUENCY=1` / `NT` | the spike's cards (#3054) because ccx 2.23 accepted them with no warning and fixed increments; considered `*TIME POINTS` to print only the output times, ruled out since the spike did not run it (the spec allows it only as a verified size optimisation) | `crates/rumi-ccx/src/inp.rs` | inline: `transient_step_writes_the_spikes_cards` (expected text: spec E5-06, The CalculiX deck), `specific_heat_is_written_per_region`; every steady, static and frequency deck test unchanged | #3135 |
| #3137 | `dat::read_series(text, node_count) -> Vec<(Time, Vec<Temperature>)>`: one entry per `temperatures for set NALL and time <t>` table, ascending, the time from the header: the text split at each such header and each block passed to the existing `read` | split and reuse `read` because `read`'s one-table behaviour must not change (spec E5-06, protocol changes) and a second row parser would repeat the duplication #565 names; considered making `read` return every table, ruled out since its callers and tests read one | `crates/rumi-ccx/src/dat.rs` | inline: `read_series_returns_each_table_with_its_time` (two tables in the layout spec E5-06's Protocol changes give, oracle: spec E5-06), a malformed header time is `Error::Dat` | #3135 |
| #3138 | `rumi_ccx::run_thermal_transient(mesh, &TransientCase, runs_root) -> TransientResult { run, series }`: real density and specific heat, `t_ref` = t0, the step at dt to the last output time, keeping the tables whose time matches an output time within `TRANSIENT_CCX_TIME_REL` (others, like the remainder increment, ignored); Tet10 refused as `run_thermal`; `agent_docs/oracles/calculix.md` protocol; `TRANSIENT_CCX_TIME_REL`; README | in `lib.rs` beside `run_thermal` because it reuses `run_job` and the fixed-node selection; considered a `Step` variant run by `run_thermal`, ruled out since its result is a series, not one table | `crates/rumi-ccx/src/lib.rs`, `agent_docs/oracles/calculix.md`, `crates/rumi-core/src/tolerance.rs`, `crates/rumi-ccx/README.md` | `crates/rumi-ccx/tests/transient.rs::transient_run_keeps_the_output_times` (bar, dt = 1 s, outputs 2 and 4 s: exactly two tables, at those times; fails, never skips, without `ccx`) | #3136, #3137 |
| #3139 | O2 acceptance test, skipped: `bar_transient_matches_calculix`, with `TRANSIENT_XCHECK_T` provisional at 1 K (the spec's stop threshold) | forced (`workflow.md`, TDD: the first test item writes them skipped, after the API it calls exists, as plan #2980's M1 did) | `crates/rumi-ccx/tests/cross_check.rs`, `crates/rumi-core/src/tolerance.rs` | `bar_transient_matches_calculix`, ignored | #3138 |
| #3140 | Measure and unskip: set `TRANSIENT_XCHECK_T` by the spec's rule from the measured largest difference at dt = 1 s, the measurement in its comment and the spec's Test plan row. Stop: a difference above 1 K at dt = 1 s (a CR to change spec E5-06 item 2 to the consistent matrix) | forced (spec E5-06 Test plan's rule; `workflow.md`, TDD: the last item unskips; CLAUDE.md: learning in `agent_docs/knowledge/` in the same item) | `crates/rumi-core/src/tolerance.rs`, `crates/rumi-ccx/tests/cross_check.rs`, `agent_docs/specs/E5-06-thermal-transient.md`, `agent_docs/knowledge/11-quirks.md` (append: the measured lumped-versus-CalculiX gap and where it peaks) | `bar_transient_matches_calculix` | #3139 |

### M3: the lumped scheme against the slab series, order in dt, steady limit and bounds GitHub: `P3128 M3: transient accuracy on the bar`

Demo: `cargo test -p rumi-thermal --test transient -- --nocapture` and `cargo test -p rumi-fem --test transient
lumped_field -- --nocapture` print the Richardson value against the series, the three order differences and their ratio, the
largest gap to `thermal_steady`, and the field's extremes against [T0, T1]; the insulated end's T(t) against the series
at dt = 1, 0.5 s is printed as a table beside them. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3141 | O3 acceptance tests, skipped, with the 400-term slab series in the test; the constants `TRANSIENT_SLAB_T` (provisional 0.05 K), `TRANSIENT_ORDER_RATIO` (1.7, 2.3), `TRANSIENT_STEADY_T` (1e-9 K, reason as revised) | forced (`workflow.md`, TDD: the first item writes them skipped); the tests sit in the files spec E5-06's Test plan names | `crates/rumi-thermal/tests/transient.rs`, `crates/rumi-fem/tests/transient.rs`, `crates/rumi-core/src/tolerance.rs` | the four O3 tests, ignored | #3140 |
| #3142 | Measure and unskip: run the four; set `TRANSIENT_SLAB_T` to 3 times rumi's measured Richardson residual, rounded up to 1, 2 or 5 times a power of ten, the measurement in its comment and in spec E5-06's Test plan row; if the bar's K has a positive off-diagonal and (d) measures an excursion, replace (d)'s bound by the measured excursion and say so in the spec (its own rule) when the excursion is at most 0.1 K. Stop: the order ratio outside (1.7, 2.3) (the roadmap's kill criterion; a CR), a Richardson residual above 0.5 K (ten times the provisional constant), or an excursion above 0.1 K (a CR: the spec's no-undershoot reason for the lumped matrix no longer holds) | forced (spec E5-06's Test plan: "AS measures it and may revise the constant, saying so in its commit", ADR-0012; `workflow.md`, TDD: the last item unskips; CLAUDE.md: learning in `agent_docs/knowledge/`) | `crates/rumi-core/src/tolerance.rs`, `agent_docs/specs/E5-06-thermal-transient.md`, the two test files, `agent_docs/knowledge/11-quirks.md` (append: the lumped spatial error on 5 mm tets and the bar's K sign) | the four O3 tests | #3141 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The lumped matrix's spatial error on 5 mm tets is larger than the slab bound or CalculiX's 1 K stop | M2 or M3 cannot pass; R8's kill criterion | the spec's rules: M2's 1 K trigger is a CR to the consistent matrix, the user's (course check, switch signals above); M3 measures and sets the slab constant |
| The assembly split changes a steady result's bits | every steady run id's files change, existing tests may fail | the fem item's stop condition: any existing steady test red is a stop, not a test edit (ADR-0011) |
| ccx prints a table for the floating-point remainder increment (spike: `4.4e-15`) | a spurious time in the series | the runner keeps only tables at an output time within `TRANSIENT_CCX_TIME_REL` |
| The bar's Tet4 mesh has an obtuse dihedral giving K a positive off-diagonal | (d) fails by a small excursion | the spec's own rule: measure, replace the bound, say so (M3 measure item), a CR above 0.1 K |
| Test time: 100-step and 300-step runs in debug | slow gate | one factorization per run; the item reports the wall time in its commit (the spec's measurement) |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-12-11 headless: review M1 round 1: 2 blocking filed as CR #3153 and CR #3154, accepted by the orchestrator (they keep every invariant and stay in plan scope; E8-01's amendment is approved with this plan), fix items #3155 and #3156 (row: milestone acceptance within the plan)
- 2026-12-11 headless: backlog #3157, #3158, #3159 into M1 (row: milestone acceptance within the plan); #3160 left in the backlog (not smaller today)
- 2026-12-11 CR #3148 (user, #3149): reject drop the CLI fail file; the rumi-mcp unit test covers invalid_request
- 2026-12-10 headless: plan critic (fable): applied 12 of 13 findings: M2 and M3 swapped so the CalculiX check, the lumped matrix's hardest test, is the course check (finding 1); a counted excursion signal (2); one `check()` for the run and the tool (3); the demo request committed and read by O1's test (4); a stdio listing test and a CLI fail file (5, 6); a table test of the refusals (7); #2968's row note (8); `rumi-core` and `rumi-cli` READMEs and `11-quirks.md` in Files (9); the M1 constants moved into the `rumi-core` item (11); spec E5-06 as the oracle of the deck and `job.dat` texts (12); the PR plot dropped for a printed table (13). Finding 10 (an ADR for the `CONVENTIONS.md` row) answered in Decisions instead: spec E5-06 item 4, user-approved, is the decision record, as the earlier unit rows came in with the user's decision commit; an ADR would restate it (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-12-10 headless: planned row AS from spec E5-06 and the roadmap row; scope, issue buckets and the approval decided under "Choose, add or reorder rows" (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
