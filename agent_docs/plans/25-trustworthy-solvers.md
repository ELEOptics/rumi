# Plan #25: Trustworthy solvers

Status: done 2026-10-05
Branch: `plan/25-trustworthy-solvers`   PR: #34   Depends on: plan #4   Roadmap: `agent_docs/roadmap.md`, row B

## Problem
The walking skeleton (plan #4) proves the Tet4 thermal and structural solvers only on linear fields,
which Tet4 reproduces exactly. Nothing yet shows that they converge at the rate the theory says on a field
that is not linear, or that a heat source or a body force is right. ADR-0006 was accepted, but its verdict
says E1-01's solver research is still owed. Before phos-core builds on rumi's fields (R3), the human wants
evidence that the solvers are right and a decided solver-sourcing ADR.

## Outcomes

Oracle: where the expected values come from (`agent_docs/agents/workflow.md`, Oracles); R2's oracles in `agent_docs/roadmap.md`, approved 2026-10-04 (CR #40).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
|---|---|---|---|---|
| O1 | Steady conduction converges at Tet4's theoretical rate on the Gmsh mesh path | Given Gmsh meshes of `fixtures/step/bar.step` at 5, 2.5 and 1.25 mm, a smooth manufactured T (a product of sines), exact T on every boundary node and the heat source q = −k∇²T; when `rumi_fem::solve_conduction` runs on each; then the observed order (h from the tet count, `h ∝ N^(-1/3)`) between successive meshes is ≥ 1.8 in the L2 error and ≥ 0.9 in the H1-seminorm error | `property` MMS observed order (Brenner and Scott ch. 4–5) | `crates/rumi-fem/tests/mms_thermal.rs::conduction_converges` |
| O2 | A uniform heat source gives the closed-form parabola through the product API | Given the bar with T = 300 K at z = 0 and z = 100 mm, insulated sides, uniform q and k by value; when `rumi_thermal::run_steady_from_step` runs; then the relative L2 error of T − 300 K against q·z·(L − z)/(2k) is within a tolerance justified from O(h²) with a stated safety factor, and each end's reaction is −q·A·L/2 to round-off (exact for Galerkin: the test function z/L is in the FE space, so the end flux is exact) | `closed-form` q·z·(L − z)/(2k) | `crates/rumi-thermal/tests/o2_rod_generation.rs::rod_parabolic_profile` |
| O3 | Linear elasticity converges at Tet4's theoretical rate on the Gmsh mesh path | As O1 for a smooth manufactured u (all three components non-linear), exact u on every boundary node and the body force b = −∇·σ(u); `rumi_fem::solve_elastic`; L2 order ≥ 1.8, H1-seminorm order ≥ 0.9 | `property` MMS observed order (Brenner and Scott ch. 4–5) | `crates/rumi-fem/tests/mms_elastic.rs::elastic_converges` |
| O4 | Gravity gives the closed-form column sag through the product API | Given the bar standing on the three rollers of plan #4's O2, ν = 0 (so the 1D solution is exact with a roller base) and the body force b = (0, 0, −ρ\|g\|); when `rumi_structural::run_static` runs; then u = (0, 0, −ρ\|g\|·(L·z − z²/2)/E) within a tolerance justified as in O2, and the chain is structural → thermal → mesh | `closed-form` ρ\|g\|·(L·z − z²/2)/E | `crates/rumi-structural/tests/o4_gravity_column.rs::column_under_self_weight` |
| O5 | A reviewer sees the error fields, not only pass or fail | Given the O1–O4 runs; when they finish, each leaves a legacy VTK with the FE field and, for O1 and O3, the error field (`T_err_K`, `u_err_mm`) at every mesh size; then `tools/render/render.py --field <name>` PNGs are attached to the plan PR (`gh pr edit --attach`), never committed | `user` PNGs reviewed on the PR | O1–O4 assert their VTK files exist; PNGs on the PR |
| O6 | The solver-sourcing question is answered with evidence | Given `agent_docs/knowledge/09-research-backlog.md`; when M1 ends; then `agent_docs/knowledge/10-solver-options.md` has a row for every FEM framework, sparse solver, meshing and CAD/STEP candidate there (optics and corpus excluded: aurora's and E1-08's), each licence verified against upstream (URL and date); faer sparse Cholesky, LU and CG timings from ≈10^3 to ≈10^5 DOF from a committed example, with the command that reruns them; and ADR-0016 (solver sourcing) is `proposed`, confirming or superseding ADR-0006. The human decides it at the M1 demo | `user` the human decides ADR-0016 at the M1 demo | human review at the M1 demo; the benchmark command reruns |
## Non-goals
- Convection (Robin) BC and the sphere benchmark (rest of E5-05). Next: R3, if the lens assembly needs a film coefficient.
- Cantilever, more patch tests and the constrained-bar ΔT (rest of E6-05). A Tet4 cantilever locks in bending; it is meaningful with Tet10. The constrained bar needs reactions or stresses. #36.
- Tet10 (E5-01). The pre-mortem did not flag Tet4. Later row, #35.
- `rumi-materials` and the OQ-10 review (E2-03), mount idealizations (E6-03), stress recovery (E6-04). Moved to R3, scoped against the lens assembly. So no `Density` or `Acceleration` units: `run_static` takes the body force ρg directly.
- Nodal max-error order. L2 and H1 are the verification norms.
- Cross-check against an external solver (E6-06). After ADR-0016 picks the oracle, #37.
- Transient conduction (E5-06).
- A public named-field VTK writer. The MMS tests append their error fields to `write_vtk`'s output (valid legacy VTK).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
|---|---|---|
| #1 | related | Roadmap. This plan is its sub-issue; R2 is marked active in the plan commit |

## Constraints and assumptions
- M1 is a spike milestone, not a walking skeleton: plan #4 delivered the skeleton. It comes first so a finding against in-house revises M2 and M3 before they are built.
- Clean room (ADR-0002): the research reads documentation, licences, papers and release notes only. No GPL, AGPL or LGPL source (CalculiX, Code_Aster, deal.II, FEniCSx, Netgen, TetGen, Gmsh, OCCT). Stuck: stop and ask the human.
- Tests that mesh fail, never skip, without Gmsh on `PATH` (plan #4 policy). `rumi-fem`'s tests now need Gmsh; its README says so.
- A Tet4 Galerkin solve with the source or body force interpolated linearly per tet keeps O(h²) in L2 and O(h) in H1 (Brenner and Scott, ch. 4 and 5). Each threshold and tolerance lives in the crate's `tests/tolerances.rs` with that citation.
- `h` comes from the tet count, not the nominal size. The 5 mm mesh (two tets across) may be pre-asymptotic: if 5→2.5 misses and 2.5→1.25 holds, add a finer size by CR, never lower the threshold. Record the finding in `11-quirks.md`.
- The MMS helper re-derives Tet4 gradients in `tests/common` (the kernels in `tet4.rs` are `pub(crate)`, ADR-0009).
- Plan #4's tests change only their call sites (a zero source, a zero body force), in `o1_bar_steady.rs`, `o2_free_expansion.rs`, `crates/rumi-fem/tests/patch.rs` and unit tests in `elastic.rs` and the thermal and structural `lib.rs`. No assertion, tolerance or expected value changes, so ADR-0011 does not apply.
- `rumi-fem` implements the source and body-force loads directly. The product layer (`rumi-thermal`, `rumi-structural`) returns `rumi_core::Error::NotImplemented` for a non-zero source or body force until its item wires it.
- The benchmark measures peak memory with `/usr/bin/time -l` in its command, not a new crate. If faer has no CG, the example writes a plain Jacobi-preconditioned CG and says so; the quirk goes in `11-quirks.md`.

## Decisions
Relies on ADR-0006, 0007, 0009, 0010, 0011, 0014. Writes ADR-0016 (solver sourcing), `proposed`, decided by the human at the M1 demo. If it supersedes ADR-0006, M2 and M3 are revised by CR before they start.

Core changes, approved with this plan:
- `rumi-core` units `HeatGeneration` (W/m³) and `BodyForce` (N/m³); two rows in the `CONVENTIONS.md` units table.
- Public API (not consumed by phos-core or phos yet, so no follow-up there): `rumi_fem::solve_conduction` gains a per-node `&[HeatGeneration]`, `rumi_fem::solve_elastic` a per-node `&[[BodyForce; 3]]`, `rumi_thermal::run_steady_from_step` a uniform `HeatGeneration`, `rumi_structural::run_static` a uniform `[BodyForce; 3]`.
- `agent_docs/adr/0016-solver-sourcing.md` (new, proposed).

Not core: `rumi-fem` gains `rumi-mesh-gmsh` as a dev-dependency (its own `Cargo.toml`); `tools/render/render.py` gains `--field`. Roadmap edit in the plan commit: R2 active; E2-03, E6-03, E6-04 move to R3; R2's exit criterion becomes this plan's outcomes.

## Milestones

### M1: Solver sourcing decided ✅ done 2026-09-27, demoed 2026-10-04 (ADR-0016 accepted)   GitHub: `P25 M1: Solver sourcing decided`
Demo: read `10-solver-options.md`, rerun the benchmark with the command it gives, decide ADR-0016.   Proves: O6
No code acceptance test: the outcome is a decision.

| Issue | Work item | Files | Test | After |
|---|---|---|---|---|
| #26 | Spike (E1-04) and sparse-solver research: faer sparse Cholesky, LU and CG (Jacobi) on synthetic 3D Laplacians, scalar and 3-DOF block, ≈10^3 to ≈10^5 DOF (factor and solve time, nnz, peak memory, residual), in a committed example that builds its own matrices; then faer, sprs, russell, SuiteSparse bindings and iterative solvers against 09's criteria, with those timings | `crates/rumi-fem/examples/faer_bench.rs`, `agent_docs/knowledge/10-solver-options.md` | spike: `/usr/bin/time -l cargo run --release -p rumi-fem --example faer_bench` output on the issue; every row has a verified licence (URL, date) | none |
| #27 | Research (E1-01, FEM): MFEM, deal.II, FEniCSx, CalculiX, Code_Aster, Elmer, fenris and every Rust FEM crate on crates.io, against 09's criteria | `agent_docs/knowledge/10-solver-options.md` | spike: as above | #26 |
| #28 | Research (E1-01, meshing and CAD/STEP): the meshing and CAD/STEP candidates in 09; recommendation; ADR-0016 `proposed`; knowledge README index | `agent_docs/knowledge/10-solver-options.md`, `agent_docs/adr/0016-solver-sourcing.md` (+ `agent_docs/knowledge/README.md`) | human decides ADR-0016 at the demo | #27 |

### M2: Thermal converges ✅ done 2026-10-04, demoed 2026-10-04 (#48: go)   GitHub: `P25 M2: Thermal converges`
Demo: `cargo test -p rumi-fem --test mms_thermal -- --nocapture` prints the L2 and H1 errors and orders per size;
`cargo test -p rumi-thermal --test o2_rod_generation`; PNGs of the 1.25 mm error field and the rod on the PR.   Proves: O1, O2, O5 (thermal)

| Issue | Work item | Files | Test | After |
|---|---|---|---|---|
| #29 | `rumi-core` units `HeatGeneration`, `BodyForce` (+ `CONVENTIONS.md`, `crates/rumi-core/README.md`) | `crates/rumi-core/src/lib.rs` | `new(x).value() == x` for each | #28 |
| #30 | O1 and O2 acceptance tests, skipped, and the source load: `solve_conduction` takes a per-node source (consistent load, linear per tet; reactions include it); `run_steady_from_step` takes `q` and returns `NotImplemented` when non-zero; plan #4 call sites pass zero; MMS helper (bar meshes at three sizes, L2 and H1-seminorm errors by Gauss quadrature, observed order, error field appended to the VTK); `rumi-mesh-gmsh` dev-dependency; fem README | `crates/rumi-fem/src/assemble.rs`, `crates/rumi-thermal/src/lib.rs` (+ `crates/rumi-fem/tests/{common/mod.rs,mms_thermal.rs,tolerances.rs,patch.rs}`, `crates/rumi-thermal/tests/{o2_rod_generation.rs,tolerances.rs,o1_bar_steady.rs}`, `crates/rumi-structural/tests/o2_free_expansion.rs` (call site, CR #41), `crates/rumi-fem/Cargo.toml`, `README.md`, `crates/rumi-thermal/README.md`) | unit: a cube with uniform q fixed on its boundary has total reaction −q·V; helper: a linear field has zero error, a quadratic on one tet matches a hand-computed error; `mms_thermal.rs::conduction_converges`, `o2_rod_generation.rs::rod_parabolic_profile` ignored citing the next item (#31 / #33); each new test file has one `oracle:` line (CR #40): `common/mod.rs` closed-form (the hand-computed quadratic on one tet), `mms_thermal.rs` property (Brenner and Scott ch. 4–5), `o2_rod_generation.rs` closed-form q·z·(L − z)/(2k) | #29 |
| #31 | `rumi-thermal` wires the uniform source; unskip O1 and O2; `render.py --field`; PNGs on the PR; pre-asymptotic finding in `11-quirks.md` if any; thermal README | `crates/rumi-thermal/src/lib.rs`, `tools/render/render.py` (+ tests, `README.md`s) | O1 and O2 green | #30 |
| #42 | Review M2 finding 2: `solve_conduction` returns `Error::SourceLength { len, nodes }` for a wrong-length source instead of panicking (approach: a `#[non_exhaustive]` variant beside `NodeOutOfRange`, so the change doesn't break callers; #32 returns it from `solve_elastic`) | `crates/rumi-fem/src/lib.rs`, `crates/rumi-fem/src/assemble.rs` (+ `crates/rumi-fem/README.md`) | unit: a one-tet mesh with three source values returns `SourceLength { len: 3, nodes: 4 }` | #31 |
| #43 | Review M2 finding 4: one `volume_and_gradients` evaluation per tet in `solve_conduction` (approach: compute the consistent load in the same per-tet pass as the element matrix; `tet4.rs` unchanged unless needed) | `crates/rumi-fem/src/assemble.rs` | refactor: the existing unit tests, `patch.rs` and `mms_thermal` orders unchanged to 3 decimals | #42 |

### M3: Structural converges ✅ done 2026-10-05, demoed 2026-10-05 (#59: go)   GitHub: `P25 M3: Structural converges`
Demo: `cargo test -p rumi-fem --test mms_elastic -- --nocapture`; `cargo test -p rumi-structural --test o4_gravity_column`;
PNGs of the u error field and the sagged column (warped) on the PR.   Proves: O3, O4, O5 (structural)

| Issue | Work item | Files | Test | After |
|---|---|---|---|---|
| #32 | O3 and O4 acceptance tests, skipped, and the body-force load: `solve_elastic` takes a per-node body force (consistent load); `run_static` takes a uniform `[BodyForce; 3]` and returns `NotImplemented` when non-zero; plan #4 call sites pass zero | `crates/rumi-fem/src/elastic.rs`, `crates/rumi-structural/src/lib.rs` (+ `crates/rumi-fem/tests/mms_elastic.rs`, `crates/rumi-structural/tests/{o4_gravity_column.rs,tolerances.rs,o2_free_expansion.rs}`) | unit: a cube with uniform b fixed on its boundary has total reaction −b·V; `mms_elastic.rs::elastic_converges`, `o4_gravity_column.rs::column_under_self_weight` ignored citing the next item (#31 / #33); each new test file has one `oracle:` line (CR #40): `mms_elastic.rs` property (Brenner and Scott ch. 4–5), `o4_gravity_column.rs` closed-form ρ\|g\|·(L·z − z²/2)/E | #31 |
| #33 | `rumi-structural` wires the body force; unskip O3 and O4; PNGs on the PR; structural README; `CLAUDE.md` commands re-verified | `crates/rumi-structural/src/lib.rs` (+ tests, `README.md`, `CLAUDE.md`) | O3 and O4 green | #32 |
| #49 | Review M3 finding 1: the docs name `solve_elastic`'s body-force load (approach: `body_force` in the fem README signature, the consistent load `∫ N_i b dV` beside the thermal strain; module doc and `run_static` doc say both loads) | `crates/rumi-fem/README.md`, `crates/rumi-fem/src/elastic.rs` (module doc), `crates/rumi-structural/src/lib.rs` (doc) | docs: `scripts/check.sh --fast` green (rustdoc `-D warnings`) | #33 |
| #50 | Review M3 finding 2: a unit test pins the consistent body-force split (approach: one tet, b at one node, zero thermal strain; the element load equals `V/20·[2,1,1,1]·b`; red shown against a lumped split; `element` stays private, so the test is in `mod tests`) | `crates/rumi-fem/src/elastic.rs` (`mod tests`) | unit: `body_force_at_one_node_gives_consistent_split`, oracle closed-form `∫ N_a N_d dV = V(1+δ_ad)/20` | #49 |
| #53 | Review M3 round 2 finding 2: `solve_elastic` returns `Error::SourceLength` for a wrong-length `temperature`, as for `body_force` (approach: the same length check before assembly; drop the `# Panics` doc section; the README `Error` line covers both inputs) | `crates/rumi-fem/src/elastic.rs` (+ `mod tests`, `crates/rumi-fem/README.md`) | unit: `wrong_length_temperature_is_an_error`, a one-tet mesh with three temperatures returns `SourceLength { len: 3, nodes: 4 }` | #50 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
|---|---|---|
| ADR-0016 finds against in-house | M2 and M3 built on the wrong base | M1 runs first; a no-go revises M2 and M3 by CR |
| The 5 mm mesh is pre-asymptotic | O1 or O3 order misses on the coarse pair | h from the tet count; add a finer size by CR, never lower the threshold |
| Gate time grows with the 1.25 mm meshes | slower `check.sh` | mesh each size once per test binary; ≈30k DOF at most |
| Research drifts into GPL/LGPL source | clean-room breach | docs, licences, papers only; stop and ask the human (ADR-0002) |

## Change log
2026-09-27: approved; issues #26–#33, milestones P25 M1–M3.
2026-09-27: CR #38 accepted (orchestrator): `check-tests-touched` ignores `crates/*/examples`, so spike #26's example commits.
2026-10-04: CR #40 accepted (orchestrator, keeps every invariant): plan adopts workflow 87bcd07 after main was merged (317b618): roadmap row B, Oracle column (R2's oracles, approved by the user 2026-10-04), `oracle:` lines in #30's and #32's new test files, aurora → phos-core (ADR-0017).
2026-10-04: M1 demo (user): benchmark rerun reproduced within 2%; ADR-0016 accepted. Open questions: MUMPS not used; rsparse provenance check allowed only if a row wants it; deal.II stays excluded; weka and tritet excluded under the rule that a port or binding counts as the program (`CLAUDE.md`, `06-licenses.md`). M2 may start.
2026-10-04: CR #41 accepted (orchestrator, keeps every invariant): #30's Files add `crates/rumi-structural/tests/o2_free_expansion.rs` (zero-source call site, already allowed by Constraints; #32 keeps it for the body force) and `crates/rumi-thermal/README.md` (signature line), so the gate stays green between #30 and #32.
2026-10-04 headless: accept CR #41 (row: Split, CR triage, commit order, wave dispatch).
2026-10-04 headless: backlog #42 into M2 (row: Split, CR triage, commit order, wave dispatch).
2026-10-04 headless: backlog #43 into M2 (row: Split, CR triage, commit order, wave dispatch).
2026-10-04: review M2 round 1: 0 blocking, 4 backlog. #42 and #43 pulled into M2; #44 (ADR-0011, a test asserting a temporary guard was replaced in #31; needs the human's label) and #45 (`check.sh` lacks the zensical build; core) stay plain issues. #32 gets a note: its guard is not asserted by a test that #33 would delete, and `solve_elastic` returns `SourceLength`.
2026-10-04 headless: #47 (review M2 round 2 finding 2, `tet4.rs` oracle-line colon) stays a plain issue, not pulled into M2: a comment-only source change fails `check-tests-touched.sh`, so it waits for the next item that touches `tet4.rs`'s tests (row: Split, CR triage, commit order, wave dispatch).
2026-10-04: review M2 round 2: 0 blocking, 2 backlog, nothing pulled in. #46 (`check-tests-touched.sh` single-ref range; core) and #47 stay plain issues. M2 ticked; O5's oracle is `user`, so the demo is escalated.
2026-10-04 #48 (user): go
2026-10-05 headless: backlog #49 into M3 (row: Split, CR triage, commit order, wave dispatch).
2026-10-05 headless: backlog #50 into M3 (row: Split, CR triage, commit order, wave dispatch).
2026-10-05: review M3 round 1: 0 blocking, 3 backlog. #49 (stale `solve_elastic` docs) and #50 (consistent-split unit test) pulled into M3; #51 (duplicated structural test helpers) stays a plain issue until a third structural test lands. #52 (`render.py --field` vector clim, from #33's worker) filed. #33 kept `CLAUDE.md` unchanged: its commands re-verified correct on 2026-10-04, and the dated heading the item named was dropped from the workflow standard.
2026-10-05 headless: #49 and #50 land in one commit: #49 is docs-only in `elastic.rs` and `rumi-structural/src/lib.rs`, which `check-tests-touched.sh` refuses alone (as #47), and #50's inline test in `elastic.rs` satisfies it (row: Split, CR triage, commit order, wave dispatch).
2026-10-05 headless: backlog #53 into M3 (row: Split, CR triage, commit order, wave dispatch).
2026-10-05: review M3 round 2: 0 blocking, 4 backlog. #53 (wrong-length `temperature` panics in `solve_elastic`) pulled into M3; #54 (`tests/tolerances.rs` comments; comment-only test change, waits as #47), #55 (`too_many_arguments` in both solvers; revisit at E6-01) and #56 (`common::errors` takes `Temperature` for displacements; with #51) stay plain issues. M2 heading marked demoed (#48).
2026-10-05: review M3 round 3: 0 blocking, 2 backlog, nothing pulled in. #57 (`Error::SourceLength` doc and `Display` don't name `temperature`; a source-only change, waits as #47, or with #54) and #58 (shared one-tet test mesh; with #51, #56) stay plain issues. M3 ticked; O5's oracle is `user`, so the demo is escalated.
2026-10-05 #59 (user): go
2026-10-05: `CLAUDE.md` commands re-verified: `cargo test --workspace` and `scripts/check.sh` green on 22525e1 (0 ignored), `--fast` exists, `core.hooksPath` is `.githooks`, cargo-deny 0.20.2, Gmsh venv at `tools/oracle-gmsh/.venv`, stable Rust edition 2024. No change.
2026-10-05: done. Every work item `done`, M1–M3 demoed, roadmap row B marked done.
2026-10-05 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
