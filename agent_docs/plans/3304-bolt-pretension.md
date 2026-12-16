# Plan #3304: Bolt pretension

Status: approved 2026-12-15
Branch: `plan/3304-bolt-pretension` PR: the draft PR from this branch Depends on: plan #3227 (row AU, merged 2026-12-15, PR #3245) Roadmap: `agent_docs/roadmap.md`, row AV
Course check: M1 — M1 runs the pretension on the scripted joint and measures its shank stress at two sizes, the plan's riskiest assumption; M2 adds only the CalculiX comparisons on the same code. Switch signals: at M1's demo the bar misses any of its closed forms (`g`, the element stress, the two rollers' forces) by more than `MPC_ROUND_OFF_REL`, or the joint's mean shank-stress miss at `s/2` is not below its miss at `s`, or a joint mount's force exceeds `MPC_ROUND_OFF_REL · F`, or M1 passes 14 items (twice its 7)

## Problem

R10 asks rumi to model a bolt's preload: a tension on a cut through a bolt's shank, shown on a scripted bolted joint.
Today `structural_static` has no way to load a bolt. Row AU (plan #3227) built linear constraint rows by elimination
with the extra retained dof `g` (ADR-0079) and tested `g` only on two hand springs; row AR's spike showed the
pretension section's rows hit the pretensioned bar's closed forms to 1e-14 and match CalculiX `*EQUATION` to 9e-8
(`agent_docs/knowledge/15-mpc-ties-and-pretension.md`, O3). AV makes it a run: a scripted joint, a `pretension` load
in `structural_static`, the CalculiX cross-checks, and the guide. AX (hex lenses in the barrel) follows AV, since
both edit `rumi-mcp` and the guide.

## Ground truth (2026-12-15, `fc83138d`, MacMini1)

| Where | Today | So the plan |
| -- | -- | -- |
| `rumi_fem::solve_elastic_constrained` / `reactions_constrained` (`crates/rumi-fem/src/elastic.rs:429`, `:559`) and `mpc.rs` | rows `u_s = Σ c u_i + c_g g + b`, `gap_force` the generalized force on each `g`, `Constrained::gap` returns each `g`; tested on two springs across a gap row (`elastic.rs:2681`); a fixed slave is refused naming a row index only (`mpc.rs:82`) | no solver change; AV builds rows and passes `gap_force = −F` (ADR-0079: tension F needs F_g = −F, `g` < 0); a fixed copy is caught before the solve, by name |
| `rumi_mesh::split_interface` / `split_interfaces` (`crates/rumi-mesh/src/interface.rs:73`, `:251`) | tets only; gives region b its own copy of every node of the triangles a and b share (corners and Tet10 mid-edge nodes) and re-points b's boundary triangles; refuses a missing region, `a == b`, two regions that share no triangle, a third region on the rim, two regions that also touch elsewhere; `Interface::copied` / `first` map each copy to its original; the normal is taken from a's owning tet (`:36`; `rumi_fem::interface::outward_sign`, `crates/rumi-fem/src/interface.rs:181`) | the section is this split plus a row per copy and component, `u_copy,c = u_orig,c + n_c g`; "a cut that does not split its solid" is `split_interface`'s refusals, named for the section |
| `rumi_structural::run_static` (`crates/rumi-structural/src/lib.rs:306`), `StaticOptions` (`:85`), `split_for_bonds` (`:599`, called at `:902`), `interfaces.json` (`:1080`), `fem_bonds` (`:985`) | bonds (ADR-0067) name `between: [a, b]` regions; the split runs only with joints or bonds (`:899`); `interfaces.json` and `fem_bonds` assume every split is a bond; ties (AU) build rows for `solve_elastic_constrained`; run input `ties` only when non-empty so existing run ids hold; ties with `general` are `NotImplemented`; `tie_constraints` (`:1165`) names a mount that fixes a slave | pretension sections join the one ordered split list after the bonds; `interfaces.json` records them with a `pretension` index and no `bond`; `fem_bonds` skips them; a fixed copy is refused naming the section and the support |
| `rumi-mesh-gmsh` (`crates/rumi-mesh-gmsh/src/lib.rs:136`) | the face map refuses a name on an interior surface: interior surfaces are not in `VolumeMesh::boundary` | the cut cannot be a named face tag; it is named by its two solids, as a bond is (decision below) |
| `rumi_ccx` (`inp.rs:48`, `:325`, `:333`, `:511`, `:740-756`; `lib.rs:415`, `:462-478`; `dat.rs:63`) | `*EQUATION` rows written; a gap row refused "not implemented until row AV", asserted by `inp::tests::equation_cards` (`inp.rs:1004`); every node in `NSET=NALL`, printed; a node outside the mesh refused; `*CLOAD` and prints belong to `Step::Static`; `dat::read` refuses ids above the node count; no `*PRE-TENSION SECTION`; `C3D8` face `S2` the z-max face (spike) | a declared gap (`Model::gaps`) as a reference node in its own `NSET=NGAP` after `NALL`, its `*CLOAD` in the step, its own print and reader; a gap row with no declared gap is still refused, so `equation_cards` holds as written; `*PRE-TENSION SECTION` for the hex bar |
| ADR-0079, Verdict and Consequences | `*PRE-TENSION SECTION` is about 20 times off on Gmsh tets (cause not found) and exact on a structured `C3D8` bar (#3106); "R10's tet reference stays `*EQUATION` until that card's miss is explained" (the user, #3122) | the joint (tets) is checked against `*EQUATION`; `*PRE-TENSION SECTION` against rumi on a structured hex bar, where the card is exact |
| `rumi-mcp` `structural_static` (`crates/rumi-mcp/src/tools.rs:1074`, `:1714`), `docs/agent-guide.md` (bonds and `interfaces.json` `:119-126`; `export: regions` gives each region's nodal `sigma_Pa` `:67-75`) | `bonds` take `between`; no ties and no pretension in requests | a `pretension` request field beside `bonds`; the shank stress is read from `export: regions` at the cut's nodes |
| `fixtures/step/` | scripted STEPs (`two_slab.py` renames PRODUCT names, pins `FILE_NAME`; `fixtures/README.md` records each STEP's SHA-256); tests that read every file of `fixtures/step/` count them, so `cone/` holds `apex_wide` apart | the joint goes in its own directory, `fixtures/step/bolt/` |
| `rumi-core::tolerance` (inline tests, `crates/rumi-core/src/tolerance.rs:676`) | `MPC_ROUND_OFF_REL` 1e-12, `XCHECK_U_REL` 1e-5; no bound for a stress near a joint | one constant, measured (Core, listed below) |
| `rumi_mesh::write_vtk` (`crates/rumi-mesh/src/vtk.rs:14`) | temperature and displacement only | M1's demo shows stress from `export.json`, not a VTK |

## Outcomes

Oracle: `closed-form` the pretensioned bar (uniform section stress F/A, `g = −F L / (E A)` with both ends held, each end's
reaction F) and the shank's mean section stress F/A; `property` a pretension is self-equilibrated (the supports carry
nothing); `reference` CalculiX 2.23 through the subprocess (`*EQUATION` with rumi's rows and `g` a reference node on the
joint; `*PRE-TENSION SECTION` on a structured `C3D8` bar); `spec` `split_interface`'s refusal rule.

The bar: `fixtures/step/two_slab.step` (10 x 10 x 50 mm, regions `metal` z 0..30 and `glass` z 30..50), Tet10, both
regions given the same steel-like material (E 200 GPa, ν 0.3), a thermal run holding every node at `t_ref`.
The joint: `fixtures/step/bolt/bolted_joint.step` (two plates clamped by one bolt through a clearance hole, the bolt as
two solids `bolt_head` and `bolt_nut` meeting on a plane across the shank; item 5 fixes its dimensions and mesh size
`s`), Tet10, steel bolt, aluminium plates (E 70 GPa, ν 0.33), held 3-2-1 by `Point` mounts at three plate corners,
thermal run at `t_ref`. `F` = 1000 N unless a row says otherwise.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `structural_static` takes a pretension on a cut and reproduces the pretensioned bar | given the bar, z = 0 and z = 50 held axially (rollers), lateral 3-2-1 points on z = 0, and `pretension: [{"between": ["metal", "glass"], "force_n": 1000}]`, when `structural_static` runs (`export: regions`), then `pretension.json`'s `g_mm` is `−F L / (E A)` = −2.5e-3 mm (L 50 mm, A 100 mm²), every node's σ_zz is F/A = 10 MPa and every other stress component 0, the displacement is the closed-form field (`u_z = F z/(E A)` in `metal`, `F (z − 50)/(E A)` in `glass`, lateral `−ν ε (x − x₀, y − y₀)`), and the z = 0 and z = 50 rollers carry −F and +F, each within `MPC_ROUND_OFF_REL` | `closed-form` the pretensioned bar (ADR-0079, Decision; #3059: 7.1e-15) | `crates/rumi-mcp/tests/pretension.rs::pretensioned_bar_matches_the_closed_form` |
| O2 | On the joint, the shank carries F/A at the cut and the supports carry nothing | given the joint and `pretension: [{"between": ["bolt_head", "bolt_nut"], "force_n": 1000}]`, when `structural_static` runs (`export: regions`), then the mean σ_nn over the cut (each cut triangle's mean of its three corners' `sigma_Pa` in region `bolt_head`, weighted by the triangle's area, n the section's normal) is F/A within `PRETENSION_SHANK_REL`, A the cut's mesh area from `pretension.json`; `g_mm` < 0; and each mount's force is 0 within `MPC_ROUND_OFF_REL · F` | `closed-form` section stress F/A (equilibrium of the cut), bound measured at two sizes (item 6); `property` self-equilibrium | `crates/rumi-mcp/tests/pretension.rs::joint_shank_carries_f_over_a` |
| O3 | A cut that does not split its solid, and a cut a support fixes, fail with a typed error | given the joint, when the pretension names two regions that share no face (`bolt_nut` and `plate_top`), or the same region twice, or a region the mesh lacks, then `structural_static` fails `invalid_request` whose detail names `pretension[0]`, the two regions and why (`share no face`); when it names a pair a bond also names, `invalid_request` naming both; when `force_n` is not positive and finite, `invalid_request` before anything is read; given the bar with a `Face` mount on a `glass` face that touches the cut, `invalid_request` naming `pretension[0]` and the mount | `spec` `split_interface`'s refusals (`crates/rumi-mesh/src/interface.rs:66-72`) and ADR-0079's fixed-slave rule | `crates/rumi-mcp/tests/pretension.rs::a_cut_that_does_not_split_is_refused` |
| O4 | The joint matches CalculiX on the same mesh and the same rows | given O2's split mesh, rows and gap force, when `rumi_ccx` runs the same model with `*EQUATION` cards and `g` as a reference node loaded by the gap force, then the nodal displacement differs from rumi's by at most `XCHECK_U_REL` (relative L2) and CalculiX's `g` from rumi's by at most `XCHECK_U_REL` relative | `reference` CalculiX 2.23 `*EQUATION` (ADR-0079: the tet reference) | `crates/rumi-ccx/tests/pretension.rs::joint_matches_equation_rows` |
| O5 | `*PRE-TENSION SECTION` agrees with rumi where the card is exact | given a structured Hex8 bar 10 x 10 x 100 mm of 5 mm cubes cut at z = 50 (rumi: the cut layer's nodes duplicated in the test, `pretension_rows`, gap force −F, `solve_elastic_constrained`; CalculiX: the undivided `C3D8` bar with `*PRE-TENSION SECTION` on the cut's element faces and `*CLOAD` F on its reference node), ends held axially and 3-2-1, when both run, then the displacements at every node off the cut differ by at most `XCHECK_U_REL` (relative L2) and CalculiX's opening equals −g within `XCHECK_U_REL` relative (the card reports tension as a positive opening, #3106) | `reference` CalculiX 2.23 `*PRE-TENSION SECTION` (R10's oracle; ADR-0079 confines it to the hex bar) | `crates/rumi-ccx/tests/pretension.rs::pretension_section_card_on_a_hex_bar` |

## Non-goals

- A cut named by a face tag: Gmsh's face map refuses names on interior surfaces (`rumi-mesh-gmsh`, lib.rs:136), and bonds already name an interface by its two solids (ADR-0067); the request names the cut's two regions, which is how this plan reads R10's "tagged cut face" (decided below).
- `*PRE-TENSION SECTION` on tets: ADR-0079 (the user, #3122) keeps the tet reference on `*EQUATION` until the card's 20-fold miss on tets is explained; finding that cause is not R10's outcome.
- A curved or non-planar cut, a cut through more than two regions, a bolt modelled as one solid: the section's normal is the cut's area-weighted normal, meaningful for a plane; `split_interface` refuses a third region on the rim.
- Pretension with general materials (`general_materials`): refused `not_implemented`, as ties are (AU); one wiring item when a row needs it.
- Pretension on hexes or wedges through `structural_static`: the run refuses them until AX; O5's hex bar is a `rumi-fem` solve in the test.
- A pretension on a pair the thermal run joined (`joints`), or a bond and a pretension on one pair: refused; a preloaded bondline is not R10's.
- Contact, friction or a preload that changes under load (a nonlinear joint), a prescribed opening (ADR-0079, Alternatives), several load steps (preload then service load): next plans when a row asks.
- A stress field in the VTK output: `write_vtk` carries temperature and displacement; the demo reads `export.json`.
- Ties in requests: AX adds them with its mesher (plan #3227, Non-goals).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #542 `inp.rs` attributes facts to an unread manual | related | items 9 and 11 edit `inp.rs` but cite the 2.23 manual for their own cards; the old attributions are not AV's; left open |
| #567 `rumi-ccx` `Error::Model` docs omit causes | related | items 9 to 11 add their own causes to the list; the older omissions stay open |

## Constraints and assumptions

- ADR-0079 as accepted: the section is rows `u_s = u_m + g n` per duplicated pair, all three components, `g` one extra retained dof per section, generalized force −F for a tension F, `g` < 0 under tension.
- The cut's node duplication is `rumi_mesh::split_interface` (ADR-0067): `b` (the request's second region) gets the copies; `n` points from a to b, so the section's `g` and normal follow the request's order. A support on b's side of the cut fixes copies: hold side a, or swap `between` (the guide says so).
- The normal is the area-weighted mean of the cut's a-side triangle normals, each oriented by its owning tet (`outward_sign`), unit length; no planarity decision is made, so no predicate and no tolerance are needed (CLAUDE.md, Exact predicates; a non-planar cut is a non-goal).
- Assumption: the joint's shank stress at the cut approaches F/A as the mesh is refined (the shank is prismatic between head and nut, so the field there is uniaxial apart from the end effects); item 6 measures the miss at `s` and `s/2`. A miss that does not fall is a CR and the course check's switch signal.
- Assumption: `ccx` 2.23 takes a gap as an unattached reference node's dof 1 in `*EQUATION` with its `*CLOAD`, as AR's spike did on the bar (#3059: `g` equal).
- Acceptance tests written skipped call today's entry points and swap to the new ones at their unskip (plan #3227's pattern): an ignored test still compiles. O2's bound line is added by item 6, which adds the constant.
- Gmsh tests fail, never skip, without the venv (CLAUDE.md); CalculiX tests likewise.

## Decisions

- ADR-0079 (linear MPCs by elimination, the pretension section, the sign), ADR-0067 (interfaces split by region pair), ADR-0019 (mounts), ADR-0016 (CalculiX the external oracle), ADR-0002 (the CalculiX manual read as documentation only), ADR-0018 (the field export: unchanged; `pretension.json` is a run file beside it), ADR-0011 (tests immutable: no existing assertion changes).
- No new ADR: the cut by region pair and the normal from the cut are inside ADR-0079 and ADR-0067's decisions (headless decision, Change log).
- Core changes approved with this plan: `rumi-core::tolerance` gains `PRETENSION_SHANK_REL` (item 6); `agent_docs/oracles/calculix.md` gains the gap reference node (item 9) and `*PRE-TENSION SECTION` (item 11). The public API phos consumes is not broken: `structural_static` gains an optional field, every existing request names the run it always did; `rumi_ccx` gains entries and keeps `run_static_tied`'s signature.

## Milestones

### M1: a pretension through `structural_static`, bar and joint GitHub: `P3304 M1: Pretension through structural_static`

Demo: `rumi structural_static` on the bar with `pretension` prints a run id; `pretension.json` shows `g_mm` = −2.5e-3 mm
(F 1000 N, L 50 mm, E 200 GPa, A 100 mm²) and `export.json`'s `sigma_Pa` reads σ_zz = 1e7 Pa at every node; on the
meshed joint, `g_mm` < 0, the mean shank stress at the cut against F/A at `s` and `s/2`, and the mount forces near 0, from
item 6's record. Proves: O1, O2, O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3305 | O1 to O3 acceptance tests, skipped | forced (`workflow.md`, TDD: the first item writes them skipped; they call today's entries and swap at the unskip, as plan #3227) | `crates/rumi-mcp/tests/pretension.rs` (new) | O1 to O3 (ignored) | |
| #3306 | `rumi_fem::pretension_rows` and `cut_normal` | `pretension_rows(pairs: &[(copy, original)], normal, gap)` gives three rows per pair (`u_copy,c = u_orig,c + n_c g`), and `cut_normal(mesh, &Interface)` the unit area-weighted normal from a's triangles oriented by `outward_sign`, because the split and the solve already exist and only the rows are new, and pairs plus a normal serve both a tet interface and item 11's hex layer, which has no `Interface`; considered `pretension_rows(&Interface)`, ruled out because `split_interface` is tet-only | `crates/rumi-fem/src/pretension.rs` (new), `crates/rumi-fem/src/lib.rs`, `crates/rumi-fem/README.md` | `pretension::tests::{rows_join_each_copy_to_its_original, split_bar_hits_the_closed_form}`: a Kuhn-cell box split as `interface.rs`'s tests and solved with `solve_elastic_constrained`, `g` = −FL/(EA) and σ = F/A within `MPC_ROUND_OFF_REL` | |
| #3307 | `rumi_structural::run_static` takes `StaticOptions::pretension` | `Pretension { between: [String; 2], force: Force }` entries join the one ordered split list after the bonds (the split branch runs with joints, bonds or pretension); `interfaces.json` lists a pretension split with its `pretension` index and no `bond`; `fem_bonds` skips it; rows appended to the ties' rows, `gap_force` −F each; `pretension.json` (`[{"between", "force_n", "normal", "area_mm2", "g_mm"}]`) written to the run; run input `pretension` only when non-empty (existing run ids hold); refusals `Error::Failed { what: "pretension" }` naming `pretension[i]` and the pair (split errors, a pair a bond or joint names, a force not positive and finite, a support fixing a copy, checked before the solve as `tie_constraints` does) and `NotImplemented` with `general`, because bonds and ties entered this way; considered a separate split path for sections, ruled out because the copies' ids depend on the one split order (ADR-0067) | `crates/rumi-structural/src/lib.rs`, `crates/rumi-structural/README.md` | `crates/rumi-structural/tests/pretension.rs::{bar_pretension_closed_form, no_pretension_keeps_the_run_id, a_bonded_pair_is_refused, a_fixed_copy_names_the_support}` | #3306 |
| #3308 | `structural_static`'s `pretension` request field, documented | `"pretension": [{"between": [a, b], "force_n": F}]` beside `bonds`, refusals mapped to `invalid_request` as bonds' are, because an agent already knows the `between` form; considered `{"cut": "<tag>"}`, ruled out by the face map (Non-goals). Invocation: `rumi structural_static req.json --runs runs/` with that field prints the run id as today; `runs/<id>/pretension.json` holds `[{"between": ["metal", "glass"], "force_n": 1000, "normal": [0, 0, 1], "area_mm2": 100, "g_mm": -0.0025}]`; `"force_n": 0` prints `error: invalid_request: pretension[0]: force_n must be positive and finite` | `crates/rumi-mcp/src/tools.rs`, `docs/agent-guide.md` (a Pretension section: the field, the sign of `g_mm`, `pretension.json`, hold side a or swap `between`; the `interfaces.json` sentence; the errors table) | `crates/rumi-mcp/tests/tools.rs::structural_static_schema_lists_pretension`, `crates/rumi-mcp/tests/pretension.rs::force_must_be_positive` | #3307 |
| #3309 | The scripted bolted joint | `bolted_joint.py` as `two_slab.py`: Gmsh `occ` boxes and cylinders, two plates with a clearance hole, the bolt fused as two solids (`bolt_head`: head and the shank above the cut; `bolt_nut`: the shank below and the nut) meeting on a plane across the shank away from the plates' interface, PRODUCT names rewritten, `FILE_NAME` pinned (byte-identical regeneration, SHA-256 in `fixtures/README.md`), and `bolted_joint.faces.json` naming one plate face for the thermal run's fixed temperature, because the repo's fixtures are scripted that way and a clearance hole keeps the cut's rim to the two bolt regions (`split_interface` refuses a third); considered an Onshape export, ruled out because it needs the human and cannot name the two bolt solids | `fixtures/step/bolt/bolted_joint.py`, `fixtures/step/bolt/bolted_joint.step`, `fixtures/step/bolt/bolted_joint.faces.json`, `fixtures/README.md` | `crates/rumi-mcp/tests/pretension.rs::bolted_joint_meshes_with_its_cut`: regions `plate_top`, `plate_bottom`, `bolt_head`, `bolt_nut`; `split_interface(bolt_head, bolt_nut)` succeeds with every shared triangle on the cut plane (within `COINCIDENT`) | |
| #3310 | `PRETENSION_SHANK_REL`: the joint's shank-stress bound, measured | O2's mean shank stress and the mount forces measured on the joint at `s` and `s/2` (O2's helper, run once at each size, printed), the constant set to twice the miss at `s` with that justification, the miss at `s/2` required below the miss at `s` and the mount forces within `MPC_ROUND_OFF_REL · F` (else a CR and the course check's signal), O2's bound line added, because a stress near a joint is a discretization bound the repo records with its measurement (`TIE_COLLOCATION_REL`'s precedent); considered reusing `TIE_COLLOCATION_REL`, ruled out because it bounds a tie on another bar | `crates/rumi-core/src/tolerance.rs` (Core, with its inline test), `agent_docs/knowledge/15-mpc-ties-and-pretension.md` (a section: the joint's numbers and the command that made them), `crates/rumi-mcp/tests/pretension.rs` | `tolerance::tests` (the new constant beside its neighbours); O2 | #3308, #3309 |
| #3311 | Unskip O1 to O3 | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-mcp/tests/pretension.rs` | O1 to O3 | all above |

### M2: the joint checked against CalculiX GitHub: `P3304 M2: The joint checked against CalculiX`

Demo: the O4 and O5 tests green; a table of rumi's and CalculiX's `g` on the joint with their displacement difference,
and the hex bar's opening from `*PRE-TENSION SECTION` against rumi's `g`. Proves: O4, O5

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3312 | O4 and O5 acceptance tests, skipped | forced (`workflow.md`, TDD: the first item writes them skipped; they call today's entries and swap at the unskip) | `crates/rumi-ccx/tests/pretension.rs` (new) | O4, O5 (ignored) | #3311 |
| #3313 | The deck: a declared gap as a reference node | `Model::gaps` declares each gap; a gap row is written only when its gap is declared (an undeclared one is refused as today, so `equation_cards` holds as written); each gap a node after the mesh's nodes in its own `NSET=NGAP` (not `NALL`), its dof 1 the `g` term; `Step::Static` gains the gap forces as `*CLOAD` on it and `*NODE PRINT, NSET=NGAP`, because AR's spike ran that deck (#3059: `g` equal) and keeping the node out of `NALL` leaves every existing print and reader alone; considered lifting the gap refusal, ruled out because it changes an existing assertion (ADR-0011) | `crates/rumi-ccx/src/inp.rs`, `agent_docs/oracles/calculix.md` (Core: the gap node, its set and its sign) | `inp::tests::declared_gap_writes_a_reference_node` (oracle: spec CalculiX 2.23 manual `*EQUATION` 7.56, `*CLOAD`, `*NODE PRINT`) | #3312 |
| #3314 | The run: `run_static_gapped` and the gap's read | a new `run_static_gapped(mesh, case, temperature, equations, gap_force, runs_root)` returning the displacements and each `g`, with `dat` reading the `NGAP` block, because `run_static_tied`'s callers and `tests/tie.rs` stay untouched; considered adding `gap_force` to `run_static_tied`, ruled out because that changes a public signature AX also calls | `crates/rumi-ccx/src/lib.rs`, `crates/rumi-ccx/src/dat.rs`, `crates/rumi-ccx/README.md` | `dat::tests::reads_the_gap_block` (oracle: fixture, a `.dat` block in `ccx` 2.23's print layout) | #3313 |
| #3315 | `*PRE-TENSION SECTION` on a hex section | `Model` gains sections (the cut's `C3D8` faces as a `*SURFACE`, the normal, a reference node, the force as `*CLOAD`), refused on a tet face (ADR-0079), and a run entry returning the reference node's opening through item 10's read, because R10's oracle is the card against rumi on the same mesh and it is exact only on `C3D8` (#3106); considered keeping the hex deck as text in the test, ruled out because the row names `rumi-ccx` `*PRE-TENSION SECTION` | `crates/rumi-ccx/src/inp.rs`, `crates/rumi-ccx/src/lib.rs`, `agent_docs/oracles/calculix.md` (Core: the card, its sign, tets refused) | `inp::tests::pretension_section_card_on_hex_faces`; O5 | #3314 |
| #3316 | Unskip O4 and O5 | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-ccx/tests/pretension.rs` | O4, O5 | all above |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The joint's shank stress does not converge to F/A under a halving | O2's bound has no basis | item 6 measures in M1, before the constant exists; a miss that grows is a CR and the course check's signal |
| `ccx` misreads an unattached reference node | O4 blocked | AR ran the same deck on the bar (#3059); item 9's deck test and item 10's read first |
| `*PRE-TENSION SECTION`'s hex face labels or surface form differ from the spike's | O5 blocked | #3106 ran the card on a `C3D8` bar exact; item 11 copies that deck's form |
| Gmsh's fragment leaves a third region on the cut's rim | O2 refused | a clearance hole and a cut away from the plates' interface; item 5's test checks the split |
| Existing run ids or outputs move | phos's runs change | `pretension` absent leaves the run input as today (item 3's `no_pretension_keeps_the_run_id`, every existing test) |

Kill rows (roadmap): AR, AU / R9, R10 (after one CR the joint differs from CalculiX beyond the mesh's own error) and
AP to AZ (the row passes four times its planned items, 48).

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-12-15 headless: the cut is named by its two regions (`between`, as bonds), not a face tag, because Gmsh's face map refuses names on interior surfaces; the plan reads R10's "tagged cut face" as this and leaves the roadmap's wording (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-12-15 headless: `*PRE-TENSION SECTION` is checked on a structured hex bar only and the joint against `*EQUATION`, as ADR-0079 (accepted by the user on #3122) requires (row: as above).
- 2026-12-15 headless: the joint goes in `fixtures/step/bolt/`, since tests that read every file of `fixtures/step/` count them (row: as above).
- 2026-12-15 headless: plan critic (fable) applied: demo `g` corrected to −2.5e-3 mm (finding 1); the gap deck declared by `Model::gaps` in its own node set so `equation_cards` holds (2, 3); the run and `.dat` read split into their own item with a new entry (2, 3, 5); `pretension_rows` takes pairs and a normal, `cut_normal` reuses `outward_sign` (4); `interfaces.json`, `fem_bonds` and the split branch handle sections, a fixed copy is refused by name (6, 7); skipped tests call today's entries, O2's bound added by the constant's item (8); demo from `export.json`, not a VTK (9); the tolerance test inline (10); the refusal outcome proved in M1 (11); mount forces measured (13); shank stress read at the cut's nodes from `export: regions` (14); the STEP's SHA-256 recorded (15); the joint's measurement moved into M1 so the course check tests the riskiest assumption (16) (row: as above).
- 2026-12-15 headless: critic finding 12 rejected: editing R10's outcome text is the user's (deviating from the roadmap); the plan states its reading of "tagged cut face" in Non-goals and the PR, and the measured `PRETENSION_SHANK_REL` is the row's "registry bound" (row: as above).
