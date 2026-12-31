# Gmsh mesher (tools/oracle-gmsh)

Temporary volume mesher (ADR-0005) until the in-house meshing row. Runs the pinned Gmsh
(`tools/oracle-gmsh/requirements.txt`, 4.15.2) as a separate process exchanging files. Client:
`rumi-mesh-gmsh`.

Protocol (v7), in a `rumi-jobs` run directory (tool `gmsh`, version = the pin):

1. `python3 -I -c "import gmsh; print(gmsh.__version__)"` must print the pin, or the client errors naming
   `requirements.txt`. `python3` is the venv's when its `bin` is first on `PATH` (`11-quirks.md`, [#62]).
2. The client writes `input.step` (the caller's STEP bytes), `params.json`
   (`{"mesh_size_mm": <mesh size>, "probe_mm": <rumi_core::tolerance::PROBE>, "boolean_tolerance_mm": <MeshSpec.boolean_tolerance, default rumi_core::tolerance::IMPORT_BOOLEAN>}`; the tolerances are
   passed from Rust, never inlined in `mesh.py`, and `boolean_tolerance_mm` is always present, so it is part of the run id) and `mesh.py` (`crates/rumi-mesh-gmsh/src/mesh.py`,
   embedded in the client). When `<stem>.faces.json` sits beside the caller's STEP, it also writes that
   file as `faces.json`: a UTF-8 JSON object from a face name to a point `[x, y, z]` (mm) on that face, e.g.
   `{"glass:top": [5, 5, 50]}`. When `<stem>.heal.json` sits beside the STEP, it also writes that file as
   `heal.json`: a UTF-8 JSON object `{"drop": [<solid>...], "cut": [[<object>, <tool>]...]}`, a solid named by
   the last `/` component of its Gmsh name (its region), e.g. `{"drop": ["Image Plane"], "cut": [["Barrel", "Lens 1"]]}`.
3. It runs `python3 -I mesh.py` with the run directory as the working directory. The client starts the script from a few lines given to `python3 -I -c`, which also end the process when its standard input closes. The client holds that input open, so the script ends when the client does, however it ends ([#3535]). `mesh.py`, on Gmsh's Python
   API: initialises with `readConfigFiles=False` (`~/.gmshrc` and `~/.gmsh-options` are never read), sets `Mesh.MeshSizeMax`, `Mesh.MeshSizeFromCurvature` when `params.json` has `elements_per_turn` and `Mesh.MeshSizeMin` when it has `min_size_mm` (CR [#3520]; without them the script has no line for either), `Mesh.MshFileVersion = 4.1` and `Mesh.SaveAll = 1`, and `Mesh.ElementOrder = 2` when
   `params.json` has `"order": 2` (Tet10 and Tri6, mid-edge nodes on the CAD geometry); merges `input.step`;
   on every run, then sets `Geometry.ToleranceBoolean` to `boolean_tolerance_mm` and removes every curve with
   no adjacent surface (free sketch curves); if `heal.json` exists, then removes each `drop` solid (`occ.remove`, recursive) and then again every curve with
   no adjacent surface, cuts each `cut` pair's object by its tool (`occ.cut`, `removeTool=False`, so the
   tool stays) and names each result volume with the object's raw name (`setEntityName`), after a `synchronize`
   each; exits non-zero with a `heal.json:` stderr line naming the solid when it is unknown or matches more
   than one volume, is dropped twice, or is cut and dropped (or cut by itself), or when a cut leaves nothing
   of its object or splits it into several volumes and a later pair uses it again;
   fragments every volume against the others (`occ.fragment`, the API form of
   `BooleanFragments{ Volume{:}; Delete; }{}`), so bonded parts share one conformal mesh and each pair of
   touching faces becomes one interior surface; if `faces.json` exists, finds for each name the one
   surface whose closest point (`getClosestPoint`) is within `probe_mm` of its point and inside the
   trimmed face (`isInside`, parametric), so a coplanar neighbour does not count; exits non-zero with a
   stderr line naming the face when a name is repeated, a point is not three finite numbers a double can
   hold, no surface or more than one matches, or the name is `gmsh:<tag>` of another surface, interior
   ones included ([face-map errors](#face-map-errors)); leaves out the solids of `quad_rims`, when given
   ([quad rims](#quad-rims));
   meshes in 3D; merges coincident nodes (`removeDuplicateNodes`) on every run, with or without `heal.json`: the seam
   duplicates `fragment` and the cut leave; writes `mesh.msh` and `names.json`.
4. `names.json` is a UTF-8 list of `{"dim", "tag", "name"}`: one `dim` 3 entry per volume with a non-empty
   `getEntityName` after fragmenting (raw Gmsh names, e.g. `Shapes/two_slab/2/glass`), and one `dim` 2
   entry per face of `faces.json` (`tag` the matched surface, `name` the map name), and with `quad_rims` one per
   surface of a rim ([quad rims](#quad-rims)).
5. The client reads `mesh.msh` (MSH 4.1 ASCII) with `rumi_mesh::read_msh`, then applies the names: a
   volume's region is the last `/` component of its name (`glass`); two different raw names with the
   same region (`Shapes/a/1/lens`, `Shapes/b/2/lens`), a named solid whose region starts with `gmsh:`
   (kept for unnamed volumes), or a volume tag named twice with different regions, are
   `Error::RegionName` naming it or them, never merged. Solids with the same raw name (instances of one
   part, or distinct parts a flat export names alike) share one region. Regions are never keyed by the
   full path (Onshape's instance ids change per export). A volume with no name, or one OCCT named itself
   (`Open CASCADE STEP translator 7.8 1`, which Gmsh 4.15.2 gives `bar.step`'s solid), keeps region
   `gmsh:<volume tag>`. Each `dim` 2 entry renames boundary tag `gmsh:<tag>` to its map name,
   unless it is one of the [face-map errors](#face-map-errors); unmapped faces stay `gmsh:<surface tag>`.
   Between the read and the names, `read_run` drops every node no volume element uses (the other nodes
   keep their order, renumbered), every boundary triangle and quad on a dropped node, and any tag left with
   none ([#2928]): `occ.cut` leaves orphan surfaces whose nodes sit in no tet, and they make a
   thermal solve singular. So a surface that is only an orphan has no boundary tag at all, mapped or not.
   `open_mesh` then runs `rumi-validate`, and on an `"order": 2` mesh looks for folded elements (ADR-0099): Gmsh puts each boundary
   mid-edge node on the geometry without looking at the element it bends. The mesh step repairs such a mesh once it has passed the checks
   (ADR-0100). It moves mid-edge nodes in the mesh it returns, not in `mesh.msh`, and writes `mesh_notes.json`
   (`{"warnings": ["<text>"], "repaired_to": 0.1}`) into the run. `repaired_to` is the limit of the repair: every element then has det J
   of at least this share of its straight element's. With it, `read_run` repairs the mesh again in the same way. A run without it keeps
   its mesh: there, an element no displacement can be solved on is `Error::Folded`, and one folded only for frequencies or the stress at
   the nodes is a warning. The protocol's own files and so the run ids are unchanged.

## Quad rims

A run may leave solids out of the mesh: lenses, meshed apart and joined to the barrel along their rims (plan [#3571],
ADR-0106). Client: `mesh_step_rims`, whose `params.json` then also holds `"quad_rims": [{"solid": "Lens 1", "sectors": 60, "rows": 2}, ...]`, a solid named as in `heal.json`. The client refuses a solid given twice, fewer than 3 sectors and
no row. The functions that do this are in `rims.py`, apart from the driver `mesh.py`. A run without the setting gets the
driver alone, so it keeps its script and id; a run with it gets a `mesh.py` with those functions before `gmsh.initialize`
and the calls around `generate(3)`.

After the `faces.json` names are matched, for each entry:

1. The solid must have exactly one neighbour, a solid that is not itself left out. The faces the two share must each
   have four edges and together be a band around the rim, and `sectors` must divide evenly over them.
2. The solid's volume and its other faces are removed, with their `faces.json` names.
3. The band is meshed transfinite, `sectors` around by `rows` across, recombined into quads.
4. The surfaces are meshed (`generate(2)`), and each quad gives way to the four side triangles of a pyramid, its apex
   half the quad's size (the root of the product of two sides) along the quad's normal, away from the solid's centre of
   mass. `generate(3)` meshes the tets against them; Gmsh's own pyramids leave overlapping tets (CR [#3613]).
   `Mesh.Renumber` is 0, so the node tags kept for the pyramids stay.
5. After `generate(3)` the side triangles go, the 4-node quads go on the rim's surfaces and the 5-node pyramids into
   the neighbour's volume.

Each surface of a band has a `dim` 2 entry in `names.json` named `<neighbour>:<solid>` (`Barrel:Lens 1`), which
`read_run` collects into one `boundary_quads` tag. `read_msh` puts each tet's mid-edge node on a pyramid's edge at the
middle of the edge, and the repair of ADR-0100 leaves it there.

A `quad_rims:` line on stderr names what is refused: a solid that is unknown or named twice by the STEP, one with no
or several neighbours, two left-out neighbours, a shared face without four edges or not part of a band, sectors that
do not divide, and a `faces.json` name on the band or equal to the band's name.

## step_import

What Gmsh's `occ` kernel (OCCT) reads from a STEP file: the reference `rumi-step` is tested against (plan [#834],
ADR-0004). Client: `rumi_mesh_gmsh::step_import(step, runs_root) -> Result<(Run, StepSummary), Error>`, in a
`rumi-jobs` run (tool `gmsh-step-import`, version = the pin) apart from the `gmsh` mesh runs.

1. The same version check as the mesh protocol, step 1.
2. The client writes `input.step`, `params.json` (`{"degenerate_mm": <rumi_core::tolerance::COINCIDENT>}`) and
   `step_import.py` (`crates/rumi-mesh-gmsh/src/step_import.py`, embedded in the client).
3. It runs `python3 -I step_import.py` there. The client starts the script from a few lines given to `python3 -I -c`, which also end the process when its standard input closes. The client holds that input open, so the script ends when the client does, however it ends ([#3535]). The script runs `occ.importShapes` and `synchronize`, then writes
   `summary.json`: `gmsh_version`, `occt_version` (from `General.BuildInfo`), `free_curves` (curves with no
   adjacent surface) and `volumes`, ascending by tag, each with `tag`, `faces` (the faces bounding it), `edges`
   (the distinct edges of those faces), `degenerate_edges` (those with `occ.getMass` at most `degenerate_mm`,
   a sphere's poles, or with no 3D curve, `getType` `"Unknown"`: OCCT's inserted wire-closing edge), `bbox` (`getBoundingBox`, which Gmsh pads by 1e-7 mm and which is loose on B-splines)
   and `tessellation_bbox` (the same with `Geometry.OCCBoundsUseStl` on and `Mesh.StlAngularDeflection` set to 0.02 rad, down from the 0.3 default: the default's polyline sags 0.126 mm on a 279.4 mm arc, 0.02 rad leaves 3.5e-3 mm there; 0.01 rad leaves 9e-4 mm but takes a hundred seconds on CTC 5 rd). Boxes are `{"min": [x, y, z], "max": [x, y, z]}`, mm.
   It also writes `mass.json`, `{"volumes": [...]}` ascending by tag, each with `tag`, `area` (the sum of
   `occ.getMass(2, f)` over its faces, mm²), `volume` (`occ.getMass(3, tag)`, mm³) and `centroid`
   (`occ.getCenterOfMass(3, tag)`, mm).
4. The client parses it into `StepSummary` (`mass.json` too: each `StepVolume.mass`, with `Area` and `Volume`). Each `<stem>.oracle.json` in `fixtures/step/` (listed in `fixtures/README.md`) is `summary.json` as
   recorded; `rumi-step`'s tests read them and need no Gmsh, and `rumi-mesh-gmsh`'s `tests/step_import.rs` re-runs
   each fixture and compares (counts exactly, boxes within `rumi_core::tolerance::ORACLE_BBOX`), so a pin
   change shows as a diff. Record with the venv's `bin` on `PATH`: `cargo run -p rumi-mesh-gmsh --example record_oracle -- <dir>`
   (`rumi_mesh_gmsh::record_oracle`) runs `step_import` on every `.stp`/`.step` in `<dir>` and writes `<stem>.oracle.json` and
   `<stem>.mass.json` beside it, or `<stem>.occt-refused.json` with the error when OCCT refuses the file; to re-record, run it on
   `fixtures/step` and on `fixtures/step/nist`. `fixtures/step/<stem>.mass.json` is the run's `mass.json`
   as recorded, a sibling because a modified `.oracle.json` trips `scripts/check-immutable.sh`; `tests/step_import.rs`
   re-runs each fixture's `mass.json` and compares (relative `rumi_core::tolerance::NURBS_ORACLE`, centroids within `ORACLE_BBOX`).

## Face-map errors

Each is an error whose message names the face (or both faces), except a map that is not JSON, not an
object, or has a whole number too long to read.
`mesh_step` returns every one as `Error::GmshFailed`; `open_mesh` returns those the client finds as
`Error::FaceMap`.

- `mesh.py`: a file that is not valid JSON or not UTF-8, e.g. a syntax error, an empty file, a
  Latin-1 name or JSON nested past Python's recursion limit (`not JSON: <decoder message>`, which gives
  the line and column, or the byte position; for nesting, Python's recursion message).
- `mesh.py`: a whole number of more digits than Python reads (`a whole number has more than 4300 digits, the most that Python reads`);
  this message names the file, not a face.
- `mesh.py`: a top level that is not a JSON object (`want an object from face name to [x, y, z] mm`).
- `mesh.py`: a name given twice (`given twice`); JSON would otherwise keep only the last. Only top-level
  keys are names: a key repeated inside a point's value is not reported as a face, and the value fails
  the point check below.
- `mesh.py`: a point that is not a list of three finite numbers a double can hold (`wants [x, y, z] mm`).
- `mesh.py`: a point on no surface (`lies on 0 surfaces`).
- `mesh.py`: a point on several surfaces, e.g. on an edge (`lies on 2 surfaces`).
- `mesh.py`: a name equal to another surface's `gmsh:<tag>`, interior ones included (`has the tag of surface`); the `gmsh:` prefix itself is not reserved.
- client: a point on an interior surface, a bonded interface between two volumes (`not a boundary face`).
- client: two names on one surface (`both lie on surface`).
- client: a name equal to another surface's `gmsh:<id>` tag (`has the name of boundary tag`).

Units: Gmsh keeps the STEP's mm (the OpenCASCADE import does not rescale an mm STEP).
Face tags: faces are named by the optional point map `faces.json` (E3-09 v1); the rest are
`gmsh:<surface entity tag>` after fragmenting, from the `$Elements` block of each boundary triangle. No STEP
face name reaches Gmsh ([#62]). Surface ids are not stable across Gmsh versions, geometry edits or
fragmenting, so the map is keyed by a point, never an id.
The run's input hashes cover `input.step`, `params.json`, `mesh.py` and, when present, `faces.json` and `heal.json`, so the
mesh size, the tolerance, the driver, the face map and the heal map are part of the run id.

[#2928]: https://github.com/ELEOptics/rumi/issues/2928
[#3520]: https://github.com/ELEOptics/rumi/issues/3520
[#3535]: https://github.com/ELEOptics/rumi/issues/3535
[#3571]: https://github.com/ELEOptics/rumi/issues/3571
[#3613]: https://github.com/ELEOptics/rumi/issues/3613
[#62]: https://github.com/ELEOptics/rumi/issues/62
[#834]: https://github.com/ELEOptics/rumi/issues/834
