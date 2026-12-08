# rumi-mcp

The tool table that `rumi-cli` dispatches over and the per-discipline MCP servers wrap (ADR-0008, plan 572,
spec `agent_docs/specs/E8-01-mcp-tools.md`). Each tool wraps one typed core function and adds no numerics.

## Key types

- `tools() -> Vec<Tool>`: name, description and JSON Schema (from `rmcp::schemars`) of each tool. Today
  `mesh`, `inspect`, `thermal_steady`, `structural_static` and `modal`.
- `call(tool, request_json, runs_root) -> Result<ToolOutput, ToolError>`: parses the request into a DTO
  (unknown fields rejected; units in field names), converts to core types (no core type gains a derive),
  calls the core function. `ToolOutput` holds the 64-hex `run_id` and the result object; `ToolError` holds a
  stable `kind` and free-text `detail`.

- `serve(Discipline) -> ExitCode` (async): the stdio MCP server of one discipline (`Mesh`, `Thermal`,
  `Structural`), `[--runs <dir>]`. It lists that discipline's tools (the mesh server has `mesh` and `inspect`) plus `submit`, `status`, `result` and
  `cancel` (a `rumi_jobs::JobTable`), and every call goes through `call`. The binaries `rumi-mcp-mesh`,
  `rumi-mcp-thermal` and `rumi-mcp-structural` are five-line `main`s over it. `npx
  @modelcontextprotocol/inspector target/debug/rumi-mcp-thermal` lists them with schemas.

`mesh` takes `mesher` `gmsh` (default) or `inhouse`. Under `inhouse`, `MeshRequest::spec` and the convection parse refuse before any run is created what only Gmsh reads: `boolean_tolerance_mm`, a `<stem>.faces.json` or `<stem>.heal.json` beside the STEP (from `rumi_mesh_inhouse::mesh_step`, mapped to `invalid_request`) and a `gmsh:<id>` convection face are `invalid_request`; `order: quadratic` with a `step_path` is `not_implemented`. Each message names the accepted face forms (`brep:<i>`, `brep:<k>:<i>`, a face's own tag).

`mesh` takes `step_path` or `parts`, exactly one (spec E4-18, proposed with roadmap row `own-meshers`). `parts` are parts built from parameters (`PartDto`: `disc`, `capped_disc`, `barrel`, `spacer`, `retainer`; units in field names; an optional `frame`; a disc's front and a capped disc's caps take the caller's opaque `front_tag` and `back_tag`), converted to `rumi_parts::PartSpec` and meshed by `rumi_mesh_inhouse::mesh_parts_run`, `mesher: inhouse` only; faces are the given tags and `<name>:<face>`. No field or kind name is an optics word (`tests/parts.rs::no_request_name_is_an_optics_word` reads every tool's schema). `order: quadratic` with `inhouse` is Tet10 for `parts` of one part (ADR-0064); more than one part, or a `step_path`, is `not_implemented`. A parameter no part can have, or a face tag two parts give, is `invalid_request`; a part the builder refuses from valid parameters (`Failed` `part build`) is `invalid_mesh`, as any in-house mesher failure (`parts_mesh_error`). `MeshRequest::step` returns the `MeshSource` (`Step` or `Parts`); `inhouse_mesh` is the one call of both in-house entry points, so `thermal_steady` takes `parts` in its nested `mesh`.

`inspect` takes `mesh_run_id` and `worst` (how many worst tets the report lists, default 10). `read_mesh_run` reads the mesh run by its manifest's tool (`gmsh` or `inhouse`; another tool is `run_not_found`), then it calls
`rumi_validate::inspect`, and writes an inspect run (upstream the mesh run) with `report.txt` and `quality.vtk`
(`min_dihedral_rad` and `aspect_ratio` cell data, via `rumi_mesh::vtk::write_vtk_cells`). It returns the run id and the report text. A repeated call of the same build reuses the complete run (`Run::start`, spec E2-04), writes nothing, and the result says `hit`. A mesh run rewritten since is `stale_run`.

`structural_static` reads either mesher's thermal run: it finds the mesh run the thermal run names and matches on its tool: `gmsh` solves through `rumi_structural::run_static_with`, `inhouse` opens the mesh with `rumi_mesh_inhouse::open_mesh` (validated, `invalid_mesh` otherwise) and solves through `run_static_on_mesh`. A thermal run whose mesh run changed since is `stale_run`, checked before the mesh is opened. A `gmsh:<id>` mount on an in-house mesh is `unknown_face`. The `export` field of `thermal_steady` and `structural_static` (`faces`, `stress`, `regions`; ADR-0062) goes to the `_exporting` core functions; `faces`, the default, is the run and file from before the field existed.

Roadmap row `loads-by-face` (R14) adds the optional request fields `fixed_faces`, `flux`, `power` and `heat_source` to `thermal_steady` (to `rumi_thermal::SteadyLoads`) and `pressure` and `gravity` to `structural_static` (to `rumi_structural::StaticOptions`, through `run_static_opts` and `run_static_on_mesh_opts`). Absent, the request is the run it was before. No new error kind: an unknown face is `unknown_face`, a missing density `unknown_region`, and the core's `flux`, `power`, `heat source`, `pressure` and `gravity` refusals are `invalid_request`; under `inhouse` a `gmsh:<id>` face in `fixed_faces`, `flux` or `power` is `invalid_request` before any mesh, as for convection. `tests/loads_by_face.rs` holds a request with every new field to the core call's run id.

Roadmap row `materials-2` (R14, ADR-0065) adds the optional request fields `general_materials` to `structural_static` (region to a stiffness or nine engineering constants, an expansion tensor or table, and a material frame; to `rumi_structural::run_static_general` and `run_static_on_mesh_general`) and `conductivity_tensors` to `thermal_steady` (region to a tensor and a frame; to `rumi_thermal::run_steady_meshed_general` and `run_steady_on_mesh_general`). Absent or empty, the request is the run it was before. `GeneralMaterialDto::material` and `ConductivityTensorDto::tensor` build and check the core values, so a matrix that is not symmetric or not positive definite, a frame that is not orthonormal and right-handed, a table that is not increasing or does not hold `t_ref_k`, and a region in both maps are `invalid_request` naming the region before any run or file is looked for (`tests/general_materials.rs`). No new error kind: a region in neither map is `unknown_region`, a nodal temperature outside a table `solve_failed`.

Roadmap row `interface-layers` (R14, ADR-0067, proposed) adds the optional request fields `joints` to `thermal_steady` (`[{between: [a, b], h_w_per_m2_k}]`; to `rumi_thermal::run_steady_meshed_joined` and `run_steady_on_mesh_joined`) and `bonds` to `structural_static` (`[{between, k_n_pa_per_m, k_s_pa_per_m, thickness_mm, alpha_per_k}]`; to `rumi_structural::run_static_bonded` and `run_static_on_mesh_bonded`). Absent or empty, the request is the run it was before. `joints_of` and `bonds_of` (the latter through `BondLayer::check`) refuse a value that is not one, and a region joined to itself, as `invalid_request` naming `joints[i]` or `bonds[i]` before any run or file is looked for; the core's `Error::Failed` `joint` and `bond` (an unknown region, regions that do not touch, a thermal joint with no bond) map to `invalid_request` too (`tests/interface_layers.rs`). No new error kind.
Roadmap row `modal` (R16, ADR-0066) adds the tool `modal` on `rumi-mcp-structural`: `mesh_run_id` (a Gmsh or in-house mesh run, opened with that mesher's `open_mesh`), `materials` (`{e_pa, nu}`), `density_kg_per_m3`, `rollers`, `mounts`, `modes` and an optional `base_shake` (`direction`, `damping_ratio`, `spectrum` `flat` or `table` in `_hz` and `_m2_per_s4_per_hz`), to `rumi_structural::run_modal_on_mesh`. `modes` 0, a density, `e_pa` or `nu` out of range, a mount that moves and a shake `BaseShake::check` refuses are `invalid_request` before the mesh run is looked up; the core's `modal solve` and `base shake` failures are `solve_failed`. `tests/modal.rs` checks that a request names `rumi_structural::run_modal`'s run, with and without a shake, the refusals before the lookup, and the core's refusals' kinds.

Dependencies: `rumi-jobs`, `rumi-mesh`, `rumi-validate`, `rmcp` 3.5.1 (`server`, `macros`, `transport-io`), `tokio`, `serde`, `serde_json` and the core crates.

## How to test

`cargo test -p rumi-mcp` (`tests/parts.rs`: a `parts` request against the core call, the Tet10 linear patch test through `rumi-fem`, typed refusals; `tests/stdio.rs::bar_over_mcp` drives the three servers over raw JSON-RPC; the tests that mesh need Gmsh on `PATH`, see `CLAUDE.md`).
