# Plan #60: Multi-material fields on named faces

Status: done 2026-10-06
Branch: `plan/60-multi-material-fields`   PR: #74   Depends on: plan #25   Roadmap: `agent_docs/roadmap.md`, row C

## Problem

phos-core needs temperature and displacement fields on a lens assembly's optical faces (R3). Today rumi solves
one part of one material: `run_steady_from_step` takes one conductivity, `run_static` one E, ν and α, Gmsh
meshes one solid, and faces are only `gmsh:<id>`, with no names. The Onshape lens assembly STEP (E1-07) has
not landed. This plan builds what the assembly needs (bonded parts, a material per part, faces known by
name, a field export phos-core can read) on a stand-in two-part fixture, so it does not wait on the export.

## Outcomes

Oracle: where the expected values come from (`agent_docs/agents/workflow.md`, Oracles). R3's roadmap oracle
(the Onshape STEP; phos-core reads the fields) is the exit of the "Lens assembly" row. O1–O3 are new oracles,
the user's to approve.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | Steady conduction through two bonded parts of different materials, on one conformal Gmsh mesh | Given `fixtures/step/two_slab.step` (a 10 × 10 × 30 mm solid named `metal` under a 10 × 10 × 20 mm solid named `glass`, touching on z = 30 mm), k = 200 W/(m·K) for `metal` and 1.0 W/(m·K) for `glass`, T₀ = 300 K on z = 0 and T₁ = 320 K on z = 50 mm, insulated sides; when `rumi_thermal::run_steady_from_step` runs; then every node's T is linear in each part with the interface at T_i = (T₀·k_m/L_m + T₁·k_g/L_g)/(k_m/L_m + k_g/L_g), to round-off, and the two end reactions are ±(T₁ − T₀)·A/(L_m/k_m + L_g/k_g) | `closed-form` series conduction through a composite wall (Incropera, ch. 3); exact for Tet4: the solution is piecewise linear and the interface is a mesh face | `crates/rumi-thermal/tests/two_slab.rs::series_wall` |
| O2 | Linear thermo-elasticity with a material per part | Given the O1 fixture at a uniform 320 K (both ends fixed at 320 K), t_ref = 300 K, ν = 0 in both parts, `metal` E = 70 GPa, α = 23e-6 /K, `glass` E = 80 GPa, α = 7e-6 /K, rollers on z = 0 (u_z), x = 0 and x = 10 mm (u_x), y = 0 and y = 10 mm (u_y); when `rumi_structural::run_static` runs; then u_x = u_y = 0 and u_z = α_m·ΔT·z below the interface, α_m·ΔT·L_m + α_g·ΔT·(z − L_m) above it, to round-off | `closed-form` laterally constrained bimaterial column with ν = 0 (1D and piecewise linear, so exact for Tet4) | `crates/rumi-structural/tests/bimaterial_column.rs::bimaterial_column` |
| O3 | Each run exports its fields on named faces in the format ADR-0018 fixes, readable without rumi | Given the O1 and O2 runs; when they finish; then each run dir holds the ADR-0018 export (a new file, `export.json`; `fields.json` stays as it is, so no existing assertion changes): per named face (`glass:top`, `metal:bottom`, ...; unnamed faces stay `gmsh:<id>`) its nodes, coordinates in mm in the part frame, the field values with their unit (`T_K`, `u_mm`), the run id and its upstream chain; it parses into the export type, the committed JSON Schema equals `schemars::schema_for!` of that type (a sync check, no new dependency); and every value equals the run's `nodal.json` value at that node | `spec` ADR-0018 and its committed JSON Schema; `property` export values equal the nodal solution | `crates/rumi-thermal/tests/two_slab.rs::export_matches_nodal`, `crates/rumi-structural/tests/bimaterial_column.rs::export_matches_nodal` |

## Non-goals

- The Onshape lens assembly (E1-07), the fixture policy (E0-05) and phos-core reading the export (R3's exit): next plan, the "Lens assembly" row. The export is asked of the human now.
- Convection BC and the sphere (rest of E5-05), mount idealizations (E6-03, ADR), stress recovery (E6-04), `rumi-materials` and the OQ-10 review (E2-03): next plan, the "Lens loads" row. This plan passes properties by value per part, which every OQ-10 alternative keeps.
- Contact or gaps between parts: parts are bonded (one conformal mesh). Contact is nonlinear; first-order STOP models bond the parts.
- Selecting a fixed or roller face by name: `FacePlane` covers the stand-in; selection by name comes with E6-03's mounts.
- ~~A human-editable tag map file~~: back in scope as #76 (CR #75): Gmsh reads no face names from STEP (#62).
- Tet10, the cantilever, the external-solver cross-check: the "Bending accuracy" row (#35–#37).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #46 | absorb | `#46 reuse` in M4 |
| #45 | absorb | `#45 reuse` in M1 (before M4's ADR page) |
| #52 | absorb | `#52 reuse` in M3 (vector colour limits, for the O2 render) |
| #47 | absorb | rides with the per-tet conductivity item (comment-only, `tet4.rs`) |
| #54 | absorb | rides with the per-tet conductivity item (comment-only, `rumi-fem/tests/tolerances.rs`) |
| #57 | absorb | rides with the per-tet elastic material item, which touches `rumi-fem/src/lib.rs` (`Error::SourceLength` doc and `Display`) |
| #58 | absorb | rides with the per-tet elastic material item (one `one_tet()` test helper in `lib.rs`) |
| #55 | absorb | per-tet elastic material item: the material and loads structs drop both `too_many_arguments` |
| #56 | absorb | per-tet elastic material item: `common::errors` takes `&[f64]` |
| #51 | absorb | O2 acceptance-test item: the third structural test moves `read_json`, `upstream_of` into `tests/common/mod.rs` |
| #35, #36, #37 | related | "Bending accuracy" row |
| #44 | related | the human's ADR-0011 verdict on PR #34; workers follow its ask 2 (never assert a temporary guard) |

## Constraints and assumptions

- Gmsh stays a subprocess (`CLAUDE.md`, Subprocess boundary); tests that mesh fail without it, never skip.
- Clean room: the M1 spike reads Gmsh's reference manual and runs the Gmsh binary; never Gmsh source.
- Parts are bonded: `BooleanFragments{ Volume{:}; Delete; }{}` gives one conformal mesh (critic's Gmsh 4.15.2 run,
  2026-10-05: 0 duplicate nodes on the interface, 12 without; each part's side faces stay separate surfaces, so
  `FacePlane` selects both parts' x = 0 faces). Tet4 then reproduces O1's and O2's piecewise-linear solutions
  exactly. The interface surface touches two volumes, so it is interior: `read_msh` leaves it out of `boundary`.
- Names do not reach `$PhysicalNames`: Gmsh 4.15.2 turns STEP labels into entity names, which MSH 4.1 has no
  section for (critic's run: no `$PhysicalNames` block after any import). So `mesh_step` drives Gmsh through
  its Python API (the `gmsh` wheel already in `tools/oracle-gmsh/.venv`; still a subprocess) and writes
  `names.json` (entity dim and tag → name) beside `mesh.msh`. A solid's name is its region (`glass`); a face is
  `<region>:<face>` when named, else `gmsh:<id>` (`CONVENTIONS.md`: face tags are never renumbered); an unnamed
  solid's region is `gmsh:<volume tag>` (bar callers pass `{"gmsh:1": k}`). The M1 spike confirms
  `getEntityName` after fragmenting and finds how to write a STEP that carries names (`setEntityName` then
  `gmsh.write`, else named `PRODUCT` lines in the fixture, recorded as its source).
- Spike #62 answered it: only solid names reach Gmsh, from the STEP's `PRODUCT` name field (the last `/`
  component of `getEntityName`), and they survive fragmenting; `setEntityName` reaches no STEP and no face name
  reaches Gmsh by any route, so the fixture's solids are hand-named and faces are named by the #76 map (CR #75).
- Properties go by value, keyed by region name; a region with no material is an error, never a default.
- ADR-0018 links outside `agent_docs/adr/` by absolute GitHub URL, so the strict site build passes.
- No item asserts on `fields.json` changes: the export is a new file, so plan #4's and #25's assertions on
  `fields.json` (`o1_bar_steady.rs:69-76`, `o2_free_expansion.rs:90`, `rumi-thermal/src/lib.rs:241`) stand.
- O1 and O2 tolerances are round-off, in each crate's `tests/tolerances.rs`, justified by the exactness argument.
- Workers never assert a temporary `NotImplemented` guard in a test (#44 ask 2).
- `scripts/check.sh` is a `merge.sh` security trigger, so #45 makes this PR the human's to merge (`workflow.md`, Flow 4).

## Decisions

Relies on ADR-0006, 0007, 0009, 0010, 0011, 0014, 0016. Writes ADR-0018 (field export format, E7-03), `proposed`,
decided by the human before the export code (M4).

Roadmap (director: Choose, add or reorder rows): row C is split. C keeps this plan's scope (E3-09 v1, the
multi-material path, E7-03, the absorbed issues). Two new `later` rows follow it: "Lens loads" (convection
and sphere, E6-03, E6-04, E2-03 with the OQ-10 review; kill criterion C / R3 on E2-03 moves with it) and
"Lens assembly" (E1-07 [HUMAN], E0-05, the run on the Onshape STEP, phos-core reads the export: R3's exit
criterion and oracle).

Core changes, approved with this plan:
- Public API (phos-core and phos call none of it yet, so no follow-up there): `rumi_mesh::VolumeMesh` gains
  per-tet regions; `read_msh` drops interior surfaces and `rumi-mesh-gmsh` applies `names.json`;
  `rumi_mesh_gmsh::mesh_step` runs Gmsh's Python API instead of the CLI; `rumi_fem::solve_conduction` takes a
  conductivity per tet, `solve_elastic` a material per tet and a loads struct; `run_steady_from_step` and
  `run_static` take properties per region; `rumi_mesh::write_export` (new; run id and upstream passed as
  strings, so `rumi-mesh` gains no `rumi-jobs` dependency).
- `agent_docs/adr/0018-field-export.md` (new, proposed) and its JSON Schema.
- `scripts/check.sh` (#45) and `scripts/check-tests-touched.sh` (#46).

## Milestones

### M1: Names and bonding answered ✅ done 2026-10-05   GitHub: `P60 M1: Names and bonding answered`

Demo: the spike's issue comment and `11-quirks.md` entry (the script that writes a named two-part STEP, and
the names `getEntityName` returns after fragmenting it); the full `scripts/check.sh` building the site.
Proves: no outcome; it fixes M2's fixture and the names path (a spike milestone, as plan #25's M1), and puts
the site build in the gate before M4's ADR adds a page.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #62 | Spike (one session), Gmsh 4.15.2 Python API from `tools/oracle-gmsh/.venv`: (1) write a two-box STEP whose solids and faces carry names (`setEntityName` then `gmsh.write("x.step")`; else hand-named `PRODUCT` / `ADVANCED_FACE` labels); (2) `gmsh.merge` it, fragment, and list `getEntityName` for every volume and surface: do the names survive, on the right entities? (3) is `python3` on `PATH` the venv's when its `bin` is first? | spike because M2's fixture and names path depend on the answer, and a guess baked into an item is a known failure mode (`05-ai-failure-modes.md`); considered going straight to M2 on the critic's finding, ruled out because only the import half was checked, not the export or fragment-then-name | `agent_docs/knowledge/11-quirks.md` | spike: issue comment with the script, its command and the names it prints | none |
| #45 reuse | The full `check.sh` builds the docs site (`[ ! -f zensical.toml ] \|\| uvx zensical@0.0.67 build --strict`; the header notes it needs network on a cold `uvx` cache); `.gitignore` gains `site/` | forced (`workflow.md`, Docs: the site build line); first so the strict build guards M4's ADR page; considered stating in `CLAUDE.md` that the site stays out of the gate, ruled out because the workflow standard puts it in | `scripts/check.sh`, `.gitignore` | full `scripts/check.sh` green with the line; `--fast` unchanged | none |
| #77 | `CLAUDE.md` Commands: Setup says to install `uv` once; the full gate's step list names the site build (review M1 finding 1) | in Setup beside `cargo-deny` and Gmsh, the other one-time gate prerequisites; considered `README.md` only, ruled out because `CLAUDE.md` is where agents read the gate's commands | `CLAUDE.md` | `grep -n uv CLAUDE.md` finds the Setup line | #45 |
| #78 | `.gitignore` anchors `/site/` (review M1 finding 2) | anchored like `/target`; considered leaving `site/`, ruled out because it hides any `site` directory in the tree | `.gitignore` | `git check-ignore --no-index crates/foo/site/x.html` exits 1; `site/x.html` exits 0 | #45 |
| #80 | `CLAUDE.md`'s full-gate step list names the ignore-reason check (review M1 round 2 finding 2) | forced: the list claims to be everything `check.sh` runs (#77) | `CLAUDE.md` | `sed -n 16p CLAUDE.md` names it | #77 |
| #82 | `CLAUDE.md`'s gate step list in `check.sh`'s order (review M1 round 3 finding 2) | forced: the list mirrors `check.sh:33-37` | `CLAUDE.md` | `sed -n 16p CLAUDE.md` lists test before rustdoc | #80 |

### M2: Two materials conduct ✅ done 2026-10-05   GitHub: `P60 M2: Two materials conduct`

Demo: `cargo test -p rumi-thermal --test two_slab -- --nocapture` prints the max nodal error and the interface
temperature; a PNG of T on the PR.   Proves: O1

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #63 | O1 acceptance test, skipped; the `two_slab` fixture and its source | forced (`workflow.md`, TDD: the first item writes them skipped); the fixture is regenerated by the spike's script, recorded with its exact command in `fixtures/README.md` as `bar.step` is | `fixtures/step/two_slab.py`, `fixtures/step/two_slab.step` (+ `fixtures/README.md`, `crates/rumi-thermal/tests/two_slab.rs`, `crates/rumi-thermal/tests/tolerances.rs`) | `two_slab.rs::series_wall` ignored citing the last M2 item; oracle line closed-form | #62 |
| #64 | `VolumeMesh` gains per-tet `regions`; `read_msh` sets each tet's region to `gmsh:<volume tag>` and leaves surfaces that touch two volumes out of `boundary` | in the reader because the volume tag and the surface's adjacency are in the MSH already; considered tagging the interface `metal\|glass`, ruled out because no outcome reads interior faces and O3 exports boundary faces only | `crates/rumi-mesh/src/msh.rs`, `crates/rumi-mesh/src/lib.rs` (+ `..Default::default()` in the nine `VolumeMesh` literals: `rumi-fem/tests/patch.rs`, `rumi-fem/tests/common/mod.rs`, `rumi-fem/src/elastic.rs` ×2, `rumi-fem/src/assemble.rs`, `rumi-thermal/src/lib.rs`, `rumi-mesh/src/vtk.rs`; no assertion changes; `crates/rumi-mesh/README.md`) | unit: a hand-written MSH 4.1 with two volumes sharing one surface gives two regions and no boundary entry for the shared surface | #62 |
| #65 | `mesh_step` runs a Python script on Gmsh's API: merge, fragment (`BooleanFragments`), mesh, write `mesh.msh` and `names.json`; the reader applies the names (`<region>:<face>`, region `glass`) | forced (the critic's finding and the spike: names reach only the API; `CLAUDE.md`, Subprocess boundary keeps it a process); considered `gmsh` CLI plus `-save_all` parsing, ruled out because the MSH has no names | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/Cargo.toml` (`serde_json`, CR #85), `Cargo.lock`, `agent_docs/oracles/gmsh.md` (protocol v2, CR #85) (+ `crates/rumi-mesh-gmsh/README.md`, `tools/oracle-gmsh/README.md`) | `two_slab.step` meshes to one mesh with regions `metal` and `glass`, one interface surface not in `boundary`, and no two nodes within `COINCIDENT`; `bar.step` keeps its six `gmsh:<id>` tags (face names moved to #76, CR #75) | #64 |
| #76 | `mesh_step` reads an optional face map `<stem>.faces.json` beside the STEP (face name → a point on it, mm), a run input; `mesh.py` names the one post-fragment surface within `COINCIDENT` of each point; none or several is an error naming the face | a point because fragmenting renumbers surfaces and STEP face labels never reach Gmsh (#62); considered keying the map by `gmsh:<id>`, ruled out because ids shift on fragmenting and differ per export; considered naming faces by bounding-box rules in `mesh.py`, ruled out because it is not human-editable (E3-09 v1) | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/src/mesh.py`, `fixtures/step/two_slab.faces.json`, `agent_docs/oracles/gmsh.md` (protocol v3, CR #88) (+ `crates/rumi-mesh-gmsh/README.md`, `fixtures/README.md`) | `two_slab.step` with its map gives boundary faces `glass:top` and `metal:bottom`, the rest `gmsh:<id>`; a point on no face is an error naming it; `bar.step` without a map keeps six `gmsh:<id>` | #65 |
| #66 | `solve_conduction` takes a conductivity per tet; call sites pass a constant; rides #47, #54 | per tet because regions are a mesh concept and `rumi-fem` stays free of names; considered a per-region map, ruled out because the solver would need region names | `crates/rumi-fem/src/assemble.rs`, `crates/rumi-fem/src/lib.rs` (+ `tet4.rs` comment, `tests/tolerances.rs` comment, `tests/mms_thermal.rs` and `tests/patch.rs` call sites, `crates/rumi-thermal/src/lib.rs` call site, `crates/rumi-fem/README.md`) | unit: two stacked unit cubes (the `cube()` helper) with k₁ ≠ k₂, T fixed top and bottom, give T_i = (k₁T₀ + k₂T₁)/(k₁ + k₂) at the shared face; a wrong-length conductivity returns `Error::SourceLength` | #64 |
| #67 | `run_steady_from_step` takes `&BTreeMap<String, Conductivity>` per region (a region without one is an error); unskip O1 | a map because the caller knows parts by name and a key appears once; considered `&[(&str, Conductivity)]`, ruled out because a repeated name would need its own error | `crates/rumi-thermal/src/lib.rs` (+ call sites `{"gmsh:1": k}` in `o1_bar_steady.rs`, `o2_rod_generation.rs`, `rumi-structural/tests/o2_free_expansion.rs`, `o4_gravity_column.rs`; `crates/rumi-thermal/README.md`, `README.md`) | O1 green; unit: a region without a material is `Error::Failed` naming it | #63, #65, #66 |
| #89 | A face-map point on the bonded interface is an error naming the face, not a silent drop (review M2 finding 1) | in `lib.rs`, where the dim-2 names meet `boundary`, so `mesh.py` and protocol v3 stay as they are; considered filtering `mesh.py`'s candidates to one-volume surfaces, ruled out because it changes the oracle protocol (Core) | `crates/rumi-mesh-gmsh/src/lib.rs` | `faces_map_point_on_the_interface_is_an_error_naming_it`: `{"iface": [5, 5, 30]}` on `two_slab.step` is an error naming `iface` | #76 |
| #90 | `run_steady_from_step` rejects a conductivity keyed by no region of the mesh (review M2 finding 5) | checked in `steady_run` beside the missing-material check, the same `Error::Failed { what: "material" }`; considered ignoring unused keys, ruled out because a typo then goes unnoticed | `crates/rumi-thermal/src/lib.rs` | `material_for_no_region_is_an_error_naming_it`: an extra key `glas` is `Error::Failed` naming it | #67 |
| #95 | A face-map name equal to an existing boundary tag (`gmsh:1`) is an error naming it, not an overwrite (review M2 round 2 finding 1) | checked in `lib.rs` before the rename's insert, the `Error::GmshFailed` #89 uses; considered rejecting `gmsh:`-prefixed names when reading `faces.json`, ruled out because the collision, not the prefix, is the fault | `crates/rumi-mesh-gmsh/src/lib.rs` | `faces_map_name_equal_to_a_boundary_tag_is_an_error_naming_it`: `{"gmsh:1": [5, 5, 50]}` is an error naming `gmsh:1` | #89 |
| #96 | Two face-map names on one surface are an error naming both, not "interior" (review M2 round 2 finding 2) | a tag → name record in the dim-2 loop, so only the message changes; considered rejecting it in `mesh.py`, ruled out because it changes the oracle protocol (Core) | `crates/rumi-mesh-gmsh/src/lib.rs` | `two_faces_map_names_on_one_surface_is_an_error_naming_both`: `glass:top` and `glass:lid` on z = 50 name both, not `interior` | #95 |
| #97 | `steady_run`'s unused-material check tests keys against a set of the regions, not a scan per key (review M2 round 2 finding 4) | a `BTreeSet<&str>` built once; considered reusing the `k_tet` pass, ruled out because it mixes the two checks whose order 859c614 fixes | `crates/rumi-thermal/src/lib.rs` | refactor: `material_for_no_region_is_an_error_naming_it` and `region_without_a_material_is_an_error_naming_it` stay green | #90 |
| #101 | A `gmsh:<id>` face-map name is checked against the tags before any rename, so key order in `faces.json` does not decide it (review M2 round 3 finding 1) | a snapshot of the boundary tags taken once before the dim-2 loop; considered checking the live map plus the renamed record, ruled out because the snapshot states the rule (a name may not take another surface's original tag) directly | `crates/rumi-mesh-gmsh/src/lib.rs` | `faces_map_name_of_a_renamed_surface_tag_is_an_error_naming_it`: `{"x": [5, 5, 50], "gmsh:11": [5, 5, 0]}` is an error naming `gmsh:11` | #96 |

### M3: Two materials deform ✅ done 2026-10-05   GitHub: `P60 M3: Two materials deform`

Demo: `cargo test -p rumi-structural --test bimaterial_column -- --nocapture`; a PNG of u (warped) on the PR.
Proves: O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #68 | O2 acceptance test, skipped; #51's shared helpers | forced (`workflow.md`, TDD); #51 fires at the third structural test, which this is | `crates/rumi-structural/tests/bimaterial_column.rs`, `crates/rumi-structural/tests/common/mod.rs` (+ `o2_free_expansion.rs`, `o4_gravity_column.rs` use it, `tests/tolerances.rs`) | `bimaterial_column` ignored citing the last M3 item; oracle line closed-form | #67 |
| #69 | `solve_elastic` takes an `ElasticMaterial { e, nu, alpha }` per tet and a `Loads { temperature, t_ref, body_force }`; `run_static` passes its scalars as one material for every tet (signature unchanged), so the gate stays green; rides #55, #56, #57, #58 | structs because a per-tet material is the ninth argument, #55's trigger; considered three per-tet slices, ruled out because they keep `too_many_arguments` | `crates/rumi-fem/src/elastic.rs`, `crates/rumi-fem/src/lib.rs` (+ `src/assemble.rs` test (#58), `tests/mms_elastic.rs`, `tests/common/mod.rs` (#56), `crates/rumi-structural/src/lib.rs` call site, `crates/rumi-fem/README.md`) | unit: two stacked unit cubes with α₁ ≠ α₂, ν = 0, rollers on the sides and the base, uniform ΔT give u_z = α₁ΔT·z, then α₁ΔT + α₂ΔT·(z − 1) | #68 |
| #52 reuse | `render.py --field` takes a 3-component field's colour limits from the magnitude | forced (#52's fix, named there) | `tools/render/render.py` | re-render plan #25's O3 1.25 mm error field: colour bar from 0 to max \|u\| | none |
| #110 | `rumi_mesh_gmsh::open_mesh(run_dir)` reads `mesh.msh` with `names.json`'s region and face renames; `mesh_step_with` calls it; rumi-structural depends on rumi-mesh-gmsh (CR #109) | one public reader, so the names are parsed in one crate; considered re-parsing `names.json` in rumi-structural, ruled out because it duplicates `region_name` and leaves face names wrong for M4 | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-structural/Cargo.toml` (+ `crates/rumi-mesh-gmsh/README.md`) | unit: `open_mesh` on a `mesh_step` run of `two_slab.step` gives regions {glass, metal}, equal to `mesh_step`'s mesh | none |
| #70 | `run_static` takes `&BTreeMap<String, ElasticMaterial>` per region; unskip O2 | a map, as `run_steady_from_step`, so both products take materials one way; considered `&[(&str, ElasticMaterial)]`, ruled out as there (a repeated name) | `crates/rumi-structural/src/lib.rs` (loads the mesh through `open_mesh`) (+ call sites in `o2_free_expansion.rs`, `o4_gravity_column.rs`; `crates/rumi-structural/README.md`, `README.md`) | O2 green | #68, #69, #52, #110 |
| #111 | `run_static`'s two material errors are tested: a missing region and an unused key each give `Failed { what: "material" }` naming it (review M3 finding 1) | in `bimaterial_column.rs`, reusing its thermal run, so no new Gmsh call; considered unit tests in `rumi-structural/src/lib.rs`, ruled out because `run_static` needs a thermal run on disk | `crates/rumi-structural/tests/bimaterial_column.rs` | `bimaterial_column` asserts both errors and their names | #70 |
| #112 | `.gitignore` ignores `__pycache__/`; `test_render.py`'s `dont_write_bytecode` comment says what it does (review M3 finding 3) | ignore rather than `python -B` in the README, so no run can dirty the tree; considered documenting `-B`, ruled out because it relies on every caller | `.gitignore`, `tools/render/test_render.py` | running `test_render` leaves `git status --short` clean | #52 |
| #115 | `bimaterial_column.rs`'s `oracle:` rationale states the stresses right: with ν = 0 the side rollers carry σ_xx = σ_yy = −EαΔT per part, σ_zz = 0 (review M3 round 2 finding 1) | the reviewer's wording, matching `elastic.rs`'s sibling unit test comment; considered deleting the rationale, ruled out because the `oracle:` line should say why the closed form is exact | `crates/rumi-structural/tests/bimaterial_column.rs` (comment only) | none: a comment; `bimaterial_column` stays green | #111 |
| #117 | `tools/render/README.md`'s Use paragraph says a 3-component field (`u_mm`, `u_err_mm`) is coloured by its magnitude, from 0 (review M3 round 3 finding 2) | one clause in the existing paragraph, the reviewer's wording; considered a new subsection, ruled out because the paragraph already lists what `--field` draws | `tools/render/README.md` | none: a doc; `test_render.py::VectorClimTest` already covers it | #52 |

### M4: Fields phos-core can read ✅ done 2026-10-06   GitHub: `P60 M4: Fields phos-core can read`

Demo: `cat <run>/export.json` for the O1 and O2 runs and the O3 tests (schema sync, values equal `nodal.json`);
the human decides ADR-0018 before the export code.   Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #71 | ADR-0018 field export (E7-03), `proposed`: `export.json` per run beside `fields.json`; per named boundary face its nodes, coordinates, values with units, frame, run id and upstream chain; its JSON Schema; O3 acceptance tests, skipped | JSON with a schema because `serde_json` and `schemars` are workspace deps and phos-core is Rust; considered VTK (`result.vtk` exists), ruled out because it has no place for face names, frames or provenance | `agent_docs/adr/0018-field-export.md`, `crates/rumi-mesh/schema/export.schema.json` (+ `dev_docs/adr/` symlink, a `Decisions` nav section in `zensical.toml`, the two O3 tests) | O3 tests ignored citing the last M4 item; oracle line spec ADR-0018; full `check.sh` builds the site with the new page | #70, #45 |
| #72 | One export writer: `rumi_mesh::write_export` per ADR-0018 (run id and upstream as strings) | in `rumi-mesh` because it is mesh IO beside `write_vtk` (README layer diagram) and both products depend on it; considered replacing the two `fields.json` builders with it, ruled out because their files are asserted by plan #4's and #25's tests (ADR-0011) | `crates/rumi-mesh/src/export.rs`, `crates/rumi-mesh/src/lib.rs` (+ `crates/rumi-mesh/Cargo.toml` (`schemars`, `serde` from the workspace), `Cargo.lock`, `crates/rumi-mesh/README.md`) | unit: a two-tet mesh's export parses back into the type; the committed schema equals `schema_for!` of the type | #71 (decided) |
| #73 | Thermal and structural write `export.json`; unskip O3 | one call to `write_export` in each run, after `fields.json`; considered a separate `export` step over a finished run, ruled out because every run should carry it and a second step is a second run in the provenance DAG | `crates/rumi-thermal/src/lib.rs`, `crates/rumi-structural/src/lib.rs` (+ both READMEs, `README.md`) | O3 green | #72 |
| #46 reuse | `check-tests-touched.sh` reads the working tree for a single-ref range | forced (#46's fix, named there); considered documenting that the range must be `a..b`, ruled out because its usage takes any `git diff` range, a single ref included | `scripts/check-tests-touched.sh` | `scripts/check-tests-touched.sh 7753b9b` reports no missing `oracle:` line | none |
| #121 | `dev_docs/index.md` describes the site (its Decisions section, ADR-0018), not the adoption stub, and drops the `.gitignore` step `/site/` already did (CR #120) | edit the two sentences in place, because the rest of the page stays true; considered deleting the adoption text wholesale, ruled out because its Decisions and Serve sections guide the next ADR page | `dev_docs/index.md` | none: a doc; `zensical build --strict` green, no `Replace this stub` line | none |
| #123 | `zensical.toml`'s `site_dir` comment says `.gitignore` already ignores it (CR #122) | reword the one comment, because only it is untrue; considered deleting it, ruled out because it says where serve and build write | `zensical.toml` | none: a comment; `zensical build --strict` green | none |
| #126 | `export.schema.json` pins `version` to 1 (`minimum` = `maximum` = 1), so a reader validating against the schema alone rejects a version 2 file (review M4 finding 2) | `#[schemars(range(min = 1, max = 1))]` on `FieldExport::version`, schema regenerated; considered pinning `frame` to `step` too, ruled out because ADR-0018 makes another frame a revisit, not a version bump | `crates/rumi-mesh/src/export.rs`, `crates/rumi-mesh/schema/export.schema.json` | `schema_pins_version_1`; `committed_schema_matches_type` stays green | #73 |
| #127 | Both O3 tests parse the run's `export.json` into `rumi_mesh::FieldExport`, as O3's row says (review M4 finding 3) | one added line beside `assert_keys`, which stays because serde ignores unknown keys; considered replacing `assert_keys`, ruled out for that reason | `crates/rumi-thermal/tests/two_slab.rs`, `crates/rumi-structural/tests/bimaterial_column.rs` | both `export_matches_nodal` green with the parse | #73 |
| #129 | The top-level and rumi-mesh READMEs name the JSON field export among `rumi-mesh`'s IO (review M4 round 2 finding 1) | the two sentences edited in place, as the finding states them; considered rewriting the rumi-mesh README's opening paragraph, ruled out because only its first sentence is incomplete | `README.md`, `crates/rumi-mesh/README.md` | none: a doc; `scripts/check.sh --fast` green | #127 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| Gmsh cannot write a STEP with names | no named fixture | the spike's fallback: hand-named `PRODUCT` / `ADVANCED_FACE` labels, recorded as the fixture's source; else a CR adds the tag map file (E3-09 v1's second half) |
| Fragmenting drops or moves entity names | names on the wrong faces | the spike checks names after fragmenting; the `mesh_step` item's test pins `glass:top` |
| `python3` on `PATH` is not the venv's | `import gmsh` fails | the spike checks it; `mesh_step` reports it as `GmshUnavailable` with the venv instructions, as today |
| Onshape names differ from Gmsh-written ones | the "Lens assembly" row finds no names | that row's first item checks the Onshape STEP; the reader does not care where names come from |
| ADR-0018 decided late | M4 waits | M4's first item; M1–M3 do not need it |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-05 headless: row C split into C (this plan), "Lens loads" and "Lens assembly": C as written is about three plans' worth (≈30 items) and needs the Onshape STEP only at its end (row: Choose, add or reorder rows).
- 2026-10-05 headless: E2-03 and the OQ-10 review go to "Lens loads": properties by value per region are compatible with every OQ-10 alternative, so nothing here forecloses the review (row: Choose, add or reorder rows).
- 2026-10-05 headless: critic (claude-fable-5-1) findings applied: 1 names path (Gmsh 4.15.2 writes no `$PhysicalNames` from STEP labels; `mesh_step` moves to the Python API and `names.json`, the spike re-aimed at export and fragment-then-name), 2 and 3 call sites and `VolumeMesh` literals listed, 4 interior interface left out of `boundary`, 5 unit tests on stacked cubes, 8 the export is a new `export.json` so no assertion changes, 9 schema sync check instead of a validator (no new dependency), 10 #45 moved to M1 and ADR links absolute, 11 #57 and #58 moved to the elastic item and the writer takes strings, 12 Approach cells given alternatives. Finding 7 (the split moves C's exit criterion; E1-07 not asked) taken into the oracle escalation, which also asks for the export (row: Choose, add or reorder rows).
- 2026-10-05 #61 (user): approve
- 2026-10-05 headless: plan approved and published: #61 approved O1–O3's oracles and the split; no Approach cell contested after the critic's findings were applied (row: Choose, add or reorder rows).
- 2026-10-05 #62 (spike): STEP carries solid names (hand-named `PRODUCT` lines) through fragmenting, but no face names by any route; fragmenting renumbers surfaces.
- 2026-10-05 headless: CR #75 accepted: the face tag map (E3-09 v1's second half, the Risks row's fallback) becomes #76 in M2 after #65; #65's test drops `glass:top`; no oracle or acceptance test changes (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #77 into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #78 into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #80 into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #82 into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: M1 accepted: every acceptance check has a machine oracle (the spike's printed names, the full `scripts/check.sh` building the site) and M1 exercised no `proposed` ADR (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-05 headless: review M1 round 4 finding (stale Constraints) filed as #84 after round 3; the Constraints text is corrected here.
- 2026-10-05 #86 (user): accept
- 2026-10-05 headless: CR #85 accepted per #86: #65's Files gain `crates/rumi-mesh-gmsh/Cargo.toml` (`serde_json` from the workspace), `Cargo.lock` and `agent_docs/oracles/gmsh.md` (protocol v2); no new item (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: CR #88 accepted: #76's Files gain `agent_docs/oracles/gmsh.md` (protocol v3: `faces.json` run input, `coincident_mm` in `params.json`, dim-2 entries in `names.json`); it keeps every invariant and documents the scope CR #75 already accepted, as #86 took protocol v2 with #65; no new item (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #89 into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #90 into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: review M2 round 1 findings 2, 3, 4 and 6 stay plain issues #91–#94: 2, 4 and 6 need Core CRs, 3 spans three files (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #95 into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #96 into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #97 into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: review M2 round 2 findings 3 and 5 stay plain issues #98, #99: 3 needs a Core CR (`CLAUDE.md`, `ci.yml`), 5 adds a file and can ride M4's #73 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #101 into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: review M2 round 3 findings 2 and 3 stay plain issues #102, #103: 2 needs a test edit or an error-type choice, 3 needs a Core CR (`gmsh.md`) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: review M2 round 4: 0 blocking; its five findings came after round 3 and stay plain issues #104–#108 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: M2 accepted: O1's oracle is closed-form (`two_slab.rs::series_wall`, green, max nodal error 9.1e-13 K) and M2 exercised no `proposed` ADR (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-05 headless: CR #109 (from #70) accepted: `run_static` read `mesh.msh` without `names.json`, so O2's `metal` and `glass` were `gmsh:1` and `gmsh:2`. New item #110 (`rumi_mesh_gmsh::open_mesh`; rumi-structural gains a downward workspace edge that rumi-thermal already has, not a new third-party dependency); #70 runs after it (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #111 into M3 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #112 into M3 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: review M3 round 1 findings 2 and 4 stay plain issues #113, #114: 2's fix is a choice the #69 Behaviour cell already made, 4 is file-wide across ten tests (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #115 into M3 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: backlog #117 into M3; review M3 round 3 finding 1 stays plain issue #116: it adds a function to `rumi-mesh`, outside M3's Files, across three files (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: review M3 round 4: 0 blocking; its two findings came after round 3 and stay plain issues #118, #119 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: M3 accepted: O2's oracle is closed-form (`bimaterial_column.rs::bimaterial_column`, green, max nodal error 2.2e-16 mm) and M3 exercised no `proposed` ADR (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-05 headless: CR #120 accepted (stale doc from #71's worker, `dev_docs/` is not Core): work item #121 in M4 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-05 headless: #72's Files gain `crates/rumi-mesh/Cargo.toml` and `Cargo.lock`: #71 generated the schema with `schemars` 0.8, a workspace dependency no crate uses yet, so the sync test needs it in `rumi-mesh` ; the generator source is on #72 (row: Split, CR triage, commit order, wave dispatch). The edge itself puts a new crate in `Cargo.lock`, so it is the user's (row: adding a dependency, as #86) and goes to them with ADR-0018's decision.
- 2026-10-05 headless: CR #122 accepted (stale comment from #121's worker, `zensical.toml` is not Core): work item #123 in M4 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 #124 (user): accept
- 2026-10-06 headless: ADR-0018 accepted per #124; #72 and #73 unblocked (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-06 headless: backlog #126 into M4 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: backlog #127 into M4 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M4 round 1 finding 1 stays plain issue #128: `scripts/` is Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: backlog #129 into M4 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M4 round 2 finding 2 stays plain issue #130: two fixes, and ADR-0018 accepts the risk (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: review M4 round 3: 0 blocking, nothing pulled in; its one finding stays plain issue #131: two fixes, not part of M4 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-06 headless: M4 accepted: O3's oracles are spec (ADR-0018 and its committed schema, `committed_schema_matches_type` green) and property (export values equal `nodal.json`; both `export_matches_nodal` green), and ADR-0018 was accepted before the export code (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-06 headless: `CLAUDE.md` commands re-verified: full `scripts/check.sh` green (fmt, clippy, tests, rustdoc, `cargo deny` 0.20.2, `uvx zensical` site build) and `scripts/check.sh --fast` green, with Gmsh 4.15.2 from `tools/oracle-gmsh/.venv` on `PATH`, `uv` 0.12.23, rustc 1.94.1.
- 2026-10-06 headless: plan done; merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
