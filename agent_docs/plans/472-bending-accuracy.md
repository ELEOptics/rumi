# Plan [#472]: Bending accuracy

Status: draft
Branch: `plan/472-bending-accuracy` PR: none yet Depends on: plan [#453] Roadmap: `agent_docs/roadmap.md`, row K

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
| O4 | CalculiX agrees with rumi on the bar | given `bar.step`; (thermal) meshed Tet4 at 5 mm, z = 0 at 293.15 K, z = 100 mm at 313.15 K, the lateral faces under convection (h 10 W/(m²·K), 293.15 K ambient), k 167 W/(m·K); (structural) meshed Tet10 at 5 mm, O1's clamp and gravity plus that thermal field at every node, E 69 GPa, ν 0.33, α 2.3e-5 /K; when rumi runs and `rumi-ccx` writes the same mesh, loads and supports as `.inp` and runs the pinned CalculiX on it; then max \|T_rumi − T_ccx\| over the nodes ≤ `XCHECK_T`, and ‖u_rumi − u_ccx‖₂ / ‖u_ccx‖₂ over the nodes ≤ `XCHECK_U_REL` (both in `rumi-core::tolerance`, row K's exit criterion) | `reference` CalculiX 2.23 (ADR-0016), pinned, run as a subprocess exchanging files (`agent_docs/oracles/calculix.md`); C3D4 and C3D10 are the same elements on the same mesh, so the agreement is to solver tolerance | `crates/rumi-ccx/tests/cross_check.rs::bar_agrees_with_calculix` |
| O5 | CalculiX agrees with rumi on the lens assembly | given `triplet.step` meshed Tet4 at 2 mm with the inputs of `triplet_run.rs::triplet_run_exports_fields_on_optical_faces` (6061-T6 barrel, N-BK7 lenses, 293.15 K on z = Z_BOTTOM and 313.15 K on z = Z_TOP, the two point mounts and the Z roller); when rumi and CalculiX run on that mesh; then O4's two measures hold under the same tolerances | `reference` CalculiX 2.23, as O4 | `crates/rumi-ccx/tests/cross_check.rs::triplet_agrees_with_calculix` |

## Non-goals

- A `[profile.test]` opt-level (`Cargo.toml`, Core): O5 runs the triplet at 2 mm, the size of the existing uniform-heating test, not the 1 mm of the export test, so the gate gains one coarse solve per solver; C6 times it, and over 30 s in debug is a CR that weighs the opt-level then.
- CalculiX's result file (`.frd`) and its stresses: O4 and O5 compare T and u, row K's two measures; C4 reads `*NODE PRINT` blocks from `.dat`.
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
| [#37] | absorb | M3 (C1–C6): the user kept the cross-check in this plan ([#473], `whole`) |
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
  2026-10-12, `api.anaconda.org/package/conda-forge/calculix`), which needs a conda-family installer. The route is
  a new tool, the user's (Decision rights: adding a dependency), asked on the escalation this draft hangs on; C1
  writes the chosen route into `tools/oracle-calculix/README.md`. Like Gmsh, a test that needs CalculiX fails,
  never skips, without it.
- O4 and O5 compare two solvers on one mesh: rumi writes its `VolumeMesh` as the `.inp` ([#37]: "on the same mesh"),
  so they differ only in solver round-off and in any input the writer gets wrong. `XCHECK_T` and `XCHECK_U_REL`
  are set in C1 before either runs: 1e-6 K and 1e-6 relative (assumption: faer's direct solves and CalculiX's
  SPOOLES differ by round-off on these sizes; a miss is C6's CR, never a loosened literal). They are the first
  temperature and relative tolerances in `rumi-core::tolerance`, whose kinds today are distance only, so C1 adds
  `TempTol` and `RelTol` (Core).
- CalculiX node orders (C3D10, the face numbering `*FILM` uses) come from the CalculiX 2.23 manual, never from
  memory; C3's one-element tests check them against the manual's figures.

## Decisions

- **Row K whole (user, [#473])**: the plan covers both clauses of K's exit criterion; M3 is the CalculiX
  cross-check (E6-06, [#37]). The roadmap row is unchanged.
- **CalculiX install route: the user's** (Decision rights: adding a dependency), asked on the escalation this
  draft hangs on; recommended conda-forge's prebuilt binary through `micromamba` (Constraints).
- **`[profile.test]` not changed** (row K asks the plan to weigh it): O5 runs at 2 mm, not 1 mm, so the
  cross-check adds a coarse triplet solve, and C6 measures it before anyone touches `Cargo.toml`'s profiles.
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
  `TempTol`, `RelTol`, `XCHECK_T` and `XCHECK_U_REL` (C1); `Cargo.toml` `members` gains `crates/rumi-ccx` (C2). Not Core: `VolumeMesh` is a public
  API no outside repo consumes today (phos-core and phos name no rumi crate), so its change needs no follow-up
  there. `agent_docs/knowledge/11-quirks.md` is appended (A3, B5).

## Milestones

### M1: Tet10 bends GitHub: `P472 M1: Tet10 bends`

Demo: `cargo test -p rumi-structural --test cantilever --test constrained_bar -- --nocapture` prints the Tet10
tip deflection beside Timoshenko's and Tet4's at the same size, and O2's largest displacement and stress errors;
open the printed `result.vtk` paths. Proves: O1, O2.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| {A1} | ADR-0024 `proposed`: quadratic tets as `tet_mids` and `boundary_mids` beside the corner arrays; conduction on the corners with mid-edge means; centroid stress; [#94] re-weighed | parallel corner-preserving fields because every Tet4 consumer keeps working on `tets` and `boundary` unchanged and the v2 mesher's promotion (E4-10) fills the same fields; considered an `Elements` enum (`Tet4(Vec<[usize; 4]>) \| Tet10(Vec<[usize; 10]>)`), which makes the checkers, conduction, export and VTK match on it, and a separate `Tet10Mesh` wrapper type, which doubles every solver entry point | `agent_docs/adr/0024-quadratic-tets.md`, `dev_docs/adr/0024-quadratic-tets.md` (symlink), `zensical.toml` (nav) | none: an ADR (the site build, `zensical build --strict`, checks the link) |  |
| {A2} [#36] reuse | O1 and O2 acceptance tests, skipped citing A10; `rumi_mesh_gmsh::{MeshSpec, ElementOrder}` and `mesh_step_spec(step, &MeshSpec, runs_root)` (`Linear` is `mesh_step`; `Quadratic` returns a new `rumi_mesh_gmsh::Error::NotImplemented` until A4, which `run_steady_meshed` maps to `rumi_core::Error::NotImplemented`); `rumi_thermal::run_steady_meshed(step, &MeshSpec, fixed, convection, k, q, runs_root)`, which `run_steady_from_step` and `run_steady_with_convection` call with `Linear`; `CANTILEVER_TIP_REL` with its justification | forced (`workflow.md`, TDD: the first item writes them skipped, and an API a skipped test calls exists first, plan [#186]'s precedent); `MeshSpec` because the existing signatures are called by immutable tests and an eighth argument trips clippy's `too_many_arguments`; considered an `order` argument on the existing entries (edits every caller) | `crates/rumi-structural/tests/{cantilever.rs, constrained_bar.rs, tolerances.rs}`, `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/README.md`, `crates/rumi-thermal/src/lib.rs`, `crates/rumi-thermal/README.md` | O1, O2 (skipped); `rumi-mesh-gmsh` `tests::mesh_step_spec_linear_is_mesh_step` | {A1} |
| {A3} | `VolumeMesh` gains `tet_mids` and `boundary_mids` (ADR-0024); `read_msh` reads types 11 and 9 into them in VTK order (Gmsh's order per its manual), leaves an interior surface's type 9 out as it does type 2, skips type 8, checks each Tet10's corners `Positive`, and rewords `UnsupportedElement`'s "mesh with first-order tets"; `VolumeMesh::face_nodes(tag, with_mids)`, each boundary tag's distinct nodes; every `VolumeMesh` literal ends with `..Default::default()`; the node-order mapping appended to `11-quirks.md` | forced (ADR-0024; Rust: a struct literal names every field, so the 32 literals without `..Default::default()` change in the item that adds the fields, or the gate is red between commits) | `crates/rumi-mesh/src/{lib.rs, msh.rs}`, `crates/rumi-mesh/README.md`, `agent_docs/knowledge/11-quirks.md`, and the literal sweep: every file `grep -rln "VolumeMesh {" crates` lists | `rumi-mesh` `msh::tests::reads_one_tet10_msh41` (oracle: spec Gmsh manual, "Node ordering", and VTK's VTK_QUADRATIC_TETRA), `tests::face_nodes_with_and_without_mids` | {A1} |
| {A4} | `mesh_step_spec` with `Quadratic`: `mesh.py` sets `Mesh.ElementOrder` 2 when `params.json` has `"order": 2` (absent for `Linear`); protocol v5 in `gmsh.md`, which says the driver change re-ids every mesh run; `mesh.py`'s docstring and the protocol comment in `lib.rs`'s tests say v5 | forced (ADR-0005: Gmsh is the v1 mesher, run as a subprocess; it places second-order nodes on the CAD geometry, which is E4-10 on the Gmsh path); considered promoting a Tet4 mesh in Rust (mid-edge nodes at the chord midpoints: off a curved surface, so not E4-10) | `crates/rumi-mesh-gmsh/src/{lib.rs, mesh.py}`, `agent_docs/oracles/gmsh.md` (Core), `crates/rumi-mesh-gmsh/README.md`, `crates/rumi-mesh-gmsh/tests/quadratic.rs` | `quadratic.rs::bar_mids_at_edge_midpoints` (oracle: property, a straight edge's mid node is its midpoint within `COINCIDENT`), `quadratic.rs::sphere_boundary_mids_on_sphere` (oracle: closed-form, \|x\| = R from `fixtures/step/sphere.py`) | {A2}, {A3} |
| {A6} | `rumi-fem` `tet10`: the ten quadratic shape functions, their gradients through the isoparametric Jacobian, and a degree-2 and a degree-3 (or higher) rule from Keast 1986 (point counts and weights from the paper's table, never from memory; degree 3 because B times the interpolated quadratic ΔT is cubic in the thermal load); `solve_elastic` on a Tet10 mesh: stiffness ∫BᵀDB, thermal strain and consistent body force by quadrature; a non-positive Jacobian at a quadrature point is `Error::Singular` naming the tet; a `#[cfg(test)]` Tet4→Tet10 promotion beside `one_tet` (mid-edge nodes at chord midpoints) that A8 reuses | one item because crate-private kernels with no caller fail `clippy -D warnings` (`dead_code`) in a commit of their own (critic finding 1); hand-written because ADR-0016 keeps element formulas in-house, considered porting fenris's `Tet10` (MIT/Apache-2.0: a notice, ADR-0013, and a type layer for ten functions a textbook gives, Zienkiewicz, Taylor and Zhu, ch. 6); an isoparametric Jacobian because the sphere's mid-edge nodes sit on the curved surface (E4-10), considered barycentric N with `tet4`'s constant gradients (exact only for straight-sided tets); dispatch on `tet_mids` being non-empty because one entry serves both orders and `rumi-structural` calls it unchanged, considered `solve_elastic_tet10` (a second entry every caller must choose between) | `crates/rumi-fem/src/{tet10.rs, elastic.rs, lib.rs}`, `crates/rumi-fem/README.md` | `tet10::tests::partition_of_unity_and_nodal_delta` (oracle: property), `tet10::tests::rules_integrate_monomials_exactly` (oracle: closed-form ∫ xᵃyᵇzᶜ over the unit tet = a!b!c!/(a+b+c+3)!), `elastic::tests::tet10_gravity_column_is_exact` (oracle: closed-form, ν = 0 column u_z = −ρ\|g\|(Lz − z²/2)/E, quadratic, so Tet10 holds it to round-off on a Kuhn box with mid-edge nodes), `elastic::tests::tet10_inverted_jacobian_is_singular` | {A3} |
| {A7} | `element_stress` on a Tet10 mesh: one stress per tet, at its centroid (ADR-0024) | centroid because `stress.json` stays one entry per tet in tet id order and `nodal_stress` averages per tet; considered the four Gauss-point stresses (a new `stress.json` shape, an ADR-0011 change to every reader) | `crates/rumi-fem/src/elastic.rs`, `crates/rumi-fem/README.md` | `elastic::tests::tet10_column_stress_at_centroid` (oracle: closed-form σ_zz = −ρ\|g\|(L − z_c), linear, exact at the centroid) | {A6} |
| {A8} | `solve_conduction_with` on a Tet10 mesh solves Tet4 on the corner nodes and gives each mid-edge node its edge's mean; reactions stay on corners | corner solve because R2's thermal accuracy is Tet4's and a quadratic conduction element needs Tri6 convection integrals no outcome asks for (ADR-0024); considered Tet10 conduction (Non-goals) | `crates/rumi-fem/src/assemble.rs`, `crates/rumi-fem/README.md` | `assemble::tests::tet10_mesh_linear_t_at_every_node` (oracle: closed-form linear T between two fixed faces, exact at corners and at mid-edge means) | {A3} |
| {A9} | `run_static_with` on a Tet10 mesh: rollers and face mounts take each tag's nodes from `face_nodes(tag, true)`, so they hold mid-edge nodes; the README says a `Point` mount may now name a mid-edge node | `face_nodes` (A3) because four places build a tag's node set from `boundary` (`rumi-thermal/src/lib.rs:105`, `rumi-structural/src/lib.rs:144`, `mount.rs:66`, `export.rs:92`) and `resolve`'s signature then stays, so its twelve unit tests are not edited; considered passing `run_static_with`'s sets into `resolve` ([#226]'s fix: a signature change editing every `mount::tests` call, critic finding 14) | `crates/rumi-structural/src/{lib.rs, mount.rs}`, `crates/rumi-structural/README.md` | `mount::tests::face_mount_on_tet10_fixes_mid_nodes` (oracle: spec ADR-0019, every node of the tag) | {A3} |
| {A10} | Unskip O1 and O2; time each in debug | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-structural/tests/{cantilever.rs, constrained_bar.rs}` | O1, O2 | {A4}, {A7}, {A8}, {A9} |

### M2: Tet10 runs complete and checked GitHub: `P472 M2: Tet10 runs complete and checked`

Demo: `cargo test -p rumi-validate --test broken_meshes tet10 && cargo test -p rumi-structural --test constrained_bar -- --nocapture`:
the out-of-range mid-edge index named by `Index`, and `stress_nodal.json`'s node count beside `nodal.json`'s. Proves: O3.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| {B1} | O3 acceptance tests, skipped citing B6 | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-validate/tests/broken_meshes.rs`, `crates/rumi-structural/tests/constrained_bar.rs` | O3 (skipped) | {A10} |
| {B2} | The `Index` check covers `tet_mids` and `boundary_mids` (out-of-range nodes; each array parallel to its corner array); drops `Check`'s unused derives ([#270]) and `Dihedral::degrees()` with its README line ([#311]): absorbs of row K, riding the file | extend `Index` because a new `Check` edits the check lists ADR-0021 pins in tests (the user's label); considered a `MidEdge` check (also the place for a mid-node-on-edge geometry check, which no outcome needs) | `crates/rumi-validate/src/{mesh.rs, lib.rs}`, `crates/rumi-validate/README.md` | `mesh::tests::tet10_mid_out_of_range_fails_index` | {B1} |
| {B3} [#235] reuse | `nodal_stress` weights by \|volume\| ([#235]) and spreads a Tet10's centroid stress over its ten nodes | ten nodes because a mid-edge node is a node of its region and `stress_nodal.json` otherwise drops it; considered corners only (a Tet10 run's nodal stress silently missing most of its nodes) | `crates/rumi-fem/src/stress.rs`, `crates/rumi-fem/README.md` | `stress::tests::inverted_tet_equals_its_twin` (oracle: property, orientation does not change a mean), `stress::tests::tet10_mid_nodes_get_stress` | {B1} |
| {B4} | `mount.rs`: a `Point` with a non-finite coordinate fails naming the mount ([#225]); the conflict label is built from the mount index only in the conflict arm ([#223]); `material_per_tet` inlined ([#242]), which edits the call line of `material_missing_names_every_region`, not its assertions: absorbs of row K, riding the files A9 changed | the reviewers' named fixes, in the files A9 changed; considered leaving them (deferred five times, waiting for the plan that lists `mount.rs`) | `crates/rumi-structural/src/{mount.rs, lib.rs}` | `mount::tests::point_with_non_finite_coordinate_is_a_mount_error` (oracle: spec ADR-0019) | {B1} |
| {B5} | `rumi-materials` README: `lookup` is "exact, case-sensitive" ([#241]); `11-quirks.md` gains the MIL-HDBK-5J vector-path entry ([#236]): absorbs of row K, no outcome | the smaller fix of each issue, keeping [#201]'s approved exact match; considered `eq_ignore_ascii_case` (reverses [#201]'s approval, the user's) | `crates/rumi-materials/README.md`, `agent_docs/knowledge/11-quirks.md` | none: docs only | {B1} |
| {B6} | Unskip O3 | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-validate/tests/broken_meshes.rs`, `crates/rumi-structural/tests/constrained_bar.rs` | O3 | {B2}, {B3}, {B4}, {B5} |

### M3: CalculiX agrees GitHub: `P472 M3: CalculiX agrees`

Demo: `cargo test -p rumi-ccx --test cross_check -- --nocapture` prints, for the bar and the triplet, the node
count, max |ΔT| and the relative L2 displacement difference beside their tolerances, and the two run directories
(rumi's and CalculiX's `job.inp` and `job.dat`). Proves: O4, O5.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| {C1} | The CalculiX oracle: `agent_docs/oracles/calculix.md` (protocol v1: a `rumi-jobs` run of tool `calculix` at the pin; `ccx` prints the pin or the client errors naming the README; the client writes `job.inp`, runs `ccx -i job` in the run directory, reads `job.dat`); `tools/oracle-calculix/README.md` (the install route the user chose on the escalation, the pin 2.23, `PATH`, fail-never-skip); `rumi-core::tolerance` gains `TempTol`, `RelTol`, `XCHECK_T` and `XCHECK_U_REL` with their justification (Constraints) | a protocol doc and a tool README mirroring `gmsh.md` and `tools/oracle-gmsh` because ADR-0004 and ADR-0016 put GPL tools behind that subprocess boundary and the Gmsh oracle is the repo's working pattern; considered `.frd` output (a binary-or-ASCII block format whose layout the manual documents at length, for fields `.dat`'s `*NODE PRINT` gives as plain columns) | `agent_docs/oracles/calculix.md`, `tools/oracle-calculix/README.md`, `crates/rumi-core/src/tolerance.rs` | `rumi-core` `tolerance::tests::xcheck_tolerances_are_positive` (oracle: property) | {A10} |
| {C2} | New crate `rumi-ccx`: `CcxRun`, `run_thermal(&VolumeMesh, &ThermalCase, runs_root)` and `run_static(&VolumeMesh, &StaticCase, runs_root)`, both `Error::NotImplemented` until C5; O4 and O5 written skipped citing C6, each running rumi and `rumi-ccx` on the mesh rumi's run read | forced (`workflow.md`, TDD: the first item writes the acceptance tests skipped, and the API they call exists first); a new crate because `rumi-ccx` is a client of a tool, as `rumi-mesh-gmsh` is, and a solver crate must not depend on its own oracle; considered the tests inside `rumi-structural` with the writer under `tests/common` (test-only code no other row could reuse, and E8's tools want the cross-check as a command) | `Cargo.toml` (`members`), `crates/rumi-ccx/{Cargo.toml, src/lib.rs, README.md, tests/cross_check.rs}` | O4, O5 (skipped) | {C1} |
| {C3} | `inp::write`: nodes, `C3D4` or `C3D10` elements in CalculiX's node order (manual), one `ELSET` and `*SOLID SECTION` per region, `*MATERIAL` blocks (`*ELASTIC`, `*EXPANSION` with `ZERO` at t_ref, `*CONDUCTIVITY`), `NSET`s for fixed temperatures, rollers and point mounts (ADR-0019's eliminated components as `*BOUNDARY`), `*FILM` on a convection tag's faces by the manual's face numbering, `*DLOAD` `GRAV`, `*TEMPERATURE` per node, and a `*STEP` with `*HEAT TRANSFER, STEADY STATE` or `*STATIC` and `*NODE PRINT` of `NT` or `U` | one writer because both steps share the mesh, set and material blocks; considered one writer per analysis (the shared blocks twice) | `crates/rumi-ccx/src/{inp.rs, lib.rs}` | `inp::tests::one_tet10_card_order` (oracle: spec CalculiX 2.23 manual, C3D10 node numbering), `inp::tests::film_face_numbers` (oracle: spec, the manual's tetrahedron face table) | {C2} |
| {C4} | `dat::read`: the `*NODE PRINT` blocks of `job.dat` into per-node `NT` or `U` by node id; a missing node, a repeated node or a non-finite value is an error naming it | a column reader because `.dat` blocks are whitespace columns under a header line the manual shows; considered `.frd` (Non-goals) | `crates/rumi-ccx/src/{dat.rs, lib.rs}` | `dat::tests::reads_displacement_block` (oracle: spec, the manual's `*NODE PRINT` output format), `dat::tests::missing_node_is_an_error` | {C2} |
| {C5} | `run_thermal` and `run_static`: create the `rumi-jobs` run, check `ccx`'s version against the pin, write, run, read; a non-zero exit or a `*ERROR` line in stdout is `Error::CcxFailed` with its tail; the README's usage section | forced (ADR-0010: every tool result through `rumi-jobs`; ADR-0004: a subprocess exchanging files); the version check as `rumi-mesh-gmsh`'s `GMSH_VERSION`; considered trusting `PATH` (a silent oracle change on upgrade) | `crates/rumi-ccx/src/lib.rs`, `crates/rumi-ccx/README.md` | `tests::one_tet4_under_fixed_temperatures` (oracle: closed-form, a linear T between two fixed faces is exact on Tet4) | {C3}, {C4} |
| {C6} | Unskip O4 and O5; time each in debug | forced (`workflow.md`, TDD: the last item unskips them); over 30 s is a CR (a coarser mesh or `[profile.test]`, Non-goals) | `crates/rumi-ccx/tests/cross_check.rs` | O4, O5 | {C5} |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| Gmsh's 10-node tet and 6-node triangle node orders differ from VTK's | wrong mid-edge nodes: a wrong stiffness that still solves | A3 maps both orders from their manuals; A4's midpoint property fails on a swap; A6's exact quadratic column fails on a wrong element |
| A curved Tet10 at a coarse size has a non-positive Jacobian at a quadrature point (the sphere) | a solve on a wrong element | A6 fails it as `Singular` naming the tet; A4's sphere test runs `open_mesh`; if Gmsh's curved tets fail, A4 stops with a CR (`Mesh.HighOrderOptimize`, checked in the manual) |
| O1 misses `CANTILEVER_TIP_REL` (clamp end effect or discretisation larger than assumed) | M1 cannot be accepted | A10 stops with a CR: refine to 2 mm, or the tolerance through an ADR (the user's) |
| Tet10 debug solves are slow | the full gate grows | A10 times O1 and O2; over 30 s each is a CR to a coarser O2 mesh |
| The literal sweep misses a `VolumeMesh` literal behind a `cfg` | the gate is red | `cargo test --workspace --all-targets` and `cargo clippy --all-targets` in A3's gate |
| CalculiX disagrees beyond round-off (a writer bug, or a CalculiX default such as its film or expansion conventions) | O4 or O5 cannot be accepted | C3's one-element tests pin the cards against the manual; C6 stops with a CR naming the larger measure, never a loosened tolerance |
| The conda-forge binary is unavailable or broken on a Mac | M3 blocked | ADR-0016's fallback, Elmer, by CR (the user's) |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-12 headless: drafted from row K, its absorbs and the code; scope inside the row decided (row: Choose, add or reorder rows, milestone acceptance within the plan): [#466], [#302], [#94] and [#226] related (reasons in Existing issues); Tet10 conduction, export mid-edge nodes and Gauss-point stress to Non-goals.
- 2026-10-12 plan critic (fable): applied findings 1 (A5 merged into A6: kernels with no caller fail `dead_code`), 2 (`mesh.py` is hashed, so A4 re-ids every mesh run), 3 (Keast rules from the paper's table), 4 (`rumi_mesh_gmsh::Error::NotImplemented`), 6 (O1's mean runs over every node on z = 100 mm), 8 (absorbs labelled), 9 (interior type 9 left out), 12 (READMEs, `UnsupportedElement` text, v5 comments), 14 (`VolumeMesh::face_nodes` in A3 instead of a `resolve` signature change; [#226] related), 15 (A6's Jacobian reason). Finding 7 applied as an escalation: the split of row K is the user's. Rejected 11 (a `rumi-validate::gen` Tet10 promotion): only `rumi-fem`'s unit tests promote a mesh, so a `#[cfg(test)]` helper beside `one_tet` serves them without a new module and dev-dependency.
- 2026-10-12 [#473] (user): whole
- 2026-10-12 headless: `whole` applied: [#37] absorbed as M3 (C1–C6, O4 and O5, `reference` CalculiX 2.23); the split row dropped; `[profile.test]` not changed, O5 at 2 mm and C6 times it (row: Choose, add or reorder rows, milestone acceptance within the plan). The CalculiX install route is the user's (adding a dependency), escalated; M3 goes to the plan critic with the answer applied.
- 2026-10-12 [#474] (user): conda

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
[#94]: https://github.com/ELEOptics/rumi/issues/94
