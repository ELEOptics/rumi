# Plan #4: Walking skeleton: STEP to temperature and displacement fields

Status: done 2026-09-26
Branch: `plan/4-walking-skeleton`   PR: #17   Depends on: none   Roadmap: `agent_docs/roadmap.md`, row A

## Problem
rumi has no code. The roadmap's rows are horizontal layers, and no one can yet see a STEP file turn into
the fields aurora needs, so no ADR premise has been tested. This plan builds the thinnest path, in code the
roadmap keeps: STEP in, Gmsh (subprocess) tet mesh, in-house Tet4 steady thermal, then linear static with
thermal strain, and temperatures and displacements out on tagged faces, each step written as a provenance run.

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Test |
|---|---|---|---|
| O1 | A STEP part becomes nodal temperatures on tagged faces, in a run directory with provenance | Given `fixtures/step/bar.step` (box 10×10×100 mm at the origin), T = 300 K on the face at z = 0 and 400 K on the face at z = 100 (faces picked by plane), k by value; when `rumi_thermal::run_steady_from_step` runs; then every node's T = 300 K + z·(1 K/mm) within the test tolerance, the heat flow through z = 0 is Q = k·A·ΔT/L (= 0.1·k W, catches mm/m slips), `fields.json` has an entry for each of the 6 `gmsh:<id>` tags, and the manifest chain is thermal → mesh with the Gmsh version recorded | `crates/rumi-thermal/tests/o1_bar_steady.rs::bar_linear_profile` |
| O2 | The thermal result drives a linear static solve and yields displacements on tagged faces | Given a thermal run of the bar at uniform T0 + ΔT (both ends at the same T), T_ref = T0, α, E, ν by value, u_x = 0 on the face at x = 0, u_y = 0 at y = 0, u_z = 0 at z = 0 (the three rollers remove all six rigid-body modes); when `rumi_structural::run_static` runs on that thermal run; then every node's u = α·ΔT·(x, y, z) within the test tolerance (linear, so exact for Tet4), and the manifest chain is structural → thermal → mesh | `crates/rumi-structural/tests/o2_free_expansion.rs::bar_free_expansion` |
| O4 | A reviewer sees the O1 and O2 fields as images, without the images entering git | Given the O1 and O2 runs; when they finish, each run dir holds `result.vtk` (legacy VTK, Tet4 as VTK_TETRA, point data `T_K` and/or `u_mm`), and `tools/render/render.py` turns it into a PNG; then the PNGs render in PR #17 via `gh pr edit --attach` and no PNG is committed | `crates/rumi-mesh/src/vtk.rs` unit test; `result.vtk` exists in O1 and O2; PNGs on the PR |
| O3 | The gate rejects GPL-family dependencies and a bare `#[ignore]` | Given a planted bare `#[ignore]`, or a GPL-licensed dependency; when `scripts/check.sh` runs; then it fails and names the offence. Without them it passes | shell demo in the harness item, red and green recorded on its issue |

## Non-goals
- OCCT (pythonocc subprocess, `rumi-geom-occt`). Gmsh imports STEP itself, so the skeleton does not need it. It returns as the oracle in the STEP/B-rep row; ADR-0004 stays `proposed`.
- Stable face tags from STEP names (E3-09). Tags are `gmsh:<surface id>`; tests pick faces by plane. Next: the sample-assembly row.
- The aurora field format (E7-03). `fields.json` is provisional and says so. Next: the sample-assembly row, with aurora.
- `rumi-materials` and OQ-10. Material properties are passed by value.
- Full `rumi-jobs` (E2-04: cache hits, `submit/status/result/cancel`, `schemars` manifest, spec). The skeleton writes a run directory keyed by an input hash, with a manifest. Next: the harness row.
- Full `rumi-predicates` (E2-06: incircle, insphere, filter proofs, `rug` property tests). The skeleton wraps `robust::orient3d` only, for the mesh reader's orientation check.
- `rumi-validate` and mesh checkers (E2-05, E4-02).
- Thermal and structural verification suites (E5-05, E6-05), MMS, mount idealizations (E6-03), stress recovery (E6-04), Tet10. Next: the trustworthy-solvers row.
- VTK XML, MSH and OBJ writers, a CLI, MCP servers, `inspect_mesh` (E4-03). M3 adds legacy VTK output and a demo-only PNG renderer; the rest of E4-01 IO waits for its SPEC.
- The rest of E0-02: the predicate lint and the test-immutability diff. Next: the harness row.
- The sample lens assembly (E1-07). Needs you in Onshape; the sample-assembly row.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
|---|---|---|
| #1 | related | Roadmap. This plan is its sub-issue; its Plans table is reshaped into vertical rows in the plan commit |

## Constraints and assumptions
Verified in the planning spike (2026-09-26, macOS arm64):
- `pip install gmsh==4.15.2` works. The pip `bin/gmsh` starts with `#!/usr/bin/env python`: the venv's `bin` must be on `PATH`, or it fails with `ModuleNotFoundError: gmsh`.
- `gmsh bar.geo -0 -o bar.step -format step` with `SetFactory("OpenCASCADE"); Box(1) = {0,0,0, 10,10,100};` writes a STEP box in mm (`SI_UNIT(.MILLI.,.METRE.)`, 6 `ADVANCED_FACE`).
- `Merge "bar.step"; Mesh.MeshSizeMax = 5; Mesh.MshFileVersion = 4.1; Mesh.SaveAll = 1;` then `gmsh mesh.geo -3 -o bar.msh` keeps mm (max z = 100) and writes MSH 4.1 ASCII: `$Entities` with 6 surfaces, `$Elements` blocks per entity (types 15 point, 1 line, 2 tri3, 4 tet4), each block carrying its entity dim and tag.

Policy: a test that needs Gmsh fails, never skips, when `gmsh` is not on `PATH`, with an error naming `tools/oracle-gmsh/requirements.txt`.

Assumptions (a false one becomes a CR):
- Gmsh Tet4 node order equals VTK_TETRA (CONVENTIONS.md). The reader checks orientation with `orient3d` and errors on a non-positive tet, so a mismatch fails loudly in #10.
- `faer` 0.24.4 (current on crates.io, 2026-09-26) has a sparse Cholesky for SPD systems of about 10^4 DOF, and its MSRV is ≤ the workspace `rust-version` (1.85). The worker verifies both before use (knowledge 05 #8); a needed `rust-version` bump is approved here.
- The pip Gmsh wheel on Ubuntu may need system GL/X libraries (`libglu1-mesa`, `libxcursor1`, `libxft2`, `libxinerama1`); #11 finds out in CI.
- A Tet4 Galerkin solve reproduces a linear temperature field and a linear displacement field exactly, so the acceptance tolerances bound solver precision, not discretization.
- Temperature, heat-flow and displacement test tolerances live in each crate's `tests/tolerances.rs` with justification (`agent_docs/testing/README.md`); `rumi-core::tolerance` holds the distance tolerance the face-plane selection uses.
- ADR-0009 (no bare `f64` in public signatures): mesh node coordinates are `rumi_core::Point3` (mm); `rumi-fem` element kernels and matrices stay `pub(crate)`; public entries take typed quantities.

## Decisions
Relies on: ADR-0005 (Gmsh as a temporary subprocess mesher; only its fallback clause is exercised, so it stays `proposed` until the in-house meshing row), ADR-0006 (in-house Tet4 FEM, `proposed`), ADR-0007, 0009, 0010, 0011, 0014. Writes no ADR.
Deviation from `workflow.md` (M1 demo gives verdicts): ADR-0006's premise covers thermal and structural, so its verdict comes at the M2 demo, and it notes that E1-01's solver research is still owed.

Core changes, approved with this plan:
- `Cargo.toml`: `members` gains the crates below; `[workspace.dependencies]`: `faer` 0.20 → 0.24.4, add `sha2` (version verified at use); `rust-version` only if faer requires it.
- `scripts/check.sh`: delete the no-crates guard (#5); add `cargo deny check licenses` and a bare-`#[ignore]` check (#7). New `deny.toml`.
- `.github/workflows/ci.yml`: install `cargo-deny` (#7); Python, system libraries and Gmsh from `tools/oracle-gmsh/requirements.txt` with the venv on `PATH` (#11).
- `tools/oracle-gmsh/` (new: `requirements.txt` pinning `gmsh==4.15.2`, `README.md`), `agent_docs/oracles/gmsh.md` (new protocol: `.geo` in, MSH 4.1 out, tags `gmsh:<surface id>`).
- New `rumi-core` units (`Length`, `Point3`, `Temperature`, `Conductivity`, `Stress`, `Cte`, `Ratio`), tolerance and error types; `CONVENTIONS.md` units table gains `Ratio` (dimensionless, for ν).
- New `rumi-predicates` public API: `orient3d` only.
- Run outputs (provisional, read by aurora later): `nodal.json` (every node: id, xyz mm, T K or u mm), `fields.json` (`{ "<tag>": { "nodes", "xyz_mm", "T_K" | "u_mm" } }`), `reactions.json` (heat flow in W per fixed-T tag).
- `CLAUDE.md` Commands: Gmsh setup line (#11), cargo-deny line (#7).

New crates: `rumi-core`, `rumi-predicates`, `rumi-jobs`, `rumi-mesh`, `rumi-mesh-gmsh`, `rumi-fem`, `rumi-thermal`, `rumi-structural`. Each crate-creating item also writes the crate's `Cargo.toml`, its `members` line and its `README.md` (purpose, key types, how to test).

## Milestones

### M1: STEP bar to temperatures on tagged faces ✅ done 2026-09-26   GitHub: `P4 M1: STEP to temperatures`
Demo: `cargo test -p rumi-thermal --test o1_bar_steady`, then open the run directory it prints: `manifest.json` (Gmsh version, input hash, upstream mesh run), `fields.json` (T per tagged face), `reactions.json`. `scripts/check.sh` fails on a planted bare `#[ignore]`.   Proves: O1, O3

| Issue | Work item | Files | Test | After |
|---|---|---|---|---|
| #5 | Workspace scaffold and `rumi-core`: `Error` with `NotImplemented`; the unit newtypes above; `tolerance::DistTol` with one justified constant; delete the check.sh guard | `crates/rumi-core/src/lib.rs`, `crates/rumi-core/src/tolerance.rs` (+ `Cargo.toml`, `scripts/check.sh`) | `rumi-core` unit tests: unit conversions round-trip; `NotImplemented` converts into `Error` | none |
| #6 | O1 acceptance test, skipped: bar fixture (`fixtures/step/bar.geo` source + generated `bar.step`, command and Gmsh version in `fixtures/README.md`); `rumi-thermal` with `run_steady_from_step(step, mesh_size: Length, fixed: &[(FacePlane, Temperature)], k: Conductivity, runs_root) -> Result<RunId>` returning `Error::NotImplemented`. The test reads the run's JSON with `serde_json` and writes under `env!("CARGO_TARGET_TMPDIR")` | `crates/rumi-thermal/src/lib.rs`, `crates/rumi-thermal/tests/o1_bar_steady.rs` (+ fixtures) | `o1_bar_steady.rs::bar_linear_profile`, `#[ignore = "#13: M1 acceptance"]` | #5 |
| #7 | Harness: `cargo deny check licenses` (deny the GPL family) and a bare-`#[ignore]` check in the gate; CI installs cargo-deny; `CLAUDE.md` setup line | `scripts/check.sh`, `deny.toml` (+ `ci.yml`, `CLAUDE.md`) | O3: red on a planted bare `#[ignore]` and on a planted GPL dep, then green; output on the issue | #6 |
| #8 | `rumi-jobs`: `Run::create(root, tool, tool_version, inputs, upstream)` makes a directory keyed by the SHA-256 of the inputs and writes `manifest.json` (tool, version, git commit, input hashes, upstream run ids, timestamp); `Run::open` reads one back | `crates/rumi-jobs/src/lib.rs` | same inputs → same run id; different input → different id; manifest round-trips its upstream | #5 |
| #9 | `rumi-predicates::orient3d`, wrapping `robust` | `crates/rumi-predicates/src/lib.rs` | sign of a positive, negative and coplanar tet | #5 |
| #10 | `rumi-mesh`: `VolumeMesh` (`Point3` nodes, Tet4, boundary Tri3 grouped by tag) and an MSH 4.1 ASCII reader; error on a non-positive tet via `orient3d` | `crates/rumi-mesh/src/lib.rs`, `crates/rumi-mesh/src/msh.rs` | reads a hand-written 1-tet `.msh` (in the test, format cited to the Gmsh manual, MSH 4.1 section); rejects an inverted tet | #9 |
| #11 | `rumi-mesh-gmsh` and `tools/oracle-gmsh`: write the `.geo`, spawn the pinned `gmsh`, read the mesh, store `mesh.msh` in a `rumi-jobs` run with the Gmsh version; clear error when `gmsh` is missing; CI installs Gmsh; protocol doc; quirk in `11-quirks.md`; `CLAUDE.md` setup line | `crates/rumi-mesh-gmsh/src/lib.rs`, `tools/oracle-gmsh/requirements.txt` (+ `ci.yml`, `agent_docs/oracles/gmsh.md`, `11-quirks.md`, `CLAUDE.md`) | meshing `bar.step` gives 6 tags, bbox 10×10×100 mm; CI green | #6, #8, #10 |
| #19 | `rumi-core` `HeatFlow` quantity (W), CR #18 | `crates/rumi-core/src/lib.rs` (+ `CONVENTIONS.md`) | `HeatFlow::new(x).value() == x` | #5 |
| #12 | `rumi-fem`: Tet4 volume and gradients; conduction stiffness on a `VolumeMesh` to sparse; Dirichlet by elimination; `faer` Cholesky solve; reaction flux at fixed nodes | `crates/rumi-fem/src/tet4.rs`, `crates/rumi-fem/src/assemble.rs` | patch test: a linear T is recovered, and the reaction flux matches k·A·ΔT/L, on a small hand-built cube mesh | #10, #19 |
| #21 | `rumi_core::Error::Failed { what, detail }` and `From<io::Error>`, CR #20 | `crates/rumi-core/src/lib.rs` | io error converts by `?` into `Failed` | #5 |
| #13 | `rumi-thermal` steady conduction: pick faces by `FacePlane`, fixed T, k by value → nodal T; `nodal.json`, `fields.json`, `reactions.json` in a run whose upstream is the mesh run; wire `run_steady_from_step`; unskip O1 | `crates/rumi-thermal/src/lib.rs`, `crates/rumi-thermal/tests/o1_bar_steady.rs` | O1 green; unit test on a hand-built mesh | #7, #11, #12, #21 |

### M2: temperatures drive displacements ✅ done 2026-09-26   GitHub: `P4 M2: Temperatures to displacements`
Demo: `cargo test -p rumi-structural --test o2_free_expansion`; the printed structural run's `fields.json` holds u per tagged face, and its manifest chains back through the thermal run to the mesh run. ADR-0006 verdict.   Proves: O2

| Issue | Work item | Files | Test | After |
|---|---|---|---|---|
| #24 | Move `Axis` and `FacePlane` (with `pub contains`) from `rumi-thermal` down to `rumi-mesh`; thermal re-exports them. CR #23 | `crates/rumi-mesh/src/lib.rs`, `crates/rumi-thermal/src/lib.rs` (+ both READMEs) | `FacePlane::contains` on and off the plane; O1 stays green | #13 |
| #14 | O2 acceptance test, skipped: `rumi-structural` with `run_static(thermal_run, t_ref: Temperature, e: Stress, nu: Ratio, alpha: Cte, rollers: &[(FacePlane, Axis)], runs_root) -> Result<RunId>` returning `Error::NotImplemented` (`FacePlane` moves down to `rumi-mesh` if both solvers need it; structural never depends on `rumi-thermal`) | `crates/rumi-structural/src/lib.rs`, `crates/rumi-structural/tests/o2_free_expansion.rs` | `o2_free_expansion.rs::bar_free_expansion`, `#[ignore = "#16: M2 acceptance"]` | #13, #24 |
| #15 | `rumi-fem` linear elasticity Tet4: B matrix, isotropic D, thermal-strain load, vector assembly, per-component Dirichlet | `crates/rumi-fem/src/elastic.rs` | patch tests on a small cube: uniform strain reproduced; uniaxial stress equals E·ε; uniform ΔT with rollers gives α·ΔT·x | #12 |
| #16 | `rumi-structural` static: open the thermal run, read its mesh through the upstream chain and its `nodal.json`, rollers by plane → u; `nodal.json` and `fields.json` in a run whose upstream is the thermal run; unskip O2; ADR-0006 verdict | `crates/rumi-structural/src/lib.rs`, `crates/rumi-structural/tests/o2_free_expansion.rs` (+ `agent_docs/adr/0006-fem-in-house-tet-first.md`) | O2 green | #14, #15 |

### M3: See the fields ✅ done 2026-09-26   GitHub: `P4 M3: See the fields`
Demo: run O1 and O2, `tools/render/render.py` on each printed run's `result.vtk` (O2 with `--warp`), then `gh pr edit 17 --attach` both PNGs: T along the bar, and the expanded bar coloured by T.   Proves: O4

| Issue | Work item | Files | Test | After |
|---|---|---|---|---|
| #22 | Legacy VTK writer in `rumi-mesh` (typed fields, ADR-0009); thermal and structural write `result.vtk` into their run; `tools/render` (pyvista, off-screen, pinned, not in CI) renders a PNG | `crates/rumi-mesh/src/vtk.rs`, `crates/rumi-thermal/src/lib.rs`, `crates/rumi-structural/src/lib.rs`, `tools/render/` (+ `crates/rumi-mesh/README.md`) | 1-tet mesh writes the expected VTK text; O1 and O2 gain a `result.vtk` exists assertion | #16 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
|---|---|---|
| Gmsh tet4 order ≠ VTK | wrong signs everywhere | the reader rejects non-positive tets via `orient3d`; fails in #10 or #11, not in a solver |
| `faer` 0.24 sparse API or MSRV differs from expectations | #12 stalls | verify on docs.rs first; fallback: Jacobi-preconditioned CG in `assemble.rs` (CR only if it outgrows the item) |
| Gmsh surface ids change between versions | `gmsh:<id>` tags drift | pinned 4.15.2; tests pick faces by plane, never by id |
| Gmsh wheel on Ubuntu CI | M1 red only in CI | #11 is not done until CI is green; add apt libraries as needed |

## Change log
2026-09-26: approved; issues #5–#16, milestones P4 M1 and P4 M2.
2026-09-26: CR #18 accepted (orchestrator): `HeatFlow` unit for #12's reaction; work item #19, #12 now After #19.
2026-09-26: CR #20 accepted (orchestrator): `rumi_core::Error::Failed` so #13 can return mesh, solve and io failures; work item #21, #13 now After #21.
2026-09-26: M3 added at the M1 review (human): passing tests are not enough evidence to review; results as VTK plus PNGs attached to the PR (never committed). Work item #22, O4, milestone P4 M3.
2026-09-26: CR #23 accepted (orchestrator): `FacePlane` and `Axis` move to `rumi-mesh` so structural can use them without depending on thermal; work item #24, #14 now After #24.
2026-09-26: CI does not gate (human): no runners and no paid Actions minutes, so the local `scripts/check.sh` is the gate for M3 and plan end (recorded in `CLAUDE.md`).
2026-09-26: done; M1–M3 demoed, PR #17 ready for review.
