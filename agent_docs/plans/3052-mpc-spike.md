# Plan [#3052]: MPC spike

Status: done 2026-12-10
Branch: `plan/3052-mpc-spike` PR: the draft PR from this branch Depends on: none (plan [#2980], row AP, merged) Roadmap: `agent_docs/roadmap.md`, row AR
Course check: M1 — M1 is the first time an eliminated multi-point constraint meets rumi's assembly and CalculiX, on the simplest tie. Switch signal: on the tied two-block bar the prototype differs from CalculiX's `*EQUATION` run on the same constraint rows by more than `XCHECK_U_REL` (displacement, relative L2) or `XCHECK_T` (temperature) in any of M1's runs, or misses the uniform-strain or linear-temperature closed form by more than 1e-9 relative with the solve's own relative residual below that miss, or the extra retained dof `g` misses the hand-solved two-spring-and-gap system, or the pinned `ccx` refuses `*EQUATION`

## Problem

R9 (hex lenses tied to a tet barrel) and R10 (bolt pretension) both need multi-point constraints, and rumi has none:
ADR-0019 eliminates single components only and rejected Lagrange multipliers (K indefinite, faer's Cholesky lost) and
penalties. The user's `one MPC row serves both` (2026-12-05) proposes linear MPCs by master-slave elimination. Row AU
(the solver code) waits on an ADR the user decides, and that ADR needs numbers: does elimination reproduce CalculiX on
a tie and on a pretension section, which of CalculiX's cards the pinned 2.23 takes, and how far CalculiX's own
hex-to-tet tie sits from an all-Tet10 answer.

## Ground truth (2026-12-08, `1860c35`, MacMini2)

| Where | Today | So the spike |
| -- | -- | -- |
| `rumi_fem::solve_elastic_with` (`crates/rumi-fem/src/elastic.rs:271`) | `fixed` prescribes `(node, axis, u)`; one `eq` map numbers the free dofs; one scatter writes each element's lower triangle into triplets and moves fixed columns to the right-hand side; `sp_cholesky` | eliminates a slave dof in that same scatter: a slave row and column become its master combination (`K_r = TᵀKT`, `f_r = Tᵀ(f − K u₀)`), so K stays SPD and the solver is unchanged |
| `rumi_fem::solve_conduction_with` (`crates/rumi-fem/src/assemble.rs:70`) | scalar dof, `fixed: &BTreeMap<usize, Temperature>`, film faces; a Tet10 mesh is solved as Tet4 on its corners, mid-edge nodes have no equation (ADR-0024, `assemble.rs:62`), and `rumi_ccx::run_thermal` refuses Tet10 for that reason | the same elimination on one dof per node; the thermal tie runs on Tet4 meshes (`C3D4`/`DC3D4`), so the rows and CalculiX's deck hold the same equations |
| Hex8, Wedge6 (`crates/rumi-fem/src/hex8.rs`, `wedge6.rs`; ADR-0058, ADR-0059) | merged with plan [#2980] (row AP, done 2026-12-08); `Hex8::Incompatible` beside the default `Full` | the hex-tet case runs in CalculiX alone, as the row says; rumi's own hex-tet tie is AU's and AX's |
| `rumi-ccx` (`crates/rumi-ccx/src/inp.rs`) | `write_model` and `write_step` write nodes, `C3D4`/`C3D10`/`C3D8`/`C3D6` cards, materials, `*BOUNDARY`, `*FILM` (triangle faces only until AX), `*STATIC`, `*NODE PRINT`; no `*EQUATION`, `*TIE`, `*SURFACE` or `*PRE-TENSION SECTION`; `run_job` and `find_ccx` are private (`lib.rs:126`, `:153`), `run_thermal`/`run_static` build their deck with no hook; `dat::read(text, node_count)` (`dat.rs:33`) | `mpc.patch` adds `pub fn run_deck` to the scratch `rumi-ccx` (added lines only); the probe splices the model cards (`*EQUATION`, `*SURFACE`, `*TIE`) between `write_model`'s and `write_step`'s output and a `*CLOAD` on `g` inside the step; the `job.dat` reader is reused, with `node_count` + 1 when `g` is a reference node |
| CalculiX oracle (`agent_docs/oracles/calculix.md`, `tools/oracle-calculix`) | pinned `ccx` 2.23 (`This is Version 2.23` on this Mac); SI in the deck; `*NODE PRINT` at 7 significant digits; `XCHECK_T` 1e-3 K, `XCHECK_U_REL` 1e-5 | the same pin and tolerances; the cards are read in the 2.23 manual (`ccx_2.23.pdf`, documentation only, ADR-0002) and probed on the binary |
| Gmsh Tet10 (`rumi_mesh_gmsh::mesh_step_spec`, `ElementOrder::Tet10`) | meshes a STEP through the subprocess; `rumi-fem/tests/common::meshes` does it per size | meshes each block of the bars from a scratch box STEP |
| `agent_docs/knowledge/12-cad-healing.md`, "Tied contact across non-matching faces" | paper only: the node-to-surface tie by elimination keeps K SPD but is not variationally consistent; mortar (Lagrange or dual), penalty; a projection search distance would be a new tolerance | the tie the spike runs is that table's first row; the ADR cites the others as alternatives |
| AF's and the frozen-boundary spike's harness (`agent_docs/plans/2319-frozen-boundary-spike/run.sh`) | exports a pinned `BASE` with `git archive` into `$TMPDIR`, copies the folder's `*.rs` into a scratch tests directory, applies `<name>.deps`' patches, runs `<name>.cmd` | copied and re-pinned, the `*.rs` going to the scratch `crates/rumi-ccx/tests/` (it reaches `rumi-fem` and `rumi-mesh-gmsh` as dev-dependencies, not `rumi-predicates`: `mpc.patch` adds that dev-dependency); its `PATH` holds only Gmsh, so the `.cmd` files call `$REPO/tools/oracle-calculix/.conda/bin/ccx` and the header prints `ccx -v` |

## Outcomes

A spike (`workflow.md`, Work items): no production code, no file under `crates/` changed, no test or
`rumi-core::tolerance` constant changed. Each probe runs through `<folder>/run.sh <name>` on a scratch export of the
pinned `BASE`; a re-run compares the printed tables at `BASE`. Records, not assertions: every number below is printed
and judged in the Verdict.

**The elimination, fixed before the run.** A constraint row is `u_s = Σ c_i u_i + c_g g + b`: a slave dof `u_s`
(one displacement component, or a temperature) is a linear combination of retained dofs `u_i`, an optional extra
retained dof `g` (the pretension gap, with its own generalized force) and a constant `b`. The patch eliminates slave
dofs in the scatter (`u = T u_r + u₀`), so K stays symmetric positive definite and `sp_cholesky` is unchanged. A slave
that is also fixed, or a slave of two rows, or a slave that is another row's master, is refused naming both rows (AU
builds and tests that error; the patch only refuses). Slave displacements are recovered from `T` after the solve.

**The tie, fixed before the run.** Node-to-face: each slave node on the interface is projected onto the master side's
boundary faces; the face containing the projection (planar interface: point in triangle by `orient3d` of
`rumi-predicates` against an apex above the plane, since it has no `orient2d`; AU needs one or the same trick) gives the row `u_s = Σ N_i(ξ) u_i` with the shape functions of the face the
solve uses, not the mesh's (structural Tet10: the 6-node quadratic triangle; thermal: Tet4 meshes, the 3-node
triangle, since conduction solves Tet10 as Tet4, ADR-0024). The slave side is the finer mesh. Slave nodes are not moved (the interfaces here are
planar and coincident).

**The pretension section, fixed before the run.** The bar's nodes on the cut plane are duplicated: elements on the
`+z` side take the copy. Rows: `u_s = u_m + g n` per pair (all three components), `n` the cut's unit normal, `g` one
extra dof per section carrying the generalized force F (the pretension). Closed form: axial stress `F/A` everywhere
and `g = −F L / (E A)` with both ends held axially (L the bar length).

**Inputs, fixed before the run.** Steel-like `E` 200 GPa, `ν` 0.3, `k` 50 W/(m·K).

| Case | Mesh | Loads and supports |
| -- | -- | -- |
| `tie` | bar 10 x 10 x 100 mm as two blocks 10 x 10 x 50 mm, each meshed alone by Gmsh as Tet10, block A at size `s`, block B at `0.6 s` (non-matching at z = 50), `s` = 5 mm and 2.5 mm | (a) uniform strain: z = 0 held axially, z = 100 moved 0.01 mm axially, 3-2-1 lateral points; (b) linear temperature, both blocks meshed as Tet4 instead (`DC3D4`): 300 K at z = 0, 400 K at z = 100, sides adiabatic; (c) bending: z = 0 clamped, uniform lateral body force 1e6 N/m³ |
| `pretension` | bar 10 x 10 x 100 mm, one Tet10 Gmsh mesh at 5 mm, cut at z = 50 | z = 0 and z = 100 held axially, 3-2-1 lateral points; F = 1000 N on `g` |
| `hextet` (CalculiX alone) | bar 10 x 10 x 100 mm: z < 50 a structured hex brick (cells of size `s`), z > 50 a Gmsh Tet10 block at `s`; `s` = 5 and 2.5 mm; tet side slave. All-Tet10 comparison: the whole bar as one Gmsh Tet10 mesh at `s` = 5, 2.5 and 1.25 mm | structural: (c) above, elements `C3D8` (the row's) and `C3D8I` (ADR-0059's incompatible modes, what AX will run) beside; thermal: 400 K at z = 0, `*FILM` 10 W/(m²·K) to 300 K on the tet block's four sides (triangle faces only, `rumi-ccx`'s rule), `DC3D8` and `DC3D10` |

**Judged quantities.** `tie` and `pretension`: relative L2 difference of nodal displacement (temperature: max
absolute) between the prototype and each CalculiX run, and between the prototype and the closed form where one exists
((a), (b), `pretension`'s stress and `g`), each closed-form miss printed beside the solve's relative residual
`‖K_r u_r − f_r‖ / ‖f_r‖`, so a round-off miss on an ill-conditioned bar reads apart from a real one. `tie` (c) and `hextet`: the mean `u_x` of the free end face (structural) and
the mean temperature of the z = 100 face (thermal). R9's band, as the spike reads it: the finer hex-tet run's value
differs from the all-Tet10 value Richardson-extrapolated from 2.5 and 1.25 mm (order observed over 5, 2.5 and 1.25 mm,
printed) by at most twice the hex-tet run's own change between `s` = 5 and 2.5 mm. Judged on `C3D8` as the row says;
`C3D8I` printed beside.

Oracle: `closed-form` (uniform strain, linear temperature, `F/A` and the gap), `reference` CalculiX 2.23 through the
subprocess (`*EQUATION` with the prototype's rows, `*TIE`, `*PRE-TENSION SECTION`, the all-Tet10 runs); never the
patched code.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | Which cards the pinned `ccx` 2.23 takes is recorded: `*EQUATION` (structural and temperature dof 11), `*TIE` between `C3D10` faces, between a `C3D8` and a `C3D10` face and in `*HEAT TRANSFER` (`DC3D8`/`DC3D10`), `*PRE-TENSION SECTION`; per card the manual section read and what the binary did (ran, or its `*ERROR` line), and whether `*TIE` moves slave nodes | given the copy at `BASE`, when the orchestrator runs `run.sh cards`, then it prints one row per card, and the item's issue carries it | `reference` CalculiX 2.23 binary and manual | manual re-run, M1 acceptance (spike) |
| O2 | The tied two-block bar is solved by the prototype and by CalculiX: per load (a), (b), (c) and size, the prototype against `*EQUATION` on the same rows and against `*TIE`; (a) and (b) also against the closed form; (c) the end-face mean beside each run's change under the halving | given `mpc.patch`, when the orchestrator runs `run.sh tie`, then it prints that table, and the patched copy's `cargo test -p rumi-fem` and `cargo test -p rumi-ccx --lib` pass (the patch changes no merged path) | `closed-form` uniform strain and linear temperature; `reference` CalculiX 2.23 `*EQUATION` and `*TIE` | manual re-run, M1 acceptance |
| O3 | The pretensioned bar is solved by the prototype and by CalculiX: the prototype's mean axial stress and `g` against `F/A` and `−FL/(EA)`; its displacements against `*EQUATION` with the same rows (`g` a reference node) and against `*PRE-TENSION SECTION` if O1 says the pinned `ccx` takes it | given O2's patch, when the orchestrator runs `run.sh pretension`, then it prints that table | `closed-form` `F/A`, `−FL/(EA)`; `reference` CalculiX 2.23 | manual re-run, M2 acceptance |
| O4 | CalculiX's own hex-to-tet tie is measured against R9's band (as read above), structural and thermal, `C3D8` judged and `C3D8I` beside | given the copy at `BASE`, when the orchestrator runs `run.sh hextet`, then it prints per field and size the hex-tet value, the all-Tet10 values, the observed order, the extrapolated value, the band and `inside` or `outside` | `reference` CalculiX 2.23 (all-`C3D10` Richardson); `metamorphic` R9's halving band | manual re-run, M2 acceptance |
| O5 | The user decides the ADR: a `proposed` ADR extending ADR-0019 to linear MPCs by elimination, with a Verdict giving O1 to O4's numbers per case, and a knowledge note on tie and pretension idealizations holding the records; one escalation asks accept, revise, mortar (the tie formulation) or Lagrange | given the PR, when the user reads the ADR's Verdict and the escalation, then each number cites an issue comment's table, and `git diff --stat` against the base shows only the plan file and folder, the ADR and its site entries, the knowledge note and its index, and the roadmap row's Status (publish and plan end) | `user` the ADR's verdict | M2 review and the escalation |

## Non-goals

- Any edit under `crates/`, any test or `rumi-core::tolerance` constant changed: a spike. AU builds the elimination.
- rumi's own hex-to-tet tie (Hex8 master or slave faces): AU and AX; the row measures that tie in CalculiX alone.
- Curved or gapped interfaces, a projection search distance (a new tolerance), moving slave nodes: AX's lens faces;
  the spike's interfaces are planar and coincident.
- Mortar ties (Lagrange or dual), penalty ties, Lagrange multipliers in the solver: alternatives in the ADR, not run.
- A node constrained twice failing with both names as a tested behaviour: AU's acceptance test; the patch only refuses.
- The bolted-joint fixture and a pretension tool input: AV.
- `*EQUATION` and `*TIE` in `rumi-ccx` and the oracle protocol (`agent_docs/oracles/calculix.md`, Core): AU.
- Wedge6 at the interface, pyramids: R9's kill row asks it if the band fails.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#3034] | related | `calculix.md` cites `C3D6`'s rule from the 2.20 manual; the cards item reads the 2.23 manual but changes no Core protocol |
| [#542] | related | `rumi-ccx`'s module doc attributes card facts to an unread manual; untouched (no `crates/` edit) |

## Constraints and assumptions

- `BASE` is `1860c35` (main, 2026-12-08, after plan [#2980]'s merge); `run.sh` holds it.
- Kill row AR, AU / R9, R10: after one CR the prototype differs from CalculiX on either case beyond the mesh's own
  error, or CalculiX's own hex-tet tie is outside R9's band, or the row passes 16 items (sized 4 on the roadmap, 6 here); then the user
  is asked: Lagrange multipliers (a solver change), pyramids at the interface, or continue. "Beyond the mesh's own
  error": against `*EQUATION` on the same rows, beyond `XCHECK_U_REL`/`XCHECK_T` (the same equations, so only print
  precision separates them); against `*TIE` or `*PRE-TENSION SECTION`, beyond the run's own change under one halving.
- Finding (refuted assumption, [#3058]; course check M1, [#3091]): the plan assumed that on (a) and (b), whose exact
  solution lies in both constrained spaces, the node-to-face rows and CalculiX's `*TIE` reproduce the closed form. They
  do not: (a) misses by 1.4e-4 and 8.9e-5 relative, (b) by 3.7e-5 and 2.0e-5 (max 9.3e-2 K and 7.9e-2 K), residuals
  near 1e-15, and `*EQUATION` and `*TIE` miss by the same amounts while the elimination matches `*EQUATION` to 4e-8.
  The cause lies in what prototype and CalculiX share (the meshes, the rows, the boundary conditions or the probe's
  closed form), not in the elimination; [#3061]'s Verdict names it.
- Assumption: `*PRE-TENSION SECTION` in 2.23 needs no duplicated nodes in the deck (CalculiX duplicates them itself).
  The cards item reads the manual first; if it needs the prototype's mesh, O3 runs it on that.
- Scratch and run directories live under `$TMPDIR` ([#540]: a cleanup in `/tmp` was refused).
- No rumi-side decision here is topological beyond the point-in-triangle of the tie, which goes through `orient3d`
  with an apex above the plane (ADR-0007; `rumi-predicates` has no `orient2d`) even in scratch, so AU can lift it
  (AU needs an `orient2d` or the same trick).
- Timebox: one worker session per item.

## Decisions

- Numbering: this plan's ADR is ADR-0075, `agent_docs/adr/0075-linear-mpcs-by-elimination.md` ([#3124]). Wherever the
  body below says ADR-0060 or `0060-linear-mpcs-by-elimination.md`, read ADR-0075; on main, ADR-0060 is a different ADR.
- ADR-0019 (eliminated components; its consequence "No multi-point constraints" is what the new ADR revisits),
  ADR-0016 (faer Cholesky, CalculiX oracle), ADR-0002 (manual and binary only), ADR-0007, ADR-0058, ADR-0059, ADR-0011.
- Writes ADR-0060 `proposed`: linear MPCs by master-slave elimination (the row form above), extending ADR-0019; its
  Verdict carries the runs. Superseding ADR-0019's consequence is the user's (Decision rights), so it stays
  `proposed` until the user's answer.
- Core changes: one new file in `agent_docs/adr/` (ADR-0060). Its `dev_docs/adr/` symlink and `zensical.toml` nav line
  are not Core.

## Milestones

`<folder>` is `agent_docs/plans/3052-mpc-spike/`. `run.sh <name>` is plan [#2319]'s harness re-pinned (Ground truth). A
probe's `.cmd` and `.deps` files and its README row ride with the item that adds it. Acceptance tests are manual
re-runs, as in the earlier spikes (a spike is the TDD exemption).

### M1: Cards and the tied two-block bar ✅ done 2026-12-08 GitHub: `P3052 M1: Cards and the tied bar`

Demo: `run.sh cards` and `run.sh tie` print O1's card table and O2's tie table at `BASE`. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#3056] | Harness and cards: `run.sh` (plan [#2319]'s, re-pinned to `BASE`, `*.rs` into the scratch `crates/rumi-ccx/tests/`), `README.md`; the 2.23 manual's sections on `*EQUATION`, `*TIE`, `*SURFACE`, `*PRE-TENSION SECTION`, `C3D8I` read; one minimal deck per card in `cards/`, run on the pinned `ccx` (its full path; the header prints `ccx -v`), and the `C3D8` face label of a brick's z-max face found by probe (`rumi-ccx` knows tet face numbers only, `inp.rs:245`); `run.sh cards` prints O1's table | the harness copied because its export, `.deps` and `.cmd` conventions already isolate the scratch from the tree; considered a fresh script, which re-solves the pinned export; the cards probed before any prototype because a refused card changes O3's and O4's runs; considered learning each card inside its case, which finds a refusal after the prototype is built | `<folder>/run.sh`, `<folder>/README.md`, `<folder>/cards/` (+ `cards.cmd`) | `run.sh cards` prints one row per card; stop: `ccx` refuses `*EQUATION` (the course check's switch signal); a refused `*TIE` or `*PRE-TENSION SECTION` is a recorded row, not a stop, and [#3058] to [#3060] fall back as the Risks table says |  |
| [#3057] | The elimination: `mpc.patch` adds, beside the merged solves in the scratch `rumi-fem`, `solve_elastic_mpc` and `solve_conduction_mpc` taking constraint rows and extra retained dofs (the form above), both through one shared reduced scatter helper (the form AU lifts); `pub fn run_deck` in the scratch `rumi-ccx` and its `rumi-predicates` dev-dependency (added lines only); probe checks: two nodes tied by one row reproduce a hand-solved two-spring system, and two springs across a gap row with F on `g` reproduce its hand solution | in the one scatter (slave rows and columns mapped through `T`) because it keeps K SPD and the Cholesky as ADR-0019 needs; considered forming `TᵀKT` as sparse products after assembly, which builds the full K first and doubles the peak | `<folder>/mpc.patch`, `<folder>/ar_probe.rs` | both checks print their error against the hand solution; `cargo test -p rumi-fem` and `cargo test -p rumi-ccx --lib` pass on the patched copy; stop: the patch must delete a merged line, or the `g` check misses (switch signal) | [#3056] |
| [#3058] | The tied two-block bar: `blocks.py` writes the box STEPs; the probe meshes both blocks (Gmsh; Tet10 for (a) and (c), Tet4 for (b)), builds the node-to-face rows (finer side slave, point in triangle by `orient3d` with an apex above the plane), solves (a), (b), (c) at both sizes, writes each CalculiX deck once with `*EQUATION` (the same rows) and once with `*TIE`, and `run.sh tie` prints O2's table | `*EQUATION` with the prototype's own rows because it separates the solve from the projection (same equations, so only print precision differs); considered `*TIE` alone, where a difference cannot say whether the elimination or the projection is off | `<folder>/ar_probe.rs`, `<folder>/blocks.py` (+ `tie.cmd`, `tie.deps`) | `run.sh tie` prints every row of O2; stop: any (a) or (b) closed-form miss above 1e-9 relative with the residual below it (switch signal) | [#3057] |
| [#3082] | Stale docs (CR [#3080], CR [#3081]): the README's `run.sh tie` row (what it prints, files, `TIE_BLOCKS`, the pinned `ccx` first on `PATH`); the plan's two `orient2d` mentions become `orient3d` with an apex above the plane (`rumi-predicates` has no `orient2d`), with a note for AU | the README row as `cards`' row is written because the plan has each probe's row ride with its item and [#3058]'s Files missed it; considered leaving it for the Verdict note, which a re-run of `run.sh tie` would not find | `<folder>/README.md`, `agent_docs/plans/3052-mpc-spike.md` (the two sentences) | `scripts/check.sh --fast` green; `grep -n orient2d` on the plan shows only the new wording | [#3058] |
| [#3084] | `run.sh mpc` (CR [#3083], review M1 round 1 finding 1): `mpc.cmd` puts the pinned `ccx` first on `PATH` and runs the hand checks (`--skip tie_table`), `cargo test -p rumi-fem` and `cargo test -p rumi-ccx --lib`; README row; the probe header points at it | a `.cmd` because `run.sh` already isolates each probe's patched scratch and is how every other probe re-runs; considered only fixing the header's command, which still needs `ccx` on `PATH` by hand | `<folder>/mpc.cmd` (+ `mpc.deps` if needed), `<folder>/ar_probe.rs` (header), `<folder>/README.md` | red: the header's command fails on `TIE_BLOCKS`; green: `run.sh mpc` passes | [#3058] |
| [#3085] | (b)'s closed-form miss also printed as max absolute K (review M1 round 1 finding 2) | beside the relative L2 because the plan judges temperature by max absolute and the switch test keeps its own; considered replacing it, which changes the switch signal's basis | `<folder>/ar_probe.rs` | `run.sh tie` prints the K miss per (b) row | [#3058] |
| [#3086] | `plane_tris` asserts the face order matches the mesh order (review M1 round 1 finding 3) | an assertion because a silent Tri3 row on a Tet10 mesh would look like a tie error; considered a warning, which a table run does not stop on | `<folder>/ar_probe.rs` | `run.sh tie` unchanged | [#3058] |
| [#3087] | the no-rows check also covers the Tet10 branch (review M1 round 1 finding 4) | a Tet10 cube beside the Tet4 one because the quadratic branch is otherwise checked only through O2's `*EQUATION` column; considered relying on that column, which cannot tell a scatter error from a projection one | `<folder>/ar_probe.rs` | the Tet10 case passes within `PROBE_REL` | [#3058] |
| [#3088] | `PROBE_REL`'s comment covers the cube's 12 unknowns (review M1 round 1 finding 5) | the comment reworded because the bound holds; considered a second constant, which adds a tolerance for no reason | `<folder>/ar_probe.rs` (comment) | `scripts/check.sh --fast` green | [#3058] |
| [#3090] | the no-rows comment says the Tet10 cube hangs from the corners of its z = 0 face, its mid-edge nodes free (review M1 round 2 finding 1) | the comment reworded because the header's counts (12, 69) are the corner-only fixing's; considered fixing every z = 0 node, which changes the 69 to 54 and the checked case for no gain | `<folder>/ar_probe.rs` (doc comment) | `scripts/check.sh --fast` green; `run.sh mpc` unchanged | [#3087] |

### M2: Pretension, the hex-tet tie and the Verdict ✅ done 2026-12-10 GitHub: `P3052 M2: Pretension, hex-tet and the Verdict`

Demo: `run.sh pretension` and `run.sh hextet` print O3's and O4's tables; ADR-0060's Verdict, the knowledge note and
the escalation. Proves: O3, O4, O5

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#3059] | The pretensioned bar: the probe meshes the bar, duplicates the cut plane's nodes, builds the section rows with the extra dof `g`, solves with F on `g`, and runs CalculiX with `*EQUATION` (`g` a reference node's dof, `job.dat` read with `node_count` + 1) and with `*PRE-TENSION SECTION` as O1 found it; `run.sh pretension` prints O3's table | the gap as an extra retained dof because the force then enters as its generalized load and K stays SPD (the ADR's form); considered prescribing `g` as a displacement, which needs F's stiffness to set and is not how a bolt is specified | `<folder>/ar_probe.rs` (+ `pretension.cmd`, `pretension.deps`) | `run.sh pretension` prints O3's rows; stop: stress or `g` misses its closed form by more than 1e-9 relative (kept after course check M1: the section's pair rows join duplicated, matching nodes, so [#3058]'s tie miss does not apply) | [#3058] |
| [#3060] | The hex-tet tie in CalculiX alone: the probe builds the hex brick and the Tet10 block (the tet side slave), writes `*TIE` decks for `C3D8`, `C3D8I` and the thermal `DC3D8`/`DC3D10` at both sizes, and the all-Tet10 bar at three sizes; `run.sh hextet` prints O4's table | CalculiX alone as the row says (review 2026-12-05 finding 9), the band on `C3D8` with `C3D8I` beside because AX will run `Hex8::Incompatible` (ADR-0059) and a locking miss reads apart from a tie miss; considered `C3D8` alone, which cannot tell the two apart. Its own probe file because `run.sh` compiles every `*.rs` and the case needs only `run_deck`; considered sharing `ar_probe.rs`, which puts four items in one file | `<folder>/hextet_probe.rs` (+ `hextet.cmd`, `hextet.deps`) | `run.sh hextet` prints each row with `inside` or `outside`; stop: any all-Tet10 observed order outside [1, 4] (a non-asymptotic band, named in the record) | [#3056], [#3057] |
| [#3095] | Stale docs (CR [#3094], CR [#3096]): the README's `run.sh pretension` row (what it writes and prints, files, `PRETENSION_BAR`, the pinned `ccx` first on `PATH`), the skip line `pretension_table` prints under `run.sh mpc`, and the `run.sh hextet` row (what it writes and prints, its `STOP:` line, files, `ccx` called directly) | the row as `tie`'s row is written because each probe's README row rides with its item and [#3059]'s Files missed it; considered leaving it for the knowledge note, which a re-run of the probe would not find | `<folder>/README.md` | `scripts/check.sh --fast` green | [#3059], [#3060] |
| [#3061] | The Verdict: `agent_docs/knowledge/15-mpc-ties-and-pretension.md` (date, machine, `BASE`, ccx version, commands; O1 to O4's tables; the idealizations: node-to-face tie, mortar, penalty, the pretension section; what stays unrun) and its README row; ADR-0060 `proposed` (Context, Decision as fixed above, Alternatives, Consequences for AU and AV, Verdict from the tables) with its `dev_docs/adr/` symlink and `zensical.toml` nav line. The Verdict states [#3058]'s (a)/(b) closed-form miss, its halving ratios (about 1.6 structural, 1.85 thermal) and its cause (mesh, rows, boundary conditions or closed form; the elimination matches `*EQUATION` to 4e-8), and tells AU what a tie can be held to (not 1e-9 against a closed form). It reports O4's band as non-asymptotic ([#3099]: all-Tet10 order 0.731 structural, NaN thermal) and gives the plain comparisons instead: `C3D8I` within 0.3% of the finest all-Tet10 value, `C3D8` 3.4% low (locking), thermal within 3e-4 K of a converged reference, naming the order miss and its likely cause (the clamp singularity); a cause that needs a probe change returns a CR. One escalation: accept, revise, mortar (the tie formulation) or Lagrange | the ADR written once, after the runs, because its Decision is fixed in this plan and its Verdict needs the numbers; considered drafting it in M1 and editing it after, two edits of one proposed file | `agent_docs/adr/0060-linear-mpcs-by-elimination.md`, `agent_docs/knowledge/15-mpc-ties-and-pretension.md` (+ `agent_docs/knowledge/README.md`, `dev_docs/adr/`, `zensical.toml`) | full `scripts/check.sh` green (the site build); every number cites an issue comment | [#3059], [#3060] |
| [#3106] | CalculiX `*PRE-TENSION SECTION` on a structured `C3D8` bar of the same size (CR [#3105], review M2 round 1 finding 2): `run.sh pretension` prints its row beside the Tet10 and Tet4 rows | a structured hex bar because it has no edge- or vertex-touching cells at the cut, so it separates the card on tets from this probe's section surface; considered widening the tet section surface first, which tests only the guessed cause | `<folder>/ar_probe.rs` | `run.sh pretension` prints the hex-bar row; a record, no stop on the number | [#3059] |
| [#3107] | The Verdict corrected (CR [#3104], CR [#3105]): O4's thermal values differ below the `.dat`'s 1e-4 K print resolution, so no order is read and "converged" goes; [#3106]'s hex-bar result stated, and if the tet miss stands, ADR-0060's AV line says R10's `*PRE-TENSION SECTION` reference is unusable on tets until its cause is known and the escalation adds the kill row's options (continue, Lagrange, pyramids) | edits to the two files [#3061] wrote because the reviewer's fixes are sentences; considered a new section, which splits each result from its table | `agent_docs/adr/0060-linear-mpcs-by-elimination.md`, `agent_docs/knowledge/15-mpc-ties-and-pretension.md` | full `scripts/check.sh` green; every new number cites [#3106]'s comment | [#3106] |
| [#3108] | `pretension_table` fails without `PRETENSION_BAR` as `tie_table` does, `mpc.cmd` skips it, and the README's `run.sh mpc` row says so (review M2 round 1 finding 3); the README's `run.sh pretension` row also names [#3106]'s `C3D8` bar row (CR [#3109]) | an `expect` because the two tables then handle a missing input the same way; considered keeping the skip line, which needs its own README sentence | `<folder>/ar_probe.rs`, `<folder>/mpc.cmd`, `<folder>/README.md` | red: `pretension_table` without the variable passes; green: it fails on the `expect`, and `run.sh mpc` passes | [#3106] |
| [#3111] | The pretension tet miss's cause stays open (CR [#3110], review M2 round 2 finding 2): ADR-0060's AV bullet and `*PRE-TENSION SECTION` row and note 15's hex bullet and unrun row say the card is exact on `C3D8`, so the miss is specific to the tet bar (the card on tet elements, or the tet section surface); cause not found | a reword because [#3106] changed element type and surface at once, so it cannot separate them; considered a second probe (the card on a Tet10 bar with a structured section), which the Verdict does not need to decide | `agent_docs/adr/0060-linear-mpcs-by-elimination.md`, `agent_docs/knowledge/15-mpc-ties-and-pretension.md` | full `scripts/check.sh` green; `grep 'not in the card'` finds nothing | [#3107] |
| [#3112] | `ar_probe.rs`'s and `pretension.cmd`'s headers name the `C3D8` bar row (review M2 round 2 finding 3) | one clause in each header because the README already says it; considered leaving the README as the only place, which a reader of the probe does not see | `<folder>/ar_probe.rs` (header), `<folder>/pretension.cmd` (header) | `scripts/check.sh --fast` green | [#3108] |
| [#3113] | `hex_bar_case` derives its section cells from `hex_bar`'s layout (review M2 round 2 finding 4) | derived from the layout because `size` is a parameter; considered dropping the parameter, which hides the same assumption | `<folder>/ar_probe.rs` | red: `hex_bar(2.5)` puts the section at the wrong z silently; green: `run.sh pretension` prints the same `C3D8` row | [#3112] |
| [#3117] | O4's print-resolution sentence on the all-Tet10 steps (CR [#3104], still open after its fix, review M2 round 2; [#3114] `accept`): note 15's thermal row and non-asymptotic paragraph and ADR-0060's band row say the NaN thermal order is below the `.dat`'s 1e-4 K print step; the thermal plain comparison (note and ADR) says 1.7e-4 K is one to two print steps, inside `XCHECK_T` | a reword because the sentence holds for the all-Tet10 steps (1.33e-5 K, −5.7e-6 K) and not for the 1.7e-4 K gap; considered dropping the sentence, which leaves the NaN order unexplained | `agent_docs/adr/0060-linear-mpcs-by-elimination.md`, `agent_docs/knowledge/15-mpc-ties-and-pretension.md` | full `scripts/check.sh` green; `grep 'differ by less than'` finds nothing | [#3111] |
| [#3124] | This plan's ADR-0060 renumbered to ADR-0075 ([#3123] `renumber`: main took ADR-0060 and runs to ADR-0074): the file and its H1, the `dev_docs/adr/` symlink, note 15, the knowledge README row and `zensical.toml`'s nav line; no content change | a rename because the number is all that clashes, so the catch-up merge then keeps both sides' `zensical.toml` entries; considered two ADR-0060 files, which makes every later citation ambiguous | `agent_docs/adr/0060-linear-mpcs-by-elimination.md` → `agent_docs/adr/0075-linear-mpcs-by-elimination.md`, `dev_docs/adr/` (symlink), `agent_docs/knowledge/15-mpc-ties-and-pretension.md`, `agent_docs/knowledge/README.md`, `zensical.toml` | full `scripts/check.sh` green; `git grep 'ADR-0060'` outside `agent_docs/plans/` finds nothing | [#3117] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The pinned `ccx` refuses a card (`*PRE-TENSION SECTION`, `*TIE` in heat transfer, `C3D8` to `C3D10`) | a case has no CalculiX column | O1 runs first; a refused card falls back to `*EQUATION` with the prototype's rows, and the Verdict says which |
| `*TIE` moves slave nodes or picks the master side itself | `*TIE` and the prototype solve different problems | O1 records it; the `*EQUATION` column is the like-for-like comparison |
| `C3D8` locks in (c) and puts the hex-tet run outside the band for a reason that is not the tie | the kill row fires on locking | `C3D8I` printed beside; the Verdict names the cause; the user answers the kill row |
| Two sizes do not reach the asymptotic range for Richardson | the band is meaningless | the observed order over three all-Tet10 sizes is printed; outside [1, 4] stops the item |
| Gmsh's blocks share no node at z = 50 by design, but a slave node may project outside every master face by round-off at the block edges | a row is missing | the probe prints unprojected slave nodes; any is a finding, fixed in the probe with the same `orient3d` test on the edge, never a distance tolerance |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-12-08 headless: rumi's own hex-to-tet tie stays out (AU's and AX's), though row AP has merged; the hex-tet case runs in CalculiX alone, as the row's exit says (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-12-08 headless: the hex-tet band is judged on `C3D8` as the row says, with `C3D8I` printed beside, so a locking miss reads apart from a tie miss (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-12-08 headless: ADR-0060 is written once, in M2, after the runs; the elimination, tie and pretension forms are fixed in this plan before the runs (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-12-08 headless: the plan critic (step 4, `claude-fable-5-2`) refused with a usage limit resetting 15:00 (America/Phoenix); the draft is published uncritiqued and not approved, and the stop is escalated.
- 2026-12-08 [#3053] (user): retry
- 2026-12-08 headless: plan critic (`claude-fable-5-2`), 4 blocking and 7 minor, all applied: (b) runs on Tet4 meshes because conduction solves Tet10 as Tet4 (ADR-0024) and the rows must be the solve's; `mpc.patch` adds `rumi-ccx::run_deck` (the runner is private) and `rumi-predicates` as `rumi-ccx`'s dev-dependency, and the probe splices model cards before the step; the hex-tet case gets its own `hextet_probe.rs` and `hextet.deps`, After 1 and 2; `ccx` called by its full path with `ccx -v` printed; closed-form misses printed beside the solve's residual; `g` checked by hand in item 2 and added to the switch signal; the shared reduced scatter (critic's Approach alternative for item 2) taken; the `C3D8` face label and `dat::read`'s `node_count` + 1 named; refused `*TIE`/`*PRE-TENSION SECTION` recorded, not a stop. Rejected: decks as heredocs in `cards.cmd` (a separate deck per card is what the Verdict cites) (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-12-08 headless: plan approved: 2 milestones, 6 items, acceptance tests O1 to O5 as tabled, no contested Approach cell (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-12-08 headless: #3058 fired the switch signal. Uniform strain misses its closed form by 1.4e-4 and 8.9e-5, and linear temperature by 3.7e-5 and 2.0e-5, with residuals near 1e-15. CalculiX's `*EQUATION` and `*TIE` miss by the same amounts. The record is the item's deliverable, so it is committed, and the signal goes to the user through M1's planned course check, not a separate stop (row: milestone acceptance within the plan).
- 2026-12-08 headless: CR #3080 and CR #3081 (stale docs from #3058) accepted; both are fixed by M1 item #3082 (row: milestone acceptance within the plan).
- 2026-12-08 headless: #3082's two `orient2d` sentences fixed by its worker; the #3058 row and the Risks row named it too, so the orchestrator rewords both to `orient3d` in the same commit (the plan is the orchestrator's); the #3082 row keeps the name as its own description (row: milestone acceptance within the plan).
- 2026-12-08 headless: review M1 round 1: 1 blocking (CR [#3083], plan-folder only, accepted; fix item [#3084]); backlog findings 2 to 5 pulled into M1 as [#3085] to [#3088], each one file the milestone changed (row: milestone acceptance within the plan); finding 6 ([#3089]) fixed here by moving the three Change log bullets above the link references.
- 2026-12-08 headless: review M1 round 2: 0 blocking, carried CRs [#3065], [#3080], [#3081], [#3083] resolved; backlog [#3090] into M1 (one comment in a file the milestone changed) (row: milestone acceptance within the plan).
- 2026-12-08 headless: review M1 round 3: 0 blocking, nothing pulled in, carried CRs [#3065], [#3080], [#3081], [#3083] resolved; M1 ticked.
- 2026-12-08 headless: M1 accepted: O1 and O2 have machine oracles (`closed-form`, `reference` CalculiX 2.23) and M1 exercised no `proposed` ADR (row: milestone acceptance within the plan).
- 2026-12-08 #3091 (user): amend
- 2026-12-08 course check M1 planned (user, #3091): amend
- 2026-12-08 headless: the bare `amend` on #3091 is read as the direction its recommended Options row quotes (M2 only, no new items) (row: milestone acceptance within the plan).
- 2026-12-08 headless: course check M1 amend applied to M2 (no item done): the `*TIE` assumption becomes a finding under Constraints; [#3061]'s Verdict states the closed-form miss, its halving ratios and its cause, and tells AU what a tie can be held to; O5's and [#3061]'s escalation names mortar beside accept, revise and Lagrange; [#3059] keeps its 1e-9 stop. No item added or dropped.
- 2026-12-08 headless: CR [#3094] (stale doc from [#3059]: the README has no `run.sh pretension` row) accepted; fixed by M2 item [#3095] (row: milestone acceptance within the plan).
- 2026-12-09 headless: CR [#3096] (stale doc from [#3060]: the README has no `run.sh hextet` row) accepted; folded into [#3095], the same file, which now runs After [#3060] too (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-09 headless: [#3060] hit its stop: the all-Tet10 observed order is 0.731 (structural, mean `u_x` of the z = 100 face) and NaN (thermal, the face mean converged to about 1e-5 K), outside [1, 4]. As with [#3058] in M1, the verified run is the item's record, so it is committed (dd9c4a9c); [#3060] stays open, not `done`, and what O4's band reads as goes to the user (changing an acceptance test) (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-09 [#3099] (user): record
- 2026-12-09 headless: [#3099] `record` applied: [#3060]'s committed run (dd9c4a9c) is O4's record and [#3060] is `done`; [#3061]'s row now says the Verdict reports the band as non-asymptotic with the plain comparisons.
- 2026-12-09 headless: review M2 round 1: 2 blocking, both accepted. CR [#3104] (O4's thermal order sits below `ccx`'s 1e-4 K print resolution) is fixed by [#3107]. CR [#3105] (the prototype is about 20 times off `*PRE-TENSION SECTION`, which meets the kill row's condition) is the one CR the kill row allows: [#3106] runs the card on a structured hex bar, and then [#3107] states the result. If the miss stands, the O5 escalation carries the kill row's options. Backlog finding 3 is pulled into M2 as [#3108], in files the milestone changed (row: Split, CR triage, commit order, wave dispatch; milestone acceptance within the plan).
- 2026-12-09 headless: CR [#3109] (stale doc from [#3106]: the README's `run.sh pretension` row lacks the `C3D8` bar) accepted; folded into [#3108], which already edits the README and runs after [#3106] (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-09 headless: review M2 round 2: 3 blocking. CR [#3104] is still open after its fix: the print-resolution sentence sits on the hex-tet gap (1.7e-4 K, above 1e-4 K) instead of the all-Tet10 steps. Part of that site is ADR-0060 (Core), so it is not a prose residual, and it is escalated as a dispute. CR [#3110] (the Verdict attributes the tet pretension miss to the section surface, which [#3106] does not isolate) is accepted, with fix item [#3111]. Backlog findings 3 and 4 are pulled into M2 as [#3112] and [#3113] (files the milestone changed) (row: Split, CR triage, commit order, wave dispatch; milestone acceptance within the plan).
- 2026-12-09 [#3114] (user): accept
- 2026-12-09 CR [#3104] (user, [#3114]): accept; fix item [#3117], After [#3111] (same two files)
- 2026-12-10 headless: review M2 round 3: 0 blocking, nothing pulled in, carried CRs [#3094], [#3096], [#3104], [#3105], [#3109], [#3110] resolved; M2 ticked.
- 2026-12-10 [#3122] (user): go
- 2026-12-10 headless: [#3122] `go` applied: M2 accepted as built and ADR-0060 accepted (Status, and the user's go in its Verdict); the kill row continues, R10's tet reference stays `*EQUATION`.
- 2026-12-10 [#3123] (user): renumber
- 2026-12-10 headless: [#3123] `renumber` applied: work item [#3124] in M2 renames this plan's ADR-0060 (accepted on [#3122]) to ADR-0075, the next free number after main's ADR-0074; Change log lines above keep the old number as history.
- 2026-12-10 headless: review M2 round 4 (the [#3124] delta): 0 blocking, nothing pulled in. Its one backlog finding is filed as plain issue [#3125] and not pulled in, because it edits ADR-0075 (Core) (row: milestone acceptance within the plan).
- 2026-12-10 headless: plan-end catch-up merged main. The one conflict was `zensical.toml`'s ADR nav, resolved by keeping main's lines and then this plan's ADR-0075 line. Review M2 round 5 on the resolution: 0 blocking, nothing pulled in. Its backlog finding (the plan body still says ADR-0060) is fixed here with the numbering note under Decisions; the history is left as written.
- 2026-12-10 headless: `CLAUDE.md` commands re-verified at plan end. `scripts/setup.sh` parses; `scripts/check.sh` (full) is green and takes `--fast`/`--full`; `rumi tools` lists the tools; the `rumi-mcp-mesh`, `-thermal` and `-structural` binaries exist; the Gmsh and Onshape paths and `docs/agent-guide.md` exist.
- 2026-12-10 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
- 2026-12-10 headless: plan done; roadmap row AR marked done.
- 2026-12-14 #3126 (user): retry
- 2026-12-14 #3225 (user): retry

[#540]: https://github.com/ELEOptics/rumi/issues/540
[#542]: https://github.com/ELEOptics/rumi/issues/542
[#2319]: https://github.com/ELEOptics/rumi/issues/2319
[#2980]: https://github.com/ELEOptics/rumi/issues/2980
[#3034]: https://github.com/ELEOptics/rumi/issues/3034
[#3052]: https://github.com/ELEOptics/rumi/issues/3052
[#3053]: https://github.com/ELEOptics/rumi/issues/3053
[#3056]: https://github.com/ELEOptics/rumi/issues/3056
[#3057]: https://github.com/ELEOptics/rumi/issues/3057
[#3058]: https://github.com/ELEOptics/rumi/issues/3058
[#3059]: https://github.com/ELEOptics/rumi/issues/3059
[#3060]: https://github.com/ELEOptics/rumi/issues/3060
[#3061]: https://github.com/ELEOptics/rumi/issues/3061
[#3065]: https://github.com/ELEOptics/rumi/issues/3065
[#3080]: https://github.com/ELEOptics/rumi/issues/3080
[#3081]: https://github.com/ELEOptics/rumi/issues/3081
[#3082]: https://github.com/ELEOptics/rumi/issues/3082
[#3083]: https://github.com/ELEOptics/rumi/issues/3083
[#3084]: https://github.com/ELEOptics/rumi/issues/3084
[#3085]: https://github.com/ELEOptics/rumi/issues/3085
[#3086]: https://github.com/ELEOptics/rumi/issues/3086
[#3087]: https://github.com/ELEOptics/rumi/issues/3087
[#3088]: https://github.com/ELEOptics/rumi/issues/3088
[#3089]: https://github.com/ELEOptics/rumi/issues/3089
[#3090]: https://github.com/ELEOptics/rumi/issues/3090
[#3091]: https://github.com/ELEOptics/rumi/issues/3091
[#3094]: https://github.com/ELEOptics/rumi/issues/3094
[#3095]: https://github.com/ELEOptics/rumi/issues/3095
[#3096]: https://github.com/ELEOptics/rumi/issues/3096
[#3099]: https://github.com/ELEOptics/rumi/issues/3099
[#3104]: https://github.com/ELEOptics/rumi/issues/3104
[#3105]: https://github.com/ELEOptics/rumi/issues/3105
[#3106]: https://github.com/ELEOptics/rumi/issues/3106
[#3107]: https://github.com/ELEOptics/rumi/issues/3107
[#3108]: https://github.com/ELEOptics/rumi/issues/3108
[#3109]: https://github.com/ELEOptics/rumi/issues/3109
[#3110]: https://github.com/ELEOptics/rumi/issues/3110
[#3111]: https://github.com/ELEOptics/rumi/issues/3111
[#3112]: https://github.com/ELEOptics/rumi/issues/3112
[#3113]: https://github.com/ELEOptics/rumi/issues/3113
[#3114]: https://github.com/ELEOptics/rumi/issues/3114
[#3117]: https://github.com/ELEOptics/rumi/issues/3117
[#3122]: https://github.com/ELEOptics/rumi/issues/3122
[#3123]: https://github.com/ELEOptics/rumi/issues/3123
[#3124]: https://github.com/ELEOptics/rumi/issues/3124
[#3125]: https://github.com/ELEOptics/rumi/issues/3125
