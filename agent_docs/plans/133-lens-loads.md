# Plan #133: Lens loads: face-map hardening, convection, stress recovery

Status: approved 2026-10-06
Branch: `plan/133-lens-loads`   PR: #144   Depends on: plan #60   Roadmap: `agent_docs/roadmap.md`, row D

## Problem

Plan #60 left the face map failing open: a repeated `faces.json` name exits 0 and names the wrong face
(#104), a name equal to an interior surface's tag is accepted (#105), and a malformed point dies in a
traceback that names no face (#106). A non-finite field value is written to `export.json` as `null`,
breaking its schema while the run reports success (#131). Beyond that, the lens assembly's loads are not
there yet: a lens loses heat by convection, which rumi cannot model (only fixed temperatures and insulated
faces), and phos-core will need stresses, which rumi does not compute. This plan closes the face-map holes
first, then adds a convective boundary and element stress recovery, each checked against a closed form on
a stand-in fixture, so none of it waits on the Onshape STEP (E1-07, #132).

## Outcomes

Oracle: where the expected values come from (`agent_docs/agents/workflow.md`, Oracles). None of O1–O4 is in
the roadmap's Oracle column (R3's is the Onshape STEP and phos-core reading it, the "Lens assembly" row's
exit), so all four are new and the user's to approve.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A bad `faces.json` entry fails the mesh run naming the face, never a silent mis-name | Given a copy of `fixtures/step/two_slab.step` with, beside it, one of: (a) `{"glass:top": [5, 5, 50], "glass:top": [5, 5, 0]}` (a repeated name, #104's reproduction); (b) `{"gmsh:6": [5, 5, 50]}` (the name of the interior metal/glass interface, #105's); (c) `{"glass:top": [5, 50]}` (two coordinates, #106's); when `rumi_mesh_gmsh::mesh_step` runs; then it returns `Error::GmshFailed` whose message contains the face name (`glass:top`, `gmsh:6`) and no Python traceback | `spec` `agent_docs/oracles/gmsh.md` steps 2–5: each map entry is one name, a point of three numbers, on one boundary surface whose tag no other surface holds; inputs are #104–#106's recorded reproductions | `crates/rumi-mesh-gmsh/src/lib.rs::tests::faces_map_repeated_name_is_an_error_naming_it`, `::faces_map_name_of_an_interior_tag_is_an_error_naming_it`, `::faces_map_malformed_point_is_an_error_naming_it` |
| O2 | A non-finite field value fails before `export.json` is written | Given the two-tet mesh of `export.rs`'s tests with one nodal temperature `f64::NAN` (and, separately, a displacement component `f64::INFINITY`); when `write_export` runs; then it panics naming the face tag and the field (`T_K`, `u_mm`) instead of returning text with `null` | `spec` ADR-0018 and `crates/rumi-mesh/schema/export.schema.json`: `T_K`, `u_mm` and `xyz_mm` items are `number`, and JSON has no NaN or Inf | `crates/rumi-mesh/src/export.rs::tests::non_finite_value_panics` |
| O3 | Steady conduction with a convective face matches the convection sphere | Given `fixtures/step/sphere.step` (a solid `sphere` of radius R = 10 mm at the origin) and `sphere.faces.json` (`sphere:outer` at (0, 10, 0) mm), k = 1 W/(m·K), uniform q = 1e5 W/m³, convection h = 100 W/(m²·K) to T∞ = 300 K on `sphere:outer`, no fixed face, mesh size 1 mm; when `rumi_thermal::run_steady_with_convection` runs; then the nodal T − T∞ matches T(r) − T∞ = qR/(3h) + q(R² − r²)/(6k) (3.33 K at the surface, 5.00 K at the centre) to a relative L2 error under a tolerance justified in `crates/rumi-thermal/tests/tolerances.rs` (Tet4's O(h²) rate plus the faceted surface), and `reactions.json` gives `sphere:outer` a heat flow of −q·(4/3)πR³ (−0.419 W) within the faceting's volume deficit | `closed-form` solid sphere with uniform generation and a convective surface (Incropera and DeWitt, *Fundamentals of Heat and Mass Transfer*, §3.5 radial systems with generation); `property` energy balance: the convective outflow equals the heat generated | `crates/rumi-thermal/tests/sphere_convection.rs::sphere_with_convection` |
| O4 | Each structural run writes its element stresses, von Mises and principal stresses | Given plan #60's O2 set-up (`two_slab.step` at a uniform 320 K, t_ref = 300 K, ν = 0, `metal` E = 70 GPa, α = 23e-6 /K, `glass` E = 80 GPa, α = 7e-6 /K, rollers on z = 0 and the four sides); when `run_static` runs; then its `stress.json` gives every tet σ_xx = σ_yy = −E·α·ΔT of its region, σ_zz = σ_xy = σ_yz = σ_zx = 0, von Mises E·α·ΔT and principal stresses (−EαΔT, −EαΔT, 0) ascending, to round-off | `closed-form` laterally constrained bimaterial column, ν = 0 (plan #60 O2's oracle, `bimaterial_column.rs`): piecewise-linear u, so Tet4's constant element stress is exact | `crates/rumi-structural/tests/bimaterial_stress.rs::bimaterial_column_stress` |

## Non-goals

- Mount idealizations (E6-03, ADR: fixed, pinned, prescribed displacement, kinematic 3-2-1 through local
  frames, MPC or penalty) and selecting a mount face by name: next plan, the new "Lens mounts and materials"
  row. It needs an ADR with a real alternative; this plan's convection item builds selection by face tag,
  which the mounts reuse.
- `rumi-materials` and the OQ-10 review (E2-03), with #107 and #116: next plan, the same new row. The roadmap
  has the planner raise OQ-10 with the human before scoping E2-03; properties stay by value per region here,
  which every OQ-10 alternative keeps.
- Nodal stress averaging with a flag (the rest of E6-04), and stress in `export.json`: next plan ("Lens mounts
  and materials"). Tet4 stress is constant per element, averaging across a bonded interface is wrong without a
  per-region rule, and no reader needs nodal stress until phos-core's birefringence does. O4's per-tet file
  leaves ADR-0018's format as it is.
- Radiation, temperature-dependent h or k, contact conductance: no outcome needs them; first-order STOP models
  of a lens assembly use linear convection.
- The face-map hardening only the Onshape STEP exercises (#93, #91, #108, #114, #118, #119) and #130: the
  "Lens assembly" row, as the roadmap orders them.
- Flattening `solve_elastic`'s `Loads` (#113's first option): it edits seven call sites for no outcome; #113
  takes its second option (keep `Loads`, record the real reason).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #103 | absorb | `#103 reuse` in M1 (`gmsh.md` and the README list the face-map errors; Core: `gmsh.md`) |
| #104 | absorb | `#104 reuse` in M1 |
| #106 | absorb | `#106 reuse` in M1 |
| #105 | absorb | `#105 reuse` in M1 |
| #102 | absorb | `#102 reuse` in M1 (`Display` only, when `status.success()`: no test edit, as the roadmap pins it) |
| #131 | absorb | `#131 reuse` in M1 (`write_export` asserts finite values, as the roadmap pins it) |
| #99 | absorb | `#99 reuse` in M2: the fourth thermal test with `read_json` is O3's |
| #92 | absorb | rides the items that touch each README: rumi-fem (#137), rumi-thermal (#139), rumi-structural (#143) |
| #113 | absorb | rides the element-stress item (#141), which edits `elastic.rs`: `Loads` stays, its doc gives the real reason |
| #107, #116 | related | go with E2-03's resolution item, "Lens mounts and materials" row (roadmap review finding 2) |
| #93, #91, #108, #114, #118, #119, #130, #132 | related | "Lens assembly" row |
| #94 | related | "Lens assembly" row re-weighs it before phos-core reads regions |
| #35, #36, #37 | related | "Bending accuracy" row |
| #44 | related | the human's ADR-0011 verdict; workers never assert a temporary `NotImplemented` guard (its ask 2) |
| #79, #81, #87, #98, #125, #128 | related | deferred by the roadmap (CI off, `scripts/` Core, workflow level) |

## Constraints and assumptions

- Gmsh stays a subprocess (`CLAUDE.md`, Subprocess boundary); tests that mesh fail without it, never skip.
- `mesh.py` and `agent_docs/oracles/gmsh.md` are oracle protocol (Core), listed below. The new checks add
  failures on bad input only, so the protocol stays v3; `mesh.py` is a hashed run input, so mesh run ids
  change with it, which no test asserts.
- The face-map collision rule stays "the collision, not the prefix, is the fault" (plan #60's #95): #105
  checks a map name against every post-fragment surface's `gmsh:<tag>` in `mesh.py`, where the interior
  surfaces are still known, rather than reserving the `gmsh:` prefix.
- No existing assertion, tolerance or expected value changes (ADR-0011). New entry points are additive where
  a changed signature would edit existing tests: `run_steady_from_step` and `solve_conduction` keep their
  signatures (`solve_conduction` has eight call sites, four in `rumi-fem/tests/patch.rs`) and delegate to the
  new entry points with no convection.
- An API a skipped acceptance test calls exists before the test, returning `Error::NotImplemented` until the
  item that builds it (`CLAUDE.md`, No fake numbers); no test asserts that guard (#44 ask 2).
- Convection is `h (T − T∞)` on a boundary face tag, integrated consistently on each triangle
  (`H_ab = h·A/12·(1 + δ_ab)`, `f_a = h·T∞·A/3`; Zienkiewicz, Taylor and Zhu, *The Finite Element Method:
  Its Basis and Fundamentals*, 7th ed., ch. 3). With h > 0 on a face the system is SPD without a fixed node.
- Tet4 stress is constant per tet: `σ = D (B u − α ΔT [1, 1, 1, 0, 0, 0])`, ΔT the tet's mean, Voigt order
  `[xx, yy, zz, xy, yz, zx]` as `elastic.rs`. Principal stresses come from faer's self-adjoint eigenvalues
  (faer is already rumi-fem's dependency).
- Test tolerances live in each crate's `tests/tolerances.rs`, each justified (`agent_docs/testing/README.md`).
  O3's is a discretisation bound, argued before the run, never fitted to it.
- phos-core and phos call none of the public APIs this plan changes (plan #60, Decisions; phos-core reads
  `export.json`, whose format is unchanged), so no follow-up there.

## Decisions

Relies on ADR-0005, 0006, 0007, 0009, 0010, 0011, 0014, 0016, 0018. Writes no ADR: convection's consistent
integration and Tet4 stress recovery are textbook with no real alternative at this order; where results go
(`reactions.json`, `stress.json`) is an Approach cell each.

Roadmap (director: Choose, add or reorder rows): row D is split. D keeps the face-map bugs, the convection
sphere (rest of E5-05) and element stress recovery (E6-04 without nodal averaging), with #99, #92, #113. A new
`later` row "Lens mounts and materials" follows D, before "Lens assembly": E6-03 (mount idealizations, ADR),
the rest of E6-04 (nodal averaging with a flag), E2-03 (OQ-10 review first; its resolution item absorbs #107,
#116). Exit criterion: mounts on the two-slab fixture; E2-03 resolve test green. The kill criterion
"D (Lens loads) / R3" on E2-03 moves to it, and "Lens assembly"'s E1-07 criterion names it as the row before.

Core changes, approved with this plan:
- `crates/rumi-mesh-gmsh/src/mesh.py` and `agent_docs/oracles/gmsh.md` (#103, #104, #105, #106): the
  face-map checks and the protocol's list of face-map errors.
- `rumi-core` units: `HeatTransferCoeff`, W/(m²·K).
- Public API (phos-core and phos call none of it): `rumi_fem::solve_conduction_with` and
  `rumi_fem::ConvectiveFace`, `element_stress`, `von_mises`, `principal_stresses` (new);
  `rumi_thermal::run_steady_with_convection` and `rumi_thermal::Convection` (new); `rumi_mesh::write_export`
  panics on a non-finite value (documented under Panics).
- `agent_docs/roadmap.md`: the split above. It rewrites D's exit criterion (mounts and E2-03 move out) and
  moves a kill criterion, which reads as "deviating from this roadmap" (the user's), so the user's approval of
  this plan is the approval of the split (critic finding 5).
- No `Cargo.toml` change: faer 0.24's `self_adjoint_eigenvalues` comes with the `linalg` feature, which the
  workspace's `sparse-linalg` implies (critic's check).

## Milestones

### M1: Face-map holes closed ✅ done 2026-10-06   GitHub: `P133 M1: Face-map holes closed`

Demo: `cargo test -p rumi-mesh-gmsh faces_map -- --nocapture` prints each bad map's error, naming its face;
`cargo test -p rumi-mesh non_finite`.   Proves: O1, O2

M1's acceptance tests are the fixes' own tests, one per hole, so each is skipped citing the item that fixes
it and that item unskips it; the milestone is done when none is skipped.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #135 | O1 and O2 acceptance tests, skipped, each citing the item that unskips it | forced (`workflow.md`, TDD: the first item writes them skipped); each in the module whose behaviour it pins, beside plan #60's face-map tests, reusing their temp-copy set-up | `crates/rumi-mesh-gmsh/src/lib.rs` (tests), `crates/rumi-mesh/src/export.rs` (tests) | the four O1/O2 tests listed, ignored (`#[ignore = "#<item>: ..."]`, ADR-0011), each O1 test `println!`s the error for the demo; oracle lines `spec agent_docs/oracles/gmsh.md` and `spec ADR-0018` | none |
| #103 reuse | `gmsh.md` gains a "Face-map errors" list (no surface, several, an interior surface, two names on one surface, a name equal to another surface's tag); the README's face-map bullet links it instead of listing two cases; `mesh_step`'s rustdoc names all of them | one list in the protocol, the fact's owner (`workflow.md`, Docs), so each later M1 item adds one line there; considered #103's sentence in each of the three places, ruled out because three copies drift as M1 adds three errors | `agent_docs/oracles/gmsh.md`, `crates/rumi-mesh-gmsh/README.md` (+ rustdoc in `lib.rs`) | none: a doc; `scripts/check.sh --fast` green (rustdoc `-D warnings`) | none |
| #104 reuse | `mesh.py` reads `faces.json` with an `object_pairs_hook` that rejects a repeated name: stderr `faces.json: face 'glass:top' given twice`, exit 1; unskip its O1 test | forced (#104's named fix); considered parsing `faces.json` in Rust before the run, ruled out because the protocol file would then have two parsers | `crates/rumi-mesh-gmsh/src/mesh.py`, `agent_docs/oracles/gmsh.md` | `faces_map_repeated_name_is_an_error_naming_it` | #103 |
| #106 reuse | `mesh.py` checks each point is a list of three numbers (not `bool`) before matching: stderr `faces.json: face 'glass:top' wants [x, y, z] mm, got [5, 50]`, exit 1; unskip its O1 test | forced (#106's named fix); considered catching Gmsh's exception, ruled out because it fires only for some shapes (a string point fails elsewhere) | `crates/rumi-mesh-gmsh/src/mesh.py`, `agent_docs/oracles/gmsh.md` | `faces_map_malformed_point_is_an_error_naming_it` | #104 |
| #105 reuse | `mesh.py` rejects a map name equal to `gmsh:<tag>` of any post-fragment surface other than its own match, interior ones included: stderr `faces.json: face 'gmsh:6' at [5, 5, 50] mm has the tag of surface 6`, exit 1; unskip its O1 test | in `mesh.py` because it is the one place that still knows the interior surfaces; considered #105's `read_msh` keeping interior tags, ruled out because it adds a `VolumeMesh` field (public API) for one check, and the doc-only option, because it leaves the silent mis-name | `crates/rumi-mesh-gmsh/src/mesh.py`, `agent_docs/oracles/gmsh.md` | `faces_map_name_of_an_interior_tag_is_an_error_naming_it` | #106 |
| #102 reuse | `Error::GmshFailed`'s `Display` reads `gmsh faces.json: <detail>` when `status.success()` (a face-map problem found after Gmsh exited 0), `gmsh failed (<status>): <stderr>` otherwise | forced (roadmap row D: `Display` only, no test edit); considered #102's `FaceMap` variant for `mesh_step`, ruled out because three existing tests match `GmshFailed` (ADR-0011) | `crates/rumi-mesh-gmsh/src/lib.rs` | `face_map_error_after_gmsh_exit_0_does_not_say_failed`: a two-names-on-one-surface map's message lacks `exit status: 0` | #105 |
| #131 reuse | `write_export` asserts every `xyz_mm`, `T_K` and `u_mm` value is finite, panicking with the face tag and field (`export.json: face "glass:top" T_K is NaN`); rustdoc Panics updated; unskip O2 | forced (roadmap row D: `write_export` asserts finite values); a panic as it already asserts lengths; considered rejecting non-finite inputs at each solver's boundary, ruled out because two entry points need it and a NaN can still arise inside a solve | `crates/rumi-mesh/src/export.rs` (+ `crates/rumi-mesh/README.md`) | `non_finite_value_panics` | none |
| #146 | `mesh.py` rejects a `faces.json` whose top level is not an object: stderr `faces.json: want an object from face name to [x, y, z] mm`, exit 1; one line in `gmsh.md`'s Face-map errors | M1 review finding 2: O1 asks for no traceback, and a list dies in `faces.items()`; checked right after loading, before any per-entry check; considered relying on `object_pairs_hook`, ruled out because JSON calls it only for objects | `crates/rumi-mesh-gmsh/src/mesh.py`, `agent_docs/oracles/gmsh.md` (+ test in `lib.rs`) | `faces_map_not_an_object_is_an_error` | none |
| #147 | `mesh.py`'s point check also requires each coordinate to be finite, so `[5, 5, NaN]` reads `wants [x, y, z] mm`, not `lies on 0 surfaces`; `gmsh.md` says three finite numbers | M1 review finding 3: Python's `json` accepts `NaN` and `Infinity`; `math.isfinite` in #106's predicate, so one message covers every bad point; considered `parse_constant` rejecting the literals at load, ruled out because its message can't name the face | `crates/rumi-mesh-gmsh/src/mesh.py`, `agent_docs/oracles/gmsh.md` (+ test in `lib.rs`) | `faces_map_non_finite_point_is_an_error_naming_it` | #146 |
| #148 | The rumi-mesh-gmsh README's face-map sentence stops promising every error names a face (a non-object map names none) and leaves the cases to `gmsh.md`'s list | stale doc from #146's worker; the list in `gmsh.md` owns the cases (`workflow.md`, Docs), so the README drops "naming the face" rather than restating the exception; considered "naming the face, where there is one", ruled out as a second copy of the rule | `crates/rumi-mesh-gmsh/README.md` | none: a doc; `scripts/check.sh --fast` green | #147 |
| #149 | `mesh_step`'s rustdoc says a face-map point must be three finite numbers; a test covers `Infinity` | stale doc from #147's worker; `check-tests-touched.sh` refuses a comment-only source diff, so the item adds the `Infinity` regression test #147 left out, green on arrival; considered riding a later `lib.rs` test commit, ruled out because M1 has none left | `crates/rumi-mesh-gmsh/src/lib.rs` | `faces_map_infinite_point_is_an_error_naming_it` | #148 |
| #150 | `mesh.py` rejects a `faces.json` that is not valid JSON: stderr `faces.json: not JSON: <decoder message>`, exit 1; one line in `gmsh.md`'s Face-map errors | M1 review round 2 finding 1: O1 asks for no traceback, and a syntax error or empty file dies in `JSONDecodeError`; `try`/`except json.JSONDecodeError` around the load, so the decoder's line and column stay in the message; considered a pre-check of the file's text, ruled out because the decoder already says where it broke | `crates/rumi-mesh-gmsh/src/mesh.py`, `agent_docs/oracles/gmsh.md` (+ test in `lib.rs`) | `faces_map_not_json_is_an_error` | #149 |
| #151 | `mesh.py`'s point predicate accepts a non-`bool` `int` only if `float(c)` succeeds, so a 400-digit coordinate reads `wants [x, y, z] mm`, not `OverflowError` | M1 review round 2 finding 2: `math.isfinite` raises on an int too large for a float; the check stays in #106's predicate, so one message covers every bad point; considered catching `OverflowError` around the whole check, ruled out because it would lose the face name | `crates/rumi-mesh-gmsh/src/mesh.py` (+ test in `lib.rs`) | `faces_map_oversized_integer_point_is_an_error_naming_it` | #150 |
| #155 | `mesh.py`'s `on_surface` measures with `math.dist`, so a large finite coordinate (`1e200`) reads `lies on 0 surfaces`, not `OverflowError`; the module docstring says a point is three finite numbers a double can hold | M1 review round 3 finding 1: float `**` raises where `*` gives `inf`; `math.dist` returns `inf` and drops the hand-rolled sum; considered `(c - p) * (c - p)`, ruled out because `math.dist` is the stdlib's one call; the docstring wording (finding 3) rides this item because `check-tests-touched.sh` refuses a test-less source diff | `crates/rumi-mesh-gmsh/src/mesh.py` (+ test in `lib.rs`) | `faces_map_huge_finite_point_is_an_error_naming_it` | #151 |
| #156 | `mesh.py` reads a `faces.json` that is not UTF-8 as `faces.json: not JSON: <decoder message>`, exit 1; `gmsh.md`'s first Face-map errors bullet adds "or not UTF-8" | M1 review round 3 finding 2: the decode error is raised by `fp.read()` inside `json.load`; `except (json.JSONDecodeError, UnicodeDecodeError)`, so the message keeps the byte position; considered opening with `errors="replace"`, ruled out because it would mangle a name silently | `crates/rumi-mesh-gmsh/src/mesh.py`, `agent_docs/oracles/gmsh.md` (+ test in `lib.rs`) | `faces_map_not_utf8_is_an_error` | #155 |
| #157 | `gmsh.md`'s point bullet says three finite numbers a double can hold, the behaviour #151 pins | M1 review round 3 finding 3: the oracle `faces_map_oversized_integer_point_is_an_error_naming_it` cites is narrower than the check; `mesh_step`'s rustdoc points at the list, so it stays; considered also editing the rustdoc, ruled out as a second copy | `agent_docs/oracles/gmsh.md` | none: a doc; `scripts/check.sh --fast` green | #156 |

### M2: A lens can lose heat by convection ✅ done 2026-10-06   GitHub: `P133 M2: A lens can lose heat by convection`

Demo: `cargo test -p rumi-thermal --test sphere_convection -- --nocapture` prints the relative L2 error,
T at the centre and surface against 5.00 K and 3.33 K above T∞, and the outflow against −0.419 W; a PNG of T
on the sphere on the PR (`tools/render/render.py` on the run's `result.vtk`, by the orchestrator at the demo).   Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #99 reuse | `crates/rumi-thermal/tests/common/mod.rs` holds `read_json`; `o1_bar_steady.rs`, `o2_rod_generation.rs` and `two_slab.rs` use it, so O3's test starts on it | forced (#99's named fix); first, so O3's test never adds a fourth copy (critic finding 4) | `crates/rumi-thermal/tests/common/mod.rs` (+ the three tests' `mod common;`) | refactor: the three tests still pass | none |
| #136 | The `sphere` fixture: `fixtures/step/sphere.py` (OCC sphere R = 10 mm, the lone `PRODUCT` `Open CASCADE STEP translator 7.8 1` renamed `sphere`, `FILE_NAME` pinned, as `two_slab.py`), `sphere.step`, `sphere.faces.json` (`sphere:outer` at (0, 10, 0) mm), recorded in `fixtures/README.md` with its SHA-256; the OCC seam (y = 0, x > 0) and poles (±z) go in `agent_docs/knowledge/11-quirks.md` | a script as `two_slab.py` so it regenerates byte for byte; considered `bar.geo`'s `.geo` route, ruled out because it cannot rename the `PRODUCT`; the point (0, 10, 0) is off the seam and poles (critic's run: uv (π/2, 0), inside) | `fixtures/step/sphere.py`, `fixtures/step/sphere.step` (+ `sphere.faces.json`, `fixtures/README.md`, `11-quirks.md`, test in `crates/rumi-mesh-gmsh/src/lib.rs`) | `sphere_step_gives_region_sphere_and_face_outer`: `mesh_step` gives one region `sphere`, one boundary tag `sphere:outer`, its nodes at r = 10 mm within `COINCIDENT` (oracle: `fixture` `sphere.py`) | none |
| #138 | O3 acceptance test, skipped; `HeatTransferCoeff` (W/(m²·K)); `rumi_thermal::Convection { face, h, ambient }` and `run_steady_with_convection(step, mesh_size, fixed, convection, k, q, runs_root)`, which with no convection is `run_steady_from_step` and otherwise returns `Error::NotImplemented` | forced (`workflow.md`, TDD; the test must compile, `CLAUDE.md`, No fake numbers); a second entry point because a seventh parameter on `run_steady_from_step` edits eight call sites in two crates' tests; considered a loads struct, ruled out because only one more input arrives here | `crates/rumi-core/src/lib.rs`, `crates/rumi-thermal/src/lib.rs` (+ `tests/sphere_convection.rs`, `tests/tolerances.rs`) | `sphere_with_convection` ignored citing #139; oracle line `closed-form` Incropera §3.5 | #99, #136 |
| #137 | `rumi_fem::solve_conduction_with(mesh, k, source, fixed, convection: &[ConvectiveFace])` (each a face's triangles, h and T∞): `H_ab = h·A/12·(1 + δ_ab)` added to K and `h·T∞·A/3` to f per triangle; `Conduction::reaction` also maps each convective node to its convective heat flow into the body, and its rustdoc says so; a node both fixed and convective keeps its fixed T (documented); `solve_conduction` delegates with `&[]`; rumi-fem README (#92) | additive because `solve_conduction` has eight call sites, four in `tests/patch.rs` (critic finding 1); in the assembly because the Robin term is a matrix term like conduction; consistent because it is the Galerkin form of the Robin term, so the energy balance Σ reactions = −∫q dV that O3's `property` oracle relies on holds to round-off; considered lumped h·A/3 per node, ruled out for that reason | `crates/rumi-fem/src/assemble.rs`, `crates/rumi-fem/src/lib.rs` (+ `crates/rumi-fem/README.md`) | `convective_wall_matches_closed_form`: stacked unit-cube tets, T₀ fixed on x = 0, h to T∞ on x = 1 mm, gives the linear T with T(L) = (k T₀/L + h T∞)/(k/L + h) to round-off (oracle: `closed-form` plane wall with a convective end, Incropera ch. 3); `convection_alone_holds_a_part`: no fixed node, h on every face, q = 0, gives T∞ everywhere | #138 |
| #139 | `run_steady_with_convection` applies each `Convection` to the boundary tag it names (a name no tag has, or a tag also fixed, is `Error::Failed` naming it), passes them to `solve_conduction_with`, records `convection` as a hashed run input (only when given, so existing run ids stay), and adds each convective tag's heat flow to `reactions.json`; rumi-thermal README (#92); unskip O3 | by tag name because a lens's convective faces are named, not planar; considered `FacePlane` selection like `fixed`, ruled out because the sphere and a lens's curved faces lie in no plane; flows in `reactions.json` because it already maps a tag to its heat flow in W; considered a new `convection.json`, ruled out because the outflow is one more boundary heat flow | `crates/rumi-thermal/src/lib.rs` (+ `crates/rumi-thermal/README.md`) | O3 green; `convection_on_an_unknown_face_is_an_error_naming_it` | #99, #136, #138, #137 |
| #162 | The rumi-core README's `units` list names `HeatTransferCoeff` (W/(m²·K)) | stale doc from #138's worker; added after `HeatFlow`, the order `units` declares them; considered pointing the README at the rustdoc instead of listing, ruled out as a larger change than the stale line | `crates/rumi-core/README.md` | none: a doc; `scripts/check.sh --fast` green | #138 |
| #163 | The rumi-fem `tests/tolerances.rs` header lists the unit tests in `src/assemble.rs` among its users | stale doc from #137's worker; one more name in the existing list; considered dropping the list for "several test targets", ruled out as a larger change than the stale line | `crates/rumi-fem/tests/tolerances.rs` | none: a comment; `scripts/check.sh --fast` green | #137 |
| #164 | A `Convection.face` listed twice is `Error::Failed` naming it (`<face> is convective twice`), not h applied twice and the flow reported at half | M2 review round 1, finding 1; a seen-set in the `convection` loop because a repeat is the caller's mistake, as M1's #104; considered merging repeats into one face with summed h, ruled out because it hides the mistake | `crates/rumi-thermal/src/lib.rs` | `convection_on_a_face_twice_is_an_error_naming_it`: `cube()` with `t:z1` convective twice gives `Error::Failed` naming `t:z1` (oracle: `spec` the rustdoc's invariant, the tags' flows sum to −∫ q dV) | #139 |
| #168 | The rumi-thermal README's `run_steady_with_convection` bullet lists a name listed twice among the `Error::Failed` cases | stale doc from #164's worker; one more case in the existing list, matching the rustdoc #164 updated; considered pointing the README at the rustdoc, ruled out as a larger change than the stale line | `crates/rumi-thermal/README.md` | none: a doc; `scripts/check.sh --fast` green | #164 |
| #169 | `Error::Singular`'s rustdoc, `Display` and the rumi-fem README say a part is singular with no fixed temperature and no convective face | M2 review round 2, finding 1 (CR, blocking): #137 made a convective face hold a part, so "no fixed temperature" is stale in three places; the `Display` text is matched by no test (ADR-0011); considered a separate conduction variant, ruled out as an API change for a wording fix | `crates/rumi-fem/src/lib.rs`, `crates/rumi-fem/README.md` | `singular_message_names_convection`: no fixed node and no convective face gives `Error::Singular` whose message names a convective face (oracle: `spec` #137's `convection_alone_holds_a_part`) | #168 |
| #170 | A convective tag whose every node is fixed (by other tags' planes) is `Error::Failed`, `is both fixed and convective` | M2 review round 2, finding 2: the name check misses a tag fixed node by node, whose reported flow h and T∞ never enter; an all-nodes-fixed check after the boundary lookup, so a partly fixed tag (an edge) stays allowed as documented; considered rejecting any fixed node, ruled out because a lens's convective face meets a fixed face at an edge | `crates/rumi-thermal/src/lib.rs` | `convection_on_a_wholly_fixed_face_is_an_error_naming_it`: `cube()`, z = 0 and z = 1 fixed, `t:x0` convective gives `Error::Failed` naming `t:x0` (oracle: `spec` the rustdoc's error list, Risks row) | #168 |
| #171 | The `convection` run input is hashed sorted by face, so the order a caller lists `Convection`s in does not change the run id | M2 review round 2, finding 3: ADR-0010's identical inputs, identical hash; sorted because #164 makes names unique; one convection hashes as before, so no existing id moves; considered sorting `fixed` too, ruled out as pre-existing and outside this plan | `crates/rumi-thermal/src/lib.rs` | `convection_order_does_not_change_the_run_id` (oracle: `spec` ADR-0010) | #170 |
| #173 | The rumi-thermal README's `run_steady_with_convection` bullet lists a tag whose every node other tags fix among the `Error::Failed` cases, and says a partly fixed tag is allowed | stale doc from #170's worker; the bullet matches the rustdoc #170 updated; considered pointing the README at the rustdoc, ruled out as a larger change than the stale line | `crates/rumi-thermal/README.md` | none: a doc; `scripts/check.sh --fast` green | #171 |
| #174 | The "both fixed and convective" check is the all-nodes-fixed test alone; a test pins that a partly fixed tag (an edge) is allowed | M2 review round 3, finding 1 (CR, blocking, necessity): every tag fixed by name has all its nodes in `fixed_t`, so the by-name test never decides; dropped, and the comment says a tag fixed by name or by other planes; considered keeping it as documentation, ruled out because the comment says it; the test is added because `check-tests-touched.sh` refuses a test-less source diff and no test pinned the edge case | `crates/rumi-thermal/src/lib.rs` | `convection_on_a_partly_fixed_face_is_allowed`: `cube()`, z = 1 fixed, `t:x0` convective runs to `Ok` (oracle: `spec` the rustdoc) | #173 |

### M3: Stresses on every element   GitHub: `P133 M3: Stresses on every element`

Demo: `cargo test -p rumi-structural --test bimaterial_stress -- --nocapture` prints per region the max
deviation of σ, von Mises and the principal stresses from the closed form; `head <run>/stress.json`.
Proves: O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #140 | O4 acceptance test, skipped | forced (`workflow.md`, TDD); a new file reusing `tests/common` and plan #60 O2's set-up, so `bimaterial_column.rs` is untouched; it reads `stress.json`, so it compiles before the writer exists | `crates/rumi-structural/tests/bimaterial_stress.rs` (+ `tests/tolerances.rs`: a stress tolerance derived as `rumi-fem`'s `STRESS_REL`, σ = D·B·u with u at round-off, not from `DISPLACEMENT_MM`) | `bimaterial_column_stress` ignored citing #143; oracle line `closed-form` plan #60 O2 | none |
| #141 | `rumi_fem::element_stress(mesh, material, loads, u) -> Vec<[Stress; 6]>`: per tet `D (B u − α ΔT [1, 1, 1, 0, 0, 0])`, Voigt as `elastic.rs`; `Loads`' rustdoc records why it stays (#113: the stress pass takes the same thermal load) | reusing `element`'s B and D in `elastic.rs`, so stiffness and stress cannot disagree; takes `&Loads` so the thermal strain is the one the solve used; considered recomputing B in a new module, ruled out because it duplicates the kernel | `crates/rumi-fem/src/elastic.rs`, `crates/rumi-fem/src/lib.rs` | `uniform_strain_gives_hookes_law`: one tet, u = ε·x with ν = 0.3, gives σ = D ε exactly; `free_thermal_expansion_is_stress_free`: u = αΔT·x gives σ = 0 (oracle: `closed-form` Hooke's law) | none |
| #142 | `rumi_fem::von_mises([Stress; 6]) -> Stress` and `principal_stresses([Stress; 6]) -> [Stress; 3]` ascending | faer's `self_adjoint_eigenvalues` (sorted ascending; no `Cargo.toml` change, the `linalg` feature is already on) because faer is already rumi-fem's dependency and handles repeated roots; considered the trigonometric closed form (Smith 1961), ruled out because it is hand-built and loses accuracy near repeated eigenvalues, which O4's (s, s, 0) is | `crates/rumi-fem/src/stress.rs`, `crates/rumi-fem/src/lib.rs` | `von_mises_and_principal_closed_forms`: uniaxial s gives (0, 0, s) and \|s\|; pure shear τ gives (−τ, 0, τ) and √3·τ; hydrostatic p gives (p, p, p) and 0 (oracle: `closed-form`) | #141 |
| #143 | `run_static` writes `stress.json`: per tet its id, region, `sigma_Pa` (Voigt), `von_mises_Pa` and `principal_Pa`; rumi-structural README (#92); unskip O4 | a per-tet file because Tet4 stress is constant per element and nodal averaging is the next row's; considered a key in `export.json`, ruled out because its faces carry nodal values (ADR-0018) and averaging across the bonded interface is wrong | `crates/rumi-structural/src/lib.rs` (+ `crates/rumi-structural/README.md`) | O4 green | #140, #141, #142 |
| #176 | The rumi-fem README lists `element_stress` (per-tet σ, Voigt, Pa), says `Loads` feeds the stress pass too, adds `u` to `SourceLength`'s per-node inputs, and names `src/elastic.rs`'s stress tests | stale doc from #141's worker; the bullets match the rustdoc #141 wrote; considered pointing the README at the rustdoc, ruled out as a larger change than the stale lines | `crates/rumi-fem/README.md` | none: a doc; `scripts/check.sh --fast` green | #141 |
| #177 | The rumi-fem README lists `von_mises([Stress; 6]) -> Stress` and `principal_stresses` (ascending) and names `src/stress.rs`'s test; `tests/tolerances.rs`' header names `src/stress.rs` | stale docs from #142's worker; the bullets match the rustdoc #142 wrote; considered folding into #176, ruled out because #176's scope is approved as written | `crates/rumi-fem/README.md`, `crates/rumi-fem/tests/tolerances.rs` | none: docs; `scripts/check.sh --fast` green | #176 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| O3's faceting error is larger than the a-priori bound | the tolerance cannot be justified at 1 mm | the bound is argued before the run (surface nodes lie on the sphere; the volume deficit is O(h²/R²)); if it fails, a CR proposes a finer mesh or a metamorphic check, the user's call (an acceptance test) |
| `getClosestPoint` or `isInside` misbehaves on the sphere's seam or poles | `sphere:outer` matches no surface | the map point (0, 10, 0) is off the OCC seam (y = 0) and the poles; the fixture item's unit test pins the match |
| A face both fixed and convective | double BC, unclear meaning | rejected naming the tag (M2 last item) |
| `Error::GmshFailed` text change breaks a caller's string match | a confusing message elsewhere | only the `status.success()` branch changes; existing tests match the variant and the face names, which stay |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-06 headless: row D split into D (this plan: face-map bugs, convection sphere, element stress) and a new `later` row "Lens mounts and materials" (E6-03, the rest of E6-04, E2-03 with the OQ-10 review, #107, #116): D as written is about 25 items in five milestones, and two of its parts need the human (E6-03's ADR, OQ-10's review) while the rest needs nothing (row: Choose, add or reorder rows).
- 2026-10-06 headless: critic (claude-fable-5-1) findings applied: 1 `solve_conduction` stays and `solve_conduction_with` is added (eight call sites, four in `patch.rs`); 2 the consistent-vs-lumped reason is the energy balance, not the wall test; 3 the sphere fixture is its own item with its unit test in `rumi-mesh-gmsh`; 4 #99 runs first; 5 the split goes to the user with the oracles; 6 O4's tolerance derived from `STRESS_REL`; 8 no `Cargo.toml` change for faer's eigenvalues; 9 demo output and the PNG's producer named; 10 the fem type is `ConvectiveFace`; 11 `reaction`'s rustdoc, fixed-wins at fem level, and the OCC sphere quirks in `11-quirks.md`. Findings 6 and 7 verified the O4 exactness and the compile order; nothing rejected (row: Choose, add or reorder rows).
- 2026-10-06 headless: #113 takes its second option, keep `Loads` and record the reason, because flattening edits seven call sites for no outcome (row: Choose, add or reorder rows).
- 2026-10-06 #134 (user): approve (O1–O4 oracles approved; row D split into D and "Lens mounts and materials")
- 2026-10-06 headless: published: milestones P133 M1–M3, new items #135–#143, reuse #103, #104, #106, #105, #102, #131, #99; roadmap row D set active with the split applied (row: Choose, add or reorder rows).
- 2026-10-06 headless: #103's `mesh_step` rustdoc hunk (naming all five face-map errors, pointing to `gmsh.md`) rides #102's commit, the next that adds a `lib.rs` test, because `check-tests-touched.sh` refuses a comment-only source diff; its text is in #103's done comment. Unskip items without a new test (#104, #106, #105) add one inline test each for the hook, as #131 did with `non_finite_node_coordinate_panics` (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: the deferred `mesh_step` rustdoc hunk that rides #102 names every face-map error in `gmsh.md` as of #102, not five: #104 added `given twice`, and #106 and #105 add theirs before #102 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M1 review round 1: 0 blocking, 3 backlog. Findings 2 and 3 are small and named, on `mesh.py`, which M1 changed: backlog #146 into M1 and backlog #147 into M1 (#147 after #146, same files). Finding 1 (`open_mesh`'s unreachable `gmsh:<id>` check) offers two fixes, so it stays plain issue #145. M1 is ticked after round 2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: #146's worker noticed a stale doc, `crates/rumi-mesh-gmsh/README.md:22` ("fails with `Error::GmshFailed` naming the face", untrue for a non-object map); filed as CR #148, accepted (the README is not Core) as an M1 work item after #147 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: #147's worker noticed a stale doc, `crates/rumi-mesh-gmsh/src/lib.rs:87` (`mesh_step`'s rustdoc: "three numbers", now three finite numbers); filed as CR #149, accepted (not Core) as an M1 work item after #148, with an `Infinity` regression test so the hook accepts the rustdoc edit (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M1 review round 2: 0 blocking, 5 backlog. Findings 1 and 2 are small and named, on `mesh.py`, which M1 changed: backlog #150 into M1 and backlog #151 into M1 (#151 after #150, same file). Finding 3 names no needed fix: plain issue #152. Findings 4 and 5 restructure existing tests' bodies for no behaviour change (ADR-0011): plain issues #153, #154. M1 is ticked after round 3 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M1 review round 3: 0 blocking, 3 backlog, each small and named on a file M1 changed: backlog #155, #156 and #157 into M1, in that order (same files). Finding 3's `mesh.py` docstring wording rides #155, because `check-tests-touched.sh` refuses a source diff without a test, and #157 edits `gmsh.md` only. Round 3 is the last round that pulls findings in; M1 is ticked after round 4 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M1 review round 4: 0 blocking, 2 backlog (#159, #160). Both were found after round 3, so they stay plain issues and the M1 reviews end here (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M1 accepted. O1 and O2 have machine oracles (`spec`: `gmsh.md` steps 2–5, ADR-0018 and its schema), and both run unskipped and green. M1 runs only ADR-0005's Gmsh-fallback clause, so ADR-0005 stays `proposed`, as plan #4 recorded (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-06 headless: CR #161 (#137's worker): `ConvectiveFace.h` needs `HeatTransferCoeff`, which #138 adds in rumi-core; accepted as an order change, #137 now runs after #138, and no new Core item is needed (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: #138's worker noticed two stale docs. `crates/rumi-core/README.md:10` (the units list lacks `HeatTransferCoeff`): filed as CR #162, accepted (not Core) as an M2 work item after #138. `crates/rumi-thermal/README.md:7` (the key API lacks `Convection` and `run_steady_with_convection`): no CR, because #139 already lists that README in its Files and adds them (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: #137's worker noticed a stale doc, `crates/rumi-fem/tests/tolerances.rs:2-3` (its users list lacks `src/assemble.rs`'s unit tests); filed as CR #163, accepted (not Core) as an M2 work item after #137. Its other notes (the duplicate `#[path]` tolerances module, the local `stacked_cubes` builder) are recorded as unforced choices in #137's commit; its edge-node note (a node both fixed and convective has one summed reaction) goes to #139's worker (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M2 review round 1: 0 blocking, 4 backlog. Finding 1 (a convective face listed twice) is small and named, on `rumi-thermal/src/lib.rs`, which M2 changed: backlog #164 into M2. Finding 2 (`CONVENTIONS.md` units table) is Core: plain issue #165. Finding 3 offers two fixes: plain issue #166. Finding 4 is optional: plain issue #167. M2 is ticked after round 2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: #164's worker noticed a stale doc, `crates/rumi-thermal/README.md:19` (the `Error::Failed` cases lack a name listed twice); filed as CR #168, accepted (not Core) as an M2 work item after #164 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M2 review round 2: 1 blocking, 3 backlog. Finding 1 (`Error::Singular`'s docs and message ignore convection) filed as CR #169, accepted because it keeps every invariant and touches no Core file, as an M2 item after #168. Findings 2 and 3 are small and named, on `rumi-thermal/src/lib.rs`, which M2 changed: backlog #170 into M2 and backlog #171 into M2 (#171 after #170, same file). Finding 4 offers two fixes: plain issue #172. M2 is ticked after round 3 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: #170's worker noticed a stale doc, `crates/rumi-thermal/README.md:19` (the `Error::Failed` cases lack a tag whose every node other tags fix); filed as CR #173, accepted (not Core) as an M2 work item after #171 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M2 review round 3: 1 blocking, 0 backlog. Finding 1 (the by-name fixed check is unreachable beside #170's all-nodes check) filed as CR #174, accepted because it keeps every invariant and touches no Core file, as an M2 item after #173, with a test pinning the partly fixed (edge) case. M2 is ticked after round 4 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M2 review round 4: 0 blocking, 1 backlog (#175). It was found after round 3, so it stays a plain issue and the M2 reviews end here (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M2 accepted. O3 has machine oracles (`closed-form` Incropera §3.5, `property` energy balance) and runs unskipped and green; M2 exercises no `proposed` ADR (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-06 headless: #141 returns `Result` (`Error::SourceLength` on a count mismatch, as `solve_elastic`), not a bare `Vec`; #143 propagates it. #141's worker noticed a stale doc, `crates/rumi-fem/README.md:23-34` (Key types lack `element_stress`, `SourceLength` lacks `u`); filed as CR #176, accepted (not Core) as an M3 work item after #141. #140's note that the rumi-structural README lacks `bimaterial_stress.rs` needs no CR: #143 lists that README (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: #142's worker noticed two stale docs, `crates/rumi-fem/README.md:31` (Key types lack `von_mises` and `principal_stresses`) and `crates/rumi-fem/tests/tolerances.rs:2-3` (its users list lacks `src/stress.rs`); filed as CR #177, accepted (not Core) as an M3 work item after #176 (same README). #142's `principal_stresses` returns NaN if faer does not converge (non-finite input only), recorded in its commit (row: Split, CR triage, commit order, wave dispatch).
