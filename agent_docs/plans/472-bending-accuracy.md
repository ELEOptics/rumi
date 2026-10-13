# Plan [#472]: Bending accuracy

Status: done 2026-10-12
Branch: `plan/472-bending-accuracy` PR: [#496] Depends on: plan [#453] Roadmap: `agent_docs/roadmap.md`, row K

## Problem

R2 asks for solvers we can trust, and bending is where today's Tet4 cannot be trusted: a linear tet locks in
bending, so a thin barrel wall or a cantilever comes out too stiff ([#35]). ADR-0006 promised Tet10 and only Tet4
exists. E6-05's last two benchmarks, the cantilever and the constrained bar under ΔT, were deferred from plan
[#25] until Tet10 existed ([#36]). Row K also names the external cross-check against CalculiX (E6-06, [#37]), which
ADR-0016 chose as the FEM oracle: the user kept it in this plan ([#473], `whole`), as M3.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A Tet10 cantilever bends as beam theory says | given `fixtures/step/bar.step` (10 × 10 × 100 mm along z) meshed with Tet10 at 2.5 mm (`MeshSpec { size: 2.5 mm, order: Quadratic }`), a uniform temperature equal to t_ref (293.15 K, no thermal strain), the z = 0 face clamped (rollers x, y and z on the plane z = 0), E 69 GPa, ν 0, and a body force (−ρ\|g\|, 0, 0) with ρ\|g\| = 2700 × 9.81 N/m³; when `run_steady_meshed` then `run_static` run; then the mean u_x over every node of `nodal.json` on the plane z = 100 mm (within `COINCIDENT`, mid-edge nodes included) is −(wL⁴/(8EI) + wL²/(2κGA)) within `CANTILEVER_TIP_REL` (w = ρ\|g\|A, A = 100 mm², I = 10⁴/12 mm⁴, G = E/2, κ = 5/6). The test prints the Tet10 tip deflection, the closed form, and Tet4's at the same size | `closed-form` Timoshenko beam, a cantilever under a uniform load: bending wL⁴/(8EI) plus shear wL²/(2κGA) (Timoshenko and Gere, *Mechanics of Materials*); κ = 10(1 + ν)/(12 + 11ν) = 5/6 for a rectangle at ν = 0 (Cowper 1966, *J. Appl. Mech.* 33) | `crates/rumi-structural/tests/cantilever.rs::tet10_cantilever_under_self_weight` |
| O2 | A Tet10 bar held at both ends and heated carries the thermal stress | given `bar.step` meshed with Tet10 at 5 mm, both end planes at 313.15 K (a uniform temperature), t_ref 293.15 K, E 69 GPa, ν 0.33, α 2.3e-5 /K, rollers z on z = 0 and z = 100 mm, x on x = 0, y on y = 0; when the two runs chain; then every node in `nodal.json`, mid-edge nodes included, has u = ((1 + ν)αΔT·x, (1 + ν)αΔT·y, 0) within `DISPLACEMENT_MM`, and every tet in `stress.json` has σ = (0, 0, −EαΔT, 0, 0, 0) within `STRESS_REL`·EαΔT | `closed-form` uniaxially constrained thermal expansion: ε_zz = 0 with the lateral faces traction-free gives σ_zz = −EαΔT and ε_xx = ε_yy = (1 + ν)αΔT (Timoshenko and Goodier, *Theory of Elasticity*, thermal stress); a linear field, so Tet10 holds it to round-off | `crates/rumi-structural/tests/constrained_bar.rs::tet10_constrained_bar_under_uniform_heating` |
| O3 | Tet10 runs are complete and checked: the checkers cover the mid-edge nodes and nodal stress reaches every node | (a) given a two-tet Tet10 `VolumeMesh` whose `tet_mids` names a node out of range; when `rumi-validate` runs; then the `Index` check fails naming that tet, and the check list `ran()` is unchanged. (b) given O2's setup with `nodal_stress: true`; when the runs chain; then `stress_nodal.json` lists every node of the region, mid-edge nodes included, each with σ = (0, 0, −EαΔT, 0, 0, 0) within `STRESS_REL`·EαΔT | (a) `spec` ADR-0024 (mid-edge indices are mesh indices) and ADR-0021 (the check list, pinned in tests, does not grow); (b) `closed-form` O2's uniform stress | `crates/rumi-validate/tests/broken_meshes.rs::tet10_mid_out_of_range_fails_index`, `crates/rumi-structural/tests/constrained_bar.rs::tet10_nodal_stress_covers_every_node` |
| O4 | CalculiX agrees with rumi on the bar | given `bar.step`; (thermal) meshed Tet4 at 5 mm, z = 0 at 293.15 K, z = 100 mm at 313.15 K, the four lateral faces (the `gmsh:` tags whose nodes lie on x = 0, x = 10, y = 0 or y = 10 mm) under convection (h 10 W/(m²·K), 293.15 K ambient), k 167 W/(m·K); (structural) meshed Tet10 at 5 mm, a rumi thermal run on that mesh with the two end temperatures only (a linear T, so every mid-edge mean lies on it), O1's clamp and gravity, E 69 GPa, ν 0.33, α 2.3e-5 /K, and CalculiX given that run's nodal T as `*TEMPERATURE`; when rumi runs and `rumi-ccx` writes the same mesh, loads and supports as `.inp` and runs the pinned CalculiX on it; then max \|T_rumi − T_ccx\| over the Tet4 nodes ≤ `XCHECK_T`, and ‖u_rumi − u_ccx‖₂ / ‖u_ccx‖₂ over the Tet10 nodes ≤ `XCHECK_U_REL` (both in `rumi-core::tolerance`, row K's exit criterion) | `reference` CalculiX 2.23 (ADR-0016), pinned, run as a subprocess exchanging files (`agent_docs/oracles/calculix.md`); C3D4 and C3D10 are the same elements on the same mesh, and every integrand here (Tet4 conduction and convection, straight-sided Tet10 stiffness, constant body force, a linear thermal load) is exact under both codes' rules, so they differ by round-off and print precision only | `crates/rumi-ccx/tests/cross_check.rs::bar_agrees_with_calculix` |
| O5 | CalculiX agrees with rumi on the lens assembly | given `triplet.step` meshed Tet4 at 2 mm (Tet4: every integrand exact, as O4) with the inputs of `triplet_run.rs::triplet_run_exports_fields_on_optical_faces` (6061-T6 barrel, N-BK7 lenses, 293.15 K on z = Z_BOTTOM and 313.15 K on z = Z_TOP, the two point mounts and the Z roller); when rumi and CalculiX run on that mesh; then O4's two measures hold under the same tolerances | `reference` CalculiX 2.23, as O4 | `crates/rumi-ccx/tests/cross_check.rs::triplet_agrees_with_calculix` |

## Non-goals

- A `[profile.test]` opt-level (`Cargo.toml`, Core): O5 runs the triplet at 2 mm, the size of the existing uniform-heating test, not the 1 mm of the export test, so the gate gains one coarse solve per solver; C6 times it, and over 30 s in debug is a CR that weighs the opt-level then.
- CalculiX's result file (`.frd`) and its stresses: O4 and O5 compare T and u, row K's two measures; C6 reads `*NODE PRINT` blocks from `.dat`, whose print precision sets the tolerances (Constraints).
- `.github/workflows/ci.yml` (Core) gains no micromamba step: CI is off (`workflow_dispatch`, `CLAUDE.md`), so a fail-never-skip CalculiX test reddens no run; the plan that turns CI back on installs both oracles there.
- A convective (non-linear) T on a Tet10 mesh cross-checked: rumi integrates the thermal load to degree 3 (A6) and CalculiX's C3D10 to its own rule, so the two differ by quadrature, not round-off; O4 keeps convection on Tet4.
- Tet10 conduction cross-checked: rumi solves Tet4 on a Tet10 mesh's corners (ADR-0024), so O4's thermal half runs on a Tet4 mesh, where both solvers use the same element.
- Tet10 conduction (a quadratic temperature): a Tet10 mesh's thermal run solves Tet4 on the corner nodes and gives each mid-edge node its edge's mean (ADR-0024). R2's thermal outcome is Tet4's rate, met by plan [#25]; next plan that needs a quadratic T.
- A Tet10 MMS order test: no row asks for it. O1, O2 and A6's exact quadratic column cover the element.
- Mid-edge nodes in `export.json` and quadratic cells in `result.vtk`: `export.json` keeps listing a face's corner nodes (true values, ADR-0018 unchanged) until phos-core needs more (ADR-0018, Revisit).
- Stress at Gauss points or recovered (SPR) stress: one centroid stress per Tet10 keeps `stress.json`'s shape (ADR-0024).
- Traction and point loads (an end-loaded cantilever): gravity gives O1's closed form with the loads `run_static` has.
- Tet10 on the triplet: O5 cross-checks it on Tet4, which is what the lens-assembly run (plan [#453]) uses.
- [#94], [#302], [#466]: Existing issues.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#35] | absorb | M1: Tet10 elements (A3, A4, A6–A9) |
| [#36] | absorb | M1, reused as the work item that writes O1 and O2 skipped (A2) |
| [#37] | absorb | M3 (C1–C8): the user kept the cross-check in this plan ([#473], `whole`) |
| [#226] | related | A9 takes face nodes from one helper, `VolumeMesh::face_nodes`, so the duplicated code goes but `resolve` still builds a mount's set a second time (O(boundary), negligible next to the solve, as [#226] says). The next item that changes `resolve`'s signature |
| [#223] | absorb | M2, B4: the label is built from the mount index on a conflict only |
| [#225] | absorb | M2, B4: a non-finite point mount fails naming itself |
| [#242] | absorb | M2, B4: `material_per_tet` inlined |
| [#235] | absorb | M2, reused as the work item (B3): `nodal_stress` weights by \|volume\| and covers a Tet10's ten nodes |
| [#270] | absorb | M2, B2: unused `Check` derives dropped |
| [#311] | absorb | M2, B2: `Dihedral::degrees()` dropped with its README line |
| [#241] | absorb | M2, B5: the README's `lookup` bullet says "exact, case-sensitive" (the smaller fix; [#201]'s exact match kept) |
| [#236] | absorb | M2, B5: one appended `11-quirks.md` entry |
| [#94] | related | `VolumeMesh` regions as indices: no consumer outside rumi reads `VolumeMesh` (phos-core and phos name no rumi crate, checked 2026-10-12; they read `export.json`, ADR-0018), so ADR-0024 re-weighs it and keeps `String` regions. Re-weigh when a consumer reads `VolumeMesh` ("Agents", E8-02) |
| [#302] | related | the quadratic coincident-node check: the Tet10 meshes here are the bar and the sphere (the bar at 1 mm, 10,252 nodes, takes 60 ms, [#302]). The next plan listing `crates/rumi-validate` with a measurement that it is the slowest test |
| [#466] | related | its fix deletes `schema_keys` and `extra_keys` assertion lines in `triplet_run.rs`, which `check-immutable.sh` fails without the user's `tests-changed-approved` label (ADR-0011); the new benchmarks check no export keys, so nothing here joins `assert_keys` |

## Constraints and assumptions

- `fixtures/step/bar.step` is 10 × 10 × 100 mm at the origin (`fixtures/README.md`); its faces are unnamed, so the
  tests select faces by plane (rollers), as plan [#25]'s O4 does.
- Gmsh 4.15.2 writes second-order tets as MSH type 11, boundary triangles as type 9 and lines as type 8 when
  `Mesh.ElementOrder` is 2 (Gmsh reference manual, "MSH file format" and "Node ordering"). Its 10-node tet may
  order the last edge nodes differently from VTK_QUADRATIC_TETRA (`CONVENTIONS.md`, Meshes: VTK order); A3
  takes both orders from the two manuals, never from memory, and A4's property test (every mid-edge node of the
  bar at its edge's midpoint) catches a swap. Mid-edge nodes on a curved face lie on the CAD surface (E4-10).
- `VolumeMesh` is built by struct literal in 20 files (39 literals, 32 without `..Default::default()`, counted
  2026-10-12). New fields break every one; A3 ends each with `..Default::default()`. That adds lines only: no
  assertion, tolerance or expected value changes (ADR-0011), and `check-immutable.sh` does not read struct
  literals ([#448]).
- `rumi-validate`'s check list is pinned in tests (ADR-0021): a new `Check` would edit those assertions under the
  user's label. B2 extends the existing `Index` check instead.
- The existing `mesh_step`, `run_steady_from_step` and `run_steady_with_convection` keep their signatures: immutable
  tests call them. `run_steady_with_convection` has seven parameters, so an eighth trips clippy's
  `too_many_arguments` under `-D warnings`; the order travels in a `MeshSpec` that replaces `mesh_size` in a new entry.
- `mesh.py` is a hashed run input (`crates/rumi-mesh-gmsh/src/lib.rs:164-168`, `gmsh.md`), so A4's edit re-ids every
  mesh run, Tet4 included; no test pins a run id (critic, 2026-10-12). `params.json` gains `order` only when it is
  2, so a Linear mesh's parameters read as before.
- `rumi-structural` needs no new entry: it reads the mesh through the thermal run's upstream, and a Tet10 mesh
  arrives with its `tet_mids`.
- Test tolerances live in each crate's `tests/tolerances.rs` with a justification (`agent_docs/testing/README.md`).
  O2 and O3 reuse `rumi-structural`'s `DISPLACEMENT_MM` and `STRESS_REL` (Tet10 holds a linear field exactly, as
  Tet4 does); O1 adds `CANTILEVER_TIP_REL`.
- Assumption (O1): `CANTILEVER_TIP_REL` = 2e-2, set in A2 before any Tet10 result exists. Timoshenko's beam omits
  the clamp's restraint of shear warping, an end effect of the order of the shear term itself (0.8% of the tip
  deflection at L/h = 10, ν = 0: (E/G)(h/L)²/(3κ)), and Tet10 at 2.5 mm (four elements through the depth) adds
  a discretisation error expected well under 1%. 2e-2 is 2.5 times the shear term. Tet4 at the same size locks
  by tens of percent, which the O1 test prints. If O1 misses, A10 stops with a CR (refine, or the tolerance by ADR).
- O1's tip deflection is about 5.8e-4 mm; the relative tolerance makes its size irrelevant.
- Debug run cost is unmeasured for Tet10 (about seven times Tet4's nodes at the same size, and a denser K). A10
  times O1 and O2; over 30 s each is a CR to a coarser O2 mesh.
- CalculiX has no Homebrew formula, and its source is GPL, never fetched or built here (ADR-0002, `CLAUDE.md`
  Clean room: its manual and binary only). conda-forge ships a prebuilt `calculix` 2.23 for osx-arm64 (checked
  2026-10-12, `api.anaconda.org/package/conda-forge/calculix`), which needs a conda-family installer. The user
  chose `micromamba` ([#474], `conda`): `brew install micromamba` once per Mac (BSD-3, a single binary), then once
  per clone `micromamba create -p tools/oracle-calculix/.conda -c conda-forge calculix=2.23`; `.conda/` is
  git-ignored (not `.env`, which reads as a dotenv file and matches `merge.sh`'s `*.env*` trigger). Neither is installed on the director's Mac (checked 2026-10-12): C1 runs the setup there. Like
  Gmsh, a test that needs CalculiX fails, never skips, without it.
- Headless shells lack `tools/oracle-gmsh/.venv/bin` on `PATH`, which turned `scripts/push.sh` red four times
  (`~/code/papercuts.md`, 2026-10-11 and 12). `rumi-ccx` therefore runs `tools/oracle-calculix/.conda/bin/ccx`
  (from the workspace root, through `CARGO_MANIFEST_DIR`) when it exists, and `ccx` on `PATH` otherwise, so the
  cross-check needs no `PATH` export.
- O4 and O5 compare two solvers on one mesh: rumi writes its `VolumeMesh` as the `.inp` ([#37]: "on the same mesh"),
  so they differ only in solver round-off, `.dat`'s print precision, and any input the writer gets wrong.
  `.dat` prints each value to a fixed number of significant digits (about seven: at 300 K a resolution near
  1e-4 K), so round-off-level tolerances cannot hold. C1 reads `*NODE PRINT`'s format in the CalculiX 2.23 manual
  and sets `XCHECK_T` and `XCHECK_U_REL` before either runs, each justified as a decade or more above the printed
  resolution and far below a wrong element, load or support (expected near 1e-3 K and 1e-5; a miss is C8's CR,
  never a loosened literal). The step cards name `SOLVER=SPOOLES` (manual) so the build's default solver cannot
  change the comparison. They are the first
  temperature and relative tolerances in `rumi-core::tolerance`, whose kinds today are distance only, so C1 adds
  `TempTol` and `RelTol` (Core).
- CalculiX node orders (C3D10, the face numbering `*FILM` uses), `*EXPANSION`'s reference and `*INITIAL CONDITIONS`, the heat-transfer element names and `*NODE PRINT`'s set come from the CalculiX 2.23 manual, never
  from memory; C4 and C5's tests check them against the manual.
- `.inp` has no units; rumi holds mm, K, Pa, N/m³, W/(m·K) and W/(m²·K) (`CONVENTIONS.md`). The writer converts
  to SI (coordinates mm → m, displacements read back m → mm). CalculiX's gravity is `*DENSITY` times the `GRAV`
  vector and rumi holds the product ρ|g| (`StaticInput`), so the writer gives `*DENSITY` 1 and the body force as
  the vector. CalculiX numbers nodes and elements from 1, rumi from 0.
- The selections stay in rumi: fixed-temperature nodes are chosen by plane inside `rumi-thermal`'s private
  `steady_run_with` (`crates/rumi-thermal/src/lib.rs:103-128`) and mount constraints by the `pub(crate)`
  `mount::resolve` (`crates/rumi-structural/src/mount.rs:22`). C3 exposes both, so `rumi-ccx` writes the very
  nodes and components rumi constrained and the cross-check compares solvers, not two copies of a selection.
- `bar.step` has no face map, so its lateral faces are `gmsh:<n>` tags with unstable ids (`gmsh.md`); O4 meshes
  first and picks the tags whose nodes all lie on a lateral plane (`FacePlane::contains`).
- The 2 mm triplet (`triplet_uniform_heating_expands_freely`) runs in 3.5 s in debug (MacMini2, 2026-10-12, the
  mesh run reused), so O5 adds about one such solve per solver: well under C8's 30 s.

## Decisions

- **Row K whole (user, [#473])**: the plan covers both clauses of K's exit criterion; M3 is the CalculiX
  cross-check (E6-06, [#37]). The roadmap row is unchanged.
- **CalculiX install route (user, [#474], `conda`)**: conda-forge's prebuilt `calculix` 2.23 through
  `micromamba` into `tools/oracle-calculix/.conda` (Constraints).
- **`[profile.test]` not changed** (row K asks the plan to weigh it): O5 runs at 2 mm, not 1 mm, whose rumi
  solve takes 3.5 s in debug (Constraints); C8 times O5 whole, and over 30 s is a CR.
- **ADR-0024 (A1, written `proposed`, verdict at the M1 demo)**: quadratic tets in `VolumeMesh` as two fields,
  `tet_mids: Vec<[usize; 6]>` parallel to `tets` and `boundary_mids: BTreeMap<String, Vec<[usize; 3]>>` parallel
  to `boundary`, each in VTK edge order and empty for a Tet4 mesh; `tets` and `boundary` keep the corners, so
  every Tet4 consumer (the checkers, conduction, export, VTK) runs unchanged on them. Conduction on a Tet10 mesh
  solves Tet4 on the corners and gives each mid-edge node its edge's mean. Tet10 stress is reported once per tet,
  at its centroid. Re-weighs [#94]: keeps `String` regions (no outside consumer). M1 exercises every clause.
- Relies on: ADR-0006 (in-house Tet4/Tet10), ADR-0016 (faer; CalculiX the FEM oracle for E6-06, Elmer its fallback),
  ADR-0002 and ADR-0004 (CalculiX GPL: manual and binary only, a subprocess exchanging files),
  ADR-0010 (the cross-check runs through `rumi-jobs`),
  ADR-0019 (mounts eliminate global components at nodes; mid-edge nodes are nodes, so nothing changes),
  ADR-0018 (`export.json` unchanged), ADR-0011 (no assertion changes), ADR-0021 (no new check).
- **Core changes** (approved with the plan): `agent_docs/adr/0024-quadratic-tets.md` (new);
  `agent_docs/oracles/gmsh.md` (protocol v5: `params.json` gains `order`, A4);
  `agent_docs/oracles/calculix.md` and `tools/oracle-calculix/` (new, C1); `rumi-core::tolerance` gains
  `TempTol`, `RelTol`, `XCHECK_T` and `XCHECK_U_REL` (C1); `CLAUDE.md` Commands gains the CalculiX setup line
  beside Gmsh's (C1); `Cargo.toml` `members` gains `crates/rumi-ccx` (C2). New public functions `rumi_thermal::fixed_nodes` and `rumi_structural::constraints` (C3) are additions no outside repo consumes. Not Core: `VolumeMesh` is a public
  API no outside repo consumes today (phos-core and phos name no rumi crate), so its change needs no follow-up
  there. `agent_docs/knowledge/11-quirks.md` is appended (A3, B5).

## Milestones

### M1: Tet10 bends ✅ done 2026-10-12 GitHub: `P472 M1: Tet10 bends`

Demo: `cargo test -p rumi-structural --test cantilever --test constrained_bar -- --nocapture` prints the Tet10
tip deflection beside Timoshenko's and Tet4's at the same size, and O2's largest displacement and stress errors;
open the printed `result.vtk` paths. Proves: O1, O2.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#475] | ADR-0024 `proposed`: quadratic tets as `tet_mids` and `boundary_mids` beside the corner arrays; conduction on the corners with mid-edge means; centroid stress; [#94] re-weighed | parallel corner-preserving fields because every Tet4 consumer keeps working on `tets` and `boundary` unchanged and the v2 mesher's promotion (E4-10) fills the same fields; considered an `Elements` enum (`Tet4(Vec<[usize; 4]>) \| Tet10(Vec<[usize; 10]>)`), which makes the checkers, conduction, export and VTK match on it, and a separate `Tet10Mesh` wrapper type, which doubles every solver entry point | `agent_docs/adr/0024-quadratic-tets.md`, `dev_docs/adr/0024-quadratic-tets.md` (symlink), `zensical.toml` (nav) | none: an ADR (the site build, `zensical build --strict`, checks the link) |  |
| [#36] reuse | O1 and O2 acceptance tests, skipped citing A10; `rumi_mesh_gmsh::{MeshSpec, ElementOrder}` and `mesh_step_spec(step, &MeshSpec, runs_root)` (`Linear` is `mesh_step`; `Quadratic` returns a new `rumi_mesh_gmsh::Error::NotImplemented` until A4, which `run_steady_meshed` maps to `rumi_core::Error::NotImplemented`); `rumi_thermal::run_steady_meshed(step, &MeshSpec, fixed, convection, k, q, runs_root)`, which `run_steady_from_step` and `run_steady_with_convection` call with `Linear`; `CANTILEVER_TIP_REL` with its justification | forced (`workflow.md`, TDD: the first item writes them skipped, and an API a skipped test calls exists first, plan [#186]'s precedent); `MeshSpec` because the existing signatures are called by immutable tests and an eighth argument trips clippy's `too_many_arguments`; considered an `order` argument on the existing entries (edits every caller) | `crates/rumi-structural/tests/{cantilever.rs, constrained_bar.rs, tolerances.rs}`, `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/README.md`, `crates/rumi-thermal/src/lib.rs`, `crates/rumi-thermal/README.md` | O1, O2 (skipped); `rumi-mesh-gmsh` `tests::mesh_step_spec_linear_is_mesh_step` | [#475] |
| [#476] | `VolumeMesh` gains `tet_mids` and `boundary_mids` (ADR-0024); `read_msh` reads types 11 and 9 into them in VTK order (Gmsh's order per its manual), leaves an interior surface's type 9 out as it does type 2, skips type 8, checks each Tet10's corners `Positive`, and rewords `UnsupportedElement`'s "mesh with first-order tets"; `VolumeMesh::face_nodes(tag, with_mids)`, each boundary tag's distinct nodes; every `VolumeMesh` literal ends with `..Default::default()`; the node-order mapping appended to `11-quirks.md` | forced (ADR-0024; Rust: a struct literal names every field, so the 32 literals without `..Default::default()` change in the item that adds the fields, or the gate is red between commits) | `crates/rumi-mesh/src/{lib.rs, msh.rs}`, `crates/rumi-mesh/README.md`, `agent_docs/knowledge/11-quirks.md`, and the literal sweep: every file `grep -rln "VolumeMesh {" crates` lists | `rumi-mesh` `msh::tests::reads_one_tet10_msh41` (oracle: spec Gmsh manual, "Node ordering", and VTK's VTK_QUADRATIC_TETRA), `tests::face_nodes_with_and_without_mids` | [#475] |
| [#477] | `mesh_step_spec` with `Quadratic`: `mesh.py` sets `Mesh.ElementOrder` 2 when `params.json` has `"order": 2` (absent for `Linear`); protocol v5 in `gmsh.md`, which says the driver change re-ids every mesh run; `mesh.py`'s docstring and the protocol comment in `lib.rs`'s tests say v5 | forced (ADR-0005: Gmsh is the v1 mesher, run as a subprocess; it places second-order nodes on the CAD geometry, which is E4-10 on the Gmsh path); considered promoting a Tet4 mesh in Rust (mid-edge nodes at the chord midpoints: off a curved surface, so not E4-10) | `crates/rumi-mesh-gmsh/src/{lib.rs, mesh.py}`, `agent_docs/oracles/gmsh.md` (Core), `crates/rumi-mesh-gmsh/README.md`, `crates/rumi-mesh-gmsh/tests/quadratic.rs` | `quadratic.rs::bar_mids_at_edge_midpoints` (oracle: property, a straight edge's mid node is its midpoint within `COINCIDENT`), `quadratic.rs::sphere_boundary_mids_on_sphere` (oracle: closed-form, \|x\| = R from `fixtures/step/sphere.py`) | [#36], [#476] |
| [#478] | `rumi-fem` `tet10`: the ten quadratic shape functions, their gradients through the isoparametric Jacobian, and a degree-2 and a degree-3 (or higher) rule from Keast 1986 (point counts and weights from the paper's table, never from memory; degree 3 because B times the interpolated quadratic ΔT is cubic in the thermal load); `solve_elastic` on a Tet10 mesh: stiffness ∫BᵀDB, thermal strain and consistent body force by quadrature; a non-positive Jacobian at a quadrature point is `Error::Singular` naming the tet; a `#[cfg(test)]` Tet4→Tet10 promotion beside `one_tet` (mid-edge nodes at chord midpoints) that A8 reuses | one item because crate-private kernels with no caller fail `clippy -D warnings` (`dead_code`) in a commit of their own (critic finding 1); hand-written because ADR-0016 keeps element formulas in-house, considered porting fenris's `Tet10` (MIT/Apache-2.0: a notice, ADR-0013, and a type layer for ten functions a textbook gives, Zienkiewicz, Taylor and Zhu, ch. 6); an isoparametric Jacobian because the sphere's mid-edge nodes sit on the curved surface (E4-10), considered barycentric N with `tet4`'s constant gradients (exact only for straight-sided tets); dispatch on `tet_mids` being non-empty because one entry serves both orders and `rumi-structural` calls it unchanged, considered `solve_elastic_tet10` (a second entry every caller must choose between) | `crates/rumi-fem/src/{tet10.rs, elastic.rs, lib.rs}`, `crates/rumi-fem/README.md` | `tet10::tests::partition_of_unity_and_nodal_delta` (oracle: property), `tet10::tests::rules_integrate_monomials_exactly` (oracle: closed-form ∫ xᵃyᵇzᶜ over the unit tet = a!b!c!/(a+b+c+3)!), `elastic::tests::tet10_gravity_column_is_exact` (oracle: closed-form, ν = 0 column u_z = −ρ\|g\|(Lz − z²/2)/E, quadratic, so Tet10 holds it to round-off on a Kuhn box with mid-edge nodes), `elastic::tests::tet10_inverted_jacobian_is_singular` | [#476] |
| [#479] | `element_stress` on a Tet10 mesh: one stress per tet, at its centroid (ADR-0024) | centroid because `stress.json` stays one entry per tet in tet id order and `nodal_stress` averages per tet; considered the four Gauss-point stresses (a new `stress.json` shape, an ADR-0011 change to every reader) | `crates/rumi-fem/src/elastic.rs`, `crates/rumi-fem/README.md` | `elastic::tests::tet10_column_stress_at_centroid` (oracle: closed-form σ_zz = −ρ\|g\|(L − z_c), linear, exact at the centroid) | [#478] |
| [#480] | `solve_conduction_with` on a Tet10 mesh solves Tet4 on the corner nodes and gives each mid-edge node its edge's mean; reactions stay on corners | corner solve because R2's thermal accuracy is Tet4's and a quadratic conduction element needs Tri6 convection integrals no outcome asks for (ADR-0024); considered Tet10 conduction (Non-goals) | `crates/rumi-fem/src/assemble.rs`, `crates/rumi-fem/README.md` | `assemble::tests::tet10_mesh_linear_t_at_every_node` (oracle: closed-form linear T between two fixed faces, exact at corners and at mid-edge means) | [#476] |
| [#481] | `run_static_with` on a Tet10 mesh: rollers and face mounts take each tag's nodes from `face_nodes(tag, true)`, so they hold mid-edge nodes; the README says a `Point` mount may now name a mid-edge node | `face_nodes` (A3) because four places build a tag's node set from `boundary` (`rumi-thermal/src/lib.rs:105`, `rumi-structural/src/lib.rs:144`, `mount.rs:66`, `export.rs:92`) and `resolve`'s signature then stays, so its twelve unit tests are not edited; considered passing `run_static_with`'s sets into `resolve` ([#226]'s fix: a signature change editing every `mount::tests` call, critic finding 14) | `crates/rumi-structural/src/{lib.rs, mount.rs}`, `crates/rumi-structural/README.md` | `mount::tests::face_mount_on_tet10_fixes_mid_nodes` (oracle: spec ADR-0019, every node of the tag) | [#476] |
| [#498] | `run_steady_meshed`'s doc and `rumi-thermal`'s README say what a `Quadratic` run does instead of "`Error::NotImplemented` until A4" (CR [#497]) | forced (stale doc, CR [#497]) | `crates/rumi-thermal/src/lib.rs` (doc comment), `crates/rumi-thermal/README.md` | none: a doc | [#480] |
| [#482] | Unskip O1 and O2; time each in debug | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-structural/tests/{cantilever.rs, constrained_bar.rs}` | O1, O2 | [#477], [#479], [#480], [#481] |
| [#503] | `element10` interpolates the body force linearly from the corners, so N·b is cubic and exact under the degree-3 rule; the rule doc, README and `Loads::body_force` say so (CR [#499]) | corner-linear b because it is exact under the degree-3 rule and matches `Loads::body_force`'s contract; considered a degree-4 rule for a quadratic b no caller supplies | `crates/rumi-fem/src/{elastic.rs, tet10.rs}`, `crates/rumi-fem/README.md` | `elastic::tests::tet10_linear_body_force_load_is_exact` (oracle: closed-form monomial integrals) | [#478] |
| [#504] | `rumi-structural` and `rumi-mesh-gmsh` docs say Tet4 or Tet10; `stress.json` on Tet10 is one stress per tet at its centroid (CR [#500]) | forced (stale docs, CR [#500]) | `crates/rumi-structural/{README.md, src/lib.rs}`, `crates/rumi-mesh-gmsh/{README.md, src/lib.rs}` (docs) | none: docs | [#482] |
| [#505] | `rumi_mesh_gmsh::Error::NotImplemented` dropped; `run_steady_meshed` maps every Gmsh error to `Failed` (CR [#501]) | delete because nothing produces it since [#477] and the enum is `#[non_exhaustive]` with no outside matcher; considered keeping it for a future order | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-thermal/src/lib.rs` | none: a removal; O1, O2 keep passing | [#504] |
| [#502] | `solve_conduction_with` checks `tet_mids`' length; `read_msh` rejects mixed element orders (review M1 round 1, backlog) | the same check as `solve_elastic` because the three entries read one mesh; reject because ADR-0024's parallel arrays assume one order; considered padding | `crates/rumi-fem/src/assemble.rs`, `crates/rumi-mesh/src/msh.rs` | `assemble::tests::tet10_mids_length_mismatch_is_an_error`, `msh::tests::mixed_order_msh_is_an_error` | [#480] |
| [#507] | `tet10_linear_body_force_load_is_exact` compares against `QUADRATURE_REL`, not an inline `1e-12` (CR [#506]) | forced (CLAUDE.md, Tolerances) | `crates/rumi-fem/src/elastic.rs` (that test) | the same test, green | [#503] |
| [#508] | `read_msh` rejects a Tet10 mesh with a Tri3 boundary tag, and Tet4 with Tri6; its doc and README list the error (review M1 round 2, backlog) | completes [#502] because ADR-0024's `boundary_mids` is parallel to `boundary` per tag; considered promoting Tri3 tags from the Tet10s | `crates/rumi-mesh/src/msh.rs`, `crates/rumi-mesh/README.md` | `msh::tests::tet10_with_tri3_boundary_is_an_error` | [#502] |
| [#509] | `rumi-mesh-gmsh`'s package description says Tet4 or Tet10 (review M1 round 2, backlog) | forced (stale metadata) | `crates/rumi-mesh-gmsh/Cargo.toml` (description) | none: metadata | [#504] |
| [#510] | `run_steady_meshed_maps_gmsh_errors_to_failed` removed before merge (review M1 round 2, backlog) | remove because it cannot fail with one unconditional `map_err` and becomes immutable once merged; considered keeping it | `crates/rumi-thermal/src/lib.rs` (that test) | none: a test removal | [#505] |
| [#512] | `rumi-structural`'s README Test section names `cantilever.rs` (O1) and `constrained_bar.rs` (O2), their Gmsh need and O1's debug time (review M1 round 3, backlog) | forced (incomplete doc) | `crates/rumi-structural/README.md` | none: a doc | [#482] |
| [#513] | `VolumeMesh::tets` and `boundary` docs say they hold a Tet10's or Tri6's corners (review M1 round 3, backlog) | forced (misleading doc) | `crates/rumi-mesh/src/lib.rs` (doc comments) | none: doc comments | [#476] |

### M2: Tet10 runs complete and checked ✅ done 2026-10-12 GitHub: `P472 M2: Tet10 runs complete and checked`

Demo: `cargo test -p rumi-validate --test broken_meshes tet10 && cargo test -p rumi-structural --test constrained_bar -- --nocapture`:
the out-of-range mid-edge index named by `Index`, and `stress_nodal.json`'s node count beside `nodal.json`'s. Proves: O3.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#483] | O3 acceptance tests, skipped citing B6 | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-validate/tests/broken_meshes.rs`, `crates/rumi-structural/tests/constrained_bar.rs` | O3 (skipped) | [#482] |
| [#484] | The `Index` check covers `tet_mids` and `boundary_mids` (out-of-range nodes; each array parallel to its corner array); drops `Check`'s unused derives ([#270]) and `Dihedral::degrees()` with its README line ([#311]): absorbs of row K, riding the file | extend `Index` because a new `Check` edits the check lists ADR-0021 pins in tests (the user's label); considered a `MidEdge` check (also the place for a mid-node-on-edge geometry check, which no outcome needs) | `crates/rumi-validate/src/{mesh.rs, lib.rs}`, `crates/rumi-validate/README.md` | `mesh::tests::index_covers_boundary_mids` | [#483] |
| [#235] reuse | `nodal_stress` weights by \|volume\| ([#235]) and spreads a Tet10's centroid stress over its ten nodes | ten nodes because a mid-edge node is a node of its region and `stress_nodal.json` otherwise drops it; considered corners only (a Tet10 run's nodal stress silently missing most of its nodes) | `crates/rumi-fem/src/stress.rs`, `crates/rumi-fem/README.md` | `stress::tests::inverted_tet_equals_its_twin` (oracle: property, orientation does not change a mean), `stress::tests::tet10_mid_nodes_get_stress` | [#483] |
| [#485] | `mount.rs`: a `Point` with a non-finite coordinate fails naming the mount ([#225]); the conflict label is built from the mount index only in the conflict arm ([#223]); `material_per_tet` inlined ([#242]), which edits the call line of `material_missing_names_every_region`, not its assertions: absorbs of row K, riding the files A9 changed | the reviewers' named fixes, in the files A9 changed; considered leaving them (deferred five times, waiting for the plan that lists `mount.rs`) | `crates/rumi-structural/src/{mount.rs, lib.rs}` | `mount::tests::point_with_non_finite_coordinate_is_a_mount_error` (oracle: spec ADR-0019) | [#483] |
| [#486] | `rumi-materials` README: `lookup` is "exact, case-sensitive" ([#241]); `11-quirks.md` gains the MIL-HDBK-5J vector-path entry ([#236]): absorbs of row K, no outcome | the smaller fix of each issue, keeping [#201]'s approved exact match; considered `eq_ignore_ascii_case` (reverses [#201]'s approval, the user's) | `crates/rumi-materials/README.md`, `agent_docs/knowledge/11-quirks.md` | none: docs only | [#483] |
| [#487] | Unskip O3 | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-validate/tests/broken_meshes.rs`, `crates/rumi-structural/tests/constrained_bar.rs` | O3 | [#484], [#235], [#485], [#486] |
| [#521] | `broken_meshes.rs`'s `tet10_mid_out_of_range_fails_index` fixture carries `boundary_mids` for every skin tag (CR [#520]) | in-range mids per tag because the planted fault must stay the only violation once [#516] holds; considered an empty `boundary` (changes what the test exercises) | `crates/rumi-validate/tests/broken_meshes.rs` (that fixture) | the same test, green before and after [#516] | none |
| [#516] | The `Index` check fails a Tet10 `boundary` tag with no `boundary_mids` entry (review M2 round 1, backlog) | the reviewer's named fix because it reuses the parallel-length violation; considered a new `Check` (edits the check lists ADR-0021 pins) | `crates/rumi-validate/src/mesh.rs` | `mesh::tests::index_fails_boundary_tag_without_mids`; `index_covers_boundary_mids`'s fixture gains `"gmsh:1"` mids (CR [#520]) | [#521] |
| [#522] | The `Index` check passes an empty Tet10 `boundary` tag with no `boundary_mids` entry (review M2 round 2, backlog) | the reviewer's named fix (`!tris.is_empty()`) because an empty tag has nothing for mids to be parallel to; considered rejecting empty tags (a rule no outcome needs) | `crates/rumi-validate/src/mesh.rs` | `mesh::tests::index_passes_empty_boundary_tag_without_mids` | [#516] |
| [#523] | The `Index` check fails a non-empty `boundary_mids` on a mesh with empty `tet_mids` (review M2 round 3, backlog) | the reviewer's named fix (one violation on the first `boundary_mids` tag) because ADR-0024 says both mid arrays are empty for Tet4 and the other parallel-array rules live in `Index`; considered a violation per tag (one fault reported once per tag) | `crates/rumi-validate/src/mesh.rs` | `mesh::tests::index_fails_boundary_mids_without_tet_mids` | [#522] |
| [#526] | The `run_static_with` rustdoc names the non-finite point mount error (CR [#524], review M2 round 4, blocking) | the reviewer's named fix (the README's wording, after the no-node point mount) because it matches `crates/rumi-structural/README.md`'s list; considered a doc test (no other rustdoc error list has one) | `crates/rumi-structural/src/lib.rs` (rustdoc only) | none: docs (rustdoc `-D warnings` in `scripts/check.sh`) | [#523] |
| [#517] | `Index` sites stay in `tets` when `tet_mids` outnumber them (review M2 round 1, backlog) | `take(tets)` because the parallel-length violation already reports the surplus; considered clamping the site (blames a tet with no fault) | `crates/rumi-validate/src/mesh.rs` | `mesh::tests::index_site_stays_in_tets_for_surplus_mids` | [#516] |
| [#518] | `nodal_stress` returns `SourceLength` for `tet_mids` not parallel to `tets` (review M2 round 1, backlog) | `solve_elastic`'s guard because its public siblings reject it this way; considered relying on the solve rejecting it first (`nodal_stress` is public) | `crates/rumi-fem/src/stress.rs` | `stress::tests::short_tet_mids_is_source_length` | none |
| [#519] | READMEs: `rumi-structural` names the non-finite point mount error; `rumi-fem`'s Test section names the new `nodal_stress` tests (review M2 round 1, backlog) | forced (stale docs) | `crates/rumi-structural/README.md`, `crates/rumi-fem/README.md` | none: docs | [#518] |
| [#531] | The `rumi-fem` README's `nodal_stress` bullet lists a non-empty `mesh.tet_mids` not parallel to `tets` as `SourceLength` (CR [#528], review M2 round 5, blocking) | the reviewer's named fix (the rustdoc's wording) because the README then says what the rustdoc says; considered pointing the README at the rustdoc (the other Key types bullets state their errors inline) | `crates/rumi-fem/README.md` | none: docs (`stress::tests::short_tet_mids_is_source_length` covers the behaviour) | [#526] |
| [#532] | The `rumi-validate` README's `index` bullet and the `Check::Index` rustdoc state [#523]'s rule, "(`boundary_mids` is empty when `tet_mids` is)" (CR [#529], review M2 round 5, blocking) | the reviewer's named fix (the private `fn index` doc's parenthetical, copied) because all three descriptions of the check then agree; considered a rustdoc link to `fn index` (private, so rustdoc `-D warnings` rejects it) | `crates/rumi-validate/README.md`, `crates/rumi-validate/src/lib.rs` (rustdoc only) | none: docs (`mesh::tests::index_fails_boundary_mids_without_tet_mids` covers the behaviour) | [#526] |
| [#536] | The `rumi-fem` README's crate-level `Error` bullet lists a non-empty `mesh.tet_mids` among the per-tet `SourceLength` causes (CR [#535], review M2 round 6, blocking) | the reviewer's named fix (the line 57 bullet's wording, from [#531]) because the two bullets then agree; considered also naming `tet_mids` in `NodeOutOfRange` (an M1 gap outside the finding) | `crates/rumi-fem/README.md` | none: docs (`stress::tests::short_tet_mids_is_source_length` covers the behaviour) | [#531] |

### M3: CalculiX agrees ✅ done 2026-10-12 GitHub: `P472 M3: CalculiX agrees`

Demo: `cargo test -p rumi-ccx --test cross_check -- --nocapture` prints, for the bar and the triplet, the node
count, max |ΔT| and the relative L2 displacement difference beside their tolerances, and the two run directories
(rumi's and CalculiX's `job.inp` and `job.dat`). Proves: O4, O5.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#488] | The CalculiX oracle, install first: the worker runs the README's setup on this Mac (`brew install micromamba`, then `micromamba create -p tools/oracle-calculix/.conda -c conda-forge calculix=2.23`), checks the binary's name (`ccx` or otherwise) and records `ccx -v`'s exact output on the issue; a refused install returns a CR asking the user to run the two commands, before any file is edited. Then `agent_docs/oracles/calculix.md` (protocol v1: a `rumi-jobs` run of tool `calculix` at the pin; the client writes `job.inp`, runs `ccx -i job` in the run directory, reads `job.dat`; the binary lookup, Constraints); `tools/oracle-calculix/README.md` (the user's route, [#474], the pin, fail-never-skip) and `.gitignore` (`.conda/`); the setup line in `CLAUDE.md` Commands; `rumi-core::tolerance` gains `TempTol`, `RelTol`, `XCHECK_T` and `XCHECK_U_REL`, set from the manual's `*NODE PRINT` format (Constraints) | a protocol doc and a tool README mirroring `gmsh.md` and `tools/oracle-gmsh` because ADR-0004 and ADR-0016 put GPL tools behind that subprocess boundary and the Gmsh oracle is the repo's working pattern; considered `.frd` output (a block format the manual documents at length, for fields `.dat`'s `*NODE PRINT` gives as plain columns); install first because docs for a tool that is not there would land otherwise | `agent_docs/oracles/calculix.md`, `tools/oracle-calculix/{README.md, .gitignore}`, `CLAUDE.md`, `crates/rumi-core/src/tolerance.rs` | `rumi-core` `tolerance::tests::xcheck_tolerances_are_positive` (oracle: property) | [#482] |
| [#489] | New crate `rumi-ccx` with its own `Error` (`CcxUnavailable`, `CcxFailed { status, tail }`, `Dat`, `Io`, `NotImplemented`), as `rumi_mesh_gmsh::Error`; `ThermalCase` (fixed planes, convection, k) and `StaticCase` (rollers, mounts, `StaticInput`) as thin structs over the existing rumi inputs; `run_thermal(&VolumeMesh, &ThermalCase, runs_root)` and `run_static(&VolumeMesh, &StaticCase, &[Temperature], runs_root)` (the nodal T of rumi's thermal run, by node id), both `NotImplemented` until C7; O4 and O5 written skipped citing C8, each meshing first, picking O4's lateral `gmsh:` tags by plane, and running rumi and `rumi-ccx` on the mesh rumi's run read; the root `README.md` layer diagram gains `rumi-ccx` beside `rumi-mesh-gmsh`, and `agent_docs/testing/README.md` layer 5 names CalculiX | forced (`workflow.md`, TDD: the first item writes the acceptance tests skipped, and the API they call exists first); a new crate because `rumi-ccx` is a client of a tool, as `rumi-mesh-gmsh` is, and a solver crate must not depend on its own oracle; considered the tests inside `rumi-structural` with the writer under `tests/common` (test-only code no other row could reuse, and E8's tools want the cross-check as a command); its own `Error` because `rumi_core::Error` is Core and has no subprocess variants | `Cargo.toml` (`members`), `crates/rumi-ccx/{Cargo.toml, src/lib.rs, README.md, tests/cross_check.rs}`, `README.md`, `agent_docs/testing/README.md` | O4, O5 (skipped) | [#488] |
| [#490] | Expose the selections: `rumi_thermal::fixed_nodes(&VolumeMesh, &[(FacePlane, Temperature)])` (the plane selection `steady_run_with` uses, which then calls it) and `rumi_structural::constraints(&VolumeMesh, rollers, mounts)`, the eliminated `(node, axis, value)` list (wrapping `mount::resolve`, so its twelve unit tests stay); READMEs | public wrappers because `rumi-ccx` must write the nodes and components rumi constrained, not re-derive them (Constraints); considered re-implementing both in `rumi-ccx` (a second copy of the selections the cross-check is meant to hold fixed) | `crates/rumi-thermal/src/lib.rs`, `crates/rumi-structural/src/lib.rs`, their `README.md`s | `rumi-thermal` `tests::fixed_nodes_on_bar_end_planes` (oracle: property, every returned node lies on its plane and none off it), `rumi-structural` `tests::constraints_list_roller_and_point_nodes` (oracle: spec ADR-0019: a z roller on z = 0 lists every node on that plane with axis z and value 0, and a point mount its one coincident node) | [#489] |
| [#491] | `inp::write_model`: nodes in m (Constraints), 1-based ids, `C3D4` or `C3D10` in CalculiX's node order (manual), one `ELSET` and `*SOLID SECTION` per region, `*MATERIAL` blocks (`*ELASTIC`, `*EXPANSION` with its reference at t_ref, `*CONDUCTIVITY`, `*DENSITY` 1), `*INITIAL CONDITIONS, TYPE=TEMPERATURE` at t_ref, the `NALL` set, and C3's fixed nodes and constraints as `NSET`s with `*BOUNDARY` | the model blocks both steps share, in one item, because the steps differ only in their loads and prints (C5); considered one writer per analysis (the shared blocks twice) | `crates/rumi-ccx/src/{inp.rs, lib.rs}` | `inp::tests::one_tet10_card_order` (oracle: spec CalculiX 2.23 manual, C3D10 node numbering), `inp::tests::units_and_material_cards` (oracle: closed-form unit conversion, mm → m and the manual's card fields) | [#490] |
| [#492] | `inp::write_step`: `*STEP` with `*HEAT TRANSFER, STEADY STATE` (the heat-transfer element names the manual requires) or `*STATIC`, each with `SOLVER=SPOOLES`; `*BOUNDARY` temperatures, `*FILM` on a convection tag's faces by the manual's face numbering, `*DLOAD` `GRAV` with the body force vector, `*TEMPERATURE` per node, and `*NODE PRINT, NSET=NALL` of `NT` or `U` | the loads and prints split from C4 because each block is its own behaviour with its own manual check (critic finding 14); considered one writer item (two tests for some fifteen cards) | `crates/rumi-ccx/src/{inp.rs, lib.rs}` | `inp::tests::film_face_numbers` (oracle: spec, the manual's tetrahedron face table), `inp::tests::static_step_block` (oracle: spec, the manual's `*STATIC`, `*DLOAD` and `*NODE PRINT` cards) | [#491] |
| [#493] | `dat::read`: the `*NODE PRINT` blocks of `job.dat` into per-node `NT` or `U` (U converted m → mm), CalculiX node n to rumi node n − 1; a missing node, a repeated node or a non-finite value is an error naming it | a column reader because `.dat` blocks are whitespace columns under a header line the manual shows; considered `.frd` (Non-goals) | `crates/rumi-ccx/src/{dat.rs, lib.rs}` | `dat::tests::reads_displacement_block` (oracle: spec, the manual's `*NODE PRINT` output format; nodes 1..n land on 0..n−1), `dat::tests::missing_node_is_an_error` | [#489] |
| [#494] | `run_thermal` and `run_static`: create the `rumi-jobs` run, find `ccx` (the clone's `.conda` first, then `PATH`), check its version against the pin, write, run, read; a non-zero exit or a `*ERROR` line in stdout is `CcxFailed` with its tail; the README's usage section | forced (ADR-0010: every tool result through `rumi-jobs`; ADR-0004: a subprocess exchanging files); the version check as `rumi-mesh-gmsh`'s `GMSH_VERSION`, considered trusting `PATH` (a silent oracle change on upgrade); the `.conda` lookup first because a `PATH`-only lookup repeats the Gmsh venv's red pushes in headless shells (Constraints), considered `PATH` only as `rumi-mesh-gmsh` does | `crates/rumi-ccx/src/lib.rs`, `crates/rumi-ccx/README.md` | `tests::one_tet4_under_fixed_temperatures` (oracle: closed-form, a linear T between two fixed faces is exact on Tet4) | [#492], [#493] |
| [#539] | `crates/rumi-ccx/README.md` names `inp::write_model`, `inp::Model`, `inp::write_step`, `inp::Step` and `Error::Model` (stale-doc CRs [#538], [#541]) | the README is each crate's key-types list (`CLAUDE.md`, Workflow); considered folding it into [#494]'s usage section (a different item's Files) | `crates/rumi-ccx/README.md` | docs only (`scripts/check.sh --fast`) | [#491], [#492] |
| [#546] | `agent_docs/oracles/calculix.md` protocol v1 step 3 names an `*ERROR` line in stdout as a failure beside a non-zero exit (stale-doc CR [#544], accepted on [#545]) | the CR's named wording because it states what [#494] built; considered a protocol v2 (the exchange is unchanged, only the failure test the client applies) | `agent_docs/oracles/calculix.md` | docs only (`scripts/check.sh --fast`) | [#494] |
| [#548] | ccx 2.23 reads `rumi-ccx`'s deck in full on the gmsh-meshed bar and triplet: no `> nk` warning, no `*ERROR`, `NT` or `U` for every node (CR [#547]: ccx reads the `*NODE` / `*ELEMENT` blocks short); the cause found from the manual and the binary, never ccx source | a test that runs ccx on a meshed body because `inp.rs`'s text tests and [#494]'s one-Tet4 run never did; considered fixing it inside [#495] (outside its Files, and O4/O5 compare numbers, so a deck bug would show only as an opaque failure) | `crates/rumi-ccx/src/{inp.rs, lib.rs}`, `crates/rumi-ccx/tests/meshed_deck.rs` | `meshed_deck::bar_tet4_thermal_reads_every_node` (oracle: property, `NT` for each mesh node, no `*ERROR`) | [#494] |
| [#550] | `agent_docs/knowledge/11-quirks.md` records that ccx 2.23 reads at most 20 characters per data field and drops the node and everything naming it on a wider one (stale-doc CR [#549]) | a quirk entry because `CLAUDE.md` puts crate and tool quirks a future agent would rediscover there; considered only `inp::num`'s doc comment (read only by someone already in `inp.rs`) | `agent_docs/knowledge/11-quirks.md` | docs only (`scripts/check.sh --fast`) | [#548] |
| [#495] | Unskip O4 and O5 and drop the header's "skipped until" sentence (stale-doc CR [#543]); time each in debug | forced (`workflow.md`, TDD: the last item unskips them); over 30 s is a CR (a coarser mesh or `[profile.test]`, Non-goals) | `crates/rumi-ccx/tests/cross_check.rs` | O4, O5 | [#494], [#548] |
| [#552] | `crates/rumi-ccx/README.md`'s Test section runs O4 and O5 without `--ignored` and names their Gmsh and CalculiX need (stale-doc CR [#551]) | the README is each crate's how-to-test (`CLAUDE.md`, Workflow); considered folding it into [#495] (its Files are the test file) | `crates/rumi-ccx/README.md` | docs only (`scripts/check.sh --fast`) | [#495] |
| [#557] | The `fixed_nodes` rustdoc and `rumi-thermal` README say the selection is corner nodes only; a Tet10's mid-edge nodes take their edge's mean (CR [#553], review M3 round 1, blocking) | the reviewer's named fix because the code is right (the steady run solves Tet4 on the corners, ADR-0024); considered selecting `boundary_mids` too (changes a solved selection no outcome asks for) | `crates/rumi-thermal/src/lib.rs` (rustdoc only), `crates/rumi-thermal/README.md` | none: docs (rustdoc `-D warnings` in `scripts/check.sh`) | none |
| [#558] | `rumi_ccx::Error` drops the dead `NotImplemented` variant, its Display arm and its README word (CR [#554], review M3 round 1, blocking) | the reviewer's named fix because [#494] ended the reason for it, as M1's [#505] did for `rumi_mesh_gmsh::Error`; considered keeping it for future paths (no path is planned); a Display test because `check-tests-touched.sh` needs one for a source change | `crates/rumi-ccx/src/lib.rs`, `crates/rumi-ccx/README.md` | `tests::error_display_names_each_variant` (oracle: property) | none |
| [#556] | `write_model` writes the region name escaped (`escape_debug`), so a newline in a STEP solid name stays inside its `**` comment (review M3 round 1, backlog) | the reviewer's named fix because the name is untrusted input that only this comment shows; considered dropping the comment (loses the name a reader of `job.inp` needs) | `crates/rumi-ccx/src/inp.rs` | `inp::tests::region_name_newline_stays_a_comment` (oracle: spec, the manual's `**` comment rule) | none |
| [#560] | `agent_docs/oracles/calculix.md` says the `*FILM` face numbers come from a probe of the pinned binary (`inp::tests::film_face_numbers`), the rest from the manual (CR [#555], review M3 round 1, blocking; accepted by the user on [#559]) | the reviewer's named wording because it states how `TET_FACES` was found; considered a protocol v2 (the exchange is unchanged, only its provenance note) | `agent_docs/oracles/calculix.md` (Core) | none: docs (`scripts/check.sh --fast`) | none |
| [#561] | `inp::write_model` returns `Error::Model` for every non-finite value it writes (`t_ref`, material constants, fixed temperatures, constraint values), as its doc says (review M3 round 2, backlog) | the reviewer's named fix (a `finite(x, what)` check like `write_step`'s) because the doc already promises it; considered narrowing the doc to coordinates (leaves a NaN to surface as `Error::Dat`) | `crates/rumi-ccx/src/inp.rs` | `inp::tests::non_finite_material_is_a_model_error` (oracle: spec, `write_model`'s doc) | none |
| [#562] | `run_thermal` returns `Error::Model` on a Tet10 mesh; its rustdoc and README say Tet10 conduction is not cross-checked (review M3 round 2, backlog) | reject because ccx's C3D10 conduction and rumi's corner solve (ADR-0024) differ by element, not round-off (Non-goals); considered a doc note only (a silent wrong comparison) | `crates/rumi-ccx/src/lib.rs`, `crates/rumi-ccx/README.md` | `tests::run_thermal_rejects_tet10_mesh` (oracle: spec ADR-0024) | none |
| [#564] | The `Error::Model` rustdoc and `rumi-ccx`'s README `Error` bullet list a non-finite value and a Tet10 mesh in `run_thermal` among its causes (review M3 round 3, backlog) | the reviewer's named wording because [#561] and [#562] added those causes; considered a separate variant for the Tet10 refusal (a public enum change for one refusal) | `crates/rumi-ccx/src/lib.rs` (rustdoc only), `crates/rumi-ccx/README.md` | none: docs (rustdoc `-D warnings` in `scripts/check.sh`) | none |
| [#571] | The `run_static` rustdoc says the run and the lookup are `run_thermal`'s and names its own `Error::Model` causes (a roller or mount rumi cannot resolve, a temperature list not one per node); a Tet10 mesh is accepted (CR [#566], review M3 round 4, blocking; accepted by the user on [#569]) | the CR's named wording because the code is right (O4's structural half runs Tet10 through `run_static`); considered listing causes per function in `Error::Model`'s rustdoc (away from the function a caller reads) | `crates/rumi-ccx/src/lib.rs` (rustdoc only) | none: docs (rustdoc `-D warnings` in `scripts/check.sh`) | none |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| Gmsh's 10-node tet and 6-node triangle node orders differ from VTK's | wrong mid-edge nodes: a wrong stiffness that still solves | A3 maps both orders from their manuals; A4's midpoint property fails on a swap; A6's exact quadratic column fails on a wrong element |
| A curved Tet10 at a coarse size has a non-positive Jacobian at a quadrature point (the sphere) | a solve on a wrong element | A6 fails it as `Singular` naming the tet; A4's sphere test runs `open_mesh`; if Gmsh's curved tets fail, A4 stops with a CR (`Mesh.HighOrderOptimize`, checked in the manual) |
| O1 misses `CANTILEVER_TIP_REL` (clamp end effect or discretisation larger than assumed) | M1 cannot be accepted | A10 stops with a CR: refine to 2 mm, or the tolerance through an ADR (the user's) |
| Tet10 debug solves are slow | the full gate grows | A10 times O1 and O2; over 30 s each is a CR to a coarser O2 mesh |
| The literal sweep misses a `VolumeMesh` literal behind a `cfg` | the gate is red | `cargo test --workspace --all-targets` and `cargo clippy --all-targets` in A3's gate |
| CalculiX disagrees beyond print precision (a writer bug, units, or a CalculiX default such as its film, expansion or initial-temperature conventions) | O4 or O5 cannot be accepted | C4 and C5's tests pin the cards and units against the manual; C7's one-tet run checks a closed form end to end; C8 stops with a CR naming the larger measure, never a loosened tolerance |
| The conda-forge binary is unavailable or broken on a Mac | M3 blocked | ADR-0016's fallback, Elmer, by CR (the user's) |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-12 headless: drafted from row K, its absorbs and the code; scope inside the row decided (row: Choose, add or reorder rows, milestone acceptance within the plan): [#466], [#302], [#94] and [#226] related (reasons in Existing issues); Tet10 conduction, export mid-edge nodes and Gauss-point stress to Non-goals.
- 2026-10-12 plan critic (fable): applied findings 1 (A5 merged into A6: kernels with no caller fail `dead_code`), 2 (`mesh.py` is hashed, so A4 re-ids every mesh run), 3 (Keast rules from the paper's table), 4 (`rumi_mesh_gmsh::Error::NotImplemented`), 6 (O1's mean runs over every node on z = 100 mm), 8 (absorbs labelled), 9 (interior type 9 left out), 12 (READMEs, `UnsupportedElement` text, v5 comments), 14 (`VolumeMesh::face_nodes` in A3 instead of a `resolve` signature change; [#226] related), 15 (A6's Jacobian reason). Finding 7 applied as an escalation: the split of row K is the user's. Rejected 11 (a `rumi-validate::gen` Tet10 promotion): only `rumi-fem`'s unit tests promote a mesh, so a `#[cfg(test)]` helper beside `one_tet` serves them without a new module and dev-dependency.
- 2026-10-12 [#473] (user): whole
- 2026-10-12 headless: `whole` applied: [#37] absorbed as M3 (C1–C6 then, O4 and O5, `reference` CalculiX 2.23); the split row dropped; `[profile.test]` not changed, O5 at 2 mm and C6 times it (row: Choose, add or reorder rows, milestone acceptance within the plan). The CalculiX install route is the user's (adding a dependency), escalated; M3 goes to the plan critic with the answer applied.
- 2026-10-12 [#474] (user): conda
- 2026-10-12 headless: [#474] `conda` applied: micromamba into `tools/oracle-calculix/.conda`, installed by C1 on this Mac; `rumi-ccx` finds `ccx` there before `PATH`, after the Gmsh venv's headless `PATH` papercut (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-12 plan critic (fable), M3: applied all 16 findings: 1 and 3 (O4's structural half on a Tet10 thermal run with a linear T, so both codes integrate exactly; convective Tet10 to Non-goals), 2 (tolerances from `.dat`'s print precision, `SOLVER=SPOOLES`), 4 (SI units, `*DENSITY` 1), 5 (`*INITIAL CONDITIONS`, element names, `NALL`), 6 (C3 exposes `fixed_nodes` and `constraints`), 7 (lateral tags by plane), 8 (`rumi-ccx`'s own `Error`), 9 (1-based ids), 10 (2 mm triplet measured, 3.5 s debug), 11 (B2's unit test renamed), 12 (`ci.yml` to Non-goals: CI off), 13 (root and testing READMEs in C2), 14 (C3 split into C4 and C5), 15 (`.conda`, binary name checked), 16 (install before edits). M3 is now C1–C8. None contested.
- 2026-10-12 headless: approved (row: Choose, add or reorder rows, milestone acceptance within the plan): 5 outcomes and their oracles, 23 work items in 3 milestones, over the 15-item guideline because the user kept row K whole ([#473]); no contested Approach cells.
- 2026-10-12 headless: stale-doc CR [#497] accepted as M1 item [#498] (row: milestone acceptance within the plan)

* 2026-10-12 headless: review M1 round 1: blocking CRs [#499], [#500], [#501] accepted as M1 items [#503], [#504], [#505] (row: milestone acceptance within the plan)
* 2026-10-12 headless: backlog [#502] into M1 (row: milestone acceptance within the plan)
* 2026-10-12 headless: review M1 round 2: blocking CR [#506] (an inline tolerance in a round-1 fix's test, not a dispute) accepted as [#507]; backlog [#508], [#509], [#510] into M1; round 3 decides the milestone, and a blocking finding there is escalated as a dispute (row: milestone acceptance within the plan)
* 2026-10-12 headless: review M1 round 3, 0 blocking: backlog [#512], [#513] into M1; [#511] (fold `read_msh`'s mixed-order checks into one loop) stays a plain issue, since a source refactor with no test change fails `check-tests-touched.sh` (row: milestone acceptance within the plan)
* 2026-10-12 headless: review M1 round 4: 0 blocking, 1 backlog after round 3 kept a plain issue ([#514]); M1 ticked. The full `scripts/check.sh` is green on 775186c, and there are no CI checks (row: milestone acceptance within the plan)
* 2026-10-12 headless: M1's oracles are machine oracles, but it exercised ADR-0024 (`proposed`): demo and ADR verdict escalated to the user (row: milestone acceptance within the plan)
* 2026-10-12 [#515] (user): go
* 2026-10-12 headless: [#515] `go` applied: M1 accepted, ADR-0024 accepted with its Verdict (Decision as built unchanged; the `Index` clause is M2's [#484]); M2 starts on the next run (row: milestone acceptance within the plan)
* 2026-10-12 headless: review M2 round 1: 0 blocking; backlog [#516], [#517], [#518], [#519] into M2 (small, named, in files M2 changed); round 2 decides the milestone (row: milestone acceptance within the plan)
* 2026-10-12 headless: CR [#520] accepted as [#521], before [#516]: [#516]'s rule rejects the Tet10 fixtures of `tet10_mid_out_of_range_fails_index` and `index_covers_boundary_mids`, both added on this branch and not on `main`, so not yet immutable ([#510]'s precedent); fixtures only, assertions unchanged (row: milestone acceptance within the plan)
* 2026-10-12 headless: review M2 round 2: 0 blocking; backlog [#522] into M2 (small, named, in `mesh.rs`, which M2 changed); round 3 decides the milestone (row: milestone acceptance within the plan)

- 2026-10-12 headless: review M2 round 3: 0 blocking; backlog [#523] into M2 (small, named, in `mesh.rs`, which M2 changed); M2 stays unticked until a round pulls nothing in (row: milestone acceptance within the plan)
- 2026-10-12 headless: review M2 round 4: 1 blocking, CR [#524] (the `run_static_with` rustdoc omits [#485]'s non-finite point mount error); blocking after round 2 is a dispute, so it is escalated to the user, with work item [#526] ready for `accept`; backlog [#525] found after round 3 stays a plain issue (row: milestone acceptance within the plan)
- 2026-10-12 [#527] (user): accept
- 2026-10-12 headless: [#527] `accept` applied: CR [#524] accepted, work item [#526] joins M2; review round 5 after it lands (row: milestone acceptance within the plan)
- 2026-10-12 headless: review M2 round 5: 2 blocking, CR [#528] (`rumi-fem` README omits `nodal_stress`'s `tet_mids` `SourceLength` case) and CR [#529] (`rumi-validate` README and `Check::Index` rustdoc omit [#523]'s empty `boundary_mids` rule); blocking after round 2 is a dispute, so both are escalated to the user, with work items [#531] and [#532] ready for `accept`; backlog [#530] found after round 3 stays a plain issue (row: milestone acceptance within the plan)
- 2026-10-12 [#533] (user): accept
- 2026-10-12 [#534] (user): accept
- 2026-10-12 headless: [#533] and [#534] `accept` applied: CRs [#528] and [#529] accepted, work items [#531] and [#532] join M2; review round 6 after they land (row: milestone acceptance within the plan)
- 2026-10-12 headless: review M2 round 6: 1 blocking, CR [#535] (`rumi-fem` README's `Error` bullet omits the `tet_mids` `SourceLength` case); blocking after round 2 is a dispute, so it is escalated to the user, with work item [#536] ready for `accept` (row: milestone acceptance within the plan)
- 2026-10-12 [#537] (user): accept
- 2026-10-12 headless: [#537] `accept` applied: CR [#535] accepted, work item [#536] joins M2; review round 7 after it lands (row: milestone acceptance within the plan)
- 2026-10-12 headless: review M2 round 7: 0 blocking, 0 backlog; M2 ticked. The full `scripts/check.sh` is green on 35fbd4d, and there are no CI checks (row: milestone acceptance within the plan)
- 2026-10-12 headless: M2 accepted: O3's oracles are machine oracles (spec ADR-0024 and ADR-0021, closed-form) and M2 exercised no `proposed` ADR (row: milestone acceptance within the plan)
- 2026-10-12 headless: stale-doc CR [#538] accepted as M3 item [#539] (row: milestone acceptance within the plan)
- 2026-10-12 headless: CR [#540] (a worker's own scratch `rm` refused by a safety check) rejected, [#492] re-dispatched to probe the pinned `ccx` without `rm` (row: milestone acceptance within the plan)
- 2026-10-12 headless: stale-doc CR [#541] accepted into M3 item [#539], which now also names `inp::write_step` and `inp::Step` (row: milestone acceptance within the plan)
- 2026-10-12 headless: stale-doc CR [#543] (`cross_check.rs` header and `#[ignore]` reasons) accepted into M3 item [#495], which edits that file; stale-doc CR [#544] (`agent_docs/oracles/calculix.md` step 3 omits the `*ERROR` failure) is Core, an oracle protocol, so escalated to the user (row: Security triggers, ..., changing an oracle or acceptance test, ...)
- 2026-10-12 [#545] (user): accept
- 2026-10-12 headless: CR [#544] accepted per [#545]; work item [#546] added to M3 (`calculix.md` step 3)
- 2026-10-12 headless: CR [#547] (from [#495]: ccx 2.23 reads the deck short on a meshed body) accepted as M3 item [#548], [#495] runs after it (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-12 headless: stale-doc CR [#549] (from [#548]: `11-quirks.md` lacks ccx's 20-character field) accepted as M3 item [#550] (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-12 headless: stale-doc CR [#551] (from [#495]: `rumi-ccx` README's Test section says O4 and O5 are ignored) accepted as M3 item [#552] (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-12 headless: review M3 round 1: 3 blocking; CRs [#553] (`fixed_nodes` docs) and [#554] (dead `Error::NotImplemented`) accepted as M3 items [#557] and [#558]; CR [#555] (`calculix.md` says the `*FILM` face numbers come from the manual) is Core, an oracle protocol, so escalated to the user; backlog [#556] into M3 (small, named, in `inp.rs`, which M3 changed) (row: milestone acceptance within the plan; row: Split, CR triage, commit order, wave dispatch)
- 2026-10-12 [#559] (user): accept
- 2026-10-12 headless: [#559] `accept` applied: CR [#555] accepted, work item [#560] joins M3; review round 2 after it, [#557], [#558] and [#556] land
- 2026-10-12 headless: review M3 round 2: 0 blocking; backlog [#561] and [#562] into M3 (small, named, in `rumi-ccx` files M3 changed); [#563] (`tag_nodes` built twice) stays a plain issue, a refactor with no test that `check-tests-touched.sh` fails, as [#511]; round 3 after they land (row: milestone acceptance within the plan)
- 2026-10-12 headless: review M3 round 3: 0 blocking; backlog [#564] into M3 (`rumi-ccx` docs that [#561] and [#562] made incomplete); [#565] (`finite` check duplicated in `inp.rs`) stays a plain issue, a refactor with no test, as [#563]; round 4 after it lands, and later small findings stay plain issues (row: milestone acceptance within the plan)
- 2026-10-12 headless: review M3 round 4: 1 blocking, CR [#566] (the `run_static` rustdoc inherits `run_thermal`'s errors, so says it rejects a Tet10 mesh since [#562]); blocking after round 2 is a dispute, so it is escalated to the user; backlog [#567] and [#568] found after round 3 stay plain issues (row: milestone acceptance within the plan)
- 2026-10-12 [#569] (user): accept
- 2026-10-12 headless: [#569] `accept` applied: CR [#566] accepted, work item [#571] joins M3; review round 5 after it lands (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-12 headless: review M3 round 5 took base 2752cb5 (the parent of the round 4 commit) because round 4's Round line had no range; its own comment carries one (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-12 headless: review M3 round 5: 0 blocking, nothing pulled in; CR [#566] resolved by [#571] (row: milestone acceptance within the plan)
- 2026-10-12 headless: M3 accepted (row: milestone acceptance within the plan): O4 and O5 have machine oracles (`reference` CalculiX 2.23), both green in the gate
- 2026-10-12 headless: `CLAUDE.md` commands re-verified on MacMini2: `core.hooksPath` is `.githooks`; `cargo-deny` 0.20.2 and `uv` 0.12.23 present; the Gmsh venv imports `gmsh` 4.15.2 (its `gmsh` launcher runs `env python`, so it needs the `PATH` export, as the line says); `tools/oracle-calculix/.conda/bin/ccx` present; `scripts/check.sh --fast` and the full `scripts/check.sh` green on cbccbc1
- 2026-10-12 headless: plan done; every work item `done`, M1–M3 accepted; Status done, row K done in the roadmap
- 2026-10-12 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts)

[#186]: https://github.com/ELEOptics/rumi/issues/186
[#201]: https://github.com/ELEOptics/rumi/issues/201
[#223]: https://github.com/ELEOptics/rumi/issues/223
[#225]: https://github.com/ELEOptics/rumi/issues/225
[#226]: https://github.com/ELEOptics/rumi/issues/226
[#235]: https://github.com/ELEOptics/rumi/issues/235
[#236]: https://github.com/ELEOptics/rumi/issues/236
[#241]: https://github.com/ELEOptics/rumi/issues/241
[#242]: https://github.com/ELEOptics/rumi/issues/242
[#25]: https://github.com/ELEOptics/rumi/issues/25
[#270]: https://github.com/ELEOptics/rumi/issues/270
[#302]: https://github.com/ELEOptics/rumi/issues/302
[#311]: https://github.com/ELEOptics/rumi/issues/311
[#35]: https://github.com/ELEOptics/rumi/issues/35
[#36]: https://github.com/ELEOptics/rumi/issues/36
[#37]: https://github.com/ELEOptics/rumi/issues/37
[#448]: https://github.com/ELEOptics/rumi/issues/448
[#453]: https://github.com/ELEOptics/rumi/issues/453
[#466]: https://github.com/ELEOptics/rumi/issues/466
[#472]: https://github.com/ELEOptics/rumi/issues/472
[#473]: https://github.com/ELEOptics/rumi/issues/473
[#474]: https://github.com/ELEOptics/rumi/issues/474
[#475]: https://github.com/ELEOptics/rumi/issues/475
[#476]: https://github.com/ELEOptics/rumi/issues/476
[#477]: https://github.com/ELEOptics/rumi/issues/477
[#478]: https://github.com/ELEOptics/rumi/issues/478
[#479]: https://github.com/ELEOptics/rumi/issues/479
[#480]: https://github.com/ELEOptics/rumi/issues/480
[#481]: https://github.com/ELEOptics/rumi/issues/481
[#482]: https://github.com/ELEOptics/rumi/issues/482
[#483]: https://github.com/ELEOptics/rumi/issues/483
[#484]: https://github.com/ELEOptics/rumi/issues/484
[#485]: https://github.com/ELEOptics/rumi/issues/485
[#486]: https://github.com/ELEOptics/rumi/issues/486
[#487]: https://github.com/ELEOptics/rumi/issues/487
[#488]: https://github.com/ELEOptics/rumi/issues/488
[#489]: https://github.com/ELEOptics/rumi/issues/489
[#490]: https://github.com/ELEOptics/rumi/issues/490
[#491]: https://github.com/ELEOptics/rumi/issues/491
[#492]: https://github.com/ELEOptics/rumi/issues/492
[#493]: https://github.com/ELEOptics/rumi/issues/493
[#494]: https://github.com/ELEOptics/rumi/issues/494
[#495]: https://github.com/ELEOptics/rumi/issues/495
[#497]: https://github.com/ELEOptics/rumi/issues/497
[#496]: https://github.com/ELEOptics/rumi/pull/496
[#498]: https://github.com/ELEOptics/rumi/issues/498
[#499]: https://github.com/ELEOptics/rumi/issues/499
[#500]: https://github.com/ELEOptics/rumi/issues/500
[#501]: https://github.com/ELEOptics/rumi/issues/501
[#502]: https://github.com/ELEOptics/rumi/issues/502
[#503]: https://github.com/ELEOptics/rumi/issues/503
[#504]: https://github.com/ELEOptics/rumi/issues/504
[#505]: https://github.com/ELEOptics/rumi/issues/505
[#506]: https://github.com/ELEOptics/rumi/issues/506
[#507]: https://github.com/ELEOptics/rumi/issues/507
[#508]: https://github.com/ELEOptics/rumi/issues/508
[#509]: https://github.com/ELEOptics/rumi/issues/509
[#510]: https://github.com/ELEOptics/rumi/issues/510
[#511]: https://github.com/ELEOptics/rumi/issues/511
[#512]: https://github.com/ELEOptics/rumi/issues/512
[#513]: https://github.com/ELEOptics/rumi/issues/513
[#514]: https://github.com/ELEOptics/rumi/issues/514
[#515]: https://github.com/ELEOptics/rumi/issues/515
[#516]: https://github.com/ELEOptics/rumi/issues/516
[#517]: https://github.com/ELEOptics/rumi/issues/517
[#518]: https://github.com/ELEOptics/rumi/issues/518
[#519]: https://github.com/ELEOptics/rumi/issues/519
[#520]: https://github.com/ELEOptics/rumi/issues/520
[#521]: https://github.com/ELEOptics/rumi/issues/521
[#522]: https://github.com/ELEOptics/rumi/issues/522
[#523]: https://github.com/ELEOptics/rumi/issues/523
[#524]: https://github.com/ELEOptics/rumi/issues/524
[#525]: https://github.com/ELEOptics/rumi/issues/525
[#526]: https://github.com/ELEOptics/rumi/issues/526
[#527]: https://github.com/ELEOptics/rumi/issues/527
[#528]: https://github.com/ELEOptics/rumi/issues/528
[#529]: https://github.com/ELEOptics/rumi/issues/529
[#530]: https://github.com/ELEOptics/rumi/issues/530
[#531]: https://github.com/ELEOptics/rumi/issues/531
[#532]: https://github.com/ELEOptics/rumi/issues/532
[#533]: https://github.com/ELEOptics/rumi/issues/533
[#534]: https://github.com/ELEOptics/rumi/issues/534
[#535]: https://github.com/ELEOptics/rumi/issues/535
[#536]: https://github.com/ELEOptics/rumi/issues/536
[#537]: https://github.com/ELEOptics/rumi/issues/537
[#538]: https://github.com/ELEOptics/rumi/issues/538
[#539]: https://github.com/ELEOptics/rumi/issues/539
[#540]: https://github.com/ELEOptics/rumi/issues/540
[#541]: https://github.com/ELEOptics/rumi/issues/541
[#543]: https://github.com/ELEOptics/rumi/issues/543
[#544]: https://github.com/ELEOptics/rumi/issues/544
[#545]: https://github.com/ELEOptics/rumi/issues/545
[#546]: https://github.com/ELEOptics/rumi/issues/546
[#547]: https://github.com/ELEOptics/rumi/issues/547
[#548]: https://github.com/ELEOptics/rumi/issues/548
[#549]: https://github.com/ELEOptics/rumi/issues/549
[#550]: https://github.com/ELEOptics/rumi/issues/550
[#551]: https://github.com/ELEOptics/rumi/issues/551
[#552]: https://github.com/ELEOptics/rumi/issues/552
[#553]: https://github.com/ELEOptics/rumi/issues/553
[#554]: https://github.com/ELEOptics/rumi/issues/554
[#555]: https://github.com/ELEOptics/rumi/issues/555
[#556]: https://github.com/ELEOptics/rumi/issues/556
[#557]: https://github.com/ELEOptics/rumi/issues/557
[#558]: https://github.com/ELEOptics/rumi/issues/558
[#559]: https://github.com/ELEOptics/rumi/issues/559
[#560]: https://github.com/ELEOptics/rumi/issues/560
[#561]: https://github.com/ELEOptics/rumi/issues/561
[#562]: https://github.com/ELEOptics/rumi/issues/562
[#563]: https://github.com/ELEOptics/rumi/issues/563
[#564]: https://github.com/ELEOptics/rumi/issues/564
[#565]: https://github.com/ELEOptics/rumi/issues/565
[#566]: https://github.com/ELEOptics/rumi/issues/566
[#567]: https://github.com/ELEOptics/rumi/issues/567
[#568]: https://github.com/ELEOptics/rumi/issues/568
[#569]: https://github.com/ELEOptics/rumi/issues/569
[#571]: https://github.com/ELEOptics/rumi/issues/571
[#94]: https://github.com/ELEOptics/rumi/issues/94
