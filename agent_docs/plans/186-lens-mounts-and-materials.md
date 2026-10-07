# Plan #186: Lens mounts and materials: verified bugs, mounts by face name, nodal stress, rumi-materials

Status: done 2026-10-06
Branch: `plan/186-lens-mounts-and-materials`   PR: #203   Depends on: plan #133   Roadmap: `agent_docs/roadmap.md`, row E

## Problem

Plan #133 left three verified bugs: a convective face's reported heat flow mixes in the fixed face's flow
where the two share an edge (#175), which a mount on a convective face hits; a non-finite displacement is
reported as an element-stress failure (#184); and a UTF-8 face name is silently mis-named under a non-UTF-8
locale (#159), the silent mis-name plan #133's O1 forbids. Beyond them, a lens assembly cannot be held the
way it is built: `run_static` supports only zero-displacement rollers on axis-aligned planes, with no fixed
face, no prescribed displacement, no kinematic (3-2-1) point support, and no selection by face name. Stresses
exist only per tet, and the thermo-mechanical properties of the barrel, spacers and ring have no cited home
(E2-03), with the OQ-10 question (how rumi and phos-core key materials) still open. None of this needs the
Onshape STEP (E1-07, #132), so it all runs on the stand-in fixtures.

## Outcomes

Oracle: where the expected values come from (`agent_docs/agents/workflow.md`, Oracles). R3's roadmap oracle is
the Onshape STEP and phos-core reading it (the "Lens assembly" row's exit), so O1–O7 are new and the user's to
approve.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A convective tag's reported flow is its convective flow, also where it shares an edge with a fixed tag (#175) | Given a temp copy of `fixtures/step/two_slab.step` with a `two_slab.faces.json` that adds `"metal:x0": [0, 5, 15]` (the metal's x = 0 face, which shares an edge with the base), k = 167 W/(m·K) in `metal` and 1.1 W/(m·K) in `glass`, 300 K fixed on z = 0, convection h = 100 W/(m²·K) to T∞ = 350 K on `metal:x0`, q = 0, mesh size 5 mm; when `rumi_thermal::run_steady_with_convection` runs; then `reactions.json`'s flow for `metal:x0` equals Σ over its boundary triangles of h·A·(T∞ − T̄), T̄ the mean of the triangle's three nodal temperatures from `nodal.json`, within `HEAT_FLOW_REL` (`crates/rumi-thermal/tests/tolerances.rs`, round-off), and the fixed tag's flow is its negative within the same tolerance | `closed-form` the Robin flux of a temperature linear on each triangle, ∫ h (T∞ − T) dA = h·A·(T∞ − T̄) (exact: the consistent Robin terms integrate a linear T exactly; Zienkiewicz, Taylor and Zhu, 7th ed., ch. 3); `property` energy balance with q = 0 | `crates/rumi-thermal/tests/convective_flow.rs::convective_flow_excludes_fixed_flow` |
| O2 | A non-finite displacement fails the structural run as an elastic-solve failure naming the node and component, not as an element-stress failure (#184) | Given a `u` with `f64::NAN` in node 1's y component; when `run_static`'s finiteness check runs on it; then it returns `Error::Failed { what: "elastic solve", .. }` whose detail names node 1 and `y` | `spec` #184's fix and roadmap row D's run-output invariant (#131: a non-finite value fails the run, naming its stage) | `crates/rumi-structural/src/lib.rs::tests::non_finite_u_is_an_elastic_solve_failure` |
| O3 | A UTF-8 face name names its face under a Latin-1 locale (#159) | Given a temp copy of `two_slab.step` with `two_slab.faces.json` = `{"gléss:top": [5, 5, 50]}` written as UTF-8; when `mesh_step_with` runs `mesh.py` through an executable `sh` wrapper the test writes in its temp dir and passes as `python` (`exec env LC_ALL=en_US.ISO8859-1 PYTHONUTF8=0 python3 "$@"`), so `LC_ALL=en_US.ISO8859-1` and `PYTHONUTF8=0` (#159's reproduction); then `names.json` names the z = 50 face `gléss:top` (not `glÃ©ss:top`) | `spec` `agent_docs/oracles/gmsh.md`: `faces.json` is UTF-8; input is #159's recorded reproduction | `crates/rumi-mesh-gmsh/src/lib.rs::tests::faces_map_utf8_name_under_latin1_locale` |
| O4 | A kinematic 3-2-1 point mount holds a part without stressing it | Given `two_slab.step` at a uniform 320 K, t_ref = 300 K, both regions E = 70 GPa, ν = 0.33, α = 23e-6 /K, mounts `Point` (0, 0, 0) fixing x, y, z, `Point` (10, 0, 0) fixing y, z, `Point` (0, 10, 0) fixing z (box corners, so mesh nodes); when `rumi_structural::run_static_with` runs; then every node's u = α·ΔT·(x, y, z) within `DISPLACEMENT_MM` and every tet's stress components are under `STRESS_REL`·E·α·ΔT | `closed-form` free thermal expansion u = αΔT·x (exact for Tet4, plan #4 O2); `property` a statically determinate (3-2-1) support removes the six rigid-body motions and adds no stress (Yoder, *Opto-Mechanical Systems Design*, kinematic mounting) | `crates/rumi-structural/tests/kinematic_mount.rs::kinematic_321_free_expansion` |
| O5 | A fixed face and a prescribed displacement, selected by face name, give the series-spring column | Given `two_slab.step` at a uniform 300 K = t_ref, ν = 0, `metal` E = 70 GPa, `glass` E = 80 GPa, mounts `Face` `metal:bottom` fixing x, y, z to 0 and `Face` `glass:top` fixing z to −0.01 mm; when `run_static_with` runs; then u_x = u_y = 0 and u_z = −δ·(z/E_m)/(30/E_m + 20/E_g) for z ≤ 30 mm, −δ·(30/E_m + (z − 30)/E_g)/(30/E_m + 20/E_g) above, δ = 0.01 mm, within `DISPLACEMENT_MM`; every tet has σ_zz = −δ/(30 mm/E_m + 20 mm/E_g) = −14.74 MPa and the other components zero, within `STRESS_REL`; and a mount naming `metal:botom` fails naming it | `closed-form` two bars in series under an end displacement, ν = 0 (piecewise-linear u, exact for Tet4 with the interface a mesh face, as plan #60 O2) | `crates/rumi-structural/tests/face_mounts.rs::fixed_and_prescribed_series_column` |
| O6 | A structural run can write nodal stresses averaged per region, never across a bonded interface | Given plan #133 O4's set-up (`two_slab.step` at 320 K, t_ref = 300 K, ν = 0, `metal` E = 70 GPa, α = 23e-6, `glass` E = 80 GPa, α = 7e-6, rollers on z = 0 and the four sides) with `nodal_stress: true`; when `run_static_with` runs; then `stress_nodal.json` gives, per region, every node of that region σ_xx = σ_yy = −E·α·ΔT of that region and the other components zero, within `STRESS_REL`, an interface node once in each region with that region's value; with `nodal_stress: false` no `stress_nodal.json` is written | `closed-form` plan #133 O4's laterally constrained bimaterial column: element stress is uniform per region, so its per-region average is the same | `crates/rumi-structural/tests/nodal_stress.rs::nodal_stress_per_region` |
| O7 | The mount metal's thermo-mechanical properties come from one cited record, looked up by name within its validity range; properties stay by value at every solver API (OQ-10, ADR-0020) | Given `rumi_materials::lookup("6061-T6", 293.15 K)`; then it returns E, ν, ρ, α, k and cp equal to MIL-HDBK-5J's 6061-T6 values (tabulated values exactly after the unit conversion the citation states; values read off a figure within `READ_OFF_REL`, a tolerance in `crates/rumi-materials/tests/tolerances.rs` justified by the figure's grid) with a citation naming each table or figure and page; at a temperature outside the record's validity range, and for `"6061-T7"`, it returns an error naming the material (and the range, or the known names); and `rumi_mesh::per_region` with two regions missing from the map fails naming both (#107) | `url` MIL-HDBK-5J (2003), 6061 section, the public-domain handbook (the item records the table and page); `spec` #107 | `crates/rumi-materials/tests/lookup.rs::aluminium_6061_t6_record`, `crates/rumi-mesh/src/lib.rs::tests::per_region_names_every_missing_region` |

## Non-goals

- Mount directions off the global axes (local frames, skewed rollers, a radial constraint in a cylindrical
  barrel): next plan that needs one. ADR-0019 records the rotated-nodal-frame extension; O4 and O5 need only
  global components, and the lens assembly is modelled in its optical frame (+Z axis).
- Penalty and Lagrange-multiplier mounts, MPCs tying nodes together (a bonded ring to a barrel without a shared
  mesh): no outcome needs them; conformal meshes bond parts (plan #60).
- Mount reaction forces in an output file: no outcome reads them; O4's "adds no stress" is checked on σ.
- Nodal stress in `export.json`: ADR-0018's format stays; `stress_nodal.json` sits beside `stress.json` until
  phos-core's birefringence asks for it.
- Glass thermo-mechanical records in rumi, and a test that every phos-core catalog glass resolves (E2-03 as
  written): replaced by O7 under the recommended OQ-10 answer (Decisions). phos-core already holds them
  (`phos-core/materials/src/models.rs`, `Mechanical`, from AGF `ED`/`MD`), and only 144 of its 2349 catalog
  glasses carry E, ν, k and cp (Schott's `MD` lines), so "every glass resolves" cannot hold from the catalogs.
- A TOML (or any file) loader for materials: no outcome reads a file; it would add the `toml` dependency (the
  user's). The seed set is a cited const table.
- Temperature-dependent properties: one constant record per material over its validity range; the lens
  assembly's 290–330 K range sits inside it.
- A seed set beyond 6061-T6: OQ-8's barrel, spacers and ring are aluminium; more when an assembly needs them.
- The `rumi-mesh-gmsh` `lib.rs` and `rumi-mesh` export-test nits (#145, #153, #154): "Lens assembly", which
  rewrites those files (roadmap).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #175 | absorb | `#175 reuse` in M1 (rumi-fem part) and its follow-up item (rumi-thermal part) |
| #184 | absorb | `#184 reuse` in M1 |
| #159 | absorb | `#159 reuse` in M1 (`faces.json` and `params.json` read as UTF-8) |
| #158 | supersede | the same fix as #159; closes as fixed by it |
| #160 | absorb | `#160 reuse` in M1 |
| #152 | absorb | `#152 reuse` in M1 |
| #166 | absorb | `#166 reuse` in M1, option (b): rumi-thermal rejects a negative h, rumi-fem's `Error` unchanged |
| #172 | absorb | rides #175 (rumi-fem `lib.rs`): the rustdoc sentence, the smaller fix (roadmap) |
| #167 | absorb | rides #175 (`robin` in `assemble.rs`, the lines #175 rewrites) |
| #179 | absorb | `#179 reuse` in M1 |
| #185 | absorb | rides #179 (`rumi-fem/tests/tolerances.rs`, a comment, no value changes) |
| #183 | absorb | `#183 reuse` in M3: `CLAUDE.md`'s invariant gains element and nodal stress; ADR-0014 stays the dated record (superseding it is the user's) |
| #98 | absorb | `CLAUDE.md` hooks line rides #183; the `ci.yml` comment rides #165's item |
| #165 | absorb | `#165 reuse` in M1 (`CONVENTIONS.md`), with #98's `ci.yml:4` comment |
| #107 | absorb | `#107 reuse` in M4: `rumi_mesh::per_region` names every missing region; rumi-thermal uses it |
| #116 | absorb | `#116 reuse` in M4: rumi-structural uses `per_region` |
| #145, #153, #154 | related | "Lens assembly" row (roadmap) |
| #91, #93, #94, #108, #114, #118, #119, #130, #132 | related | "Lens assembly" row |
| #35, #36, #37 | related | "Bending accuracy" row |
| #44 | related | the human's ADR-0011 verdict; no test here asserts a temporary `NotImplemented` guard |
| #79, #81, #87, #125, #128 | related | deferred by the roadmap (CI off, `scripts/` Core, workflow level) |

## Constraints and assumptions

- No existing assertion, tolerance or expected value changes (ADR-0011). `run_static` keeps its signature
  and delegates to the new `run_static_with`; `rumi_fem::Conduction` gains a field and keeps `reaction`'s
  meaning (its README sentence on a node both fixed and convective stays true).
- `run_static_with` takes one `StaticInput` struct (t_ref, materials, body force, rollers, mounts,
  `nodal_stress`): eight arguments would trip clippy's `too_many_arguments` under `-D warnings`. The struct
  has every field from M2 on, so no later field breaks M2's tests; `nodal_stress: true` returns
  `Error::NotImplemented` until M3 (`CLAUDE.md`, No fake numbers; no test asserts the guard, #44).
- Mounts constrain global displacement components by elimination, the path rollers use
  (`rumi_fem::solve_elastic`'s `fixed`), so `rumi-fem` needs no mount code (ADR-0019). Solid Tet4 nodes have
  no rotations, so "pinned" and "fixed" coincide on a face; ADR-0019 says so and offers no separate kind.
- A `Point` mount must lie on a mesh node within `rumi_core::tolerance::COINCIDENT`, or the run fails naming
  the point: no silent snap to the nearest node. A component given two different values at one node (an edge
  shared by two mounts) fails naming both mounts; equal values are fine.
- A mount names a face by its boundary tag (`names.json`'s name, or `gmsh:<id>`); an unknown name fails listing
  the known ones.
- Nodal averaging is the volume-weighted mean of the constant Tet4 stresses of the tets around a node within
  one region (`mesh.regions`); a node on a bonded interface has one value per region.
- `en_US.ISO8859-1` exists on macOS (checked: `locale -a`); O3 sets it on the `python3` subprocess only, through a
  wrapper passed as `mesh_step_with`'s `python`, never the test process (edition 2024's `set_var` is `unsafe`).
  The venv's Python 3.13 honours the locale encoding (UTF-8 mode is default only from 3.15).
- MIL-HDBK-5J is public domain and gives 6061-T6's E, ν, ρ, α, k and cp. The item that types them reads the
  handbook (table and page in the citation) and returns a CR if it cannot: values are never typed from
  memory (`CLAUDE.md`, No fake numbers; `agent_docs/knowledge/05-ai-failure-modes.md`).
- phos-core and phos depend on no rumi crate today (checked: no `rumi` in their manifests), so the public API
  changes below need no follow-up there.
- Gmsh stays a subprocess; tests that mesh fail without it, never skip.

## Decisions

Relies on ADR-0006, 0007, 0009, 0010, 0011, 0014, 0016, 0018. Writes two:

- ADR-0019 Mount idealizations (M2): mounts are `Face` (a named boundary tag, any of x, y, z given a value) and
  `Point` (a mesh node, the same), resolved to global displacement components and eliminated, as rollers are.
  Fixed is `Face` with all three zero; kinematic 3-2-1 is three `Point`s; pinned equals fixed for solid Tet4.
  Considered penalty (a stiffness factor that is a tolerance with no physical value, and ill-conditioning)
  and Lagrange multipliers (an indefinite system: faer's Cholesky no longer applies). Directions off the
  axes, when needed, extend it by rotating the node's three components into a local frame before
  elimination, which keeps K symmetric positive definite. The premise (global elimination) is the code the
  rollers already run, so it is written `accepted` with this plan's approval.
- ADR-0020 Materials by value (M4), resolving OQ-10 if the user picks `byvalue`: every solver API takes
  properties by value per region (as `run_static` and `run_steady_*` already do); phos-core owns glass records
  (its `Mechanical`, read from AGF `ED`/`MD`) and passes them by value; `rumi-materials` holds cited records of
  non-optical materials, looked up by name within a validity range, never a cross-repo key. Considered the
  adopted default (a shared name key; the roadmap's own discussion lists its silent failures) and a stable id
  with a mapping table (needs a table for 2349 glasses that phos-core already keys). Written `accepted` with
  the user's answer.

Roadmap edits, approved with this plan (the user's: they change row E's exit criterion and close a kill
criterion): E's exit criterion "E2-03 resolve test green" becomes "6061-T6 looks up its cited record (O7)";
OQ-10's row is answered (ADR-0020); the kill criterion "E / R3" (E2-03's resolve test fails) is removed as
answered; R3's Plan column unchanged.

Core changes, approved with this plan:

- `crates/rumi-mesh-gmsh/src/mesh.py` and `agent_docs/oracles/gmsh.md` (#159, #160, #152): UTF-8 reads,
  `RecursionError` as `not JSON`, duplicates checked at the top level only. Failures on bad input only, so the
  protocol stays v3; `mesh.py` is a hashed run input, so mesh run ids change, which no test asserts.
- `rumi-core` units: `Density` (kg/m³) and `SpecificHeat` (J/(kg·K)), already in `CONVENTIONS.md`'s table.
- `CLAUDE.md` (#183: the output invariant names element and nodal stress; #98: the hooks line),
  `CONVENTIONS.md` (#165), `.github/workflows/ci.yml` (#98, the line 4 comment). `CLAUDE.md` and
  `.github/workflows/` are `merge.sh` security triggers, so the user merges this plan's PR.
- `Cargo.toml` `members` gains `crates/rumi-materials` (no `[workspace.dependencies]` change, no new
  dependency).
- `agent_docs/adr/` gains ADR-0019 and ADR-0020.
- Public API (no phos crate calls it): `rumi_fem::Conduction` gains the per-face convective flow, and
  `rumi_fem::nodal_stress` (new); `rumi_structural::run_static_with`, `StaticInput`, `Mount` (new);
  `rumi_mesh::per_region` (new); `rumi_materials` (new crate).

## Milestones

### M1: Verified bugs closed ✅ done 2026-10-06   GitHub: `P186 M1: Verified bugs closed`

Demo: `cargo test -p rumi-thermal --test convective_flow -- --nocapture` prints the convective and fixed
flows and their Robin-flux check; `cargo test -p rumi-mesh-gmsh faces_map_utf8 -- --nocapture` prints the
name `names.json` holds under Latin-1; `cargo test -p rumi-structural non_finite_u`.   Proves: O1, O2, O3

M1 also closes the doc and cleanup issues the roadmap row absorbs (#166, #179, #185, #165, #98's `ci.yml` line): they serve no outcome of their own, and ride here because the row absorbs them in the files it touches. M1's acceptance tests are the fixes' own tests, one per bug, written red by the item that fixes it (plan #133
M1's precedent): a skipped copy first would only be unskipped by the same item.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #175 reuse | `solve_conduction_with` returns each `ConvectiveFace`'s flow per node, Σ (f_h − H T) over its triangles, in `Conduction::convective` (one node → `HeatFlow` map per face, in input order); `reaction` unchanged. `robin` keeps one h·A scalar per triangle (#167). `ConvectiveFace`'s rustdoc says a triangle in two faces gets both terms (#172) | per face per node because rumi-thermal needs both: a face's total for its tag, and the convective part at a fixed node to subtract from that node's reaction; considered a per-face total only, which leaves the fixed tags' split wrong at the shared edge nodes | `crates/rumi-fem/src/assemble.rs`, `crates/rumi-fem/src/lib.rs` (+ `README.md`) | `crates/rumi-fem/src/assemble.rs::tests::convective_flow_is_the_robin_flux` (one tet, #175's set-up: the face's flow equals h·A·(T∞ − T̄)) | |
| #188 | rumi-thermal writes each convective tag's flow from `Conduction::convective`, and splits only the remaining (fixed) part of a node's reaction among its fixed tags; O1's test, red first | forced (#175's fix; O1) | `crates/rumi-thermal/src/lib.rs` (+ `README.md`), `crates/rumi-thermal/tests/convective_flow.rs` | O1 | #175 |
| #166 reuse | `run_steady_with_convection` rejects a negative or non-finite h: `Failed { what: "convection", detail: "face <tag>: h = <h> W/(m²·K) is negative" }` | forced (roadmap row E absorbs #166 and has the plan pick): option (b) because the check sits with rumi-thermal's other input checks (materials, tag names) and leaves rumi-fem's public `Error` enum unchanged; considered (a), a rumi-fem variant, which breaks exhaustive matches for no caller that bypasses rumi-thermal | `crates/rumi-thermal/src/lib.rs` (+ `README.md`) | `crates/rumi-thermal/src/lib.rs::tests::negative_h_is_an_error_naming_the_face` | #188 |
| #184 reuse | `run_static` checks u after the solve: a non-finite component is `Failed { what: "elastic solve", detail: "non-finite u at node <n> component <c>" }`, in a small fn tested without a mesh; O2's test | after the solve because it catches every input that reaches a non-finite u, not only a NaN body force; considered rejecting `body_force` up front (#184's other option), which misses any other source | `crates/rumi-structural/src/lib.rs` (+ `README.md`) | O2 | |
| #159 reuse | `mesh.py` reads `faces.json` and `params.json` with `encoding="utf-8"`; O3's test runs `mesh.py` with `LC_ALL=en_US.ISO8859-1`, `PYTHONUTF8=0` on the subprocess | forced (`gmsh.md`: `faces.json` is UTF-8; #159's fix) | `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/src/lib.rs` | O3 | |
| #160 reuse | A `faces.json` nested past Python's recursion limit fails as `faces.json: not JSON: ...`, no traceback | forced (#160's fix: `RecursionError` in the `except` tuple; plan #133 O1's "no Python traceback") | `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/src/lib.rs` | `crates/rumi-mesh-gmsh/src/lib.rs::tests::faces_map_deeply_nested_is_not_json` | #159 |
| #205 | `gmsh.md`'s `not JSON` bullet names JSON nested past Python's recursion limit | forced (stale doc noticed by #160's worker; the Core change Decisions approve for #160) | `agent_docs/oracles/gmsh.md` | none (docs) | #160 |
| #152 reuse | A duplicate key inside a nested object no longer reports as a face given twice: the duplicate check runs on the top-level object only; `gmsh.md`'s error list says so | top-level check after load (`json.load` with a pairs hook that only records, then the duplicate check on the outermost object's pairs, the hook's last call) because a nested key is not a face, so naming it misleads; considered keeping the message (#152's other option), which names a non-face | `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/src/lib.rs` (+ `agent_docs/oracles/gmsh.md`) | `crates/rumi-mesh-gmsh/src/lib.rs::tests::faces_map_nested_duplicate_is_not_a_face` | #160 |
| #179 reuse | One `#[cfg(test)] #[path = "../tests/tolerances.rs"] mod tolerances;` in `rumi-fem`'s `lib.rs`; the three per-file copies and the `duplicate_mod` allow go; `STRESS_REL`'s comment names every reference scale (#185, comment only) | forced (roadmap row E absorbs #179 and #185; #179's fix; #185's wording, no value changes, ADR-0011 not engaged). Five files, each a one- or two-line edit of the same module path: one behaviour | `crates/rumi-fem/src/lib.rs`, `crates/rumi-fem/src/{assemble,elastic,stress}.rs`, `crates/rumi-fem/tests/tolerances.rs` | the existing `rumi-fem` unit tests, unchanged, compile and pass against `crate::tolerances` | #175 |
| #204 | `tests/tolerances.rs`'s module doc lists `tests/convective_flow.rs` among the targets that share it | forced (stale doc noticed by #188's worker; the doc lists every sharing target) | `crates/rumi-thermal/tests/tolerances.rs` | none (comment only) | #188 |
| #206 | O3's `python-latin1` wrapper exits non-zero naming the encoding it got when `locale.getpreferredencoding(False)` is not `ISO8859-1`, so a host without the locale fails the test instead of passing vacuously (review M1 round 1, finding 1) | a check in the wrapper because the test reaches the subprocess's locale only through it; considered skipping the test when the locale is missing, which hides the vacuous run the same way | `crates/rumi-mesh-gmsh/src/lib.rs` | `crates/rumi-mesh-gmsh/src/lib.rs::tests::latin1_wrapper_fails_without_the_locale` (new); `faces_map_utf8_name_under_latin1_locale` passes with unchanged assertions | |
| #207 | `mesh.py` writes `names.json` with `encoding="utf-8"` (review M1 round 1, finding 2) | forced (#159's fix on the one remaining open; `gmsh.md`: the files are UTF-8) | `crates/rumi-mesh-gmsh/src/mesh.py` | `crates/rumi-mesh-gmsh/src/lib.rs::tests::mesh_py_opens_every_file_as_utf8` (new: every `open(` in `mesh.py` names `encoding="utf-8"`); `faces_map_utf8_name_under_latin1_locale` passes unchanged | |
| #208 | `faces_map_utf8_name_under_latin1_locale` prints the boundary tag names it read from `names.json`, so M1's Demo command shows `gléss:top` (review M1 round 2, finding 1) | a `println!` in the test because the Demo line promises the name on screen; considered rewording the Demo line to "passes", which leaves the demo with nothing to read | `crates/rumi-mesh-gmsh/src/lib.rs` (test module) | `cargo test -p rumi-mesh-gmsh faces_map_utf8 -- --nocapture` prints a line containing `gléss:top`; assertions unchanged | |
| #209 | `gmsh.md` step 2 says `faces.json` is UTF-8 and step 4 says `names.json` is a UTF-8 list, so the spec two tests cite promises what they check (review M1 round 3, finding 1) | forced (the tests' cited oracle must state it; the Core change Decisions approve for #159) | `agent_docs/oracles/gmsh.md` | none (docs) | |
| #210 | `mesh_py_opens_every_file_as_utf8` also asserts `mesh.py` has at least one `open(` line, so it cannot pass vacuously (review M1 round 3, finding 2) | `assert!(n > 0)` because it guards the vacuous pass without pinning the file count; considered `assert_eq!(n, 3)`, which fails on any added UTF-8 file | `crates/rumi-mesh-gmsh/src/lib.rs` (test module) | a new `#[test]` that the count check rejects a source with no `open(`; `mesh_py_opens_every_file_as_utf8` stays green | |
| #165 reuse | `CONVENTIONS.md`'s units table gains `HeatTransferCoeff`; `ci.yml:4` reads "Off: flaky and not a gate; the orchestrator runs scripts/check.sh before each push (human, 2026-10-05)" (#98) | forced (roadmap row E absorbs #165 and #98, Core, listed in Decisions) | `CONVENTIONS.md`, `.github/workflows/ci.yml` | none (docs) | |

### M2: Mounts by face name and point ✅ done 2026-10-06   GitHub: `P186 M2: Mounts by face name and point`

Demo: `cargo test -p rumi-structural --test kinematic_mount --test face_mounts -- --nocapture` prints the
largest |u − αΔT·x| and |σ| under the 3-2-1 mount, the series column's u_z and σ_zz against closed form, and
the error for `metal:botom`; `tools/render/render.py` draws `result.vtk`'s u for the 3-2-1 run.   Proves: O4, O5

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #189 | ADR-0019 Mount idealizations, `accepted` with this plan (Decisions), with its site symlink and nav line | forced (`CLAUDE.md`: an `[ADR]` item is decided before the code that rests on it; `workflow.md`, Docs: each ADR is a symlink under `dev_docs/adr/` with a `zensical.toml` nav line) | `agent_docs/adr/0019-mount-idealizations.md`, `dev_docs/adr/0019-mount-idealizations.md` (symlink), `zensical.toml` | none (a decision; the full gate's `zensical build --strict` checks the nav) | |
| #213 | The roadmap's ADR line reads 0001–0019 and lists 0019 (mount idealizations) as accepted | forced (stale doc noticed by #189's worker; the line lists every ADR and its status) | `agent_docs/roadmap.md` | none (docs) | #189 |
| #190 | O4 and O5 acceptance tests, skipped citing the M2 unskip item; `StaticInput`, `Mount` and `run_static_with` exist returning `Error::NotImplemented` | forced (`workflow.md`, TDD: the first item writes them skipped; an API a skipped test calls exists first) | `crates/rumi-structural/tests/kinematic_mount.rs`, `crates/rumi-structural/tests/face_mounts.rs`, `crates/rumi-structural/src/lib.rs` | O4, O5 (skipped) | #189 |
| #214 | `tests/tolerances.rs`'s module doc lists `tests/kinematic_mount.rs` and `tests/face_mounts.rs` among the targets that share it | forced (stale doc noticed by #190's worker; the doc lists every sharing target) | `crates/rumi-structural/tests/tolerances.rs` | none (comment only) | #190 |
| #191 | `mount.rs`: resolve `&[Mount]` on a mesh to `(node, Axis, Length)` constraints; errors name an unknown face (listing the known), a point on no node, and a component two constraints give different values, over rollers and mounts merged (rollers first, as constraints): `solve_elastic` keeps the last of a duplicate `(node, axis)` silently (`crates/rumi-fem/src/elastic.rs:149-153`) | a separate module because resolution is pure and unit-testable on a two-tet mesh with no Gmsh; considered inline in `run_static_with`, which tests only through a meshed run | `crates/rumi-structural/src/mount.rs` (new), `crates/rumi-structural/src/lib.rs` (`mod` line) | `crates/rumi-structural/src/mount.rs::tests::{face_by_name, unknown_face_lists_known, point_off_node_is_an_error, conflicting_values_name_both_mounts, roller_and_mount_conflict}` | #190 |
| #192 | `run_static_with(thermal_run, &StaticInput, runs_root)`: rollers and mounts to constraints, solve, write as `run_static`; `run_static` delegates; run inputs `mounts` and `nodal_stress` hashed (a run with `stress_nodal.json` is a different run, ADR-0010); README gains `Mount`, `StaticInput`, an example | one struct because eight arguments fail clippy's `too_many_arguments` under `-D warnings`; considered a builder, which adds a type and methods for one call site. Invocation: `run_static_with(&thermal, &StaticInput { t_ref, materials: &m, body_force: [BodyForce::new(0.0); 3], rollers: &[], mounts: &[Mount::Face { name: "metal:bottom".into(), u: [Some(Length::new(0.0)); 3] }], nodal_stress: false }, root)?` returns the run id; the run dir holds `nodal.json`, `fields.json`, `stress.json`, `export.json`, `result.vtk` | `crates/rumi-structural/src/lib.rs` (+ `README.md`) | `crates/rumi-structural/tests/face_mounts.rs::no_constraint_is_an_elastic_solve_error` (a mount-free input fails as `elastic solve`, not silently; it meshes, so it needs Gmsh) | #191 |
| #193 | Unskip O4 and O5 | forced (`workflow.md`, TDD: the last item unskips them) | the two test files | O4, O5 | #189, #190, #191, #192 |
| #215 | `resolve` fails a mount with no component given, naming its label (review M2 round 1, finding 1) | a check where each mount's `u` is read, because that is where the label exists; considered rejecting it in `run_static_with`, which repeats the label logic | `crates/rumi-structural/src/mount.rs` | `crates/rumi-structural/src/mount.rs::tests::mount_with_no_component_is_an_error` (new) | |
| #216 | A `Point` within `COINCIDENT` of more than one node fails naming the point and the node ids (review M2 round 1, finding 2) | collect every node within `COINCIDENT` and fail on more than one, because picking one leaves the others free with no message; considered constraining every coincident node, which hides a mesh defect | `crates/rumi-structural/src/mount.rs` | `crates/rumi-structural/src/mount.rs::tests::point_on_two_nodes_is_an_error` (new) | #215 |
| #217 | `add` takes its constraint's source as `&str`, not `&dyn Fn() -> String`; messages unchanged (review M2 round 1, finding 3) | forced (the finding's fix: every label is already built eagerly) | `crates/rumi-structural/src/mount.rs` | the existing `mount.rs` unit tests, unchanged, plus `roller_and_mount_equal_are_one_constraint`, green on arrival (oracle: `spec` #191, ADR-0019) | #216 |
| #218 | The README's `run_static` bullet lists all five run inputs, `mounts` (empty) and `nodal_stress` (false) among them (review M2 round 1, finding 4) | forced (the finding's fix) | `crates/rumi-structural/README.md` | none (docs) | |
| #219 | The README's `run_static_with` bullet lists every `Error::Failed`, `mount` case, "no component given" and a point within `COINCIDENT` of more than one node among them | forced (stale doc noticed by #216's worker; the bullet lists every mount error) | `crates/rumi-structural/README.md` | none (docs) | #216 |
| #221 | A mount whose `u` gives a non-finite value is `Error::Failed`, `mount`, naming the mount, the axis and the value; `mount::resolve`'s doc, `run_static_with`'s rustdoc and the README list it (review M2 round 2, finding 3) | forced (the finding's fix: `is_finite` in the per-component loop before `add`, where the label exists) | `crates/rumi-structural/src/mount.rs`, `crates/rumi-structural/src/lib.rs` (rustdoc), `crates/rumi-structural/README.md` | `crates/rumi-structural/src/mount.rs::tests::non_finite_value_is_a_mount_error` (new; oracle: `spec` ADR-0019) | #217 |
| #220 | `run_static_with`'s rustdoc lists every `Error::Failed`, `mount` case, as the README does (review M2 round 2, finding 1) | forced (the finding's fix); lands in #221's commit, because `check-tests-touched.sh` refuses a rustdoc-only source diff | `crates/rumi-structural/src/lib.rs` | none (docs; rides #221's test) | #216 |
| #222 | A `Face` mount whose tag has no node is `Error::Failed`, `mount`, naming the mount; the three docs list it (review M2 round 2, finding 4) | forced (the finding's fix: `nodes.is_empty()` after the match) | `crates/rumi-structural/src/mount.rs`, `crates/rumi-structural/src/lib.rs` (rustdoc), `crates/rumi-structural/README.md` | `crates/rumi-structural/src/mount.rs::tests::face_with_no_node_is_an_error` (new; oracle: `spec` ADR-0019) | #221 |
| #224 | A `Point` on no node within `COINCIDENT` fails naming the point, the nearest node and its distance in mm; `mount::resolve`'s doc says so (review M2 round 3, finding 1) | forced (the finding's fix: the nearest node tracked in the same scan); a new test, not an extended `point_off_node_is_an_error`, because existing assertions are immutable (ADR-0011) | `crates/rumi-structural/src/mount.rs` | `crates/rumi-structural/src/mount.rs::tests::point_off_node_names_the_nearest` (new; oracle: `spec` the fixture's node coordinates) | #222 |

### M3: Nodal stress per region ✅ done 2026-10-06   GitHub: `P186 M3: Nodal stress per region`

Demo: `cargo test -p rumi-structural --test nodal_stress -- --nocapture` prints, per region, the nodal σ_xx
range against −EαΔT, and an interface node's two values.   Proves: O6

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #194 | O6 acceptance test, skipped citing the M3 unskip item | forced (`workflow.md`, TDD) | `crates/rumi-structural/tests/nodal_stress.rs` | O6 (skipped) | #193 |
| #227 | `tests/tolerances.rs`'s module doc lists `tests/nodal_stress.rs` among the targets that share it | forced (stale doc noticed verifying #194; the doc lists every sharing target) | `crates/rumi-structural/tests/tolerances.rs` | none (comment only) | #194 |
| #195 | `rumi_fem::nodal_stress(mesh, sigma) -> BTreeMap<region, Vec<(node, [Stress; 6])>>`: the volume-weighted mean of a node's tets within one region | per region because Tet4 stress jumps across a bonded interface, and a mean across it is neither part's stress (plan #133 Non-goals); considered one value per node, which blends metal and glass at the interface | `crates/rumi-fem/src/stress.rs`, `crates/rumi-fem/src/lib.rs` (+ `README.md`) | `crates/rumi-fem/src/stress.rs::tests::nodal_stress_never_mixes_regions` (two tets, two regions, one shared face: each shared node gets each region's value) | #194 |
| #196 | `nodal_stress: true` writes `stress_nodal.json` (per region: `nodes`, `sigma_Pa`, `von_mises_Pa`, `principal_Pa`; a non-finite value fails as `nodal stress`); the guard goes | a file beside `stress.json` because ADR-0018's `export.json` stays unchanged until a reader needs it; considered adding it to `export.json`, a format change with no reader | `crates/rumi-structural/src/lib.rs` (+ `README.md`) | `crates/rumi-structural/src/lib.rs::tests::nodal_stress_entries_reject_non_finite` | #195 |
| #183 reuse | `CLAUDE.md`'s invariant reads "fields (temperature, displacement, element and nodal stress)"; Commands regains "Hooks: `git config core.hooksPath .githooks` once per clone (pre-commit runs the tests-touched check)" (#98) | forced (roadmap row E absorbs #183 and #98, Core, listed in Decisions). ADR-0014 stays the dated record: superseding it is the user's | `CLAUDE.md` | none (docs) | #196 |
| #197 | Unskip O6 | forced (`workflow.md`, TDD) | `crates/rumi-structural/tests/nodal_stress.rs` | O6 | #194, #195, #196, #183 |
| #228 | One private `stress_values` helper, used by both `stress_entries` and `nodal_stress_entries`; each keeps its own `what` and message (review M3 round 1, finding 2) | forced (the finding's sketch); one inline test, green on arrival, because `check-tests-touched.sh` refuses a source diff without a test (#217's precedent) | `crates/rumi-structural/src/lib.rs` | `crates/rumi-structural/src/lib.rs::tests::stress_values_returns_the_first_non_finite` (new; oracle: `spec` the helper's rustdoc) | #197 |
| #229 | The crate README's `run_static` bullet, the crate module doc and the root `README.md`'s pipeline line name the per-region nodal stress (`stress_nodal.json`, `nodal_stress: true`) (review M3 round 1, finding 1) | forced (the finding's wording); lands in #228's commit, because `check-tests-touched.sh` refuses a rustdoc-only source diff (#220's precedent) | `crates/rumi-structural/README.md`, `crates/rumi-structural/src/lib.rs` (module doc), `README.md` | none (docs; uses #228's test) | #228 |
| #230 | `nodal_stress`'s rustdoc says a tet of zero or negative volume can give non-finite values, which callers check (review M3 round 1, finding 3) | document it, because `run_static_with` already rejects non-finite nodal values; considered an error when `w <= 0`, a new `rumi_fem::Error` variant that breaks exhaustive matches for a case no caller reaches | `crates/rumi-fem/src/stress.rs` | `crates/rumi-fem/src/stress.rs::tests::nodal_stress_zero_volume_tet_is_non_finite` (new; oracle: `closed-form` zero volume gives 0/0) | #197 |
| #231 | `nodal_stress_wrong_lengths_are_errors` names its oracle (review M3 round 1, finding 4) | forced (the finding's fix); lands in #230's commit, because `check-tests-touched.sh` refuses a comment-only source diff | `crates/rumi-fem/src/stress.rs` (test module) | none (comment; uses #230's test) | #230 |
| #232 | `nodal_stress` converts the nodes to metres once through `elastic::nodes_m`, made `pub(crate)`, as `element_stress` does (review M3 round 2, finding 1) | forced (the finding's sketch); one inline test, green on arrival, because `check-tests-touched.sh` refuses a source diff without a test (#228's precedent) | `crates/rumi-fem/src/elastic.rs`, `crates/rumi-fem/src/stress.rs` | `crates/rumi-fem/src/elastic.rs::tests::nodes_m_is_in_metres` (new; oracle: `closed-form` 1 mm = 1e-3 m) | #197 |
| #233 | The crate README's `run_static` bullet names a non-finite element stress `element stress` and a non-finite nodal stress `nodal stress`, each by its own file (review M3 round 2, finding 2) | forced (the finding's fix); README only, so no test (`check-tests-touched.sh` checks source files only) | `crates/rumi-structural/README.md` | none (docs) | #197 |
| #234 | The `rumi-fem` README's `nodal_stress` bullet says a zero- or negative-volume tet gives non-finite values, which callers check, and its Test section names all four `nodal_stress` tests (review M3 round 3, finding 1) | forced (the finding's fix); README only, so no test (`check-tests-touched.sh` checks source files only) | `crates/rumi-fem/README.md` | none (docs) | #197 |

### M4: Mount metal by name ✅ done 2026-10-06   GitHub: `P186 M4: Mount metal by name`

Demo: `cargo test -p rumi-materials -- --nocapture` prints 6061-T6's record with its citation and the two
errors; `cargo test -p rumi-structural material_missing -- --nocapture` names both missing regions.   Proves: O7

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #198 | ADR-0020 Materials by value (OQ-10), `accepted` with the user's answer; roadmap OQ-10 row answered and the "E / R3" kill criterion removed; site symlink and nav line | forced (OQ-10's review with the human, roadmap row E; `workflow.md`, Docs) | `agent_docs/adr/0020-materials-by-value.md`, `dev_docs/adr/0020-materials-by-value.md` (symlink), `zensical.toml`, `agent_docs/roadmap.md` | none (a decision) | |
| #199 | `rumi-core` units `Density` (kg/m³) and `SpecificHeat` (J/(kg·K)) | forced (`CLAUDE.md`, Units and types at boundaries; both already in `CONVENTIONS.md`'s table) | `crates/rumi-core/src/lib.rs` (+ `README.md`) | `crates/rumi-core/src/lib.rs::tests::density_and_specific_heat_round_trip` | |
| #200 | `rumi-materials` crate: `Material` (name, e, nu, rho, alpha, k, cp, valid range, citation), `lookup(name, t)` returning `Error::NotImplemented`; O7's test skipped; workspace member | forced (`workflow.md`, TDD; `CLAUDE.md`, Setup: each plan adds the crates it creates to `members`) | `crates/rumi-materials/{Cargo.toml, src/lib.rs, README.md}`, `crates/rumi-materials/tests/{lookup,tolerances}.rs`, `Cargo.toml` (`members`), `README.md` (layer diagram gains `rumi-materials`) | O7's `lookup.rs` (skipped) | #198, #199 |
| #201 | The 6061-T6 record from MIL-HDBK-5J (table and page cited per value) in a const table; `lookup` by exact name, erroring outside the valid range or for an unknown name | a const table because no outcome reads a file and a TOML loader adds a dependency (the user's); considered TOML (the backlog's wording) | `crates/rumi-materials/src/lib.rs` (+ `README.md`) | `crates/rumi-materials/src/lib.rs::tests::{out_of_range_names_the_range, unknown_name_lists_known}` | #200 |
| #107 reuse | `rumi_mesh::per_region(mesh, map, what)`: a value per tet by its region; every missing region named in one error, and keys for no region; rumi-thermal uses it | forced (#107's fix and #116's sketch: one helper in `rumi-mesh`, which both callers already use) | `crates/rumi-mesh/src/lib.rs`, `crates/rumi-thermal/src/lib.rs` | `crates/rumi-mesh/src/lib.rs::tests::per_region_names_every_missing_region` | |
| #116 reuse | rumi-structural resolves materials with `per_region` | forced (#116's fix) | `crates/rumi-structural/src/lib.rs` | `crates/rumi-structural/src/lib.rs::tests::material_missing_names_every_region` | #107, #197 |
| #202 | Unskip O7 | forced (`workflow.md`, TDD) | `crates/rumi-materials/tests/lookup.rs` | O7 | #198, #199, #200, #201, #107, #116 |
| #238 | `rumi-materials` README's Test section no longer says O7 is ignored (CR #237, a stale doc the #202 worker noticed) | forced (CR #237; `CLAUDE.md`, each crate's README tracks it) | `crates/rumi-materials/README.md` | none (a doc) | #202 |
| #239 | A unit test asserts `RECORDS` names are unique and each `ValidRange` has `min <= max` (review M4 round 1, finding 1) | forced (the finding's fix); green on arrival, guarding a future record | `crates/rumi-materials/src/lib.rs` | `crates/rumi-materials/src/lib.rs::tests::records_are_well_formed` | #201 |
| #240 | `07-references.md` gains MIL-HDBK-5J: 6061 in 3.6.2, its Btu unnamed (IT assumed), α, K and C read off figures at 68 °F (review M4 round 1, finding 4) | forced (`CLAUDE.md`, Workflow: capture a source's unstated assumption in `agent_docs/knowledge/`) | `agent_docs/knowledge/07-references.md` | none (a doc) | #201 |
| #244 | `rumi-materials` README's Test section names the `RECORDS` well-formedness test (CR #243, a stale doc the #239 worker noticed) | forced (CR #243; `CLAUDE.md`, each crate's README tracks it) | `crates/rumi-materials/README.md` | none (a doc) | #239 |
| #245 | `rumi_mesh::per_region` collects region names into a `BTreeSet` once instead of scanning every tet per map key (review M4 round 2, finding 1) | forced (the finding's fix); the pre-commit hook needs a test, so a new one pins "each once" | `crates/rumi-mesh/src/lib.rs` | `crates/rumi-mesh/src/lib.rs::tests::per_region_names_each_missing_region_once` | #107 |
| #246 | `rumi-mesh` README's Test section names `per_region_names_each_missing_region_once` (review M4 round 3, finding 1) | forced (the finding's fix; `CLAUDE.md`, each crate's README tracks it) | `crates/rumi-mesh/README.md` | none (a doc) | #245 |
| #247 | `per_region`'s rustdoc and README bullet say names are sorted by name, not "in order" (review M4 round 3, finding 2) | forced (the finding's fix); the pre-commit hook needs a test, so a new one pins the order | `crates/rumi-mesh/src/lib.rs`, `crates/rumi-mesh/README.md` | `crates/rumi-mesh/src/lib.rs::tests::per_region_names_sorted_by_name` | #246 |
| #248 | A new `records_hold_physical_values` asserts E, ρ, k, cp > 0, 0 <= ν < 0.5, α finite and a non-empty citation (review M4 round 3, finding 3) | forced (the finding's fix); green on arrival, guarding a future record | `crates/rumi-materials/src/lib.rs` | `crates/rumi-materials/src/lib.rs::tests::records_hold_physical_values` | #239 |
| #250 | `rumi-materials` README's Test section names the physical-values check (CR #249, a stale doc the #248 worker noticed) | forced (CR #249; `CLAUDE.md`, each crate's README tracks it) | `crates/rumi-materials/README.md` | none (a doc) | #248 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The 6061-T6 values cannot be read from MIL-HDBK-5J in the session | an uncited number | the item stops with a CR; values are never typed from memory |
| MIL-HDBK-5J gives k, cp and α as figures in imperial units | a read-off or conversion slip | the citation carries the figure, the imperial value and the conversion; `READ_OFF_REL` is justified by the figure grid, not fitted |
| A mesh corner is not a node within `COINCIDENT` | O4's point mounts fail | box corners are geometry vertices, which Gmsh always meshes as nodes; the error names the point if not |
| Two mounts share an edge with equal values (fixed base and a side roller) | a false conflict | only different values conflict (Constraints) |
| A face both fixed (thermal) and convective | double BC | rejected naming the tag since plan #133 |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-06 headless: critic (claude-fable-5-1) findings applied: 1 the conflict check runs over rollers and mounts merged (`solve_elastic` keeps the last duplicate silently); 2 O3 sets the locale through an `sh` wrapper passed as `mesh_step_with`'s `python`; 3 O1 cites `HEAT_FLOW_REL`; 4 O7 asserts tabulated values exactly after conversion and figure read-offs within a justified `READ_OFF_REL`; 5 the root `README.md` layer diagram joins the crate item; 6 roadmap-absorbed items say so, and #165 with #98's `ci.yml` line move to M1; 7 the no-constraint test moves to `face_mounts.rs` and says it meshes; 8 `nodal_stress` is a hashed run input; the #152 hook approach is spelled out. Nothing rejected; no Approach cell contested (row: Choose, add or reorder rows).
- 2026-10-06 #187 (user): byvalue
- 2026-10-06 headless: `byvalue` on #187 approves the plan as drafted (O1–O7 and their oracles, OQ-10 by value, the roadmap edits); published: milestones P186 M1–M4, work items #188–#202 new and #175, #166, #184, #159, #160, #152, #179, #165, #183, #107, #116 reused; roadmap row E set active (row: Choose, add or reorder rows).
- 2026-10-06 headless: CR #204 (stale doc `crates/rumi-thermal/tests/tolerances.rs:2-3`, from #188) accepted into M1, not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: CR #205 (stale doc `agent_docs/oracles/gmsh.md:43`, from #160) accepted into M1: Core, but the change Decisions approve for #160 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: backlog #206 into M1 (review M1 round 1, finding 1: O3's wrapper passes vacuously without the locale) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: backlog #207 into M1 (review M1 round 1, finding 2: `names.json` written without `encoding=`) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: #206's Test becomes a new `#[test]`, `latin1_wrapper_fails_without_the_locale` (the manual red check made permanent), because the pre-commit hook refuses a source change that adds no test; considered a CR to the hook, which is Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: #207's Test becomes a new `#[test]`, `mesh_py_opens_every_file_as_utf8` (a source check of `mesh.py`), because the output bytes cannot change and the pre-commit hook refuses a source change that adds no test; considered a CR to the hook, which is Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: backlog #208 into M1 (review M1 round 2, finding 1: O3's test prints nothing, though the Demo line says it prints the name) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: backlog #209 into M1 (review M1 round 3, finding 1: `gmsh.md` does not state the UTF-8 the tests cite it for): Core, but the change Decisions approve for #159 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: backlog #210 into M1 (review M1 round 3, finding 2: `mesh_py_opens_every_file_as_utf8` passes vacuously with no `open(` line) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M1 round 4: 0 blocking. Its one backlog finding (unit tests leave `temp_dir` roots behind; repo-wide, and found after round 3) stays a plain issue, #212 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M1 accepted. O1–O3 have machine oracles (`closed-form` and `property` for O1, `spec` for O2 and O3), and all three run unskipped and green; the full `scripts/check.sh` is green on 428704a. M1 runs only ADR-0005's Gmsh-fallback clause, so ADR-0005 stays `proposed`, as plans #4 and #133 recorded (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-06 headless: CR #213 (stale doc `agent_docs/roadmap.md:8`, from #189) accepted into M2, not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: CR #214 (stale doc `crates/rumi-structural/tests/tolerances.rs:2-3`, from #190) accepted into M2, not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: backlog #215 into M2 (review M2 round 1, finding 1: a mount with no component given is dropped silently) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: backlog #216 into M2 (review M2 round 1, finding 2: a `Point` on two coincident nodes leaves one free) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: backlog #217 into M2 (review M2 round 1, finding 3: `add`'s label closure buys nothing) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: backlog #218 into M2 (review M2 round 1, finding 4: the README's `run_static` run inputs omit `mounts` and `nodal_stress`) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: CR #219 (stale doc `crates/rumi-structural/README.md:24-26`, from #216) accepted into M2, not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: #217 adds one inline test, `roller_and_mount_equal_are_one_constraint` (a roller and a mount giving the same value are one constraint), green on arrival, because `check-tests-touched.sh` refuses a test-less source diff, as #131 and #174 did in plan 133 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M2 round 2: 0 blocking, 4 backlog. Backlog #221, #220 and #222 into M2 (small, named, on `mount.rs` and `lib.rs`, which M2 changed); #220 is rustdoc only, so it lands in #221's commit (`check-tests-touched.sh`). #223 (finding 2, a label copy per constrained component) stays a plain issue: it restructures `by_component` rather than a line fix, and its cost is unmeasurable next to the solve. M2 gets round 3 after they land (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M2 round 3: 0 blocking, 1 backlog. Backlog #224 into M2 (small, named, `mount.rs`); round 3 is the last round that pulls findings in, so M2 is ticked after round 4 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M2 round 4: 0 blocking, 2 backlog (#225, #226), found after round 3, so they stay plain issues; nothing pulled in. M2 ticked (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M2 accepted. O4 (`closed-form` and `property`) and O5 (`closed-form`) have machine oracles and run unskipped and green; the full `scripts/check.sh` is green on 4bd8327. ADR-0019 is already `accepted` (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-06 headless: CR #227 (stale doc `crates/rumi-structural/tests/tolerances.rs:2-4`, noticed verifying #194) accepted into M3, not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M3 round 1: 0 blocking, 4 backlog. All four are pulled into M3 (small, named, in `rumi-structural/src/lib.rs`, its README, the root README and `rumi-fem/src/stress.rs`, which M3 changed): #228 (the `stress_values` helper), #229 (stale nodal-stress docs, in #228's commit), #230 (the zero-volume rustdoc and its test; documenting it rather than adding a `rumi_fem::Error` variant), #231 (an oracle line, in #230's commit). M3 gets round 2 after they land (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M3 round 2: 0 blocking, 2 backlog. Both are pulled into M3 (small, named, in `rumi-fem/src/stress.rs` and `rumi-structural/README.md`, which M3 changed): #232 (`nodal_stress` reuses `elastic::nodes_m`), #233 (the README's non-finite clause names element and nodal stress apart). M3 gets round 3 after they land (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M3 round 3: 0 blocking, 1 backlog. It is pulled into M3 (small, named, in `rumi-fem/README.md`, which M3 changed): #234 (the README's `nodal_stress` bullet and Test section catch up with #230). M3 gets round 4 after it lands; findings after round 3 stay plain issues (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M3 round 4: 0 blocking, 1 backlog. Found after round 3, so it stays a plain issue: #235 (`nodal_stress` weights by signed volume, so an inverted tet could skew a node's mean) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M3 accepted. O6 (`closed-form`) has a machine oracle and runs unskipped and green; the full `scripts/check.sh` is green on 12cc280 (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-06 headless: CR #237 (stale `rumi-materials/README.md:23`, noticed by the #202 worker) accepted as #238 in M4: a non-Core doc (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M4 round 1: 0 blocking, 4 backlog. #239 (a `RECORDS` well-formedness test) and #240 (the MIL-HDBK-5J reference line) are pulled into M4 (small, named, on `rumi-materials/src/lib.rs`, which M4 created, and a knowledge doc). #241 (case-insensitive lookup; two fixes, one reversing #201's approved exact name) and #242 (inline `material_per_tet`; no single fix) stay plain issues. M4 gets round 2 after they land (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: CR #243 (stale `rumi-materials` README after #239) accepted as #244 in M4; a crate README is not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M4 round 2: 0 blocking, 1 backlog. #245 (`per_region` scans every tet per key) is pulled into M4: small, named, in `rumi-mesh/src/lib.rs`, which M4 changed. M4 gets round 3 after it lands (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: #245's Test is now `per_region_names_each_missing_region_once` (new): `check-tests-touched.sh` refuses a source change with no test, and the existing test's `contains` did not pin "each once" (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M4 round 3: 0 blocking, 3 backlog, all pulled into M4 (small, named, in files M4 changed): #246 (rumi-mesh README test line), #247 (`per_region` doc says sorted), #248 (`records_are_well_formed` checks physical values). M4 gets round 4 after they land; its findings stay plain issues (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: #248's Test is a new `records_hold_physical_values`, not an extended `records_are_well_formed`: `check-tests-touched.sh` needs an added `#[test]`. CR #249 (stale `rumi-materials` README after #248) accepted as #250 in M4; a crate README is not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M4 round 4: 0 blocking, 1 backlog (the #248 row's Behaviour cell named the wrong test), fixed in this plan file, which the orchestrator owns; nothing pulled in (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M4 accepted. O7 (`url` MIL-HDBK-5J, `spec` #107) has machine oracles and runs unskipped and green; the full `scripts/check.sh` is green on 8033349 (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-06 headless: `CLAUDE.md` commands re-verified: full `scripts/check.sh` green on 742f6f4 (bare-`#[ignore]` check, `cargo deny` 0.20.2, fmt, clippy, tests, rustdoc, `uvx zensical` site build) and `scripts/check.sh --fast` green, with `core.hooksPath` `.githooks`, Gmsh 4.15.2 from `tools/oracle-gmsh/.venv` on `PATH`, `uv` 0.12.23, rustc 1.94.1.
- 2026-10-06 headless: plan done; merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
