# Plan [#3227]: MPCs in the solvers

Status: done 2026-12-15
Branch: `plan/3227-mpcs-in-the-solvers` PR: the draft PR from this branch Depends on: plan [#3052] (row AR, merged 2026-12-14, PR [#3063]) Roadmap: `agent_docs/roadmap.md`, row AU
Course check: M1 — M1 is the first time the elimination runs inside rumi's production elastic solve and a structural run, on the tie whose miss AR measured; M2 repeats the same shape for conduction and CalculiX. Switch signal: at M1's demo the tied Tet10 bar's uniform-strain miss at s = 5 mm differs from AR's 1.415e-4 by more than 10% (the production rows are not the spike's), or a no-tie elastic solve differs from today's by any bit, or M1 passes 18 items (twice its 9)

## Problem

R9 (hex lenses tied to a tet barrel, row AX) and R10 (bolt pretension, row AV) both need linear multi-point
constraints, and rumi's solvers still have none: ADR-0019 eliminates single components only. Row AR's spike
(plan [#3052]) proved elimination on a scratch patch, and the user accepted ADR-0079 (linear MPCs by elimination:
`u_s = Σ c_i u_i + c_g g + b`, the node-to-face tie, the gap dof `g`) on [#3122]. AU builds it for real: the
elimination in `rumi-fem`'s elastic and conduction solves, a tie of two tagged faces in `rumi-structural` and
`rumi-thermal`, and `*EQUATION` and `*TIE` in `rumi-ccx`, so AX and AV can start.

## Ground truth (2026-12-14, `97ec6d64`, MacMini1)

| Where | Today | So the plan |
| -- | -- | -- |
| `rumi_fem::solve_system` (`crates/rumi-fem/src/elastic.rs:522`) | the one elastic hub: the isotropic and bonded solves and `general.rs:166` reach it; `prescribed` per dof, one `eq` map numbering free dofs, triplets of each element's lower triangle, the `(None, Some(u))` arm (`:604`) moving fixed columns to the right-hand side, `sp_cholesky`; `reactions_bonded` and `residual` (`:498`, `:727`) give `K u − f` per prescribed dof | the slave dofs leave `eq` and their rows scatter through `T` (`K_r = TᵀKT`, `f_r = Tᵀ(f − K u₀)`) here; a slave's residual moves to its masters (`r_i += c_i r_s`) so a prescribed master's reaction stays right; new pub entries take rows, the existing ones pass none |
| `rumi_fem::assemble_system` (`crates/rumi-fem/src/assemble.rs:263`), `Boundary` (`pub(crate)`, `:230`; literals at `:168`, `:212`, `transient.rs:80`) | the one conduction hub (steady, general, joined, transient); scalar dof; a Tet10 mesh solved on its corners, mid-edge nodes averaged after (ADR-0024); per-tag `reaction` heat flows | the same elimination on one dof per node, `rows` a `Boundary` field, every literal passing none; slave rows only on corner nodes; a pub `solve_conduction_constrained` |
| `agent_docs/plans/3052-mpc-spike/mpc.patch` | the spike's prototype: `mpc.rs` (209 lines: `MpcRow`, `Reduced`, `solve_reduced` on generic element lists), `solve_elastic_mpc`, `solve_conduction_mpc` beside the merged solves, refusals reusing `Error::Singular`; `rumi-ccx` `pub fn run_deck` | the shape to port, folded into the hubs instead of beside them; refusals get their own variant (`rumi_fem::Error` is `#[non_exhaustive]`) |
| `ar_probe.rs` (same folder) | `tied()`: two Gmsh blocks meshed apart and merged with `boundary` cleared (`:473`), `plane_tris`, `project` (its own `orient2d`: `rumi-predicates` has `orient3d` and `insphere` only) | the projection goes through `rumi_predicates::orient3d` with an apex off the face's plane, as ADR-0079 allows (its public API, Core, unchanged); `rumi-predicates` moves from `rumi-fem`'s dev-dependencies to its dependencies (downward, `README.md`'s layers); a merge that keeps both blocks' tags and regions is new |
| `rumi_structural::run_static` (`crates/rumi-structural/src/lib.rs:290`), `StaticOptions` (`:84`) | reads a thermal run with exactly one upstream mesh run (`mesh_run_of`); `options.mesh` takes a caller's mesh (not compared); General materials go through `solve_elastic_general_bonded` | a `ties` field (empty by default), run input `ties` only when not empty, so every existing run id holds; ties with `general` refused `NotImplemented` |
| `rumi-thermal` (`crates/rumi-thermal/src/lib.rs`) | one function per input set (`run_steady_on_mesh_joined` the widest); `SteadyLoads` has no `Default` and many literals (`:261`); tensors go through `solve_conduction_general_joined` (`:948`) | one more function, `run_steady_on_mesh_tied`; ties with tensors refused `NotImplemented`; transient takes no tie |
| `rumi-ccx` (`crates/rumi-ccx/src/inp.rs`, `Model` `:22`; `lib.rs` `run_job` private `:218`) | `run_static*`/`run_thermal*` build their `Model` inside; no `*EQUATION`, `*SURFACE`, `*TIE`; `finite` closures in three places ([#3177], [#565]); `rumi-fem` a dev-dependency | `Model` gains equations and ties; pub `run_static_tied` and `run_thermal_tied`; `rumi-fem` to dependencies; one module-level `finite` |
| `rumi-core::tolerance` | `XCHECK_U_REL` 1e-5, `XCHECK_T` 1e-3 K; no tie bound and no solve round-off bound | two constants (Core, listed below) |
| ADR numbers | two accepted files carry 0075: `0075-linear-mpcs-by-elimination.md` (ADR-0060 until [#3123]) and `0075-step6-circumcentre-on-a-side-is-in-the-face.md` (lane-5); 0078 is taken on lane-10 | the MPC one is renumbered: the step-6 one is cited from `rumi-mesh-surf/src/refine.rs`, spec E4-05 and ADR-0076, on files the user's lanes edit; the MPC one only from its knowledge note, `zensical.toml` and done plan [#3052] |

## Outcomes

Oracle: `closed-form` a uniform strain and a linear temperature (exact on the bar; AR's measurement the bound) and
two springs; `reference` CalculiX 2.23 through the subprocess (`*EQUATION` with rumi's rows, `*TIE` with its own
projection); `spec` ADR-0079's refusal rule; `property` no-tie runs unchanged.

The tied two-block bar: 10 x 10 x 100 mm as block A (z 0..50, Gmsh at size `s`) and block B (z 50..100, Gmsh at
`0.6 s`), each meshed alone from `fixtures/tie/` and merged by `rumi_mesh::merge` into one mesh, so their z = 50 faces
do not match; B's z = 50 face (the finer) is the slave, A's the master. The mesh run id given to the thermal run is
A's; each test has its own runs root. `s` = 5 mm unless a row says otherwise. Steel-like E 200 GPa, ν 0.3, k 50
W/(m·K), as AR.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A tied Tet10 bar under a uniform strain gives that strain through `rumi_structural::run_static` | given the tied bar as Tet10, a thermal run by `run_steady_on_mesh` holding z = 0 and z = 100 at `t_ref` (each block fixed, so no thermal tie is needed), z = 0 held axially, z = 100 moved 0.01 mm axially, 3-2-1 lateral points, `options.mesh` the merged mesh and `StaticOptions::ties` naming B's z = 50 tag onto A's, when `run_static` runs, then the relative L2 difference of nodal displacement from `u_z = 1e-4 z`, `u_x,y = −ν 1e-4 (x − x₀, y − y₀)` is at most `TIE_COLLOCATION_REL` | `closed-form` uniform strain; bound from AR's 1.415e-4 at s = 5 ([#3058]) | `crates/rumi-structural/tests/tied_bar.rs::tied_bar_carries_a_uniform_strain` |
| O2 | A tied bar gives a linear temperature through `rumi_thermal::run_steady_on_mesh_tied`, on Tet4 and on Tet10, and that run feeds a tied static run | given the tied bar as Tet4 and as Tet10, 300 K on z = 0 and 400 K on z = 100, sides adiabatic, the same tie, when the run runs, then the relative L2 difference of nodal T from `300 + z` K is at most `TIE_COLLOCATION_REL` and `reactions.json` sums to zero within `MPC_ROUND_OFF_REL` of the heat flow; and the Tet10 run as upstream of O1's static run (thermal strain on, free lateral expansion) gives `ε = α (T − t_ref)` within `TIE_COLLOCATION_REL` | `closed-form` linear temperature (AR's 3.72e-5 on Tet4, [#3058]) and free thermal expansion | `crates/rumi-thermal/tests/tied_bar.rs::{tied_bar_carries_a_linear_temperature, tied_tet10_bar}`, `crates/rumi-structural/tests/tied_bar.rs::tied_thermal_feeds_tied_static` |
| O3 | The tie matches CalculiX: on the same rows to the cross-check tolerances, and against CalculiX's own `*TIE` within the tie's own change under a halving | given O1's bar under O1's load and under a lateral body force 1e6 N/m³ with z = 0 clamped (AR's load (c)), and O2's Tet4 bar, when `rumi_ccx::run_static_tied` / `run_thermal_tied` run the same model with `*EQUATION` cards written from rumi's rows, then displacement differs by at most `XCHECK_U_REL` (relative L2) and temperature by at most `XCHECK_T` (max); and when they run `*TIE, ADJUST=NO` between the same tags at s = 2.5 mm, then under load (c) the free-end face's mean `u_x` differs from rumi's by at most rumi's own change of that mean between s = 5 and 2.5 mm (ADR-0079, Consequences) | `reference` CalculiX 2.23 `*EQUATION`, `*TIE` | `crates/rumi-ccx/tests/tie.rs::{equation_rows_match_structural, equation_rows_match_thermal, tie_card_within_the_halving}` |
| O4 | A node constrained twice fails naming both constraints | given the tied bar, when a `Mount::Face` holds the slave tag (or a `Mount::Point` sits on a slave node), then `run_static` is `Error::Failed { what: "tie" }` whose detail names the mount and the tie (`slave node <i> of tie <slave>→<master> is also held by mount <name>`); when two ties share a slave node, it names both ties; when a slave node lies on no master triangle, it names the node and the tie; given O2's bar with a fixed temperature on the slave tag, the thermal run is refused naming the fixed face and the tie | `spec` ADR-0079, Decision ("refused naming both rows") | `crates/rumi-structural/tests/tied_bar.rs::a_node_constrained_twice_names_both`, `crates/rumi-thermal/tests/tied_bar.rs::a_fixed_slave_names_both` |
| O5 | The rows are exact where the answer is exact, and runs without a tie are unchanged | given two springs tied by one row, and two springs across a gap row with a force on `g` (AR's hand checks, [#3057]), then the reduced solve matches the hand solution within `MPC_ROUND_OFF_REL`; given two tets sharing a face, split and tied by `N = 1` rows (one with a prescribed non-zero master), then the elastic and conduction solves equal the shared-node solve within `MPC_ROUND_OFF_REL`, reactions included; given any existing run with no tie, its run id and outputs are today's (ADR-0019's `face_mounts.rs`, `kinematic_mount.rs`, `constrained_bar.rs` and every pinned run id pass unchanged), and each hub with no row returns today's vector to the bit | `closed-form` springs; `property` matching meshes and no rows | `rumi-fem` `mpc::tests::{tied_springs, gap_springs}`, `elastic::tests::{no_rows_is_today_to_the_bit, split_tets_tied_equal_shared}`, `assemble::tests::{no_rows_is_today_to_the_bit, split_tets_tied_equal_shared}`, the existing tests |

## Non-goals

- Ties in the `rumi` CLI and MCP requests: the only tied mesh is AX's, whose mesh run writes it; AX adds the request field with its mesher (next plan, row AX). AU's tied meshes enter through the `*_on_mesh` APIs, the caller's contract as today.
- Ties with general materials (`StaticOptions::general`), conductivity tensors, or a transient thermal run: refused `Error::NotImplemented` naming the row that needs them; the hubs carry the rows, so it is one wiring item when one does.
- A quad master face (a hex or wedge side as master): refused `Error::NotImplemented` naming row AX; hexes and wedges in the mesh and quad slave faces work (a slave is a node).
- The pretension section (cut-face node duplication, `F` on `g`, `*PRE-TENSION SECTION`): row AV. AU builds the gap dof `g` in the rows and tests it on the springs (O5); a row with `b` ≠ 0 or `g` is refused by the `*EQUATION` writer until AV.
- A mortar row builder, Lagrange multipliers, penalties, pyramids: rejected by the user on [#3122].
- A projection search distance or curved/gapped interfaces: ADR-0079 rules them out; a slave node off every master triangle by more than `COINCIDENT` is refused.
- The kill row's CalculiX hex-tet band (AR's O4, undecided): AX's R9 comparison.
- [#3012]'s flat per-cell arrays: a timing change no outcome asks for, with no test; left open for a row that measures it.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#3125] ADR-0075 does not record its former number | absorb | M1, the renumber item |
| [#3177] `inp.rs`: one module-level `finite()` | absorb | M2, the `*EQUATION` item (it edits `inp.rs`) |
| [#565] `inp.rs`: two copies of the finite check | absorb | with [#3177], same item |
| [#3027] elastic: drop triplets once `k_ff` is built | absorb | M1, the elastic hub item (it rewrites that scatter) |
| [#3028] elastic tests: `solve_unloaded` reuses aluminium's material | absorb | M1, the elastic hub item (its tests sit beside) |
| [#3034] `calculix.md`: `C3D6` rule cited from the 2.20 manual | absorb | M2, the oracle protocol item (it edits `calculix.md`) |
| [#3012] conduction: two heap allocations per tet | related | the row names it, but its fix is a measured timing change with no test and no outcome here (critic, 2026-12-14); left open |
| [#542], [#567] `rumi-ccx` doc nits | related | not in the row's list; left open |

## Constraints and assumptions

- ADR-0079 as accepted: elimination in the scatter, K_r SPD, `sp_cholesky` unchanged; node-to-face collocation tie, slave = the side the caller names (the finer, by the caller's choice); `u_s = Σ N_i(ξ) u_i` with the solve's face (structural Tet10: Tri6; Tet4, and every conduction solve: Tri3 on corners, ADR-0024).
- The tie is not held to a closed form to 1e-9 (ADR-0079, Consequences): `TIE_COLLOCATION_REL`, relative, 2e-4 = AR's largest miss on this bar (1.415e-4, structural, s = 5 mm, [#3058]) times about 1.4: a bound on this collocation tie on this bar at s = 5 mm, not a solver tolerance. `MPC_ROUND_OFF_REL`, relative, 1e-12: AR's hand checks and residuals sat at 7.6e-16 to 1e-14 ([#3057], [#3058]).
- Assumption: the production rows reproduce the spike's numbers on the same meshes (Gmsh 4.15.2, the pinned venv; `ccx` 2.23). A miss outside the course check's 10% is a CR.
- A slave node that coincides with a master node gets `N = 1` on it (no special case).
- Thermal rows are built on corner nodes only; a Tet10 slave face's mid-edge nodes take their edge's mean as today (ADR-0024).
- Tests run with the Gmsh venv on `PATH` (`CLAUDE.md`) and, for `rumi-ccx`, the pinned `ccx`; the s = 2.5 mm Tet10 runs are timed in their item, and a run over a minute in a debug build is reported on its issue.

## Decisions

- Relies on ADR-0079 (accepted; ADR-0075 until [#3228]), ADR-0019 (mounts), ADR-0016 (faer Cholesky, CalculiX oracle), ADR-0024 (conduction on Tet4 corners), ADR-0074 (`StaticOptions`), ADR-0007 (exact predicates: the point-in-triangle decision goes through `orient3d`).
- No new ADR: every choice with a real alternative was decided in ADR-0079.
- Core changes, approved with this plan:
  - `agent_docs/adr/`: `0075-linear-mpcs-by-elimination.md` renamed to the next number free on main and on the open branches (0079 at planning), its Status line recording ADR-0060 and ADR-0075 ([#3125]); its `dev_docs/adr/` symlink and `zensical.toml` nav line follow. Nothing else in it changes.
  - `rumi-core::tolerance`: `TIE_COLLOCATION_REL` and `MPC_ROUND_OFF_REL` added (justifications above).
  - `agent_docs/oracles/calculix.md` (oracle protocol): `*EQUATION` (structural dofs 1–3, temperature dof 11), `*SURFACE` from tet faces and `*TIE, ADJUST=NO`, from AR's probe ([#3056]) and the 2.23 manual; `run_static_tied` / `run_thermal_tied`; `C3D6`'s rule cited from the 2.23 manual ([#3034]).
  - Public APIs phos-core or phos consume, additive only: `StaticOptions::ties` (a new field of a `Default` struct: a literal without `..Default::default()` needs one more field; the structural item reads phos-core's use and files a follow-up there if one breaks), `rumi_fem::{Tie, Constraint, tie_rows, solve_elastic_constrained, solve_conduction_constrained}`, a `rumi_fem::Error` variant (`#[non_exhaustive]`), `rumi_mesh::merge`, `rumi_thermal::run_steady_on_mesh_tied`, `rumi_ccx::{run_static_tied, run_thermal_tied}`.

## Milestones

### M1: a tied Tet10 bar through `run_static` ✅ done 2026-12-14 GitHub: `P3227 M1: a tied Tet10 bar through run_static`

Demo: `export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"; cargo test -p rumi-structural --test tied_bar -- --nocapture`
prints the slave count, the miss against the uniform strain beside `TIE_COLLOCATION_REL` (expected near AR's 1.415e-4), and the
refusal texts. Proves: O1, O4 (structural), O5 (elastic)

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#3228] | ADR-0075 (MPCs) renumbered, recording its former numbers ([#3125]) | renumber the MPC file because the step-6 file is cited from `rumi-mesh-surf` code, spec E4-05 and ADR-0076 on the user's lane files, the MPC one only from docs this plan owns; considered noting the clash in the Status line only (keeps two ADR-0075s, which [#3125]'s reader trips on). The number: next free on main and on every open branch (`git ls-tree`) at the time | `agent_docs/adr/0075-linear-mpcs-by-elimination.md` → `00NN-…`, its `dev_docs/adr/` symlink, `zensical.toml`, `agent_docs/knowledge/15-mpc-ties-and-pretension.md` | the docs site build in the full gate |  |
| [#3229] | Fixture: the two blocks of the tied bar | two committed STEPs from a committed Gmsh script with the `FILE_NAME` timestamp pinned (as `fixtures/README.md`'s precedent), because AR's bound was measured on Gmsh meshes of exactly these blocks; considered one block meshed twice and shifted in the merge (one STEP fewer, but B's mesh would differ from AR's, and the course check compares with AR's number); `fixtures/tie/`, not `fixtures/step/`, because the STEP corpus tests read every file there with its `.mass.json`. Invocation: `tools/oracle-gmsh/.venv/bin/python3 -I fixtures/tie/blocks.py fixtures/tie` rewrites both byte-identically | `fixtures/tie/blocks.py`, `fixtures/tie/block_a.step`, `fixtures/tie/block_b.step`, `fixtures/README.md` | the regeneration's SHA-256, recorded in `fixtures/README.md` |  |
| [#3230] | `rumi_mesh::merge`: two meshes as one | `merge(a, b) -> VolumeMesh` appending `b`'s nodes, cells, regions and tags after `a`'s (a tag or region name in both is `Error` naming it), because three test crates and AX need it and the spike's merge dropped the tags; considered a copy in each `tests/common` (three copies, and AX's a fourth) | `crates/rumi-mesh/src/lib.rs` (or a new `merge.rs`), `crates/rumi-mesh/README.md` | `merge::tests`: two one-tet meshes merge to 8 nodes, both tags and regions, the second's ids offset; a shared tag name refused |  |
| [#3231] | M1 acceptance tests, skipped; the two tolerances | forced (`workflow.md`, TDD: the first item writes them skipped); the constants here because the tests name them; considered `XCHECK_U_REL` as the tie bound (1e-5: below the tie's measured 1.4e-4, red by design) | `crates/rumi-structural/tests/tied_bar.rs`, `crates/rumi-core/src/tolerance.rs` | `tied_bar.rs` (ignored, `#[ignore = "#<issue>: …"]`); tolerance's own test | [#3229], [#3230] |
| [#3232] | Constraint rows, their checks and the reduced scatter in `rumi-fem` | `mpc.rs` owns a `Constraint` row (`slave: (node, component)`, `terms`, optional `gap: (index, f64)`, `b`) and the one scatter both hubs call (an element's lower triangle into `K_r`, `f_r` through each slave's terms), ported from `mpc.patch`, tested on generic element lists (the springs) with a dense solve, because ADR-0079 asks one reduced scatter for both solves; considered a `slave_of` map applied row-wise inside each hub (smaller, but two copies of the scatter to keep equal). Refusals: `Error::Constraint { first, second }` naming both rows (a slave fixed, a slave of two rows, a slave that is a master), not `Error::Singular`'s hint | `crates/rumi-fem/src/mpc.rs`, `crates/rumi-fem/src/lib.rs` (module, variant, exports) | `mpc::tests::{tied_springs, gap_springs}` within `MPC_ROUND_OFF_REL` of the hand solutions; each refusal's text names both rows | [#3231] |
| [#3233] | Elastic hub takes rows; [#3027], [#3028] | `solve_system` takes `rows` and `gap_force`, uses `mpc.rs`'s scatter, moves each slave's residual to its masters in `residual`, and `general.rs`'s call passes none; pub `solve_elastic_constrained` (`solve_elastic_bonded`'s inputs plus rows) with `solve_elastic_bonded` calling it with none; because every elastic solve reaches `solve_system`; considered rows in `ElasticOptions` (ruled out: it is `Copy + Eq`, `elastic.rs:259`). `drop(triplets)` after `k_ff` ([#3027]); `aluminium` per cell ([#3028]) | `crates/rumi-fem/src/elastic.rs`, `crates/rumi-fem/src/general.rs`, `crates/rumi-fem/README.md` | `elastic::tests::{no_rows_is_today_to_the_bit, split_tets_tied_equal_shared}` (one master prescribed non-zero, reactions compared), a gap row with a force on `g` | [#3232] |
| [#3234] | Tie rows from two face tags | `tie_rows(mesh, tie, Interp::{Tri6, Tri3})`: each slave node (corners, plus mid-edge nodes for Tri6) projected onto the master tag's triangles, point in triangle by `orient3d` against an apex off the face (ADR-0079, ADR-0007), the face's `N_i(ξ)` as terms; refused: a slave off every master triangle by more than `COINCIDENT` (node, tie), a master tag with quads (`NotImplemented`, row AX), a node on both tags; because the structural and thermal runs and the `rumi-ccx` test need identical rows; considered building them in `rumi-structural` (thermal and the CalculiX test would copy them); considered an `orient2d` in `rumi-predicates` (Core, and the ADR allows the apex) | `crates/rumi-fem/src/tie.rs`, `crates/rumi-fem/Cargo.toml` (`rumi-predicates` to dependencies) | `tie::tests`: on a Tri6 and a Tri3 the rows of slave nodes at known points reproduce every linear field within `MPC_ROUND_OFF_REL` and their weights sum to 1; a slave on a master vertex gets one term 1; each refusal's text | [#3232] |
| [#3235] | `StaticOptions::ties` in `run_static` | `ties: &[Tie]` (`Tie { slave, master }`, tag names) in ADR-0074's options struct, rows built on the run's mesh and passed to `solve_elastic_constrained`, run input `ties` only when not empty, because ADR-0074 made the options struct the one place a static input grows; considered a `run_static_tied` function (the pattern ADR-0074 retired). A mount or roller component on a slave dof is `Error::Failed { what: "tie" }` naming the mount and the tie, a row clash between two ties names both ties (the run maps `Error::Constraint`'s rows to their ties), before the solve; ties with `general` refused `NotImplemented`. phos-core's `StaticOptions` literals read, a follow-up filed there if one breaks | `crates/rumi-structural/src/lib.rs`, `crates/rumi-structural/README.md` | inline: `ties: &[]` writes no `ties` input and the same run id; each refusal's text; `tied_bar.rs` run by name with `--ignored` in the issue | [#3233], [#3234] |
| [#3247] | Roadmap Facts: the MPC ADR is ADR-0079 (CR [#3246]) | replace the row AR Facts sentence that says two ADRs carry 0075 because it states the present and [#3228] changed it; considered leaving it to `/roadmap` (the Facts paragraph would mislead AX and AV's planners until then). Dated Change log entries and done plans stay: records, true when written | `agent_docs/roadmap.md` | docs site build in the gate |  |
| #3250 | Tie refusals without a row prefix; README template (review M1 r1, findings 1, 2) | map a `tie_rows` `Error::Constraint` to `failed("tie", detail)` in `tie_constraints` because its row index names no row the user gave; considered giving `tie_rows` a tie-level variant (a second Error variant for one message) | `crates/rumi-structural/src/lib.rs`, `crates/rumi-structural/README.md` | inline: an off-master tie's detail starts `tie ` with no `constraint row` | |
| #3251 | `merge` refuses `regions` not one per cell (review M1 r1, finding 3) | refuse `Error::Failed { what: "merge" }` naming the mesh and both counts because the `.min(len)` clamps misalign silently; considered leaving it to the consumers' checks (they fail later under another name) | `crates/rumi-mesh/src/merge.rs`, `crates/rumi-mesh/README.md` | `merge::tests::regions_not_one_per_cell_is_refused` | |
| #3253 | Structural README: the slave-held refusal for rollers (review M1 r2, finding 1) | quote the holder as the code builds it, `mount <name or index> or roller <index>`, because the README is the run's contract for its texts; considered leaving rollers implicit (the reviewer's gap) | `crates/rumi-structural/README.md` | docs build in the gate | |
| #3254 | `run_static` rustdoc: the slave-held refusal as printed (review M1 r3, finding 1) | quote the holder as the code builds it, as #3253 did for the README, because the rustdoc is the API's contract for its texts; considered leaving it (two descriptions of one text that disagree) | `crates/rumi-structural/src/lib.rs` (doc line) | rustdoc in the gate | |
| [#3236] | Unskip M1 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them); the local `Tie` stand-in swapped for `rumi_structural::Tie` and the ties passed; O4's two-ties and off-master cases added here, because they need #3235's API to compile | `crates/rumi-structural/tests/tied_bar.rs` | `tied_bar.rs` green, with O4's two added cases | [#3228], [#3229], [#3230], [#3231], [#3232], [#3233], [#3234], [#3235] |

### M2: the tie in conduction and against CalculiX ✅ done 2026-12-15 GitHub: `P3227 M2: the tie in conduction and against CalculiX`

Demo: with the Gmsh `PATH` and the pinned `ccx`, `cargo test -p rumi-thermal --test tied_bar -- --nocapture` and
`cargo test -p rumi-ccx --test tie -- --nocapture` print the linear-temperature miss (Tet4, Tet10) and, per load and size,
rumi against `*EQUATION` and `*TIE` beside their bounds. Proves: O2, O3, O4 (thermal), O5 (conduction)

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#3237] | M2 acceptance tests, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-thermal/tests/tied_bar.rs`, `crates/rumi-ccx/tests/tie.rs` (and O2's chained case in `crates/rumi-structural/tests/tied_bar.rs`) | ignored | [#3236] |
| [#3238] | Conduction hub takes rows | `rows` a `Boundary` field (every literal, `assemble.rs:168`, `:212`, `transient.rs:80`, passing none), slaves leave `eq` and scatter through `mpc.rs`, each slave's heat residual moved to its masters in the per-tag reactions; pub `solve_conduction_constrained` (`solve_conduction_joined`'s inputs plus rows); because steady, general, joined and transient conduction all reach `assemble_system`; considered a separate `solve_conduction_mpc` (the spike's: a second scatter) | `crates/rumi-fem/src/assemble.rs`, `crates/rumi-fem/src/transient.rs`, `crates/rumi-fem/README.md` | `assemble::tests::{no_rows_is_today_to_the_bit, split_tets_tied_equal_shared}` (a prescribed master, reactions compared) | [#3237] |
| [#3252] | `Reduction::map` deleted | `map` has no caller: the conduction hub reads a slave's masters from `rows`, because `map` folds a prescribed master into `u0` and its reaction node would be lost (#3238); so delete it and its `expect`; considered keeping it with a new reason (dead code kept for no caller) | `crates/rumi-fem/src/mpc.rs` | the existing `mpc::tests` stay green; `cargo clippy -p rumi-fem -D warnings` | [#3238] |
| [#3239] | `run_steady_on_mesh_tied` in `rumi-thermal` | `run_steady_on_mesh_tied(mesh, mesh_run, loads, export, tensors, joints, ties, runs_root)`, the joined run plus ties (Tri3 rows on corners), run input `ties` only when not empty, because each thermal input set has been one more function and the existing ones keep their ids; considered a `ties` field on `SteadyLoads` (no `Default`, many literals to touch, `lib.rs:261`). A fixed face or plane on a slave node is `Error::Failed { what: "tie" }` naming both; ties with tensors refused `NotImplemented` | `crates/rumi-thermal/src/lib.rs`, `crates/rumi-thermal/README.md`, `crates/rumi-fem/src/lib.rs` (re-export `solve_conduction_constrained`) | inline: no ties gives the joined run's id and no `ties` input; the refusal's text; `tied_bar.rs` run by name with `--ignored` | [#3238] |
| [#3240] | `*EQUATION` cards from rows; [#3177], [#565] | `Model::equations: Vec<Constraint>` written after the element cards as `*EQUATION` (structural dofs 1–3, temperature dof 11; the slave term first, coefficient 1, then `−c_i`; a row with `b` ≠ 0 or a gap refused `NotImplemented`, AV's), because O3 compares the same rows; considered writing `*TIE` only (it projects on its own, so it cannot separate a solve error from a row error). One module-level `finite` ([#3177], [#565]). `rumi-fem` from dev-dependencies to dependencies (for `Constraint`, CR [#3256]) | `crates/rumi-ccx/src/inp.rs`, `crates/rumi-ccx/README.md`, `crates/rumi-ccx/Cargo.toml` | `inp::tests::equation_cards` (a two-row model's text against the 2.23 manual's `*EQUATION` form, [#3056]); `non_finite_material_is_a_model_error`, `static_step_block`, `film_face_numbers` unchanged | [#3237] |
| [#3241] | `*SURFACE` and `*TIE, ADJUST=NO` from two tags | `Model::ties` written as two element-face `*SURFACE`s (tet face labels as `*FILM` uses) and `*TIE, ADJUST=NO` (slave first), because `ADJUST=NO` keeps the slave nodes where rumi has them (\[#3056\]: the default moves them); considered the default `ADJUST` (moves nodes, so the meshes differ). A quad face refused as `*FILM` does | `crates/rumi-ccx/src/inp.rs`, `crates/rumi-ccx/README.md` | `inp::tests::tie_cards` | [#3240] |
| [#3242] | `run_static_tied`, `run_thermal_tied` in `rumi-ccx` | two pub entries: today's `run_static` / `run_thermal` model plus equations and ties, through the private `run_job`, because O3 must run a deck with the new cards and the existing entries build their `Model` inside; considered the spike's pub `run_deck` taking text (smaller, but every caller then splices cards by hand). | `crates/rumi-ccx/src/lib.rs` | inline: with no equation and no tie the deck equals `run_static`'s / `run_thermal`'s text | [#3241] |
| [#3258] | rumi-ccx README: the tied entries | stale-doc CR [#3257]: the README lists `run_static_tied` and `run_thermal_tied` beside the plain entries, because `CLAUDE.md` asks each crate README to list its entries and #3242's Files left it out; considered folding it into #3243 (an oracle doc, another file) | `crates/rumi-ccx/README.md` | docs site build | [#3242] |
| [#3243] | Oracle protocol: `*EQUATION`, `*TIE`; [#3034] | forced (`CLAUDE.md`, Core: the oracle protocols; `calculix.md` says rules come from the 2.23 manual or a probe). The cards' sections and pages from AR's reading (\[#3056\]: 7.56 p. 504, 7.133 p. 620, 7.129); `C3D6`'s rule re-cited from the 2.23 manual, fetched as documentation (ADR-0002) | `agent_docs/oracles/calculix.md` | docs site build | [#3242] |
| [#3244] | Unskip M2 acceptance tests; the production numbers recorded | forced (`workflow.md`, TDD: the last item unskips them); the misses and timings go in the knowledge note (`CLAUDE.md`, capture learning) | `crates/rumi-thermal/tests/tied_bar.rs`, `crates/rumi-ccx/tests/tie.rs`, `crates/rumi-structural/tests/tied_bar.rs`, `agent_docs/knowledge/15-mpc-ties-and-pretension.md` | all green | [#3237], [#3238], [#3239], [#3240], [#3241], [#3242], [#3243] |
| [#3263] | Tied thermal fixed flow: a slave's convective and flux share (CR [#3259]) | each fixed master's `fixed_flow` also subtracts `c · (convective + flux at the slave)` per row, because the hub moves the slave's whole residual onto the master while `Conduction` still reports its convective and flux parts at the slave; considered moving those entries in the hub (changes `Conduction`, which phos-core reads) | `crates/rumi-thermal/src/lib.rs` | inline `a_convective_slave_next_to_a_fixed_master_balances` | [#3244] |
| [#3264] | `tie.rs`: block B at 0.6 s (CR [#3260]) | `tied_bar` meshes B at `0.6 × master_size`, because O3's bar has the slave B finer and the halving refines both blocks; considered keeping B at 3 mm (slave coarser at s = 2.5, against the plan's constraint) | `crates/rumi-ccx/tests/tie.rs` | `tie.rs` green, 2.5 mm wall time reported | [#3244] |
| [#3265] | `inp.rs` docs: equation and tie blocks (CR [#3261]) | the module header and `write_model`'s doc list the new blocks and refusals, because both docs enumerate them; considered a README-only note (the rustdoc would stay wrong) | `crates/rumi-ccx/src/inp.rs` | rustdoc `-D warnings` | [#3244] |
| [#3266] | `write_films` through `tag_faces` (CR [#3262]) | `write_films` calls `tag_faces`, because #3241 split the helper and left the copy; considered leaving both (two copies of the quad and tag checks) | `crates/rumi-ccx/src/inp.rs` | `inp::tests` unchanged | [#3244] |
| [#3267] | Conduction rows: refuse a mid-edge node | `solve_conduction_constrained` refuses a row naming a mid-edge node with `Error::Constraint`, because mid-edge nodes enter `Reduction::new` as held at 0 K and a mid-edge master would fold in silently; considered allowing Tri6 rows in conduction (the Tet4 solve has no mid-edge equations) | `crates/rumi-fem/src/assemble.rs` | `assemble::tests::a_mid_edge_row_is_refused` | [#3244] |
| [#3268] | `*EQUATION`: refuse an out-of-range component | a term with component ≥ 3 (structural) or ≠ 0 (thermal) is `Error::Model`, because the writer maps `comp + 1` and 11 unchecked; considered clamping (a silently wrong deck) | `crates/rumi-ccx/src/inp.rs` | `inp::tests::equation_component_out_of_range_is_refused` | [#3244] |
| [#3270] | Knowledge note: ccx tie numbers at B = 0.6 s (CR [#3269]) | rerun `tie.rs` and record its numbers, because #3264 changed block B's mesh and the recorded ones predate it; considered dropping the rows (loses the measured margins) | `agent_docs/knowledge/15-mpc-ties-and-pretension.md` | `tie.rs` rerun | [#3264] |
| [#3271] | `solve_conduction_constrained` rustdoc: the mid-edge refusal names one row | the refusal gets its own clause, because the check returns `second: None` and the doc said "naming both rows"; considered leaving it (the doc would misstate the error) | `crates/rumi-fem/src/assemble.rs` | rustdoc `-D warnings` | [#3267] |
| [#3274] | rumi-fem rustdoc: one-row and two-row refusals (CR [#3273]) | the docs of `solve_conduction_constrained` and `Reduction::new` say which refusals name one row and which both, as `Reduction::new` returns them, because #3271 fixed only the mid-edge clause; considered fixing `assemble.rs` only (`mpc.rs` states the same error) | `crates/rumi-fem/src/assemble.rs`, `crates/rumi-fem/src/mpc.rs` | rustdoc `-D warnings` | [#3271] |
| [#3275] | Knowledge note: a fixed slave names one row | the note keeps #3057's record and adds the HEAD behaviour, because it is the record of a past check; considered rewriting the line (loses the record) | `agent_docs/knowledge/15-mpc-ties-and-pretension.md` | docs only | [#3271] |
| [#3277] | `Error::Constraint` rustdoc: the mid-edge refusal (CR [#3276]) | the variant's doc lists the mid-edge cause and when `second` is one row or two, because #3267 added a cause and #3274 updated only the two function docs; considered pointing to the function docs (the variant is what callers match on) | `crates/rumi-fem/src/lib.rs` | rustdoc `-D warnings` | [#3274] |
| [#3278] | `Reduction::new`: own slave as master names one row | a row naming its own slave dof as a master is `second: None` with its own detail, because `second: Some(r)` prints "rows r and r"; considered only documenting it | `crates/rumi-fem/src/mpc.rs` | `mpc::tests::a_row_taking_its_own_slave_as_master_names_one_row` | [#3274] |
| [#3292] | rumi-fem rustdoc: own slave as master is a one-row refusal | `Reduction::new`'s doc and the `Error::Constraint` variant doc add "or takes its own slave as a master" to the one-row causes, because #3278 added the cause and the variant doc is what callers match on; considered also editing the two solver docs (two more files for one clause) | `crates/rumi-fem/src/mpc.rs`, `crates/rumi-fem/src/lib.rs` | rustdoc `-D warnings` | [#3278] |
| [#3295] | rumi-fem solver rustdoc: own slave as master in the refusal lists | add ", or a row that takes its own slave as a master" to `solve_conduction_constrained`'s one-row list and `solve_elastic_constrained`'s cause list, because each closes "The other errors are …'s" and #3278 added the cause; considered leaving it to the variant doc (#3292) (each solver doc's closing sentence stays false) | `crates/rumi-fem/src/assemble.rs`, `crates/rumi-fem/src/elastic.rs` | rustdoc `-D warnings` | [#3292] |
| [#3297] | `solve_elastic_constrained` rustdoc: re-wrap the refusal sentence | re-wrap `elastic.rs:424-428` to the comment's width with no word changed, because #3295's clause left one line short and the rendered text is right; considered leaving it until the file is next touched (the milestone already changes this comment) | `crates/rumi-fem/src/elastic.rs` | rustdoc `-D warnings`, `cargo fmt --check` | [#3295] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The production row builder differs from the spike's (mid-edge slaves, master-face choice on an edge, Tri6 shape order) | O1 misses AR's number; O3's `*TIE` leg disagrees | M1's course check compares with AR's 1.415e-4; the tie unit tests check linear-field reproduction on both faces |
| Gmsh's meshes of the blocks change with its version | the bound's 1.4 headroom | the pinned venv (Gmsh 4.15.2); the fixture item records it |
| `*TIE` at 2.5 mm under load (c) sits outside the halving band | O3's `*TIE` leg red | AR measured 1.1e-10 against a band of 1.3e-5; a miss is a finding (CR), never a wider bound |
| A prescribed master's reaction is wrong with rows | `reactions.json` and support forces lie on a tied mesh | the residual transfer and its split-tet test in each hub item; O2's heat balance |
| Kill row AR, AU / R9, R10 fires (rumi differs from CalculiX beyond the mesh's own error after one CR) | the user picks Lagrange multipliers, pyramids, or continue | escalate per the roadmap's Kill criteria |
| `StaticOptions` gains a field | a phos-core literal without `..Default::default()` stops compiling | the structural item reads phos-core's use and files a follow-up there (Core: public API) |
| `rumi-core::tolerance` is also edited by the user's lane PR [#3224] | a merge conflict | whichever merges second re-runs the gate (roadmap, Order) |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-12-14 headless: plan drafted from row AU, its Row notes, ADR-0075 and AR's knowledge note; buckets as listed; [#3012] moved from absorb to related (row: Choose, add or reorder rows).
- 2026-12-14 headless: plan critic (fable) findings applied: `rumi-ccx` tied entry points (finding 1); hub items take every call site and general/tensor/transient ties refused (2); inline tests in the thermal item (3); reactions through the residual transfer (4); O1's thermal upstream stated and `rumi_mesh::merge` added (5); scatter in `mpc.rs` with springs, gap and prescribed-master tests (6); Tet10 conduction and the chained run in O2 (7); [#3012] rider cut, gap dof in O5, test names aligned, rows mapped to ties (8); `MPC_ROUND_OFF_REL` instead of inline epsilons (9); fixture README, venv Python and pinned timestamp (10); demo PATH, `rumi-ccx` README, knowledge note, item count (11); approach cells reworded with the critic's alternatives (12). Rejected: none (row: Choose, add or reorder rows).
- 2026-12-14 headless: approved, 17 items over 2 milestones (above the 15 guideline: the critic's blocking findings each needed an item; nothing merges without losing a test) (row: Choose, add or reorder rows).
- 2026-12-14 headless: the plan's citations of the MPC ADR read ADR-0079 after [#3228]'s renumber; lines naming the rename or the 0075 clash itself kept (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-14 headless: stale-doc CR [#3246] (`roadmap.md`'s row AR Facts sentence on two ADR-0075s) accepted as item [#3247] in M1; the roadmap's dated Change log entry, `roadmap-history.md` and done plan [#3052] left as records (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-14 headless: #3231 wrote O1 and O4's mount cases; O4's two-ties and off-master cases moved to #3236 (they need `StaticOptions::ties` to compile), and its point mount sits on a slave node with no coincident node (a block corner is ambiguous to `mount.rs`) (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-14 headless: backlog #3250 into M1 (review M1 round 1, findings 1 and 2: tie refusal text, README template) (row: milestone acceptance within the plan).
- 2026-12-14 headless: backlog #3251 into M1 (review M1 round 1, finding 3: `merge` regions per cell) (row: milestone acceptance within the plan).
- 2026-12-14 headless: review M1 round 1 finding 4 filed as #3252, closed by #3238 (it removes `Reduction::map`'s `expect`) (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-14 headless: backlog #3253 into M1 (review M1 round 2, finding 1: README roller wording) (row: milestone acceptance within the plan).
- 2026-12-14 headless: backlog #3254 into M1 (review M1 round 3, finding 1: `run_static` rustdoc roller wording) (row: milestone acceptance within the plan).
- 2026-12-14 headless: M1 reviewed in 4 rounds (0 blocking each; 4 backlog findings pulled in as #3250, #3251, #3253, #3254, #3252 left to #3238); O1's miss 1.415e-4 against AR's 1.415e-4 (bound 2e-4); M1 ticked (row: milestone acceptance within the plan).
- 2026-12-14 course check M1 planned (user, [#3255]): continue
- 2026-12-14 headless: `crates/rumi-fem/src/lib.rs` added to [#3239]'s Files (re-export of #3238's `solve_conduction_constrained`, which #3238's Files left out) (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-14 headless: [#3252] made an M2 item after [#3238]: #3238 reads masters from `rows`, not `Reduction::map`, so `map` stays dead and its `expect` reason is stale (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-14 headless: CR [#3256] accepted: #3240 carries `rumi-ccx/Cargo.toml`'s move of `rumi-fem` to dependencies (its `Model::equations` needs it), #3242 drops it (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-14 headless: stale-doc CR [#3257] (`rumi-ccx/README.md` lacks #3242's tied entries) accepted as item [#3258] in M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-14 headless: review M2 round 1 blocking findings filed as CRs [#3259], [#3260], [#3261], [#3262], all accepted as items [#3263], [#3264], [#3265], [#3266] ([#3260] brings the `tie.rs` fixture to O3's bar; no assertion, tolerance or expected value changes) (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-14 headless: backlog [#3267] into M2 (review M2 round 1, finding 5: mid-edge rows in conduction) (row: milestone acceptance within the plan).
- 2026-12-14 headless: backlog [#3268] into M2 (review M2 round 1, finding 6: `*EQUATION` component range) (row: milestone acceptance within the plan).
- 2026-12-14 headless: stale-doc CR [#3269] (the knowledge note's ccx tie numbers predate #3264) accepted as item [#3270] in M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-14 headless: backlog [#3271] into M2 (review M2 round 2, finding 1: the mid-edge refusal's rustdoc) (row: milestone acceptance within the plan).
- 2026-12-14 headless: review M2 round 2, finding 2 filed as [#3272] and closed as kept (dropping a test needs an ADR, `CLAUDE.md` Tests are immutable) (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-15 headless: review M2 round 3, finding 1 filed as CR [#3273], accepted as item [#3274] (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-15 headless: backlog [#3275] into M2 (review M2 round 3, finding 2: the knowledge note's fixed-slave line) (row: milestone acceptance within the plan).
- 2026-12-15 headless: review M2 round 4, finding 1 filed as CR [#3276], accepted as item [#3277]; backlog [#3278] into M2 (finding 2) (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-15 headless: review breaker tripped at M2 round 4 (blocking + pulled in: 6, 1, 2, 2; no fall for two rounds), escalated to the user (row: not listed, one level up: user).
- 2026-12-15 #3279 (user): continue
- 2026-12-15 headless: backlog [#3292] into M2 (review M2 round 5, finding 1: the own-slave refusal in the rustdoc lists) (row: milestone acceptance within the plan).
- 2026-12-15 headless: backlog [#3295] into M2 (review M2 round 6, finding 1: the own-slave refusal in the two solver docs) (row: milestone acceptance within the plan).
- 2026-12-15 headless: backlog [#3297] into M2 (review M2 round 7, finding 1: `solve_elastic_constrained`'s rustdoc wrap) (row: milestone acceptance within the plan).
- 2026-12-15 headless: breaker at 0 blocking, M2 round 7 (row: milestone acceptance within the plan).
- 2026-12-15 headless: review M2 round 8: 0 blocking, nothing pulled in; M2 accepted, every acceptance test has a machine oracle (row: milestone acceptance within the plan).
- 2026-12-15 headless: caught up with `origin/main` (catchup.sh: clean merge), full `scripts/check.sh` green on the merge.
- 2026-12-15 headless: `CLAUDE.md` commands re-verified after the catch-up: full `scripts/check.sh` green on the clean tree; `rumi tools` lists the tools; `rumi-mcp-mesh`, `-thermal`, `-structural` bins exist; `core.hooksPath` is `.githooks`; cargo-deny 0.20.2, `uvx`, the Gmsh venv and the CalculiX conda `ccx` (2.23) present.
- 2026-12-15 headless: Status done; roadmap row AU marked done.
- 2026-12-15 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#3012]: https://github.com/ELEOptics/rumi/issues/3012
[#3027]: https://github.com/ELEOptics/rumi/issues/3027
[#3028]: https://github.com/ELEOptics/rumi/issues/3028
[#3034]: https://github.com/ELEOptics/rumi/issues/3034
[#3052]: https://github.com/ELEOptics/rumi/issues/3052
[#3056]: https://github.com/ELEOptics/rumi/issues/3056
[#3057]: https://github.com/ELEOptics/rumi/issues/3057
[#3058]: https://github.com/ELEOptics/rumi/issues/3058
[#3063]: https://github.com/ELEOptics/rumi/issues/3063
[#3122]: https://github.com/ELEOptics/rumi/issues/3122
[#3123]: https://github.com/ELEOptics/rumi/issues/3123
[#3125]: https://github.com/ELEOptics/rumi/issues/3125
[#3177]: https://github.com/ELEOptics/rumi/issues/3177
[#3224]: https://github.com/ELEOptics/rumi/issues/3224
[#3227]: https://github.com/ELEOptics/rumi/issues/3227
[#3228]: https://github.com/ELEOptics/rumi/issues/3228
[#3229]: https://github.com/ELEOptics/rumi/issues/3229
[#3230]: https://github.com/ELEOptics/rumi/issues/3230
[#3231]: https://github.com/ELEOptics/rumi/issues/3231
[#3232]: https://github.com/ELEOptics/rumi/issues/3232
[#3233]: https://github.com/ELEOptics/rumi/issues/3233
[#3234]: https://github.com/ELEOptics/rumi/issues/3234
[#3235]: https://github.com/ELEOptics/rumi/issues/3235
[#3236]: https://github.com/ELEOptics/rumi/issues/3236
[#3237]: https://github.com/ELEOptics/rumi/issues/3237
[#3238]: https://github.com/ELEOptics/rumi/issues/3238
[#3239]: https://github.com/ELEOptics/rumi/issues/3239
[#3240]: https://github.com/ELEOptics/rumi/issues/3240
[#3241]: https://github.com/ELEOptics/rumi/issues/3241
[#3242]: https://github.com/ELEOptics/rumi/issues/3242
[#3243]: https://github.com/ELEOptics/rumi/issues/3243
[#3244]: https://github.com/ELEOptics/rumi/issues/3244
[#3252]: https://github.com/ELEOptics/rumi/issues/3252
[#3256]: https://github.com/ELEOptics/rumi/issues/3256
[#3257]: https://github.com/ELEOptics/rumi/issues/3257
[#3258]: https://github.com/ELEOptics/rumi/issues/3258
[#3259]: https://github.com/ELEOptics/rumi/issues/3259
[#3260]: https://github.com/ELEOptics/rumi/issues/3260
[#3261]: https://github.com/ELEOptics/rumi/issues/3261
[#3262]: https://github.com/ELEOptics/rumi/issues/3262
[#3263]: https://github.com/ELEOptics/rumi/issues/3263
[#3264]: https://github.com/ELEOptics/rumi/issues/3264
[#3265]: https://github.com/ELEOptics/rumi/issues/3265
[#3266]: https://github.com/ELEOptics/rumi/issues/3266
[#3267]: https://github.com/ELEOptics/rumi/issues/3267
[#3268]: https://github.com/ELEOptics/rumi/issues/3268
[#3269]: https://github.com/ELEOptics/rumi/issues/3269
[#3270]: https://github.com/ELEOptics/rumi/issues/3270
[#3271]: https://github.com/ELEOptics/rumi/issues/3271
[#3272]: https://github.com/ELEOptics/rumi/issues/3272
[#3273]: https://github.com/ELEOptics/rumi/issues/3273
[#3274]: https://github.com/ELEOptics/rumi/issues/3274
[#3275]: https://github.com/ELEOptics/rumi/issues/3275
[#3276]: https://github.com/ELEOptics/rumi/issues/3276
[#3277]: https://github.com/ELEOptics/rumi/issues/3277
[#3278]: https://github.com/ELEOptics/rumi/issues/3278
[#3292]: https://github.com/ELEOptics/rumi/issues/3292
[#3295]: https://github.com/ELEOptics/rumi/issues/3295
[#3297]: https://github.com/ELEOptics/rumi/issues/3297
[#3255]: https://github.com/ELEOptics/rumi/issues/3255
[#3246]: https://github.com/ELEOptics/rumi/issues/3246
[#3247]: https://github.com/ELEOptics/rumi/issues/3247
[#542]: https://github.com/ELEOptics/rumi/issues/542
[#565]: https://github.com/ELEOptics/rumi/issues/565
[#567]: https://github.com/ELEOptics/rumi/issues/567
