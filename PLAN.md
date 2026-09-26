# STOPKIT — Master Plan

**Status:** Draft v0.1 — 2026-09-24
**Codename:** `stopkit` (placeholder; see OQ-5)
**License:** MIT OR Apache-2.0, all crates public
**Owner:** human lead + Claude Code agents via the `/prompt` orchestrator skill

This is a living document. Edit it. Every change that alters a decision needs an ADR
(`docs/adr/`). Every change that adds knowledge goes in `docs/knowledge/`. Agents read
`CLAUDE.md` first, then this file, then the knowledge base before starting any work item.

---

## 0. Open questions (block specific work items, not the plan)

| ID | Question | Default until answered | Blocks |
|---|---|---|---|
| OQ-1 | `aurora` NURBS scope: curves only or surfaces? rational? derivative order? knot insertion? crate name/path? | Assume curves+surfaces, rational, 2nd derivatives, no knot insertion | WI-E3-01 |
| OQ-2 | `aurora` optical surface types that can be perturbed, and which metrics exist (WFE, Strehl, LOS, fiber coupling) | Assume sphere/conic/asphere/Zernike sag; WFE and spot exist; LOS and fiber coupling do not | WI-E7-01 |
| OQ-3 | Is `aurora` public or private? | Private. Optics adapter is a trait; public crates build with a `null` backend | WI-E7-01 |
| OQ-4 | One monorepo or per-family repos? | One public monorepo `stopkit`; `aurora-nurbs` is an external git dependency | WI-E0-01 |
| OQ-5 | Codename | `stopkit`, crate prefix `sk-` | WI-E0-01 |
| OQ-6 | Team: human lead + agents only? | Yes. Plan assumes up to 4 parallel worker branches | Sizing of every WI |
| OQ-7 | Coupling model | One-way: thermal → structural → optical (standard STOP). Iteration is a later feature | WI-E7-03 |
| OQ-8 | Sample assembly | 3-element refractive lens, aluminum barrel, two spacers, one retaining ring. Human builds in Onshape, exports STEP to `fixtures/step/` | WI-E1-07 |

---

## 1. Decisions already made (ADRs 0001–0012, see `docs/adr/`)

| ADR | Decision |
|---|---|
| 0001 | Rust, stable, edition 2024; Cargo workspace; one crate per responsibility |
| 0002 | Everything public under MIT OR Apache-2.0; clean-room from papers and permissive code only; no GPL/AGPL/LGPL source in the workspace or the agent container |
| 0003 | B-rep kernel: port the `ON_Brep` data model (openNURBS, MIT) to Rust. NURBS evaluation comes from `aurora-nurbs`. `truck` is a reference, not a base |
| 0004 | v1 CAD backend: OCCT via `pythonocc` **subprocess** for STEP import, healing, and surface tessellation; also the primary oracle. Never linked |
| 0005 | Meshing: in-house clean-room 3D Delaunay tet mesher; in-house parametric-space surface mesher; Gmsh allowed only as a temporary subprocess fallback behind the `Mesher` trait |
| 0006 | FEM: in-house; Tet4/Tet10 first; Hex8/Hex20 and the axisymmetric hex mesher follow |
| 0007 | Exact geometric predicates (`robust` crate or a port of Shewchuk) decide all topology; no raw float comparisons in kernel decisions |
| 0008 | Agents drive everything through MCP servers, one per discipline, built on `rmcp`; CLI mirrors every tool |
| 0009 | Typed units, typed tolerances, typed errors across every crate boundary; no bare `f64` in public APIs |
| 0010 | Provenance: immutable run directories keyed by content hash; every result carries input hash, versions, git commit |
| 0011 | Test-driven with immutable tests: agents may add tests, may not alter existing assertions or tolerances without an ADR and human approval |
| 0012 | Spec before code: each algorithm work item ships a one-page spec (paper, section, pre/postconditions, invariants) approved before implementation |

---

## 2. Architecture

### 2.1 Layer diagram

```
 MCP servers (sk-mcp-geom, -mesh, -thermal, -structural, -optics, -stop)   sk-cli
 ────────────────────────────────────────────────────────────────────────────────
 sk-stop        coupling: surface extraction, RBM fit, Zernike/grid fit, dn/dT, eval
 sk-optics-api  trait OpticalSystem  ◄── sk-optics-aurora (private backend) | sk-optics-null
 ────────────────────────────────────────────────────────────────────────────────
 sk-thermal     sk-structural            solvers
 sk-fem         elements, quadrature, assembly, BCs, sparse solve (faer)
 ────────────────────────────────────────────────────────────────────────────────
 sk-mesh-tet    sk-mesh-surf   sk-mesh-axi   sk-mesh-gmsh (subprocess, temporary)
 sk-mesh        Mesh types, Mesher trait, sizing fields, IO (VTK, MSH, OBJ)
 ────────────────────────────────────────────────────────────────────────────────
 sk-brep        ON_Brep port: topology, trims, pcurves, tolerances, queries
 sk-step        STEP AP203/214/242 subset → sk-brep (on `ruststep`)
 sk-geom-occt   OCCT subprocess client (STEP, heal, tessellate)  [oracle + v1 backend]
 aurora-nurbs   external: NURBS curves/surfaces, evaluation, derivatives
 ────────────────────────────────────────────────────────────────────────────────
 sk-predicates  exact orient/insphere/incircle (+ interval filter)
 sk-validate    invariant checkers for every structure above
 sk-materials   materials DB with citations and validity ranges
 sk-jobs        run dirs, manifests, content-hash cache, provenance DAG
 sk-core        units, frames, tolerances, error types, ids
```

Rules:
- Dependencies point downward only. `sk-validate` may depend on any data crate; no data crate depends on `sk-validate` except in `dev-dependencies`.
- Every solver and mesher is reachable through a trait (`Mesher`, `ThermalSolver`, `StructuralSolver`, `OpticalSystem`, `CadBackend`). Backends are swappable.
- Subprocess backends (`sk-geom-occt`, `sk-mesh-gmsh`) exchange files only. No linking. This is the license boundary.

### 2.2 Data flow for one STOP run

```
STEP + optics file + materials + loads + BCs
  → sk-step (or sk-geom-occt) → sk-brep model, faces tagged
  → sk-mesh-surf → watertight surface mesh, face tags preserved
  → sk-mesh-tet  → volume mesh, optical faces as tagged face sets
  → sk-thermal   → nodal temperatures
  → sk-structural (thermal strain + gravity + mounts) → nodal displacements
  → sk-stop: per optical face → RBM (6-DOF) + residual → Zernike + grid sag; dn/dT per element
  → sk-optics-api: apply perturbations → evaluate WFE, focus shift, LOS, MTF, (fiber coupling)
  → sk-jobs: manifest, provenance DAG, cached intermediates
```

### 2.3 Physics scope by version

| Domain | v1 | v1.1 | Later |
|---|---|---|---|
| Thermal | Steady linear conduction; fixed T, flux, convection film, volumetric source | Transient (implicit Euler) | Radiation, orbit-driven loads |
| Structural | Linear elastic static; thermal strain, gravity, point/pressure; fixed/pinned/prescribed; kinematic mount idealizations | Hex elements; bolt preload idealization | Modal, nonlinear |
| Coupling | One-way T→U→optics; RBM + Zernike + grid sag; bulk dn/dT | Per-element dn/dT ray-trace; stress birefringence flag | Two-way iteration; adjoint sensitivities |
| Optics | Via `OpticalSystem` trait: perturb surfaces, evaluate WFE/spot/focus/LOS | MTF, fiber coupling (FSOC) | Polarization |

---

## 3. Repository layout

```
stopkit/
  CLAUDE.md                 agent entry point; rules; phase status
  PLAN.md                   this file
  CONVENTIONS.md            coordinates, units, tolerances, naming, orientation
  Cargo.toml                workspace
  crates/<crate>/           one per row of §2.1, each with README.md
  docs/adr/                 decisions; NNNN-title.md; MADR-lite template
  docs/knowledge/           everything learned; agents read before research
  docs/specs/               one spec per algorithm work item; approved before code
  docs/testing/             harness architecture, corpus policy, oracle policy
  docs/oracles/             how to run OCCT oracle; Onshape manual procedure
  tools/oracle-occt/        Python: pythonocc scripts (subprocess only)
  tools/oracle-gmsh/        Python/shell: Gmsh CLI wrapper (subprocess only, temporary)
  fixtures/                 STEP, MSH, optics files; small; corpus subset fetched in CI
  .github/workflows/        ci.yml (fmt, clippy -D warnings, test, doc, lint-predicates, license-scan), corpus.yml (nightly)
```

---

## 4. Agent workflow

Uses the human's `/prompt` orchestrator skill: orchestrator asks model/effort once, spawns
parallel workers on separate branches, gates on plan approval and green tests, ends in a
`gh stack` PR stack.

Per work item (WI):
1. Orchestrator reads `CLAUDE.md`, `PLAN.md`, the WI, and the linked knowledge docs.
2. If the WI is tagged `[SPEC]`, the worker writes `docs/specs/<wi>.md` first and stops. Human approves. Only then does implementation start (new branch).
3. If the WI is tagged `[ADR]`, the worker drafts the ADR first. Same gate.
4. Worker implements on branch `wi/<id>-<slug>`, adds tests, runs the full local gate (`just gate`).
5. PR stack. CI must be green. Corpus scoreboard must not regress.
6. Human review. Merge. Orchestrator updates `CLAUDE.md` phase status and the WI status table in this file.

Parallelism: up to 4 workers. Independent crates in the same epic run in parallel. A WI
that depends on another WI's public API waits or codes against the approved spec.

Definition of Done for every WI:
- Spec (if required) approved and linked.
- Tests: unit + property + (if applicable) oracle + invariant checks, all green.
- `cargo doc` clean; crate README updated; `CONVENTIONS.md` unchanged or updated with ADR.
- No new `#[ignore]`, no tolerance edits, no test deletions.
- Knowledge captured: anything learned that a future agent would otherwise rediscover goes into `docs/knowledge/`.

---

## 5. Epics and work items

Legend: `[SPEC]` spec required; `[ADR]` ADR required; `[ORACLE]` needs oracle harness;
`[HUMAN]` needs human action (Onshape, decisions); `G` gate at end of epic.
Estimates are agent-sessions (one focused worker session ≈ half a day). Adjust as we learn.

### E0 — Foundation (G0)

| WI | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E0-01 | Scaffold workspace: `Cargo.toml`, all crates as skeletons with README, `just` recipes (`gate`, `corpus`, `oracle`) | | OQ-4, OQ-5 | 1 |
| E0-02 | CI: fmt, clippy `-D warnings`, test, doc, `cargo-deny` license scan (deny GPL family), predicate lint (grep for raw float compare near `orient`/`insphere`), `#[ignore]` diff check | | E0-01 | 1 |
| E0-03 | `CLAUDE.md`, `CONVENTIONS.md`, ADR log seeded with 0001–0012, spec template, WI template | | E0-01 | 1 |
| E0-04 | Knowledge base import: move `docs/knowledge/*` from this bundle, verify links, add index | | E0-01 | 0.5 |
| E0-05 | Fixture policy: what lives in repo (<5 MB), what is fetched (ABC subset script, checksummed) | [ADR] | E0-01 | 0.5 |

### E1 — Research and specs (G1: human confirms solver sourcing and kernel port scope)

| WI | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E1-01 | Deep research: open-source FEM/mesh/CAD options per `docs/knowledge/09-research-backlog.md`; output `docs/knowledge/10-solver-options.md` + ADR 0013 confirming in-house | [ADR] | E0 | 2 |
| E1-02 | License audit: verify every row of `docs/knowledge/06-licenses.md` against upstream; record dates and URLs | | E0 | 0.5 |
| E1-03 | Evaluate `ruststep`: parse the fixtures and 50 ABC models; failure taxonomy; decide use vs fork | [ADR] | E0-05 | 1 |
| E1-04 | Evaluate `faer` sparse direct (LU/Cholesky) and CG+preconditioner on 100k-DOF synthetic systems; timings | | E0 | 1 |
| E1-05 | Survey `aurora-nurbs` API against OQ-1; write extraction spec: what moves, what stays, versioning | [SPEC] [HUMAN] | OQ-1 | 1 |
| E1-06 | ON_Brep port spec: entity set (Vertex, Edge, Trim, Loop, Face, Surface, Curve2d/3d), tolerance fields, orientation rules, what is out of scope (booleans, fillets) | [SPEC] | E0 | 2 |
| E1-07 | Sample assembly: human builds in Onshape, exports STEP (AP242) + parts; agent writes `fixtures/README.md` with face-tag expectations | [HUMAN] | OQ-8 | 0.5 |
| E1-08 | Corpus: ABC subset selection script (200 models, size-bounded, licence-checked), checksums, download in `corpus.yml` | | E0-05 | 1 |
| E1-09 | Evaluate `robust` crate coverage (orient2d/3d, incircle, insphere); decide use vs port Shewchuk | [ADR] | E0 | 0.5 |

### E2 — Core crates (G2)

| WI | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E2-01 | `sk-core`: units (Length, Temperature, Force, Angle, Stress), `Frame`, `Transform`, ids, error enum with `NotImplemented` | [SPEC] | E0 | 1 |
| E2-02 | `sk-core::tolerance`: `DistTol`, `AngTol`, `ParamTol` newtypes; single registry module; doc comment per constant with unit and justification | [ADR] | E2-01 | 0.5 |
| E2-03 | `sk-materials`: schema (E, ν, ρ, α, k, cp, dn/dT, validity range, citation); seed set; TOML loader; lookup by name+temperature | | E2-01 | 1 |
| E2-04 | `sk-jobs`: run dir layout, manifest schema (`schemars`), content-hash cache, provenance DAG, `submit/status/result/cancel` | [SPEC] | E2-01 | 2 |
| E2-05 | `sk-validate` skeleton: `Validate` trait, report type, debug-build auto-run hook | | E2-01 | 0.5 |
| E2-06 | `sk-predicates`: wrap or port; interval filter + exact fallback; property tests vs arbitrary-precision (`rug`) | [ORACLE] | E1-09 | 1.5 |

### E3 — Kernel (G3: STEP → sk-brep round trip matches OCCT on fixtures + 90% of corpus)

| WI | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E3-01 | Extract `aurora-nurbs` per E1-05 spec; publish as git dependency; reference evaluator in `rug` for tests | [HUMAN] | E1-05 | 2 |
| E3-02 | `sk-brep` topology: port ON_Brep entities per E1-06; arena storage; Euler-Poincaré check in `sk-validate` | [SPEC] | E1-06, E2 | 3 |
| E3-03 | `sk-brep` trims and pcurves: 2D curves in surface parameter space, loop orientation, trim ↔ edge sense; checker: loops close, senses opposite on shared edges | [SPEC] | E3-02 | 2 |
| E3-04 | `sk-brep` tolerance model: per-entity tolerances (Jackson 1995); ADR on global vs local | [ADR] | E3-02 | 1 |
| E3-05 | `sk-brep` queries: bbox, point-on-face, closest point (Newton on surface), face normal, edge tangent, mass properties by divergence theorem | [SPEC] | E3-03 | 2 |
| E3-06 | `sk-step` reader: AP203/214/242 subset → `sk-brep`; entity coverage table; unsupported → typed error | [SPEC] | E1-03, E3-03 | 3 |
| E3-07 | `sk-geom-occt` client: JSON protocol to `tools/oracle-occt`; STEP import, heal, tessellate; timeouts; version pin | [ORACLE] | E0 | 1.5 |
| E3-08 | Oracle tests: for each fixture and corpus model, compare `sk-step` vs OCCT on face count, edge count, bbox, area, volume (tolerances in registry) | [ORACLE] | E3-06, E3-07 | 1 |
| E3-09 | Face tagging: stable tags from STEP names/colors + geometric fallback; human-editable tag map file | | E3-06 | 1 |
| E3-10 | Minimal healing: sew faces within tolerance, fix trim gaps, report what changed | [SPEC] | E3-04 | 2 |
| E3-11 | Manual Onshape oracle procedure: human exports tessellation at fixed chord/angle tolerance for fixtures; stored as golden reference with ADR-guarded hashes | [HUMAN] | E1-07 | 0.5 |

### E4 — Meshing (G4: tet mesh of sample assembly with min dihedral > 15°, all optical faces tagged, passes all checkers)

| WI | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E4-01 | `sk-mesh` types: `SurfaceMesh`, `VolumeMesh`, tags, sizing field trait, IO (VTK legacy + XML, MSH 4.1, OBJ) | [SPEC] | E2 | 1.5 |
| E4-02 | `sk-validate` mesh checkers: conformity, orientation, manifoldness, watertightness, Euler, Delaunay property, quality histograms | | E4-01 | 1.5 |
| E4-03 | `inspect_mesh` tool: text report (worst 10 elements, histograms, components) + PNG render of a region (so agents can see) | | E4-02 | 1.5 |
| E4-04 | `sk-mesh-gmsh` subprocess fallback behind `Mesher`; temporary; documented GPL isolation | | E4-01 | 1 |
| E4-05 | `sk-mesh-surf` v1: per-face parametric-space CDT (Ruppert via `spade` or own), curvature sizing, trim boundaries sampled to chord tolerance, edge matching across faces → watertight | [SPEC] [ORACLE] | E3-05, E4-02 | 3 |
| E4-06 | 3D Delaunay core: Bowyer-Watson with `sk-predicates`, point location, symbolic perturbation for degeneracies; property tests on adversarial generators | [SPEC] | E2-06, E4-02 | 3 |
| E4-07 | Boundary recovery (Si 2015): constrained facets/segments, Steiner insertion policy, recovery report | [SPEC] | E4-06 | 3 |
| E4-08 | Delaunay refinement with sizing field (Shewchuk 1998 / CDS ch. 8); termination guarantees documented | [SPEC] | E4-07 | 2 |
| E4-09 | Sliver handling: quality measure, perturbation/exudation pass, fallback to local remesh; report | [SPEC] | E4-08 | 2 |
| E4-10 | Tet10 promotion: mid-edge nodes projected to surface for boundary edges | | E4-08 | 1 |
| E4-11 | Corpus scoreboard: per-model pass/fail, min dihedral, max aspect, count, time; JSON in CI artifacts; regression check | | E4-06, E1-08 | 1 |
| E4-12 | Auto-minimizer: shrink failing point sets / STEP entity sets to smallest repro; store in `fixtures/repro/` | | E4-06 | 1.5 |
| E4-13 | `sk-mesh-axi`: 2D CDT of cross-section + revolve/sweep → Hex8/Wedge6 (deferred until Hex elements exist) | [SPEC] | E5-01 | 2 |

### E5 — FEM core and thermal (G5: all analytic thermal benchmarks pass; MMS convergence order verified)

| WI | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E5-01 | `sk-fem`: element trait, Tet4/Tet10 shape functions and derivatives, Gauss quadrature tables, Jacobian checks | [SPEC] | E4-01 | 2 |
| E5-02 | `sk-fem` assembly: DOF numbering, sparse COO→CSR, Dirichlet by elimination or penalty (ADR), Neumann/Robin integration on tagged faces | [ADR] | E5-01 | 2 |
| E5-03 | `sk-fem` solve: `faer` sparse Cholesky/LU; CG+Jacobi/IC fallback; solver report (residual, time, nnz) | | E1-04, E5-02 | 1 |
| E5-04 | `sk-thermal` steady conduction: BC set per §2.3; typed load/BC model; result type with units | [SPEC] | E5-03 | 2 |
| E5-05 | Thermal verification suite: 1D rod linear, rod with generation, sphere with convection; MMS order test; tolerances in registry | | E5-04 | 1.5 |
| E5-06 | Thermal transient (implicit Euler), time-step control, checkpointing to run dir (v1.1) | [SPEC] | E5-04 | 2 |

### E6 — Structural (G6: patch tests, cantilever, free/constrained thermal expansion pass; MMS order verified)

| WI | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E6-01 | `sk-structural` linear elastic static: B-matrix, isotropic constitutive, body loads (gravity), traction on tagged faces, point loads via nearest node with warning | [SPEC] | E5-03 | 2.5 |
| E6-02 | Thermal strain load from `sk-thermal` result on same mesh; reference temperature per material | | E6-01, E5-04 | 1 |
| E6-03 | Mount idealizations: fixed, pinned, prescribed displacement, kinematic (3-2-1) via local frames and MPC/penalty (ADR) | [ADR] | E6-01 | 2 |
| E6-04 | Stress recovery: element stress, von Mises, principal; nodal averaging with flag | | E6-01 | 1 |
| E6-05 | Structural verification suite: patch tests, cantilever, free plate ΔT, constrained bar ΔT; MMS | | E6-02 | 1.5 |
| E6-06 | Cross-check vs open-source solver chosen in E1-01, run as subprocess on the same mesh; stored references | [ORACLE] | E6-05 | 1.5 |

### E7 — STOP coupling and optics (G7: end-to-end run on sample assembly; thin-lens soak matches analytic thermal defocus)

| WI | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E7-01 | `sk-optics-api`: trait `OpticalSystem` (list surfaces, apply RBM, apply sag perturbation as Zernike or grid, set index delta, evaluate metrics); `sk-optics-null` backend | [SPEC] [HUMAN] | OQ-2, OQ-3 | 1.5 |
| E7-02 | `sk-optics-aurora` backend (private or feature-gated); API additions proposed as PRs to `aurora` | [HUMAN] | E7-01, E3-01 | 2 |
| E7-03 | `sk-stop` surface extraction: displacement field on tagged optical faces; interpolation from nodes to a uniform aperture grid | | E6-04, E4-09 | 1.5 |
| E7-04 | `sk-stop` RBM fit: 6-DOF least squares per surface; residual; conditioning report | [SPEC] | E7-03 | 1 |
| E7-05 | `sk-stop` figure fit: Zernike (Noll/Fringe selectable, normalized on aperture), grid sag; fit quality; flag poor fits | [SPEC] | E7-04 | 1.5 |
| E7-06 | `sk-stop` thermo-optic: bulk dn/dT per element from thermal field (volume-weighted); v1.1 per-element ray path | | E5-04, E2-03 | 1 |
| E7-07 | `sk-stop` pipeline: full run orchestration through `sk-jobs`; compare-runs; sensitivity table (per-surface contribution to WFE) | | E7-05, E7-06 | 2 |
| E7-08 | STOP verification: RBM and Zernike recovery to 1e-9; thin-lens soak focal shift vs analytic; gravity in 3 orientations sanity | | E7-07 | 1 |

### E8 — MCP servers, CLI, agent guide (G8: a fresh agent completes a STOP run from `docs/agent-guide.md` alone)

| WI | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E8-01 | MCP scaffolding on `rmcp`: shared tool-registration macro, schema generation, job-backed long calls | [SPEC] | E2-04 | 1.5 |
| E8-02 | `sk-mcp-geom`, `sk-mcp-mesh`: import, tag, mesh, inspect | | E8-01, E4 | 1 |
| E8-03 | `sk-mcp-thermal`, `sk-mcp-structural` | | E8-01, E5, E6 | 1 |
| E8-04 | `sk-mcp-optics`, `sk-mcp-stop`: run_full, run_thermal, run_structural, map_to_optics, evaluate, compare_runs, provenance | | E8-01, E7 | 1.5 |
| E8-05 | `sk-cli` mirroring every tool; scripted end-to-end session in CI | | E8-04 | 1 |
| E8-06 | `docs/agent-guide.md`: sequencing, failure modes, what to check after each step; contract tests | | E8-05 | 1 |

### E9 — UI spec (G9)

| WI | Title | Tags | Deps | Est |
|---|---|---|---|---|
| E9-01 | `docs/ui-spec.md`: views, comparisons, provenance graph, approve/reject/rerun, agent transcript; stack recommendation | | E8 | 1.5 |

---

## 6. Gates

Each gate: worker posts a summary (done / verified / open), the human reviews, the
orchestrator updates status here and in `CLAUDE.md`. No epic starts before its gate deps.
Epics E4, E5 can run in parallel after G3; E6 after E5-03; E7 after G4 and G6.

| Gate | Exit criteria |
|---|---|
| G0 | CI green on empty workspace; license scan active; knowledge base indexed |
| G1 | ADR 0013 (solver sourcing) approved; E1-05 and E1-06 specs approved; fixtures present |
| G2 | Core crates documented and tested; predicates pass adversarial suites vs `rug` |
| G3 | STEP round trip matches OCCT on all fixtures; ≥90% corpus pass on face/edge/bbox/area/volume |
| G4 | Tet mesh of sample assembly: min dihedral >15°, all checkers pass, all optical faces tagged; corpus scoreboard published |
| G5 | Thermal benchmarks and MMS order pass |
| G6 | Structural benchmarks and MMS order pass; cross-check vs external solver within tolerance |
| G7 | End-to-end STOP on sample assembly < 5 min; analytic soak test passes |
| G8 | Fresh agent completes a run from the guide; contract tests green |
| G9 | UI spec approved |

---

## 7. Status table (orchestrator updates)

| WI | Status | Branch/PR | Notes |
|---|---|---|---|
| E0-01 | todo | | |

---

## 8. Risks and watch items

| Risk | Signal | Response |
|---|---|---|
| `ruststep` too incomplete | E1-03 taxonomy shows >20% entity gaps on AP242 | Fork and extend; ADR |
| Surface mesher watertightness across faces | E4-05 oracle diffs on shared edges | Snap to shared edge samples first; edge-first meshing |
| Sliver long tail | E4-11 scoreboard plateaus below 90% | Add exudation + local remesh; do not lower thresholds |
| `aurora` API gaps | E7-02 needs >3 new entry points | Batch as one PR; feature-gate |
| Agent test gaming | CI `#[ignore]` diff or tolerance diff fires | Reject PR; add to `docs/knowledge/05-ai-failure-modes.md` |
| GPL contamination | `cargo-deny` or container scan finds GPL source | Purge, document, rewrite from paper |
