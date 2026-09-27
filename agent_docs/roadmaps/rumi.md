# Roadmap: rumi v1

Status: active
Issue: #1 (label `roadmap`)
Goal: the geometry, meshing and thermal-structural half of STOP (structural-thermal-optical performance)
analysis, driven by agents: STEP + materials + loads in; temperature and displacement fields on tagged faces
out, every result reproducible. aurora builds the optical half on top (ADR-0014). Architecture and data flow: `README.md`.
ADRs: 0001–0015 (0001, 0002 and 0008 superseded in part by 0015, 0013 and 0014). 0003–0006 are `proposed` until a walking skeleton gives them a verdict.

A living document: the only agent_docs artifact edited as work lands. The planner scopes the next plan
from it; the orchestrator ticks the plan's row at plan end.

**Reshaped 2026-09-26** (plan #4): the E0–E9 epics were horizontal layers; the Plans table now lists vertical
rows, walking skeleton first. The backlog tables below keep the original ids.
Facts for later rows: aurora's NURBS code (about 4,200 lines in `aurora_tools`, `geometry/nurbs` and
`geometry/b_spline`; it also uses aurora's `bvh`, `error` and `sample`) moves into `rumi-nurbs` (OQ-1); `ELEOptics/ro-nurbs` (public) wraps openNURBS, a possible oracle for the ON_Brep port
(ADR-0003); aurora is private (OQ-3).

## Plans
In order. A row becomes a plan (`agent_docs/plans/<n>-<slug>.md`) only when it is next. Rows are vertical
slices (reshaped 2026-09-26); the Scope column cites the backlog ids below, which keep their E-numbers.
After R1, rows R2 and R3 are independent (disjoint crates), as are R4 and R5: each pair can run in
parallel sessions.

| Plan | Scope | Exit criterion | Status |
|---|---|---|---|
| R1 Walking skeleton | STEP → Gmsh subprocess → Tet4 steady thermal → linear static with thermal strain → fields on `gmsh:<id>` tags, each step a `rumi-jobs` run. Minimal slices of E0-01, E0-02 (license scan, bare-ignore check), E2-01, E2-02, E2-04, E4-01, E4-04, E5-01–E5-04, E6-01, E6-02; E7-03 provisional | Analytic bar tests green in CI: linear T profile, free thermal expansion u = αΔT·x | done (plan #4, `agent_docs/plans/4-walking-skeleton.md`) |
| R2 Trustworthy solvers | E1-01 (solver-sourcing ADR-0016), E1-04, heat source and body force, MMS order and closed-form slices of E5-05 and E6-05 (rod with generation, gravity column) | MMS L2 order ≥ 1.8 and H1 ≥ 0.9 for thermal and structural on the Gmsh bar; rod and gravity column match closed form; ADR-0016 decided | active (plan #25, `agent_docs/plans/25-trustworthy-solvers.md`) |
| R3 Sample assembly to aurora | E1-07 [HUMAN], E0-05, E2-03 (OQ-10 review first), E6-03, E6-04, convection BC and sphere (rest of E5-05), E3-09 (tags from STEP names), E7-03 (aurora field format, ADR) | E7 exit criterion: fields on the lens assembly's `opt:` faces, readable by aurora | later |
| R4 Harness | Rest of E0-02 (predicate lint, immutability diff), E1-08, E1-09, E2-05, E2-06, E4-02, E4-03, E4-11, E4-12 | Predicates pass adversarial suites vs `rug`; mesh checkers and corpus scoreboard run in CI | later |
| R5 In-house STEP and B-rep, OCCT oracle (likely 2 plans) | E1-02, E1-03, E1-05, E1-06, E3-01–E3-11 | E3 exit criterion; ADR-0003 and ADR-0004 verdicts | later |
| R6 In-house meshing (likely 2 plans) | E4-05–E4-10, E4-13; Gmsh stays as fallback | E4 exit criterion; ADR-0005 verdict | later |
| R7 Agents | E8, E9 | E8 and E9 exit criteria | later |

## Shared tables

### Open questions
Each blocks specific backlog items, not the roadmap.

| ID | Question | Default until answered | Blocks | Discussion |
|---|---|---|---|---|
| OQ-1 | `aurora` NURBS scope: curves only or surfaces? rational? derivative order? knot insertion? crate name/path? | **Answered 2026-09-26:** aurora's NURBS code moves into rumi's `rumi-nurbs`; aurora re-exports it (ADR-0014). Scope questions remain for E1-05; default: curves+surfaces, rational, 2nd derivatives, no knot insertion | E3-01 | If surfaces or second derivatives are missing, E3-01 grows by ~1 session; knot insertion is needed for trim splitting in healing (E3-10) and can be added in `rumi-brep` if aurora lacks it. |
| OQ-2 | `aurora` optical surface types that can be perturbed, and which metrics exist (WFE, Strehl, LOS, fiber coupling) | **Moved to aurora** (ADR-0014) | E7-01 | Grid sag support determines whether E7-05 can apply residuals directly; if absent, Zernike only in v1 and grid sag via a new aurora surface type PR. |
| OQ-3 | Is `aurora` public or private? | **Answered 2026-09-26:** private and proprietary, like rumi (ADR-0013). rumi has no optics adapter: aurora calls rumi (ADR-0014) | E7-01 | The aurora optics backend no longer exists; the STOP pipeline lives in aurora. |
| OQ-4 | One monorepo or per-family repos? | **Answered 2026-09-26:** one private ELEO repo `ELEOptics/rumi` for the rumi crates. Whether it later merges into aurora is OQ-9 | E0-01 | Default monorepo; NURBS lives in `rumi-nurbs` (OQ-1). |
| OQ-5 | Codename | **Answered 2026-09-26:** rumi (Rust Unified Multi-physics Implementation), crate prefix `rumi-` (ADR-0015) | E0-01 | Was the placeholder `stopkit`, prefix `sk-`. |
| OQ-6 | Team: human lead + agents only? | Yes. Plan assumes up to 4 parallel worker branches | Sizing of every work item | Plan assumes 1 human + up to 4 agent workers. |
| OQ-7 | Coupling model | One-way: thermal → structural → optical (standard STOP); the optical step is aurora's. Iteration is a later feature | E7-03 | One-way. Two-way iteration (deformation changes thermal paths) is rare in lens assemblies and deferred. |
| OQ-8 | Sample assembly | 3-element refractive lens, aluminum barrel, two spacers, one retaining ring. Human builds in Onshape, exports STEP to `fixtures/step/` | E1-07 | Built by human in Onshape; AP242 STEP with named faces if possible (face names become tags). |
| OQ-9 | Where the aurora boundary sits: rumi and aurora as separate repos with aurora depending on rumi (NURBS moved from `aurora_tools` into `rumi-nurbs`, B-rep and STEP shared, the aurora optics backend living in aurora), or rumi folded into the aurora repo | **Answered 2026-09-26:** separate repos; aurora → rumi only (ADR-0014). STOP analyses live in aurora | E3-01 | Monorepo: atomic cross-cutting changes. Separate: fast gate, small agent context, clean-room scope. The coupling is narrow (NURBS types, the `OpticalSystem` trait, optional STEP import in aurora), and most rows (E1–E6) never touch aurora. Merging later (git subtree) is cheap; splitting later is not. Revisit if paired rumi+aurora PRs become routine. |
| OQ-10 | Materials: rumi needs thermo-mechanical properties (E, ν, ρ, α, k, cp) for metals and glasses; aurora has a glass database with optical properties (n, dn/dT) | **Adopted 2026-09-26, flagged for careful review before E2-03 commits to it:** `rumi-materials` holds thermo-mechanical properties, aurora keeps optical ones, keyed by the same material name | E2-03 | The name key is a brittle cross-repo interface: catalog spellings differ (N-BK7 / NBK7), vendor equivalents (Schott vs Ohara), renames and catalog versions, and temperature-range mismatches, all failing silently. Alternatives to weigh at the review: solver APIs take material properties by value so the name is only a convenience lookup; a stable material id (catalog + name + catalog version) with an explicit mapping table; aurora supplying the full record. The E2-03 planner raises this with the human before scoping |

### Backlog
Work-item candidates per row. Ids are stable: ADRs, specs and knowledge docs cite them. The planner turns
the next row's items into work-item issues; an item tagged `[SPEC]` gets a spec work item first (ADR-0012).
Estimates are agent-sessions (one focused worker session ≈ half a day).

Legend: `[SPEC]` spec required; `[ADR]` ADR required; `[ORACLE]` needs oracle harness;
`[HUMAN]` needs human action (Onshape, decisions); `G` gate at end of epic.
Adjust estimates as we learn.

#### E0 — Foundation (G0)

| Id | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E0-01 | Scaffold workspace: `Cargo.toml`, crates as each plan needs them, `scripts/check.sh` (the gate; replaces the `just` recipes). Partly done at adoption: workspace manifest and `check.sh` exist, no crates yet (`check.sh` skips cargo until one does) | | OQ-4, OQ-5 | 1 |
| E0-02 | CI (`ci.yml` runs `scripts/check.sh`; fmt, clippy, test, doc are in it since adoption). Add to `check.sh`: `cargo-deny` license scan (deny GPL family), predicate lint (grep for raw float compare near `orient`/`insphere`), `#[ignore]` diff check (bare `#[ignore]` fails, ADR-0011) | | E0-01 | 1 |
| E0-03 | ~~`CLAUDE.md`, `CONVENTIONS.md`, ADR log seeded with 0001–0012, spec template, WI template~~ Done at workflow adoption (2026-09-26) | | E0-01 | 1 |
| E0-04 | ~~Knowledge base import: move `docs/knowledge/*` from this bundle, verify links, add index~~ Done at workflow adoption (2026-09-26) | | E0-01 | 0.5 |
| E0-05 | Fixture policy: what lives in repo (<5 MB), what is fetched (ABC subset script, checksummed) | [ADR] | E0-01 | 0.5 |

#### E1 — Research and specs (G1: human confirms solver sourcing and kernel port scope)

| Id | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E1-01 | Deep research: open-source FEM/mesh/CAD options per `agent_docs/knowledge/09-research-backlog.md`; output `agent_docs/knowledge/10-solver-options.md` + a solver-sourcing ADR confirming in-house | [ADR] | E0 | 2 |
| E1-02 | License audit: verify every row of `agent_docs/knowledge/06-licenses.md` against upstream; record dates and URLs | | E0 | 0.5 |
| E1-03 | Evaluate `ruststep`: parse the fixtures and 50 ABC models; failure taxonomy; decide use vs fork | [ADR] | E0-05 | 1 |
| E1-04 | Evaluate `faer` sparse direct (LU/Cholesky) and CG+preconditioner on 100k-DOF synthetic systems; timings | | E0 | 1 |
| E1-05 | Survey aurora's NURBS code (`aurora_tools::geometry::{nurbs,b_spline}`) against OQ-1; write the move spec: what moves into `rumi-nurbs`, what stays (its `bvh`, `sample` coupling), how aurora re-exports | [SPEC] [HUMAN] | OQ-1 | 1 |
| E1-06 | ON_Brep port spec: entity set (Vertex, Edge, Trim, Loop, Face, Surface, Curve2d/3d), tolerance fields, orientation rules, what is out of scope (booleans, fillets) | [SPEC] | E0 | 2 |
| E1-07 | Sample assembly: human builds in Onshape, exports STEP (AP242) + parts; agent writes `fixtures/README.md` with face-tag expectations | [HUMAN] | OQ-8 | 0.5 |
| E1-08 | Corpus: ABC subset selection script (200 models, size-bounded, licence-checked), checksums, download in `corpus.yml` | | E0-05 | 1 |
| E1-09 | Evaluate `robust` crate coverage (orient2d/3d, incircle, insphere); decide use vs port Shewchuk | [ADR] | E0 | 0.5 |

#### E2 — Core crates (G2)

| Id | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E2-01 | `rumi-core`: units (Length, Temperature, Force, Angle, Stress), `Frame`, `Transform`, ids, error enum with `NotImplemented` | [SPEC] | E0 | 1 |
| E2-02 | `rumi-core::tolerance`: `DistTol`, `AngTol`, `ParamTol` newtypes; single registry module; doc comment per constant with unit and justification | [ADR] | E2-01 | 0.5 |
| E2-03 | `rumi-materials`: schema (E, ν, ρ, α, k, cp, validity range, citation; dn/dT is aurora's, OQ-10); seed set; TOML loader; lookup by name+temperature | | E2-01 | 1 |
| E2-04 | `rumi-jobs`: run dir layout, manifest schema (`schemars`), content-hash cache, provenance DAG, `submit/status/result/cancel` | [SPEC] | E2-01 | 2 |
| E2-05 | `rumi-validate` skeleton: `Validate` trait, report type, debug-build auto-run hook | | E2-01 | 0.5 |
| E2-06 | `rumi-predicates`: wrap or port; interval filter + exact fallback; property tests vs arbitrary-precision (`rug`) | [ORACLE] | E1-09 | 1.5 |

#### E3 — Kernel (G3: STEP → rumi-brep round trip matches OCCT on fixtures + 90% of corpus)

| Id | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E3-01 | Move NURBS into `rumi-nurbs` per the E1-05 spec; reference evaluator in `rug` for tests. aurora's side (re-export, switch the call sites) is an aurora plan | [HUMAN] | E1-05 | 2 |
| E3-02 | `rumi-brep` topology: port ON_Brep entities per E1-06; arena storage; Euler-Poincaré check in `rumi-validate` | [SPEC] | E1-06, E2 | 3 |
| E3-03 | `rumi-brep` trims and pcurves: 2D curves in surface parameter space, loop orientation, trim ↔ edge sense; checker: loops close, senses opposite on shared edges | [SPEC] | E3-02 | 2 |
| E3-04 | `rumi-brep` tolerance model: per-entity tolerances (Jackson 1995); ADR on global vs local | [ADR] | E3-02 | 1 |
| E3-05 | `rumi-brep` queries: bbox, point-on-face, closest point (Newton on surface), face normal, edge tangent, mass properties by divergence theorem | [SPEC] | E3-03 | 2 |
| E3-06 | `rumi-step` reader: AP203/214/242 subset → `rumi-brep`; entity coverage table; unsupported → typed error | [SPEC] | E1-03, E3-03 | 3 |
| E3-07 | `rumi-geom-occt` client: JSON protocol to `tools/oracle-occt`; STEP import, heal, tessellate; timeouts; version pin | [ORACLE] | E0 | 1.5 |
| E3-08 | Oracle tests: for each fixture and corpus model, compare `rumi-step` vs OCCT on face count, edge count, bbox, area, volume (tolerances in registry) | [ORACLE] | E3-06, E3-07 | 1 |
| E3-09 | Face tagging: stable tags from STEP names/colors + geometric fallback; human-editable tag map file | | E3-06 | 1 |
| E3-10 | Minimal healing: sew faces within tolerance, fix trim gaps, report what changed | [SPEC] | E3-04 | 2 |
| E3-11 | Manual Onshape oracle procedure: human exports tessellation at fixed chord/angle tolerance for fixtures; stored as golden reference with ADR-guarded hashes | [HUMAN] | E1-07 | 0.5 |

#### E4 — Meshing (G4: tet mesh of sample assembly with min dihedral > 15°, all optical faces tagged, passes all checkers)

| Id | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E4-01 | `rumi-mesh` types: `SurfaceMesh`, `VolumeMesh`, tags, sizing field trait, IO (VTK legacy + XML, MSH 4.1, OBJ) | [SPEC] | E2 | 1.5 |
| E4-02 | `rumi-validate` mesh checkers: conformity, orientation, manifoldness, watertightness, Euler, Delaunay property, quality histograms | | E4-01 | 1.5 |
| E4-03 | `inspect_mesh` tool: text report (worst 10 elements, histograms, components) + PNG render of a region (so agents can see) | | E4-02 | 1.5 |
| E4-04 | `rumi-mesh-gmsh` subprocess fallback behind `Mesher`; temporary; documented GPL isolation | | E4-01 | 1 |
| E4-05 | `rumi-mesh-surf` v1: per-face parametric-space CDT (Ruppert via `spade` or own), curvature sizing, trim boundaries sampled to chord tolerance, edge matching across faces → watertight | [SPEC] [ORACLE] | E3-05, E4-02 | 3 |
| E4-06 | 3D Delaunay core: Bowyer-Watson with `rumi-predicates`, point location, symbolic perturbation for degeneracies; property tests on adversarial generators | [SPEC] | E2-06, E4-02 | 3 |
| E4-07 | Boundary recovery (Si 2015): constrained facets/segments, Steiner insertion policy, recovery report | [SPEC] | E4-06 | 3 |
| E4-08 | Delaunay refinement with sizing field (Shewchuk 1998 / CDS ch. 8); termination guarantees documented | [SPEC] | E4-07 | 2 |
| E4-09 | Sliver handling: quality measure, perturbation/exudation pass, fallback to local remesh; report | [SPEC] | E4-08 | 2 |
| E4-10 | Tet10 promotion: mid-edge nodes projected to surface for boundary edges | | E4-08 | 1 |
| E4-11 | Corpus scoreboard: per-model pass/fail, min dihedral, max aspect, count, time; JSON in CI artifacts; regression check | | E4-06, E1-08 | 1 |
| E4-12 | Auto-minimizer: shrink failing point sets / STEP entity sets to smallest repro; store in `fixtures/repro/` | | E4-06 | 1.5 |
| E4-13 | `rumi-mesh-axi`: 2D CDT of cross-section + revolve/sweep → Hex8/Wedge6 (deferred until Hex elements exist) | [SPEC] | E5-01 | 2 |

#### E5 — FEM core and thermal (G5: all analytic thermal benchmarks pass; MMS convergence order verified)

| Id | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E5-01 | `rumi-fem`: element trait, Tet4/Tet10 shape functions and derivatives, Gauss quadrature tables, Jacobian checks | [SPEC] | E4-01 | 2 |
| E5-02 | `rumi-fem` assembly: DOF numbering, sparse COO→CSR, Dirichlet by elimination or penalty (ADR), Neumann/Robin integration on tagged faces | [ADR] | E5-01 | 2 |
| E5-03 | `rumi-fem` solve: `faer` sparse Cholesky/LU; CG+Jacobi/IC fallback; solver report (residual, time, nnz) | | E1-04, E5-02 | 1 |
| E5-04 | `rumi-thermal` steady conduction: BC set per §2.3; typed load/BC model; result type with units | [SPEC] | E5-03 | 2 |
| E5-05 | Thermal verification suite: 1D rod linear, rod with generation, sphere with convection; MMS order test; tolerances in registry | | E5-04 | 1.5 |
| E5-06 | Thermal transient (implicit Euler), time-step control, checkpointing to run dir (v1.1) | [SPEC] | E5-04 | 2 |

#### E6 — Structural (G6: patch tests, cantilever, free/constrained thermal expansion pass; MMS order verified)

| Id | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E6-01 | `rumi-structural` linear elastic static: B-matrix, isotropic constitutive, body loads (gravity), traction on tagged faces, point loads via nearest node with warning | [SPEC] | E5-03 | 2.5 |
| E6-02 | Thermal strain load from `rumi-thermal` result on same mesh; reference temperature per material | | E6-01, E5-04 | 1 |
| E6-03 | Mount idealizations: fixed, pinned, prescribed displacement, kinematic (3-2-1) via local frames and MPC/penalty (ADR) | [ADR] | E6-01 | 2 |
| E6-04 | Stress recovery: element stress, von Mises, principal; nodal averaging with flag | | E6-01 | 1 |
| E6-05 | Structural verification suite: patch tests, cantilever, free plate ΔT, constrained bar ΔT; MMS | | E6-02 | 1.5 |
| E6-06 | Cross-check vs open-source solver chosen in E1-01, run as subprocess on the same mesh; stored references | [ORACLE] | E6-05 | 1.5 |

#### E7 — Fields for aurora (was: STOP coupling and optics; most items moved to aurora, ADR-0014)

| Id | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E7-01 | **Moved to aurora** (ADR-0014). Was: `rumi-optics-api`: trait `OpticalSystem` (list surfaces, apply RBM, apply sag perturbation as Zernike or grid, set index delta, evaluate metrics); `rumi-optics-null` backend | [SPEC] [HUMAN] | OQ-2, OQ-3 | 1.5 |
| E7-02 | **Moved to aurora** (ADR-0014). Was: `rumi-optics-aurora` backend (private or feature-gated); API additions proposed as PRs to `aurora` | [HUMAN] | E7-01, E3-01 | 2 |
| E7-03 | Field export: temperature and displacement fields on tagged faces and elements, with frames, units and provenance, in a form aurora reads (interpolation to an aperture grid is aurora's) | | E6-04, E4-09 | 1.5 |
| E7-04 | **Moved to aurora** (ADR-0014). Was: `rumi-stop` RBM fit: 6-DOF least squares per surface; residual; conditioning report | [SPEC] | E7-03 | 1 |
| E7-05 | **Moved to aurora** (ADR-0014). Was: `rumi-stop` figure fit: Zernike (Noll/Fringe selectable, normalized on aperture), grid sag; fit quality; flag poor fits | [SPEC] | E7-04 | 1.5 |
| E7-06 | **Moved to aurora** (ADR-0014). Was: `rumi-stop` thermo-optic: bulk dn/dT per element from thermal field (volume-weighted); v1.1 per-element ray path | | E5-04, E2-03 | 1 |
| E7-07 | **Moved to aurora** (ADR-0014). Was: `rumi-stop` pipeline: full run orchestration through `rumi-jobs`; compare-runs; sensitivity table (per-surface contribution to WFE) | | E7-05, E7-06 | 2 |
| E7-08 | **Moved to aurora** (ADR-0014). Was: STOP verification: RBM and Zernike recovery to 1e-9; thin-lens soak focal shift vs analytic; gravity in 3 orientations sanity | | E7-07 | 1 |

#### E8 — MCP servers, CLI, agent guide (G8: a fresh agent completes a thermal-structural run from `docs/agent-guide.md` alone)

| Id | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E8-01 | MCP scaffolding on `rmcp`: shared tool-registration macro, schema generation, job-backed long calls | [SPEC] | E2-04 | 1.5 |
| E8-02 | `rumi-mcp-geom`, `rumi-mcp-mesh`: import, tag, mesh, inspect | | E8-01, E4 | 1 |
| E8-03 | `rumi-mcp-thermal`, `rumi-mcp-structural` | | E8-01, E5, E6 | 1 |
| E8-04 | **Moved to aurora** (ADR-0014). Was: `rumi-mcp-optics`, `rumi-mcp-stop`: run_full, run_thermal, run_structural, map_to_optics, evaluate, compare_runs, provenance | | E8-01, E7 | 1.5 |
| E8-05 | `rumi-cli` mirroring every tool; scripted end-to-end session in CI | | E8-03 | 1 |
| E8-06 | `docs/agent-guide.md`: sequencing, failure modes, what to check after each step; contract tests | | E8-05 | 1 |

#### E9 — UI spec (G9)

| Id | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E9-01 | `docs/ui-spec.md`: views, comparisons, provenance graph, approve/reject/rerun, agent transcript; stack recommendation | | E8 | 1.5 |

### Risks

| Risk | Signal | Response |
|---|---|---|
| `ruststep` too incomplete | E1-03 taxonomy shows >20% entity gaps on AP242 | Fork and extend; ADR |
| Surface mesher watertightness across faces | E4-05 oracle diffs on shared edges | Snap to shared edge samples first; edge-first meshing |
| Sliver long tail | E4-11 scoreboard plateaus below 90% | Add exudation + local remesh; do not lower thresholds |
| Material name key drifts between rumi and aurora (OQ-10) | The same glass resolves to different records, or to none, in the two repos | Review OQ-10 before E2-03; prefer properties passed by value at solver boundaries; test that every aurora catalog glass resolves in `rumi-materials` |
| rumi API churn breaks aurora | aurora follow-ups pile up after rumi changes | Public API is core (CLAUDE.md); additive changes; merge the repos if paired PRs become routine (OQ-9) |
| Agent test gaming | CI `#[ignore]` diff or tolerance diff fires | Reject PR; add to `agent_docs/knowledge/05-ai-failure-modes.md` |
| GPL contamination | `cargo-deny` or container scan finds GPL source | Purge, document, rewrite from paper |

## Change log
2026-09-26: created from PLAN.md v0.1 (2026-09-24) at workflow adoption. Epics → rows, gates → exit
criteria, §0 open questions merged with `knowledge/08-open-questions.md`, §8 risks kept. §1 is the ADR
directory, §2–3 moved to `README.md`, §4 replaced by `agent_docs/agents/workflow.md`, §7 status → the
Status column.
2026-09-26: ADR-0013 (ELEO-owned, private, proprietary) supersedes ADR-0002's license clauses. OQ-3 and OQ-4
answered; OQ-9 (aurora boundary) added. The solver-sourcing ADR is no longer pre-numbered 0013.
2026-09-26: ADR-0014: aurora depends on rumi and owns everything optical. E7 becomes "Fields for aurora";
E7-01/02/04–08 and E8-04 move to aurora (kept here, marked, so their ids stay citable). OQ-1, OQ-2, OQ-9
answered; OQ-10 (materials split) added.
2026-09-26: OQ-10 default adopted, flagged for review before E2-03 (material name key is brittle); risk added.
2026-09-26: renamed stopkit → rumi, crate prefix `sk-` → `rumi-` (ADR-0015). Entries above use the new names.
2026-09-26 (plan #4): Plans table reshaped into vertical rows R1–R7; R1 walking skeleton active. R1 skips OCCT
(Gmsh imports STEP itself), so ADR-0004 waits for R5.
2026-09-26 (plan #4): R1 done. Its exit criterion said "green in CI"; CI does not gate (no runners, no paid
minutes; human), so the analytic bar tests are green in the local `scripts/check.sh`.
2026-09-27 (plan #25): R2 active, scoped to MMS order, the rod-with-generation and gravity-column closed forms, and full E1-01 and E1-04. E2-03, E6-03, E6-04 and the rest of E5-05 move to R3 (scoped against the lens assembly); cantilever, constrained bar and Tet10 wait for a later row.
