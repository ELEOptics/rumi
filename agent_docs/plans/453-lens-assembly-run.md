# Plan [#453]: Lens assembly run

Status: draft
Branch: `plan/453-lens-assembly-run` PR: #<pr> Depends on: plan [#422] Roadmap: `agent_docs/roadmap.md`, row J

## Problem

R3 asks for temperature and displacement fields on the lens assembly's optical faces, in a form phos-core reads.
Since row I, `fixtures/step/triplet.step` meshes as one bonded, valid mesh with its six optical faces named
`opt:1`–`opt:6` (ADR-0022), but no thermal or structural run has been made on it, so no `export.json` with
fields on an `opt:` face exists for phos-core to read. And `FieldExport` deserialises any `version` ([#130]), so a
Rust reader that parses into rumi's own type does not get ADR-0018's "a reader rejects a version it does not know".

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A thermal run and a structural run chain on the triplet, and their fields are right on every node, the `opt:` faces included | given `triplet.step` at 2 mm, both barrel end planes (z = −1.914 and 19.5 mm) at 313.15 K, one conductivity and one α (2.3e-5 /K) for all four regions with E differing by region, a roller (z) on z = −1.914, point mounts at the barrel vertices (14.5, 0, −1.914) (x, y) and (11.715, 0, −1.914) (y), t_ref 293.15 K; when `run_steady_from_step` then `run_static_with` run; then every node in `nodal.json`, and every node of `opt:1`–`opt:6` in each `export.json`, has T_K = 313.15 and u_mm = αΔT·(x − 14.5, y, z + 1.914) within test tolerances | `closed-form` uniform temperature (constant Dirichlet data, no source) and stress-free free expansion about the mounts (one α in every region gives zero elastic strain whatever E; Tet4 holds the linear field exactly, as plan [#4]'s O2) | `crates/rumi-structural/tests/triplet_run.rs::triplet_uniform_heating_expands_freely` |
| O2 | The lens assembly run: real materials and a gradient give fields on every `opt:` face in ADR-0018's form | given `triplet.step` at 1 mm, O1's mounts, the barrel 6061-T6 (`rumi_materials::lookup` at 293.15 K), the lenses N-BK7 by value (Schott datasheet), the barrel bottom at 293.15 K and its top at 313.15 K; when the two runs chain; then each `export.json` parses into `FieldExport` with version 1, frame `step` and the upstream chain ADR-0018 gives; each object's key set is within `export.schema.json`'s `properties` (top level and `definitions.FaceField`); `opt:1`–`opt:6` each have nodes and `T_K` (thermal) or `u_mm` (structural) of the node count; and `reactions.json` has exactly two entries whose sum is zero within a test tolerance relative to the larger. The test prints both `export.json` paths | `spec` ADR-0018 and `crates/rumi-mesh/schema/export.schema.json`; `property` steady-state energy balance (no source: heat in equals heat out) | `crates/rumi-structural/tests/triplet_run.rs::triplet_run_exports_fields_on_optical_faces` |
| O3 | A Rust reader that parses `export.json` into `FieldExport` rejects a version it does not know | given an `export.json` text with `"version": 2`; when `serde_json::from_str::<FieldExport>` reads it; then it is an error naming the version found and the one known (1); with `"version": 1` it parses | `spec` ADR-0018, Decision (`version`: "a reader rejects a version it does not know") | `crates/rumi-mesh/src/export.rs::tests::version_2_is_rejected` |
| O4 | phos-core reads the run's fields | given O2's two `export.json` files; when phos-core reads them (its reader, or the user's script, by face name with `serde_json`, ADR-0018); then it gets `opt:1`–`opt:6` with `T_K` and `u_mm` | `user` phos-core reads the exported fields (R3's oracle, roadmap) | M2 demo |

## Non-goals

- E0-05 (fixture policy ADR): no fixture in this plan is fetched or near the 5 MB line (`triplet.step` is 58 KB); its first consumer is E1-08's corpus ("Volume mesher"). Next plan that adds a fetched fixture.
- A phos-core reader: phos-core's code (ADR-0014). O4 is the user's demo of it; phos-core has no reader and no roadmap row for one (its `origin/main`, 2026-10-11).
- [#94] (`VolumeMesh` regions as indices): phos-core reads `export.json`, not `VolumeMesh` (ADR-0018). Re-weigh when a consumer reads `VolumeMesh` ("Agents", E8-02).
- [#302] (quadratic coincident-node check): the triplet's two meshing-and-validate tests run in 2.26 s together ([#437]); the triplet run's cost is the structural solve (below). The next plan listing `crates/rumi-validate`.
- [#437], [#440] (`triplet.rs` nits): this plan does not edit `triplet.rs` (unless the escalation on the `opt:` numbering picks the rename). The next plan that does.
- Element or nodal stress on `opt:` faces in the export: ADR-0018 revisits it when phos-core needs it.
- The Cooke STEP's face map, `Image Plane` and the `Curve N` free curves: "CAD healing" (ADR-0022).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#130] | absorb | M2, reused as the work item: `FieldExport` rejects a version other than 1 on deserialise (O3) |
| [#154] | absorb | M2, in [#130]'s item: the same file's test module (`panic_message` lifted) |
| [#132] | supersede | ADR-0022 moved v1's run from the Onshape STEP to the scripted triplet; plan [#422] wrote its face map and `fixtures/README.md` rows, this plan runs it. The Cooke STEP's own face map, `Image Plane` and `Curve N` are "CAD healing"'s |
| [#94] | related | Non-goals |
| [#302] | related | Non-goals |
| [#437], [#440] | related | Non-goals |
| [#223], [#225], [#226], [#242] | related | `mount.rs` and `rumi-structural` nits; this plan calls mounts, does not edit them. Bending accuracy |

## Constraints and assumptions

- `triplet.step` meshes through `mesh_step` and validates (plan [#422], O1). Measured by the plan critic
  (2026-10-11, Gmsh 4.15.2): exactly one boundary face lies in each barrel end plane (z = −1.914, r 11.715–14.5;
  z = 19.5, r 10.31–14.5), tagged `gmsh:1` and `gmsh:3`; (14.5, 0, −1.914) and (11.715, 0, −1.914) are geometry
  vertices and each is exactly one mesh node at 1 mm.
- Measured run cost (debug `cargo test`, no `[profile]` in `Cargo.toml`): at 1 mm, mesh + thermal 4.0 s and
  structural 51.5 s (12,212 nodes, 49,961 tets); at 2 mm, 0.6 s and 3.0 s. So O1, whose oracle is
  mesh-independent, runs at 2 mm; O2 runs at 1 mm, the size plan [#422] validated, and adds about a minute to
  the full gate.
- Measured by the critic in a scratch crate: O1's max |u − closed form| over the `opt:` nodes 2.2e-13 mm, max
  |T − 313.15| 1.4e-12 K, so `DISPLACEMENT_MM` (1e-8) carries; O2's reactions `gmsh:1` −33.335 W and `gmsh:3`
  +33.335 W, sum 4.5e-13 W.
- The end tags are unnamed (`gmsh:<id>`), so O2's balance names no tag: naming them would edit
  `triplet.faces.json`, a fixture `check-immutable.sh` guards.
- Test tolerances live in each crate's `tests/tolerances.rs` with a justification (`agent_docs/testing/README.md`,
  Tolerances in tests), as three crates already do. `rumi-thermal`'s `TEMPERATURE_K` and `HEAT_FLOW_REL` are
  not reachable from `rumi-structural`'s tests, so its `tests/tolerances.rs` gains its own, citing them.
- phos-core reads `export.json` by face name with `serde_json` and the schema alone (ADR-0018, Consequences); it
  depends on rumi, never the reverse (ADR-0014). O4 needs phos-core work this repo cannot do: the user's demo.
- N-BK7 is passed by value (ADR-0020: phos-core owns glass records); its values cite Schott's N-BK7 datasheet.
  `lookup("6061-T6", …)` holds from 273.15 to 333.15 K.

## Decisions

- Relies on: ADR-0018 (export format), ADR-0019 (mounts), ADR-0020 (materials by value), ADR-0022 (the triplet is v1's fixture), ADR-0011 (no existing assertion changes).
- No new ADR.
- Core changes, approved with the plan: `FieldExport`'s `Deserialize` in `crates/rumi-mesh/src/export.rs` rejects
  `version` ≠ 1 (a public API phos-core may consume). The field stays `u32`; `schemars` 0.8 reads no
  `deserialize_with`, so `schema/export.schema.json` stays byte-equal (the critic checked `schemars_derive` 0.8.22).
- Not core, but `merge.sh` security triggers: `crates/rumi-structural/Cargo.toml` gains the in-workspace
  dev-dependency `rumi-materials` (path; no third-party crate) and `Cargo.lock` changes with it, so the user
  merges the PR; that item's `check.sh --fast` runs the full gate (CLAUDE.md, Commands).
- Open, escalated: `opt:1`–`opt:6` against phos-core's 0-based interfaces (Change log).

## Milestones

### M1: Triplet run, closed form GitHub: `P453 M1: Triplet run, closed form`

Demo: `cargo test -p rumi-structural --test triplet_run -- --nocapture triplet_uniform_heating` prints the
thermal and structural run directories and the largest T and u errors over all nodes and over the `opt:` nodes. Proves: O1

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| # | O1 acceptance test, skipped: thermal then structural run on `triplet.step` at 2 mm with uniform 313.15 K, one α, two E, the roller and two point mounts; asserts T_K and u_mm on every `nodal.json` node and every `opt:` node of the two `export.json`; `tests/tolerances.rs` gains `TEMPERATURE_K` (citing `rumi-thermal`'s) and `DISPLACEMENT_MM`'s comment names the triplet (u_max about 1e-2 mm) | forced (`workflow.md`, TDD: the first item writes them skipped); the `opt:` check reads `export.json` because O4 reads that file, and the all-node check reads `nodal.json` as `o2_free_expansion.rs` does, because a wrong mount shows off the optical faces first; considered `fields.json`, which has no provenance | `crates/rumi-structural/tests/triplet_run.rs`, `crates/rumi-structural/tests/tolerances.rs` | `triplet_run::triplet_uniform_heating_expands_freely` (ignored, `#<this>`) |  |
| # | Unskip O1; `crates/rumi-structural/README.md`'s Test section lists `triplet_run.rs` | forced (`workflow.md`, TDD: the last item unskips them; CLAUDE.md: the crate README in the item that changes its tests). Stop: a failure that needs a production change (face selection, mount resolution) is a CR, not a fix here | `crates/rumi-structural/tests/triplet_run.rs`, `crates/rumi-structural/README.md` | `triplet_run::triplet_uniform_heating_expands_freely` green | all above |

### M2: The lens assembly run, read safely GitHub: `P453 M2: The lens assembly run, read safely`

Demo: `cargo test -p rumi-structural --test triplet_run -- --nocapture triplet_run_exports` prints the two
`export.json` paths. Without a phos-core reader, one face read by name:
`python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); print(d["version"], sorted(k for k in d["faces"] if k.startswith("opt:")))' <export.json>`
prints `1 ['opt:1', 'opt:2', 'opt:3', 'opt:4', 'opt:5', 'opt:6']`. `cargo test -p rumi-mesh version_2_is_rejected`
shows a version-2 document refused. The user reads the files in phos-core (O4). Proves: O2, O3, O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| # | O2 acceptance test, skipped: the real-material run at 1 mm (6061-T6 by `lookup`, N-BK7 by value with its Schott citation, 293.15 K bottom, 313.15 K top, O1's mounts) checked against ADR-0018, the schema's key sets (read from `../rumi-mesh/schema/export.schema.json`) and the energy balance (two entries, sum within `HEAT_FLOW_REL`, which `tests/tolerances.rs` gains citing `rumi-thermal`'s) | forced (`workflow.md`, TDD); 6061-T6 through `rumi_materials::lookup` because the crate owns the cited record (ADR-0020), a dev-dependency; considered copying its values by value, a second copy a record fix would not reach | `crates/rumi-structural/tests/triplet_run.rs`, `crates/rumi-structural/tests/tolerances.rs`, `crates/rumi-structural/Cargo.toml` | `triplet_run::triplet_run_exports_fields_on_optical_faces` (ignored, `#<this>`) | M1 |
| [#130] reuse | O3: `version_2_is_rejected` in `export.rs`'s test module, red, then `FieldExport` rejects `version` ≠ 1 on deserialise, the error naming the version found and the one known (`export.json version 2; this reader knows 1`); [#154]: the test module's panic-payload downcast lifted to one `fn panic_message`; the README's `FieldExport` line says so | `#[serde(deserialize_with = ...)]` on `version` because the field stays a public `u32` and the committed schema stays byte-equal; considered a `Version` newtype, which changes the field's type for every reader and the schema. O3's test is written and passed in this one item because it is O3's only item, and the pre-commit hook (`scripts/check-tests-touched.sh`) needs the source change to carry its test; considered a skipped `tests/export_version.rs` written first, which leaves this item's commit with no test touch | `crates/rumi-mesh/src/export.rs`, `crates/rumi-mesh/README.md` | `export::tests::version_2_is_rejected` red, then green |  |
| # | Unskip O2; `fixtures/README.md`'s `triplet.faces.json` row gives the mapping the escalation settles; `crates/rumi-structural/README.md` names the `rumi-materials` dev-dependency and O2's test | forced (`workflow.md`, TDD: the last item unskips them); the mapping goes in the face map's row because a reader looks there for what a tag names. Stop: the 1 mm run over a minute alone is a CR (2 mm, if it still meshes and validates) | `crates/rumi-structural/tests/triplet_run.rs`, `fixtures/README.md`, `crates/rumi-structural/README.md` | `triplet_run::triplet_run_exports_fields_on_optical_faces` green | all above |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| O2's 1 mm structural solve (51.5 s debug, measured) | about a minute on every full gate | O1 runs at 2 mm; the O2 unskip item's stop condition moves O2 to 2 mm by CR if it grows |
| phos-core has no reader at the M2 demo, and no row for one | O4 cannot be shown | The demo hands the user the two `export.json` paths, a by-name read with `python3`, and the `opt:` mapping; the user decides (wait, or accept the rumi half). The roadmap's OQ-9 kill criterion counts this as the first paired PR |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-11 headless: scope from row J: E0-05 cut to Non-goals (no fetched fixture here; E1-08 is its consumer); [#94] related (phos-core reads `export.json`, not `VolumeMesh`); [#302] related (the triplet's tests run in 2.26 s); [#437], [#440] related (no `triplet.rs` edit) (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-11 headless: [#130] fixed in rumi (its option a) rather than left to phos-core's schema validation, since a Rust reader would otherwise parse into the type unchecked (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-11 headless: `rumi-materials` as a dev-dependency of `rumi-structural`: an in-workspace path crate, not a new third-party dependency; the manifest and lock file make the PR the user's to merge (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-11 critic (claude-fable-5-1), all applied: O3's test moved into [#130]'s item (the hook refuses a source change without its test); O1 at 2 mm (measured 51.5 s per 1 mm structural solve; O1's oracle is mesh-independent); O2's balance names no tag (two entries, sum to zero); the schema key check stated; `HEAT_FLOW_REL` and `TEMPERATURE_K` added to `rumi-structural`'s test tolerances; `crates/rumi-structural/README.md` added to Files; the lock-file trigger and the full `--fast` gate stated; the triplet constant risk dropped (measured 2.2e-13 mm against 1e-8); the `opt:` mapping sentence fixed (phos-core has no object interface); O1 also checks every `nodal.json` node; the O3 error names both versions. Rejected: none
- 2026-10-11 headless: escalated: row J says J renames the `opt:` tags if phos-core numbers the triplet otherwise, and phos-core numbers interfaces from 0 (`models/src/example/cooke_triplet.rs`: the first lens surface is interface 0, `set_aperture_stop(config, 0, 2)` the third). Keeping `opt:1`–`opt:6` deviates from the row, and renaming edits `triplet.rs`'s assertions (ADR-0011): both are the user's (row: deviating from this roadmap, changing an acceptance test: user)
- 2026-10-12 #454 (user): rename

[#130]: https://github.com/ELEOptics/rumi/issues/130
[#132]: https://github.com/ELEOptics/rumi/issues/132
[#154]: https://github.com/ELEOptics/rumi/issues/154
[#223]: https://github.com/ELEOptics/rumi/issues/223
[#225]: https://github.com/ELEOptics/rumi/issues/225
[#226]: https://github.com/ELEOptics/rumi/issues/226
[#242]: https://github.com/ELEOptics/rumi/issues/242
[#302]: https://github.com/ELEOptics/rumi/issues/302
[#4]: https://github.com/ELEOptics/rumi/issues/4
[#422]: https://github.com/ELEOptics/rumi/issues/422
[#437]: https://github.com/ELEOptics/rumi/issues/437
[#440]: https://github.com/ELEOptics/rumi/issues/440
[#453]: https://github.com/ELEOptics/rumi/issues/453
[#454]: https://github.com/ELEOptics/rumi/issues/454
[#94]: https://github.com/ELEOptics/rumi/issues/94
