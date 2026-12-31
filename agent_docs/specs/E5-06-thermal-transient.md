# E5-06 ([#3055]): Transient thermal, implicit Euler at a fixed dt, output times as steady results

- Status: approved 2026-12-08 (plan [#3050]; by the user's `approve` on [#3066], the escalation of [#3055], ADR-0012)
- Revised 2026-12-10 by row AS (plan [#3128], ADR-0012), the backlog of review M1 of plan [#3050]: [#3070], [#3071], [#3072],
  [#3073], [#3075], [#3076], [#3077], [#3118], and two notes the code since the spec makes true (hexes and wedges, the
  request's fields).
- Amended by CR [#3630] (the user approved the phrase on 2026-12-31): of two `job.dat` tables that match an output time, the nearest is taken ([#3182]).
- Source: Hughes, *The Finite Element Method* (Dover reprint of 1987, 2000), ch. 8 (the generalized trapezoidal
  family, the backward-Euler member alpha = 1; first-order accuracy); Zienkiewicz, Taylor and Zhu, *The Finite
  Element Method: Its Basis and Fundamentals*, 7th ed., ch. 3 (the Galerkin conduction and Robin terms
  `solve_conduction_with` already uses) and the transient-heat chapter of the same book (the lumped capacity
  matrix); Carslaw and Jaeger, *Conduction of Heat in Solids*, 2nd ed. 1959, ch. 3, §3.3 (the slab series), as
  plan [#3050] and spike [#3054] cite it. Chapter and section numbers of the two textbooks are to be confirmed against
  the book by AS when it writes the first test; the Carslaw and Jaeger section is the one the spike summed.
  The CalculiX cards are from the pinned `ccx` 2.23's manual and the spike's runs ([#3054]), never its source (ADR-0002).
- Crate: five crates (item 11 of the plan's Behaviour). Public entry points, which AS and AT may rename; the
  contract is the behaviour:
  - `rumi-core`: `units::Time` (seconds), `Time::new(f64)`, `Time::value(self) -> f64`; the tolerance constants of
    the Test plan.
  - `rumi-fem`: `solve_transient(mesh: &VolumeMesh, input: &TransientInput<'_>, steps: &[usize]) -> Result<Vec<Vec<Temperature>>, Error>`
    with `TransientInput { k: &[Conductivity], rho: &[Density], cp: &[SpecificHeat], source: &[HeatGeneration], fixed: &BTreeMap<usize, Temperature>, convection: &[ConvectiveFace], t0: Temperature, dt: Time }`
    (`k`, `rho`, `cp` one per tet; `steps` ascending step counts; one temperature field per entry of `steps`).
  - `rumi-thermal`: `run_transient_on_mesh(mesh: &VolumeMesh, mesh_run: &RunId, input: &TransientRunInput<'_>, runs_root: &Path) -> Result<RunId, Error>`
    and `run_transient_meshed(...)` beside it, as `run_steady_on_mesh` and `run_steady_meshed` are.
  - `rumi-structural`: `StaticOptions` gains `time: Option<Time>` (ADR-0074: every optional input is an options field); `run_static_with` and `run_static_on_mesh` keep their
    signatures.
  - `rumi-mesh`: `write_export_series(...)`, beside `write_export` (ADR-0018), and a committed schema
    `schema/export_series.schema.json` generated like `export.schema.json`.
  - `rumi-ccx`: `write_model` takes the density per region as an option; `write_transient_step(dt: Time, total: Time, ...)`;
    `read_dat_series(path) -> Vec<(Time, Vec<NodeValue>)>` beside the one-table reader.
  - `rumi-mcp`, `rumi-cli`: the `thermal_transient` tool and the `time_s` field (E8-01, amended by AS and AT).

## Purpose

R8 (v1.1): a body at one temperature is heated or cooled through fixed faces, films and a source, and the caller
wants its field at chosen times. `thermal_transient` steps implicit Euler at a fixed dt and stores each output time
the caller names as a steady-form result; `structural_static` takes a transient run and a time; one time-series
file holds every output time for phos-core. This spec decides the scheme, the capacity matrix, the layout, the
request and the export so that rows AS (solver, tool, CalculiX step) and AT (consumers, export, phos-core
follow-up) can be planned without a question. Neither spec E2-04 nor ADR-0018 changes.

## Inputs and preconditions

Each decision below names the alternative it rules out.

### 1. The scheme

`(C/dt + K + H) T_{n+1} = (C/dt) T_n + f`, with `K` the conduction matrix, `H` the consistent Robin film matrix and
`f` the consistent source and film load, all exactly as `solve_conduction_with` builds them
(`crates/rumi-fem/src/assemble.rs:66`); `C` the capacity matrix (item 2); loads and fixed temperatures constant in
time; Dirichlet by elimination as in the steady solve. The matrix is the same at every step, so it is factorized
once (faer sparse Cholesky, as the steady solve) and each step is one back-substitution. `T_0` is the initial
temperature (item 3) at every node, a fixed node included: the fixed value applies from the first step on (a step
at t = 0, as the spike's deck). Backward Euler is first order in dt (Hughes ch. 8) and unconditionally stable.
Ruled out: Crank-Nicolson and any higher-order scheme (R8's property is first order; Crank-Nicolson rings on the
step at a fixed face); an explicit scheme (a stability limit of order h^2/alpha, 0.04 s on the bar's 5 mm tets);
adaptive dt (dropped by the user on 2026-12-05).

### 2. The capacity matrix: lumped

`C` is diagonal: each tet adds `rho cp V / 4` to each of its four corner nodes, `V` in m^3 (the mesh is in mm;
`solve_conduction_with` already converts to m, and `C` is in J/K with rho in kg/m^3 and cp in J/(kg K)). Per region,
as conductivity is (item 4). On a Tet10 mesh it is Tet4 on the corners and each mid-edge node takes the mean of its
edge's two corners at every stored time, exactly as the steady path (ADR-0024: no Tri6 or quadratic capacity
integral is asked for by any outcome).
Why lumped: the spike ([#3054]) shows CalculiX's step on the bar's tets undershoots the initial temperature next to
a stepped face, minimum -2.54 K at dt = 0.01 s (79 of 190 nodes below the initial 0 K) and -2.49 K at dt = 0.001 s,
while at dt = 1, 2, 4 s every node stays above it. That is the signature of a consistent capacity matrix (inferred
from the behaviour, not from CalculiX's source) and it disappears above about h^2/(6 alpha), 0.04 s there. A field
that dips below its start, or above the hottest boundary, is a wrong temperature on an optical face that phos-core
reads; a lumped diagonal capacity never does that on a mesh whose K + H has no positive off-diagonal (the consistent Robin H has positive off-diagonals, h A / 12, so the film matters as well as K). The price is a
larger difference from CalculiX at the dt the oracle uses, which the Test plan bounds by measurement (rule in the
Test plan) and not by a figure no run produced.
Ruled out: the consistent matrix (matches CalculiX more closely, but undershoots by 2.5 percent of the step at small
dt, which AS's tests at dt = 0.01 s would show as a failure of positivity); a lumped-consistent blend (a free
parameter nothing asks for).

### 3. The initial temperature and the times

Uniform `t0_k` only. The transient run then keeps `[mesh]` as its one upstream (`mesh_run_of`,
`crates/rumi-structural/src/lib.rs:163`, wants exactly one), and `export.json`'s `upstream` for the run stays
`[mesh]`. Ruled out: a steady run's field as the start (a second upstream the structural reader refuses; Out of scope).
`dt` is finite and > 0. `output_times` is non-empty, finite, strictly ascending and every entry > 0 (time 0 is the
caller's own `t0_k`; storing it would copy the request). Each output time must be an integer multiple of `dt`:
`|t/dt - round(t/dt)| <= TRANSIENT_STEP_REL * round(t/dt)`; the run takes `round(t/dt)` steps to it. Otherwise
the request is `invalid_request`, its detail naming the time and the nearest multiples. A last time over 1e8 steps (`round(t/dt) > 1e8`) is also `invalid_request`, its detail naming the step count and the cap. Two output times that round to one step are also `invalid_request`, its detail naming both. A time whose key (item 5)
is longer than 64 bytes is also `invalid_request`: Rust's `{}` text of `1e-300` is 302 characters, over a file
system's 255-byte name limit, and `t/<key>/` would fail with an io error. 64 bytes holds every time a run can
reach (a 17-digit mantissa and a point), so the rule bites only on absurd inputs.
A mesh with hexes or wedges is `not_implemented` (the lumped capacity is Tet4's; `rumi_fem::tets_only`, ADR-0058),
as Tet10's mid-edge nodes are not integrated (item 2). Ruled out: rounding a time
to the nearest step (a result stored under a time it is not at), and a shorter last step (a second matrix and a
second factorization).

### 4. The request `thermal_transient` and the time unit

The `thermal_steady` fields (`mesh`, `fixed`, `convection`, `conductivity_w_per_m_k`, `heat_generation_w_per_m3`;
E8-01) and, new:

- `t0_k`: number > 0 (finite), the uniform initial temperature.
- `dt_s`: number > 0, finite, the step.
- `output_times_s`: array of numbers, as item 3.
- `density_kg_per_m3`: object, region name to number > 0, one entry per region (as `conductivity_w_per_m_k`).
- `specific_heat_j_per_kg_k`: object, region name to number > 0, one entry per region.
  Unknown fields are an error (E8-01). A missing or extra region is `unknown_region`; a non-positive or non-finite
  `dt_s`, time, `t0_k`, density or specific heat, an empty or unordered `output_times_s`, or a time that is not a
  multiple of `dt_s`, two times on one step, a last time over 1e8 steps, or a time whose key is over 64 bytes, is `invalid_request`. The request takes the five steady
  fields above and the five new ones, and no other: `fixed_faces`, `flux`, `power`, `heat_source`,
  `conductivity_tensors`, `joints` and `export` of a steady run are refused as unknown fields (E8-01). Every other error kind is E8-01's (`stale_run`, `solve_failed`, `unknown_face`).
  The time unit is seconds, suffix `_s`, a new entry in E8-01's suffix list. In public signatures it is
  `rumi_core::Time` (ADR-0009: no bare `f64`); AS adds the newtype and a line to `CONVENTIONS.md`'s units ("mm, K,
  rad, Pa internally; time in s", Core, listed in AS's plan). Ruled out: milliseconds or an hour unit (CalculiX is SI
  and rho cp is in SI); a dimensionless step count in the request (the caller thinks in seconds).
  The run id hashes `dt` and each output time as Rust's `{}` text of the `f64` (item 5) and every field above with
  the steady inputs, so the same request gives the same run id (spec E2-04; ADR-0010). AS amends E8-01: the tool
  count and table, the request fields, the `_s` suffix.

### 5. The run layout and the time key

One run, tool name `rumi-thermal-transient` (a distinct tool string, so a reader tells a transient run from a
steady one by its manifest), upstream `[mesh]`. Each output time's files live in a subdirectory of the run:

```
<run>/t/<key>/nodal.json     same shape as the steady run's
<run>/t/<key>/fields.json    same shape
<run>/t/<key>/export.json    ADR-0018, version 1, unchanged shape; `run` is the transient run's id
<run>/t/<key>/result.vtk     point data T_K
<run>/times.json             {"times_s": [<key as number>, ...], "keys": ["<key>", ...]}, ascending
<run>/export_series.json     item 7
```

`times.json` stays, though `export_series.json` repeats `times_s`: it is the small index AT's structural reader and its
`stored: ...` error read without opening the series file, and AS writes it before AT's export exists. Its `keys`
follow from `times_s` by the rule below and are kept so a reader never re-derives them.
`<key>` is the output time in seconds as Rust's `{}` text of the `f64` (the shortest decimal that round-trips:
`40`, `0.5`, `0.0000001`; never an exponent). A requested `time_s` is turned into its key the same way and must
equal a stored key exactly; there is no "nearest". `reactions.json` is not written for a transient run (a
backward-Euler step's boundary flow includes the storage term, so the steady reaction has no meaning; no outcome asks).
There is no top-level `nodal.json`, `fields.json` or `export.json` in a transient run: a reader that opens one
gets a file error, never the wrong time's field. Ruled out: a top-level `nodal.json` holding the last time (a
request without a time would silently read it), and an index key (`t/0003`; it depends on the list's order and the
caller must count).
Spec E2-04 is unchanged: `finish` hashes every regular file under the run directory recursively
(`crates/rumi-jobs/src/lib.rs:363`, `hash_tree`), so `outputs` lists `t/40/nodal.json` and the rest, a hit rechecks
them, and `check_upstream` and `stale_run` work as for any run. No checkpoint and no restart: the state after the last
step is not stored and a longer run is a new request. ADR-0018's sentence "every thermal and structural run writes
`export.json` in its run directory" holds per output time (each `t/<key>/` is a steady-form result) and for steady runs;
the transient run's own top-level export is `export_series.json`.

### 6. `structural_static` at a time

New optional request field `time_s`: number. `rumi_structural::StaticOptions` gains `time: Option<Time>` (ADR-0074).

- `thermal_run_id` names a `thermal_transient` run (its manifest's tool): `time_s` is required, and the run reads
  `<thermal run>/t/<key>/nodal.json` with the steady read's parser (`crates/rumi-structural/src/lib.rs:259`, one
  function over a path; only the path differs).
- `thermal_run_id` names a steady run: `time_s` is `invalid_request` (`time_s given to a steady thermal run`).
- A transient run with no `time_s` is `invalid_request` (`thermal run <id> is transient: time_s is required`, naming
  the stored times from `times.json`); a `time_s` not among them is `invalid_request` (`time_s <t> is not stored; stored: ...`). These checks come after the run lookup and before `stale_run`, in E8-01's ordering paragraph
  (AT amends it).
- The structural run's inputs gain the key of the time (the `{}` text) beside its other inputs, and its upstream
  stays `[thermal]` (the whole transient run, hashed as one), so a different time is a different run id and the
  same time a hit. Its `export.json` stays exactly ADR-0018's version 1, with no `time_s`: a reader finds the time
  in the run's inputs and manifest. `upstream` stays `[thermal, mesh]`.
  Ruled out: a time picked by nearest match (a wrong time with no error); reading the time series file
  (the structural run needs the full node list, which `nodal.json` has and a face's export lacks).

### 7. The time-series export

One file `export_series.json` at the top of the transient run, an object:

| Key | Type | Meaning |
| -- | -- | -- |
| `version` | integer | `1`, the version of this file's format; a reader rejects an unknown one |
| `run` | string | the transient run's id |
| `upstream` | array of strings | `[mesh]` (ADR-0018's form) |
| `frame` | string | as ADR-0018 (`step`) |
| `times_s` | array of numbers | the output times, ascending, in seconds |
| `faces` | object | each boundary face tag to `{ "nodes", "xyz_mm", "T_K_series" }` |

`nodes` and `xyz_mm` are as in ADR-0018 (one list, since they do not change with time). `T_K_series` is an array with
one entry per `times_s` element, each an array of `T_K` over `nodes`, index for index; `T_K_series[i][j]` equals the
`T_K` of node `nodes[j]` in `t/<key_i>/export.json`, bit for bit (one source). The unit is in the key name, as ADR-0018
asks. The schema is generated by `schemars` 0.8 from the Rust type, committed as
`crates/rumi-mesh/schema/export_series.schema.json`, and a unit test keeps the two equal, as for `export.json`.
Additive to ADR-0018: no existing key changes name, type or unit, `export.json`'s schema and tests are untouched (the
row AT's Exit: "no export test changes"), and a version-1 reader of `export.json` never meets this file. This is a new
file and not a new key of `export.json`: a top-level `export.json` of the transient run carrying a `T_K` of the last
time plus a new `series` key would be read silently as the last time's field by a version-1 reader. A break
(a retyped `T_K`, an array of arrays under that key) is the kill criterion of row AQ, AS, AT, not this spec's choice.
No ADR: the form of a field export, an addition, is the director's decision, and the user approves it with this spec.
phos-core follow-up, filed by AT in `ELEOptics/phos-core`: title `Read rumi's time-series export (export_series.json) for transient STOP runs`; content: the file's format above and its schema path; phos-core reads `T_K_series` at the output time the
caller names and builds the same optical-face field it builds from `export.json` today, with no rumi crate linked
(ADR-0014); its acceptance test is reading a `export_series.json` AT's round-trip test writes (a fixture AT commits
under `crates/rumi-mesh/tests/`) and getting `T_K_series[i]` for each time; and it names `export.json` of each time
directory as the fallback form. This is the `user` oracle of R8.

## Outputs and postconditions

- A transient run (item 5) whose every stored time is a steady-form result: a field at each time that the steady
  read accepts.
- A second identical call is a hit (`hit: true`, same run id; spec E2-04).
- The long-time limit: the backward-Euler fixed point satisfies `K T = f`, the steady equations, so the fields tend to
  `thermal_steady`'s.
- Errors: items 3, 4, 6; the rest are E8-01's.

## Algorithm

1. Build K, H, f as the steady assembly does; build the lumped C (item 2). Convert the region maps to per-tet
   arrays by `rumi_mesh::per_region` (as `conductivity_w_per_m_k`).
2. Form `A = C/dt + K + H` with Dirichlet rows eliminated; factorize once. Degenerate: a part with no fixed node and
   no film is singular in the steady solve but not here (`C/dt` makes `A` positive definite), so it is accepted,
   an adiabatic body heating by its source only; its steady limit does not exist (no check needed, no error).
3. `T_0 = t0_k` everywhere; fixed nodes take their `t_k` from step 1 on.
4. For `n = 1 .. N` (`N = round(t_last/dt)`): `rhs = (C/dt) T_{n-1} + f`; back-substitute. At each step `n` equal to
   some `round(t_i/dt)`, copy the field (Tet10: set mid-edge nodes to the edge means) to the output list.
5. The tool writes `t/<key>/...`, `times.json`, `export_series.json`, through `Run::start` and `finish`.

## Conventions touched

`CONVENTIONS.md` Units: time in seconds, a new line (AS, Core). Density kg/m^3 and specific heat J/(kg K) are
already there (`rumi_core::{Density, SpecificHeat}`). Frame of the export: `step`, as ADR-0018.

## Complexity and performance budget

Assembly O(tets) once; one sparse Cholesky; each step one forward and back substitution, O(nnz(L)). A rule, not a
figure: **the matrix is factorized once per run**, so N steps cost one steady-class factorization plus N
substitutions. AS's test counts the factorizations of a 100-step run (one) and the commit message records the
measured wall-time ratio of that run to one `thermal_steady` call on the bar, as a measurement; no ratio is asserted
in advance. Output cost is O(nodes) per stored time, plus `T_K_series` over boundary nodes.

### The CalculiX deck (row AS's `rumi-ccx` step)

From the spike ([#3054]), accepted by `ccx` 2.23 with no `*ERROR` and no warning, on the bar's `C3D4` model block:

```
*MATERIAL, NAME=MAT1
*CONDUCTIVITY
<k>
*DENSITY
<rho>
*SPECIFIC HEAT
<cp>
*SOLID SECTION, ELSET=REGION1, MATERIAL=MAT1
*INITIAL CONDITIONS, TYPE=TEMPERATURE
NALL, <t0>
*BOUNDARY            (fixed faces at 11, as the steady deck)
*STEP, INC=<n>       (n = ceil(total / dt) + 1: the +1 covers the floating-point remainder increment)
*HEAT TRANSFER, DIRECT, SOLVER=SPOOLES
<dt>, <total>
*NODE PRINT, NSET=NALL, FREQUENCY=1
NT
*END STEP
```

`*HEAT TRANSFER, DIRECT` with `dt, total` takes fixed increments (every increment exactly dt in the `.sta`).
`*FILM` and `*DFLUX` cards stay as the steady writer emits them. Selecting output times: `FREQUENCY=n` prints every
n-th increment (verified: tables at 10, 20, 30, 40 for dt = 1, `FREQUENCY=10`), and the last increment is printed. The
spike did not try `*TIME POINTS`; AS writes `FREQUENCY=1` and keeps the tables whose time matches an output time, the nearest where two do
(relative `TRANSIENT_CCX_TIME_REL`: ccx prints the time to 8 significant digits, up to 5e-8 relative, so the grid constant
1e-9 would reject a valid table), and may verify `*TIME POINTS` as a size optimisation, saying so in its commit. A
floating-point remainder makes ccx log `the increment size exceeds the remainder of the step and is decreased to 4.4e-15`; no table is printed for it (spike); the reader ignores a table whose time is not an output time.
**Protocol changes (Core, `agent_docs/oracles/calculix.md`, made by AS):**

- Density: the steady and static decks keep `*DENSITY` 1 (the gravity convention, `inp.rs:157`), byte for byte, so
  no existing cross-check changes; a transient deck writes the real `*DENSITY` rho and `*SPECIFIC HEAT` cp. A deck
  has no gravity in a transient step, so the two conventions never meet in one deck; `write_model` takes the density
  as an option for that reason (considered: the real density everywhere with the gravity vector divided by it,
  ruled out because it changes every existing deck's hash and so every cross-check run id).
- `job.dat`: a step prints one table per kept increment, each with its own header
  ` temperatures for set NALL and time  0.1000000E+01` (the time in the header, 8 significant digits), a blank line,
  then one row per node (`<id>  <T, 7 digits>`), blocks ascending in one file (spike). The reader returns
  `Vec<(Time, table)>`; the one-table reader's behaviour at time 1.0 is unchanged. T resolves to 1e-4 K as before
  (`XCHECK_T` comment).

## Test plan

R8's oracles and bounds. "Row" is the row that writes the test. Every bound is a named `rumi-core::tolerance`
constant to add (with unit and justification in its comment, no inline epsilon), or a rule stated here. Names are
`snake_case` test functions in the crate's `tests/` unless a path says otherwise.

| Oracle (R8) | Test (path, name) | Row | Bound |
| -- | -- | -- | -- |
| `closed-form` lumped-capacitance cooling: a uniform body, every face a film `h` to `T_inf`, no conduction gradient: check (1) on one equifacial tet, check (2) on a general mesh | `crates/rumi-fem/tests/transient.rs`, `lumped_cooling_matches_the_closed_form` | AS | two checks: (1) on one equifacial tet (a regular tet, or any tet whose four faces have equal area) with every face a film, the discrete solution equals `T_inf + (T0 - T_inf)/(1 + lambda dt)^n` (exact for backward Euler with lumped C, `lambda = hA/(rho cp V)`; only on an equifacial tet, because node i sees film area (A - A_opposite(i))/3 against V/4 under the consistent Robin H, equal at every node only when the four faces have equal area, CR [#3067]) within `TRANSIENT_ALGEBRA_REL` (RelTol, 1e-10, dimensionless: round-off, bounded by steps x eps x the condition number of `A = C/dt + K + H`, 100 x 2.2e-16 x cond, which is 1e-10 while cond is about 4e3; the one-tet system is far below that and CR [#3067] measured 2e-11 at k = 1e6, so the bound has margin); (2), the one that runs on a general mesh with Biot number `Bi = h L / k <= 1e-5` (`L` the body's largest extent; e.g. k = 1e6 W/(m K), h = 10 W/(m^2 K), L = 10 mm), the exponential `T_inf + (T0 - T_inf) exp(-lambda t)` within `0.6 lambda^2 t dt exp(-lambda t) abs(T0 - T_inf)`, the leading backward-Euler error (Hughes ch. 8) with margin 1.2, a rule not a constant; the bound covers only the backward-Euler time error, so `Bi` keeps the conduction gradient (the spatial error of the lumped-C, consistent-H P1 model) below its margin: check (2) pins its step, lambda dt = 0.01 and 100 steps (check (1) also runs 100 steps; it is exact at any dt), because the Biot (spatial) error does not depend on dt while the bound is proportional to dt (at lambda dt = 0.001 the `Bi <= 1e-5` case fails, 6.75 times the bound; at lambda dt = 0.1 the time error alone uses the bound up to 0.997, CR [#3102]); at lambda dt = 0.01, on a 10 mm cube (48 tets) at k = 167, h = 10 (the bar's k) the ratio of error to bound is 4.3, at `Bi <= 1e-5` it is 0.83 to 0.89 (CR [#3097]); k = 1e6 stays well conditioned (CR [#3067] measured 2e-11) |
| `closed-form` slab series, Carslaw and Jaeger 1959 §3.3 | `crates/rumi-thermal/tests/transient.rs`, `bar_matches_the_slab_series_after_richardson` | AS | on the bar (Tet4, 5 mm, 10x10x100 mm, k 167, rho 2330, cp 700, z = 0 face stepped by 100 K, others insulated, t = 40 s), the Richardson value `2 T_{dt/2} - T_dt` at dt = 1 s and 0.5 s at the insulated end against the 400-term series within `TRANSIENT_SLAB_T` (TempTol). Set by AS (#3142) to 0.01 K: three times rumi's measured Richardson residual, 3.22e-3 K (Richardson 353.65372 K against the series 353.65694 K at 40 s, dt = 1 and 0.5 s, 9.66e-3 K rounded up to 1 times a power of ten). The provisional 0.05 K was three times 0.0154 K (0.03 percent of the 100 K step), which is the spike's Richardson residual (CalculiX, the same pair, spike [#3054]), not its spatial error alone: it holds the spatial error plus an O(dt^2) remainder of the same size (a fit of T = T\* + a dt + b dt^2 to the spike's dt = 4, 2, 1 s gives b = 0.00873, so the two-point value carries -2b = -0.0175 K of temporal error and T\* differs from the series by +0.033 K). The lumped matrix has its own spatial error, so AS measures it and may revise the constant, saying so in its commit (ADR-0012) |
| `property` first order in dt | `crates/rumi-thermal/tests/transient.rs`, `error_is_first_order_in_dt` (metamorphic: halve dt) | AS | the ratio `(T_dt - T_dt/2)/(T_dt/2 - T_dt/4)` at the insulated end, dt = 4, 2, 1 s, t = 40 s, inside `TRANSIENT_ORDER_RATIO` = (1.7, 2.3) (dimensionless; first order gives 2, and CalculiX on the same mesh measured 1.907, spike). Each difference is at least 100 times the 1e-4 K print resolution (the spike's differences were 5600 times), so the ratio is not noise. The kill criterion's "first order not observed after one CR" is this test |
| `property` long-time limit equals `thermal_steady` | `crates/rumi-thermal/tests/transient.rs`, `long_time_limit_equals_thermal_steady` | AS | on the bar with a film and a source, t_end = 30 slowest time constants (`tau = 4 rho cp L^2 / (pi^2 k)`, closed form), every node within `TRANSIENT_STEADY_T` (TempTol, 1e-9 K) of `run_steady_on_mesh`'s `nodal.json`, with z = 0 fixed (the slowest time constant is that of the bar with z = 0 fixed, about 40 s here; a film and no fixed face decays in about 388 s, slower) and dt \<= tau/10 (backward Euler decays as `(1 + dt/tau)^-N`: at dt = tau/10 and 30 tau, `1.1^-300` is 4e-13 of the 100 K step, 4e-11 K; at dt = 40 s it would be about 9e-8 K, over the bound). Two Cholesky solves of one `K` round at about 1e-12 of the step, 1e-10 K, one decade under the bound |
| `metamorphic` time scaling: `(rho cp, dt, times) -> (2 rho cp, 2 dt, 2 times)` gives the same fields | `crates/rumi-fem/tests/transient.rs`, `doubling_capacity_and_time_changes_nothing` | AS | every node within `TRANSIENT_SCALE_REL` (RelTol, 1e-10; `C/dt` is the same matrix, so only round-off differs) |
| `property` bounded field (the lumped capacity does not undershoot) | `crates/rumi-fem/tests/transient.rs`, `lumped_field_stays_between_its_extremes` | AS | on the bar at dt = 0.01 s, no node leaves `[T0, T1]` by more than `TRANSIENT_BOUND_T` (TempTol, 3e-2 K). The bar's K has a positive off-diagonal on its Tet4 mesh: the lumped field leaves the range by 2.844e-2 K (1.907e-2 K at step 1), so the bound `TRANSIENT_STEADY_T` (1e-9 K) is replaced by the measured excursion rounded up to one digit, as this rule says (spec revision, #3142, ADR-0012; under the rule's 0.1 K limit). Would hold with `TRANSIENT_STEADY_T` when `K` has no positive off-diagonal on that mesh; AS checks the bar's K first and, if a Tet4 has an obtuse dihedral edge giving one, reports the finding and replaces this bound by the measured excursion, saying so (spec revision, ADR-0012) |
| `reference` CalculiX transient `*HEAT TRANSFER` on the same mesh | `crates/rumi-ccx/tests/cross_check.rs`, `bar_transient_matches_calculix` (fails, never skips, without `ccx`) | AS | on the bar, dt = 1 s (and dt = 0.25 s), times 10, 20, 40 s, every node within `TRANSIENT_XCHECK_T` (TempTol). Rule: AS measures the largest difference at these times at dt = 1 s and sets the constant to 3 times it, rounded up to 1, 2 or 5 times a power of ten, with the measurement in the constant's comment. Measured (#3140, Tet4 5 mm): largest at dt = 1 s 1.651e-2 K (10 s), 5.169e-3 K (20 s), 5.237e-3 K (40 s); at dt = 0.25 s 1.777e-2, 4.602e-3, 5.435e-3 K; so the constant is 5e-2 K (3 x 1.651e-2 = 4.953e-2, rounded up). A difference above 1 K at dt = 1 s (twice CalculiX's own temporal error there, 0.56 K, spike) is not a bound to loosen: AS stops with a CR to change item 2 to the consistent matrix. Never below the 1e-4 K print resolution |
| `user` phos-core reads the time-series export | `crates/rumi-mesh/tests/export_series.rs`, `time_series_round_trips_every_output_time` (rumi side); the phos-core issue's acceptance text (item 7) | AT | none: exact (bit) equality of `T_K_series[i]` with each `t/<key_i>/export.json`, and `nodes`, `xyz_mm` equal; no tolerance |
| structural at a time (AT's Exit) | `crates/rumi-structural/tests/at_time.rs`, `structural_at_a_time_equals_the_run_on_its_stored_result` | AT | `u` of `structural_static` at an output time equals `solve_elastic` fed the `T_K` of that time's `nodal.json` exactly (the same parser, one `f64` per node): equal, no tolerance |
| reuse | `crates/rumi-thermal/tests/transient.rs`, `a_second_call_is_a_hit_with_the_same_id` | AS | `hit` true, same id, the run directory's bytes and mtimes unchanged (spec E2-04's rule) |
| errors | `crates/rumi-thermal/tests/transient.rs`, `a_time_off_the_step_grid_is_refused`; `crates/rumi-structural/tests/at_time.rs`, `a_transient_run_needs_a_time`, `a_time_not_stored_is_refused`, `a_time_on_a_steady_run_is_refused` | AS, AT | the error kinds of items 3, 4 and 6, with their details |
| cost rule | `crates/rumi-fem/tests/transient.rs`, `a_run_factorizes_once` | AS | factorization count 1 for a 100-step run (a counter in the solver, exact) |

- Two constants, one reason each ([#3072]): `TRANSIENT_STEP_REL` = 1e-9 (RelTol, dimensionless; the grid check of item 3:
  `t/dt` of two f64s differs from an integer by round-off near 1e-16 relative, and 1e-9 still tells consecutive multiples
  apart up to 1e8 steps); `TRANSIENT_CCX_TIME_REL` = 1e-7 (RelTol, dimensionless; matching a `job.dat` table time to an
  output time: ccx prints 8 significant digits, up to 5e-8 relative, so 1e-7 holds with a factor 2, and consecutive
  tables differ by 1/n relative, which is above 1e-7 up to 1e7 steps). Neither is the other's value: 1e-9 would reject a
  valid table and 1e-7 would accept an off-grid request.
- Unit: the rows above.
- Property: the long-time limit; the bounded field.
- Metamorphic: dt-halving (the order test); time scaling.
- Oracle: `closed-form`, `reference` (CalculiX 2.23, `tools/oracle-calculix`), `user`; each test file's header has
  its `oracle:` line.
- Checkers run: `rumi-validate` on the mesh before the run, as `thermal_steady` does (debug builds run them after
  every mutating operation).
- Corpus impact: none; no existing test changes (ADR-0011): `thermal_steady`, `structural_static` without `time_s`,
  `export.json`'s schema and every cross-check deck are unchanged.

## Out of scope

Time-varying loads (an ambient ramp, a switched heater): R8 names none; next plan if Phos's chain asks. Adaptive dt,
checkpoints and restart (dropped by the user, 2026-12-05). A steady run's field as the initial temperature (a second
upstream). Crank-Nicolson and any higher-order scheme. A consistent capacity matrix (item 2; a CR if the CalculiX
bound's trigger fires). Reactions of a transient run. Quadratic (Tet10) capacity. Time 0 as an output time. The
spec E8-01 text for `thermal_transient` and `time_s`, the `rumi-core` time unit, the tolerance constants, the schema
file, `agent_docs/oracles/calculix.md` and `CONVENTIONS.md` (all Core): AS and AT make them from this spec and list them in their
plans. Filing the phos-core follow-up: AT's.

[#3050]: https://github.com/ELEOptics/rumi/issues/3050
[#3054]: https://github.com/ELEOptics/rumi/issues/3054
[#3055]: https://github.com/ELEOptics/rumi/issues/3055
[#3066]: https://github.com/ELEOptics/rumi/issues/3066
[#3067]: https://github.com/ELEOptics/rumi/issues/3067
[#3070]: https://github.com/ELEOptics/rumi/issues/3070
[#3071]: https://github.com/ELEOptics/rumi/issues/3071
[#3072]: https://github.com/ELEOptics/rumi/issues/3072
[#3073]: https://github.com/ELEOptics/rumi/issues/3073
[#3075]: https://github.com/ELEOptics/rumi/issues/3075
[#3076]: https://github.com/ELEOptics/rumi/issues/3076
[#3077]: https://github.com/ELEOptics/rumi/issues/3077
[#3097]: https://github.com/ELEOptics/rumi/issues/3097
[#3102]: https://github.com/ELEOptics/rumi/issues/3102
[#3118]: https://github.com/ELEOptics/rumi/issues/3118
[#3128]: https://github.com/ELEOptics/rumi/issues/3128
[#3630]: https://github.com/ELEOptics/rumi/issues/3630
[#3182]: https://github.com/ELEOptics/rumi/issues/3182
