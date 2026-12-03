# Plan [#2718]: In-house path end to end

Status: done 2026-12-02
Branch: `plan/2718-inhouse-end-to-end` PR: #<pr> Depends on: plan [#2470] (AK, merged) Roadmap: `agent_docs/roadmap.md`, row AL
Course check: M1 — M1 tests the row's riskiest assumption, that an in-house run can be written so it reads back bit for bit with its regions and `brep:` tags; M2 wires a solver to that reader. Switch signals: O1's read-back test (`opened == mesh`) needs more than one CR to hold, or M1's review finds the run format in more than 2 blocking findings (the kill row's first signal); in M2, O3's bound would need a tolerance change or `run_static_with`'s signature a change (the kill row's second)

## Problem

`mesher: inhouse` meshes a STEP and `thermal_steady` solves on it, but R1's chain stops there: `inspect` and
`structural_static` read Gmsh runs only (`README.md`'s swappable-backends rule, "Not yet met"; `docs/agent-guide.md`
steps 2 and 4). The in-house run's `mesh.vtk` holds nodes and tets only, so nothing can recover its regions (the
material keys) or its `brep:` face tags (the mounts) from the run. PR [#2492] (AK, the in-house volume mesher) named
this as the condition for the roadmap; until it is met an agent cannot take a displacement field from the in-house
path.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles). No new
oracle: O3 is R1's (history, Done outcomes), O1 the read-back identity `rumi-mesh-gmsh`'s run test already uses.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | An in-house mesh run read back is the mesh `mesh_step` wrote, regions and `brep:` tags included | Given `two_slab.step` copied alone into a scratch dir (no `faces.json` or `heal.json` beside it; regions `metal` and `glass`, tags `brep:<k>:<i>`) and `bar.step` (one region, its STEP product name), each meshed in-house by `mesh_step` at 5 mm; when `rumi_mesh_inhouse::open_mesh` reads the run directory; then `opened == mesh` for each | `metamorphic` write then read is the identity (as `rumi-mesh-gmsh`'s `open_mesh_reads_a_run_with_its_names`) | `crates/rumi-mesh-inhouse/tests/run.rs::an_inhouse_run_reads_back_as_written` |
| O2 | `inspect` reads an in-house mesh run as it reads a Gmsh one | Given the hex prism's in-house `mesh` run (5 mm); when `inspect` runs on its id; then the report's first line says `no violation`, the inspect run's upstream is the mesh run, and `quality.vtk` holds one `min_dihedral_rad` and one `aspect_ratio` per tet of `open_mesh`'s mesh | `spec` E8-01, the `inspect` row (as `inspect_writes_report_and_cells`) | `crates/rumi-mcp/tests/tools.rs::inspect_of_an_inhouse_run` |
| O3 | R1 runs on the in-house mesh: the guide's steps, with no Gmsh reachable, give the bar's free expansion | Given `crates/rumi-cli/tests/bar-inhouse/` (the Gmsh set's three requests with `"mesher": "inhouse"` and the region key `Open CASCADE STEP translator 7.8 1`, `bar.step:18`) and each `rumi` spawned with `PATH` set to an empty scratch directory; when `rumi mesh`, `rumi inspect`, `rumi thermal_steady` and `rumi structural_static` run in turn; then each exits 0 with a run id, the inspect report's first line says `no violation`, the thermal run's upstream is the mesh run, and the structural `nodal.json` has u = αΔT·x at every node within `DISPLACEMENT_MM` (1e-8 mm) | `closed-form` free expansion u = αΔT·x of the bar (R1, history's Done outcomes; a Tet4 solve reproduces the linear field exactly, `session.rs:10-13`) | `crates/rumi-cli/tests/session.rs::bar_session_inhouse` |

## Non-goals

- Tet10 in-house (E4-10): `order: quadratic` under `inhouse` stays `not_implemented`; no outcome needs it (the row's runner-up).
- A `Mesher` trait: `README.md` says "a trait is added when a caller needs one"; one match on the manifest's tool in `tools.rs` is not a caller.
- `rumi-structural` dropping its `rumi-mesh-gmsh` dependency: `run_static_with` keeps opening Gmsh runs itself (phos-core and phos call it), so the crate still links the Gmsh reader; moving that reader out is a next plan, not this row (its rule is met at the tools: either mesher's run reaches the solver).
- phos-core's side: the fields' form is unchanged (ADR-0014), only the tag names differ (`brep:` for `gmsh:`).
- Re-meshing inside `structural_static` from the mesh run's `input.step` and `params.json`: the kill row's alternative (needs `mesh_solids` deterministic, untested).
- A new refusal for a thermal `nodal.json` that does not match the mesh (the row: no new refusal); see Risks.
- [#740] (E8-01's kind table omits two Gmsh error sources): the Gmsh path, back in Deferred by the row.
- [#645] (`inspect` duplicates `Inspection`'s Display and sort): same function as [#646], but a refactor no outcome needs.
- The CLI printing `mesh`'s `regions`: the CLI prints the run id only (spec E8-01); the guide points to the MCP result and to `unknown_region`'s message, which lists the regions.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#646] | absorb | M1 item, reused: `inspect` validates the mesh once (the row names it: the next item editing the `inspect` tool) |
| [#645] | related | the `inspect` tool's Display and sort duplication: a refactor no outcome needs |
| [#740] | related | E8-01's Gmsh kind sources: the Gmsh path, out of the row |
| [#2651] | related | `check_boundary` test-only wrapper in `rumi-mesh-inhouse`: not the run's files |
| [#2652] | related | `assembly_tag` tells tags by string form: not the run's files |
| [#94] | related | `VolumeMesh::regions` as a names table: `tags.json` writes the per-tet strings as they are |
| [#226], [#563] | related | `rumi-structural` rebuilds tag node sets: `run_static_on_mesh` moves that code unchanged |

## Constraints and assumptions

- Checked 2026-12-01 on `main` (`15e27522`): `bar.step` meshes in-house at 5 mm (`rumi mesh`), its region is
  `Open CASCADE STEP translator 7.8 1`, and `thermal_steady` with that conductivity key and fixed planes z = 0 and
  z = 100 runs with Gmsh off `PATH` (the `FacePlane` selection finds `brep:` faces). Two `rumi mesh` runs of it wrote
  byte-identical `mesh.vtk` (one sample, not a determinism guarantee).
- rumi reaches Gmsh only through `python3` (`rumi-mesh-gmsh` `lib.rs:149,155`), so O3 empties `PATH`; `rumi-jobs`'
  `git_commit` then records none, which it already allows.
- `two_slab.step` has a `faces.json` beside it, which `mesh_step` refuses (`sidecar`): O1 meshes a lone copy.
- Rust's `{}` writes an `f64` in its shortest round-trip form and `str::parse::<f64>` reads it back correctly
  rounded, so `mesh.vtk`'s POINTS read back exactly; serde_json's default float parse is not guaranteed exact
  without its `float_roundtrip` feature (a `[workspace.dependencies]` change, Core), so coordinates do not go
  through JSON.
- `thermal_steady` re-meshes (guide step 3) into the same run id (`Run::create` hashes the inputs; an existing run
  is overwritten), so the mesh run's files are those of the last `mesh_step`; `structural_static` reads the mesh the
  thermal run solved on as long as no `mesh` call of the same request runs between them, as on the Gmsh path.
- The solvers do not validate a mesh; today `rumi_mesh_gmsh::open_mesh` does. So each mesher has an unvalidated
  `read_run` (for `inspect`, which validates through `rumi_validate::inspect`) and a validated `open_mesh` (for the
  solvers): one contract per name in both crates.
- `check-immutable.sh` fails the gate on the removed test until the PR carries the user's `tests-changed-approved`
  label (its header, lines 8-10; ADR-0053's precedent): the `structural_static` item runs after the label is on the PR.
- A run made before this plan has no `tags.json`; `read_run` says so.

## Decisions

- Relies on: ADR-0005 (Gmsh the default and fallback, `mesher` on the request), ADR-0010 (every result is a
  `rumi-jobs` run), ADR-0011 (immutable tests), ADR-0014 (rumi ends at fields on tagged faces), ADR-0054 (in-house
  assembly tags `brep:<k>:<i>`).
- The in-house run's format (the crate README is its owner): `params.json`, `input.step`, `mesh.vtk` (Tet4
  geometry, `rumi_mesh::write_vtk` with no fields) and `tags.json`, `{"regions": [<each tet's region, in tet order>], "boundary": {"<tag>": [[a, b, c], ...]}}`, integers and strings only. A run needs both mesh files;
  `mesh_step` writes `tags.json` before `mesh.vtk`, and `read_run` refuses counts that disagree (regions not one per
  tet, a node index past the nodes), so a torn write fails rather than pairs old tags with a new mesh.
- Writes: ADR-0055 (the next free number at write time; AI's plan [#2664] may take one first), `proposed`: the one
  existing test this row changes, `structural_on_an_inhouse_run_is_run_not_found` (`crates/rumi-mcp/tests/tools.rs:716`),
  removed, its case now a success held by O3 and `structural_on_an_inhouse_run_solves`. The user decides it on its
  escalation, which asks for the `tests-changed-approved` label on the PR in the same answer.
- Core changes, approved with this plan (the row's "by CR"):
  - spec E8-01 (`agent_docs/specs/E8-01-mcp-tools.md`): the `inspect` row's "over `open_mesh`", `mesh_run_id`'s
    "a gmsh run", `thermal_run_id`, the `mesher` line's "`inspect` and `structural_static` read Gmsh runs only",
    and the `run_not_found` row's "is not a Gmsh run" clause.
  - Additive public APIs: `rumi_mesh::vtk::read_vtk`, `rumi_mesh_gmsh::read_run`, `rumi_mesh_inhouse::{read_run, open_mesh}`, `rumi_structural::run_static_on_mesh`. `open_mesh` and `run_static_with` keep their signatures,
    contracts and runs.
  - `README.md`'s swappable-backends rule loses its "Not yet met" sentence and nothing else (the rule's wording is
    the user's: CR [#2662] rejected on [#2663]).
  - The ADR above.

## Milestones

### M1: an in-house run reads back, and `inspect` reads it ✅ done 2026-12-01 GitHub: `P2718 M1: In-house run read back and inspected`

Demo: `rumi mesh hex.json --runs runs` with `{"step_path": "fixtures/step/hex_prism.step", "size_mm": 5.0, "mesher": "inhouse"}` prints a 64-hex id; `rumi inspect i.json --runs runs` with `{"mesh_run_id": "<that id>"}` prints the
inspect run id, then a report whose first line says `no violation`; the mesh run directory holds `tags.json` beside
`mesh.vtk`. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2719] | O1 and O2 acceptance tests, skipped; `rumi_mesh_inhouse::open_mesh(run_dir: &Path) -> Result<VolumeMesh, Error>` declared, returning `Error::NotImplemented { what: "open_mesh" }`, so the ignored test compiles | forced (`workflow.md`, TDD: the first item writes them skipped; an ignored test still compiles, and `CLAUDE.md`'s No fake numbers makes the stub `NotImplemented`) | `crates/rumi-mesh-inhouse/tests/run.rs`, `crates/rumi-mesh-inhouse/src/lib.rs`, `crates/rumi-mcp/tests/tools.rs` | `run::an_inhouse_run_reads_back_as_written`, `tools::inspect_of_an_inhouse_run`, each `#[ignore = "#2719: ..."]` |  |
| [#2720] | `rumi_mesh::vtk::read_vtk(text) -> Result<VolumeMesh, Error>`: the Tet4 geometry `write_vtk` writes, back (POINTS with `str::parse::<f64>`, CELLS, CELL_TYPES); a cell type other than 10, a count that disagrees, or a `POINT_DATA`/`CELL_DATA` block is `Error::Parse` | beside the writer because its `geometry()` (`vtk.rs`) is the format and a change to it must break a test in the same file; considered the parser in `rumi-mesh-inhouse` (another crate's private format, caught only by an integration test) and the `vtkio` crate (a new dependency, the user's decision, for three sections this crate writes) | `crates/rumi-mesh/src/vtk.rs` | `vtk::tests::{a_mesh_round_trips_through_vtk, a_non_tet_cell_is_refused, field_data_is_refused}` (oracle: `metamorphic` write then read is the identity) |  |
| [#2721] | The in-house run keeps its regions and tags: `mesh_step` writes `tags.json` (Decisions' format) before `mesh.vtk`; `read_run(run_dir)` reads both (`read_vtk`, then the tags), unvalidated; `open_mesh` is `read_run` then the crate's `validated` (every `Check::ALL` ran and passed, `Failed` `invalid mesh` otherwise). A missing `tags.json` is `Error::Failed` `io` naming the path and saying to mesh again; counts that disagree are `Error::Failed` `run` naming the file. The crate README gives the run's files; `11-quirks.md` the JSON float round-trip note | `tags.json` beside `mesh.vtk` because coordinates stay out of JSON (Constraints) and `mesh.vtk` stays the viewer's file; considered one file with coordinates as `f64::to_bits` integers (no VTK reader, but a second copy of the coordinates and a file no viewer opens) and MSH 4.1 as the Gmsh run writes (a new writer, and `read_msh` renames regions and tags to `gmsh:<id>`, so a names map back as well) | `crates/rumi-mesh-inhouse/src/run.rs`, `crates/rumi-mesh-inhouse/src/lib.rs`, `crates/rumi-mesh-inhouse/README.md`, `agent_docs/knowledge/11-quirks.md` | `run::tests::{a_mesh_round_trips_through_its_files, a_run_without_tags_is_io_naming_it, tags_that_disagree_with_the_mesh_are_failed, open_mesh_refuses_what_read_run_returns}` (the last: a run edited so one tet is inverted) | [#2719], [#2720] |
| [#646] reuse | `inspect` validates the mesh once: `rumi_mesh_gmsh::read_run(run_dir)` is `open_mesh` without its `validate` (`open_mesh` becomes `read_run` then validate, contract unchanged); `inspect` opens a Gmsh run with `read_run` and stays `invalid_mesh` when `rumi_validate::inspect`'s report is not a pass, no check ran, or not every `Check::ALL` ran, as `open_mesh` refuses today | split `open_mesh` at its `validate` because `run_static_with` and phos-core keep `open_mesh`'s validated contract while `inspect` validates through `rumi_validate::inspect` anyway; considered `inspect_with(&mesh, report)` in `rumi-validate` (the issue's other fix: a second crate's API, and `open_mesh` would still have to hand its report out) | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mcp/src/tools.rs` | `rumi-mesh-gmsh` `tests::read_run_skips_validation` (a two_slab run edited to fail one check: `open_mesh` is `InvalidMesh`, `read_run` is Ok); `rumi-mcp` `inspect_of_an_invalid_run_is_invalid_mesh`; `inspect_writes_report_and_cells` green unchanged |  |
| [#2722] | `inspect` reads an in-house mesh run: one helper `read_mesh_run(&Run)` matches the mesh run's manifest tool (`gmsh` → `rumi_mesh_gmsh::read_run`, `inhouse` → `rumi_mesh_inhouse::read_run`, any other → `run_not_found` naming both), and `inspect` uses it with [#646]'s invalid rule. `rumi inspect i.json --runs runs` on an in-house mesh run prints the inspect run id, then `no violation ...`. Docs in the same commit: spec E8-01's `inspect` row, `mesh_run_id` and the `mesher` line's `inspect` clause; guide step 2's "(a Gmsh run only ...)" clause; `InspectRequest.mesh_run_id`'s schema doc (`tools.rs:163`); `crates/rumi-mcp/README.md` on `inspect`; the "`inspect` of an in-house run is a Non-goal" doc line of `inhouse_mesh_of_the_hex_prism` (`tests/tools.rs:469`) | one helper on the manifest's tool because the manifest already names the mesher and M2's `structural_static` takes the same match; considered `existing_run` taking a list of accepted tools (a second source of truth beside the match, and the match repeated in M2) and a `Mesher` trait (`README.md`: a trait is added when a caller needs one) | `crates/rumi-mcp/src/tools.rs`, `agent_docs/specs/E8-01-mcp-tools.md` (its `inspect` row and its Checkers line, CRs [#2732], [#2733]), `docs/agent-guide.md`, `crates/rumi-mcp/README.md` | `tools::tests::read_mesh_run_refuses_another_tool`; `inspect_of_an_invalid_inhouse_run_is_invalid_mesh`; `inspect_of_an_inhouse_run` passes with `--ignored`; `inspect_of_a_thermal_run_is_run_not_found` and `contract.rs` green unchanged | [#2721], [#646], [#2737] |
| [#2734] | `crates/rumi-mesh-gmsh/README.md` lists `read_run` beside `open_mesh` (CR [#2731], stale doc from [#646]): the same read and errors, no validation, for a caller that validates itself; `open_mesh` is `read_run` then `rumi-validate` | forced ([#646] added `read_run`; `CLAUDE.md`: a crate's README is updated in the item that changes it) | `crates/rumi-mesh-gmsh/README.md` | none (docs) |  |
| [#2737] | O2's assertion reads the report's first line ending in `no violation` (CR [#2735]): `inspect_of_an_inhouse_run`'s `report.starts_with("no violation")` misstates O2, since `rumi_validate`'s Display writes `ran <checks>; no violation` | forced (CR [#2735], the user's accept on [#2736]) | `crates/rumi-mcp/tests/tools.rs` | `inspect_of_an_inhouse_run` still compiles and stays ignored until [#2724] |  |
| [#2742] | `inspect` of a damaged in-house run is `io` (CR [#2738], review M1 round 1): `core_error` maps `Failed` `run` to `io`, not `internal` | map `run` to `io` in `core_error` because spec E8-01's `io` row already reads "any other file error" and a corrupt `mesh.msh` is `io`; considered `read_run` returning `what: "io"` (changes [#2721]'s contract) | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/tests/tools.rs` | `inspect_of_an_inhouse_run_with_mismatched_tags_is_io` |  |
| [#2740] | `crates/rumi-mesh/README.md` lists `read_vtk` (review M1 round 1, finding 3) | forced ([#2720] added it; `CLAUDE.md`: README updated with key types) | `crates/rumi-mesh/README.md` | none (docs) |  |
| [#2741] | `structural_static`'s comment at `tools.rs:644` drops ", as `inspect` requires" (review M1 round 1, finding 4) | forced (false since [#2722]) | `crates/rumi-mcp/src/tools.rs` | none (comment) |  |
| [#2744] | Spec E8-01's `io` row lists `Error::Failed` `run` (in-house) (CR [#2743], review M1 round 2) | forced ([#2742] maps `run` to `io`; the in-house read path's spec lines are approved with the plan) | `agent_docs/specs/E8-01-mcp-tools.md` | none (docs) |  |
| [#2723] | ADR-0055, `proposed`: the test this row changes (`structural_on_an_inhouse_run_is_run_not_found`, removed; its case held by O3 and `structural_on_an_inhouse_run_solves`), with its `dev_docs/adr/` symlink and `zensical.toml` nav line; its escalation asks for the decision and the `tests-changed-approved` label on the PR together | forced (ADR-0011; `workflow.md`, Docs: the symlink and nav line) | `agent_docs/adr/0055-al-test-change.md`, `dev_docs/adr/0055-al-test-change.md`, `zensical.toml` | the user's decision on its escalation and the label on the PR |  |
| [#2724] | Unskip O1 and O2 | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-mesh-inhouse/tests/run.rs`, `crates/rumi-mcp/tests/tools.rs` | O1, O2 green | all above |

### M2: `structural_static` on an in-house run ✅ done 2026-12-02 GitHub: `P2718 M2: Structural on the in-house mesh`

Demo: `cargo test -p rumi-cli --test session bar_session_inhouse`: the guide's four steps on `bar.step` in-house with
an empty `PATH`, `nodal.json`'s u = αΔT·x at every node. By hand: `rumi thermal_steady t.json --runs runs` with
`{"mesh": {"step_path": "fixtures/step/hex_prism.step", "size_mm": 5.0, "mesher": "inhouse"}, "fixed": [{"axis": "z", "at_mm": 0.0, "t_k": 300.0}, {"axis": "z", "at_mm": 10.0, "t_k": 400.0}], "conductivity_w_per_m_k": {"hex_prism": 1.0}}`, then `rumi structural_static s.json --runs runs` with `{"thermal_run_id": "<that id>", "t_ref_k": 293.15, "materials": {"hex_prism": {"e_pa": 69e9, "nu": 0.33, "alpha_per_k": 2.3e-5}}, "mounts": [{"face": "brep:0", "u_mm": [0.0, 0.0, 0.0]}]}` prints one 64-hex line. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2725] | O3 acceptance test, skipped: `bar_session_inhouse` runs `mesh`, `inspect`, `thermal_steady`, `structural_static` over `tests/bar-inhouse/`, each `rumi` spawned with `PATH` set to an empty scratch directory | the empty `PATH` because rumi reaches Gmsh only through `python3` (Constraints), so no Gmsh can be found and no filter is needed; considered stripping entries that hold a `gmsh` executable (a system `python3` with the module survives it) | `crates/rumi-cli/tests/session.rs`, `crates/rumi-cli/tests/bar-inhouse/{mesh,thermal_steady,structural_static}.json` | `session::bar_session_inhouse`, `#[ignore = "#2725: ..."]`; `bar_session` unchanged |  |
| [#2726] | `rumi_structural::run_static_on_mesh(mesh: &VolumeMesh, thermal_run: &RunId, input: &StaticInput, runs_root: &Path) -> Result<RunId, Error>`: `run_static_with`'s body after it opens the mesh, unchanged; `run_static_with` becomes `open_mesh` then `run_static_on_mesh`, its runs and refusals unchanged. README lists it | the mirror of AK's `rumi_thermal::run_steady_on_mesh` because the caller opens the mesh by its mesher and `rumi-structural` gains no reader and no dependency (the row; `README.md`'s layers); considered `rumi-structural` depending on `rumi-mesh-inhouse` and matching on the manifest itself (a new edge in the layer diagram for one match) | `crates/rumi-structural/src/lib.rs`, `crates/rumi-structural/README.md` | `crates/rumi-structural/tests/on_mesh.rs::run_static_on_mesh_is_run_static_with` (oracle: `metamorphic` the two-slab Gmsh mesh through either entry gives the same run id and byte-equal `nodal.json`) |  |
| [#2727] | `structural_static` on an in-house thermal run: the mesh run must exist (`run_not_found` "no run" as today); `read_mesh_run`'s match picks `gmsh` → `run_static_with` as today, `inhouse` → `rumi_mesh_inhouse::open_mesh` (validated: `invalid_mesh` otherwise) then `run_static_on_mesh`; a mount naming `gmsh:<id>` on an in-house mesh is `unknown_face` listing the `brep:` tags (`mount::resolve`, as today). `structural_on_an_inhouse_run_is_run_not_found` removed under the ADR. Docs in the same commit: `StructuralRequest.thermal_run_id`'s schema doc and the comment at `tools.rs:616`; spec E8-01's `thermal_run_id`, the `mesher` line's `structural_static` clause and the `run_not_found` row's "is not a Gmsh run" clause; guide step 4's clause, the `run_not_found` remedy "run `thermal_steady` with `mesher: gmsh`", and where region keys come from (the `mesh` result's `regions`, or `unknown_region`'s list; in-house, the STEP product name) | the same manifest match as `inspect` because the mesh run's manifest names the mesher; considered re-meshing from the mesh run's `input.step` and `params.json` (needs `mesh_solids` deterministic, untested; the kill row's alternative) | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/tests/tools.rs`, `agent_docs/specs/E8-01-mcp-tools.md`, `docs/agent-guide.md` | `tools::structural_on_an_inhouse_run_solves` (materials and conductivity keyed from the `mesh` call's `result["regions"]`, a `brep:0` face mount, `nodal.json` one entry per node, upstream the thermal run), `inhouse_structural_gmsh_face_is_unknown_face`, `structural_on_an_invalid_inhouse_run_is_invalid_mesh` (one tet's nodes swapped in `mesh.vtk`); `structural_on_a_missing_mesh_run_is_run_not_found` and `contract.rs` green unchanged | the label on the PR ([#2723]), [#2726], [#2722] |
| [#2728] | `README.md`'s swappable-backends rule loses "Not yet met: `structural_static` and `inspect` read Gmsh runs only." and nothing else; `crates/rumi-mcp/README.md` says `structural_static` reads either mesher's thermal run | forced (the row's exit: the rule reads met; its wording is the user's, CR [#2662] rejected) | `README.md`, `crates/rumi-mcp/README.md` | none (docs) | [#2727] |
| [#2762] | The mount face docs name the in-house `brep:` forms (CR [#2756], review M2 round 1): `FaceMountDto.face` takes the convection DTO's two-mesher wording (a `gmsh:<id>` mount in-house is `unknown_face`); `Mount::Face`'s doc and the `rumi-structural` README add `brep:<i>`, `brep:<k>:<i>` or a face's own tag; `thermal_run_id`'s doc names the three `brep:` forms | the convection DTO's wording because it already states both meshers' faces in the same file; considered a shared doc constant (rustdoc and schemars take literals) | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-structural/src/lib.rs`, `crates/rumi-structural/README.md` | none (docs); `contract.rs` green unchanged |  |
| [#2763] | Spec E8-01's `structural_static` Wraps cell names the in-house path (CR [#2757], review M2 round 1) | forced ([#2727]; the spec's in-house lines are approved with the plan, as for [#2743]) | `agent_docs/specs/E8-01-mcp-tools.md` | none (docs) |  |
| [#2758] | One mesher list in `rumi-mcp` (review M2 round 1, finding 3): `enum Mesher` and `mesher_of(run, field)`, matched by `read_mesh_run` and `structural_static`; kinds and detail prefixes unchanged | one enum from the manifest's tool because [#2722] chose one match for both tools; considered a validate flag on `read_mesh_run` (mixes `inspect`'s unvalidated read with the solver's validated one) | `crates/rumi-mcp/src/tools.rs` | `tools::tests::mesher_of_refuses_another_tool`; `read_mesh_run_refuses_another_tool` green unchanged | [#2762] |
| [#2759] | `ExportFile.faces`' doc names the in-house `brep:` tags (review M2 round 1, finding 4) | forced (in-house runs write `brep:` tags to `export.json`) | `crates/rumi-mesh/src/export.rs`, `crates/rumi-mesh/schema/export.schema.json` (its `faces` description, CR [#2764]) | none (docs); `committed_schema_matches_type` green |  |
| [#2760] | `session.rs` has one `rumi` command builder with an optional `PATH` (review M2 round 1, finding 5); no assertion changes | one builder because the closure differs from the helpers only by `PATH`; considered keeping the closure (27 lines repeating the helpers) | `crates/rumi-cli/tests/session.rs` | `bar_session`, `bar_session_inhouse` green unchanged |  |
| [#2729] | Unskip O3 | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-cli/tests/session.rs` | O3 green with an empty `PATH` | all above |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| `mesh_solids` is not deterministic, so a `mesh` call between `thermal_steady` and `structural_static` rewrites the mesh run under a thermal run solved on another mesh | a solve on mismatched node ids, unrefused (a refusal is a new kind: the row says none) | the guide's order (mesh, inspect, thermal, structural) never re-meshes after thermal; a check of `nodal.json`'s `xyz_mm` against the mesh, or a mesh hash in the thermal run, is a later row if a case appears |
| The run format is wrong (regions or `brep:` tags lost after one CR) | kill row AL | Course check at M1; the kill row's alternatives (MSH 4.1, re-meshing) |
| The roller planes x = 0 and y = 0 miss the in-house bar's `brep:` faces, or the solve misses 1e-8 mm | O3 red in M2 | z planes already select on the in-house bar (Constraints); the switch signal names a tolerance change |
| The ADR's escalation waits on the user | M2's `structural_static` item waits | ADR item in M1, so the answer and label can arrive while M1's other items run |
| `rumi-structural` needs a breaking change to `run_static_with` | phos-core and phos follow-ups; kill row AL | `run_static_on_mesh` is additive and `run_static_with` keeps its signature and runs |
| Docs go stale (AK ran 79 items against 21, mostly review CRs and stale docs) | review rounds | each behaviour item changes its docs in the same commit; the four-times kill clause stands |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-12-01 headless: scope as the row's notes give it, two milestones, 12 items; [#646] absorbed, [#645], [#740], [#2651], [#2652], [#94], [#226] and [#563] related (row: Choose, add or reorder rows).
- 2026-12-01 headless: spec E8-01's lines, `README.md`'s "Not yet met" sentence and the additive APIs listed as Core changes approved with the plan, the row's "by CR" (row: Choose, add or reorder rows).
- 2026-12-01 headless: plan critic (fable) applied: validated `open_mesh` and unvalidated `read_run` in both meshers (finding 1); an empty `PATH` for O3 (2); `#646` before the in-house `inspect` arm, with the no-check rule (4); the `structural_static` item waits on the label, not the ADR (5); region keys from the `mesh` result in a test (6); a second switch signal for M2 (7); the `rumi-structural` Gmsh link as a Non-goal (8); docs folded into their behaviour items, three items fewer (9); `read_vtk` in `rumi-mesh` beside the writer (10); the run format and write order in Decisions (11); O1's size and lone copy (12); M2's demo requests (13); one `read_mesh_run` helper instead of a tools list (15) (row: Choose, add or reorder rows).
- 2026-12-01 headless: plan critic rejected in part: finding 3's new refusal for a mismatched `nodal.json` dropped instead of given a kind, because the row says "no new refusal" and the guide's order never re-meshes after thermal (Risks); finding 7's pre-approval spike not run, because the thermal run already selected the z planes on the in-house bar and M2's switch signal names the failure (row: Choose, add or reorder rows).
- 2026-12-01 headless: no contested Approach cell left: finding 14's `to_bits` file is ruled out by the viewer's `mesh.vtk` and finding 10 taken; finding 15 taken (row: Choose, add or reorder rows).
- 2026-12-01 headless: stale-doc CRs from [#646] accepted: [#2731] becomes work item [#2734] (`rumi-mesh-gmsh` README); [#2732] and [#2733] (spec E8-01's `inspect` row and its Checkers line) folded into [#2722], under the spec change the plan already approves (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-01 headless: ADR-0055 written ([#2723]); its decision and the `tests-changed-approved` label are asked at M1's end, in the milestone-end escalation (M1 exercised a `proposed` ADR), not in an escalation of their own now, which would block the plan and M1's other items; [#2727] still waits on the label (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-01 [#2736] (user): accept
- 2026-12-01 CR [#2735] (user, [#2736]): accept. Work item [#2737] fixes O2's first-line assertion; [#2722] runs after it.
- 2026-12-01 headless: review M1 round 1: CR [#2738] (`inspect` of a damaged in-house run is `internal`) accepted as [#2742]; CR [#2739] (`README.md`'s "Not yet met" names `inspect`) rejected, because the plan approves removing the whole sentence in [#2728], and the PR merges only after it (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-01 headless: backlog [#2740] into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-01 headless: backlog [#2741] into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-01 headless: review M1 round 2: CR [#2743] (spec E8-01's `io` row omits `Failed` `run`) accepted as [#2744], under the spec change the plan approves, as for [#2732] and [#2733] (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-02 [#2745] (user): go
- 2026-12-02 course check M1 planned (user, [#2745]): go. M1 accepted as built, with ADR-0055 (Verdict added); M2 starts as planned.
- 2026-12-02 [#2755] (user): labelled
- 2026-12-02 headless: review M2 round 1: CR [#2756] (mount face docs miss the in-house `brep:` forms) accepted as [#2762]; CR [#2757] (spec E8-01's `structural_static` Wraps cell) accepted as [#2763], under the spec change the plan approves (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-02 headless: backlog [#2758] into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-02 headless: backlog [#2759] into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-02 headless: backlog [#2760] into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-02 headless: backlog [#2761] fixed in the plan file: [#2726]'s oracle names the two-slab mesh its test uses (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-02 headless: CR [#2764] accepted: [#2759]'s Files add `export.schema.json`, whose `faces` description `committed_schema_matches_type` ties to the doc comment; description only, the format unchanged, so no phos-core follow-up (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-02 headless: review M2 round 2: 0 blocking, nothing pulled in; its backlog finding (ADR-0018's `faces` row) filed as [#2765], left to the user because an ADR is theirs (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-02 headless: M2 accepted: O3's oracle is `closed-form` (u = αΔT·x), machine-checked by `bar_session_inhouse`, and M2 exercised no `proposed` ADR (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-12-02 headless: `CLAUDE.md` commands re-verified on 6e3fa3a8: `scripts/setup.sh` (all ok), `scripts/check.sh` (green, through `scripts/push.sh`), `scripts/check.sh --fast` (green), `rumi tools` (lists `mesh`, `inspect`, `thermal_steady`, `structural_static`), `rumi-mcp-mesh`, `rumi-mcp-thermal`, `rumi-mcp-structural` binaries present
- 2026-12-02 headless: Status done; roadmap row AL done (row: not listed; Plan end)
- 2026-12-02 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts)

[#226]: https://github.com/ELEOptics/rumi/issues/226
[#2470]: https://github.com/ELEOptics/rumi/issues/2470
[#2492]: https://github.com/ELEOptics/rumi/issues/2492
[#2651]: https://github.com/ELEOptics/rumi/issues/2651
[#2652]: https://github.com/ELEOptics/rumi/issues/2652
[#2662]: https://github.com/ELEOptics/rumi/issues/2662
[#2663]: https://github.com/ELEOptics/rumi/issues/2663
[#2664]: https://github.com/ELEOptics/rumi/issues/2664
[#2718]: https://github.com/ELEOptics/rumi/issues/2718
[#2719]: https://github.com/ELEOptics/rumi/issues/2719
[#2720]: https://github.com/ELEOptics/rumi/issues/2720
[#2721]: https://github.com/ELEOptics/rumi/issues/2721
[#2722]: https://github.com/ELEOptics/rumi/issues/2722
[#2723]: https://github.com/ELEOptics/rumi/issues/2723
[#2724]: https://github.com/ELEOptics/rumi/issues/2724
[#2725]: https://github.com/ELEOptics/rumi/issues/2725
[#2726]: https://github.com/ELEOptics/rumi/issues/2726
[#2727]: https://github.com/ELEOptics/rumi/issues/2727
[#2728]: https://github.com/ELEOptics/rumi/issues/2728
[#2729]: https://github.com/ELEOptics/rumi/issues/2729
[#2731]: https://github.com/ELEOptics/rumi/issues/2731
[#2732]: https://github.com/ELEOptics/rumi/issues/2732
[#2733]: https://github.com/ELEOptics/rumi/issues/2733
[#2734]: https://github.com/ELEOptics/rumi/issues/2734
[#2735]: https://github.com/ELEOptics/rumi/issues/2735
[#2736]: https://github.com/ELEOptics/rumi/issues/2736
[#2737]: https://github.com/ELEOptics/rumi/issues/2737
[#2738]: https://github.com/ELEOptics/rumi/issues/2738
[#2739]: https://github.com/ELEOptics/rumi/issues/2739
[#2740]: https://github.com/ELEOptics/rumi/issues/2740
[#2741]: https://github.com/ELEOptics/rumi/issues/2741
[#2742]: https://github.com/ELEOptics/rumi/issues/2742
[#2743]: https://github.com/ELEOptics/rumi/issues/2743
[#2744]: https://github.com/ELEOptics/rumi/issues/2744
[#2745]: https://github.com/ELEOptics/rumi/issues/2745
[#2755]: https://github.com/ELEOptics/rumi/issues/2755
[#563]: https://github.com/ELEOptics/rumi/issues/563
[#645]: https://github.com/ELEOptics/rumi/issues/645
[#646]: https://github.com/ELEOptics/rumi/issues/646
[#740]: https://github.com/ELEOptics/rumi/issues/740
[#94]: https://github.com/ELEOptics/rumi/issues/94
[#2756]: https://github.com/ELEOptics/rumi/issues/2756
[#2757]: https://github.com/ELEOptics/rumi/issues/2757
[#2758]: https://github.com/ELEOptics/rumi/issues/2758
[#2759]: https://github.com/ELEOptics/rumi/issues/2759
[#2760]: https://github.com/ELEOptics/rumi/issues/2760
[#2761]: https://github.com/ELEOptics/rumi/issues/2761
[#2762]: https://github.com/ELEOptics/rumi/issues/2762
[#2763]: https://github.com/ELEOptics/rumi/issues/2763
[#2764]: https://github.com/ELEOptics/rumi/issues/2764
[#2765]: https://github.com/ELEOptics/rumi/issues/2765
