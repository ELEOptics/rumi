# rumi-thermal

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

Steady heat conduction on a Tet4 mesh: a STEP part in, nodal temperatures on tagged faces out, written as
a provenance run (ADR-0010). Walking skeleton of plan #4.

## Key types

- `run_steady_from_step(step, mesh_size, fixed, k, q, runs_root) -> Result<RunId, Error>`: mesh with Gmsh,
  fix T on faces picked by plane, solve, write `nodal.json`, `fields.json`, `reactions.json` (provisional
  formats, plan #4 Decisions), `export.json` (ADR-0018: per face tag `nodes`, `xyz_mm`, `T_K`, with `run`,
  `upstream` and `frame`; `rumi_mesh::write_export`) and `result.vtk` (point data `T_K`). A tag is fixed when all its boundary nodes lie in a plane; `reactions.json`
  holds each fixed tag's heat flow into the body (W), a node on several fixed tags split equally among them.
  `k` is a `&BTreeMap<String, Conductivity>` keyed by region (`VolumeMesh::regions`: the STEP part name, e.g.
  `metal`, else `gmsh:<volume tag>`, so a one-part STEP is `{"gmsh:1": k}`); a region with no entry, or
  an entry naming no region, is `Error::Failed` (`rumi_mesh::per_region`: one error naming every one), never a default. Run inputs `fixed`, `k` and `q`; upstream the mesh run. The uniform source `q` (`HeatGeneration`, W/m³) is
  applied at every node as a consistent load (`rumi_fem::solve_conduction`), so the reactions include the heat
  generated.
- `run_steady_meshed(step, &MeshSpec, fixed, convection, k, q, runs_root)`: `run_steady_with_convection` with
  the mesh given as a `MeshSpec { size, order, boolean_tolerance }` (re-exported with `ElementOrder` from `rumi-mesh-gmsh`);
  `run_steady_from_step` and `run_steady_with_convection` call it with `Linear`. `Quadratic` meshes a
  Tet10 mesh with Gmsh; conduction solves on the corner nodes and each mid-edge node takes the mean of its
  edge's two corner temperatures (ADR-0024).
- `run_steady_on_mesh(&VolumeMesh, &RunId, fixed, convection, k, q, runs_root)`: the post-mesh half of
  `run_steady_meshed` (select, solve, write the run) on a mesh any mesher made; `&RunId` is the mesh's run, the
  thermal run's upstream. A repeated call of the same build reuses the complete run (`Run::start`, `run.hit`) and
  writes nothing; a mesh run rewritten since is `Error::Failed` `stale run`.
- `run_steady_with_convection(step, mesh_size, fixed, convection, k, q, runs_root)`: the same run with
  convection `h (T − T∞)` on each boundary tag a `Convection { face, h, ambient }` names
  (`rumi_fem::solve_conduction_with`); a name no tag has, a tag also fixed (or whose every node other tags
  fix), or a name listed twice is `Error::Failed` naming it, and a negative or non-finite `h` is
  `Error::Failed { what: "convection" }` naming the tag; a tag partly fixed (an edge on a fixed tag) is
  allowed. `reactions.json` also holds each convective tag's heat flow into the body (W,
  negative where it loses heat), its own convective flow (`rumi_fem::Conduction::convective`), also at
  nodes it shares with a fixed tag; a fixed tag gets only the fixed part of its nodes' reactions, a node on
  several fixed tags split equally among them. `convection` is a run input only when given, so with none it is `run_steady_from_step`'s run,
  same id.
- `run_transient_on_mesh(&VolumeMesh, &RunId, &TransientRunInput, runs_root)` and `run_transient_meshed(step, &MeshSpec, &TransientRunInput, runs_root)` (spec E5-06): implicit Euler with a lumped capacity matrix
  (`rumi_fem::solve_transient`) from the uniform `t0` at step `dt`, stored as one run (tool
  `rumi-thermal-transient`, upstream the mesh run) with `t/<key>/{nodal,fields,export}.json` and `result.vtk`
  per output time, each as the steady run writes them (`<key>` is the time's `{}` text, e.g. `40`, `0.5`), and
  `times.json` (`times_s`, `keys`) and `export_series.json` (`rumi_mesh::write_export_series`: each face's
  `T_K_series[i]` is time `i`'s `t/<key>/export.json` `T_K`). No `reactions.json` and no top-level field file. `TransientRunInput { fixed, convection, k, q, t0, dt, times, rho, cp }` takes the steady run's fixed planes, films, `k` and `q`, so a face
  is checked exactly as a steady one; no flux, power, fixed faces, heat source, tensors or joints. The run id
  hashes `dt` and each time as the `f64`'s `{}` text with `t0`, `rho`, `cp` and the steady inputs.
  `TransientRunInput::check()` refuses, without a mesh, a `dt`, `t0`, `rho` or `cp` not finite and positive,
  `times` empty, unordered or not positive, a time off the `dt` grid beyond `TRANSIENT_STEP_REL` (the error
  names the nearest multiples), two times on one step (naming both), a last time over 1e8 steps (naming the count
  and the cap), a key over 64 bytes, and a `rho` or `cp` region missing or extra against `k`
  (`Error::Failed` `material`); the run calls it first. A mesh with hexes or wedges is `Error::NotImplemented`.
- `fixed_nodes(&VolumeMesh, &[(FacePlane, Temperature)]) -> Result<BTreeMap<usize, Temperature>, Error>`: the
  nodes the steady runs hold at a temperature (every corner node of every face tag lying in a plane; a Tet10 mesh's
  mid-edge nodes take their edge's mean, ADR-0024), by node id; a plane with no face or a node given two temperatures is `Error::Failed`
  (`face selection`). A tag's quads count with its triangles (hex lenses, ADR-0088); a film, flux or power on a tag with quads is `Error::NotImplemented` naming the load. The runs call it, so a cross-check (`rumi-ccx`) writes the nodes rumi constrained.
- `run_steady_meshed_exporting(step, &MeshSpec, &SteadyLoads, ExportDetail, runs_root)` and
  `run_steady_on_mesh_exporting(&VolumeMesh, &RunId, &SteadyLoads, ExportDetail, runs_root)`: `run_steady_meshed`
  and `run_steady_on_mesh` with the loads as one `SteadyLoads` (below) and `export.json`
  carrying as much as the `ExportDetail` asks (ADR-0062; re-exported from `rumi-mesh`): `Faces` is the same run,
  id and bytes; `Stress` adds each face's `region`; `Regions` adds each region's `nodes`, `xyz_mm`, `cells` and
  `T_K`. The detail is a run input unless `Faces`.
- `SteadyLoads { fixed, fixed_faces, convection, flux, power, k, q, source }`: a steady run's loads. `fixed`,
  `convection`, `k` and `q` are `run_steady_on_mesh`'s arguments; the rest are the loads by face name of
  roadmap row `loads-by-face` (R14), each a run input only when given, so a run without them keeps
  `run_steady_meshed`'s id:
  - `fixed_faces: &[(String, Temperature)]`: every node of each named boundary tag, of any shape (a
    cylinder's rim), is held; a node given two temperatures, by names or by a name and a plane, is
    `Error::Failed` (`face selection`).
  - `flux: &[Flux { face, q: HeatFlux }]`: `q` W/m² into the body through the tag (`rumi_fem::FluxFace`);
    on a curved tag it acts on the mesh's flat triangles, so the heat put in is `q` times their area.
  - `power: &[Power { face, p: HeatFlow }]`: exactly `p` W through the tag, as the uniform flux `p / A`
    over the tag's mesh area.
  - `source: Option<&HeatField>`: a heat source as a field, `HeatField { origin, spacing, counts, values }`,
    a regular grid in the geometry's frame with `values` in W/m³, x fastest; sampled trilinearly at every
    mesh node and added to `q`. A mesh node outside the grid (by more than `COINCIDENT`) is `Error::Failed`
    (`heat source`) naming the node, never a silent zero. `HeatField::check()` is the grid's own check (counts,
    spacing, origin, value count, finite values); the run makes it, and a caller makes it first to refuse a
    request before meshing (`rumi-cli` does).
    A name no boundary tag has is `Error::Failed` (`face selection`) listing the known tags; so are a tag with
    a flux (or a power) twice and a flux or power on a tag whose every node is fixed. A flux, a power and a
    film may share a tag. `reactions.json` gains each flux or power tag's heat put in (W); a tag that is also
    convective holds the sum, so the file's values still sum to minus the heat generated.
- `run_steady_meshed_general(step, &MeshSpec, &SteadyLoads, ExportDetail, tensors: &BTreeMap<String, ConductivityTensor>, runs_root)`
  and `run_steady_on_mesh_general(&VolumeMesh, &RunId, ..)` (roadmap row `materials-2`, ADR-0065): the
  `_exporting` runs with a conductivity tensor per region, symmetric and positive definite in a material
  frame (`rumi_fem::ConductivityTensor`, heat flux `q = −K ∇T`). A region is isotropic unless it is in
  `tensors`: every region of the mesh is in exactly one of `loads.k` and `tensors`, and a
  region in neither or a key naming no region is `Error::Failed` (`material`) naming it; a region in both, or a
  tensor that fails `ConductivityTensor::check`, is `Error::Failed` (`conductivity tensor`; `invalid_request` over
  MCP), before the run directory exists. `tensors` is the run input
  `conductivity_tensor` only when it is not empty, so with an empty map this is the `_exporting` run, id and
  bytes (`tests/conductivity_tensor.rs::no_conductivity_tensor_is_the_run_as_before`). `SteadyLoads` gained
  no field, because it is built by struct literal at every call.
- `run_steady_meshed_joined(step, &MeshSpec, &SteadyLoads, ExportDetail, tensors, joints: &[Joint], runs_root)` and
  `run_steady_on_mesh_joined(&VolumeMesh, &RunId, .., joints, runs_root)` (roadmap row `interface-layers`,
  ADR-0067): the `_general` runs with a thin conducting joint between two regions. `Joint { between: [a, b], h }`
  (`HeatTransferCoeff`, W/(m²·K)) carries the flux h (T_a − T_b) from a to b across the conformal interface of
  regions `a` and `b`, which the run splits (`rumi_mesh::split_interfaces`, in the joints' order) before it
  solves: b's side gets its own nodes, so the temperature jumps there. In a debug build each region of the split
  mesh, with its side of the interface as a face, then passes every `rumi-validate` mesh check on its own
  (`rumi_validate::failing_region`; ADR-0067), or the run is `Error::Failed` (`split mesh`) naming the region
  and the report, and no run is written; a release build checks nothing there. An h not positive and finite, an unknown region, `a == b`, two
  regions that share no triangle (or a pair split already) is `Error::Failed` (`joint`; `invalid_request` over MCP)
  before the run directory exists. Joints on a mesh with hexes or wedges are `Error::NotImplemented`
  (`a joint on a mesh with hexes or wedges`; `not_implemented` over MCP), before the split. `joints` is the run input `joints` (`[{"between": [a, b], "h_W_m2K": h}]`, in
  the request's order) only when it is not empty, so with none this is the `_general` run, id and bytes
  (`tests/joints.rs::no_joint_is_the_run_as_before`). With joints every file is on the split mesh: `nodal.json`,
  `result.vtk` and `export.json` keep every original node id and add the copies after them (copy `first + i` at
  the place of node `copied[i]`), and a face or region on side b names the copies. `interfaces.json`, written
  only with joints, lists each split (`rumi_mesh::SplitRecord`) with its `h_W_m2K` and `heat_flow_W`, the heat
  through the joint from a to b. The joint is integrated on the interface's corner triangles (Tri3), Tet10
  included, since conduction solves on the corners (ADR-0024). `Joint`: defined here (region names are the
  run's business); the kernel is `rumi_fem::Joint`.
- `run_steady_on_mesh_tied(&VolumeMesh, &RunId, &SteadyLoads, ExportDetail, tensors, joints, ties: &[Tie], runs_root)`
  (plan 3227, ADR-0079): `run_steady_on_mesh_joined` plus ties, each `Tie { slave, master }` (re-exported from
  `rumi-fem`) a pair of boundary face tags whose slave nodes take the temperature interpolated on the master's
  faces, triangles and quads (`rumi_fem::tie_rows`, `Tri3` on the corner nodes, Tet10 included; `solve_conduction_constrained`).
  A slave carries no reaction: its heat moves to the masters holding one. `ties` is the run input `ties`
  (slave and master names, in order) only when not empty, so with none this is the joined run, id and files.
  A slave node a fixed face or plane also holds (`... of tie <slave>→<master> is also held by fixed face <tag>`),
  a node the slave of two ties, a slave off every master face's plane by more than `COINCIDENT` or beside every
  master face by more than the tie's reach (`TIE_REACH` times the nearest edge), or a tag the mesh lacks is `Error::Failed`
  (`tie`) before the run directory exists; a master quad is interpolated bilinearly (`Quad4`), and ties with `tensors`, or a master quad
  off its plane by more than `COINCIDENT` (row AY), are `Error::NotImplemented`. Tests: the inline `tie` tests and `tests/tied_bar.rs`.
- `ConductivityTensor`, `MaterialFrame`: re-exports from `rumi-fem`.
- `FacePlane { axis, at }`: the axis-aligned plane whose boundary faces are selected. `Axis`: X, Y, Z.
  Both are defined in `rumi-mesh` and re-exported here.
- `RunId`: re-export of `rumi_jobs::RunId`, the run's directory name under `runs_root`.

## Test

`cargo test -p rumi-thermal`. Unit tests use a hand-built cube (no Gmsh). The acceptance tests `tests/o1_bar_steady.rs` (plan #4)
and `tests/o2_rod_generation.rs` (plan #25 O2: uniform `q`, both ends at 300 K, the parabola q·z·(L − z)/(2k)),
`tests/two_slab.rs` (plan #60 O1: `metal` under `glass`, series conduction through a composite wall) and `tests/sphere_convection.rs` (plan #133 O3: a sphere with
uniform `q` cooled by convection, against the radial closed form and the energy balance) and
`tests/convective_flow.rs` (plan #186 O1: a convective tag sharing an edge with a fixed tag reports its Robin
flux h·A·(T∞ − T̄), the fixed tag its negative),
and `tests/export_fields.rs` (roadmap row `export-fields`, R13: the Tet10 bar's linear profile read back from the
export's region at every node, mid-edge nodes included, and the default detail the run `run_steady_meshed` gives)
and the row `loads-by-face` tests: `tests/face_loads.rs` (R14: the bar with one end held and a flux into the
other, T0 + q″ z / k and the held end's −q″ A; a power as the flux P / A; no load by face is the run as
before), `tests/source_field.rs` (R14: the bar with the source q0·exp(−a z) on a grid against the slab's closed
form; a grid short of the part is an error) and `tests/curved_faces.rs` (the mirror blank's rim held by name
under a uniform source, q (a² − r²) / (4k); a flux or a power with a film on the sphere, uniform at
T∞ + q″ / h or T∞ + P / (h A))
need `gmsh` on `PATH` (`tools/oracle-gmsh/requirements.txt`). Tolerances: `tests/tolerances.rs`.
`tests/conductivity_tensor.rs` (row `materials-2`): the series wall of `two_slab.step` with the metal as a
tensor of principal values 40, 15 and 4 W/(m·K) conducts with the value along the wall's normal (4 in the
part's axes or turned about z, 40 with its axis 1 along z), node temperatures and end heat flows against the
closed form; an empty map is the run as before, id and bytes; each refusal leaves no run directory.
`tests/joints.rs` (row `interface-layers`): `two_slab.step` held at 300 K and 400 K with a joint of 500 W/(m²·K)
between `metal` and `glass`, Tet4 and Tet10: every node of `nodal.json` (copies included) on the wall-with-a-joint
profile, the joint's heat flow in `interfaces.json`, the regions of `export.json` sharing no node; no joint is the
run as before, id and bytes; each refusal leaves no run directory.
