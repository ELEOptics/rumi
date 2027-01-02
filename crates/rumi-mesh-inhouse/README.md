# rumi-mesh-inhouse

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

STEP, or parts built from parameters (`rumi-parts`, spec E4-18), to a `VolumeMesh` with the in-house mesher (plan 2470,
spec E4-09): Tet4, and Tet10 for one or several parts or solids (ADR-0064, ADR-0070). A STEP's faces can be named by the
surface they lie on, given by value (spec E3-09 v2, `faces` below). It sits beside `rumi-mesh-gmsh`, the default
and fallback (ADR-0005). A separate crate because the pipeline needs `rumi-step`, `rumi-mesh-surf` and `rumi-jobs`,
which the Delaunay core `rumi-mesh-tet` must not depend on.

One or several solids per model. Several solids become one bonded mesh (below).

## Key types

- `Spec { max_edge, import_tolerance }`: what to mesh.
- `mesh_solids(&StepModel, &Spec) -> Result<VolumeMesh, rumi_core::Error>`: meshes the solids: the sized surface
  (`max_edge` h, `min_angle` 20 degrees, chord max(`MESH_CHORD`, `MESH_CHORD_PER_SIZE` x h): 0.01 mm up to 10 mm, 0.001 h
  above, #3325's B1), `recover_split` (`recover` with E4-08 step 1's split rounds, CR #3223), `refine_frozen_graded` at sqrt 2 h (`INTERIOR_SIZE_BAND`: no
  tet outside the driver's exception with a longer edge) and `GRADE_SLOPE` (ADR-0083: nor one with an edge over the size
  field grown from the surface's own edge lengths at 0.35 mm per mm; `tests/graded_stc08.rs`, the user's 15% bar on nist
  stc_08, fetched tier), `improve` (its stall end test: `tests/stall_rule.rs`; its flips, merges, insertions and smoothing can lengthen
  some edges again: the slab of `fixtures/heat_load` at 0.1 mm ends with interior edges to 2.12 h, median 1.00 h, 90%
  of all edges within h / sqrt 2 to sqrt 2 h; ADR-0071), then every `Check::ALL`. The region
  is the product name, face tags of one solid are `brep:<i>` (several: below). Before the checks it
  compares the boundary with the surface: the mesh's first nodes must be `recover`'s, bit for bit (they may differ
  from the surface's by up to `PLANAR_SNAP`, which `recover` snaps by design), and each tag's triangles must be the
  surface's, by node id and winding, but for these (spec E4-09): on a tag the overlay did not bond, each flat patch of
  two or more triangles (E4-07 step 6.0's rule, computed by the check) may be any triangulation of it whose extra
  nodes are `recover`'s reported points on its outline or inside it, by four exact conditions (CR #3223 decisions 4
  and 5); a triangle of its
  own may be split at reported points on its edges (CR #3223); every reported point must lie within `PLANAR_SNAP` of
  the edge it splits or, inside a flat patch, of the patch's plane (exact `orient3d`; CR #3249), so a tent or a dent is
  refused; two such triangles may carry their quad's other
  diagonal when the quad's two surface triangles are within `FEATURE_ANGLE` (any swapped quad bent past it is refused,
  CR #3324); a quad at a reported point may come back on its other diagonal (E4-08's wall swap), put back first if its
  two triangles are within `FEATURE_ANGLE`, and what it gives back must then be the surface's or half of a quad E4-08
  may swap (its two surface triangles within `FEATURE_ANGLE`; CR #3300); a bonded tag must hold the surface's triangles exactly, with no reported point; else
  `Error::Failed { what: "boundary", .. }`.
- `solid_surfaces(&StepModel, &Spec) -> Result<Vec<SurfaceMesh>, Error>`: the surface each solid is volume-meshed
  from in `mesh_solids` (sized, overlaid when there are several); `mesh_surface(&SurfaceMesh, max_edge)` volume-meshes
  one of them alone, region `surface`, with `mesh_solids`' stages and checks. A failing solid's surface, dumped, is a
  repro of the tet stage alone (row AZ, `rumi-mesh-score dump`).
- Several solids (`mesh_solids`): `interface::overlay` of the sized surfaces, each solid frozen-meshed on its overlaid
  surface, nodes merged through the overlay's shared node ids (never by coordinates, ADR-0007; the lower mesh's copy
  of a node's coordinates is kept), the shared triangles dropped from the boundary, regions named by product (two
  solids of one product are `Error::NotImplemented`), tags `brep:<k>:<i>` for solid `k` (index in `StepModel::solids`)
  and face `i` (ADR-0054); a wholly bonded face has no tag. What bonds: only exactly coplanar planar faces of
  opposite normals that overlap (axis-aligned ones within `COINCIDENT` after projection, see `interface::overlay`);
  curved faces, tilted near-coplanar pairs and faces that only touch do not bond, and stay boundary. On a bonded face
  the boundary check is strict: its triangles equal the overlaid surface's, no other diagonal; a swap is
  `Error::Failed { what: "boundary", .. }`, never a wrong mesh. Each solid is recovered with `recover_split` (E4-08
  step 1's split rounds, CR #3223); on a face that is not bonded, a surface triangle may come back split at
  `recover`'s reported Steiner points on its edges, and a Steiner point on a bonded face is `Failed` `boundary`; where
  the restoring step's wall swap changed a quad at such a point, the check puts that quad back first (above, CR #3300). A triangle whose surface nodes are on several patches of its tag is compared with the patch whose surface triangle holds one of its directed edges, and only where none does with the plane nearer its centroid (CR #3336). Two bonded faces whose common loop each solid's
  surface mesher sampled differently (it splits the boundary pieces its own faces ask for: a spacer's end and a
  retainer's end on one circle) first get the union of both samplings (below, `interface::overlay` step 2).
- `mesh_step(step, &Spec, runs_root) -> Result<(Run, VolumeMesh), rumi_core::Error>`: reads `step` with the spec's
  import tolerance (a missing file is `Error::Failed { what: "io", .. }` naming the path), refuses a
  `<stem>.faces.json` or `<stem>.heal.json` beside it (`what: "sidecar"`, naming the file), meshes, and writes
  `input.step`, `params.json`, `tags.json` and `mesh.vtk` into a `rumi-jobs` run (tool `inhouse`; a repeated call of the same build reuses the complete run, `Run::start` and `run.hit`, and writes nothing, opening its mesh). `mesh.vtk` is the
  Tet4 geometry (`rumi_mesh::write_vtk`, no fields); `tags.json` is `{"regions": [<each tet's region, in tet order>],
  "boundary": {"<tag>": [[a, b, c], ...]}}`, integers and strings only (coordinates stay out of JSON: serde_json's
  default float parse is not guaranteed exact). `tags.json` is written before `mesh.vtk`; a run needs both.
- `mesh_parts(&[Part], max_edge) -> Result<VolumeMesh, rumi_core::Error>`: the same pipeline on parts built from
  parameters (`rumi_parts::Part`, ADR-0063). The region of a part is its name and the boundary tags are its face
  tags, unchanged (the caller's cap tags, `<name>:<face>`); several parts bond as several solids do. A face tag
  two parts give is `Failed { what: "parts", .. }`: two faces are never merged under one tag. No file, no sidecar.
- `promote(&VolumeMesh, &[Part]) -> Result<VolumeMesh, rumi_core::Error>` (`src/tet10.rs`, ADR-0064): the Tet10 mesh of
  a Tet4 mesh of parts. One mid-edge node per edge after the corner nodes, `tet_mids` and `boundary_mids` in VTK
  order (ADR-0024). A mid-edge node is the midpoint, except on the boundary: between two faces of one part, the
  nearest point of a curved B-rep edge they share and both end nodes are on; between faces of two bonded parts, of
  a curved B-rep edge of any of those faces both end nodes are on, within `MID_NODE_SAG` (twice `MESH_CHORD`) of the midpoint; inside a curved face, the face's nearest point
  (`rumi_brep::query::closest_point`). A tet whose Jacobian determinant is not positive at one of the nine points
  `rumi-fem` integrates a Tet10 at is `Error::Failed { what: "tet10", .. }` naming it: nothing is straightened.
  An edge where two bonded parts meet carries a tag of each, and its node goes on the curved B-rep edge of either
  part that both its end nodes lie on, within `MID_NODE_SAG` (twice `MESH_CHORD`) of the midpoint (`promote_bonded`, tested on lens 1 on its barrel seat, a retainer on a
  spacer and the triplet). Any number of parts (ADR-0070).
- `mesh_parts_run(&[PartSpec], max_edge, Order, runs_root) -> Result<(Run, VolumeMesh), rumi_core::Error>`: builds the
  parts (`BrepChecks`; a refused parameter is `Failed { what: "parts", .. }` before the runs root is touched, a part the builder
  refused `Failed { what: "part build", .. }`),
  meshes them, `Order::Quadratic` (one or several parts, ADR-0070) promotes and validates, and writes `parts.json` (every parameter, defaults
  included, in the `mesh` tool's field names), `params.json`, `tags.json` and `mesh.vtk` into a run of tool `inhouse`.
  A Tet10 run's `tags.json` also holds `tet_mids` and `boundary_mids`; a Tet4 run's does not, so its files are
  what they were.
- `faces` (`src/faces.rs`, spec E3-09 v2, row `step-faces`): a STEP's faces named by geometry. `FaceQuery { tag,
  surface: Option<GivenSurface>, at: Option<Point3>, solid: Option<String> }`; `GivenSurface` is a `Plane { point,
  normal }`, `Sphere { centre, radius }`, `Cylinder { axis_point, axis, radius }` or `Cone { apex, axis, half_angle }`
  in the STEP's frame (mm after `rumi-step`'s unit conversion). `check_queries` refuses bad values before any file is
  read (`Failed { what: "faces" }`: an empty tag or one starting `brep:` or `gmsh:`, a tag given twice, neither
  `surface` nor `at`, a non-finite number, a zero direction, a radius not above zero, a half angle outside (0, pi/2),
  an empty `solid`). `match_faces(&[(&Brep, &str)], &[FaceQuery]) -> Result<Vec<MatchedFace>, Error>` gives each
  query its one face: a face matches a surface when its own analytic surface (`rumi_nurbs::Surface::analytic`) is the
  given one within `PROBE`, compared as geometry at the centre of the face's box (`rumi_brep::query::face_bbox`),
  never as parameters (a direction within `PROBE` over the box's diagonal; a plane's normal and an axis by line, a
  cone by its apex and opening side); `at` keeps the faces within `PROBE` of the point (`query::closest_point`), and
  `solid` the faces of that product. A B-spline or torus face never matches a surface by value: name it by `at`. No
  face, several faces, two tags on one face, or an unknown `solid` is `Failed { what: "face match" }`, the detail
  naming the nearest candidates or the several solids and faces and what to add.
- `mesh_solids_with_faces(&StepModel, &Spec, &[FaceQuery]) -> Result<VolumeMesh, Error>`: `mesh_solids` with each
  matched face carrying its query's tag instead of `brep:<i>` or `brep:<k>:<i>` (the B-rep copies are retagged with
  `Brep::set_face_tags`, then meshed as named solids); every other face keeps its generated tag, and the nodes, tets
  and triangles are `mesh_solids`' (the tags name, they do not move a node). A matched face bonded over its whole area
  has no boundary triangle and is `Failed { what: "face match" }`. With no query it is `mesh_solids`.
- `mesh_step_with_faces(step, &Spec, &[FaceQuery], runs_root)`: `check_queries` first, then `mesh_step` with the
  queries; with one or more the run also holds `surfaces.json` (the queries sorted by tag, every field written, so the
  order they are given in is not part of the run). `mesh_step` is it with no query, with the run id it always had.
- `promote_solids(&VolumeMesh, &StepModel, &[FaceQuery]) -> Result<VolumeMesh, Error>`: `promote` for a Tet4 mesh of a
  STEP's solids made with the same queries: the faces are found on copies of the solids where every face carries its
  mesh tag (the query's, or the generated one written onto it). Any number of solids, as of parts (ADR-0070).
  The `mesh` tool's `order: quadratic` with
  `mesher: inhouse` and a `step_path` runs it through `mesh_step_ordered` (ADR-0068).
- `mesh_step_ordered(step, &Spec, &[FaceQuery], Order, runs_root) -> Result<(Run, VolumeMesh), Error>`:
  `mesh_step_with_faces` (which calls it with `Order::Linear`, same run and id) in an order; `Order::Quadratic`
  promotes the Tet4 mesh of a STEP (`promote_solids`, then the mesh checks) and adds `"order": "quadratic"` to
  `params.json` (ADR-0068; more than one solid, ADR-0070).
- `Chords { default: Option<DistTol>, by_tag: BTreeMap<String, DistTol> }` (`Chords::smallest`: the smallest chord a face can have), `mesh_parts_run_chords(.., &Chords, ..)` and
  `mesh_step_chords(.., &Chords, ..)` (B2 of #3325): the caller's chord for every face or for the faces of a mesh tag
  (a part's `<name>:<face>`, a STEP's `brep:<i>` / `brep:<k>:<i>`, a named face's tag); `default: None` is B1's sized
  chord. A chord not finite, not above zero or over the size, or a tag no face has, is `Failed { what: "chord" }`
  before anything is meshed (finer than `MESH_CHORD` is allowed). A curve takes the finer chord of its two faces; two
  faces that may bond take the smallest chord among themselves and the faces sharing an edge with them (those neighbours
  keep their own), so both solids sample a shared rim alike; the overlay matches samplings within the largest chord in use (`interface::overlay_at`), and Tet10 bounds a
  mid node across parts by twice the smallest chord of its edge's faces. `params.json` adds `chord_mm` and `chord_by_tag` (sorted by tag) only when
  given, so a run with none keeps `mesh_parts_run`'s and `mesh_step_ordered`'s id. The chord bounds the surface mesh;
  a wall quad the volume stage leaves on its other diagonal (spec E4-09's wall swap) with a triangle past its face's
  chord is split at the true-surface point nearest that diagonal's midpoint and the surface recovered again, for at most
  `WALL_SPLIT_ROUNDS` rounds, before the one refinement (CR #3488); a bonded face is never split, and a quad still past after the rounds is kept (#3364).
- `Settings { min_angle, surface_angle, growth, thin_walls, max_nodes, max_face_points, max_find_steps_per_tet, max_place_steps_per_tet, max_put_backs, max_stalled_rounds }`, `mesh_step_set(.., &Settings, ..)` and `mesh_parts_run_set(.., &Settings, ..)` (row
  `settings`): the caller's settings besides the size and the chords. The entries above are these with `Settings::default()`. `Settings::check`
  refuses a value out of its range as `Failed { what: "setting" }`, naming the setting. `params.json` has a setting only when it is given (`surface_angle_rad`,
  `growth`, `thin_walls`, `max_nodes`, `max_face_points` and the four below), so the default keeps its id; `min_angle_deg` is always there. `min_angle` also is the angle the overlay aims for
  (`interface::overlay_angled`), which refuses a triangle only under 20 degrees, or under `min_angle` where that is less. Any surface triangle under a
  `min_angle` other than the default 20 is kept and warned of (`Settings::angle_text`, in `mesh_notes.json` and `run_warnings`). Tested by `tests/settings.rs`.
  Ranges, reasons, gain and cost: `docs/agent-guide.md`, "Settings of a mesh". `max_nodes` is the whole mesh's: bonded solids share it (`SharedNodes`),
  each may add what the others have left, and a node two of them share counts once; a mesh that needs more is refused, and the improvement pass only stops.
  `max_face_points` is `rumi_mesh_surf`'s `max_points_per_face` and the overlay's budget. Tested by `tests/limits.rs`.
  `max_find_steps_per_tet` and `max_place_steps_per_tet` are `rumi_mesh_tet::SearchLimits`, and `max_put_backs` (`DEFAULT_PUT_BACKS`) ends the boundary check's search
  for the order in which one point's wall swaps are undone. They guard against searches that don't end, and the error names the one reached. Tested by `tests/search_limits.rs` and beside the code.
  `max_stalled_rounds` is `recover_split_within`'s `max_rounds` (CR #3689): a solid's recovery gives up after that many split rounds in a row that do not help, and
  the error names it. Tested by `tests/stalled_rounds.rs` and beside the code.
- Solids that may bond, directly or through others (`facing_groups`), are meshed under one surface size field (row
  graded-surface): each solid's first pass gives its thin walls, and where the group has any, every solid of it is meshed
  again under the walls of all of them (`tests/bonded_thin_wall.rs`), so a shared edge is graded alike on both sides. A
  piece one solid's face asks to have split (spec E4-05, step 6) and the other's does not is a shared edge with different
  nodes to the overlay: the splits on faces that may bond are then given to every solid of the group and it is meshed
  again, at most `SHARED_SPLIT_ROUNDS` times, with or without a thin wall. After that, or with no new split, the overlay's
  refusal stands.
- A run under the thin-wall cap that fails, at the surface, the overlay, the volume or a check, is run once more without it
  (`or_without_cap`), and that mesh or error is the result, so the cap refuses no model that meshes without it. When both runs fail
  with different errors, a `note:` line on stderr has the first. Such a model takes both runs' time,
  and nothing in the result says that the cap was dropped: a `warning:` line on stderr does, with the capped run's error. A run directory keeps that error in
  `thin_wall_cap.json`, and each reuse of the run warns again. With `Settings::thin_walls` given, the text names those values, and when both runs fail the error has both texts. There is no second run where the cap left every surface as it was. Tet10's mid nodes and the check that a named face kept a triangle
  (`faces::reached`) come after and are not covered.
- An edge or vertex the file puts farther off its face than the chord is meshed and warned of (`gaps.rs`, ADR-0093): on stderr before the mesh,
  in the error when the mesh fails, and in the run's `file_gaps.json`, which each reuse says again. `run_warnings(run_dir)` gives those
  texts and the dropped cap's, for a caller with no stderr to read (the `mesh` tool's `warnings`).
- What the mesh itself falls short in is warned of the same way, from the run's `mesh_notes.json`: a face with a wall quad still past its
  chord after `WALL_SPLIT_ROUNDS` rounds of `split_to_recover` (the distance, the chord, how many quads and where), and a solid whose
  improvement pass stopped adding nodes at `NODES_PER_SURFACE_NODE` times its surface's nodes, or at the caller's `max_nodes`. A run with neither has no such file. The
  tests force both with the thread-local `SPLIT_ROUNDS` and `IMPROVE_NODES`. A low angle is not among them: the `mesh` tool warns of it.
- A quad of two shared triangles that one solid's restoring step (spec E4-08 step 1) puts on its other diagonal is put on
  it in both solids' surfaces (`adopt_swaps`), and the two are tetrahedralized again, at most `SHARED_SWAP_ROUNDS`
  times. The check that a bonded tag holds its surface's triangles exactly is unchanged: it refuses a quad the solids
  still disagree on.
- `read_run(run_dir) -> Result<VolumeMesh, rumi_core::Error>`: `mesh.vtk` (`rumi_mesh::vtk::read_vtk`) with the
  regions and boundary of `tags.json`, unvalidated (for `inspect`, which validates itself). A missing file is
  `Error::Failed { what: "io", .. }` naming the path (a missing `tags.json`: a run from before it was written, mesh
  again); text that is not the format, regions that are not one per tet, or a node index past the nodes is
  `Error::Failed { what: "run", .. }` naming the file.
- `open_mesh(run_dir)`: `read_run` then every `Check::ALL` ran and passed, else `Error::Failed { what: "invalid mesh", .. }`;
  for the solvers.
- `interface::overlay(&[SurfaceMesh], max_edge) -> Result<Overlaid, rumi_core::Error>`: for planar faces of two
  meshes that are coplanar with opposite normals (axis-aligned faces within `COINCIDENT` are first projected onto one
  coordinate, the lower mesh's, each node moving on that axis only and by at most `COINCIDENT`; other planes must be
  exactly coplanar by `orient3d`, a tilted near pair is unbonded), identical loops give the second face the first's
  triangles reversed; nested loops get one spade CDT of both faces' boundary edges (20 degree limit, the h area bound),
  split back by region on an axis-aligned plane. `Overlaid { meshes, bonds }`, `Bond { a, b, shared }`. A shared edge
  with different nodes, crossing boundaries, a face meeting two faces (or a node projected to two coordinates) or a nested plane off the axes is
  `NotImplemented`; an overlaid triangle under 20 degrees or the point budget run out is `Failed`, naming the faces.
  A projection or overlay that makes a mesh fail `Check::SURFACE` when it passed before is `Failed`
  (`what: "mesh-inhouse overlay"`), naming the mesh and the step; an input that never passed is not blamed.
  Step 2, before the overlay: a pair whose loops meet at common nodes (exact coordinates) and where one runs from
  `q` back to `p` through nodes the other's edge `[p, q]` skips, each strictly off the line `p q` (`orient3d`) and
  within `MESH_CHORD` of the segment, in order along it (`orient3d` against the plane normal to `p q`), has those
  nodes put into the other mesh's edge (the two triangles on it each split into a fan from their third node; a fan
  triangle that turns over, on the planar face against its off-plane node or on the neighbour against a point off
  the triangle along its normal, is `Failed`), so both loops are the union and bond as identical loops. A node exactly on the other's segment (a
  straight edge's) is not matched: it stays step 3's `NotImplemented`.
  A pair of coplanar, opposite-normal faces whose interiors do not overlap (they only touch at common nodes or along
  identical edges, or only their bounding boxes meet) is not a bond: no triangles change and it is not in `bonds`.
  A node inside the other face's edge is still the `NotImplemented` above (a shared edge with different nodes).

## The axisymmetric mesher (`axi`)

A crate of its own, `rumi-mesh-axi`, until ADR-0102.

Axisymmetric mesher (spec E4-13, roadmap row AW, R9). `mesh_capped_disc(&CappedDisc, &Sizes) -> Result<VolumeMesh, Error>`
maps a `rumi_parts::CappedDisc`'s half-section in `(r, z)` onto structured quads (transfinite interpolation over one
block, or two cut at the smaller seat radius) and revolves them about the part's axis. Quads off the axis become Hex8
cells and quads on the axis become Wedge6 cells, in ADR-0058's layout. No triangulation and no Delaunay step.

- `Sizes { max_edge, sectors }`: `h` in the section and along the rim. `sectors` defaults to `4 ceil(2 pi a / (4 h))`, at least 8, and must be a multiple of 4.
- Tags are the part's (spec E4-18): the two caps (`front_tag`, `back_tag`), `<name>:rim`, `<name>:seat0`, `<name>:seat1`. Hex faces go in `boundary_quads`. The wedges' faces on a cap (its innermost ring) go in `boundary`. All are wound outward.
- Every cell region is the part's `name`. The mesh passes `rumi_validate::validate_cells` (`CellJacobian`, `CellFaces`), or the call is `Error::Failed`.
- Errors: `InvalidInput` for sizes no mesh can have, `Part` for the part's own refusal, `Failed { what: "map" }` for a folded cell.

Tests: `tests/axi_capped_disc.rs` covers a flat disc's counts and its exact inscribed
prism, and the triplet's three lenses against their closed forms within the chord bound.
`tests/axi_band.rs` holds R9's band on one lens against `mesh_parts` + `promote` (Tet10 displacement, Tet4
temperature, ADR-0024): about a minute of CPU, the Tet10 runs most of it.

## Test

`cargo test -p rumi-mesh-inhouse`

`--test step_faces -- --nocapture` prints, per fixture face named by value (the triplet's six `opt:` faces, the
sphere, the slabs, the mirror and the disc), the face matched, Gmsh's nodes on the face OCCT names for the same tag
(`<stem>.faces.json`), their worst distance from the matched face, the box gap and the areas; and the Cooke's faces by
kind. `--test tagged_step -- --nocapture` prints the tagged triplet's `opt:` areas against the caps and lens 1's
Tet4 and Tet10 volume errors.

`--test bonded -- --nocapture` prints, for a retainer on a spacer, for the triplet's lens 1 on its barrel seat and
for the whole triplet (its barrel and three lenses, `opt:0` to `opt:5`; 1 mm, from parameters), the nodes, tets, minimum dihedral, the worst tag area against its closed form and the
bonded area against the overlap's.

`--lib bonded_parts -- --nocapture` prints, for lens 1 on its barrel seat and a retainer on a spacer promoted to
Tet10 as one bonded mesh (`promote_bonded`), the edges where the parts meet, how many left their
midpoint, and the worst distance of a mid-edge node from its faces' closed forms and from equidistance;
`--lib the_triplet_from_parameters -- --nocapture` the same for the whole triplet.

`--test parts -- --nocapture` prints, for the fixture mirror's disc and the triplet barrel from parameters, the nodes, tets,
minimum dihedral and the worst tag area against its closed form; `--test tet10 -- --nocapture` the Tet4 and Tet10
volume errors of a small capped disc at two sizes and the worst distance of a mid-edge node from its face.

Demo (plan 2470, M2): `cargo test -p rumi-mesh-inhouse --test r6 -- --nocapture two_slabs triplet` prints each
region's nodes, tets and minimum dihedral and the shared triangles, and writes `target/inhouse/triplet.vtk`
(cell data `region`).
