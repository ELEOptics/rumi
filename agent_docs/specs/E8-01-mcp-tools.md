# E8-01 ([#574]): MCP tools, requests, errors, jobs and CLI

- Status: approved 2026-10-13 ([#589]). Amended by plan [#2794] ([#2797]; approved 2026-12-03 by the user on [#2817]): the `hit`
  field of the `mesh` and `inspect` results, the `stale_run` kind, `RegionName` and `Names` in the kind table ([#740]),
  `Summary` ([#867]), and the run-reuse sentences of Outputs and Out of scope; spec E2-04 holds the rule.
  Amended by roadmap row `export-fields` (2026-12-07; ADR-0062; approved by the user 2026-12-08): the
  `export` field of `thermal_steady` and `structural_static`.
  Amended by roadmap row `loads-by-face` (2026-12-07): the `fixed_faces`, `flux`, `power` and `heat_source` fields
  of `thermal_steady` and the `pressure` and `gravity` fields of `structural_static`, each optional; no new error kind.
  Amended by roadmap row `materials-2` (2026-12-07; ADR-0065; approved by the user
  2026-12-08): the `general_materials` field of `structural_static` and the
  `conductivity_tensors` field of `thermal_steady`, each optional; no new error kind.
  Amended by roadmap row `own-meshers` (2026-12-07; spec E4-18 and ADR-0063, ADR-0064; approved by the user
  2026-12-08): the `parts` field of `mesh` (section "`parts`" below).
  Amended by roadmap row `interface-layers` (2026-12-07; ADR-0067; approved by the user
  2026-12-08): the `joints` field of `thermal_steady` and the `bonds` field of
  `structural_static`, each optional; no new error kind (section "Interface layers" at the end).
  Amended by plan [#3194] (spec E5-06 item 6): the `time_s` field of `structural_static` and its three time errors,
  all `invalid_request`; no new error kind.
  Amended by plan [#3304] (ADR-0079; CR #3345): the `pretension` field of `structural_static`, optional; its refusals
  are `invalid_request`; no new error kind.
  Amended by roadmap row `modal` (R16, 2026-12-07; ADR-0066; approved by the user
  2026-12-08): a ninth tool, `modal`, on `rumi-mcp-structural`, with its request fields, the
  unit suffixes `_hz` and `_m2_per_s4_per_hz`, and its rows in the error kinds `invalid_request` and
  `solve_failed`; no new error kind, and no existing tool, field or run id changes.
  Amended by plan [#3128] (row AS; spec E5-06 item 4, approved with the plan 2026-12-10): a tenth tool,
  `thermal_transient`, on `rumi-mcp-thermal`, with its request fields, the unit suffix `_s` and its rows in the
  error kinds `invalid_request` and `unknown_region`; no new error kind, and no existing tool, field or run id changes.
  Amended by roadmap row `step-faces` (2026-12-07; spec E3-09 v2, `E3-09-step-faces-by-value.md`; approved by the
  user 2026-12-08): the `faces` field of `mesh` (section "`faces`" below);
  no new error kind.
  Amended by branch `engines/followups` (2026-12-08; decided by the user that day, in the decisions interview on PR
  [#3039]): `structural_static`'s `nodal_stress` deprecated in favour of `export: "regions"`
  (ADR-0062); no field, value, error kind or run id changes.
  Amended by branch `engines/followups` (2026-12-08; ADR-0068, accepted by the user; this text is proposed with the
  lane for the user's approval): `order: quadratic` with `mesher: inhouse` and a `step_path` of one solid is Tet10;
  of more than one solid it stays `not_implemented`; no new field or error kind, and a linear run keeps its id.
  Amended by branch `engines/bonded-parts` (2026-12-08; ADR-0070, accepted by the user): `order: quadratic` with
  `mesher: inhouse` is Tet10 for several parts and for a STEP of several solids; no field or error kind changes.
  Amended by B2 of [#3325] ([#3363]; the user's "Approve as written" for the spec text and "Approve all three" for departures 1 to 3, 2026-12-16, relayed by the director on #3363): the `chord_mm` and `chord_by_tag` fields of `mesh`, each optional; no
  new error kind.
  Amended by ADR-0097 (2026-12-26; the user's "Refuse it"): `order` is a required field of a mesh request, where it was optional
  and defaulted to `linear`. No new error kind, and a request that names its order keeps its run id.
  Amended by ADR-0099 (2026-12-26): a Tet10 mesh from Gmsh with an element folded for a displacement is `invalid_mesh` at the mesh step,
  one folded only for frequencies or the stress at the nodes has a `warnings` text, and `structural_static` and `modal` refuse as
  `invalid_mesh`, before they solve, what they would read folded. `inspect` refuses the first, and its `report` holds the `warnings` text of
  the second. A failed stress or reaction is `solve_failed`, and a structural run that can't open its Gmsh mesh run has the kind `mesh` gives
  that failure; both were `internal`. No new error kind and no run id changes.
  Amended by ADR-0100 (2026-12-26; the user's "Repair them"): the mesh step repairs a Tet10 mesh that Gmsh folds, and the run keeps a text
  that says how many nodes moved, which faces they left and by about how much. `mesh`, `thermal_steady` and `thermal_transient` give what
  their mesh run warns of as `warnings`, and `inspect` in its `report`. ADR-0099's refusal and warning are left for a mesh run from before
  that. A thermal run whose mesh run was made again with a repair since is `stale_run` (E2-04). No new error kind and no run id changes.
  Amended by ADR-0101 (2026-12-26): a mesh from Gmsh that lies far off the part's round faces, after a repair if there was one, or that could not
  be compared with the part, has a text too, in the same places. No new error kind and no run id changes.
  Amended by CR [#3520] (row `settings`; the user asked for the settings on 2026-12-26 and approved the sentences on 2026-12-27): the *setting* fields of `mesh`, and `within_mm` of a point mount, each optional. No new error kind, and a request
  with none keeps its run id.
  Amended by CR [#3541] (row `settings`; the user asked for the settings on 2026-12-26 and approved the sentences on 2026-12-30): `max_nodes` and
  `max_face_points` of `mesh`, each optional. No new error kind, and a request with none keeps its run id.
  Amended by CR [#3550] (row `settings`; the user approved the sentences on 2026-12-30): `max_modes` of `modal`, optional. No new error kind, and a
  request without it keeps its run id.
  Amended by CR [#3565] (row `settings`; the user asked for the settings on 2026-12-26 and approved the sentences on 2026-12-30): `max_cpu_s` with the error kind
  `cpu_limit`, and `--max-jobs` of the servers, each optional.
  Amended by CR [#3597] (row `settings`; the user approved the sentences on 2026-12-31): `min_size_mm` has a default with `elements_per_turn`. No new error
  kind. A request with `elements_per_turn` and no `min_size_mm` gets another run id; every other request keeps its own.
  Amended by CR [#3596] (row `settings`; the user approved the sentences on 2026-12-31): `cancel` stops a running job, and each job runs in a process of its
  own. No new error kind and no run id changes.
  Amended by CR [#3636] (row `settings`; the user approved the sentences on 2026-12-31): `mode_residual` of `modal`, optional. No new error kind, and a
  request without it keeps its run id.
  Amended by CR [#3630] (row `settings`; the user approved the sentences on 2026-12-31): `max_find_steps_per_tet`, `max_place_steps_per_tet` and
  `max_put_backs` of `mesh`, each optional. No new error kind, and a request with none keeps its run id.
  Amended by CR [#3662] (ADR-0108; the user approved the sentence on 2026-12-31): which modes `modal` takes by their own scale (`mode_residual`). No new error kind, and no run id changes.
  Amended by CR [#3689] (row `settings`; the user approved the sentences on 2027-01-01): `max_stalled_rounds` of `mesh`, optional. No new error kind, and a request without it keeps its run id.
- Source: Model Context Protocol, tools over stdio (`rmcp` 3.5.1, JSON Schema 2020-12 input schemas via `rmcp::schemars`); ADR-0008, ADR-0009, ADR-0010; plan `agent_docs/plans/572-agents.md`
- Crate: `rumi-mcp` (tool table, request types, servers), `rumi-cli` (binary `rumi`), `rumi-jobs` (job table). Public entry points: `rumi_mcp::tools()` (the table), `rumi_mcp::call(tool, request_json, runs_root) -> Result<ToolOutput, ToolError>`, `rumi_mcp::one_call()` (Processor time), `rumi_jobs::JobTable::{submit, status, result, cancel, at_most, waiting}`

## Purpose

Fix the contract an agent or a human sees: eight tool names (nine from row `modal`, ten from row `thermal-transient`), one JSON request per tool with units in field
names, a fixed set of error kinds, the job lifecycle for long calls, and the `rumi` command line that takes
the same JSON. The tools wrap the typed core functions (`mesh_step_spec`, `run_steady_meshed`,
`run_static`, `inspect_mesh`) and add no numerics. Every result is a `rumi-jobs` run (ADR-0010).

## Inputs and preconditions

- Request: one JSON object per tool, parsed with `serde` into a DTO in `rumi-mcp` that converts to the core
  types (no core type gains a derive). Unknown fields are an error (`deny_unknown_fields`). All numbers are
  finite `f64`; the unit is the field-name suffix (`_mm`, `_k`, `_pa`, `_w_per_m_k`, `_w_per_m2_k`,
  `_w_per_m3`, `_n_per_m3`, `_per_k`, and from row `loads-by-face` `_w_per_m2`, `_w`, `_m_per_s2`,
  `_kg_per_m3`, from row `thermal-transient` `_s` (time in seconds) and `_j_per_kg_k`, and from row `modal` `_hz` and `_m2_per_s4_per_hz`, an acceleration spectral density in
  (m/s²)²/Hz). Internal units are `CONVENTIONS.md`'s (mm, K, Pa); the suffix says
  which, so no conversion happens at the boundary.
- Paths in a request (`step_path`) are read relative to the process's working directory.
- The runs root is a directory: `--runs <dir>` for `rumi` and for each server (default `runs`), created if
  missing. Not a request field, so one request file gives one run id wherever it is run.
- `python3` with `gmsh` `GMSH_VERSION` on `PATH` for `mesh`, `thermal_steady` and `thermal_transient` (they mesh) with `mesher: gmsh`, and nothing else; `mesher: inhouse` needs no Gmsh.

### Tools

Disciplines (each synchronous: it returns when the run is written):

| Tool | Server | Wraps | Result |
| -- | -- | -- | -- |
| `mesh` | `rumi-mcp-mesh` | `rumi_mesh_gmsh::mesh_step_spec` (`mesher: gmsh`) or `rumi_mesh_inhouse::mesh_step` (`inhouse`, a `step_path`) or `rumi_mesh_inhouse::mesh_parts_run` (`inhouse`, `parts`; row `own-meshers`) | `run_id` of the mesh run; `hit` (true when the run was reused, spec E2-04); `nodes`, `tets`, `regions` (names), `faces` (boundary tags, triangle and quad); with `hex_solids` (plan [#3390]), the `hex-lenses` run's, plus `hexes`, `wedges` and `ties`; `warnings`, a list of texts, only for a run with something to warn of; a reused run repeats them, and each is also a line `warning: <text>` on stderr, where, with `hex_solids`, the sentence that says a Gmsh text is of the mesh before the lenses were replaced is a line of its own, one per call. For either mesher: a worst dihedral angle under `warn_angle_deg` (15 degrees when not given), with the angle, how many elements are under it, the worst one's region and place (with `hex_solids`, only the tets are measured and counted), and what to do. For a Gmsh run also: the nodes that the repair of a folded mesh moved (ADR-0100); with `hex_solids`, those of the Gmsh mesh before the lenses were replaced, and the text says so; and that the mesh lies far off the part or was not compared with it (ADR-0101), which with `hex_solids` is of the mixed mesh. For an in-house run also (E4-09, Run; CR [#3432], CR [#3508]): its file's gaps over the chord, a thin-wall cap it was meshed without, a face left farther than its chord from the true surface, an improvement pass stopped at its node limit, and surface triangles under the `min_angle_deg` asked for |
| `inspect` | `rumi-mcp-mesh` | `rumi_validate::inspect` over the unvalidated `read_run` of the mesh run's mesher (`rumi_mesh_gmsh` or `rumi_mesh_inhouse`) | `run_id` of an inspect run (upstream: the mesh run); `hit`; `report` text, with a line `warning: <text>` for each text a Gmsh mesh run keeps (ADR-0100, ADR-0101), and, for a run that keeps none, when a Tet10 element is folded where frequencies or the stress at the nodes read it (ADR-0099) |
| `thermal_steady` | `rumi-mcp-thermal` | `rumi_thermal::run_steady_meshed` (its `_exporting` form, which takes the loads by face; `mesher: gmsh`); with `mesher: inhouse`, `rumi_mesh_inhouse::mesh_step` (or `mesh_parts_run` for `parts`) then `rumi_thermal::run_steady_on_mesh` (its `_exporting` form, which takes the same loads by face); from row `materials-2` both through their `_general` form, which takes `conductivity_tensors` and is the `_exporting` form when there is none | `run_id` of the thermal run (upstream: its mesh run); `warnings`, a list of texts, only when that mesh run has something to warn of (ADR-0100, ADR-0101) |
| `thermal_transient` (row `thermal-transient`) | `rumi-mcp-thermal` | `rumi_thermal::TransientRunInput::check`, then `rumi_thermal::run_transient_meshed` (`mesher: gmsh`); with `mesher: inhouse`, `rumi_mesh_inhouse::mesh_step` (or `mesh_parts_run`) then `rumi_thermal::run_transient_on_mesh` | `run_id` of the transient run (tool `rumi-thermal-transient`, upstream: its mesh run; spec E5-06 item 5); `warnings` as for `thermal_steady` |
| `structural_static` | `rumi-mcp-structural` | `rumi_structural::run_static` with its `StaticOptions` (ADR-0074): `pressure` and `gravity`, `general` from row `materials-2`, `bonds` from row `interface-layers`, with an in-house mesh run, the mesh `rumi_mesh_inhouse::open_mesh` opened, and, with a `hex-lenses` run, that run's mesh and ties | `run_id` of the structural run (upstream: the thermal run); `mounts` when a mount has `within_mm` (Request fields, `mounts`) |
| `modal` (row `modal`) | `rumi-mcp-structural` | `rumi_structural::run_modal_at_most` on the mesh run's mesh (`rumi_mesh_gmsh::open_mesh` or `rumi_mesh_inhouse::open_mesh`), which with a Gmsh mesh run and no `max_modes` is `rumi_structural::run_modal` | `run_id` of the modal run (upstream: the mesh run; tool `rumi-modal`, ADR-0066); `mounts` as for `structural_static` |

A mesh with a *setting* (Request fields) is made by the form of the call above that takes it: `rumi_mesh_gmsh::mesh_step_set`,
`rumi_mesh_inhouse::mesh_step_set` or `mesh_parts_run_set`. With `elements_per_turn`, `min_size_mm` or `max_nodes`, the thermal tools make the Gmsh mesh first
and then solve on it, as they do with `mesher: inhouse`.

Long calls (each server has all four, over its own tools):

| Tool | Request | Result |
| -- | -- | -- |
| `submit` | `{"tool": "<discipline tool>", "request": {...}}` | `{"job_id": "<id>"}` at once; a tool this server does not have is `unknown_tool` |
| `status` | `{"job_id": "<id>"}` | `{"job_id", "state"}`, plus `"waiting": true` while a `running` job waits for its turn (`--max-jobs`), plus `run_id` when `done`, plus `error` (`{"kind","detail"}`) when `failed` |
| `result` | `{"job_id": "<id>"}` | the discipline tool's result when `done`; `job_not_done` while `running`; the job's error when `failed`; `job_cancelled` when `cancelled` |
| `cancel` | `{"job_id": "<id>"}` | `{"job_id", "state"}` after the call, plus `"runs_on": true` when the job is `cancelled` but could not be stopped (Job lifecycle) |

`rumi tools` (CLI only) prints every tool of the table (name, description, JSON schema).

### Request fields

A field marked *setting* is optional. Left out, it has the default named beside it, `params.json` does not have the field, and the request
hashes as it did before the field existed. Given, its value is written to `params.json`, the default included, so it is part of the run
id. A value outside the range is `invalid_request`, and so is a field of the other mesher; both name the field. Two settings are always in an in-house run's
`params.json`, as they were before a request could give them: `min_angle_deg` (20), and `import_tolerance_mm` (0.001) for a STEP. Giving one its default is the same run as leaving it out.

Every tool but `inspect`:

- `max_cpu_s`: a whole number from 1 to 4294967295 (the most the field holds): the most processor time of the call, in seconds (Processor time, below).
  A call that takes more is `cpu_limit`. Default: no limit. It is not a *setting* as above: it is in no run's files and not part of the run id, because it decides whether
  there is a run and never which one. The thermal tools take it beside `mesh`; in it, it is `invalid_request`.

`mesh` (also nested as `mesh` in `thermal_steady`):

- `step_path`: string; give it or `parts` (with row `own-meshers`; exactly one of the two). A `<stem>.faces.json` beside it names faces and a `<stem>.heal.json` drops or cuts solids (`agent_docs/oracles/gmsh.md`). With `mesher: inhouse` neither is read, and a STEP that has one is `invalid_request` (mesh a copy without it).
- `size_mm`: number > 0, the element size at most.
- `order`: required (ADR-0097): `"linear"` (Tet4) or `"quadratic"` (Tet10; with `mesher: inhouse`, a `step_path` or `parts`, of one solid or part or several, is Tet10: ADR-0068, ADR-0070). A request without it, or with `null`, is `invalid_request`, and the `detail` says which to pick: `quadratic` for a displacement, a stress or a frequency, `linear` for a temperature.
- `boolean_tolerance_mm`: optional number > 0, finite; the tolerance of the boolean fragment that bonds the import's solids. Absent, `IMPORT_BOOLEAN` (1 um). It is part of the run id. With `mesher: inhouse` it is `invalid_request` (Gmsh's fragment tolerance; the in-house mesher takes none).
- `chord_mm`: optional number, `mesher: inhouse` only (B2 of [#3325]): the chord of every face in mm, finite, above
  zero and at most `size_mm`. Finer than 0.01 mm is allowed. Absent, B1's max(0.01 mm, 0.001 `size_mm`).
- `chord_by_tag`: optional array of `{"tag", "chord_mm"}`, `mesher: inhouse` only: the chord of a mesh tag's faces,
  each tag once, with the same bounds. Under `gmsh`, either field is `invalid_request`, as are a bad value, a tag given
  twice, and a tag no face of the request has (the mesher's `Failed` `chord`). Both are part of the run id when given;
  a request with neither hashes as before. The thermal tools' nested `mesh` takes them too.
- `warn_angle_deg`: *setting*, a number from 0 to 70 (a regular tet's angle is 70.5 degrees). The result has a warning when an element's
  (with `hex_solids`, a tet's) dihedral angle is under it; 0 turns the warning off. Default 15 (`R6_MIN_DIHEDRAL`). It changes only the warning, so unlike the other settings it is not in
  `params.json` and not part of the run id. In a thermal tool's nested `mesh` it is `invalid_request`, because that tool doesn't check the mesh's angles.
- `import_tolerance_mm`: *setting*, `mesher: inhouse` with a `step_path`, from 1e-9 (`BREP_FLOOR`) to the smallest of `chord_mm`
  (its default when not given) and `chord_by_tag`: how far a point of an edge may lie off its surface, or off a pole or seam of it, and still count as on it, in mm (E3-06, Inputs,
  `tolerance`). Default 0.001 (`IMPORT_BOOLEAN`), which is allowed under a finer chord too. Raising it can help when a STEP file is refused while it is read. Too high a value takes a small
  feature for a point, and the file is refused or meshed differently. It doesn't close gaps, and it doesn't join two solids. With `parts` it is `invalid_request`, because nothing is read.
- `min_angle_deg`: *setting*, `mesher: inhouse`, above 0 and at most 30: the smallest angle the surface triangles aim for (E4-05,
  `Sizing::min_angle`). Default 20. A triangle that can't reach it is kept, and the result warns of it (E4-09, Run); not at 20, given or left out, which is one run. A thermal
  tool's result repeats the warning (ADR-0100). On a face where two parts bond, a triangle under 20 degrees, or under this angle where
  that is smaller, is refused as `invalid_mesh`.
- `surface_angle_rad`: *setting*, `mesher: inhouse`, above 0 and at most 1.5: the largest angle between the surface's normals at two
  corners of one triangle (E4-05, `Params::angle`). It adds triangles where the radius is under about 12 x chord / angle² (1.3 mm at the default angle and a chord of 0.01 mm, 12 mm at 0.1 rad); on larger radii the chord decides. Default 0.3 (`MESH_ANGLE`).
- `growth`: *setting*, `mesher: inhouse`, above 0 and finite: how fast the element size may grow away from the surface, in mm per mm
  (E4-09, `slope`), and along it from a thin wall (E4-05, Thin-wall cap). Default 0.35 (`GRADE_SLOPE`).
- `thin_walls`: *setting*, `mesher: inhouse`: `false`, or `{"size_per_thickness": k, "thinnest_per_size": m}`, each optional (E4-05,
  Thin-wall cap). A wall of thickness `t` gets elements of `k t` where that is under `size_mm` and `t` is at least `m size_mm`. `k` is
  above 0, default 3 (`MESH_THIN_K`); `m` is from 0 to `1 / k`, default 1/30, so a `k` over 30 needs an `m`: without one the request is refused, and the text names `thinnest_per_size` and its upper limit. A `k` or `m` left out of the object is written at its default. `false` meshes every wall at `size_mm`. A mesh made without the cap because it failed under it (E4-09) has a warning, which names the values the request gave.
- `elements_per_turn`: *setting*, `mesher: gmsh`, a whole number of at least 3: how many elements Gmsh aims for around a full circle, so
  a curved face is finer than `size_mm` where 2 pi times its radius over this number is less (`Mesh.MeshSizeFromCurvature`). Default: off. A large number is not refused, up to the 4294967295 that the field holds; the guide says what one costs.
- `min_size_mm`: *setting*, `mesher: gmsh`, above 0 and at most `size_mm`: the smallest element size Gmsh may aim for
  (`Mesh.MeshSizeMin`); some elements can still be smaller, for example at a short edge of the part. Default: `size_mm` / 100 with
  `elements_per_turn`, written to `params.json` as if it was given; without it, none. At a point where a face's curvature has no limit,
  `elements_per_turn` alone would ask for elements of no size. When an element has no volume in a mesh with `elements_per_turn`, the refusal ends with
  "; a larger min_size_mm may avoid it".
- `max_nodes`: *setting*, either mesher, a whole number from 4 (a tet's) to 4294967295 (the most the field holds, and the in-house mesher numbers nodes
  with 32 bits): the most nodes at element corners in the whole mesh, all parts together. When making the mesh takes more, it is `invalid_mesh`, naming
  the setting when it is given. Default: `inhouse`, 100 for each node of a part's surface, a part at a time; `gmsh`, none.
  - A node that bonded parts share counts once. The nodes on the edges of `quadratic` elements are not counted.
  - The limit may have to be over the mesh's own count, because both meshers take some nodes out again: in-house the improvement pass, and Gmsh some of
    those it tries inside the solids. The agent guide has measured figures.
  - The in-house improvement pass doesn't fail at the limit. It stops adding nodes there, and the run warns (E4-09, Run).
  - In-house, a mesh over the limit with a thin wall is first made again with those walls at `size_mm`. When that one fits, it is the result, and its
    warning names the limit (E4-09, Without the cap when it fails).
  - Either mesher makes the whole surface before the limit can stop it. While it fills the solids, Gmsh counts only the nodes it tries inside them,
    so a mesh that is over the limit only together with its surface's nodes is made in full and then refused.
- `max_face_points`: *setting*, `mesher: inhouse`, a whole number from 1 to 4294967295: the most points added inside one face, and inside
  the convex outline around two faces that bond. A mesh that needs more is `invalid_mesh`, naming the setting when it is given (E4-09, Errors); one with a
  thin wall is first made again as under `max_nodes`. Default 100,000 inside one face (E4-05, `DEFAULT_FACE_BUDGET`) and
  10,000 where two parts bond with different outlines (E4-09, `OVERLAY_POINT_BUDGET`). Over 100,000 it is also the most pieces of one edge and
  points on one face's boundary, which are otherwise at most 100,000 (E4-05).
- `max_find_steps_per_tet`, `max_place_steps_per_tet`: *settings*, `mesher: inhouse`, whole numbers from 1 to 4294967295 (the most the field holds): the most steps of one search for the tet that holds a point, as a multiple of the tets stored at that moment. The first is for the points of the surface mesh and the splits of its edges, the second for points added inside a solid. Default 10 for each: a search in a Delaunay mesh takes at most 1. A search that takes more is `invalid_mesh`, which says that it was going in circles and names the setting and its value, given or not.
- `max_put_backs`: *setting*, `mesher: inhouse`, a whole number from 1 to 4294967295: the most wall swaps that the boundary check undoes at one point while it looks for the order that gives the surface back (E4-09). Default 10,000: every order at a point with up to 8 triangles takes at most 2,080. A point that needs more is `invalid_mesh`, which says that no order was found within the limit and names the setting and its value, given or not.
- `max_stalled_rounds`: *setting*, `mesher: inhouse`, a whole number from 1 to 4294967295 (the most the field holds): the most rounds in a row that bring the volume step no closer to keeping the surface (E4-08 step 1, split rounds). Each round splits some edges of the surface and recovers it again. Default 12. A mesh that reaches it is `invalid_mesh`, which names the setting and its value, given or not.
- A mesh with a thin wall that one of these four stops is first made again as under `max_nodes`.
- `mesher`: optional, `gmsh` (default) or `inhouse` (`rumi_mesh_inhouse::mesh_step`, one or several solids, Tet4; several become one bonded mesh, and two solids of one product are `not_implemented`; or `rumi_mesh_inhouse::mesh_parts_run` for `parts`, Tet4 or Tet10). Any other value is `invalid_request`. `thermal_steady` and `thermal_transient` take `inhouse`, and their upstream is the in-house mesh run; `inspect` reads Gmsh and in-house mesh runs; `structural_static` reads a thermal run whose mesh run is Gmsh or in-house (`rumi_structural::run_static` with `options.mesh` for the latter, ADR-0074). The loads by face, `heat_source`, `pressure` and `gravity` are taken on either mesher.

`parts` (roadmap row `own-meshers`; spec E4-18; approved 2026-12-08). Additive: a request without `parts` parses,
runs and hashes as before.

- `mesh` takes `step_path` or `parts`, exactly one; both, neither, or an empty `parts` is `invalid_request`.
- `parts`: array of parts built from parameters, `mesher: inhouse` only (`invalid_request` with `gmsh`). Each is
  an object with `kind` (`disc`, `capped_disc`, `barrel`, `spacer`, `retainer`), `name` (the region and the
  prefix of the part's datum faces) and an optional `frame` (`origin_mm`, `axis`, `x_axis`; default the global
  frame, the part's axis along `+z`; `axis` and `x_axis` unit and orthogonal within `MATERIAL_TENSOR`, 1e-9,
  else `invalid_request`, never normalised):
  - `disc`: `radius_mm`, `thickness_mm`, optional `front_curvature_radius_mm` (absent or null: flat), optional
    `front_tag` (absent: `<name>:front`), `pads` (`radial_mm`, `azimuth_rad`, `radius_mm` each; default none).
  - `capped_disc`: `radius_mm`, `thickness_mm` (on the axis), optional `front` and `back` (each
    `curvature_radius_mm` and `cap_radius_mm`, absent or null: flat, and curved to the rim), optional
    `front_tag` and `back_tag` (absent: `<name>:front`, `<name>:back`).
  - `barrel`: `outer_radius_mm`, `bore` (steps of `radius_mm`, `length_mm` from `end0`).
  - `spacer`, `retainer`: `inner_radius_mm`, `outer_radius_mm`, `length_mm`.
    A radius of curvature is positive when the centre of curvature is on the `+axis` side of the face's vertex.
    The faces are the given tags (opaque strings: a caller passes `opt:<n>` for phos-core's surface id) and
    `<name>:<face>` (spec E4-18's table). A parameter no part can have, a tag that repeats another face's of the
    part or another part's, or an empty or `brep:` tag is `invalid_request` naming the part; a sphere cap of 45 degrees or more is
    `not_implemented`. No field or kind name is an optics word (rumi knows no optics).
- `order: quadratic` with `mesher: inhouse` and `parts` is Tet10 (ADR-0064), of several parts too (ADR-0070). A tet
  the curved boundary folds is `invalid_mesh` (mesh finer).
- The run (tool `inhouse`) holds `parts.json` (every parameter, defaults written) in place of `input.step`;
  the same parameters give the same run id. `thermal_steady` takes `parts` in its nested `mesh`.

`faces` (roadmap row `step-faces`; spec E3-09 v2; approved 2026-12-08). Additive: a request without `faces`, or with an
empty one, parses, runs and hashes as before.

- `faces`: array of `{"tag": "<tag>", "surface": {...}, "at_mm": [x, y, z], "solid": "<product>"}`, `mesher: inhouse`
  and `step_path` only (`invalid_request` with `mesher: gmsh`, which names faces by `<stem>.faces.json`, and with
  `parts`, whose faces are tagged from construction). Each names one face of the STEP by geometry, in the STEP's frame
  in mm (after `rumi-step`'s unit conversion and assembly placements); the face's mesh tag is `tag` instead of
  `brep:<i>` or `brep:<k>:<i>`. `surface` and `at_mm` are each optional, at least one given; `solid` is optional.
  - `surface`, by `kind`: `plane` (`point_mm`, `normal`), `sphere` (`centre_mm`, `radius_mm`), `cylinder`
    (`axis_point_mm`, `axis`, `radius_mm`), `cone` (`apex_mm`, `axis` from the apex into the half-cone,
    `half_angle_rad` in `(0, pi/2)`). A face matches when its own surface is the same kind and the same within
    `PROBE` (1e-3 mm) over the face; a B-spline face never matches a `surface` (give `at_mm`).
  - `at_mm`: a point within `PROBE` of the face (the `<stem>.faces.json` form); alone it names the face, with a
    `surface` it picks among several faces on it.
  - `solid`: the product name (the in-house region) to look in, for coincident faces of two solids.
  - A tag that is empty, starts with `brep:` or `gmsh:`, or is given twice, neither `surface` nor `at_mm`, a value
    that is not finite, a zero direction, a radius not above zero or a half angle out of range is
    `invalid_request`, refused before the STEP is looked for or meshed.
  - A `solid` naming no solid, a face matching nothing, several faces matching (the detail lists them; add `at_mm`
    or `solid`), one face matched by two entries, and a matched face bonded over its whole area are `unknown_face`.
  - The run holds `surfaces.json` (the entries sorted by tag, every field written) beside `input.step` and
    `params.json`; it is part of the run id only when `faces` is not empty. `thermal_steady` takes `faces` in its
    nested `mesh`. `order: quadratic` with a `step_path` is Tet10 (ADR-0068), of more than one solid too (ADR-0070).

`hex_solids` (plan [#3390], ADR-0088). Additive: a request without it parses, runs and hashes as before.

- `hex_solids`: non-empty array of `capped_disc` parts (the `parts` schema), with `mesher: gmsh`,
  `order: quadratic` and a `step_path`. Each part's `name` is the solid it replaces in the Gmsh mesh by the part's
  structured hexahedra and wedges, tied to the face it leaves in the region `barrel` (`barrel:<name>` slave, the
  lens's `seat0` or `seat1` master). `invalid_request` naming `hex_solids`: another mesher or order, an empty
  array, another `kind`, a name no solid has, a part that is not its solid, a lens that touches a part other than
  `barrel` (shares a tet face with it, another replaced lens included), or neither or both seats taking the tie.
- `mesh` runs Gmsh as without the field, then writes a run of tool `hex-lenses` (upstream: the Gmsh run; inputs:
  the parts and `size_mm`) holding `mesh.vtk`, `tags.json` and `ties.json`. Its result is that run's: `run_id`,
  `hit`, `nodes`, `tets`, `hexes`, `wedges`, `regions`, `faces` and `ties`
  (`[{"slave": "<tag>", "master": "<tag>"}, ...]`, one per lens in request order).
- A `mesh_run_id` may name a `hex-lenses` run, which `inspect` and `modal` refuse `not_implemented`.
  `thermal_transient` with `hex_solids` in `mesh` is `not_implemented`.
- `structural_static` on a thermal run whose mesh run is a `hex-lenses` run opens that run and solves with its
  `ties.json` (`StaticOptions::ties`; `ties` is then a structural run input). There is no `ties` request field.
  `pressure` (on any face), `gravity`, `bonds`, `pretension` and `general_materials` on such a mesh are
  `not_implemented`, naming the load.
- `thermal_steady` with `hex_solids` in `mesh` makes or hits the `hex-lenses` run, its upstream, and solves with
  that run's `ties.json` (`rumi_thermal::run_steady_on_mesh_tied`; `ties` is then a thermal run input, so a run
  without ties keeps its id). There is no `ties` request field. `convection`, `flux` or `power` on a face with
  quads, `conductivity_tensors` and `joints` are `not_implemented`; `fixed` and `fixed_faces` hold quad faces.

`inspect`:

- `mesh_run_id`: 64-hex id of a gmsh or inhouse mesh run under the runs root (a `hex-lenses` run is
  `not_implemented`).
- `worst`: integer, how many worst elements to list (default 10).

`thermal_steady`:

- `mesh`: the `mesh` object above. The thermal run's upstream is the mesh run a `mesh` call with the same
  object gives (ADR-0010), so its id is the same.
- `fixed`: array of `{"axis": "x"|"y"|"z", "at_mm": n, "t_k": n}`: every boundary face lying in the plane
  `axis = at_mm` is held at `t_k`.
- `convection`: array of `{"face": "<name>", "h_w_per_m2_k": n, "ambient_k": n}` (default `[]`). `face` is a
  face name from the face map or `gmsh:<id>`; with `mesher: inhouse`, `brep:<i>`, `brep:<k>:<i>` or a face's own tag, and `gmsh:<id>` is `invalid_request`.
- `conductivity_w_per_m_k`: object, region name to number, one entry per region that is not in
  `conductivity_tensors` (required; `{}` when every region has a tensor) (`gmsh:<tag>` for an
  unnamed solid under `mesher: gmsh`, else the solid's name; with `mesher: inhouse`, the product name, or a
  part's `name` for `parts`).
- `heat_generation_w_per_m3`: number (default 0).
- `fixed_faces`: array of `{"face": "<name>", "t_k": n}` (default `[]`): every node of the named boundary face,
  of any shape, is held at `t_k`. `face` is named as `convection`'s is, here and in `flux` and `power`. A node
  given two temperatures, by two names or by a name and a `fixed` plane, is `unknown_face` (the core's
  `face selection`).
- `flux`: array of `{"face": "<name>", "q_w_per_m2": n}` (default `[]`): the heat flux `q_w_per_m2` enters the
  body through the face; negative takes heat out. On a curved face it acts on the mesh's flat triangles.
- `power`: array of `{"face": "<name>", "p_w": n}` (default `[]`): `p_w` enters the body through the face,
  spread uniformly over its mesh area, so the run puts in exactly `p_w`. A face may have a film, a flux and a
  power; a face listed twice in `flux` or in `power`, or one whose every node is fixed, is `unknown_face`.
- `heat_source`: optional `{"origin_mm": [x, y, z], "spacing_mm": [dx, dy, dz], "counts": [nx, ny, nz], "q_w_per_m3": [...]}`: a heat source as a field on a regular grid in the STEP's frame, `nx * ny * nz` values
  with x fastest, then y, then z; each count is 2 or more and each spacing > 0. It is interpolated trilinearly
  at the mesh nodes and added to `heat_generation_w_per_m3`. A mesh node outside the grid, a count under 2, a
  spacing that is not > 0 or a wrong number of values is `invalid_request`; all but the first are refused
  before the STEP is looked for or meshed.
- Each of the four is part of the run id only when given, so a request without them names the run it named
  before this row. `reactions.json` gains each flux or power face's heat put in, in W; a face with a film too
  holds the sum.
- `conductivity_tensors` (row `materials-2`, ADR-0065): object, region name to
  `{"k_w_per_m_k": [[3 × 3]], "frame": [[x], [y], [z]]}` (default `{}`): the conductivity tensor of a region
  that is not isotropic, along its material axes, heat flux `q = −K ∇T`. `frame` is optional: the material
  axes as three unit vectors in the STEP's frame, orthonormal and right-handed; absent, the STEP's own axes.
  Every region is in exactly one of `conductivity_w_per_m_k` and `conductivity_tensors`: a region in both is
  `invalid_request`, a region in neither or a key naming no region `unknown_region`. A tensor that is not
  symmetric (within `rumi_core::tolerance::MATERIAL_TENSOR` of its largest entry) or not positive definite,
  and a frame that is not orthonormal and right-handed, are `invalid_request` naming the region, refused
  before the STEP is looked for or meshed. It is part of the run id only when not empty, so a request
  without it names the run it named before this row.
- `export`: `"faces"` (default), `"stress"` or `"regions"`: how much `export.json` carries (ADR-0062). Any
  other value is `invalid_request`. It is part of the run id unless `faces`.

`thermal_transient` (row `thermal-transient`; spec E5-06 items 3 to 5): the `mesh`, `fixed`, `convection`,
`conductivity_w_per_m_k` and `heat_generation_w_per_m3` of `thermal_steady` (one entry per region in
`conductivity_w_per_m_k`; no other steady field: `fixed_faces`, `flux`, `power`, `heat_source`,
`conductivity_tensors`, `joints` and `export` are unknown fields) and:

- `t0_k`: number > 0, finite: the uniform initial temperature.
- `dt_s`: number > 0, finite: the step.
- `output_times_s`: non-empty array of numbers > 0, strictly ascending, each a multiple of `dt_s`, no two on one step, the last at most 1e8 steps of `dt_s`, and with a key
  (Rust's `{}` text of the `f64`) of at most 64 bytes.
- `density_kg_per_m3`, `specific_heat_j_per_kg_k`: objects, region name to number > 0, one entry per region.
  The checks that need no mesh come before the STEP is looked for: a bad `dt_s`, `t0_k`, density, specific heat or
  time is `invalid_request` (an off-grid time names itself and the nearest multiples: `output_times_s[0] = 1.5 s is not a multiple of dt_s = 1 s (nearest: 1 s, 2 s)`); a region with no density or specific heat, or one for no
  region, is `unknown_region`. The run (`rumi-thermal-transient`) holds `t/<key>/{nodal.json, fields.json, export.json, result.vtk}` per output time, `times.json` and `export_series.json` (spec E5-06 item 7); there is no top-level `nodal.json`. The same request
  gives the same run id (spec E2-04).

`structural_static`:

- `thermal_run_id`: 64-hex id of a `rumi-thermal` or `rumi-thermal-transient` run whose mesh run is a Gmsh, an in-house or a `hex-lenses` run (any other tool is `run_not_found`).

- `time_s` (plan [#3194], spec E5-06 item 6): optional number, seconds; the output time to read from a transient thermal run. Required there and one of its stored times; given with a steady run it is refused. All three are `invalid_request` (`Error::Failed` `time`, from `rumi_structural::stored_time`) with the texts of E5-06 item 6, e.g. `time: thermal run <id> is transient: time_s is required; stored: 5, 20`. A structural run at one time is stale when any file of the transient run changes.

- `t_ref_k`: number, the stress-free temperature.

- `materials`: object, region name to `{"e_pa": n, "nu": n, "alpha_per_k": n}`, one entry per region that is
  not in `general_materials`. `e_pa` > 0 and `nu` in (−1, 0.5), else `invalid_request`,
  before the thermal run is looked for.

- `general_materials` (row `materials-2`, ADR-0065): object, region name to a general material (default `{}`),
  for a region that is not isotropic or whose expansion is a table:

  - exactly one of `stiffness_pa`, the 6 × 6 stiffness in Pa along the material axes (`σ = C ε` in the order
    xx, yy, zz, xy, yz, zx with engineering shear strain, so `[3][3]` is the shear modulus of the xy plane),
    and `engineering`, the nine constants of an orthotropic solid
    `{"e_pa": [E1, E2, E3], "nu12": n, "nu13": n, "nu23": n, "g12_pa": n, "g23_pa": n, "g31_pa": n}`
    (`ν_ij` the strain along j over minus the strain along i under a pull along i);
  - exactly one of `expansion_per_k`, the 3 × 3 expansion in 1/K along the material axes, and
    `expansion_table`, an array of `{"t_k": n, "alpha_per_k": [[3 × 3]]}` of two or more points with `t_k`
    strictly increasing: the instantaneous expansion at each temperature, linear between points. The thermal
    strain is its integral from `t_ref_k` to the temperature. Nothing is extrapolated;
  - `frame`, optional, as `conductivity_tensors`'.

  Every region is in exactly one of `materials` and `general_materials`: a region in both is
  `invalid_request`, a region in neither or a key naming no region `unknown_region`. A stiffness or an
  expansion that is not symmetric, a stiffness (or the compliance of the nine constants) that is not positive
  definite, a frame that is not orthonormal and right-handed, a table with fewer than two points or
  temperatures that do not increase, a table that does not hold `t_ref_k`, and neither or both of a pair
  above are `invalid_request` naming the region, refused before the thermal run is looked for. A nodal
  temperature outside a table is known only once the thermal run is read: it is `solve_failed`, its detail
  naming the node and the temperature, and no run is written. It is part of the run id only when not empty,
  so a request without it names the run it named before this row. `u_mm` and `sigma_Pa` (element, nodal and
  exported) stay in the STEP's frame.

- `body_force_n_per_m3`: `[x, y, z]` (default `[0, 0, 0]`).

- `rollers`: array of `{"axis": "x"|"y"|"z", "at_mm": n, "fix": "x"|"y"|"z"}`: the `fix` component of u is
  zero on the faces in the plane `axis = at_mm`.

- `mounts`: array of either `{"face": "<name>", "u_mm": [a, b, c]}` or `{"at_mm": [x, y, z], "u_mm": [a, b, c]}`,
  each component a number or `null` (left free); ADR-0019. A point mount may also have `within_mm`, a number above 0 and at most the size of
  the mesh's largest element (the longest distance between two corners of one): the node nearest `at_mm` within that distance is held, the
  lowest-numbered of equals. Default `COINCIDENT` (1e-6 mm), at which a point that is not at a node is `bad_mount`. A `within_mm` that is not above 0 is
  `invalid_request`; one over the largest element is `bad_mount`, because the mesh is read first, and so is a point whose nearest place has more than one node (a split
  interface has one for each side). It is part of the run id through the run's `mounts` input. With a `within_mm` given, the run has
  `mounts.json` and the result has the same list as `mounts`: `[{"mount": <index in mounts>, "node", "node_mm": [x, y, z], "distance_mm"}]`.

- `nodal_stress`: boolean (default false). Deprecated (the user, 2026-12-08; ADR-0062): use `export: "regions"`
  instead. `true` still writes `stress_nodal.json`, unchanged, but its value at a node is the volume-weighted
  mean of its cells' centroid stresses, which reads low on a face under bending (0.56 of the face's stress at the
  centre of `rumi-structural/tests/window_pressure.rs`'s window, Tet10), where the export's `sigma_Pa` is each
  tet's stress taken at the node (0.9999 there; a hex or wedge gives its centroid stress).

- `pressure`: array of `{"face": "<name>", "p_pa": n}` (default `[]`): the pressure acts on the named boundary
  face, positive pushing into the body. `face` is named as a face mount's is; an unknown name or a face listed
  twice is `unknown_face`; a face with a triangle between two elements (it has no outward side) is
  `invalid_request`, and no run is written.

- `gravity`: optional `{"g_m_per_s2": [x, y, z], "density_kg_per_m3": {"<region>": n}}`: every element carries
  its region's density times `g_m_per_s2` as a body force, added to `body_force_n_per_m3`. One density per
  region: a region with none, or a density for no region, is `unknown_region`; a negative density is
  `invalid_request`, refused before the thermal run is looked for.

- `pressure` and `gravity` are part of the run id only when given. The stress and the export's `reactions`
  include them: a support's reaction balances the pressure and the weight it carries.

- `export`: as `thermal_steady`'s; `stress` adds `T_K` and `sigma_Pa` on faces, `peak_tensile_Pa` and
  `peak_tensile_node` per region and `reactions` (the force each roller and mount applies to the body),
  `regions` each region's nodes, cells and fields (ADR-0062).

- At least rigid-body motion must be removed by `rollers` and `mounts`, as `run_static` requires.

`modal` (row `modal`, ADR-0066): the lowest natural frequencies and mode shapes of the meshed body, and
optionally its RMS displacement relative to the base under a random base shake. The run writes `modes.json`,
`fields.json` and `export.json` (ADR-0066 names their keys).

- `mesh_run_id`: 64-hex id of a Gmsh or in-house mesh run under the runs root. Face and region names are
  that run's, as for `structural_static`.
- `materials`: object, region name to `{"e_pa": n, "nu": n}`, one entry per region (no expansion: a modal
  run has no temperature). `e_pa` > 0 and `nu` in (−1, 0.5), else `invalid_request`.
- `density_kg_per_m3`: object, region name to a density > 0, one entry per region.
- `rollers`, `mounts`: as `structural_static`'s, except that a mount only holds: every given component of
  `u_mm` is 0 (a non-zero one is `invalid_request`), and `null` leaves it free. Without supports the body
  is free and its rigid-body modes come first (at about 0 Hz).
- `modes`: integer from 1 to `max_modes`, how many of the lowest modes
  to compute (rigid-body modes included).
- `max_modes`: *setting*, a whole number from 1 to 4294967295 (a model has at most as many modes as free displacement components, and more are
  refused as `solve_failed`): the most `modes` may be. Default 100 (`rumi_core::tolerance::MODAL_MAX_MODES`, ADR-0066, ADR-0104). Given, it is a run input of its own.
- `mode_residual`: *setting*, a number above 0 and below 1 (at 1 the error is as large as the forces themselves, and nothing is solved): the largest residual ‖K φ − λ M φ‖ / ‖K φ‖ a mode may have when the solve stops (ADR-0066, ADR-0107). Default 1e-6 (`rumi_core::tolerance::MODAL_RESIDUAL`). An eigenvalue may then move by at most a thousandth of it, relative to itself, in the last iteration. A mode so low that rounding hides its residual is judged as ADR-0108 says. A solve that doesn't get there is `solve_failed`, which names the setting and its value, given or not. Given, it is a run input of its own.
- `base_shake`: optional `{"direction": [x, y, z], "damping_ratio": n, "spectrum": ...}` (`damping_ratio`
  optional, default 0.05, Q = 10; a request without it names the run of one with 0.05): the supports
  move together along `direction` (any non-zero vector; it is normalised) with the acceleration spectral
  density `spectrum`, every mode damped with the ratio `damping_ratio` in (0, 1). `spectrum` is
  `{"flat": {"from_hz": n, "to_hz": n, "asd_m2_per_s4_per_hz": n}}` or `{"table": [{"f_hz": n, "asd_m2_per_s4_per_hz": n}, ...]}` of two or more points with `f_hz` strictly increasing, straight between
  points on log–log axes and zero outside; every frequency and level > 0. The response keeps every pair of
  modes' cross term (ADR-0066).
- Every value above that the request alone shows to be bad (`modes` 0 or above the maximum, a density, `e_pa` or `nu` out of
  range, a moving mount, a shake ADR-0066's `BaseShake::check` refuses) is `invalid_request`, before the
  mesh run is looked up. A region with no material or density, or one for no region, is `unknown_region`;
  a support's face that no tag has, `unknown_face`; a shake of a body that keeps a rigid-body mode (too few
  supports) or more modes than free components, `solve_failed`, and no run is written.
- `base_shake` is part of the run id only when given.

## Outputs and postconditions

- A tool result is a JSON object. Over MCP it is the `structuredContent` of the call result and is also
  printed as text content. On the CLI a discipline tool prints the 64-hex `run_id` and a newline on stdout
  and nothing else; exit 0. The run directory is `<runs>/<run_id>`, written by the core function.
- Same request and same upstream runs give the same `run_id` (ADR-0010), whatever the build. A repeated call of
  the same build reuses a complete run and never rewrites it (spec E2-04): a `mesh` or `inspect` result says
  `"hit": true`, and the run directory's bytes and mtimes are unchanged. A run of another build, one from before
  spec E2-04 (its manifest lists no outputs) or one whose files changed is rebuilt, and the result says
  `"hit": false`. `thermal_steady` and `structural_static` reuse the same way and say nothing of it in their
  result. To recompute, delete `<runs>/<run_id>`. The CLI still prints only the id.
- A downstream run records the output hashes of each upstream run as it read them. One that finds an upstream
  rewritten since is `stale_run`.
- A failed tool call writes no result and no `<runs>/<run_id>`: a run is published only when it is complete.
  A temporary directory (`<run_id>.tmp-*`) the call had made may remain.
- Over MCP a failure is a tool result with `isError: true` and content `{"kind", "detail"}`. A request that
  does not parse is the same, kind `invalid_request`, not a JSON-RPC error. On the CLI it is
  `error: <kind>: <detail>` on stderr and exit 1; a bad command line is `error: usage: ...` and exit 2.

### Error kinds

Each core error maps to exactly one kind; a kind is stable, `detail` is free text.

| Kind | When | Core source |
| -- | -- | -- |
| `invalid_request` | JSON that is not valid, an unknown or missing field, a wrong type, a non-finite number, `size_mm <= 0`, a `boolean_tolerance_mm` that is `<= 0` or not finite, a *setting* out of its range or of the other mesher, a convection `h_w_per_m2_k < 0`, an unknown `tool` (a direct call or the CLI; `submit` gives `unknown_tool`); under `mesher: inhouse` a STEP that does not read, a `<stem>.faces.json` or `<stem>.heal.json` beside the STEP, a `boolean_tolerance_mm`, or a `gmsh:<id>` convection, `fixed_faces`, `flux` or `power` face; a `heat_source` grid that is malformed or does not cover the mesh, a negative density (row `loads-by-face`); a general material or conductivity tensor that is not one, or a region given both an isotropic and a general one (row `materials-2`); a `structural_static` material's `e_pa` or `nu` out of range; a `modal` request's `modes` 0, density, `e_pa` or `nu` out of range, moving mount or bad `base_shake` (row `modal`); `step_path` and `parts` both or neither, `parts` under `mesher: gmsh` or empty, a part parameter no part can have (a frame that is not orthonormal included), a tag repeated within a part or given by two parts (row `own-meshers`); a `faces` entry with a bad tag or value, or `faces` with `mesher: gmsh` or `parts` (row `step-faces`); a `thermal_transient` `dt_s`, `t0_k`, density or specific heat that is not positive and finite, or an `output_times_s` that is empty, unordered, off the `dt_s` grid, has two times on one step, has a last time over 1e8 steps or has a key over 64 bytes (row `thermal-transient`); a `structural_static` `time_s` that is missing for a transient thermal run, not stored by it, or given for a steady one (`Error::Failed` `time`); a `structural_static` `pretension` that a bond or an earlier `pretension[k]` also names (either order), that shares no face, whose regions are the same or missing from the mesh, whose `force_n` is not positive and finite, or that a mount or roller on `b`'s side of the cut fixes (plan #3304; `Error::Failed` `pretension`) | the DTO parse; `Error::Failed` `step`, `sidecar`, `flux`, `power`, `heat source`, `pressure`, `gravity`, `parts`, `faces`, and `transient` (from `TransientRunInput::check`), `time` (from `rumi_structural::stored_time`) and `pretension` |
| `step_not_found` | `step_path` does not exist or cannot be read | `mesh_step_spec` `Error::Io` on the STEP |
| `run_not_found` | `mesh_run_id` or `thermal_run_id` has no run under the runs root, or the run is of another tool (an `inspect` of a thermal run, which accepts only gmsh and inhouse mesh runs; a `structural_static` of a mesh run, which accepts only thermal runs, steady or transient), or the thermal run's mesh run is missing or is of another tool | `Run::open` |
| `gmsh_unavailable` | `python3` or `gmsh` missing, or the wrong version | `Error::GmshUnavailable` |
| `gmsh_failed` | Gmsh ran and failed (a bad STEP, a face-map error, a heal-map error, a region name that does not parse) | `Error::GmshFailed`, `Error::FaceMap`, `Error::RegionName`, `Error::Failed` `mesh run` whose text is one of these |
| `invalid_mesh` | the mesh fails a `rumi-validate` check, or the in-house mesher fails (`mesh`, `thermal_steady` under `mesher: inhouse`); a Tet10 element folded for a displacement in a Gmsh mesh run from before the repair of ADR-0100 (any tool that opens the mesh, `inspect` included), or folded where the `structural_static` export or `modal` reads it (ADR-0099) | `Error::InvalidMesh`, `Error::Folded`, `Error::Failed` `mesh run` whose text is either's, `Error::Failed` `invalid mesh` (in-house, `rumi-structural`), `Error::Failed` `mesh-tet`, `mesh-surf …`, `mesh-inhouse overlay`, `inhouse`, `boundary`, `part build` and `tet10` (row `own-meshers`: a part the builder refuses from valid parameters, a Tet10 the curved boundary folds) and any other in-house `Failed` with no row above |
| `unknown_face` | a `faces` entry that matches no face, several faces or a face another entry matches, or names no solid (row `step-faces`); a face name that no boundary tag has (convection `face`, mount `face`, and the `face` of `fixed_faces`, `flux`, `power` and `pressure`); a plane with no face | `Error::Failed` `face selection`, `mount`, `face match` |
| `unknown_region` | a region with no material (isotropic or general), conductivity (or tensor) or (under `gravity`) density, or (`thermal_transient`) density or specific heat, or one of these for no region | `rumi_mesh::per_region` `Error::Failed` |
| `bad_mount` | a point mount on no node, a `within_mm` over the size of the mesh's largest element or whose nearest place has more than one node, a mount with no component, conflicting constraints | `Error::Failed` `mount` |
| `solve_failed` | a singular or non-finite solve, including constraints leaving a rigid-body motion; a nodal temperature outside an expansion table (row `materials-2`); a `modal` eigen-solve that fails, or a base shake of a body with a rigid-body mode (row `modal`); a stress or a reaction that fails or is not finite (ADR-0099) | `Error::Failed` `elastic solve`, `conduction solve`, `cholesky`, `modal solve`, `base shake`, `element stress`, `nodal stress`, `reactions` |
| `stale_run` | a run to read has an upstream run whose output files no longer hash as the run recorded (rewritten since): a `structural_static` on a thermal run whose mesh run was rewritten, or a `thermal_steady` or `inspect` on a mesh run likewise. The check runs before the upstream's files are opened, so a rewritten file that no longer parses is `stale_run`, not `io`. `detail` names the run and the file: `thermal run <id>: mesh run <id>: mesh.msh changed since it was read`. An output file more counts as a change too (E2-04, ADR-0100). Fix: run the upstream tool and this one again | `rumi_jobs::Stale` (`check_upstream`, `Run::start`), reaching a core function as `Error::Failed` `stale run` |
| `io` | any other file error | `Error::Io`, `Error::Names`, `Error::Summary`, `Error::Failed` `mesh run` whose text is one of these, `Error::Failed` `io`, `run` (in-house) |
| `not_implemented` | a path with no implementation | `Error::NotImplemented` |
| `cpu_limit` | the call took more processor time than its `max_cpu_s`; the `detail` names the field and its value | Processor time |
| `unknown_tool` | `submit` names a tool this server does not have | job table |
| `unknown_job` | a `job_id` this server did not issue | job table |
| `job_not_done` | `result` on a `running` job | job table |
| `job_cancelled` | `result` on a `cancelled` job | job table |
| `internal` | anything else (a panic in a job thread, a failure with no row above) | catch-all |

Ordering when several apply: `invalid_request` first, then the run and file lookups, then (for `structural_static`) the time check on the thermal run, then `stale_run`, then the core error.
`docs/agent-guide.md` (E8-06) lists `step_not_found`, `unknown_face` and `unknown_region` as the three
failures an agent meets first; the contract test runs one request for each.

## Job lifecycle

A job is an in-process entry in a table in `rumi-jobs`, keyed by a `job_id` (a counter and a random
suffix, not a run id: the run id exists only once the core call hashes its inputs).

```
submit --> running --> done        (run_id set)
                 \--> failed      (error kind and detail set)
                 \--> cancelled   (cancel while running)
```

- `submit` returns at once. The job runs in a process of its own (Processor time), with or without `max_cpu_s`; the answer, the run and the run id are those of a direct
  call.
- With `--max-jobs <n>` a server runs at most `n` jobs at once. A job over that waits and starts when one before it has ended, in the order of the `submit` calls. While it waits,
  its state is `running`, so that a client that polls until the state is another doesn't stop too early, and `status` adds `"waiting": true`. `cancel` on a waiting job
  makes it `cancelled`, and it never starts. A job cancelled while it runs counts until it has ended. Default: no limit. Direct calls are not counted.
- `done`, `failed` and `cancelled` are final. `status` never blocks.
- `cancel` on `running` sets `cancelled` and ends the job's process, and Gmsh with it. The unfinished run directory is removed. A run that the job had finished before, as a
  thermal call's mesh, stays valid and is reused. `cancel` doesn't wait for the process to end. `cancel` on a final state changes nothing and returns that state.
- When the server's program file was removed or replaced since the server was started, a job without `max_cpu_s` runs on a thread of the server. `cancel` then drops its
  result and answers with `"runs_on": true`: the job runs to its end, and its run directory stays valid.
- A job whose process ends without an answer, as in a crash or for lack of memory, is `failed` with the kind `internal`. The server and its other jobs go on.
- The table lives as long as the server process. A job id from an earlier process is `unknown_job`.
- The CLI has no job table: `rumi` runs each tool to completion in its process, and `submit`, `status`,
  `result` and `cancel` are MCP only.

## Processor time

- A call with `max_cpu_s` runs in a process of its own: the program (`rumi` or a server) starts itself again for the one call, under the system's soft limit on processor time
  (`ulimit -S -t`). The request, the answer, the run and the warnings are those of a call without the field.
- At the limit the system ends that process. The call is then `cpu_limit`, the unfinished run directory is removed, and a server goes on. No unfinished run is ever reused
  (E2-04). A run that the call had finished before, as a thermal call's mesh, stays and is reused.
- The limit is one for each process. Gmsh is a process of its own, so a call with `mesher: gmsh` can take about twice the limit: in rumi and in Gmsh. `cpu_limit` is given for either.
- The processor time of a request depends on the machine, so a request can pass on one and stop on another. For that reason there is no limit by default.
- The process ends when the program that started it does. As without the field, the unfinished run directory then stays; nothing reads it.
- `rumi_mcp::call` in another program: `max_cpu_s` is `invalid_request`, unless the program's `main` calls `rumi_mcp::one_call()` first, which runs the one call when the
  program is started for it.
- The program's file has to be the one that was started. When it was removed or replaced since, a call with `max_cpu_s` is `io` and says so.

## CLI invocation

```
rumi <tool> <request.json> [--runs <dir>]
rumi tools
```

- `<tool>` is `mesh`, `inspect`, `thermal_steady`, (row `thermal-transient`) `thermal_transient`, `structural_static` or (row `modal`) `modal`. `<request.json>` is the request
  object above; `-` reads stdin. `--runs` defaults to `runs`.
- Stdout is the `run_id` and a newline (for `inspect`, the `run_id` line, then the report text). Stderr is an error line as above, and a line `warning: <text>` for each warning (the `mesh` row). No other flag. Servers: `rumi-mcp-mesh`, `rumi-mcp-thermal`,
  `rumi-mcp-structural` (which from row `modal` also has `modal`) `[--runs <dir>] [--max-jobs <n>]`, `n` a whole number, at least 1, speaking MCP over stdin and stdout.
- The CLI and the servers dispatch over the one tool table in `rumi-mcp`, so a request file gives the same
  run id in both.

Worked request (`mesh.json`): `{"step_path": "fixtures/step/bar.step", "size_mm": 5.0, "order": "linear"}`.

## Algorithm

1. Parse the request into its DTO (`invalid_request` on failure).
2. Convert to core types; check the `size_mm > 0` and finite-number preconditions.
3. Call the core function with the runs root.
4. Map the result or error through the table above; return the `run_id`.
   Degenerate cases: an empty `fixed`, `conductivity_w_per_m_k` or `materials` is not rejected here; the core
   function reports `unknown_region` or `unknown_face`. Floats round-trip through `serde_json` unchanged, so
   the same JSON gives the same inputs bytes and the same run id.

## Conventions touched

`CONVENTIONS.md` units (mm, K, Pa; units in field names, ADR-0009), tagged faces (names and `gmsh:<id>` are
`rumi-brep`-style face tags, never renumbered), right-handed axes `x|y|z`. No new convention.

## Complexity and performance budget

The tool layer is O(request size). Time is the core call's: `bar.step` at 5 mm meshes, solves and
re-solves in seconds. `status` and `cancel` are O(1).

## Test plan

- Settings: each one given is in `params.json` and makes a run of its own, one left out keeps the run id, and a bad one is refused by its name (`rumi-cli/tests/settings.rs`).
- Unit: DTO parse and convert for each tool; every error row maps from its core error (`rumi-mcp/tests/tools.rs`).
- Property: same request JSON gives the same run id (ADR-0010); a repeated `mesh` or `inspect` is a hit and leaves the run directory's bytes unchanged (spec E2-04).
- Metamorphic: a request through `submit`, `status`, `result` gives the run id of the direct call.
- Oracle: `bar_session` (free expansion u = alpha dT x, R1) and `bar_over_mcp` (plan outcomes O1, O2).
- Checkers run: `rumi-validate` via `open_mesh` inside the core calls; `inspect` validates through `rumi_validate::inspect` over the unvalidated `read_run`, and an invalid mesh is `invalid_mesh`.
- Corpus impact: none.
- Contract: `guide_matches_tools` reads this spec's tool names and the guide's tables (O4).

## Out of scope

Geometry tools (`rumi-mcp-geom`), a cache of anything but whole runs (spec E2-04), a `hit` field on `thermal_steady` and `structural_static`, deleting or collecting runs, HTTP or SSE transport, a CLI job queue, stopping a direct
call, optics and STOP tools (phos-core, ADR-0014).

## Interface layers

Roadmap row `interface-layers` (ADR-0067; approved 2026-12-08); additive: a request without these fields, or with them
empty, parses and names the run it named before this row.

`thermal_steady` gains:

- `joints`: array of `{"between": ["<a>", "<b>"], "h_w_per_m2_k": n}` (default `[]`): a thin conducting joint
  on the conformal interface of regions `a` and `b` (region names as `conductivity_w_per_m_k`'s), carrying the
  flux `h (T_a − T_b)` from a to b. The core call is `run_steady_meshed_joined` (`mesher: gmsh`) or
  `run_steady_on_mesh_joined` (`mesher: inhouse`), which are the `_general` forms when there is none. The run
  gives region b its own copy of every interface node (ids after the mesh's own, in `nodal.json`,
  `result.vtk` and `export.json`) and writes `interfaces.json`: per joint `a`, `b`, `first`, `copied` (copy
  `first + i` copies node `copied[i]`), `h_W_m2K` and `heat_flow_W` (from a to b). An `h` not positive and
  finite, or `a == b`, is `invalid_request` naming `joints[i]`, refused before the STEP is looked for or
  meshed. A region the mesh does not have, regions that share no triangle, a pair given twice, or a third
  region touching the interface's rim is `invalid_request` (`Error::Failed` `joint`) after meshing, and no
  thermal run is written. It is part of the run id only when not empty.

`structural_static` gains:

- `bonds`: array of `{"between": ["<a>", "<b>"], "k_n_pa_per_m": n, "k_s_pa_per_m": n, "thickness_mm": n, "alpha_per_k": n}` (default `[]`): a thin elastic bond on the interface of regions `a` and `b`, storing
  ½∫[k_n (δ_n − α t ΔT)² + k_s |δ_t|²] dA, δ the jump of u from a to b and ΔT the mean of the two sides'
  temperatures minus `t_ref_k`. The core call is `run_static` with `options.bonds` (ADR-0074). Every joint of
  the thermal run must be a bond with the same `between` in the same order, and the structural run splits
  the mesh as the thermal run did, so its files carry the same node ids. A `k_n_pa_per_m` not positive and
  finite, a `k_s_pa_per_m` or `thickness_mm` negative or not finite, an `alpha_per_k` not finite, or
  `a == b` is `invalid_request` naming `bonds[i]`, refused before the thermal run is looked for. A thermal
  run with a joint that no bond names, a region the mesh does not have, and the other split refusals are
  `invalid_request` (`Error::Failed` `bond`) after the lookup, and no run is written. It is part of the run
  id only when not empty. `interfaces.json` lists each split with its `bond`.

- `pretension` (plan [#3304], ADR-0079): array of `{"between": ["<a>", "<b>"], "force_n": F}` (default `[]`): a bolt's
  tension `F` (N, positive and finite) through the cut between regions `a` and `b`, which must share a face. The core
  call is `run_static` with `options.pretension`. The run splits the cut as a bond's interface is split, ties the
  copies, which lie on `b`'s side, to their originals and puts the tension through it; the bolt is self-equilibrated.
  It writes `pretension.json` (per cut `between`, `force_n`, `normal`, `area_mm2` and `g_mm`, the opening that makes
  the tension). A `force_n` not positive and finite is `invalid_request` naming `pretension[i]`, refused before the
  thermal run is looked for. A pair a bond also names, a pair an earlier `pretension[k]` names (either order), a pair that shares no face, `a == b`, a region the mesh does
  not have, and a mount or roller that holds a node on `b`'s side of the cut are `invalid_request` (`Error::Failed`
  `pretension`) after the lookup, and no run is written. `interfaces.json` lists a pretension split with its
  `pretension` index and no `bond`. See `docs/agent-guide.md`, section "Pretension".

Error kinds: `Error::Failed` `joint`, `bond` and `pretension` map to `invalid_request`. Test:
`rumi-mcp/tests/interface_layers.rs` (a request with the fields is the run of the core call; without them, or
empty, the run of before; each bad value `invalid_request` before the lookups).

[#2794]: https://github.com/ELEOptics/rumi/issues/2794
[#2797]: https://github.com/ELEOptics/rumi/issues/2797
[#2817]: https://github.com/ELEOptics/rumi/issues/2817
[#3039]: https://github.com/ELEOptics/rumi/issues/3039
[#3128]: https://github.com/ELEOptics/rumi/issues/3128
[#3194]: https://github.com/ELEOptics/rumi/issues/3194
[#3390]: https://github.com/ELEOptics/rumi/issues/3390
[#574]: https://github.com/ELEOptics/rumi/issues/574
[#589]: https://github.com/ELEOptics/rumi/issues/589
[#740]: https://github.com/ELEOptics/rumi/issues/740
[#867]: https://github.com/ELEOptics/rumi/issues/867
[#3304]: https://github.com/ELEOptics/rumi/issues/3304
[#3325]: https://github.com/ELEOptics/rumi/issues/3325
[#3363]: https://github.com/ELEOptics/rumi/pull/3363
[#3432]: https://github.com/ELEOptics/rumi/issues/3432
[#3508]: https://github.com/ELEOptics/rumi/issues/3508
[#3520]: https://github.com/ELEOptics/rumi/issues/3520
[#3541]: https://github.com/ELEOptics/rumi/issues/3541
[#3550]: https://github.com/ELEOptics/rumi/issues/3550
[#3565]: https://github.com/ELEOptics/rumi/issues/3565
[#3596]: https://github.com/ELEOptics/rumi/issues/3596
[#3597]: https://github.com/ELEOptics/rumi/issues/3597
[#3636]: https://github.com/ELEOptics/rumi/issues/3636
[#3689]: https://github.com/ELEOptics/rumi/issues/3689
[#3630]: https://github.com/ELEOptics/rumi/issues/3630
[#3662]: https://github.com/ELEOptics/rumi/issues/3662
