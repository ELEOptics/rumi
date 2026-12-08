# Plan #3050: Spec E5-06, transient thermal

Status: draft
Branch: `plan/3050-transient-thermal-spec` PR: #<pr> Depends on: none Roadmap: `agent_docs/roadmap.md`, row AQ
Course check: none — one milestone, and its only product is a spec the user approves on its issue (ADR-0012). Switch signal: none planned; the row's kill criterion (the spec needs a breaking change to ADR-0018's export or spec E2-04's run layout) stops the spec item instead

## Problem

R8 (transient thermal) is the first v1.1 outcome, and its code rows wait on a contract: AS builds the solver and the
`thermal_transient` tool, AT makes `structural_static` read a transient run at a time and writes the time-series
export phos-core will read. Backlog E5-06 is `[SPEC]`, so nothing of R8 may be coded until spec E5-06 is written and
the user approves it on its issue (ADR-0012). The user's 2026-12-05 answers already fix its shape (fixed dt, the
caller's output times, each output time stored as a steady result, no checkpoints and no restart, one time-series
export); what is missing is the written contract, its test plan with R8's oracles and bounds, and proof that R8's
CalculiX oracle runs a transient at all on the pinned `ccx` 2.23, whose only deck writer in rumi is steady
(`crates/rumi-ccx/src/inp.rs:210`).

## Ground truth (2026-12-08, `8fa51106`, MacMini1)

| Where | Today | So the spec |
| -- | -- | -- |
| `rumi_fem::solve_conduction_with` (`crates/rumi-fem/src/assemble.rs:66`) | steady `K T = f`: Tet4 conduction, consistent heat source, consistent Robin films, Dirichlet by elimination, faer sparse Cholesky; on Tet10 solves Tet4 on the corners and averages each mid-edge node (ADR-0024) | builds `(C/dt + K) T_{n+1} = C/dt T_n + f` on the same assembly, one factorization for a fixed dt; says which capacity matrix (lumped or consistent) and how Tet10 mid-edge nodes are handled (as ADR-0024's steady path, or not) |
| `rumi_materials` (`crates/rumi-materials/src/lib.rs:26`, `:32`), `rumi_core::{Density, SpecificHeat}` | each material already carries `rho` (kg/m³) and `cp` (J/(kg·K)); no solver reads them | takes ρ and cp by region, as `thermal_steady` takes conductivity (ADR-0020: materials by value) |
| `thermal_steady` (spec E8-01, Inputs; `crates/rumi-thermal/src/lib.rs`) | request: the `mesh` object (Gmsh or in-house), `fixed` planes, `convection` faces, conductivity per region, a uniform source; writes `nodal.json`, `fields.json`, `export.json` (ADR-0018) and `result.vtk`; upstream: the mesh run | gives `thermal_transient`'s request as these fields plus dt, the output times, the initial temperature, ρ and cp; loads constant in time |
| `structural_static` (`crates/rumi-structural/src/lib.rs:180`, `:259`) | `thermal_run_id` only; reads the thermal run's `nodal.json` (`T_K` per node) and its one upstream mesh run | says how a request names a time, where each output time's `nodal.json` lives so this read is unchanged, and the error for a transient run without a time or a time not stored |
| Spec E2-04 (run reuse, `agent_docs/specs/E2-04-run-cache.md`, Algorithm step 5) | `finish` hashes every regular file under the run directory into `outputs`; reuse and the stale check rest on those hashes | stores every output time inside the one transient run, so reuse and `stale_run` work unchanged (row note: AQ changes neither E2-04 nor ADR-0018) |
| ADR-0018 (`export.json`, version 1) | one object per run: `version`, `run`, `upstream`, `frame`, `faces` with `nodes`, `xyz_mm`, `T_K`, `u_mm`; a new key is additive, a renamed or retyped one is version 2 and a phos-core follow-up | gives the time-series export as an addition a version-1 reader ignores or never opens; names the phos-core follow-up issue AT files |
| `rumi-ccx` (`crates/rumi-ccx/src/inp.rs:210`, `:243`) and `tools/oracle-calculix` | steady `*HEAT TRANSFER, STEADY STATE` decks only; pinned `ccx` 2.23 (manual and binary only, ADR-0002) | names the transient cards AS's deck writer emits, from the spike's measured deck |
| Roadmap kill row AQ, AS, AT / R8 | a breaking change to ADR-0018 or E2-04, or first order in dt not observed after one CR | the spec item's stop condition |

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | Spec E5-06 decides R8's contract, and the user has approved it: AS and AT can be planned from it without a question | given `agent_docs/specs/E5-06-thermal-transient.md`; when the milestone reviewer reads it against row AQ's scope; then each of the five scope items (implicit Euler at a fixed dt, the capacity matrix, output times stored as steady results with no restart, `structural_static` at a time, the time-series export with its phos-core follow-up named) is decided with its source and the alternative it ruled out, neither spec E2-04 nor ADR-0018 changes, and the user's approval comment is on the spec's issue | spec: roadmap row AQ's Scope and Exit cells, ADR-0012 (the template's sections); user: the approval on the issue | `Review M1: 0 blocking` on the PR; the approval comment on the spec item's issue |
| O2 | R8's acceptance tests are named in the spec with their oracles and bounds | given the spec's Test plan; then each oracle of R8's Oracle cell (lumped-capacitance cooling; the slab series, Carslaw and Jaeger 1959 ch. 3; first order in dt; the long-time limit equal to `thermal_steady`; CalculiX transient `*HEAT TRANSFER` on the same mesh; phos-core reads the time-series export) maps to at least one test with a path and name, the row that writes it (AS or AT), and a numeric bound or the rule that sets it, each bound a named `rumi-core::tolerance` constant to add with its unit and justification | spec: R8's Oracle cell (the user's, `agent_docs/roadmap.md`, Outcomes) | `Review M1: 0 blocking` on the PR |
| O3 | R8's CalculiX oracle is known to run a fixed-step transient on the pinned `ccx` | given `ccx` 2.23 (`tools/oracle-calculix`) and a hand-written deck of a 1-D slab (a column of 8-node bricks, one face stepped to T1 at t = 0, the other insulated); when it runs at dt, dt/2 and dt/4; then the spike's comment records the cards it accepted (or its refusal, verbatim), the temperature at the insulated face against the Carslaw and Jaeger series at one time, and the error ratio per halving (about 2 reads first order) | closed-form Carslaw and Jaeger 1959, §3.3 (the slab series); measurement (the spike, with `ccx -v` and the deck) | the spike issue's comment |

## Non-goals

- Code of any kind: the solver, the tool and the deck writer are AS's; `structural_static` at a time and the export writer are AT's (row AQ: "no code").
- Loads that vary in time (an ambient ramp, a switched heater): R8 names none; the spec lists them under Out of scope. Next plan, if Phos's chain asks for one.
- Adaptive time stepping, checkpoints and restart: dropped by the user on 2026-12-05 (adaptive is no v1.1 row; `drop restart`, roadmap review finding 1).
- Crank–Nicolson or any higher-order scheme: R8's property is first order in dt.
- Spec E8-01's entries for `thermal_transient` and the time in `structural_static`: AS and AT amend E8-01 (Core) from this spec; AQ's row note names only E5-06.
- A new ADR for the time-series export: decided in the spec as an addition to ADR-0018 (Decision rights: the export's form, an addition, is the director's; the user approves the spec). A break is the kill criterion, not an ADR here.
- Filing the phos-core follow-up issue: row AT's scope; the spec names it.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| none |  | no open issue names transient thermal, E5-06, E7-09 or the time-series export (searched 2026-12-08); no rejected CR on them |

Independent plans: AP (Hex8 and Wedge6, plan #2980) and AR (the MPC spike) share no file with this plan, which writes only `agent_docs/specs/E5-06-thermal-transient.md`; any of them can run beside it.

## Constraints and assumptions

- ADR-0012: the spec item has no production code and no test; it is done when the user approves the spec on its issue, asked by the orchestrator at the end of its wave. AS and AT run `After` it.
- Docs-only: every commit of this plan touches only Markdown under `agent_docs/` (`DOCS_RE`, `scripts/workflow.env`), so `scripts/check.sh` takes the docs-only path; there is no Rust test to write skipped or unskip, and the acceptance tests are the review and the approval.
- Clean room (ADR-0002): CalculiX's manual and binary only, never its source; the spec's sources are Carslaw and Jaeger and a finite-element textbook for the semi-discrete backward-Euler scheme, cited by edition and section.
- The spike's deck and its series sum are scratch, in `$TMPDIR`, never committed (as plan #2319's `count.py`); the comment quotes the deck in full.
- Assumption, tested by the spike: `ccx` 2.23 runs a fixed-increment transient heat step with an initial temperature, density and specific heat. False: the spike records the refusal, and the spec item escalates R8's CalculiX oracle (an oracle change is the user's).

## Decisions

- ADRs relied on: ADR-0012 (spec before code), ADR-0018 (field export, additive keys), ADR-0020 (materials by value), ADR-0024 (Tet10 as mid-edge arrays; thermal on corners), ADR-0010 and spec E2-04 (run layout and reuse), ADR-0016 (CalculiX as the external oracle), ADR-0002 (clean room).
- Core changes approved with this plan: the new spec `agent_docs/specs/E5-06-thermal-transient.md` (an approved spec is Core). The spec only names the later Core changes AS and AT make (E8-01's tool entries, the `rumi-core::tolerance` constants, the export's new key or file); each is listed again in their plans.
- No ADR: the open choices (the capacity matrix, the storage of output times, the export's form) are the spec's, approved by the user with it.

## Milestones

### M1: Spec E5-06 approved GitHub: `P3050 M1: Spec E5-06 approved`

Demo: open `agent_docs/specs/E5-06-thermal-transient.md` on the PR and the spike's comment; the spec's Test plan
table lists R8's oracles, each with its test, row and bound; the spike's table shows CalculiX's error at dt, dt/2,
dt/4 against the slab series. Approve the spec on its issue. Proves: O1, O2, O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| # | Spike: CalculiX 2.23 fixed-step transient on a 1-D slab against the Carslaw and Jaeger series; one session | a hand-written deck on a column of 8-node bricks because it measures CalculiX's time scheme alone, before any rumi transient code exists; considered the bar through `rumi-ccx`, ruled out since `rumi-ccx` writes only steady decks (`inp.rs:210`) and a transient writer is AS's code | none (scratch in `$TMPDIR`; result in the issue comment) | the comment: `ccx -v`, the deck, T at the insulated face for dt, dt/2, dt/4 and the series value, the error ratios |  |
| # | [SPEC] Spec E5-06: transient thermal, implicit Euler at a fixed dt, output times as steady results, `structural_static` at a time, the time-series export | one spec for AS and AT because the row asks one and AT's reader rests on AS's run layout; considered a separate E7-09 spec, ruled out since E7-09 is not `[SPEC]` (roadmap backlog) and the layout and the export are one decision. Its shape: forced (ADR-0012, `agent_docs/specs/TEMPLATE.md`) | `agent_docs/specs/E5-06-thermal-transient.md` | none (spec; approved on its issue, ADR-0012) | spike |

The spec item's Behaviour, for its issue: the spec, from `TEMPLATE.md`, decides and justifies (each with the
alternative it rules out):

01. The scheme: `(C/dt + K + H) T_{n+1} = (C/dt) T_n + f` with K, H and f as `solve_conduction_with` builds them, one
    factorization for the run, constant loads; the source for the semi-discrete scheme and for its first-order error.
02. The capacity matrix C: lumped or consistent, the reason (positivity at small dt against agreement with CalculiX,
    as the spike measured), and Tet10 (corners only as ADR-0024's steady path, or not).
03. The initial temperature (uniform `t0_k`, or a steady run's field) and how dt and the output times relate (an
    output time not a multiple of dt: refused or rounded, said which).
04. The request of `thermal_transient` (the `thermal_steady` fields plus dt, output times, initial temperature, ρ
    and cp per region) and its errors as spec E8-01 kinds; AS amends E8-01 from it.
05. The run layout: where each output time's `nodal.json`, `fields.json` and `export.json` live in the one run, so
    spec E2-04's hashing and `stale_run` work unchanged; no checkpoint, no restart.
06. `structural_static` at a time: the request field, that an output time's read is the steady read
    (`rumi-structural/src/lib.rs:259`) unchanged, and the errors for a transient run without a time or with a time
    not stored, and for a time given to a steady run.
07. The time-series export: one file or key holding every output time's `opt:` fields, a version-1 reader of every
    existing `export.json` unchanged (ADR-0018); the phos-core follow-up issue AT files, by title and content.
08. The CalculiX deck AS's `rumi-ccx` step writes (the spike's cards), and the performance budget: one
    factorization plus two triangular solves a step, on the triplet at a stated step count.
09. The Test plan: O2's table (R8's oracles to named tests, rows and bounds; the bounds as new
    `rumi-core::tolerance` constants with units and justifications, or the convergence rule that replaces a bound).
10. Out of scope: time-varying loads, adaptive dt, restart, higher-order schemes.

Stop: a breaking change to ADR-0018's export or spec E2-04's run layout is needed (kill row AQ, AS, AT / R8), or the
spike found CalculiX unable to run the transient: return a CR and stop.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| `ccx` 2.23 refuses a fixed-increment transient, or its scheme is not first order | R8's reference oracle cannot run as written | the spike item, first; a refusal is escalated by the spec item (oracle change: user) |
| The lumped and consistent capacity matrices differ from CalculiX by more than a useful bound on the same mesh | AS's CalculiX test fails for a reason the spec did not foresee | the spec states the bound's rule from the spike's measurement and the choice's reason; AS may revise the spec, saying so in its commit (ADR-0012) |
| The time-series export needs a retyped `T_K` (an array of arrays) | a version-2 export and paired phos-core PRs | the spec keeps every existing key's type (a new key or file); a break is the kill criterion |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-12-08 headless: planned from row AQ; one milestone, two items (the CalculiX spike, the spec) (row: Choose, add or reorder rows).
- 2026-12-08 headless: the spike added before the spec, because R8's CalculiX oracle has only a steady deck in rumi and a guessed card set would be baked into the spec (row: Choose, add or reorder rows).
- 2026-12-08 headless: loads constant in time; time-varying loads are a Non-goal (R8 names none) (row: Choose, add or reorder rows).
- 2026-12-08 headless: no ADR for the time-series export; the spec decides it as an addition to ADR-0018 (row: The form of the field export, an addition or a break).
- 2026-12-08 headless: the plan critic (Fable) answered with a usage limit until 3pm America/Phoenix; draft published and escalated, not approved uncritiqued (skill /plan, Headless).
- 2026-12-08 #3051 (user): retry
