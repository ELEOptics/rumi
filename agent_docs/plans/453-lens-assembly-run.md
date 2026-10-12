# Plan [#453]: Lens assembly run

Status: done 2026-10-12
Branch: `plan/453-lens-assembly-run` PR: [#461] Depends on: plan [#422] Roadmap: `agent_docs/roadmap.md`, row J

## Problem

R3 asks for temperature and displacement fields on the lens assembly's optical faces, in a form phos-core reads.
Since row I, `fixtures/step/triplet.step` meshes as one bonded, valid mesh with its six optical faces named
`opt:1`–`opt:6` (ADR-0022). Those names count from 1, while phos-core numbers the triplet's interfaces from 0
(`models/src/example/cooke_triplet.rs`) and `CONVENTIONS.md` makes a tag's id phos-core's. No thermal or
structural run has been made on it, so no `export.json` with
fields on an `opt:` face exists for phos-core to read. And `FieldExport` deserialises any `version` ([#130]), so a
Rust reader that parses into rumi's own type does not get ADR-0018's "a reader rejects a version it does not know".

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A thermal run and a structural run chain on the triplet, and their fields are right on every node, the `opt:` faces included | given `triplet.step` at 2 mm, both barrel end planes (z = −1.914 and 19.5 mm) at 313.15 K, one conductivity and one α (2.3e-5 /K) for all four regions with E differing by region, a roller (z) on z = −1.914, point mounts at the barrel vertices (14.5, 0, −1.914) (x, y) and (11.715, 0, −1.914) (y), t_ref 293.15 K; when `run_steady_from_step` then `run_static_with` run; then every node in `nodal.json`, and every node of `opt:0`–`opt:5` in each `export.json`, has T_K = 313.15 and u_mm = αΔT·(x − 14.5, y, z + 1.914) within test tolerances | `closed-form` uniform temperature (constant Dirichlet data, no source) and stress-free free expansion about the mounts (one α in every region gives zero elastic strain whatever E; Tet4 holds the linear field exactly, as plan [#4]'s O2) | `crates/rumi-structural/tests/triplet_run.rs::triplet_uniform_heating_expands_freely` |
| O2 | The lens assembly run: real materials and a gradient give fields on every `opt:` face in ADR-0018's form | given `triplet.step` at 1 mm, O1's mounts, the barrel 6061-T6 (`rumi_materials::lookup` at 293.15 K), the lenses N-BK7 by value (Schott datasheet), the barrel bottom at 293.15 K and its top at 313.15 K; when the two runs chain; then each `export.json` parses into `FieldExport` with version 1, frame `step` and the upstream chain ADR-0018 gives; each object's key set is within `export.schema.json`'s `properties` (top level and `definitions.FaceField`); `opt:0`–`opt:5` each have nodes and `T_K` (thermal) or `u_mm` (structural) of the node count; and `reactions.json` has exactly two entries whose sum is zero within a test tolerance relative to the larger. The test prints both `export.json` paths | `spec` ADR-0018 and `crates/rumi-mesh/schema/export.schema.json`; `property` steady-state energy balance (no source: heat in equals heat out) | `crates/rumi-structural/tests/triplet_run.rs::triplet_run_exports_fields_on_optical_faces` |
| O3 | A Rust reader that parses `export.json` into `FieldExport` rejects a version it does not know | given an `export.json` text with `"version": 2`; when `serde_json::from_str::<FieldExport>` reads it; then it is an error naming the version found and the one known (1); with `"version": 1` it parses | `spec` ADR-0018, Decision (`version`: "a reader rejects a version it does not know") | `crates/rumi-mesh/src/export.rs::tests::version_2_is_rejected` |
| O4 | phos-core reads the run's fields | given O2's two `export.json` files; when phos-core reads them (its reader, or the user's script, by face name with `serde_json`, ADR-0018); then it gets `opt:0`–`opt:5` with `T_K` and `u_mm` | `user` phos-core reads the exported fields (R3's oracle, roadmap) | M2 demo |
| O5 | Each optical face of the triplet is tagged with its phos-core interface index | given `triplet.py` regenerated; when `triplet.step` meshes at 1 mm; then its optical faces along +Z are `opt:0`–`opt:5`, each at its spherical cap's area within the existing bound, no `opt:6` exists, and `triplet.step` is byte-equal to `main`'s | `spec` ADR-0023 (phos-core `models/src/example/cooke_triplet.rs`: the first lens surface is interface 0, the stop `set_aperture_stop(config, 0, 2)` the third; `CONVENTIONS.md`, face tags) | `crates/rumi-mesh-gmsh/tests/triplet.rs::triplet_optical_faces_have_their_cap_areas`, and the rename item's `git diff --exit-code` on `triplet.step` |

## Non-goals

- E0-05 (fixture policy ADR): no fixture in this plan is fetched or near the 5 MB line (`triplet.step` is 58 KB); its first consumer is E1-08's corpus ("Volume mesher"). Next plan that adds a fetched fixture.
- A phos-core reader: phos-core's code (ADR-0014). O4 is the user's demo of it; phos-core has no reader and no roadmap row for one (its `origin/main`, 2026-10-11).
- [#94] (`VolumeMesh` regions as indices): phos-core reads `export.json`, not `VolumeMesh` (ADR-0018). Re-weigh when a consumer reads `VolumeMesh` ("Agents", E8-02).
- [#302] (quadratic coincident-node check): the triplet's two meshing-and-validate tests run in 2.26 s together ([#437]); the triplet run's cost is the structural solve (below). The next plan listing `crates/rumi-validate`.
- Renaming `opt:k` in ADR-0022's area table and `11-quirks.md`'s facet-sag entry: an accepted ADR and an append-only file keep the names they were measured under; ADR-0023 and an appended quirks line give the mapping (`opt:k` there is `opt:k-1` now). `CONVENTIONS.md`'s "surface id" wording (Core): ADR-0023 states the reading.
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
| [#437] | absorb | M1, reused as the work item: both triplet tests share one meshing |
| [#440] | absorb | M1, in [#437]'s item: `SEATS` reads R and a from `OPTICAL` |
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
- The end tags are unnamed (`gmsh:<id>`), so O2's balance names no tag: naming them would add a probe to
  `triplet.faces.json` that no outcome needs.
- The rename edits `fixtures/step/triplet.py` and `triplet.faces.json`, so `check-immutable.sh` (in the full gate
  `scripts/push.sh` runs) fails that item's push until the plan's PR carries `tests-changed-approved`, the user's
  approval (ADR-0011). `scripts/check.sh` runs `check-immutable.sh` before its `--fast` branch, so the rename item's
  `--fast` gate, and every later item's, is red until then too. The user chose `rename` on [#454] priced with the
  label; the orchestrator asks for it once the PR exists, and the rename item runs `After` the label is on it. `triplet.rs`'s edited tags are a `const` table, not an assertion line, so
  the label is ADR-0011's rule here, not only the script's.
- Test tolerances live in each crate's `tests/tolerances.rs` with a justification (`agent_docs/testing/README.md`,
  Tolerances in tests), as three crates already do. `rumi-thermal`'s `TEMPERATURE_K` and `HEAT_FLOW_REL` are
  not reachable from `rumi-structural`'s tests, so its `tests/tolerances.rs` gains its own, citing them.
- phos-core reads `export.json` by face name with `serde_json` and the schema alone (ADR-0018, Consequences); it
  depends on rumi, never the reverse (ADR-0014). O4 needs phos-core work this repo cannot do: the user's demo.
- N-BK7 is passed by value (ADR-0020: phos-core owns glass records); its values cite Schott's N-BK7 datasheet.
  `lookup("6061-T6", …)` holds from 273.15 to 333.15 K.

## Decisions

- Relies on: ADR-0018 (export format), ADR-0019 (mounts), ADR-0020 (materials by value), ADR-0022 (the triplet is v1's fixture), ADR-0011 (an existing expected value changes only with an ADR and the label).
- New: ADR-0023, the triplet's optical faces are `opt:<phos-core interface index>`, 0-based (the user on [#454]); ADR-0011 needs it for `triplet.rs`'s edited expected tags, and the PR needs the user's `tests-changed-approved` label (Constraints).
- Core changes, approved with the plan: `FieldExport`'s `Deserialize` in `crates/rumi-mesh/src/export.rs` rejects
  `version` ≠ 1 (a public API phos-core may consume). The field stays `u32`; `schemars` 0.8 reads no
  `deserialize_with`, so `schema/export.schema.json` stays byte-equal (the critic checked `schemars_derive` 0.8.22).
  `agent_docs/adr/0023-triplet-optical-face-tags.md`, new.
- Not core, but `merge.sh` security triggers: `crates/rumi-structural/Cargo.toml` gains the in-workspace
  dev-dependency `rumi-materials` (path; no third-party crate) and `Cargo.lock` changes with it, so the user
  merges the PR; that item's `check.sh --fast` runs the full gate (CLAUDE.md, Commands).

## Milestones

### M1: Triplet run, closed form ✅ done 2026-10-12 GitHub: `P453 M1: Triplet run, closed form`

Demo: `cargo test -p rumi-structural --test triplet_run -- --nocapture triplet_uniform_heating` prints the
thermal and structural run directories and the largest T and u errors over all nodes and over the `opt:` nodes;
`cargo test -p rumi-mesh-gmsh --test triplet -- --nocapture` prints `opt:0: A = ...` through `opt:5: A = ...` from one
meshing. Proves: O1, O5

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#455] | O1 acceptance test, skipped: thermal then structural run on `triplet.step` at 2 mm with uniform 313.15 K, one α, two E, the roller and two point mounts; asserts T_K and u_mm on every `nodal.json` node and every `opt:` node of the two `export.json`; `tests/tolerances.rs` gains `TEMPERATURE_K` (citing `rumi-thermal`'s) and `DISPLACEMENT_MM`'s comment names the triplet (u_max about 1e-2 mm), on comment lines only, since `check-immutable.sh` flags a removed line holding `const` there | forced (`workflow.md`, TDD: the first item writes them skipped); the `opt:` check reads `export.json` because O4 reads that file, and the all-node check reads `nodal.json` as `o2_free_expansion.rs` does, because a wrong mount shows off the optical faces first; considered `fields.json`, which has no provenance | `crates/rumi-structural/tests/triplet_run.rs`, `crates/rumi-structural/tests/tolerances.rs` | `triplet_run::triplet_uniform_heating_expands_freely` (ignored, `#455`) |  |
| [#456] | ADR-0023 (accepted, the user on [#454]): the triplet's optical faces are `opt:<phos-core interface index>`, `opt:0`–`opt:5` along +Z (phos-core's interface 6, the image plane, is untagged), reading `CONVENTIONS.md`'s "phos-core surface id" as that 0-based index; ADR-0022's area table and `11-quirks.md`'s entry used `opt:k` for today's `opt:k-1`; revisit if phos-core renumbers its interfaces. `dev_docs/adr/` gains its symlink and `zensical.toml` its nav line (`workflow.md`, Docs); `11-quirks.md` gains one appended correction line, as its [#438] entry does | forced (ADR-0011: an existing expected value changes only with an ADR; the user's `rename` on [#454]) | `agent_docs/adr/0023-triplet-optical-face-tags.md`, `dev_docs/adr/0023-triplet-optical-face-tags.md` (symlink), `zensical.toml`, `agent_docs/knowledge/11-quirks.md` | full `scripts/check.sh` (site build `--strict`), as plan [#381]'s ADR item; the rename item's test pins the names |  |
| [#457] | O5: the rename. `triplet.py`'s face map numbers from 0 (`opt:{i}`), `triplet.faces.json` regenerated by `python3 triplet.py`, `triplet.rs`'s `OPTICAL` tags and module doc `opt:0`–`opt:5`, `fixtures/README.md`'s `triplet.faces.json` row says `opt:0` ... `opt:5`, phos-core's interface indices (ADR-0023), with its date and the file's `SHA-256` line updated (`triplet.step`'s stays); `triplet_optical_faces_have_their_cap_areas` gains one assertion that the `opt:`-prefixed keys of `mesh.boundary` are exactly `OPTICAL`'s six (O5's "no `opt:6`"). Stop: `triplet.step` not byte-equal after the regeneration (`git diff --exit-code fixtures/step/triplet.step`) is a CR; the push needs `tests-changed-approved` on the PR (Constraints) | one commit for two sources (`triplet.py`, `triplet.rs`), one generated output and one doc because the test and the fixture name the same tags, so either alone leaves the gate red; the faces file regenerated, not hand-edited, because `fixtures/README.md` names `triplet.py` its source; considered keeping `opt:1`–`opt:6` with a documented off-by-one, the user's rejected `keep` on [#454] (user) | `fixtures/step/triplet.py`, `fixtures/step/triplet.faces.json`, `crates/rumi-mesh-gmsh/tests/triplet.rs`, `fixtures/README.md` | `triplet::triplet_optical_faces_have_their_cap_areas` red on the renamed tags against the old faces file, then green; `git diff --exit-code main -- fixtures/step/triplet.step` | [#456], the label on the PR |
| [#437] reuse | O5's demo, "from one meshing" (roadmap row J takes [#437], [#440] when it edits `triplet.rs`): both triplet tests read one meshing through a `static OnceLock<VolumeMesh>` in one run dir; [#440]: `SEATS` keeps only (region, z_bottom_apex) and the seat loop reads R and a from `OPTICAL[2 * k]`. No assertion, tag or bound changes | `OnceLock::get_or_init` because a panicking init leaves the cell empty and the next test re-runs it, so without Gmsh each test reports its own `triplet.step: ...` error (CLAUDE.md: they fail, never skip); considered `static LazyLock<VolumeMesh>`, one call smaller, ruled out because it poisons and the second test dies with a generic poison message; [#440]'s sketch as written | `crates/rumi-mesh-gmsh/tests/triplet.rs` | `triplet::triplet_meshes_bonded_and_valid` and `triplet_optical_faces_have_their_cap_areas` green, one Gmsh run (the printed run dir once) | [#457] |
| [#458] | Unskip O1; `crates/rumi-structural/README.md`'s Test section lists `triplet_run.rs` | forced (`workflow.md`, TDD: the last item unskips them; CLAUDE.md: the crate README in the item that changes its tests). Stop: a failure that needs a production change (face selection, mount resolution) is a CR, not a fix here | `crates/rumi-structural/tests/triplet_run.rs`, `crates/rumi-structural/README.md` | `triplet_run::triplet_uniform_heating_expands_freely` green | all above |
| [#464] | M1 review, backlog: `tests/tolerances.rs`'s module doc lists `tests/triplet_run.rs` among the targets sharing it | the doc comment only, because the review found the list incomplete, not a value wrong; considered leaving it to the backlog, ruled out since M1 already edits the file | `crates/rumi-structural/tests/tolerances.rs` | `scripts/check.sh --fast` green (a doc comment) | [#458] |
| [#465] | M1 review round 2, backlog: `tests/tolerances.rs`'s `DISPLACEMENT_MM` and `TEMPERATURE_K` comments quote the maxima `triplet_uniform_heating_expands_freely` prints, not the critic's scratch-crate figures | comment lines only, because the argument holds and only the quoted numbers are wrong; considered "of order 1e-13 mm", ruled out since a figure the committed test prints can be re-checked | `crates/rumi-structural/tests/tolerances.rs` | `scripts/check.sh --fast` green (comments) | [#464] |

### M2: The lens assembly run, read safely ✅ done 2026-10-12 GitHub: `P453 M2: The lens assembly run, read safely`

Demo: `cargo test -p rumi-structural --test triplet_run -- --nocapture triplet_run_exports` prints the two
`export.json` paths. Without a phos-core reader, one face read by name:
`python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); print(d["version"], sorted(k for k in d["faces"] if k.startswith("opt:")))' <export.json>`
prints `1 ['opt:0', 'opt:1', 'opt:2', 'opt:3', 'opt:4', 'opt:5']`. `cargo test -p rumi-mesh version_2_is_rejected`
shows a version-2 document refused. The user reads the files in phos-core (O4). Proves: O2, O3, O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#459] | O2 acceptance test, skipped: the real-material run at 1 mm (6061-T6 by `lookup`, N-BK7 by value with its Schott citation, 293.15 K bottom, 313.15 K top, O1's mounts) checked against ADR-0018, the schema's key sets (read from `../rumi-mesh/schema/export.schema.json`) and the energy balance (two entries, sum within `HEAT_FLOW_REL`, which `tests/tolerances.rs` gains citing `rumi-thermal`'s) | forced (`workflow.md`, TDD); 6061-T6 through `rumi_materials::lookup` because the crate owns the cited record (ADR-0020), a dev-dependency; considered copying its values by value, a second copy a record fix would not reach | `crates/rumi-structural/tests/triplet_run.rs`, `crates/rumi-structural/tests/tolerances.rs`, `crates/rumi-structural/Cargo.toml` | `triplet_run::triplet_run_exports_fields_on_optical_faces` (ignored, `#459`) | M1 |
| [#130] reuse | O3: `version_2_is_rejected` in `export.rs`'s test module, red, then `FieldExport` rejects `version` ≠ 1 on deserialise, the error naming the version found and the one known (`export.json version 2; this reader knows 1`); [#154]: the test module's panic-payload downcast lifted to one `fn panic_message`; the README's `FieldExport` line says so | `#[serde(deserialize_with = ...)]` on `version` because the field stays a public `u32` and the committed schema stays byte-equal; considered a `Version` newtype, which changes the field's type for every reader and the schema. O3's test is written and passed in this one item because it is O3's only item, and the pre-commit hook (`scripts/check-tests-touched.sh`) needs the source change to carry its test; considered a skipped `tests/export_version.rs` written first, which leaves this item's commit with no test touch | `crates/rumi-mesh/src/export.rs`, `crates/rumi-mesh/README.md` | `export::tests::version_2_is_rejected` red, then green |  |
| [#460] | Unskip O2; `crates/rumi-structural/README.md` names the `rumi-materials` dev-dependency and O2's test | forced (`workflow.md`, TDD: the last item unskips them; CLAUDE.md: the crate README). Stop: the 1 mm run over a minute alone is a CR (2 mm, if it still meshes and validates) | `crates/rumi-structural/tests/triplet_run.rs`, `crates/rumi-structural/README.md` | `triplet_run::triplet_run_exports_fields_on_optical_faces` green | all above |
| [#468] | M2 review round 1, backlog: `triplet_run.rs`'s module doc names O2 and its oracle (ADR-0018, the schema, energy balance) beside O1's | the doc comment only, because the review found it incomplete, not wrong; considered leaving it to the backlog, ruled out since M2 already edits the file | `crates/rumi-structural/tests/triplet_run.rs` | `scripts/check.sh --fast` green (a doc comment) | [#460] |
| [#469] | M2 review round 2, backlog: `tests/tolerances.rs`'s `HEAT_FLOW_REL` comment drops the mm/m-slip clause (a balance is scale-free, so a unit slip passes it) and names what the balance catches, a lost or doubled boundary contribution | comment lines only, because the value and its round-off argument hold and only the stated reason is wrong; considered a value check against a closed-form flux, which O2's gradient run does not have | `crates/rumi-structural/tests/tolerances.rs` | `scripts/check.sh --fast` green (comments) | [#459] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The PR lacks `tests-changed-approved` | the rename item's `--fast` gate and push are red; M1 waits | The rename item runs `After` the label; the orchestrator escalates for it when it starts M1, as plan [#252] did on CR [#300]; the user's `rename` on [#454] already priced it |
| O2's 1 mm structural solve (51.5 s debug, measured) | about a minute on every full gate | O1 runs at 2 mm; the O2 unskip item's stop condition moves O2 to 2 mm by CR if it grows |
| phos-core has no reader at the M2 demo, and no row for one | O4 cannot be shown | The demo hands the user the two `export.json` paths, and a by-name read with `python3`; the user decides (wait, or accept the rumi half). The roadmap's OQ-9 kill criterion counts this as the first paired PR |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-11 headless: scope from row J: E0-05 cut to Non-goals (no fetched fixture here; E1-08 is its consumer); [#94] related (phos-core reads `export.json`, not `VolumeMesh`); [#302] related (the triplet's tests run in 2.26 s); [#437], [#440] related (no `triplet.rs` edit) (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-11 headless: [#130] fixed in rumi (its option a) rather than left to phos-core's schema validation, since a Rust reader would otherwise parse into the type unchecked (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-11 headless: `rumi-materials` as a dev-dependency of `rumi-structural`: an in-workspace path crate, not a new third-party dependency; the manifest and lock file make the PR the user's to merge (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-11 critic (claude-fable-5-1), all applied: O3's test moved into [#130]'s item (the hook refuses a source change without its test); O1 at 2 mm (measured 51.5 s per 1 mm structural solve; O1's oracle is mesh-independent); O2's balance names no tag (two entries, sum to zero); the schema key check stated; `HEAT_FLOW_REL` and `TEMPERATURE_K` added to `rumi-structural`'s test tolerances; `crates/rumi-structural/README.md` added to Files; the lock-file trigger and the full `--fast` gate stated; the triplet constant risk dropped (measured 2.2e-13 mm against 1e-8); the `opt:` mapping sentence fixed (phos-core has no object interface); O1 also checks every `nodal.json` node; the O3 error names both versions. Rejected: none
- 2026-10-11 headless: escalated: row J says J renames the `opt:` tags if phos-core numbers the triplet otherwise, and phos-core numbers interfaces from 0 (`models/src/example/cooke_triplet.rs`: the first lens surface is interface 0, `set_aperture_stop(config, 0, 2)` the third). Keeping `opt:1`–`opt:6` deviates from the row, and renaming edits `triplet.rs`'s assertions (ADR-0011): both are the user's (row: deviating from this roadmap, changing an acceptance test: user)
- 2026-10-12 [#454] (user): rename
- 2026-10-12 critic (claude-fable-5-1), round 2, all applied: the label gates the rename item's `--fast`, not only its push (`check.sh` runs `check-immutable.sh` first), so the item runs `After` it; `fixtures/README.md`'s date and SHA-256 line; the `dev_docs/adr/` symlink and a `--strict` site build for ADR-0023; [#437]'s reason fixed (`OnceLock` does not poison, `LazyLock` does); O5's "no `opt:6`" gets its assertion and its byte-equal check its command; [#437] traced to O5's demo and row J; ADR-0023 states how it reads `CONVENTIONS.md`'s "surface id"; an appended `11-quirks.md` correction; `DISPLACEMENT_MM`'s comment on its own lines. Verified by the critic: regenerating reproduces `triplet.step` byte for byte; phos-core interfaces 0–5 are the lens surfaces. Rejected: none
- 2026-10-12 headless: `rename` applied: O5 and three M1 items (ADR-0023, the rename with `triplet.py`, `triplet.faces.json`, `triplet.rs` and `fixtures/README.md` in one commit, and [#437] reused with [#440]); O1, O2, O4 and the M2 demo name `opt:0`–`opt:5`; the M2 unskip item drops the mapping row; [#437], [#440] move from related to absorb, as [#454]'s `rename` option said; ADR-0022's table and the append-only `11-quirks.md` entry keep the old names, ADR-0023 maps them (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-12 headless: approved: O1–O5, the Non-goals and buckets above, M1 5 items and M2 3; no contested Approach cell (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-12 [#462] (user): labeled
- 2026-10-12 [#463] (user): labelled
- 2026-10-12 headless: backlog [#464] into M1 (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-12 headless: backlog [#465] into M1 (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-12 headless: review M1 round 3: 0 blocking, 0 backlog; M1 ticked. The full `scripts/check.sh` is green on f3c491b, and there are no CI checks (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-12 headless: M1 accepted. Its oracles are machine oracles (O1 `closed-form`, O5 `spec`), and every ADR it exercised is accepted (ADR-0023 accepted by the user on [#454]) (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-12 headless: backlog [#467] into M2 (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-12 headless: backlog [#468] into M2 (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-12 headless: M2 review round 1: 0 blocking, 3 backlog; [#466] (a shared `assert_keys` in `tests/common/mod.rs`) stays a plain issue, since it edits `bimaterial_column.rs` and `tests/common/mod.rs`, outside M2 (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-12 headless: [#467] dropped from M2 and closed not planned: `scripts/check-tests-touched.sh` refuses its one code line without a test, it keeps behaviour so no test can be red first, and the export tests already parse `write_export`'s output through the version check, so a writer–reader mismatch is caught (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-12 headless: M2 review round 2: 0 blocking, 1 backlog; backlog [#469] into M2 (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-12 headless: review M2 round 3: 0 blocking, 0 backlog; M2 ticked. The full `scripts/check.sh` is green on d93dddd, and there are no CI checks (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-12 headless: M2 demo requested: O4's oracle is `user` (phos-core reads the exported fields), so M2 waits for the user's go (row: milestone acceptance with a `user` oracle: user)
- 2026-10-12 [#470] (user): go
- 2026-10-12 headless: `CLAUDE.md` commands re-verified on eeed16d: full `scripts/check.sh` green (bare-`#[ignore]` check, lints, `check-immutable.sh` with the `tests-changed-approved` label, licenses with `cargo-deny` 0.20.2, fmt, clippy, tests, rustdoc, `uvx zensical` site build) and `scripts/check.sh --fast` green, with `core.hooksPath` `.githooks`, Gmsh 4.15.2 from `tools/oracle-gmsh/.venv` on `PATH`, `uv` 0.12.23, rustc 1.94.1, edition 2024.
- 2026-10-12 headless: plan done: every work item `done` ([#467] closed not planned), M1 accepted (headless) and M2 accepted on the user's go ([#470]); roadmap row J marked done (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-12 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#130]: https://github.com/ELEOptics/rumi/issues/130
[#132]: https://github.com/ELEOptics/rumi/issues/132
[#154]: https://github.com/ELEOptics/rumi/issues/154
[#223]: https://github.com/ELEOptics/rumi/issues/223
[#225]: https://github.com/ELEOptics/rumi/issues/225
[#226]: https://github.com/ELEOptics/rumi/issues/226
[#242]: https://github.com/ELEOptics/rumi/issues/242
[#252]: https://github.com/ELEOptics/rumi/issues/252
[#300]: https://github.com/ELEOptics/rumi/issues/300
[#302]: https://github.com/ELEOptics/rumi/issues/302
[#381]: https://github.com/ELEOptics/rumi/issues/381
[#4]: https://github.com/ELEOptics/rumi/issues/4
[#422]: https://github.com/ELEOptics/rumi/issues/422
[#437]: https://github.com/ELEOptics/rumi/issues/437
[#438]: https://github.com/ELEOptics/rumi/issues/438
[#440]: https://github.com/ELEOptics/rumi/issues/440
[#453]: https://github.com/ELEOptics/rumi/issues/453
[#454]: https://github.com/ELEOptics/rumi/issues/454
[#455]: https://github.com/ELEOptics/rumi/issues/455
[#456]: https://github.com/ELEOptics/rumi/issues/456
[#457]: https://github.com/ELEOptics/rumi/issues/457
[#458]: https://github.com/ELEOptics/rumi/issues/458
[#459]: https://github.com/ELEOptics/rumi/issues/459
[#460]: https://github.com/ELEOptics/rumi/issues/460
[#461]: https://github.com/ELEOptics/rumi/pull/461
[#462]: https://github.com/ELEOptics/rumi/issues/462
[#463]: https://github.com/ELEOptics/rumi/issues/463
[#464]: https://github.com/ELEOptics/rumi/issues/464
[#465]: https://github.com/ELEOptics/rumi/issues/465
[#466]: https://github.com/ELEOptics/rumi/issues/466
[#467]: https://github.com/ELEOptics/rumi/issues/467
[#468]: https://github.com/ELEOptics/rumi/issues/468
[#469]: https://github.com/ELEOptics/rumi/issues/469
[#470]: https://github.com/ELEOptics/rumi/issues/470
[#94]: https://github.com/ELEOptics/rumi/issues/94
