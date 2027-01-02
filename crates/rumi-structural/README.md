# rumi-structural

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

Linear static thermo-elasticity on a Tet4 or Tet10 mesh, with or without Hex8, Wedge6 and Pyramid5 cells: a thermal run's nodal temperatures in, nodal displacements
on tagged faces out, written as a provenance run (ADR-0010) whose upstream is the thermal run. Walking
skeleton of plan #4. Depends on `rumi-fem`, `rumi-mesh`, `rumi-mesh-gmsh`, `rumi-jobs`, `rumi-core`, and `rumi-validate` (debug
builds check a split mesh, ADR-0067; the user approved the edge 2026-12-08); never on `rumi-thermal`.

## Key types

- `run_static(thermal_run, &StaticInput, &StaticOptions, runs_root) -> Result<RunId, Error>`: the one static entry
  point (ADR-0074; it replaced `run_static_with`, `_exporting`, `_opts`, `_general`, `_bonded` and their `_on_mesh`
  forms). Every optional input is a field of `StaticOptions`, whose default is the plain run; a run's inputs, id
  and files depend on the values given, not on how. `input.materials`
  is a `&BTreeMap<String, ElasticMaterial>` keyed by region name (the part's STEP name, or `gmsh:<volume tag>`
  for an unnamed part), as `rumi_thermal::run_steady_from_step` takes conductivity; a region with no material,
  or a material for no region, is `Error::Failed`. Thermal
  strain `alpha (T - t_ref)` per region and the uniform body force `body_force` (`[BodyForce; 3]`, N/m³, ρg for gravity;
  a consistent load at every node, `rumi_fem::solve_elastic`) as the loads, each `(FacePlane, Axis)` roller fixing that component of u to zero
  on the faces in the plane. Reads the mesh from the thermal run's upstream mesh run with `rumi_mesh_gmsh::open_mesh` (so regions carry
  `names.json`'s names), or takes `options.mesh`, and T from the
  thermal run's `nodal.json`; writes `nodal.json` (`id`, `xyz_mm`, `u_mm`) and `fields.json` (per face tag:
  `nodes`, `xyz_mm`, `u_mm`), `stress.json` (per cell, in ADR-0058's order: tets, then hexes, then wedges, then
  pyramids, `id` the position in that order, so the order says the kind: `id`, `region`, `sigma_Pa` (Voigt
  `[xx, yy, zz, xy, yz, zx]`, `rumi_fem::element_stress`; every cell but a tet gives its centroid stress), `von_mises_Pa` and `principal_Pa` (ascending); Tet4
  stress is constant per element; on a Tet10 mesh it is one stress per tet at its centroid (ADR-0024); a non-finite element stress value is `Error::Failed`, `element stress`; a run
  writes no nodal stress unless `nodal_stress: true`, which adds the per-region nodal stress,
  `stress_nodal.json`, where a non-finite nodal stress value is `Error::Failed`, `nodal stress`; a non-finite u component is `Error::Failed`, `elastic solve`, naming its node and component), `export.json` (ADR-0018: the same per face, with `run`, `upstream` (the thermal
  and mesh runs) and `frame`; `rumi_mesh::write_export`) and `result.vtk` (point data `T_K`, `u_mm`). Run inputs `rollers`, `material`,
  `body_force`, `mounts` and `nodal_stress`; upstream the thermal run.
- Mounts (ADR-0019): rollers and mounts become displacement constraints (rollers first, then mounts in order). A repeated call of the same build reuses the complete run (`Run::start`, `run.hit`) and writes nothing; a thermal run, or its mesh run, rewritten since is `Error::Failed` `stale run`. A mount naming no face tag (the error lists the known ones), a
  face mount whose tag has no node (the error names the mount), a point mount on no mesh node within
  `rumi_core::tolerance::COINCIDENT`, a point mount with a non-finite coordinate, a point mount within `COINCIDENT`
  of more than one node (the error names the node ids), a mount whose `u` gives none of x, y, z ("no component
  given"), a mount whose `u` gives a non-finite value (the error names the mount, the axis and the value), or a
  component two constraints give different values is `Error::Failed`, `mount`; constraints that leave a rigid-body
  motion (none at all included) are
  `Error::Failed`, `elastic solve`. Run inputs `rollers`, `material`, `body_force`, `mounts` and `nodal_stress`.
  `nodal_stress: true` also writes `stress_nodal.json` beside `stress.json` (per region: `nodes` ascending and,
  in the same order, `sigma_Pa`, `von_mises_Pa`, `principal_Pa`, each the volume-weighted mean of that region's
  cells at the node, every cell but a tet with its centroid stress, `rumi_fem::nodal_stress`; an interface node has one
  value per region); a non-finite value is
  `Error::Failed`, `nodal stress`. `export.json` is unchanged (ADR-0018). `stress_nodal.json` is deprecated
  (the user, 2026-12-08; ADR-0062): use the export's regions (`ExportDetail::Regions`), whose `sigma_Pa` is each
  tet's stress taken at the node (every cell but a tet gives its centroid stress); the mean of centroid stresses reads low on a face under bending (0.56 of
  the face's stress on the window of `tests/window_pressure.rs`). It is still written, unchanged, when asked for.
- `options.mesh: Option<&VolumeMesh>`: the caller opens the thermal run's one upstream mesh run by its mesher
  (`rumi_mesh_gmsh::open_mesh`, `rumi_mesh_inhouse::open_mesh`) and passes it; the run, files and refusals are
  those of the run without it, which opens the mesh with `rumi_mesh_gmsh::open_mesh`.
- `StaticInput`: `t_ref`, `materials`, `body_force`, `rollers`, `mounts: &[Mount]`, `nodal_stress: bool`.
- `StaticOptions`: `export`, `pressure`, `gravity`, `general`, `bonds`, `pretension`, `ties`, `mesh`, `time`, each below; `StaticOptions::default()`
  is none of them.
- `time: Option<Time>` and `stored_time(&Run, Option<Time>) -> Result<Option<String>, Error>`: a thermal run made by
  `rumi-thermal-transient` needs a `time` whose key (Rust's `{}` text of the `f64`) is in its `times.json` `keys`, and the
  structural run reads `t/<key>/nodal.json` and adds the run input `time` (the key); any other thermal run refuses a
  time. Each refusal is `Error::Failed { what: "time" }` (`thermal run <id> is transient: time_s is required; stored: 5, 20`, `time_s 7 is not stored; stored: 5, 20`, `time_s given to a steady thermal run`), checked after the
  run is opened and before the `stale run` check; a `times.json` that does not read or parse is `io`. With no time,
  a steady run keeps its id.
- `Mount`: `Face { name, u }` (every node of the boundary tag `name`, mid-edge nodes of a Tet10 mesh included, Gmsh: `names.json`'s name or `gmsh:<id>`; in-house: `brep:<i>`, `brep:<k>:<i>` or a face's own tag) or
  `Point { at, u }` (the mesh node at `at`, a Tet10 mid-edge node included) or `NearPoint { at, within, u }` (the node nearest `at`, the
  lowest-numbered of equals, within `within`: above 0 and at most the mesh's largest element, else `Error::Failed` `mount` naming `within_mm`; the run's `mounts.json` lists
  each one's node, place and distance, and a run without a `NearPoint` has no such file); `u: [Option<Length>; 3]` gives the x, y, z components in mm, `None`
  leaving one free. Fixed is a `Face` with all three zero; kinematic 3-2-1 is three `Point`s.

```rust,ignore
let run = run_static(
    &thermal,
    &StaticInput {
        t_ref,
        materials: &m,
        body_force: [BodyForce::new(0.0); 3],
        rollers: &[],
        mounts: &[Mount::Face { name: "metal:bottom".into(), u: [Some(Length::new(0.0)); 3] }],
        nodal_stress: false,
    },
    &StaticOptions::default(),
    root,
)?; // the run dir holds nodal.json, fields.json, stress.json, export.json, result.vtk
```

- `options.export: ExportDetail`: `export.json` carrying as much as the `ExportDetail` asks (ADR-0062; re-exported from
  `rumi-mesh`). `Faces` is the same run, id and bytes. `Stress` adds, per face, its `region`, the `T_K` the run
  was solved with and `sigma_Pa` (each of the region's tets' stress evaluated at the node itself and each of its
  other cells' centroid stress, their volume-weighted mean, `rumi_fem::stress_at_nodes`: on a face of tets,
  the stress on the face; `stress_nodal.json` keeps the mean of centroid
  stresses, `rumi_fem::nodal_stress`), and per region
  `peak_tensile_Pa` (the largest principal stress of that stress over its nodes) and `peak_tensile_node`, and `reactions`:
  the force each roller and each mount applies to the body (`rumi_fem::reactions` summed over the components it
  holds; a component two supports hold is the first one's). `Regions` adds
  each region's `nodes`, `xyz_mm`, `cells`, `T_K`, `u_mm` and `sigma_Pa`. The detail is a run input unless
  `Faces`; a non-finite nodal stress is `Error::Failed`, `nodal stress`.
- Folded elements (ADR-0099): a Tet10 mesh with an element that a curved edge folds where the run reads it is `Error::Failed`,
  `invalid mesh`, naming the element, before the run starts. `Faces` reads less than `Stress` and `Regions`, which need the stress at
  the nodes, so a mesh folded only at a node still gives its displacement; `run_modal` also reads the mass matrix's points. When the run
  opens the Gmsh mesh itself (`options.mesh` is `None`, `run_modal`), `open_mesh` refuses one folded for a displacement first: `mesh run`.
  `tests/folded.rs` bends one element by a known amount.
- Loads by face (roadmap row `loads-by-face`, R14):
  - `options.pressure: &[Pressure { face, p: Stress }]`: `p` on every boundary triangle of the tag, positive pushing into
    the body, as a consistent load (`rumi_fem::pressure_load`; on a Tet10 mesh the curved Tri6). A name no tag
    has (the error lists the known ones) or a tag listed twice is `Error::Failed`, `face selection`; a non-finite
    `p`, or a tag with a triangle that is not a face of exactly one tet (a face between two elements), is
    `Error::Failed`, `pressure`, naming the tag. Each is refused before the run starts
    (`tests/pressure_interior.rs`).
  - `options.gravity: Option<Gravity { g: [Acceleration; 3], density: &BTreeMap<String, Density> }>`: every tet carries
    its region's `density × g` (`rumi_fem::ExtraLoads::tet_body_force`), on top of `StaticInput::body_force`. A
    region with no density, or a density for no region, is `Error::Failed`, `material`; a non-finite `g` or a
    negative or non-finite density is `Error::Failed`, `gravity`.
    Each is a run input (`pressure`, sorted by face; `gravity`) only when given, so a run without them keeps its
    id. The stress and the export's `reactions` come from the solve with the loads (`rumi_fem::reactions_with`):
    a support's reaction balances the pressure and the weight it carries.
- `constraints(&VolumeMesh, rollers, mounts) -> Result<Vec<(usize, Axis, Length)>, Error>`: the eliminated
  `(node, axis, u_mm)` list `run_static` solves with (rollers first, u zero, then mounts in order, each
  component once; wraps `mount::resolve_owned`), with the same `Error::Failed` cases (`face selection` for a roller
  plane with no face, `mount` for a bad or conflicting mount). A cross-check (`rumi-ccx`) writes these
  nodes and components instead of re-deriving them.
- `options.general: Option<&BTreeMap<String, GeneralMaterial>>` (roadmap row `materials-2`, ADR-0065): a general
  material per region: a 6 × 6 stiffness, an expansion tensor or
  an expansion table, and a material frame (`rumi_fem::GeneralMaterial`). A region is isotropic unless it is
  in `general`: every region of the mesh is in exactly one of `input.materials` and `general`, and a region
  in neither or a key naming no region is `Error::Failed` (`material`) naming it. A region in both, a
  material that fails `GeneralMaterial::check`, or an expansion table that does not hold `t_ref`, is refused
  (`general material`, naming the region; `invalid_request` over MCP) before the run directory exists; a nodal temperature outside a table is
  known only once the thermal run is read, so it fails as `elastic solve` naming the node and the
  temperature, and leaves no run. `general` is the run input `general_material` only when it is not empty,
  so with none or an empty map this is the run without it, id and bytes
  (`tests/general_material.rs::no_general_material_is_the_run_as_before`). With a general material every
  region is solved through `rumi_fem::solve_elastic_general` (an isotropic region as its isotropic
  stiffness). `u_mm`, `stress.json`, `stress_nodal.json` and the export's `sigma_Pa` stay in the part's
  frame; `MaterialFrame::stress_in_frame` reads one along the material axes.
- `options.bonds: &[Bond]` (roadmap row `interface-layers`, ADR-0067): a thin elastic bond between two regions. `Bond { between: [a, b], layer: BondLayer }`;
  `BondLayer { k_n, k_s, thickness, alpha }` (`StiffnessPerArea` Pa/m, normal and shear; mm; 1/K) stores
  ½∫[k_n (δ_n − α t ΔT)² + k_s |δ_t|²] dA, δ the jump from a to b and ΔT the mean of the two sides' temperatures
  against `t_ref`. `BondLayer::disc(e, Compressibility, radius, thickness, alpha)` and `apparent_modulus` give
  k_n and k_s for a bonded elastomer disc (Gent–Lindley; `rumi-fem`'s README). The run splits as the thermal run
  split: each joint of the thermal run (its `interfaces.json`) must be a bond with the same `between` in the same
  order, and the structural run splits those first, then the remaining bonds, and checks its splits equal the
  thermal run's; a copy the thermal run did not make takes the temperature of the node it copies. In a debug build
  each region of the split mesh then passes every `rumi-validate` mesh check on its own
  (`rumi_validate::failing_region`, ADR-0067), or the run is `Error::Failed` (`split mesh`) naming the region
  and the report; a release build checks nothing there. A thermal run
  with a joint and no bond there (by any `run_static`), a `k_n` not positive and finite, a `k_s` negative or not
  finite, a `thickness` negative or not finite, an `alpha` not finite, or a split refused is `Error::Failed`
  (`bond`, naming the bond or the joint; `invalid_request` over MCP), and no run is written. The bond's values
  are refused before the run starts; the thermal run's `interfaces.json` is read, and the mesh split, only on a
  miss, after the stale check, so a rewritten `interfaces.json` is `stale run` and a hit pays for no split
  (`tests/bonds.rs::a_rewritten_interfaces_json_under_a_thermal_run_is_stale`). `bonds` is
  the run input `bonds` only when it is not empty, so with none this is the `_general` run, id and bytes
  (`tests/bonds.rs::no_bond_is_the_run_as_before`). Every file is on the split mesh, original ids first and the
  copies after; `interfaces.json` lists each split with its `bond` (`between`, `k_n_Pa_m`, `k_s_Pa_m`,
  `thickness_mm`, `alpha_1_K`). The reactions include the bonds. `Bond`: defined here; `BondLayer`,
  `Compressibility`, `apparent_modulus`, `apparent_modulus_with`, `UNFILLED_BETA`: re-exports from `rumi-fem`.
- `options.ties: &[Tie]` (plan 3227, ADR-0079): `Tie { slave, master }`, two boundary face tag names of the run's mesh
  (`rumi_fem::Tie`, re-exported). Each slave node is held to the master tag's faces by `rumi_fem::tie_rows` (3
  components; a master quad by Quad4, a master triangle by Tri6 on a Tet10 mesh, Tri3 on Tet4),
  solved with `rumi_fem::solve_elastic_constrained`; a slave node
  carries no reaction (`reactions_constrained`). `ties` is the run input `ties` only when not empty, so with none the
  run keeps its id (`src/lib.rs` tests `no_ties_keeps_the_run_id_and_writes_no_input`). `Error::Failed` (`tie`): a
  slave node component a roller or mount also holds (`slave node <i> of tie <slave>→<master> is also held by mount <name or index> or roller <index> (component <c>)`), a slave node two ties share (names both), a row clash the solve finds, and what `tie_rows` refuses (a
  slave off every master face's plane by more than `COINCIDENT` or beside every master face by more than the tie's
  reach, `TIE_REACH` times the nearest edge; an unknown tag). `Error::NotImplemented`: a tie with a non-empty `general`, and a
  master quad off its plane by more than `COINCIDENT` (row AY); a master quad is interpolated bilinearly. `tests/tied_bar.rs` is the Tet10 bar of two blocks (O1, O4).
- `options.pretension: &[Pretension]` (plan 3304, ADR-0079): `Pretension { between: [a, b], force: Force }`, a bolt's
  tension through the cut between two regions. Each cut splits after the bonds in the one ordered split list
  (b's side gets the copies; a support on b's side fixes them: hold a's side or swap `between`), its copies are held
  to their originals by `rumi_fem::pretension_rows` and the cut's gap force is -F (`g_mm` < 0 under tension). The run
  writes `pretension.json` (`[{between, force_n, normal, area_mm2, g_mm}]`); `interfaces.json` lists the split with
  a `pretension` index and no `bond`. `pretension` is the run input `pretension` only when not empty, so with none the
  run keeps its id (`tests/pretension.rs::no_pretension_keeps_the_run_id`). `Error::Failed` (`pretension`, naming
  `pretension[i]` and the pair): a force not positive and finite, `a == b`, a pair an earlier `pretension[k]` names (either order), a pair a bond or a thermal joint names, a split that
  fails, a support holding a copy (checked before the solve). `Error::NotImplemented`: a pretension with a non-empty
  `general`. `tests/pretension.rs` is the bar of two regions (`g` = -FL/(EA), uniform F/A).
- `GeneralMaterial`, `EngineeringConstants`, `Expansion`, `ExpansionCurve`, `MaterialFrame`: re-exports from
  `rumi-fem` (its README says what each holds and checks).
- `ElasticMaterial`: re-export of `rumi_fem::ElasticMaterial` (`e`, `nu`, `alpha`).
- `FacePlane`, `Axis`: re-exports from `rumi-mesh`. `RunId`: re-export of `rumi_jobs::RunId`.
- Modes (roadmap row `modal`, ADR-0066): `run_modal(mesh_run, &ModalInput, runs_root) -> Result<RunId, Error>`
  opens a Gmsh mesh run and calls `run_modal_on_mesh(mesh, mesh_run, &ModalInput, runs_root)`, a run of tool
  `rumi-modal` whose upstream is the mesh run. `ModalInput { materials, density, rollers, mounts, modes, base_shake: Option<&BaseShake> }`: the supports hold components (a mount that moves one is refused, `mount`);
  run inputs `material` (e and ν only), `density`, `rollers`, `mounts`, `modes` and, when given, `base_shake`.
  It writes `modes.json` (`total_mass_kg`, `rigid_modes`, `iterations`, per mode `frequency_Hz`,
  `participation`, `effective_mass_kg` and the cumulative `effective_mass_fraction`, and with a shake
  `base_shake`), `fields.json` (per boundary tag, mid-edge nodes included, `mode_shapes` and with a shake
  `u_rms_mm` and the area-mean `u_mean_rms_mm`) and `export.json` (`rumi_mesh::write_export_modal`).
  Refused before any run: `material` (a region with no material or density, or a density that is not
  positive), `modes` (0), `base shake` (`BaseShake::check`), `mount`; refused with no run left:
  `modal solve`, and `base shake` for a body with a rigid-body mode. `BaseShake`, `Spectrum`, `Modes`,
  `MassQuadrature` and `solve_modes_with` are re-exports from `rumi-fem`.
- Hexes, wedges and pyramids (ADR-0058, ADR-0106, plans 3390 and 3571): every file a run writes covers them
  (`stress.json`, `stress_nodal.json`, `fields.json` with quad faces, `export.json` at each detail, `reactions`
  included, and `result.vtk`), with rollers, mounts, ties and the uniform `body_force`. Where a Tet10 shares an edge
  with a hex, wedge or pyramid, the run adds the rows of `rumi_fem::shared_edge_rows` itself (the edge's mid-edge
  node is the mean of its two ends) to the solve and the reactions; they follow from the mesh, so they are no run
  input and no file. A roller or mount on such a node is `Error::Failed` (`mount`) naming the node, the support and
  the edge's ends, before the run starts (`tests/joined_bar.rs`). The tet-only loads are
  `Error::NotImplemented` naming the load, before any run is opened or solved: `pressure` (on a tag with quads,
  and on a triangle tag too), `gravity` (a per-tet body force), `bonds`, `pretension` and a non-empty `general`.

## Test

`cargo test -p rumi-structural`. The acceptance tests `tests/o2_free_expansion.rs` (plan #4) and
`tests/o4_gravity_column.rs` (plan #25 O4: the bar on three rollers, ν = 0, under b = (0, 0, −ρ|g|), against
the column sag −ρ|g|·(L·z − z²/2)/E) run `rumi-thermal` (a dev-dependency) to make the thermal run, so they need `gmsh` on `PATH`
(`tools/oracle-gmsh/requirements.txt`). `tests/bimaterial_column.rs` (plan #60 O2: the `two_slab.step` `metal` under
`glass` column at uniform ΔT on rollers at the base and all four sides, ν = 0, against the piecewise-linear
u_z with each part at its own α) needs it too, as does `tests/bimaterial_stress.rs` (plan #133 O4: the same set-up,
reading `stress.json` against σ_xx = σ_yy = −EαΔT per part, σ_zz = 0, no shear), and so do `tests/kinematic_mount.rs`
and `tests/face_mounts.rs` (plan #186 O4 and O5: a 3-2-1 point mount and face mounts by name; `face_mounts.rs` also
checks that no constraint at all fails as `elastic solve`), and `tests/triplet_run.rs` (plan #453 O1: the scripted
triplet `triplet.step` at uniform ΔT on a roller and two point mounts, free expansion at every node and on `opt:0` ...
`opt:5`), and plan #453 O2 in the same file (`triplet_run_exports_fields_on_optical_faces`: the triplet at 1 mm with
6061-T6 from `rumi-materials` (a dev-dependency, `lookup` at 293.15 K) for the barrel and N-BK7 by value for the lenses,
bottom 293.15 K and top 313.15 K; each `export.json` against ADR-0018 and `export.schema.json`, and the heat in
equals the heat out; about a minute), and so do plan #472's `tests/cantilever.rs` (O1: the Tet10 bar clamped at
z = 0 under a lateral body force, its mean tip u_x against Timoshenko's wL⁴/(8EI) + wL²/(2κGA) within
`CANTILEVER_TIP_REL`; about 12 s in debug, and it prints Tet4's tip at the same size) and `tests/constrained_bar.rs`
(O2: the Tet10 bar held at both ends and heated, every node's u and every tet's σ against the uniaxially constrained
closed form). Roadmap row `mirror-under-load` (R12) adds `tests/mirror_under_load.rs`: the flat mirror of
`fixtures/mirror/` (Tet10) held on its rim under its own weight, `opt:0`'s u_z against the simply supported plate
with the shear term within `MIRROR_SAG_REL` at 10 mm and 5 mm (`RUMI_MIRROR_SIZES=2.5` adds a size by hand: the file's
two tests then take a bit over a minute and about 4 GB on a 16 GB Mac), and free under a 1 K front-to-back gradient, the
spherical bow of curvature α ΔT / h within `MIRROR_BOW_REL` with no stress; about 30 s. Roadmap row `export-fields`
(R13) adds `tests/export_fields.rs`: the
constrained bar's stress E α ΔT read back from `export.json` on every face and at every node of the region, its
peak tensile stress zero, its end rollers' reactions ±E α ΔT A, both readers on the file, and the default detail the run and file of `run_static` with the default options
gives. Roadmap row `loads-by-face` (R14) adds `tests/window_pressure.rs`: the same blank at 5 mm, held on its rim,
under 1e5 Pa on its back: `opt:0`'s u_z against the simply supported plate within `MIRROR_SAG_REL`, the exported
`sigma_Pa` near the axis against the plate's bending stress averaged as the export averages it (within
`WINDOW_STRESS_REL`; the exported value at the centre is 0.56 of the face's 3 (3 + ν) p a² / (8 h²), see
`agent_docs/knowledge/11-quirks.md`), and the rim's reaction p π a²; about 15 s. And `tests/column_loads.rs`: the
`two_slab.step` column with a density per region (the base's reaction g Σ ρ_i V_i and u_z against the two
parabolas), pressed on `glass:top` (uniaxial compression, exact), and the options' run ids and refusals. And
`tests/disc_compression.rs` (R13's disc): the disc of `fixtures/disc/` pressed on its top flat and held on its
bottom one, σ_xx − σ_yy read from the export on `disc:front` and `disc:back` within 10 mm of the axis against the
point-load field, 8P/(πDt) at the centre, within `DISC_STRESS_REL`, and the held flat's reaction P; about 5 s.
Tolerances: `tests/tolerances.rs`.
`tests/general_material.rs` (row `materials-2`): the two-part column of `two_slab.step` held on its sides
and base and heated uniformly, with an orthotropic `metal` (in the part's axes, Tet4, and with its axis 1
along the column, Tet10) and the `glass` isotropic the old way, then as a stiffness with an expansion table:
u, element stress and the export's face `sigma_Pa` against the compliance closed form; the whole column
free in a frame turned 30 degrees expands as `R diag(α ΔT) Rᵀ`; an empty map is the run as before, id and
bytes; and each refusal leaves no run directory.
`tests/bonds.rs` (row `interface-layers`): on `two_slab.step`'s thermal run with a joint between `metal` and
`glass`, a bond of thickness 0.1 mm and α 2e-4 /K between the stiff blocks of zero expansion, `metal`'s base held:
`glass` moves rigidly by α t ΔT (ΔT the mean of the joint's two sides against `t_ref`, from the wall's closed
form), Tet4 and Tet10, the structural run on the thermal run's split and temperatures; the same bond with no
joint (the copies at their nodes' temperatures); a joint with no bond, or a bad bond, refused with no run
directory; no bond is the run as before, id and bytes. Needs `gmsh`.
Roadmap row `modal` (R16, ADR-0066) adds `tests/modal_run.rs`: `bar.step` (Tet10 at 5 mm) clamped at its
base, the two bending modes against Euler–Bernoulli within `MODAL_RUN_BENDING_REL`, the run's files
read back, the free end's node RMS under a shake within `TIP_FACE_UNIFORM_REL` of the face's mean RMS, a
repeated request reusing the run; the free bar's six rigid modes, and a shake of it refused with no run; and
each refusal before the run. Its unit test `a_face_mean_is_exact_for_the_element_s_field` checks the face
mean's weights on a rectangle.
