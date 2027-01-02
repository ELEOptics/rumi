# Agent guide

How to run a mesh, thermal and structural analysis with the `rumi` command line or the MCP servers, and what
to check after each step. The tool names and error kinds below are held to the code by
`crates/rumi-cli/tests/contract.rs::guide_matches_tools`. The full request and result contract is
`agent_docs/specs/E8-01-mcp-tools.md`.

## Sequence

Run the tools in this order; each takes the run id of the one before it.

1. `mesh` a STEP file, with the `order` that the last step needs (under Tools below). Check: it prints a 64-hex run id and
   exits 0.
2. `inspect` that mesh run (a Gmsh or an in-house mesh run). Check: the first report line says `no violation`, and the worst tets
   (smallest aspect ratio, widest dihedral angle) are not slivers.
3. `thermal_steady` on the same `mesh` object. Check: a run id. The mesh run of step 1 is reused, not meshed again: its
   upstream is that run (same request, same id).
4. `structural_static` with `thermal_run_id` set to step 3's id (its mesh run may be a Gmsh, an in-house or a `hex-lenses` run). Check: a run id, and `nodal.json` in its run
   directory holds `u_mm` at every node; compare it with a closed form when you have one.

Rules for every call:

- Units are in the field names: mm, K, Pa, W. Axes are `x`, `y`, `z`.
- A run id is a hash of the request and its upstream runs: the same request gives the same id, anywhere.
- Paths in a request (`step_path`) are relative to the working directory. A `<stem>.faces.json` beside the
  STEP names its faces, and a `<stem>.heal.json` drops or cuts solids before meshing (`agent_docs/oracles/gmsh.md`); a region or face without a name is `gmsh:<id>`. These are the `gmsh` mesher's: `mesher: inhouse` reads neither file and refuses a STEP that has one, so a STEP with a face map beside it meshes in-house from a copy without it; its faces are `brep:<i>` (`brep:<k>:<i>` with several solids) or a face's own tag, never `gmsh:<id>`.
- Runs are written to `<runs>/<run id>/` (`--runs`, default `runs`). Every run holds `manifest.json`
  with its `upstream` run ids.
- A failure prints `error: <kind>: <detail>` on stderr and exits 1; a bad command line is `error: usage: ...`
  and exits 2. Over MCP it is a tool result with `isError: true` and `{"kind", "detail"}`. Fix the request and
  call again; nothing is half-written for you to clean up.
- A run of the same build and request is reused, never rewritten (`hit`). To recompute one, delete `<runs>/<id>` and call again. A runs root from before this reuse rule is rebuilt once: its runs are computed again on the first call.
- Gmsh (`python3` with `gmsh` on `PATH`) is needed by `mesh`, `thermal_steady` and `thermal_transient` with `mesher: gmsh` (the default) only; `mesher: inhouse` needs no Gmsh.

## Tools

`rumi tools` prints these with their JSON Schemas. `rumi <tool> <request.json> [--runs <dir>]` runs one; `-`
reads the request from stdin.

| Tool | Request | Prints |
| -- | -- | -- |
| `mesh` | `step_path` or `parts` (parts built from parameters, `mesher: inhouse` only: `kind` `disc`, `capped_disc`, `barrel`, `spacer` or `retainer`, a `name`, and the fields `rumi tools` lists; a disc's front and a capped disc's caps are the `front_tag` and `back_tag` you give, such as `opt:0` (default `<name>:front`, `<name>:back`), every other face `<name>:<face>`; Tet4 or Tet10), `size_mm` (the target edge length, not a bound on every edge: Gmsh's `Mesh.MeshSizeMax`; in-house, curves are cut to at most it, and the surface and the interior are refined towards it, so most edges end within `size_mm / sqrt 2` to `sqrt 2 size_mm`, ADR-0071; where the surface is finer than `size_mm`, the in-house interior grows from the surface's edge length by at most `growth` mm per mm, 0.35 when not given, ADR-0083), `order` (required: `quadratic` for a displacement, a stress or a frequency, `linear` for a temperature; see below), optional `boolean_tolerance_mm` (default 0.001, the import boolean tolerance), optional `mesher` (`gmsh` default, or `inhouse`: one or several solids, Tet4 or Tet10; several become one bonded mesh, and two solids of one product are `not_implemented`; `thermal_steady` and `thermal_transient` take it too, and the thermal run's upstream is the in-house mesh run), optional `faces` (`inhouse` with a `step_path` only: names a STEP's faces by geometry, below), optional `chord_mm` and `chord_by_tag` (`inhouse` only: the chord of every face, and `[{"tag", "chord_mm"}]` for the faces of a mesh tag, in mm, at most `size_mm`, finer than 0.01 allowed; default max(0.01, 0.001 `size_mm`); the surface mesh holds it, and so does the volume mesh, which splits a wall quad left on its other diagonal past it, except on a bonded face, #3364), optional `hex_solids` (`gmsh` with a `step_path` and `order: quadratic` only; see Hex lenses) | the run id |
| `inspect` | `mesh_run_id`, `worst` (default 10) | the run id, then the report |
| `thermal_steady` | `mesh` (the object above), `fixed`, `fixed_faces`, `convection`, `flux`, `power`, `conductivity_w_per_m_k`, `conductivity_tensors`, `heat_generation_w_per_m3`, `heat_source`, `export`, `joints` | the run id |
| `thermal_transient` | `mesh` (the object above), `fixed`, `convection`, `conductivity_w_per_m_k`, `heat_generation_w_per_m3` (as `thermal_steady`; no other steady field), `t0_k` (the uniform start), `dt_s` (the step), `output_times_s` (ascending, each a multiple of `dt_s`, no two on one step, the last at most 1e8 steps of `dt_s`), `density_kg_per_m3`, `specific_heat_j_per_kg_k` (one entry per region) | the run id |
| `structural_static` | `thermal_run_id`, `t_ref_k`, `materials`, `general_materials`, `rollers`, `mounts`, `body_force_n_per_m3`, `pressure`, `gravity`, `nodal_stress`, `export`, `bonds`, `pretension`, `time_s` | the run id. `thermal_run_id` may be a `thermal_steady` or a `thermal_transient` run; a transient run needs `time_s`, one of its stored output times (a steady run takes none). A run made at one time is stale when any file of the transient run changes |
| `modal` | `mesh_run_id`, `materials` (`{"e_pa", "nu"}` per region), `density_kg_per_m3`, `rollers`, `mounts`, `modes`, optional `max_modes`, `mode_residual`, `base_shake` | the run id |

A `thermal_transient` run is not one field but one per output time: `<run>/t/<key>/` holds `nodal.json`,
`fields.json`, `export.json` and `result.vtk` as a steady run does, `<key>` the time in seconds as a number (`25`,
`0.5`), `times.json` lists the times and their keys in ascending order, and `export_series.json` holds each face's
nodes once and its temperature at every output time (`T_K_series[i]` is time `i`'s `t/<key>/export.json` `T_K`).
It has no top-level `nodal.json`. An
output time that is not a multiple of `dt_s` is `invalid_request`, and the message names the nearest multiples.

`order` has no default (ADR-0097). Pick it at the first step with the last one in mind, because `structural_static` and `modal` solve on
the mesh they are given. `linear` elements (Tet4) are too stiff in bending: the mirror of `fixtures/mirror`, 200 mm across and 10 mm
thick, sags by 240 nm under its own weight, and with 10 mm elements `linear` is wrong by more than half of that, `quadratic` (Tet10) by
0.5 %. Both solve a temperature in the same way, so `linear` is enough for one. With `mesher: gmsh`, a `quadratic` element at a small
curved face can come out folded: its curved edge turns part of it inside out (ADR-0099). rumi repairs that by making the curved edges
there straighter, which moves some nodes off the part's surface (ADR-0100). A warning then says how many nodes moved, which faces they
left and by about how much. Every tool takes the repaired mesh, but its shape is a little flatter there than the part's. When such a
face has to be exact, as an optical surface may, use `mesher: inhouse` or a smaller `size_mm`. The warning is in the `warnings` of the
`mesh`, `thermal_steady` and `thermal_transient` results and in the `inspect` report, and on the command line on stderr
(`warning: ...`). With `hex_solids`, the sentence that says the warning is of the Gmsh mesh before the lenses were replaced is a
line of its own on stderr.
A mesh run from an older rumi is not repaired but refused (`invalid_mesh` below) or warned of: start again from the mesh step.

A mesh from Gmsh can also cut off a small round feature, when its elements are about as long as the feature's radius or longer. With
`linear` elements of 3.2 mm, a ring with rims of 1.5 mm radius (`fixtures/step/nist/nist_ftc_11_asme1_rb.stp`) loses 16 % of its volume.
A `quadratic` mesh follows such a feature better, but where rumi had to repair it, it can lie as far off. Such a mesh is made with a warning,
in the same places (ADR-0101); a repaired one then has two. The text says how far the mesh lies off the part, on which face, where, and
what would follow it. With `hex_solids` it is about the mesh with the lenses replaced, whose hexahedra always follow their part closely
enough. Try `elements_per_turn` 12 first: it refines the round faces only, but Gmsh fails with it on some parts. A `min_size_mm` above the
size in the text keeps either from working, also the default one of `size_mm` / 100: leave it out or give a smaller one, as the text then says. The element size in the text holds for the whole part, so
it can make a much larger mesh. Without `hex_solids`, `mesher: inhouse` follows round faces by itself. If the results you need don't
depend on that face, go on with the mesh you have. A mesh without the warning can still be too coarse: with seven elements round it, a bar
has lost 13 % of its section. When rumi can't read the STEP file, or not all of its faces, the text says that the mesh was not compared.
When it names a lens of `hex_solids`, that lens may have another shape there than its solid. A mesh that an older rumi made was not
compared either, and `inspect` does not say so: run `mesh` again.

Over MCP the `mesh` and `inspect` results also carry `hit` (true when the run was reused). A `mesh`, `thermal_steady` or `thermal_transient` result with a `warnings` list needs a look before you go on. A thermal result repeats what its mesh run keeps, which is everything below but the first. With either mesher, an element with an angle under 15 degrees (`warn_angle_deg` sets another angle) makes results near it less accurate: the text gives the worst angle, how many elements are under it and where the worst one is (with `hex_solids`, only the tets are measured and counted), and a smaller `size_mm` usually helps. With `gmsh`, folded `quadratic` elements were repaired, or the mesh lies far off its part or was not compared with it (both above). With `hex_solids` the repair's text is of the Gmsh mesh before the lenses were replaced, and says so, and only a smaller `size_mm` helps there, since `mesher: inhouse` takes no `hex_solids`. With `inhouse`, the file's own edges lie off its faces by more than the mesh's error limit (the text says by how much, and when the file may have been read wrongly), a thin wall was meshed without its size cap, a face is still farther from the true surface than its chord (the text says how far), the mesher stopped adding nodes at its limit, so some angles may be lower than they could be, or surface triangles are under the `min_angle_deg` you asked for.

`faces` names a STEP's faces on the in-house path, where no `<stem>.faces.json` is read: each entry is
`{"tag", "surface", "at_mm", "solid"}`, a `surface` (`{"kind": "plane", "point_mm", "normal"}`, `sphere`
(`centre_mm`, `radius_mm`), `cylinder` (`axis_point_mm`, `axis`, `radius_mm`) or `cone` (`apex_mm`, `axis`,
`half_angle_rad`)), a point on the face `at_mm` (the face map's form), or both, in the STEP's frame in mm; `solid`
(a product name) picks between coincident faces of two solids. The face's tag is then `tag` instead of
`brep:<i>`, so loads and the export name it (`opt:0`). A B-spline face is named by `at_mm`. A surface on no face,
on several faces (the detail lists them: add `at_mm` or `solid`) or a face named twice is `unknown_face`; a bad
tag (empty, `brep:...`, `gmsh:...`, repeated) or value is `invalid_request`.

`export` says how much the run's `export.json` carries (ADR-0062): `faces` (default) is each face's nodes,
coordinates and `T_K` or `u_mm`; `stress` adds each face's `region`, and on a structural run `T_K` and `sigma_Pa`
at the face's nodes, `peak_tensile_Pa` and `peak_tensile_node` per region, and `reactions` (the force each roller
and mount applies to the body, N); `regions` adds each region's `nodes`, `xyz_mm`, `cells` and fields.

`nodal_stress` (`structural_static`) is deprecated: use `export: regions` instead. `nodal_stress: true` still
writes `stress_nodal.json` (per region, each node's volume-weighted mean of its cells' centroid stresses) and
nothing about it has changed, but that mean reads low on a face under bending: 0.56 of the face's stress at the
centre of the window of `rumi-structural/tests/window_pressure.rs` (Tet10, two elements through the thickness),
where the export's `sigma_Pa`, each tet's stress taken at the node itself (a hex or wedge gives its centroid
stress), reads 0.9999 (ADR-0062).

Unknown request fields are refused (`invalid_request`). `fixed` holds every boundary face in the plane
`axis = at_mm` at `t_k`. `rollers` zero the `fix` component of displacement on the plane `axis = at_mm`.
Loads on a named face, each optional: `fixed_faces` (`{"face", "t_k"}`) holds every node of a face of any shape
at a temperature; `flux` (`{"face", "q_w_per_m2"}`) and `power` (`{"face", "p_w"}`) put heat in through a face
(a power is spread over the face and puts in exactly `p_w`); `pressure` (`{"face", "p_pa"}`) pushes into the
body where positive. `heat_source` (`{"origin_mm", "spacing_mm", "counts", "q_w_per_m3"}`) is a heat source on a
regular grid in the STEP's frame, x fastest, interpolated at the mesh nodes; the grid must cover the part.
phos-core's heat-load document (`heat_load.json`, its ADR-0034) holds a `power` and a `heat_source` in exactly
these forms: copy the two values unchanged into the request, and leave its `version`, `frame` and `source` out
(rumi refuses an unknown key).
`gravity` (`{"g_m_per_s2": [x, y, z], "density_kg_per_m3": {region: n}}`) weighs each region by its own density.
A face name comes from the `mesh` result's `faces`, or from the list `unknown_face` prints.
`conductivity_w_per_m_k` and `materials` need one entry per region that is not in `conductivity_tensors` or `general_materials`; both fields are required even when empty (`{}`), and a region is in exactly one of the two maps. Take the region keys from the `mesh` result's `regions`, or from the list `unknown_region` prints; in-house, a region is the STEP product name.

A region that is not isotropic, or whose expansion changes with temperature, goes in `general_materials`
(`structural_static`) or `conductivity_tensors` (`thermal_steady`) and not in `materials` or
`conductivity_w_per_m_k`: every region is in exactly one of the two (ADR-0065). A request without these fields
names the run it always did.

- `general_materials`: region to `{"stiffness_pa" | "engineering", "expansion_per_k" | "expansion_table", "frame"}`.
  `stiffness_pa` is the 6 by 6 stiffness in Pa along the material axes, stress = stiffness times strain in the
  order xx, yy, zz, xy, yz, zx with engineering shear strain (so entry `[3][3]` is the shear modulus of the xy
  plane); `engineering` is the nine constants of an orthotropic solid in its place,
  `{"e_pa": [E1, E2, E3], "nu12", "nu13", "nu23", "g12_pa", "g23_pa", "g31_pa"}`. `expansion_per_k` is the 3 by 3
  expansion along the material axes in 1/K; `expansion_table` is a table in its place,
  `[{"t_k", "alpha_per_k": 3 by 3}, ...]`, of the instantaneous expansion at each temperature, linear between
  points, and the thermal strain is its integral from `t_ref_k` to the temperature. Nothing is extrapolated:
  `t_ref_k` and every nodal temperature must lie inside the table.
- `conductivity_tensors`: region to `{"k_w_per_m_k": 3 by 3, "frame"}`, the conductivity along the material axes.
- `frame` is the material axes `[x, y, z]`, each a unit vector in the STEP's frame, orthonormal and right-handed;
  left out, the material axes are the STEP's. Results stay in the STEP's frame: `u_mm`, `sigma_Pa`, `T_K`.
- A matrix that is not symmetric or not positive definite, a frame that is not orthonormal and right-handed, a
  table whose temperatures do not increase or that does not hold `t_ref_k`, and a region in both maps are
  `invalid_request`, each naming the region, before anything is looked up. A nodal temperature outside a table
  is `solve_failed`, naming the node and the temperature: extend the table.

Two regions that meet at a thin layer (a bondline, a thermal pad) take a joint and a bond on their shared
interface (ADR-0067). A request without them names the run it always did.

- `joints` (`thermal_steady`): `[{"between": [a, b], "h_w_per_m2_k": h}]`, the layer's conductance (its
  conductivity over its thickness); the heat flux across it from a to b is `h (T_a - T_b)`, so the temperature
  jumps there.
- `bonds` (`structural_static`): `[{"between": [a, b], "k_n_pa_per_m", "k_s_pa_per_m", "thickness_mm", "alpha_per_k"}]`: stiffness per area along and across the interface's normal (a layer's modulus over its
  thickness; for a bonded elastomer disc of radius r and thickness t, `k_n` is E (1 + 2 S²) / t with S = r / (2t)
  when nearly incompressible, `k_s` is G / t), and the layer's own expansion: it grows by
  `alpha_per_k * thickness_mm * dT` across itself, dT the mean of its two sides' temperatures minus `t_ref_k`.
- `a` and `b` are region names; the two regions must share a face of the mesh. The run gives `b` its own nodes on
  the interface: they follow the mesh's own node ids in `nodal.json` and `export.json`, and `interfaces.json` in
  the run directory lists them (copy `first + i` sits on node `copied[i]`), with the joint's heat flow.
- A thermal run with joints needs a bond on each, same `between` in the same order, in every `structural_static`
  on it; `invalid_request` names the joint otherwise. A bond needs no joint.
- A value that is not one (`h` or `k_n` not above 0, `k_s` or `thickness_mm` below 0, `a == b`) is
  `invalid_request` naming `joints[i]` or `bonds[i]`, before anything is looked up; a region the mesh lacks, or
  two that do not touch, is `invalid_request` after meshing.

## Hex lenses

`hex_solids` in a `mesh` object meshes named solids of the STEP as hexahedra (wedges on the axis) and ties each
to the tetrahedral rest (ADR-0088). It is a list of `capped_disc` parts, as in `parts`: each part's `name` is the
solid it replaces, its `frame` and dimensions that solid's, and its `front_tag` and `back_tag` the caller's face
names (`opt:0`). It needs `mesher: gmsh`, `order: quadratic` and `step_path`. The region the lenses sit in must be
named `barrel`, and each lens must touch it on one of its seats (the flat annuli `<name>:seat0`, `<name>:seat1`);
a lens may touch no part but the barrel.

```json
{"step_path": "triplet.step", "size_mm": 2.0, "order": "quadratic", "hex_solids": [
  {"kind": "capped_disc", "name": "lens1", "frame": {"origin_mm": [0, 0, -0.091]}, "radius_mm": 12.43,
   "thickness_mm": 4.37, "front": {"curvature_radius_mm": 60, "cap_radius_mm": 11},
   "back": {"curvature_radius_mm": -40}, "front_tag": "opt:0", "back_tag": "opt:1"}]}
```

Gmsh meshes the whole STEP as without the field, then a second run (`hex-lenses`, upstream the Gmsh run) replaces
the lens solids. Its id is the result's `run_id`, the same parts and `size_mm` hit it, and `mesh.vtk`,
`tags.json` and `ties.json` are in its directory, with `off_part.json` when the mesh was warned of (ADR-0101). The result (MCP; the CLI prints the run id only) has `faces`
with the quad faces, `regions`, and `hexes`, `wedges` and `ties`
(`[{"slave": "barrel:lens1", "master": "lens1:seat0"}, ...]`). Check: one tie per lens, and the faces you load are
in `faces`.

`invalid_request`, naming `hex_solids`: another mesher or order, an empty list, another `kind`, a name no solid
has, a part that is not the solid it replaces (size, height or curvature: every surface node of the solid must lie
on the part's surfaces to within `size_mm² / (8ρ)`, `ρ` the part's smallest rim or curvature radius), a lens that
touches a part other than `barrel`, or a lens neither or both of whose seats take the tie.

`thermal_steady` takes the same `mesh` object: it builds or hits the `hex-lenses` run, which is the thermal run's
upstream, and solves with the run's `ties.json`, so the request names no tie. Its loads are as on any mesh:

```json
{"mesh": {"...": "the mesh object above, with all three lenses"},
 "fixed": [{"axis": "z", "at_mm": -1.914, "t_k": 293.15}],
 "fixed_faces": [{"face": "opt:1", "t_k": 313.15}, {"face": "opt:3", "t_k": 313.15},
                 {"face": "opt:5", "t_k": 313.15}],
 "conductivity_w_per_m_k": {"barrel": 167, "lens1": 1.1, "lens2": 1.1, "lens3": 1.1}}
```

Check: a run id, and `export.json` in its run directory has the `opt:` faces. `convection`, `flux` and `power` on a
face with quads (a lens's face), `conductivity_tensors` and `joints` (between any two regions) are `not_implemented`;
`fixed` and `fixed_faces` hold quad faces.

`structural_static` takes such a thermal run's id as `thermal_run_id`: it opens the `hex-lenses` run and solves
with its `ties.json`, so again the request names no tie. Its `materials` name `barrel` and each lens; `rollers`,
`mounts` and `body_force_n_per_m3` are as on any mesh:

```json
{"thermal_run_id": "<the thermal run>", "t_ref_k": 293.15,
 "materials": {"barrel": {"e_pa": 6.9e10, "nu": 0.33, "alpha_per_k": 2.36e-5},
               "lens1": {"e_pa": 8.2e10, "nu": 0.206, "alpha_per_k": 7.1e-6},
               "lens2": {"e_pa": 8.2e10, "nu": 0.206, "alpha_per_k": 7.1e-6},
               "lens3": {"e_pa": 8.2e10, "nu": 0.206, "alpha_per_k": 7.1e-6}},
 "rollers": [{"axis": "z", "at_mm": -1.914, "fix": "z"}],
 "mounts": [{"at_mm": [14.5, 0, -1.914], "u_mm": [0, 0, null]},
            {"at_mm": [11.715, 0, -1.914], "u_mm": [null, 0, null]}]}
```

Check: a run id, and `export.json` in its run directory has `u_mm` on the `opt:` faces. `pressure` (on any face),
`gravity`, `bonds`, `pretension` and `general_materials` on this mesh are `not_implemented`, naming the load.

No other tool takes the mixed mesh yet: `thermal_transient` with `hex_solids`, and `inspect` and `modal` on a
`hex-lenses` run, are `not_implemented`.

## Settings of a mesh

Leave these out unless you have a reason. Each has a default that suits lens barrels and lenses of a few mm to some tens of mm. A value you give is part of the run id, except `warn_angle_deg`, and a value out of range or for the other mesher is `invalid_request` with the field's name.

| Field | Mesher | Range | Default, and why | What you gain | What it costs |
| --- | --- | --- | --- | --- | --- |
| `warn_angle_deg` | both, `mesh` only | 0 to 70 degrees | 15: under it, results near the element start to suffer | a warning at the angle your analysis needs | at 0 nothing is said about a bad mesh |
| `import_tolerance_mm` | `inhouse`, `step_path` | 1e-9 mm to the smallest of `chord_mm` (0.01 mm when you don't give it and `size_mm` is at most 10) and `chord_by_tag`. 0.001 is always allowed | 0.001: the edges of most CAD files lie that close to their surfaces | it is how far a point of an edge may lie off its surface, or off a pole or seam of it, and still count as on it. Raising it can help when a STEP file is refused while it is read; then give a larger `chord_mm` too if you need more than 0.01 | too high a value takes a small feature for a point, and the file is refused or meshed differently. It doesn't close gaps, and it doesn't join two solids, as Gmsh's `boolean_tolerance_mm` does |
| `min_angle_deg` | `inhouse` | above 0 to 30 degrees | 20: the mesher reaches it on nearly every face | up to about 25, better-shaped surface triangles on most parts. A smaller one can mesh parts whose bond is refused at 20 | usually more nodes. From about 27 some faces get a few much worse triangles than at the default, or are refused. The result of `mesh`, `thermal_steady` and `thermal_transient` warns when a triangle is under the angle you asked for; then try a smaller angle. Where two parts bond, a triangle under 20 degrees, or under your angle if that is smaller, is refused |
| `surface_angle_rad` | `inhouse` | above 0 to 1.5 rad | 0.3: at least about 21 edges around a full circle; a radius over about 1.3 mm gets more, because the chord decides there | a smaller one follows a small fillet more closely | more nodes on every curved face with a radius under about 12 x chord / angle²: with a chord of 0.01 mm, 1.3 mm at 0.3 rad, 12 mm at 0.1 and 48 mm at 0.05. So a small angle refines the large radii too, and can give many times the elements |
| `growth` | `inhouse` | above 0 mm per mm | 0.35: the interior coarsens without flat elements under a fine surface | a larger one gives fewer nodes | a larger one gives flatter elements; a much smaller one can reach the node limit |
| `thin_walls` | `inhouse` | `false`, or `size_per_thickness` above 0 and `thinnest_per_size` from 0 to 1 over it (so give both when `size_per_thickness` is over 30) | 3 and 1/30: elements 3 times as long as the wall is thick keep their angles above 15 degrees in most walls, and a wall under 1/30 of `size_mm` would take too many | `false` is fast when a thin wall does not matter; a smaller `size_per_thickness` gives finer walls | `false` leaves flat elements in thin walls; a finer wall costs nodes with the square of its size over its thickness, and is not always better shaped. When the mesh fails with thin walls treated, it is made again with those walls at `size_mm`, and the result of `mesh`, `thermal_steady` and `thermal_transient` warns, with your values if you gave any |
| `elements_per_turn` | `gmsh` | a whole number, at least 3 | off: Gmsh does not refine for curvature | finer elements on faces with a radius under about `size_mm` x this number / 6.3; larger radii change little or not at all | a large number is not refused, and the cost grows fast (below). A tiny fillet asks for tiny elements; `min_size_mm` limits them |
| `min_size_mm` | `gmsh` | above 0 to `size_mm` | with `elements_per_turn`, `size_mm` / 100: many fillets of machined parts end in a point, where Gmsh would make elements of no size and the mesh would be refused. Without it, none | a larger one gives fewer elements in small fillets, and can help when a mesh is refused for an element that is `not positively oriented (Zero)`. A smaller one resolves a radius under about `size_mm` x `elements_per_turn` / 630 | a detail smaller than it is meshed roughly. Some elements can still be smaller, for example at a short edge of the part |
| `max_nodes` | both | a whole number, 4 to 4294967295 | `inhouse`: 100 for each node of a part's surface, far more than a good mesh needs, so normally it only stops one that would not end, or a very small `growth`. `gmsh`: none | a limit of your own on time and memory, when you don't know what a size will cost | a mesh that takes more is refused, and the time until then is lost; with a thin wall in-house, you may get a mesh with that wall at `size_mm` and a warning instead. The limit may have to be a little over what the mesh ends with (figures below). If it only stops the in-house mesher's last pass, you get the mesh and a warning that some elements could have been better. The results of `mesh`, `thermal_steady` and `thermal_transient` have these warnings |
| `max_face_points` | `inhouse` | a whole number, 1 to 4294967295 | 100000 inside one face, and 10000 where two parts bond with different outlines: lens parts need far fewer, so a wrong size is found early | a fine mesh of a large bond, which can need more than 10000 inside the convex outline around both faces, so a ring's hole counts too | time and memory (below). It replaces both defaults, so give at least 100000 unless you want a lower limit inside the faces |
| `max_find_steps_per_tet`, `max_place_steps_per_tet` | `inhouse` | a whole number, 1 to 4294967295 | 10 for each: the search for the element that holds a point takes at most 1 step for each element in a sound mesh. The first is for points of the surface mesh and splits of its edges, the second for points added inside a part | a lower one stops a search that goes in circles sooner, a higher one gives it longer to find its way out. Normally there is no need to set them: none was ever reached | a mesh that reaches one is refused by its name; with a thin wall it is first made again with that wall at `size_mm`, and warns |
| `max_put_backs` | `inhouse` | a whole number, 1 to 4294967295 | 10000: it covers every order of undoing the swapped wall triangles at a point with up to 8 triangles, which the check of the finished mesh does to find the surface again. The most seen is 15 | a higher one lets the check look further, if a mesh is refused by this name | the number of orders grows very fast with the triangles at a point, so a high one can take very long |
| `max_stalled_rounds` | `inhouse` | a whole number, 1 to 4294967295 | 12: to fit its elements to the surface, the mesher splits some edges of the surface and starts that step again, in rounds. It gives up after this many rounds in a row that bring it no closer. The most we have seen before a round that helped is 6 | a larger one tries longer, if a mesh is refused by this name. A smaller one gives up sooner on a part that can't be meshed | each round takes as long as the step did the first time: about 10 seconds for a surface of 190,000 nodes, 24 for one of 290,000. A part that is refused spends all of them in vain, twice if it has a thin wall, because it is first made again with that wall at `size_mm` |

Very fine values can take minutes, and rumi doesn't warn you beforehand. Over MCP, start such a mesh with `submit`, which returns at once. `cancel` stops it, and Gmsh with it. Some measurements on simple parts, in tetrahedra:

- `elements_per_turn` on a ball of radius 10 mm at `size_mm` 5: 9,700 at 50, 76,000 at 100, 590,000 at 200 and 2.0 million at 300, so doubling it gives about 8 times as many. The largest number the field holds, 4294967295, filled 12 GB of memory in 5 seconds.
- `max_face_points` at 100000 on two bonded discs of 50 and 40 mm radius, each 5 mm thick, which the default refuses at a `size_mm` of 0.8: 1.6 million at 0.8, in half a minute with 1.6 GB of memory, and 6.1 million at 0.5, in two minutes with 5.9 GB.
- `thin_walls` on a bar of 10 x 10 x 100 mm at `size_mm` 5, with `thinnest_per_size` 0: 77,000 at a `size_per_thickness` of 0.1, in a few seconds, and 1.8 million at 0.01, in one to three minutes.

A small `surface_angle_rad` costs time in the same way. These limits stop the in-house mesher when you give none:

- 100,000 pieces of one edge, and 100,000 points on one face's boundary. `max_face_points` raises both when it is over 100000, and a smaller one doesn't lower them.
- 100,000 points inside one face. `max_face_points` replaces it.
- 10,000 points where two parts bond with different outlines. `max_face_points` replaces it too.
- 100 nodes in a part for each node of its surface. `max_nodes` replaces it, so a larger one than that lets a mesh that doesn't end run longer.
- 10 steps for each element in one search for the element that holds a point, 10,000 swapped wall triangles undone at one point, and 12 rounds in a row that don't help. The last four settings above replace them.

`max_nodes` counts the nodes at the corners of elements, in all parts together. From about 10,000 nodes on, a mesh has 4 to 6 tetrahedra for each node, and fewer when it is coarser. The extra nodes of `quadratic` elements aren't counted, though the `nodes` of the `mesh` result includes them; there are six to seven of them for each one at a corner. With `hex_solids`, both the Gmsh mesh and the mesh with the hexahedra, which usually has more nodes, have to be within the limit. A limit is useful when you try a size: the disc of 50 mm radius and 5 mm thickness at `size_mm` 0.5 takes 72 seconds and 4.8 GB for 3.7 million tetrahedra, and with `max_nodes` 200000 it is refused after 4 seconds. Both meshers make the whole surface first. Gmsh is slower to stop, because it then counts only the nodes inside: a bar that takes 24 seconds was refused after 12.

How much room to leave: both meshers take some nodes out again, so a mesh can need a `max_nodes` over the number of nodes it ends with. Measured, 1% more was always enough:

- `inhouse`: at most 0.5% more, on 15 meshes from 220 to 354,000 nodes (discs, tubes, bars, a boss, a ring, two bonded discs, two lens assemblies and two machined parts). With a limit a few percent under the final number you often still get a mesh, with the warning that the last pass stopped early.
- `gmsh`: no more, on 27 meshes from 190 to 111,000 nodes (a bar, a boss, a sphere, a lens assembly and seven machined parts). Only on meshes that rumi refuses for other reasons did Gmsh try more nodes than it kept, up to 25%.

`within_mm` is a setting of a point mount in `structural_static` and `modal` (above 0, at most the size of the mesh's largest element). Without it a mesh node must be at `at_mm` (within 1e-6 mm), so a wrong point is refused instead of holding the wrong place. With it, the nearest node within that distance is held. The run's `mounts.json` names the node, where it is and how far from your point; over MCP the result has the same list as `mounts`. Read it: with a large distance, the node held can be far from where you meant. On a bonded, jointed or cut face each side has its own node at the same place, so a point nearest such a place is refused.

## Pretension

`pretension` (`structural_static`, ADR-0079): `[{"between": [a, b], "force_n": F}]` holds a bolt's tension `F`
(N, positive and finite) through the cut between regions `a` and `b`, which must share a face (a bolt's head and
nut, or a shank cut in two regions). The run splits the cut as a bond's interface is split, ties the copies to
their originals and puts the tension through it; the bolt is self-equilibrated, so the supports carry nothing of it.

- `pretension.json` in the run directory lists each cut: `between`, `force_n`, `normal` (from a to b),
  `area_mm2` and `g_mm`, the opening that makes the tension: negative, `-F L / (E A)` for a bar of length `L`,
  modulus `E` and section `A` (a bar of 10 x 10 x 50 mm in steel at 1000 N gives -2.5e-3 mm). `interfaces.json`
  lists the split with its `pretension` index and no `bond`.
- The copies are on `b`'s side of the cut. A mount or roller that holds a node on `b`'s side of the cut fixes a
  copy and is refused (`invalid_request`, naming `pretension[i]`): hold side `a`, or swap `between`.
- A pair a bond also names, a pair an earlier `pretension[k]` names (either order), a pair of regions that share no
  face, the same region twice (`a == b`) and a region the mesh
  lacks are `invalid_request` naming `pretension[i]`; a `force_n` that is not positive and finite is refused
  before anything is looked up (`pretension[0]: force_n must be positive and finite`).

## Modes and base shake

`modal` (ADR-0066) takes a mesh run, not a thermal run: it needs no temperature. It writes `modes.json` (each
mode's `frequency_Hz`, `participation`, `effective_mass_kg` and the cumulative `effective_mass_fraction`, plus
`total_mass_kg` and `rigid_modes`), `fields.json` (per face its nodes' `mode_shapes`, mass-normalised) and
`export.json` (the same keys on the export's faces, and a top-level `modes`).

- `materials` is `{"e_pa", "nu"}` per region and `density_kg_per_m3` a density per region; `modes` is how many
  of the lowest modes to compute, at most `max_modes`.
- `max_modes` (a whole number, 1 to 4294967295; a setting, part of the run id when given) is 100 when you leave it out: the solver
  is made for some tens of modes (ADR-0066), and the limit stops a request that would take very long by mistake. Give a larger one when the cumulative
  `effective_mass_fraction` or the last frequency shows that 100 modes don't reach far enough. Time and memory grow quickly. A bar with 5,000 free
  displacement components (three for each node that is not held) takes under 10 seconds and 0.1 GB for 100 modes, 35 seconds and 0.3 GB for 200, and
  4 minutes and 0.7 GB for 500. With 20,000 components, 200 modes take 3 minutes and 1 GB, and 500 take 15 minutes
  and 2 GB. rumi doesn't warn you beforehand; over MCP, start such a request with `submit`.
- `mode_residual` (above 0 and below 1; a setting, part of the run id when given) is 1e-6 when you leave it out. It says how accurate a mode has
  to be before the solve stops. If you only need frequencies, 1e-3 can take less than half of the time on a part whose
  modes lie close together, and moved no frequency by more than 0.002% in our measurements, but with 1e-3 or more the
  solve can miss a mode without telling you when two parts, or two directions of one part, have almost the same
  frequency: in one case the second frequency came out 4.6% too high. We saw no such case with 1e-4. Mode shapes,
  effective masses and above all a `base_shake` change more: with 1e-3 the shake displacements moved by up to 1.7%,
  with 1e-4 by up to 0.4%, and with 1e-2 by up to 22%. Small and easy solves gain little. A tighter value than 1e-6
  rarely helps. Below about 1e-7 rounding can keep the solve from getting there, and it fails after 300 iterations.
- `rollers` and `mounts` hold components as `structural_static`'s do, but a mount only holds: give 0 or
  `null`. A body with too few supports keeps its rigid-body modes at 0 Hz, first in the list, and `rigid_modes` counts them. A part that is held
  never has one. A frequency too low to tell from rounding, as of a 13 m bar 10 mm thick in elements of 10 mm, is refused; a larger `size_mm` helps.
- `base_shake` (`{"direction": [x, y, z], "damping_ratio", "spectrum"}`; `damping_ratio` defaults to 0.05,
  Q = 10) shakes the supports along
  `direction` with an acceleration spectral density in (m/s²)²/Hz (1 g²/Hz is 96.17 (m/s²)²/Hz):
  `{"flat": {"from_hz", "to_hz", "asd_m2_per_s4_per_hz"}}` or `{"table": [{"f_hz", "asd_m2_per_s4_per_hz"}, ...]}`, straight between points on log-log axes. The run then adds each face node's `u_rms_mm` and each
  face's area-mean `u_mean_rms_mm` (relative to the base, every mode pair's cross term kept), and
  `base_shake` in `modes.json` with the band and the input's RMS. Ask for enough modes that the cumulative
  `effective_mass_fraction` along the shake is near 1 and the last frequency is above the band.
- `modes` 0, a density, `e_pa` or `nu` out of range, a non-zero mount and a bad shake are
  `invalid_request` before anything is looked up; a shake of a body that is not held is `solve_failed`.

## A limit on processor time

Every tool but `inspect` takes `max_cpu_s`, a whole number of seconds, at least 1. A call that takes more processor time is stopped with `cpu_limit`. Leave it out for no
limit, which is the default, because the same request takes longer on a slower computer.

- It is useful when you don't know what a request will cost, and it is the only limit that also holds for solving and for Gmsh. When you know what makes the cost, a limit on
  that is better, because it gives the same outcome on every computer.
- rumi and Gmsh each compute on one core. So processor time is about the time on the clock when the computer is free, and less when it is busy.
- The run id doesn't have it. So a call with a higher limit, or with none, finds the run of an earlier one that was in time. A call that was stopped leaves no run, and the
  time until then is lost; only a mesh that a thermal call had finished is kept.
- Gmsh has the limit for itself, so a call with `mesher: gmsh` can take up to about twice as much.
- In a thermal request it goes beside `mesh`, not in it.
- From Rust, your program's `main` has to call `rumi_mcp::one_call()` first, because the call runs in a process of its own.

## Long calls

Over MCP only, each server (`rumi-mcp-mesh`, `rumi-mcp-thermal`, `rumi-mcp-structural`) also has the tools
`submit` (`{"tool", "request"}`, returns a `job_id` at once), `status`, `result` and `cancel` (each takes
`{"job_id"}`). The CLI runs every tool to completion.

Every job starts at once, unless the server was started with `--max-jobs <n>`. Then at most `n` run at a time, and the others wait in their order. A waiting job is
`running` in `status`, with `"waiting": true`. Use it when several large jobs together would take more memory than the computer has. A job uses one core, so more
jobs than the computer has cores don't finish sooner. A direct call doesn't wait and isn't counted. A job cancelled while it runs keeps its place until it has ended.

Each job runs in a process of its own. `cancel` ends that process, so its processor time and memory are free again, and removes the unfinished run. A job that crashes or runs
out of memory is `failed` as `internal`, and the server goes on. After an update of rumi, start the server again: until then a job runs inside the old server, and when you
cancel it, the answer has `"runs_on": true`, because it can't be stopped. A job with `max_cpu_s` fails as `io` until then.

## Errors

| Kind | Meaning | Fix |
| -- | -- | -- |
| `invalid_request` | the JSON does not parse, a field is unknown, missing or the wrong type, `size_mm <= 0`, a convection `h_w_per_m2_k < 0` or NaN, a `thermal_transient` step, start, density, specific heat or output time that is not positive and finite, or an `output_times_s` that is empty, unordered, off the `dt_s` grid, with two times on one step or with a time over 1e8 steps, `boolean_tolerance_mm` not finite or `<= 0`, a `structural_static` or `modal` material with `e_pa` not above 0 or `nu` outside -1 to 0.5, a `structural_static` `time_s` that is missing for a transient thermal run (`time: thermal run <id> is transient: time_s is required; stored: 5, 20`), not one of its stored times (`time: time_s 7 is not stored; stored: 5, 20`) or given for a steady one (`time: time_s given to a steady thermal run`), or the tool is unknown (CLI, or a direct MCP call); under `mesher: inhouse` also any `boolean_tolerance_mm`, a `faces.json` or `heal.json` beside the STEP, a `gmsh:<id>` convection face, or a STEP that does not read; with `parts`, a parameter no part can have (a frame whose axes are not unit and orthogonal included), or a tag repeated within a part or given by two parts; a `faces` entry with a bad tag or value, or `faces` with `mesher: gmsh` or `parts`; `chord_mm` or `chord_by_tag` with `mesher: gmsh`, a chord not finite, not above zero or over `size_mm`, a tag given twice in `chord_by_tag`, or a tag no face of the request has, or a `structural_static` `pretension` with a force that is not positive and finite, a pair no face joins, a pair a bond or an earlier `pretension[k]` also names (either order), a region twice (`a == b`) or a region the mesh lacks, or a support on `b`'s side of the cut | read the schema in `rumi tools`; for `inhouse`, drop the field, mesh a copy of the STEP without the files, name faces `brep:<i>`, fix the STEP; for `parts`, fix the part the message names |
| `step_not_found` | `step_path` does not exist | fix the path; it is relative to the working directory |
| `run_not_found` | `mesh_run_id` or `thermal_run_id` has no run under `--runs`, or the run is of another tool (a thermal run as `mesh_run_id`), or the thermal run's mesh run is missing or is of another tool | use the same `--runs` as the call that made it; for a run of another tool, pass the id the `mesh` call (`mesh_run_id`) or the `thermal_steady` or `thermal_transient` call (`thermal_run_id`) returned; for a missing mesh run, run `mesh` and the thermal call again |
| `gmsh_unavailable` | `python3` or `gmsh` is missing, or the wrong version | put the Gmsh venv on `PATH` |
| `gmsh_failed` | Gmsh ran and failed (a bad STEP, face map or heal map) | check the STEP and its `.faces.json` and `.heal.json` |
| `invalid_mesh` | the mesh fails a validation check, or the in-house mesher fails; or the mesh takes more than your `max_nodes` or `max_face_points` (the `detail` names it), or a search in the in-house mesher reaches its limit (`max_find_steps_per_tet`, `max_place_steps_per_tet`, `max_put_backs` or `max_stalled_rounds`, given or not); or a `quadratic` element is folded where the tool reads it (the `detail` says `folded`, which element and where), as in a Gmsh mesh run from an older rumi | for a folded element: start again from the mesh step, which now repairs a Gmsh mesh (`order` above); in-house, use a smaller `size_mm`; or `export: "faces"` when the `detail` offers it; otherwise change `size_mm` or the geometry; under `mesher: inhouse`, try a smaller `size_mm` (a larger one when the `detail` names the node cap, `NodeCap`: the interior's nodes grow faster than the surface's as `size_mm` falls); if it still fails, `mesher: gmsh`, and report the `detail` |
| `unknown_face` | a face name (or plane) that no boundary face has; a `faces` entry that matches no face or several, one face named by two entries, an unknown `solid`, or a wholly bonded face | take names from the face map, or `gmsh:<id>`; under `mesher: inhouse`, `brep:<i>`, `brep:<k>:<i>` or a face's own tag; for a `faces` entry, add `at_mm` or `solid`, or check the surface against the STEP in mm |
| `unknown_region` | a region with no conductivity, material, density or specific heat (`thermal_transient`), or one for no region | give every region of the mesh one entry, in the isotropic map (`conductivity_w_per_m_k`, `materials`) or the general one (`conductivity_tensors`, `general_materials`); for `thermal_transient` also in `density_kg_per_m3` and `specific_heat_j_per_kg_k` |
| `bad_mount` | a point mount on no node, a `within_mm` over the size of the mesh's largest element or whose nearest place has more than one node, a mount with no component, or conflicting constraints | fix the `mounts` |
| `solve_failed` | a singular or non-finite solve, often a rigid-body motion left free; or a nodal temperature outside an `expansion_table`; or a `modal` base shake of a body that is not held; or a `modal` solve that did not converge or whose frequency is too low to tell from rounding (the `detail` says which); or a stress or a reaction that is not finite | add `rollers` or `mounts` until the body cannot move; extend the table; for a `modal` solve that did not converge, ask for fewer `modes` if you asked for more than one |
| `stale_run` | a run an earlier run was built on (the mesh run of a thermal run) was rewritten since the earlier run read it | run the upstream tool and this one again |
| `io` | any other file error | check the path and permissions |
| `not_implemented` | that path has no implementation yet, e.g. two solids of one product under `mesher: inhouse` | do not retry; choose another path (`mesher: gmsh`). A mesh with `hex_solids` already uses it: leave out the field or load that the message names (for `inspect` and `modal`, use the mesh run made without `hex_solids`) |
| `cpu_limit` | the call took more processor time than its `max_cpu_s` | give a larger `max_cpu_s`, or make the problem smaller (a larger `size_mm`, fewer `modes`) |
| `unknown_tool` | `submit` names a tool this server does not have (`submit` only; a direct call or the CLI gives `invalid_request`) | use a name from `tools/list` |
| `unknown_job` | a `job_id` this server did not issue | use the id `submit` returned, from this process |
| `job_not_done` | `result` on a running job | call `status` until it is `done` |
| `job_cancelled` | `result` on a cancelled job | submit again |
| `internal` | anything else | report it with the request |

The three an agent meets first, with the lines `rumi` prints (the bar fixtures of the worked session, one
fault each):

```
error: step_not_found: ../../fixtures/step/no_such.step: No such file or directory (os error 2)
error: unknown_face: face selection: convection on no_such_face, which no boundary face has
error: unknown_region: material: regions with no conductivity: gmsh:1; conductivity for no region of the mesh: no_such_region
```

## Worked session: a 100 mm bar

`fixtures/step/bar.step` is a 10 mm by 10 mm bar, 100 mm along z, one solid (region `gmsh:1`). Both ends are
held at 393.15 K (100 K above the 293.15 K stress-free temperature), the bar is free to expand, and three
rollers remove rigid-body motion. The closed form is u = alpha * dT * x, so the far end moves
2.3e-5 * 100 * 100 = 0.23 mm. The strain is the same everywhere, which `linear` elements hold exactly.
Run from the repository root, with Gmsh on `PATH`
(`export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"`). The run ids below are an example: they change
with the pinned Gmsh, the mesh script and the request, so use the ids your own calls print.

Step 1, mesh. `mesh.json`:

```json
{"step_path": "fixtures/step/bar.step", "size_mm": 5.0, "order": "linear"}
```

```
$ rumi mesh mesh.json --runs runs/
57d3d83b1159d6a7e0722f2b2f8af15da1c03b356dcdf8fb7972ca1c9ea49866
```

Step 2, inspect, with `inspect.json` `{"mesh_run_id": "57d3d83b1159d6a7e0722f2b2f8af15da1c03b356dcdf8fb7972ca1c9ea49866", "worst": 3}`:

```
$ rumi inspect inspect.json --runs runs/
a0941768446b677d1b76fd4865353ead04bd8a265e863635681a4b7c1314b2fb
ran index, orientation, conformity, watertightness, manifoldness, euler; no violation
worst 3 of 434 tets (aspect ratio, dihedral range in degrees):
tet 80: aspect 0.3343, dihedral 18.16 to 149.45
tet 78: aspect 0.3616, dihedral 19.12 to 147.38
tet 85: aspect 0.4342, dihedral 22.89 to 138.39
dihedral histogram (10 degree bins from 0):
  0- 10: 0
 10- 20: 3
 ...
```

(The histogram continues to 170-180; the lines between are cut here.) No violation and no tet below aspect 0.3:
go on.

Step 3, thermal. `thermal.json`:

```json
{
  "mesh": {"step_path": "fixtures/step/bar.step", "size_mm": 5.0, "order": "linear"},
  "fixed": [
    {"axis": "z", "at_mm": 0.0, "t_k": 393.15},
    {"axis": "z", "at_mm": 100.0, "t_k": 393.15}
  ],
  "conductivity_w_per_m_k": {"gmsh:1": 1.0}
}
```

```
$ rumi thermal_steady thermal.json --runs runs/
ff881d9ff308d69cc68faa78501f910b2d8ee50f19c7a6dd7370881d7ff3480d
```

`runs/ff881d9f.../manifest.json` lists the mesh run `57d3d83b...` under `upstream`.

Step 4, structural. `structural.json` takes the thermal id:

```json
{
  "thermal_run_id": "ff881d9ff308d69cc68faa78501f910b2d8ee50f19c7a6dd7370881d7ff3480d",
  "t_ref_k": 293.15,
  "materials": {"gmsh:1": {"e_pa": 69000000000.0, "nu": 0.33, "alpha_per_k": 2.3e-5}},
  "rollers": [
    {"axis": "x", "at_mm": 0.0, "fix": "x"},
    {"axis": "y", "at_mm": 0.0, "fix": "y"},
    {"axis": "z", "at_mm": 0.0, "fix": "z"}
  ]
}
```

```
$ rumi structural_static structural.json --runs runs/
9145aba8d3942078635fb65ac75e32ce59de9af960ce087c639839f0d7c14c8e
```

Check: in `runs/9145aba8.../nodal.json` the node at (0, 0, 100) has `u_mm` `[0.0, 0.0, 0.2299999999999981]`,
which is the closed-form 0.23 mm.
