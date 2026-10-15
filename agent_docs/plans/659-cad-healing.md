# Plan [#659]: CAD healing

Status: done 2026-10-15
Branch: `plan/659-cad-healing` PR: none yet Depends on: plan [#572] Roadmap: `agent_docs/roadmap.md`, row M

## Problem

Real exports will look like the Onshape lens assembly (`fixtures/step/Cooke Triplet Barrel Demo.step`, E1-07), and
it does not mesh: Lens 1 and Lens 3 overlap the barrel wall, Lens 2's rim fails `PLC Error` and Lens 2 shares no face
with the barrel (`agent_docs/knowledge/12-cad-healing.md`, Defect table). v1 ran on a scripted triplet instead
(ADR-0022). Row M heals what the probes show healable, Lens 1 and Lens 3, on the Gmsh path, so a real export
meshes through `mesh_step`. It also takes the verified bug plan [#572] left in `rumi-mcp`'s error kinds.

## Ground truth (2026-10-13)

- `mesh_step` and `mesh_step_spec` (`crates/rumi-mesh-gmsh/src/lib.rs:132,162`) copy the STEP, `params.json`,
  `mesh.py` and an optional `<stem>.faces.json` (`step.with_extension("faces.json")`, `:198`) into a `rumi-jobs`
  run as hashed inputs, then run `python3 -I mesh.py` there (protocol v5, `agent_docs/oracles/gmsh.md`, Core).
- `mesh.py` merges the STEP, `fragment`s every volume against the others, locates each `faces.json` point on
  exactly one surface after the fragment, and meshes. It has no step between `merge` and `fragment`.
- A face-map error is printed with a `faces.json:` prefix and reaches Rust as `Error::GmshFailed`; `rumi-mcp`
  reports it as `gmsh_failed`. A heal error can take the same path with no new `Error` variant.
- The rumi-mcp `mesh` tool and `rumi mesh` call `mesh_step_spec` with the request's `step_path`, so a sidecar
  beside the STEP reaches them with no change to either (`crates/rumi-mcp/src/tools.rs:295`).
- The heal H's probes support: cut the barrel by Lens 1 and Lens 3 (`occ.cut`, `removeTool=False`), then
  `fragment` with `Geometry.OCCBooleanGlue` 0 (its default). It passes for both lenses together, with Lens 2 and
  `Image Plane` removed first and the 279 free curves (`Curve N` sketch curves, no adjacent surface) removed
  (`12-cad-healing.md`, `probe4.py`, "Lens 1 and Lens 3 only").
- Planner's probe, 2026-10-13, pinned Gmsh 4.15.2, the same flow on the STEP as exported, out of tree (recipe in
  `12-cad-healing.md`, Probe recipe): the four optical faces stay whole and are not shared with the barrel
  (Lens 1: 297.970 and 283.461 mm², after 297.971 and 283.462; Lens 3: 184.640 and 177.023 mm², after 184.641
  and 177.023), each lens shares 24 surfaces with the barrel (the rim), the barrel is one volume, and
  `generate(3)` at 1 mm gives 9,874 nodes in 3 s. So the existing point face map names each optical face after
  the heal: the face identity ADR-0022 asked for is the face map's, located after the boolean. Not checked:
  `read_msh` and the `rumi-validate` checkers on that mesh.
- Orphan faces: `occ.cut` with a tool that does not enter the `fragment` leaves surfaces that bound no volume and
  that no tried API removes (`11-quirks.md`, 2026-10-11 entries; `probe4.py` `only Lens N` rows, `orphans=2`).
  They arise only when a cut tool leaves the model before `fragment`; a tool that enters the `fragment` has its
  faces consumed (`orphans=0` in the `L1+L3 cut` row).
- Solid names in the STEP (last `/` component, as regions): `Barrel`, `Lens 1`, `Lens 2`, `Lens 3`, `Image Plane`.
- Optical face tags: ADR-0023 numbers the triplet's faces `opt:0`–`opt:5` along +Z, phos-core's interface indices.
- `rumi-mcp` (`crates/rumi-mcp/src/tools.rs`): `core_error` maps `"convection"` to `unknown_face` (`:279`),
  reached only by a negative `h` ([#601]); `gmsh_kind` (`:262`) and `core_error` pick kinds by `contains` on text
  that embeds Gmsh's stderr and face names ([#602]); the `mesh` tool maps its typed `rumi_mesh_gmsh::Error` through
  that text (`:298`) while `inspect` matches it typed (`:327`); `existing_run` (`:450`) checks only that the
  manifest exists, so `inspect` on a thermal run fails with `io` ([#647]). `ConvectionDto.h_w_per_m2_k` is a
  bare `f64` (`:151`); `MeshRequest::spec` already rejects `size_mm <= 0` as `invalid_request` (`:86`).
- Spec E8-01 (`agent_docs/specs/E8-01-mcp-tools.md`, approved, Core), Error kinds (`:89`): `solve_failed`'s
  source omits `conduction solve` ([#611]); no `unknown_tool` row though `submit` gives it and
  `docs/agent-guide.md:71` documents it ([#620]); no row for a negative `h` or a run of the wrong tool.
  `docs/agent-guide.md:57-72` has the user-facing copy of the table.
- `mesh.py` is a hashed run input (`crates/rumi-mesh-gmsh/src/lib.rs:216-218`), so any edit to it changes every
  gmsh run id and, through `upstream`, every thermal run id. `crates/rumi-cli/tests/session.rs:82-83` asserts the
  thermal id it got equals the literal in `crates/rumi-cli/tests/bar/structural_static.json:2` ([#603]), and
  `docs/agent-guide.md`'s worked session prints three literal run ids. Editing that JSON or that assertion is a test
  change (ADR-0011): it needs the user's `tests-changed-approved` label on the PR.
- `read_msh` skips points and lines (`crates/rumi-mesh/src/msh.rs:16-17`), so free curves cannot fail it.
- `MeshRequest.step_path`'s doc (`crates/rumi-mcp/src/tools.rs:72`, the schema `rumi tools` prints) and spec E8-01
  `:47` name only `<stem>.faces.json`. `rumi mesh` prints only the run id (`crates/rumi-cli/src/main.rs:70-78`).
- Tests: `cargo test -p rumi-mesh-gmsh` (Gmsh venv on `PATH`), `cargo test -p rumi-mcp`; `scripts/check.sh --fast` per item.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The Cooke STEP as exported meshes through `mesh_step` with Lens 1 and Lens 3 each bonded to the barrel, as one valid mesh (CR [#686] extended it to all three lenses; CR [#695], per [#693], kept Lens 2 dropped) | given `Cooke Triplet Barrel Demo.step` as exported, with `Cooke Triplet Barrel Demo.heal.json` and `.faces.json` beside it, at the default `IMPORT_BOOLEAN`; when `mesh_step` at 1 mm; then the regions are `Barrel`, `Lens 1`, `Lens 3`, every check in `Check::ALL` ran with no violation, and each lens shares at least one triangle with the barrel | `fixture` the Cooke STEP as exported (E1-07) with H's pass for Lens 1 and Lens 3 (`12-cad-healing.md`, `probe4.py`); `property` the `rumi-validate` checks | `crates/rumi-mesh-gmsh/tests/cooke.rs::cooke_heals_lens1_and_lens3` |
| O2 | The heal leaves every optical face of Lens 1 and Lens 3 as exported (CR [#695], per [#693]) | same mesh; then `opt:0`, `opt:1`, `opt:4`, `opt:5` are boundary tags and each one's meshed area A satisfies A_CAD − B ≤ A ≤ A_CAD, with A_CAD the face's area in the STEP before any heal and B the bound of `triplet_optical_faces_have_their_cap_areas` (`FACET_SAG`, `rumi-core::tolerance`) at the face's rim radius a and the radius R of the sphere through its rim and apex | `fixture` the Cooke STEP as exported: each optical face's area, rim radius and apex read by the pinned Gmsh (OCCT `occ.getMass`, `getBoundingBox`) before any heal, recorded with the command in `fixtures/README.md` | `crates/rumi-mesh-gmsh/tests/cooke.rs::cooke_optical_faces_keep_their_areas` |
| O3 | A negative convection `h` and an `inspect` of a run that is not a mesh run are request errors of the kinds spec E8-01 names | given a valid thermal request with `h_w_per_m2_k: -1`, and a thermal run id passed to `inspect` as `mesh_run_id`; when each tool is called; then the kinds are `invalid_request` and `run_not_found`, and no run is created for the first | `spec` E8-01 Error kinds, as amended by M2's first item | `crates/rumi-mcp/tests/tools.rs::negative_h_is_invalid_request`, `crates/rumi-mcp/tests/tools.rs::inspect_of_a_thermal_run_is_run_not_found` |

## Non-goals

- Lens 2 (follow-on [#696]): at 1e-3 mm it meshes only with the Image Plane kept; with it dropped, the only
  `fragment` order that meshes renumbers the surfaces that existing tests pin (CR [#695]), and the rim rebuild is larger ([#693]).
- Automatic healing (detect overlaps, pick which body yields): the probes support one explicit composition; an
  automatic rule has no probe behind it. Next healing row, with a second real export.
- The other dirty-CAD classes (gaps, sliver faces, tiny edges, non-manifold shells): paper only, unprobed (`12-cad-healing.md`).
- A thermal-structural run or a phos-core export on the Cooke mesh: no exit criterion asks for it; the run path
  is the triplet's (row J), and a healed mesh enters it unchanged.
- `Image Plane` meshed: a reference body, not structure; dropped by the heal map. A later row adds it if phos-core needs it.
- [#646], [#511], \[#302\]: the conditions the roadmap set did not hold (Existing issues).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#601] | absorb | M2, reuse: a negative `h` is `invalid_request` |
| [#602] | absorb | M2, reuse: typed kinds on the mesh path, prefix-anchored elsewhere |
| [#647] | absorb | M2, reuse: a run of the wrong tool is `run_not_found` |
| [#611] | absorb | M2, the spec item: `conduction solve` in `solve_failed`'s row |
| [#620] | absorb | M2, the spec item: an `unknown_tool` row, as `submit` and the guide already have |
| [#603] | absorb | M1, reuse: `bar_session` feeds the thermal id it got into the structural request, so a `mesh.py` change no longer turns O1 of plan [#572] red; needs `tests-changed-approved` (Change log) |
| [#646] | related | no item edits `open_mesh`: the heal is in `mesh.py` before `fragment` |
| [#511] | related | no item lists `crates/rumi-mesh/src/msh.rs` |
| [#302] | related | the Cooke mesh (about 10k nodes) is the size of the bar at h=1, measured at 60 ms by the issue; not the slowest test |
| [#630], [#645], [#623], [#604], [#648] | related | `rumi-mcp`/`rumi-validate` files no M2 item lists, or a test edit (ADR-0011) |

## Constraints and assumptions

- Clean room (ADR-0002): Gmsh's reference manual and the pinned binary only. Subprocess boundary: the heal runs in `mesh.py`.
- Tests are immutable (ADR-0011): one existing test changes, [#603]'s `bar_session` (its pinned run id), under the user's
  `tests-changed-approved` label on the PR; every other test here is new.
- Assumption: the healed Cooke mesh passes `read_msh` and every `rumi-validate` check (the probe checked only
  `generate(3)`). False: M1's heal item stops and the orchestrator escalates (Risks).
- Assumption: the Cooke optical faces are close enough to spheres that the triplet's bound holds with R from rim
  and apex. False: the fixture item stops with a CR on O2's bound (a user decision: it changes an acceptance test).
- Assumption: a volume keeps its STEP name through `occ.cut` only if `mesh.py` sets it again: the heal item renames
  each cut result to its object's name (`gmsh.model.setEntityName`) and O1 checks the regions.

## Decisions

- Relies on ADR-0022 (healing on the Gmsh path, starting from the barrel cut), ADR-0023 (`opt:` numbering),
  ADR-0002, ADR-0005, ADR-0011, ADR-0019 (no MPCs: no tied contact here).
- Writes ADR-0025 `proposed`: CAD healing on the Gmsh path is an explicit per-STEP heal map
  (`<stem>.heal.json`: `drop` names, then `cut` pairs, applied before `fragment`; a cut tool may not be dropped, so
  every tool enters the `fragment` and no orphan face can arise), not a `MeshSpec` field, not a key in
  `faces.json` and not automatic overlap detection. M1 exercises it; the M1 demo gives it a verdict.
- Core changes, approved with the plan: `agent_docs/oracles/gmsh.md` (protocol v6: the optional `heal.json`
  input), `agent_docs/adr/0025-*.md` (new) and its `dev_docs/adr/` symlink with a `zensical.toml` nav line,
  `agent_docs/specs/E8-01-mcp-tools.md` (Error kinds rows, and `:47`'s `step_path` line gains `<stem>.heal.json`;
  approved spec). No public Rust API changes:
  `mesh_step`'s signature, `MeshSpec` and `Error` stay as they are. Revised by CR [#686] (the user, [#687]):
  `MeshSpec` gains `boolean_tolerance`, `rumi-core::tolerance` gains `IMPORT_BOOLEAN`, `gmsh.md` moves to protocol v7,
  and ADR-0025 makes the tolerance the general heal (phos-core does not use `MeshSpec`).
- No new dependency.

## Milestones

### M1: the Cooke STEP heals and meshes ✅ done 2026-10-15 GitHub: `P659 M1: Cooke heal`

Demo: `cargo test -p rumi-mesh-gmsh --test cooke -- --nocapture` prints the regions, the triangles each lens
shares with the barrel and each optical face's A, A_CAD and B; and `rumi mesh req.json` with
`{"step_path": "fixtures/step/Cooke Triplet Barrel Demo.step", "size_mm": 1}` (`rumi mesh req.json --runs runs`)
prints one run id, and `jq -r '.[] | select(.dim == 2) | .name' runs/<id>/names.json` prints `opt:0`, `opt:1`,
`opt:4`, `opt:5`. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#661] | O1, O2 acceptance tests, skipped, and the Cooke sidecars: `heal.json` (`{"drop": ["Lens 2", "Image Plane"], "cut": [["Barrel", "Lens 1"], ["Barrel", "Lens 3"]]}`), `faces.json` (a point on each of the four optical faces, `opt:0`, `opt:1` on Lens 1 and `opt:4`, `opt:5` on Lens 3, ADR-0023's numbering of the same surfaces, each evaluated on the face by the pinned Gmsh so it lies within `PROBE`), and `fixtures/README.md`: the Cooke row rewritten (meshes with its heal map, Lens 1 and Lens 3) and each face's A_CAD, rim radius, apex and probe point recorded with the command that read them | forced (`workflow.md`, TDD: the first item writes them skipped; O2's oracle is recorded before the code it checks). `cooke.rs` carries its `oracle:` line. Stop: a face's mid-aperture point lies off the sphere through its rim and apex by more than `FACET_SAG` (O2's bound does not hold: CR) | `crates/rumi-mesh-gmsh/tests/cooke.rs`, `fixtures/step/Cooke Triplet Barrel Demo.heal.json`, `fixtures/step/Cooke Triplet Barrel Demo.faces.json`, `fixtures/README.md` | `cooke_heals_lens1_and_lens3`, `cooke_optical_faces_keep_their_areas` (both `#[ignore = "#663: heal.json is not read yet"]`) |  |
| [#662] | ADR-0025 `proposed`: CAD healing is an explicit per-STEP heal map applied before `fragment` | forced (`workflow.md`, Plans: a decision with a real alternative is an ADR; M1 exercises it) | `agent_docs/adr/0025-heal-map.md`, `dev_docs/adr/0025-heal-map.md` (symlink), `zensical.toml` | none (doc; `check.sh` builds the site) |  |
| [#603] reuse | `bar_session` takes the thermal run id the CLI printed and feeds it into the structural request through `rumi structural_static -` (stdin); the literal leaves `bar/structural_static.json` and the README sentence goes; the guide's worked-session ids are marked as an example that changes with the pin | forced ([#603]'s fix; the next item edits `mesh.py`, a hashed input, which turns the pinned id red with no defect). Needs `tests-changed-approved` (ADR-0011) | `crates/rumi-cli/tests/session.rs`, `crates/rumi-cli/tests/bar/structural_static.json`, `docs/agent-guide.md` | `bar_session` green before and after a `mesh.py` edit |  |
| [#668] | `crates/rumi-cli/README.md` How to test: the bar's thermal run id comes from the session (`rumi structural_static -`, stdin), not `tests/bar/structural_static.json` (CR [#667]) | delete the stale sentence and say how the id travels now, because the file no longer holds one; considered leaving it (it names a key that is gone) | `crates/rumi-cli/README.md` | none (doc) | [#603] |
| [#663] | Heal before `fragment`: an optional `<stem>.heal.json` beside the STEP is copied as a hashed run input `heal.json`; with it, `mesh.py` (after a `synchronize`) drops each `drop` solid recursively and every curve with no adjacent surface, cuts each `cut` pair's first solid by its second (`removeTool=False`) and names each result volume with the object's name (`setEntityName`), then fragments as today; without it, the run is v5's. An unknown or repeated solid name, or a `cut` tool that is also dropped (it would leave orphan faces, `11-quirks.md` 2026-10-11), fails with a `heal.json:` prefix naming it (`Error::GmshFailed`). Protocol v6 in `gmsh.md` and the `protocol v5` strings in `mesh.py` and `lib.rs`; the crate README, `docs/agent-guide.md:24`, spec E8-01 `:47` and `MeshRequest.step_path`'s doc (`tools.rs:72`) gain the sidecar; O1, O2 stay skipped, their reasons naming [#671] | a sidecar beside the STEP because the face map already travels that way, so `rumi mesh`, the MCP `mesh` tool and every caller get it with no API or DTO change; considered a `MeshSpec` field (a public API phos-core consumes, and every request DTO grows), a key in `faces.json` (every top-level key there is a face name, gmsh.md) and automatic overlap detection (no probe says which body yields). Orphans refused up front because a tool that enters the `fragment` leaves none; considered a post-cut orphan check (no `heal.json` this item allows can reach it). Stop: the healed Cooke mesh fails `read_msh` or a `rumi-validate` check, or a lens shares no triangle with the barrel (the M row's kill criterion) | `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/tests/cooke.rs` (`#[ignore]` reasons), docs: `agent_docs/oracles/gmsh.md`, `crates/rumi-mesh-gmsh/README.md`, `docs/agent-guide.md`, `agent_docs/specs/E8-01-mcp-tools.md`, `crates/rumi-mcp/src/tools.rs` (doc comment) | `lib.rs` unit tests: `heal_json_is_a_hashed_input`, `heal_unknown_solid_fails_naming_it`, `heal_dropped_cut_tool_fails_naming_it` | [#661], [#662], [#603] |
| [#671] | With a `heal.json` in the run, `mesh.py` merges coincident nodes after `generate(3)` (`removeDuplicateNodes`), clearing CR [#669]'s 264 coincident seam nodes; without it, the run is unchanged; `gmsh.md` (v6) and the crate README say so; unskip O1, O2 | CR [#669] accepted ([#670]): `removeDuplicateNodes` because the duplicates are seam vertices within 1e-6 mm that `fragment` leaves unmerged and it drops 247 of them in the worker's probe; considered a `Geometry.Tolerance` option before `fragment` (unprobed). Only with `heal.json` so v5 runs keep their meshes. After [#663] because the merge can only be checked on the healed mesh. Stop: a `rumi-validate` violation remains, the merge joins non-coincident nodes, or a lens shares no triangle with the barrel (kill R3) | `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/tests/cooke.rs` (unskip only), docs: `agent_docs/oracles/gmsh.md`, `crates/rumi-mesh-gmsh/README.md` | `cooke_heals_lens1_and_lens3`, `cooke_optical_faces_keep_their_areas` unskipped and green | [#663] |
| [#679] | A dropped solid loses its name before `occ.remove`, so a volume `fragment` makes with its tag is unnamed, not the dropped region (CR [#672], review M1 round 1) | clear the name in the drop loop because the reviewer's probe shows the name outlives `occ.remove` and lands on a fragment piece; considered `removeEntityName(raw)` (probed equally; the tag form needs no raw name) | `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/src/lib.rs` (tests) | `heal_dropped_name_does_not_return_on_a_fragment_piece` | [#671] |
| [#680] | The `gmsh_failed` rows of the guide and spec E8-01 name heal-map errors (CR [#673], review M1 round 1) | the rows a `heal.json:` error reaches; the plan approves Error kinds row edits | `docs/agent-guide.md`, `agent_docs/specs/E8-01-mcp-tools.md` | none (doc) | [#671] |
| [#674] | CR [#669]'s seam-node finding in `11-quirks.md`, the `12-cad-healing.md` pass row and ADR-0025's Decision (review M1 round 1, backlog) | small and named: the learning lives only in a commit message | `agent_docs/knowledge/11-quirks.md`, `agent_docs/knowledge/12-cad-healing.md`, `agent_docs/adr/0025-heal-map.md` | none (doc) | [#671] |
| [#675] | O2's oracle probe inlined in `fixtures/README.md` so the recorded values regenerate (review M1 round 1, backlog) | small and named; inline beside the table because the recorded command names an out-of-tree file | `fixtures/README.md` | none (doc) | |
| [#676] | A cut that consumes its object, or splits it when the object is cut again, fails with `heal.json:` naming it (review M1 round 1, backlog) | small and named; checked after each cut because the result is known there; considered checking in `solid_tags` (blames the map) | `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/src/lib.rs` (tests), `agent_docs/oracles/gmsh.md` | `heal_cut_that_consumes_its_object_fails_naming_it` | [#679] |
| [#677] | A test for each malformed-`heal.json` path (review M1 round 1, backlog) | small and named: one `heal_error` call per case, as the faces.json tests | `crates/rumi-mesh-gmsh/src/lib.rs` (tests) | `heal_malformed_json_fails_naming_the_cause` | [#676] |
| [#681] | A cut that splits its object fails naming the split when a later pair uses it as object or tool; a cut clears its object's old name as `drop` does; the README and `mesh.py` heal-error lists match `gmsh.md` (review M1 round 2, backlog 1-3) | small and named, one item because all three touch the cut loop; the name clearing rides with finding 1's test because it has no observable effect alone (the tests-touched gate) | `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/src/lib.rs` (tests), `crates/rumi-mesh-gmsh/README.md`, `agent_docs/oracles/gmsh.md` | `heal_cut_that_splits_its_object_fails_naming_it_when_used_as_a_tool` | [#677] |
| [#683] | A cut clears its object's old name unconditionally, as `drop` does (CR [#682], review M1 round 3); a split with no later use keeps every piece in the object's region (round 3 backlog 2) | one item because the CR's one-line change needs a test to pass the tests-touched gate; the test pins the observable split naming because a freed cut tag can't be reused by `fragment` (cut results take higher tags, round 2 evidence); considered a freed-tag fixture (not constructible) | `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/src/lib.rs` (tests) | `heal_cut_that_splits_its_object_names_every_piece` | [#681] |
| [#688] | ADR-0025 revised (still `proposed`): an import boolean tolerance on every run (`IMPORT_BOOLEAN`, 1e-3 mm, adjustable per request) is the general heal; `heal.json` is the per-file override (CR [#686]) | the user's no-go on [#685] and accept on [#687]; the ADR is revised before the code that rests on it; considered opt-in tolerance only (the CR's smaller alternative: not healing by default) | `agent_docs/adr/0025-heal-map.md` | none (doc) | |
| [#689] | `rumi-core::tolerance::IMPORT_BOOLEAN` (1e-3 mm); `MeshSpec.boolean_tolerance`; `params.json` carries `boolean_tolerance_mm` (protocol v7); `mesh.py` sets `Geometry.ToleranceBoolean` before the heal and `fragment`, and removes free curves, on every run (CR [#686]) | one item because a `params.json` key `mesh.py` ignores is no behaviour; the default on every run because the user asked for healing by default; existing `MeshSpec` literals gain the field (construction only). Stop: an existing mesh test goes red under the default | `crates/rumi-core/src/tolerance.rs`, `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/src/mesh.py`, `agent_docs/oracles/gmsh.md`, `crates/rumi-mesh-gmsh/README.md`, `crates/rumi-thermal/src/lib.rs`, `crates/rumi-thermal/README.md`, `crates/rumi-mcp/src/tools.rs`, `MeshSpec` literals in `crates/rumi-mcp/tests/tools.rs`, `crates/rumi-ccx/tests/meshed_deck.rs`, `crates/rumi-ccx/tests/cross_check.rs`, `crates/rumi-mesh-gmsh/tests/quadratic.rs` | `mesh_step_spec_passes_the_boolean_tolerance`, `lens1_and_lens3_bond_without_a_cut` | [#688] |
| [#690] | The mesh request gains an optional `boolean_tolerance_mm` (default `IMPORT_BOOLEAN`; `<= 0` is `invalid_request` before any run); guide and spec E8-01 say so (CR [#686]) | a DTO check as `size_mm` has; considered a `heal.json` key (per file, not per request, which the user asked for) | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/tests/tools.rs`, `docs/agent-guide.md`, `agent_docs/specs/E8-01-mcp-tools.md` | `mesh_boolean_tolerance_reaches_the_run`, `nonpositive_boolean_tolerance_is_invalid_request` | [#689] |
| [#691] | Record why the Cooke keeps Lens 2 dropped at the import tolerance: the `fragment` object order (CR [#695]'s probed orders), why smallest-first is not taken here, and that the "At a 1 µm" result came with the barrel cut by every lens and the barrel as the `fragment` object (CR [#699]); Lens 2 follow-on [#696] (re-scoped by CR [#695], per [#693]) | [#693]'s branch for no small fix ([#694] found none); a dated section in `12-cad-healing.md` because the finding is a probe result; considered the smallest-first order (renumbers the surfaces 3 `faces_map_*` tests pin, ADR-0011) | `agent_docs/knowledge/12-cad-healing.md` | none (doc) | [#688], [#689] |
| [#701] | `IMPORT_BOOLEAN`'s justification states the reason that holds: the user's default ([#685]) and the smallest decade tried at which the exported Cooke meshes, not "covers" the 1.2-1.6 µm defects; the "half-gap" clause goes (CR [#697], review M1 round 5) | comment only, value unchanged; `check-tests-touched.sh` exempts comment-only hunks | `crates/rumi-core/src/tolerance.rs` | none (comment) | |
| [#702] | ADR-0025: no phos-core or phos code builds a `MeshSpec`, so no follow-up; the Context addendum names each number's setup; a Consequence keeps Lens 2 dropped for the Cooke (CR [#698], review M1 round 5 backlog 6) | one item because both edit the same ADR; the ADR is still `proposed`, so its text follows the code | `agent_docs/adr/0025-heal-map.md` | none (doc) | |
| [#703] | `12-cad-healing.md`: "The Image Plane kept meshes" qualified (Gmsh only), the 1 µm result's setup stated (barrel cut by every lens, barrel the `fragment` object), the prototype's step 2 now expressible as a `heal.json`; the root-cause README drops "no boolean tolerance" (CR [#699], CR [#700]) | one item because both CRs edit the same two docs; the reviewer's reading of `exp_full.py` and `run.sh` is the source | `agent_docs/knowledge/12-cad-healing.md`, `agent_docs/plans/659-cad-healing/lens2-root-cause/README.md` | none (doc) | |
| [#704] | The heal-map figure's first step says protocol v7 (tolerance and free-curve removal on every run), re-rendered for the re-demo (CR [#700]) | re-render from the script because the PNG is generated; step 5 left for the carried CR [#686]'s answer | `agent_docs/plans/659-cad-healing/figures/fig_heal_map.py`, `agent_docs/plans/659-cad-healing/m1-heal-map.png` | none (figure) | |
| [#705] | `boolean_tolerance_mm`'s `is_finite()` kept as hardening with a comment that the JSON parse rejects `1e999`; the test's doc says so (review M1 round 5 backlog 7) | small and named; keep the check because a Rust caller can build the request; considered dropping it (no JSON input reaches it) | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/tests/tools.rs` (doc comment) | none (comments) | |
| [#706] | The crate README says the tolerance is set after merging the STEP, before the heal (review M1 round 5 backlog 8) | small and named | `crates/rumi-mesh-gmsh/README.md` | none (doc) | |
| [#708] | `mesh.py` merges coincident nodes (`removeDuplicateNodes`) on every run, not only with a `heal.json`, so a tolerance-bonded STEP with no sidecar passes `Check::ALL`; `gmsh.md` step 3, the crate README, ADR-0025 and the heal-map figure's step 5 say so (CR [#686] still open after its fix, review M1 round 5 finding 1, dispute [#707]) | the user's accept on [#707]; on every run because the tolerance's `fragment` alone leaves seam duplicates (247 of 8495 nodes with the cut off, round 5 evidence) and `COINCIDENT`'s 1e-6 mm scale is far below element sizes; considered keeping the `heal.json` guard (the rejected option: a dirty export with no sidecar fails `conformity`). Stop: an existing mesh test goes red | `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/tests/cooke.rs`, `agent_docs/oracles/gmsh.md`, `crates/rumi-mesh-gmsh/README.md`, `agent_docs/adr/0025-heal-map.md`, `agent_docs/plans/659-cad-healing/figures/fig_heal_map.py`, `agent_docs/plans/659-cad-healing/m1-heal-map.png` | `cooke_without_heal_json_passes_every_check` | [#702], [#704], [#706] |
| [#717] | `check-tests-touched.sh` also exempts a `.py` hunk whose every changed line is blank, a `#` comment, or inside the module docstring (range read from the blobs, as `testmod_line`); a mixed hunk still fails (CR [#715]) | line-based like the `//` exemption ([#285]) because the docstring is a fixed range read from the blob; considered exempting only `#` lines (the CR's smaller alternative), which forces [#712] to rewrite the docstring as comments, itself a code hunk | `scripts/check-tests-touched.sh`, `scripts/tests/check-tests-touched-exempt.test.sh` | docstring-only `.py` hunk passes, `#`-only passes, mixed fails | |
| [#712] | `mesh.py`'s module docstring says the node merge runs on every run, with or without `heal.json` (CR [#709], review M1 round 6) | comment only; `check-tests-touched.sh` exempts the hunk once [#717] lands | `crates/rumi-mesh-gmsh/src/mesh.py` (docstring) | none (comment) | [#717] |
| [#713] | The heal-map figure says Lens 2 is kept dropped in this plan, meshing at 1 µm only with the Image Plane kept, and shows 244 / 196 shared triangles (protocol v7); `12-cad-healing.md:249` marks 328 / 353 as protocol v6 (CR [#710], review M1 round 6) | re-render from the script because the PNG is generated; the reviewer's HEAD run is the source of the counts | `agent_docs/plans/659-cad-healing/figures/fig_heal_map.py`, `agent_docs/plans/659-cad-healing/m1-heal-map.png`, `agent_docs/knowledge/12-cad-healing.md` | none (figure, doc) | |
| [#714] | `12-cad-healing.md`, "Why Lens 2 stays dropped": a dated line that at protocol v7 the Image-Plane-kept Cooke passes `Check::ALL` with Lens 2 bonded, and that Lens 2 stays dropped for the Image Plane Non-goal and the near-flat tets (review M1 round 6 backlog 3) | small and named, in a file the milestone changed; a dated line because the finding is a probe result; [#693]'s decision unchanged, considered reopening it (the user's) | `agent_docs/knowledge/12-cad-healing.md` | none (doc) | [#713] |
| [#720] | `12-cad-healing.md:231`, `:234`, `:239` name the STEP entities `CYLINDRICAL_SURFACE #37`, `#122`, `CYLINDRICAL_SURFACE #40` as text in the code span; the three issue-link definitions go (CR [#718], review M1 round 7) | code span because a STEP entity id is file text, not an issue, and the span keeps the link rule from matching it again; considered plain `#37` outside a span (GitHub autolinks it) | `agent_docs/knowledge/12-cad-healing.md` | none (doc) | |
| [#721] | The heal-map figure's Lens 2 callout says that at 1 µm, under `mesh.py`'s tag-order `fragment`, Lens 2 meshes only with the Image Plane kept; re-rendered (review M1 round 7 backlog 3) | qualify by fragment order because `12-cad-healing.md:310-315`'s result depends on it; re-render from the script because the PNG is generated; considered dropping the 1 µm clause (loses why Lens 2 stays dropped) | `agent_docs/plans/659-cad-healing/figures/fig_heal_map.py`, `agent_docs/plans/659-cad-healing/m1-heal-map.png` | none (figure) | |

### M2: rumi-mcp error kinds from types ✅ done 2026-10-15 GitHub: `P659 M2: MCP error kinds`

Demo: `rumi thermal_steady` with `h_w_per_m2_k: -1` prints `error: invalid_request: ...` and creates no run;
`rumi inspect` with a thermal run id prints `error: run_not_found: mesh_run_id: run <id> is a rumi-thermal run, not a gmsh run`. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#664] | Spec E8-01 Error kinds settles the open rows, and O3's acceptance tests, skipped: `invalid_request` gains `h_w_per_m2_k < 0`; `run_not_found` gains "a run of another tool" for `mesh_run_id` and `thermal_run_id`; `solve_failed` gains `conduction solve` ([#611]); an `unknown_tool` row for `submit` ([#620]), as the guide has | forced (`workflow.md`, TDD: the first item writes them skipped; the spec is O3's oracle, so it is amended before the tests cite it). `invalid_request` for `h < 0` because `size_mm <= 0` is already rejected that way in the DTO, before a run exists; considered mapping core `"convection"` to `invalid_request` (the run directory is created first). `run_not_found` for a wrong-tool run because the field names a mesh run and none exists under that id; considered `invalid_request` (the id is well formed, so the request is not) | `agent_docs/specs/E8-01-mcp-tools.md`, `crates/rumi-mcp/tests/tools.rs` | `negative_h_is_invalid_request`, `inspect_of_a_thermal_run_is_run_not_found` (`#[ignore = "#601: the kind is not checked yet"]` and `#[ignore = "#647: ..."]`, one issue each: the bare-ignore check needs `#<issue>:` first) |  |
| [#602] reuse | Kinds from types: the `mesh` tool maps `rumi_mesh_gmsh::Error` by variant (as `inspect` does, one shared function); `core_error` matches `Error::Failed`'s `what` and anchors any `detail` match on its Display prefix, so a face name or Gmsh stderr holding `invalid mesh`, `run directory`, `is not usable` or `no face tag` keeps its kind | [#602]'s fix, reusing the typed match `inspect` already has (`tools.rs:327`); considered carrying the typed error through `rumi-thermal` as a `rumi_core::Error` variant (a Core type change), which the prefix anchor makes unnecessary | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/tests/tools.rs` | `kind_ignores_text_in_face_names_and_stderr` (a mount face named `x no face tag`; a `GmshFailed` whose stderr says `invalid mesh`) | [#664] |
| [#601] reuse | A negative `h` is `invalid_request`: the convection DTO rejects `h_w_per_m2_k < 0` before any run; the guide's `invalid_request` row gains it | as item 1's Approach (the DTO check, like `size_mm`); `rumi thermal_steady neg_h.json` prints `error: invalid_request: convection h_w_per_m2_k must be >= 0, got -1` | `crates/rumi-mcp/src/tools.rs`, `docs/agent-guide.md` | `negative_h_is_invalid_request` unskipped | [#602] |
| [#647] reuse | A run of the wrong tool is `run_not_found`: `existing_run` takes the tool its field wants and reads the manifest's `tool`; the guide's `run_not_found` row gains it; unskip O3 | as item 1's Approach; one check in `existing_run` because both run-id fields go through it; considered a check in `inspect` alone (`thermal_run_id` has the same hole); it reads the manifest with `rumi_jobs::Run::open` (`Manifest.tool` is public, no `rumi-jobs` change), and a manifest that does not parse stays `io` | `crates/rumi-mcp/src/tools.rs`, `docs/agent-guide.md` | `inspect_of_a_thermal_run_is_run_not_found` unskipped, plus `structural_on_a_mesh_run_is_run_not_found` | [#601] |
| [#727] | The guide's `run_not_found` Fix cell also says what to do for a run of another tool: pass the id the `mesh` (`mesh_run_id`) or `thermal_steady` (`thermal_run_id`) call returned (CR [#725], review M2 round 1) | the Fix cell only, because the When cell already names the cause; considered a separate row (one kind, one row) | `docs/agent-guide.md` | none (doc) | |
| [#726] | `gmsh_kind` maps a flattened `Mesh` error (`gmsh output`) to `io`, as `gmsh_error_kind` maps `Mesh(_)`, so `thermal_steady` and `mesh` agree (review M2 round 1 backlog 2) | small and named, in a file the milestone changed; a prefix match because the `Mesh` prefix is unique; `Names` left out, its prefix is shared with `FaceMap` and `RegionName` (a `rumi-mesh-gmsh` Display change) | `crates/rumi-mcp/src/tools.rs` | `flattened_gmsh_output_error_is_io` | |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The healed Cooke mesh fails `read_msh` or a `rumi-validate` check (the probe ran only `generate(3)`) | O1 fails | M1's heal item stops; the orchestrator escalates with the failing check (kill row M / R3 asks the user: trim, tied contact or cut) |
| The cut changes an optical face's area beyond the bound, or a lens loses its shared face (the M row's kill criterion) | O1 or O2 fails | the planner's probe shows neither (areas within 1e-3 mm², 24 shared surfaces each); if it fires, the orchestrator asks the kill row's question |
| The Cooke optical faces are not near-spherical, so O2's bound from rim and apex is wrong | O2 cannot be asserted | M1's first item checks a mid-aperture point against the sphere before writing the bound; stop and CR |
| The 279 free curves left in the model break `fragment` or `generate(3)` (unprobed: every probe removed them) | O1 fails | the heal removes them as the probes did, only when `heal.json` is present |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-13 headless: scope inside row M taken as written: M1 heals Lens 1 and Lens 3 by the barrel cut, M2 takes [#601], [#602], [#647] with [#611], [#620]; [#646], [#511], [#302] left related, their conditions not met (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-13 headless: O2's oracle is the Cooke STEP's own face areas read before any heal (the exit criterion's "unchanged"), not a new oracle kind; `opt:0`, `opt:1`, `opt:4`, `opt:5` for the Cooke faces, ADR-0023's numbering of the same surfaces (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-13 critic (fable): applied: [#603] absorbed ahead of the `mesh.py` edit (a hashed input; finding 1); heal order drop-then-cut with a dropped cut tool refused, so the orphan item is cut (finding 2); M1 demo reads `names.json` (finding 3); cut results renamed to their object (finding 4); free curves removed only with `heal.json`, risk row rewritten (finding 5); the sidecar's docs added to the heal item's Files (finding 6); probe points recorded with their command (finding 7); Approach clauses for `faces.json` keys, the `rumi-thermal` typed error and an unparsable manifest (finding 10). Rejected: O2 asserting the CAD area through `names.json` against a new tolerance constant (finding 9): the planner's probe shows the cut moves no optical face's CAD area by more than 1e-3 mm², and the facet bound is a `rumi-core::tolerance` constant as the exit criterion asks; it would grow the protocol and Core for no measured risk.
- 2026-10-13 headless: [#603]'s fix changes `bar_session` (plan [#572]'s O1), which needs the user's `tests-changed-approved` label (ADR-0011; roadmap Decision rights: changing an acceptance test is the user's): asked on the escalation.
- 2026-10-13 [#660] (user): fix
- 2026-10-13 headless: plan approved as critiqued; no contested Approach cell (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-13 [#666] (user): retry
- 2026-10-13 headless: stale-doc CR [#667] accepted as [#668] in M1 (row: milestone acceptance within the plan).
- 2026-10-14 [#670] (user): accept
- 2026-10-14 headless: CR [#669] accepted as [#671], ordered after [#663] rather than before it: the seam-node merge can only be checked on the healed mesh, so [#663] lands the heal with O1, O2 still skipped (reasons naming [#671]) and its stop narrowed to `read_msh`, regions and shared surfaces; [#671] merges the nodes and unskips O1, O2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-14 headless: review M1 round 1 (2 blocking): CRs [#672], [#673] accepted as [#679], [#680], each keeping every invariant (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-14 headless: backlog [#674], [#675], [#676], [#677], [#678] into M1 (row: milestone acceptance within the plan).
- 2026-10-14 headless: [#678] (review M1 round 1 finding 7, a nit refactor) closed not done: `check-tests-touched.sh` refuses a source change with no test and the refactor has no behaviour to test; the row is removed (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-14 headless: review M1 round 2 (0 blocking, carried CRs [#667], [#669], [#672], [#673] fixed): backlog findings 1-3 into M1 as [#681] (row: milestone acceptance within the plan).
- 2026-10-14 headless: review M1 round 3 (1 blocking): CR [#682] accepted and, with backlog finding 2, into M1 as [#683] (row: Split, CR triage, commit order, wave dispatch; milestone acceptance within the plan).
- 2026-10-14 headless: review M1 round 4: 0 blocking, 1 backlog ([#684], not pulled in: its fix edits an existing test, ADR-0011), nothing pulled in; carried CRs [#667], [#669], [#672], [#673], [#682] resolved; M1 ticked. The full `scripts/check.sh` is green on 686c3b3 (through `scripts/push.sh`), and there are no CI checks (row: milestone acceptance within the plan). O1 and O2 have machine oracles, but M1 exercised ADR-0025 `proposed`, so M1 waits on a demo escalation with the ADR's verdict, not accepted headless.
- 2026-10-14 [#685] (user): no-go import tolerance: boolean tolerance, default 1 micron, adjustable per request; healing must handle defects expected in most imports
- 2026-10-14 [#687] (user): accept
- 2026-10-14 headless: CR [#686] accepted on [#687]: M1 unticked, items [#688], [#689], [#690], [#691] added to M1; O1 and O2 extended to Lens 2, the Non-goal and Decisions revised; M1 is re-reviewed and re-demoed after them (row: Split, CR triage, commit order, wave dispatch; the CR's decision is the user's, [#687]).
- 2026-10-14 [#693] (user): accept
- 2026-10-14 headless: CR [#692] accepted on [#693] as spike [#694] in M1, ahead of [#691] (`After`); no small fix keeps Lens 2 dropped and re-scopes [#691] to record the finding, as [#693] chose (row: Split, CR triage, commit order, wave dispatch; the CR's decision is the user's, [#693]).
- 2026-10-14 headless: spike [#694] found no small fix (CR [#695]: only smallest-volume-first `fragment` order meshes Lens 2, and it renumbers the surfaces 3 existing tests pin); CR [#695] rejected per [#693]'s branch for no small fix, [#694] closed not done and its row removed, [#691] re-scoped to record the finding, O1 and O2 back over Lens 1 and Lens 3, Lens 2 to follow-on [#696] (row: Split, CR triage, commit order, wave dispatch; the branch is the user's, [#693]).
- 2026-10-14 headless: review M1 round 5 (5 blocking): CRs [#697], [#698], [#699], [#700] accepted as [#701], [#702], [#703], [#704], each keeping every invariant; backlog 6-8 into M1 as [#702], [#705], [#706]; finding 1 is the carried CR [#686] still open (healing with no sidecar leaves coincident nodes), escalated as a dispute (row: Split, CR triage, commit order, wave dispatch; milestone acceptance within the plan).
- 2026-10-14 [#707] (user): accept
- 2026-10-14 headless: dispute [#707] applied: CR [#686] still open after its fix becomes [#708] in M1, after [#702], [#704], [#706] (same ADR, figure and README) (row: Split, CR triage, commit order, wave dispatch; the dispute's decision is the user's, [#707]).
- 2026-10-14 headless: review M1 round 6 (2 blocking): CRs [#709], [#710] accepted as [#712], [#713], each keeping every invariant; backlog 3 into M1 as [#714]; backlog 4 left as [#711] (its fix is not chosen) (row: Split, CR triage, commit order, wave dispatch; milestone acceptance within the plan).
- 2026-10-15 [#716] (user): accept
- 2026-10-15 headless: CR [#715] accepted on [#716] as Core item [#717] in M1, ahead of [#712] (`After`) (row: Split, CR triage, commit order, wave dispatch; the CR's decision is the user's, [#716]).
- 2026-10-15 headless: review M1 round 7 (1 blocking): CR [#718] accepted as [#720], keeping every invariant (a knowledge doc, not Core); backlog 3 into M1 as [#721]; backlog 2 left as [#719] (`scripts/` is Core) (row: Split, CR triage, commit order, wave dispatch; milestone acceptance within the plan).
- 2026-10-15 headless: backlog [#721] into M1 (row: milestone acceptance within the plan).
- 2026-10-15 headless: review M1 round 8: 0 blocking, 0 backlog, nothing pulled in; carried CRs [#667]-[#718] resolved, [#695] (rejected) holds; [#719] (round 7 backlog, Core) left for the user; M1 ticked. The full `scripts/check.sh` is green on 0eca6f3 (through `scripts/push.sh`), and there are no CI checks (row: milestone acceptance within the plan). M1 exercised ADR-0025 `proposed`, so it waits on a demo escalation with the ADR's verdict, not accepted headless.
- 2026-10-15 [#722] (user): go
- 2026-10-15 headless: M1 accepted on [#722], and ADR-0025 accepted as built (Decision as built, plus a Verdict section); M2 starts (row: milestone acceptance within the plan; the go is the user's, [#722]).
- 2026-10-15 headless: [#664] skips each O3 test on its own issue (`#601:`, `#647:`), not the combined `#601 or #647:` reason the row named, because the bare-ignore check needs `#<issue>:` first (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-15 [#724] (user): accept
- 2026-10-15 headless: CR [#723] accepted on [#724] with no new item (the change is [#601]'s own `#[ignore]` line, which the user allowed); [#601] unblocked and re-dispatched (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-15 headless: review M2 round 1 (1 blocking): CR [#725] accepted as [#727], keeping every invariant (a doc, not Core) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-15 headless: backlog [#726] into M2 (row: milestone acceptance within the plan).
- 2026-10-15 headless: review M2 round 2: 0 blocking, 1 backlog ([#728], not pulled in: its fix changes `rumi-mesh-gmsh`'s public `Names` Display, which [#726]'s Approach left out), nothing pulled in; carried CRs [#723], [#725] resolved; M2 ticked. The full `scripts/check.sh` is green on b284abf (through `scripts/push.sh`), and there are no CI checks (row: milestone acceptance within the plan).
- 2026-10-15 headless: M2 accepted: O3's oracle is spec E8-01, a machine oracle, and M2 exercised no `proposed` ADR (row: milestone acceptance within the plan).
- 2026-10-15 headless: `CLAUDE.md` commands re-verified on MacMini2: `core.hooksPath` is `.githooks`; `cargo-deny` 0.20.2 and `uv` 0.12.23 present; the Gmsh venv imports `gmsh` 4.15.2; `tools/oracle-calculix/.conda/bin/ccx` present; `rumi tools` lists `mesh` (with `boolean_tolerance_mm`), `inspect`, `thermal_steady` and the rest with their schemas; the `rumi-mcp-mesh`, `rumi-mcp-thermal` and `rumi-mcp-structural` binaries and `docs/agent-guide.md` exist; `scripts/check.sh --fast` exists; the full `scripts/check.sh` runs through `scripts/push.sh` on this commit.
- 2026-10-15 headless: plan done: M1 accepted on [#722], M2 accepted headless (machine oracle); every work item `done`; Status done, roadmap row M done.
- 2026-10-15 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts)

[#302]: https://github.com/ELEOptics/rumi/issues/302
[#511]: https://github.com/ELEOptics/rumi/issues/511
[#572]: https://github.com/ELEOptics/rumi/issues/572
[#601]: https://github.com/ELEOptics/rumi/issues/601
[#602]: https://github.com/ELEOptics/rumi/issues/602
[#603]: https://github.com/ELEOptics/rumi/issues/603
[#604]: https://github.com/ELEOptics/rumi/issues/604
[#611]: https://github.com/ELEOptics/rumi/issues/611
[#620]: https://github.com/ELEOptics/rumi/issues/620
[#623]: https://github.com/ELEOptics/rumi/issues/623
[#630]: https://github.com/ELEOptics/rumi/issues/630
[#645]: https://github.com/ELEOptics/rumi/issues/645
[#646]: https://github.com/ELEOptics/rumi/issues/646
[#647]: https://github.com/ELEOptics/rumi/issues/647
[#648]: https://github.com/ELEOptics/rumi/issues/648
[#659]: https://github.com/ELEOptics/rumi/issues/659
[#660]: https://github.com/ELEOptics/rumi/issues/660
[#661]: https://github.com/ELEOptics/rumi/issues/661
[#662]: https://github.com/ELEOptics/rumi/issues/662
[#663]: https://github.com/ELEOptics/rumi/issues/663
[#664]: https://github.com/ELEOptics/rumi/issues/664
[#666]: https://github.com/ELEOptics/rumi/issues/666
[#667]: https://github.com/ELEOptics/rumi/issues/667
[#668]: https://github.com/ELEOptics/rumi/issues/668
[#669]: https://github.com/ELEOptics/rumi/issues/669
[#670]: https://github.com/ELEOptics/rumi/issues/670
[#671]: https://github.com/ELEOptics/rumi/issues/671
[#672]: https://github.com/ELEOptics/rumi/issues/672
[#673]: https://github.com/ELEOptics/rumi/issues/673
[#674]: https://github.com/ELEOptics/rumi/issues/674
[#675]: https://github.com/ELEOptics/rumi/issues/675
[#676]: https://github.com/ELEOptics/rumi/issues/676
[#677]: https://github.com/ELEOptics/rumi/issues/677
[#678]: https://github.com/ELEOptics/rumi/issues/678
[#679]: https://github.com/ELEOptics/rumi/issues/679
[#680]: https://github.com/ELEOptics/rumi/issues/680
[#681]: https://github.com/ELEOptics/rumi/issues/681
[#682]: https://github.com/ELEOptics/rumi/issues/682
[#683]: https://github.com/ELEOptics/rumi/issues/683
[#684]: https://github.com/ELEOptics/rumi/issues/684
[#685]: https://github.com/ELEOptics/rumi/issues/685
[#686]: https://github.com/ELEOptics/rumi/issues/686
[#687]: https://github.com/ELEOptics/rumi/issues/687
[#688]: https://github.com/ELEOptics/rumi/issues/688
[#689]: https://github.com/ELEOptics/rumi/issues/689
[#690]: https://github.com/ELEOptics/rumi/issues/690
[#691]: https://github.com/ELEOptics/rumi/issues/691
[#692]: https://github.com/ELEOptics/rumi/issues/692
[#693]: https://github.com/ELEOptics/rumi/issues/693
[#694]: https://github.com/ELEOptics/rumi/issues/694
[#695]: https://github.com/ELEOptics/rumi/issues/695
[#696]: https://github.com/ELEOptics/rumi/issues/696
[#697]: https://github.com/ELEOptics/rumi/issues/697
[#698]: https://github.com/ELEOptics/rumi/issues/698
[#699]: https://github.com/ELEOptics/rumi/issues/699
[#700]: https://github.com/ELEOptics/rumi/issues/700
[#701]: https://github.com/ELEOptics/rumi/issues/701
[#702]: https://github.com/ELEOptics/rumi/issues/702
[#703]: https://github.com/ELEOptics/rumi/issues/703
[#704]: https://github.com/ELEOptics/rumi/issues/704
[#705]: https://github.com/ELEOptics/rumi/issues/705
[#706]: https://github.com/ELEOptics/rumi/issues/706
[#707]: https://github.com/ELEOptics/rumi/issues/707
[#708]: https://github.com/ELEOptics/rumi/issues/708
[#709]: https://github.com/ELEOptics/rumi/issues/709
[#710]: https://github.com/ELEOptics/rumi/issues/710
[#711]: https://github.com/ELEOptics/rumi/issues/711
[#712]: https://github.com/ELEOptics/rumi/issues/712
[#713]: https://github.com/ELEOptics/rumi/issues/713
[#714]: https://github.com/ELEOptics/rumi/issues/714
[#716]: https://github.com/ELEOptics/rumi/issues/716
[#285]: https://github.com/ELEOptics/rumi/issues/285
[#715]: https://github.com/ELEOptics/rumi/issues/715
[#717]: https://github.com/ELEOptics/rumi/issues/717
[#718]: https://github.com/ELEOptics/rumi/issues/718
[#719]: https://github.com/ELEOptics/rumi/issues/719
[#720]: https://github.com/ELEOptics/rumi/issues/720
[#721]: https://github.com/ELEOptics/rumi/issues/721
[#722]: https://github.com/ELEOptics/rumi/issues/722
[#723]: https://github.com/ELEOptics/rumi/issues/723
[#724]: https://github.com/ELEOptics/rumi/issues/724
[#725]: https://github.com/ELEOptics/rumi/issues/725
[#726]: https://github.com/ELEOptics/rumi/issues/726
[#727]: https://github.com/ELEOptics/rumi/issues/727
[#728]: https://github.com/ELEOptics/rumi/issues/728
