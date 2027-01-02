# E4-09 ([#2472]): The frozen volume mesher and the interface overlay

- Status: approved 2026-11-26 (the user's `accept` on [#2494], the escalation of [#2472], ADR-0012; plan [#2470], row AK); the overlay's
  coplanarity amended by CR [#2529] (the user's `continue` on [#2527], 2026-11-29): axis-aligned faces within `COINCIDENT`
  are coplanar (part 3 step 1); the frozen driver's new-face test by CR [#3223] (the user's "Add the refusal
  (Recommended)", 2026-12-14; part 1 step 5); `improve` amended by CR [#2535] (the user's accept on [#2536], 2026-11-29): it locks the
  boundary only, not the exception (part 2, Outputs); the boundary's wall-quad diagonals by CR [#2614] (the user's `accept` on
  [#2615], 2026-11-30, item [#2617]): a quad of two triangles may carry its other diagonal (Outputs, `Frozen`); the size
  bound by ADR-0071 (the user's "Size the interior", 2026-12-09): `refine_frozen_sized`, the frozen driver with a size
  bound, which the in-house mesher calls with sqrt 2 `h` (rule v3; Inputs, Outputs, Algorithm part 1); the graded size
  field by ADR-0083 (CR [#3370]; the user's "Split it, 15% bar" and "0.35", 2026-12-17): `refine_frozen_graded`, the
  sized driver with a size field grown from the surface at `GRADE_SLOPE`, which the in-house mesher calls in place of
  `refine_frozen_sized` (rule v4; Inputs, Outputs, Algorithm part 1); the boundary with
  `recover`'s Steiner points by CR [#3223] (the user's "Amend E4-09 with (A') (Recommended)", 2026-12-14): the in-house
  mesher recovers with `recover_split` (E4-08 step 1's split rounds), and on a non-strict tag a surface triangle may be
  tiled at `recover`'s reported points on its edges (Outputs, `Frozen`); a flat patch compared as a whole by CR [#3223]'s
  decision 4 (the user's "Amend E4-09 for flat faces (Recommended)", 2026-12-14; Outputs, `Frozen`), reported points
  inside one by decision 5 (the user's "Allow points inside (Recommended)", 2026-12-14); reported points within
  `PLANAR_SNAP` of their edge or plane by CR [#3249] (the user's "Accept 1e-9 mm, reuse it (Recommended)", 2026-12-14;
  Outputs, `Frozen`); `improve`'s stall end test and `IMPROVE_STALL_GAIN` by CR [#3299] (the user's "Approve as
  written (Recommended)", 2026-12-15; part 2, Constants); a wall swap at a reported point by CR [#3300] (the user's
  "I approve rumi's two CRs", 2026-12-15, and "Yes, I accept" for the revised sentence, 2026-12-15; Outputs, `Frozen`);
  every swapped wall quad within `MESH_ANGLE` by CR [#3324] (the user's "all", 2026-12-16; Outputs, `Frozen`); the
  patch a triangle on several is compared with, by its directed surface edge first, by CR [#3336] (the user's "Approve as
  written", 2026-12-16; Outputs, `Frozen`);
  a sized mesh's chord, max(`MESH_CHORD`, `MESH_CHORD_PER_SIZE` x `max_edge`), and Tet10's mid-node sag across parts at
  twice that chord, by [#3325]'s B1 (the user's "Both: B1 default, B2 override", "k = 0.001" and "Land B1; fix #3342
  alongside", 2026-12-16; Inputs, Tet10); the patch a triangle with no surface edge is compared with, by the surface
  edge one of its edges runs along from a reported point, by CR [#3342] (the user's "Approve both", 2026-12-16;
  Outputs, `Frozen`); the wall-swap undo's choice among put-backs, the first sequence after which the point undoes, by
  CR [#3342] (the user's "Add the sentence", 2026-12-16; Outputs, `Frozen`); the caller's chords, by B2 of [#3325]
  ([#3363]; the user's "Approve as written" for the spec text and "Approve all three" for departures 1 to 3, 2026-12-16, relayed by the director on #3363; and "Document now, fix next" for the volume chord; then "Fix the text" for the bonded faces, "Per-edge bound" for Tet10 and "Approve" for the
  corrected volume-chord figures, 2026-12-16, relayed by the director; Inputs); split to recover, by CR [#3364] (the
  user's "Approve" for its wording, 2026-12-16, relayed by the director, with two phrases corrected to where the wall
  swap is made: after `refine_frozen_sized`, not `recover_split`, and "recovers and refines" for "recovers"; then the
  user's "Accept both" for those two phrases and for the two fetched meshes it changes, 2026-12-17, relayed by the
  director: stc_09 ap242-e3, one quad split, 75,418 to 75,516 tets, and ftc_08 ap242-e2, two quads, 1,007,682 to
  1,007,452 tets, both under-bar at the same min dihedral; no committed-tier model changes; Inputs);
  one size field per bonded group, the shared splits and the shared diagonals by CR [#3414] (the user's "Approve", 2026-12-23, relayed by the
  director; Inputs, Outputs); the run without the cap when it fails by the same CR (the user's "Yes, try without it", 2026-12-23; Inputs); the limit on bonded faces of different
  outlines, approved under the user's delegation of 2026-12-23 (Inputs); the note of a dropped cap in its run, and no second run on the same surfaces, by CR
  [#3417], approved under the user's delegation of 2026-12-23 (Inputs); `improve` takes nodes out by CR [#3486] and ADR-0095 (the user's
  "Approve proposed (Recommended)", 2026-12-26, relayed by the director; part 2 item 4, Outputs, Constants); split to recover's test before the refinement, by CR [#3488] (the
  user's "Yes, if meshes match (Recommended)", 2026-12-25, relayed by the director; Inputs); which nodes `improve` drops at its end, by CR
  [#3513] (the user's "Approve", 2026-12-26, relayed by the director; part 2 item 2); a triangle beside a flat patch, and the first of two errors, by CR
  [#3626] (the user approved the sentences on 2026-12-31; Inputs, Outputs); smoothing keeps nodes apart by CR [#3679]
  (the user approved the sentences on 2027-01-01; part 2 step 1, Inputs); `max_stalled_rounds` by CR [#3689] (the user approved the sentences on 2027-01-01; Inputs)
- Source: Shewchuk, "Tetrahedral Mesh Generation by Delaunay Refinement", Proc. 14th Annual Symposium on Computational
  Geometry (1998), and Cheng, Dey, Shewchuk, *Delaunay Mesh Generation* (2012), ch. 8, for the refinement the frozen driver
  shares with spec E4-08; Freitag and Ollivier-Gooch, "Tetrahedral mesh improvement using swapping and smoothing", Int. J.
  Numer. Meth. Eng. 40 (1997), and Klingner and Shewchuk, "Aggressive tetrahedral mesh improvement", Proc. 16th International
  Meshing Roundtable (2007), for the kinds of operation of the improvement pass (smoothing, edge removal, 2-3 and 3-2 flips,
  insertion; the design lineage only, the algorithm below is the spike's as measured); Chew (1989) and Shewchuk (2002) for
  the overlay's CDT as in E4-05; spade 2.15.1's own docs and source (MIT OR Apache-2.0, ADR-0031: `refine`,
  `RefinementParameters::{with_angle_limit, with_max_allowed_area, with_max_additional_vertices, keep_constraint_edges}`,
  read in the registry source 2026-11-26). Measured: plan [#2319]'s spike
  (`agent_docs/plans/2319-frozen-boundary-spike/frozen.patch`, the only source of the code below, ours, MIT-compatible) and
  doc 14, "Frozen boundary on rumi's sized surfaces, rerun on the fixed head" ([#2458], 2026-11-25). Papers and textbooks
  only (`07-references.md`); no TetGen (AGPL), Gmsh, CGAL, Netgen or CalculiX source is read (ADR-0002, ADR-0013, ADR-0016).
- Crates: `rumi-mesh-tet` (the frozen driver and the improvement pass) and `rumi-mesh-inhouse` (the overlay, `interface.rs`);
  public entry points (ADR-0009, no bare `f64`):
  - `refine_frozen(recovered: &Recovered, bound: RadiusEdge, max_nodes: usize) -> Result<Frozen, TetError>`
  - `refine_frozen_sized(recovered: &Recovered, bound: RadiusEdge, max_edge: Length, max_nodes: usize) -> Result<Frozen, TetError>` (ADR-0071)
  - `refine_frozen_graded(recovered: &Recovered, bound: RadiusEdge, max_edge: Length, slope: Ratio, max_nodes: usize) -> Result<Frozen, TetError>` (ADR-0083)
  - `restore_walls(recovered: &Recovered, max_nodes: usize) -> Result<Restored, TetError>` (the wall swap alone; `Restored::nodes`, `Restored::walls`) and `refine_restored_graded(restored: Restored, bound: RadiusEdge, max_edge: Length, slope: Ratio, max_nodes: usize) -> Result<Frozen, TetError>`: `refine_frozen_graded` in two steps, bit for bit (CR [#3488])
  - `Frozen { refined: Refined, received: BTreeMap<String, Vec<[usize; 3]>>, restore_flips: usize, inserted: usize, refused: Vec<[usize; 4]>, coincident: Vec<[usize; 4]> }`
  - `improve(refined: &Refined, max_nodes: usize) -> Result<Improved, TetError>`
  - `Improved { refined: Refined, ops: Ops }`; `Ops { smooth: usize, flip23: usize, removal: [usize; 5], merged: usize, inserted: usize, rounds: usize, capped: bool }` (`removal[n - 3]` counts rings of `n`, so `removal[0]` is the 3-2 flip)
  - `rumi_mesh_inhouse::interface::overlay(meshes: &[SurfaceMesh], max_edge: Length) -> Result<Overlaid, rumi_core::Error>`
  - `Overlaid { meshes: Vec<SurfaceMesh>, bonds: Vec<Bond> }`; `Bond { a: (usize, String), b: (usize, String), shared: Vec<([usize; 3], [usize; 3])> }` (a face is `(index into meshes, tag)`; each pair is one shared triangle, as
    node ids of mesh `a` and mesh `b`, the second reversed)
  - `TetError` (`#[non_exhaustive]`) gains nothing: `InvalidBound`, `NodeCap`, `NotDelaunay` and `InvalidSurface` are E4-08's.

## Purpose

Turn `recover`'s conforming mesh of one solid (E4-07) into a mesh whose tets are good in the dihedral sense (R6: every
minimum dihedral above 15°) **without ever changing the surface**: the surface mesh the volume step receives is the surface
it returns, node for node and, but for the other diagonal a wall quad of two triangles may carry (Outputs, `Frozen`), triangle for triangle. Spec E4-08's `refine` splits boundary triangles and subsegments to get
a radius-edge bound and needs a size bound to terminate near small angles; plan [#2319]'s spike showed that a driver that
never splits the boundary, with no size bound (rule v2), followed by an improvement pass on the interior, meets R6 on four
solids (hex prism, triplet barrel, triplet lens 1, Cooke Lens 1; Facts). This spec fixes that driver (`refine_frozen`), the
pass (`improve`, which locks the boundary and nothing else; the driver's exception is the driver's alone), every constant by name ([#2341]), and the overlay that makes two solids'
surface meshes agree on the coplanar faces where they touch, so that two solids can be meshed as one conforming mesh (plan
[#2470], M2). It does not change `refine`, `split` or `recover`.

## Inputs and preconditions

- `recovered`: the output of `recover` (E4-07) for one solid, exactly as E4-08 takes it (Tet4, region `"solid"`, passes
  `Check::ALL`, `patches`, the crate-private store).
- `bound`: `RadiusEdge` as in E4-08 (`DEFAULT_RADIUS_EDGE`, 2.5). No `max_edge` for `refine_frozen`: rule v2 is that
  the frozen driver applies **no size bound**. The spike's signature took one, validated it and ignored it; this spec
  removes the parameter.
- `max_edge` (for `refine_frozen_sized`, ADR-0071, rule v3, and for `refine_frozen_graded`, ADR-0083, rule v4): the size
  bound in mm, finite and above zero (else `InvalidBound`). `mesh_solids` passes sqrt 2 times its `h`
  (`INTERIOR_SIZE_BAND`).
- `slope` (for `refine_frozen_graded`, ADR-0083, rule v4): how fast the size field grows away from the surface, in mm of
  size per mm of distance; finite and above zero (else `InvalidBound`). `mesh_solids` passes `GRADE_SLOPE` (0.35), or the caller's `growth`.
- The sized surface (`mesh_solids`, `mesh_parts`, B1 of [#3325]): `rumi_mesh_surf::mesh` with the size `h`, minimum
  angle 20 degrees, or the caller's, and the chord max(`MESH_CHORD`, `MESH_CHORD_PER_SIZE` x `h`), so `MESH_CHORD` exactly up to 10 mm
  and 0.001 `h` above it.
- The caller's chords (B2 of [#3325]): `Chords { default: Option<DistTol>, by_tag: BTreeMap<String, DistTol> }`,
  taken by `mesh_parts_run_chords` and `mesh_step_chords` (the existing entries are these with `Chords::default()`,
  same run id). `default` replaces B1's chord for every face; `by_tag` sets the chord of the faces of a mesh tag (a
  part's `<name>:<face>` or cap tag, `brep:<i>`, `brep:<k>:<i>` of several solids, a named face's tag). Faces that may
  bond (the overlay's planar, coplanar, opposite and overlapping faces, found on a first surface pass) take the
  smallest chord among themselves and the faces sharing an edge with them; those neighbors keep their own chord, and
  only the rim a neighbor shares with a bonding face is sampled finer (E4-05: an edge is cut at the smallest chord of
  its faces). Both solids then sample a rim they share alike,
  and the overlay bonds it as with no chord given. Step 2 (`conform`) matches two samplings of a curve within the
  largest chord in use, not `MESH_CHORD`. A Tet10 mesh moves a mid node across parts onto a curve within twice the
  smallest chord among its edge's faces (the faces of the tags its boundary triangles carry, at the chord each was
  meshed at); `MID_NODE_SAG` (twice `MESH_CHORD`) is that bound at the default chord.
- The caller's settings (CR [#3520]): `Settings { min_angle, surface_angle, growth, thin_walls }`, taken by `mesh_parts_run_set` and
  `mesh_step_set` (the existing entries are these with `Settings::default()`, same run id), with the names, ranges and defaults of E8-01's request
  fields. `Failed { what: "setting" }` for a value out of its range, before anything is read or meshed. `params.json` has a setting only when it is given, but for
  `min_angle_deg`, which it always has.
- The caller's limits (CR [#3541]): `Settings` also has `max_nodes` and `max_face_points`, with E8-01's names, ranges and defaults. `max_nodes` is the
  whole mesh's: a node that bonded solids share counts once, and each solid may add what the others have left. Surfaces that have more, and a
  refinement that takes more, are `Failed { what: "mesh-tet" }`, naming the setting and its value. `improve` takes some nodes out again, so a refinement can take a few
  more than the mesh ends with. `improve` stops adding nodes at the limit, and the run warns, naming it (Run). `max_face_points` is
  `max_points_per_face` (E4-05) and the overlay's point budget in place of `OVERLAY_POINT_BUDGET`. When it is given, the detail of every `Failed`
  of the surface mesher and the overlay names it and its value, and under 100,000 also says that only a larger one raises the limit on edges and boundaries. Among the settings
  that may be the cause of a failed mesh (Errors), `max_nodes` is named only when the step to 10-node elements failed, `max_face_points` never, and `thin_walls: false`
  not on a refusal by `max_nodes`.
- Limits on searches (CR [#3630]; the user approved them on 2026-12-31): `Settings` also has `max_find_steps_per_tet`, `max_place_steps_per_tet` and `max_put_backs`, with E8-01's names, ranges and defaults. They guard against a search that doesn't end, so none of them changes a mesh whose searches stay below it.
  `max_stalled_rounds` (CR [#3689]) is `recover_split_within`'s `max_rounds` (E4-08 step 1), with E8-01's range and default. A refusal at any of the four names it and its value.
- **One size field per bonded group.** Solids whose faces may bond, directly or through others, are one group. Where any of them has a
  thin wall (E4-05), all of them are meshed under the feature points of all, so an edge two of them have is graded alike. Where two
  bonded faces have different outlines, the overlay triangulates them again at `h`, without the field, so a thin wall bonded over part of
  a face can keep triangles of about `h` there.
- **Shared splits.** A boundary piece that E4-05 step 6 splits in one solid and not in another leaves a shared edge with different
  nodes. Where the overlay finds one, the splits on faces that may bond are given to every solid of the group: each splits its own copy
  of the piece, found by its ends within `COINCIDENT`, and the group is meshed again, at most `SHARED_SPLIT_ROUNDS` times. With no new
  split, or after the last round, the refusal stands. This holds with or without a thin wall.
- **Without the cap when it fails.** Where a run with a thin wall ends in an error, at any stage up to the boundary check and
  `rumi-validate`'s checks, the solids are meshed again as if no wall were thin, and that run's mesh or error is the result. When both
  runs fail with different errors, the first error goes to stderr as a note (CR [#3626]). The result does not say which run made it. There is no second run where the cap left every surface as it was, because it would end in the same error.
- Run: when the mesh was made without the cap because the run under it failed, the run also holds `thin_wall_cap.json`,
  `{"dropped": "<the error under the cap>"}`, and every reuse of the run writes the same warning to stderr. When the caller gave `thin_walls`, the
  text also says that those walls have elements of `size_mm`, and names the values given (CR [#3520]). The run's id does not depend on it,
  and any other run has no such file.
- Run (CR [#3432], ADR-0093): when the file has gaps over the chord (E4-05 step 6 (b), File gap), the run also holds `file_gaps.json`,
  `{"warnings": ["<one text per gap, the largest first>"]}`. The texts go to stderr before anything is meshed (the first 20, then how many
  more there are), and again on every reuse of the run. A text names the solid's part when there are several, the face, the edge or
  vertex, the gap, the chord and their sum, and says that the file may have been read wrongly when the gap is over `h`. When the mesh
  fails, the error's detail ends with the largest gap as a possible cause. The run's id does not depend on it.
- Run (CR [#3508]): when the mesh falls short of what was asked, the run also holds `mesh_notes.json`, `{"warnings": ["<one text per
  shortfall>"]}`: one for each face with a wall quad still past its chord after the rounds of Split to recover, with the largest
  distance, the chord, the number of quads and the worst one's place, and one for each solid whose improvement pass stopped adding nodes
  at `max_nodes` (`ops.capped`); and one for the whole mesh when the caller's minimum angle is not 20 degrees and a boundary triangle, or one two regions share, is under it, compared to
  a hundredth of a degree (CR [#3520]): the angle asked for, the smallest one reached, its face (or the two regions) and place, how many triangles are under it and on how many
  faces. A text names the solid's part when there are several. The texts go to stderr when the mesh is made and
  again on every reuse of the run. The run's id does not depend on it, and any other run has no such file.
- Errors (CR [#3520]): when the mesh ends in `Failed` with a setting given and not at its default, the detail ends with those settings and their
  values as a possible cause. The two values of `thin_walls` are among them only when the step to 10-node elements failed: an earlier error under the cap has the mesh made again without it,
  and when that fails too, the detail is that run's error and then the one under the cap.
- Errors: `Failed { what: "chord" }` for a chord not finite, not above zero or over `h`, before anything is read or
  meshed; and for a tag no face has, before the runs root is touched for parts, and leaving no run for a STEP.
- Run: `params.json` adds `chord_mm` (when `default` is given) and `chord_by_tag` (`[{"chord_mm", "tag"}]`, sorted by
  tag) only when given. A run with neither keeps the bytes and the id it had.
- The chord bounds the surface mesh. A wall quad may carry its other diagonal within `FEATURE_ANGLE` (Outputs,
  `Frozen`), and its triangles may sag past the chord. On a 9/12 mm ring at 1 mm, 2 bore quads (4 of 2,251 triangles)
  reach 3.88e-3 mm at 0.002 mm (1.94 times); at the default 0.01 mm the volume boundary is the surface mesh.
- **Split to recover** ([#3364]): after E4-08 step 1's wall swap and before the frozen driver inserts its first point, the driver
  (`mesh_solids`, `mesh_parts` and their runs) looks at each wall quad
  of a tag that is not strict whose two boundary triangles carry the other diagonal from the surface mesh's.
  Where either triangle's centroid is farther from the true surface than its
  face's chord (the chord that face was meshed at: B1's, or the caller's by B2; the distance by
  `rumi_brep::query::closest_point` over the tag's faces), the driver splits that quad in the surface mesh. It adds a
  node at the true-surface point nearest the midpoint of the diagonal the volume mesh carries, and the quad's two
  surface triangles become the four around that node, wound as they were. Then it recovers the split surface
  again and makes the wall swap on it, as E4-08 step 1's split rounds recover again. Only the last surface is refined: the
  frozen driver never changes a wall after the swap, so what the test reads is the same before the refinement as after it.
  It makes at most `WALL_SPLIT_ROUNDS` such rounds
  (6). A quad still past its chord after them is kept, the bullet above holds for it, and the run warns of it (Run). The frozen
  mesher's contract is unchanged, because its surface is the split one. The mesh's nodes are the sized surface's, then
  the split nodes in the order they were added, then the volume stage's own. A run with no such quad is node for node
  the mesh it was before.
- `max_nodes`: the cap on the node count, input nodes included, no default (E4-08). `refine_frozen` and `improve` return
  `NodeCap` at once for an input already over it.
- `refined` (for `improve`): any `Refined` whose mesh passes `Check::ALL`; `exception` is accepted and ignored (`improve`
  locks no tet for it, CR [#2535]). Its boundary may be any, the pass never reads a patch.
- `meshes` (for `overlay`): one `SurfaceMesh` per solid, as `rumi_mesh_surf::mesh` returns it (outward triangles, tags
  `brep:<i>`, E4-05's postconditions, `Check::SURFACE` passing), each solid meshed alone. `max_edge` is the `h` of the
  surface meshes, the area bound of step 4 below.
- Tolerances, all in `rumi-core::tolerance` under one new section, "Volume mesher (spec E4-09)", beside plan [#2278]'s
  `POLE_TIE` (the constants table below). `PLANAR_SNAP` and `FEATURE_ANGLE` are E4-08's for the input-derived exception; the
  overlay also reads the existing `COINCIDENT` (part 3 step 1, CR [#2529]); the boundary check (Outputs, `Frozen`)
  reads `PLANAR_SNAP` again, for how far a reported point may be from its edge or plane (CR [#3249]); no other
  tolerance is read, and no new one is added. Every decision that is a topological decision is a predicate sign (`orient3d`, `insphere_sos`,
  `rumi-predicates`, ADR-0007); a float comparison appears only where the text below says it is a quality measure
  (dihedral, angle, radius-edge), never to decide an orientation or a coincidence, with one exception: the overlay's
  `COINCIDENT` test of part 3 step 1 (CR [#2529]) is a float comparison of coordinates on one axis. It only decides which
  faces are projected onto one plane; every sign after the projection is an exact predicate, so ADR-0007's rule on
  topological decisions holds for the overlay. A second exception is the boundary check's: a reported point's `f64`
  distance to the segment it splits, compared with `PLANAR_SNAP` (CR [#3249]). It decides no orientation: it only
  refuses a point the exact tests would otherwise read through its projection; its plane side is an exact `orient3d`.
  A third is smoothing's (part 2 step 1, #3457): a position within `COINCIDENT` of a node of the link, by `f64` distance,
  is not taken. It decides no orientation and only leaves the node where it was.

### The constants

Each lives in `rumi-core::tolerance` with a unit, a kind and a justification comment (CLAUDE.md, Invariants); the value is
the spike's as measured in [#2458] unless the last column says otherwise. A count is a plain `usize` limit (unit: count; it
has no kind), listed here because [#2341] names it with the rest. Angles are `AngTol`, ratios `RelTol`.

| Name | Value | Unit, kind | What it decides | Justification |
| -- | -- | -- | -- | -- |
| `IMPROVE_MIN_GAIN` | 1e-6 | rad, angle | an operation is applied only if it raises the worst dihedral of what it touches by more than this (spike `EPS`) | 6e-5 degrees, far above the `f64` noise of a dihedral (about 1e-15 rad) and far below a gain worth a round; keeps equal-quality moves from cycling |
| `IMPROVE_ROUND_GAIN` | 1e-4 | rad, angle | a round counts as progress if the worst tet of the mesh gained more than this (spike `GAIN`) | 0.006 degrees; with `IMPROVE_PATIENCE` it ends a pass that crawls |
| `IMPROVE_SMOOTH_BELOW` | 30° | rad, angle | only a vertex whose star has a dihedral below this is smoothed | the measured design ([#2458]); 15° (the bar) plus a margin so smoothing one vertex does not leave a neighbour just under the bar |
| `IMPROVE_TOPO_BELOW` | 30° | rad, angle | edge removal and 2-3 flips are tried on tets below this | as above |
| `IMPROVE_INSERT_BELOW` | 25° | rad, angle | interior insertion is tried on tets below this, when nothing else helped | as above; insertion adds nodes, so it is the last resort and starts lower |
| `IMPROVE_MERGE_TRY_BELOW` | 15° | rad, angle | a merge that needs smoothing, and the nodes around the tet, are tried only on tets below this | R6's bar; at 25° instead, nist ftc_10 rb falls from 16.29° to 13.91° (CR [#3486]) |
| `IMPROVE_MERGE_TRIES` | 3 | count | merges tried per corner | bounds a trial's work; set before the runs, no other value tried |
| `IMPROVE_MERGE_AROUND_TRIES` | 8 | count | merges tried per node around the tet | as above; more, because these tets are few |
| `IMPROVE_MERGE_AROUND_MAX` | 2,000 | count | the nodes around are tried only once fewer tets than this are below `IMPROVE_MERGE_TRY_BELOW` | bounds the work while many tets are bad; as above |
| `IMPROVE_MAX_RING_REMOVE` | 7 | count | the longest edge ring an edge removal handles | the dynamic programme is cubic in the ring; 3 to 7 is what [#2458]'s records used |
| `IMPROVE_MAX_RING_SPLIT` | 24 | count | the longest ring an edge split (insertion) retriangulates | bounds an insertion's work |
| `IMPROVE_MAX_ROUNDS` | 40 | count | rounds of the pass | termination guard; the spike's longest run is in doc 14 |
| `IMPROVE_PATIENCE` | 3 | count | rounds in a row without `IMPROVE_ROUND_GAIN` that end the pass | as measured |
| `IMPROVE_STALL_GAIN` | 1° (π/180) | rad, angle | a round that raises the count of tets under `IMPROVE_INSERT_BELOW` and gains less than this on the worst tet ends the pass | stated before any run (1°, not tuned); about 175 times `IMPROVE_ROUND_GAIN`, so it judges rounds that are growing the mesh's bad set, not rounds that merely crawl (CR [#3299], 2026-12-15) |
| `SMOOTH_STEPS` | 0.4, 0.2, 0.1, 0.05, 0.02, 0.01 | fraction of the shortest edge of the vertex's link, dimensionless | step lengths of the 26-direction local search | as measured; a geometric ladder |
| `SMOOTH_PULLS` | 1, 0.5, 0.25 | fraction of the way to the link's centroid, dimensionless | the Laplacian candidates | as measured |
| `SMOOTH_ITERATIONS` | 6 | count | search rounds per vertex per call | as measured |
| `SPLIT_WINDOW` | 0.05 to 0.95 | parameter of the edge, dimensionless (parametric) | where on the opposite edge a bisector point may fall | a point nearer an end than 5% makes a sliver of its own |
| `BISECTOR_DIR_FLOOR` | 1e-6 | dimensionless (sum of two unit vectors) | the two edge-perpendicular directions are antiparallel: no bisector | 1e-6 is a dihedral within 2e-6 rad of flat, where there is nothing to bisect |
| `BISECTOR_DEN_FLOOR` | 1e-12 | mm² (a length times a cross product of a length and a unit vector), distance-squared | the bisecting plane is parallel to the opposite edge | the spike's literal, absolute, valid for parts in mm (CONVENTIONS); a scale-free form would change the measured design, so a record that shows it matters is a CR |
| `R6_MIN_DIHEDRAL` | 15° | rad, angle | R6's bar: every tet's minimum dihedral is above it | the user's R6 as written, kept on [#2471] (2026-11-26); read by no production code (not the driver, the pass or the pipeline); the acceptance test `crates/rumi-mesh-inhouse/tests/r6.rs` enforces R6, against its own `R6_MIN_DIHEDRAL_DEG`. A mesh under the bar is returned, not refused (CR [#2553], the user, 2026-11-30), so the missing check is not an oversight |
| `OVERLAY_MIN_ANGLE` | 20° | rad, angle | the overlay's CDT angle limit when the caller gives no minimum angle, else the caller's; and the floor of an overlaid triangle, or the caller's angle where that is smaller | the surface mesher's own floor (E4-05, the user's 2026-11-23 decision); the volume mesher's 15° dihedral bar needs no worse a face |
| `OVERLAY_AREA_FACTOR` | 1.5 | multiple of an equilateral triangle's area on `h`, dimensionless | the CDT's maximum triangle area, `1.5 · (√3/4) · h²` | the same rule as E4-05 step 5, so overlaid and plain faces have the same size |
| `OVERLAY_POINT_BUDGET` | 10 000 | count | the most points one overlay may add when the caller gives no `max_face_points` | a guard far above need (a lens annulus at h = 1 mm has some hundreds); a choice, not a measurement; M1's record prints the count used; running out is `Failed` |

[#2341]'s probe constants (`area_part`'s 1e-6 and 5e-4, `fb_probe.rs`) are not ported: production measures with
`rumi-validate`'s `min_dihedral` ([#2343], superseded).

## Outputs and postconditions

`Frozen` (from `refine_frozen`):

- `refined.mesh`: a `VolumeMesh`, Tet4, each tet positively oriented (`orient3d`), region `"solid"`, passing `Check::ALL`.
  `nodes` are the input's at their indices, then each inserted interior point in insertion order. **`boundary` equals
  `received`** (the patches the driver started from, per tag; after `recover` and the restoring step of E4-08 step 1, whose
  flips, `restore_flips`, swap interior faces and, by the wall swap (`swap_diagonal`, E4-08 step 1), may change the diagonal of a
  wall quad) **and, with no Steiner point from `recover`, has per tag `recovered`'s nodes and the surface's triangles, except
  that a quad of two triangles may carry its other diagonal when the quad's two surface triangles have outward normals
  within `FEATURE_ANGLE` (0.3 rad, E4-08's own bound on the swap) of each other** (same tag, same four nodes, same outline
  edges; `recover` may represent a two-triangle patch by its other diagonal, and the wall swap changes one, doc 14,
  [#2605]; a quad bent past `FEATURE_ANGLE` on its other diagonal is refused, CR [#3324]): no node is added, moved
  or removed, and no tag changes. `refined.steiner` is empty. **With Steiner points from `recover`** (E4-07 step 6.1's, and
  E4-08 step 1's split rounds through `recover_split`, CR [#3223]), each surface triangle of a non-strict tag may instead
  be tiled by triangles of its tag whose extra vertices are those reported points on its edges, wound as it is: undoing
  each point's split, newest first (its four triangles, wound one way around it, merge pairwise into the two triangles of
  the edge it split), gives the surface's triangles up to the quad diagonals above. **A wall swap at a reported point**
  (CR [#3300], the user's "I approve rumi's two CRs", 2026-12-15, and for this sentence as revised "Yes, I accept",
  2026-12-15): E4-08 step 1's wall swap may change the diagonal of
  a quad that holds a reported point, so where a point has not the four triangles of a split (two, on a flat patch's
  chain), the quads of two triangles of one tag that have the point on a diagonal are put back on their other
  diagonal first, one at a time, each only if the two triangles it gives back have outward normals within
  `FEATURE_ANGLE` (0.3 rad, E4-08's own bound on the swap) of each other and it moves the point's count of triangles one
  step toward four (two), at most as many as the count is off; where several put-backs qualify, those taken are the
  first sequence of them, in triangle order, after which the point undoes (each order is tried, and one that cannot
  end in a split is backed out; CR [#3342], the user's "Add the sentence", 2026-12-16); the point then undoes as above, and the triangles the
  put-backs gave back, or that they merge into, must each be one of the surface's or half of a quad of two surface
  triangles within `FEATURE_ANGLE` on its other diagonal (a swap E4-08 may make).
  No node moves, and no other difference is accepted. **A flat patch is compared as a
  whole** (CR [#3223] decision 4, the user's "Amend E4-09 for flat faces (Recommended)", 2026-12-14): from round 1 of
  the split rounds a split point is an ordinary node of `recover`'s input, and E4-07 step 6.3 rebuilds a flat patch from
  its outline, so the point's star may have any number of triangles and diagonals move. On a non-strict tag, the
  volume's triangles over each flat patch of two or more triangles (E4-07 step 6.0's rule: one tag, connected through
  edges, every vertex on the seed triangle's plane by exact `orient3d`; computed by the check from the surface, not
  read from `recover`) may be any triangulation of it with reported points on its outline or inside it (decision 5,
  the user's "Allow points inside (Recommended)", 2026-12-14: on a flat face that is not axis-aligned, a round-1 split
  point is rounded off the plane, so round 2 sees the face as several patches and may split a diagonal of the original
  one): (1) their nodes are the patch's, all of them, and reported points; (2) their directed outline is the patch's,
  each edge replaced by a chain through reported points, each on it once, the other reported points not on the outline
  at all; (3) every other edge is used twice, in opposite directions; (4) every
  triangle is wound as the patch's seed by exact orientation in its plane (projected along the seed normal's largest
  axis). Together they tile the polygon of the chains once, in the patch's projection, with no tolerance. Each
  reported point lies within `PLANAR_SNAP` (1e-9 mm, `rumi-core::tolerance`) of where it belongs (CR [#3249], the
  user's "Tolerance inside #3224" and "Accept 1e-9 mm, reuse it (Recommended)", 2026-12-14): a point on a chain, of the
  closed segment of the outline edge the chain replaces, and a point the undo merges back from its four triangles, of
  the closed segment of the edge it split, each by its `f64` distance; a point inside a flat patch, of the patch's
  plane (its seed triangle's), decided by exact `orient3d` on the point moved `PLANAR_SNAP` along the seed's unit
  normal each way (a seed with no usable normal, or a NaN coordinate, is refused).
  Both differ from `recover`'s exact points only by `f64` rounding, a few ulps of the coordinates; a point farther off
  is refused (`Failed "boundary"`), so a tent or a dent is. Measured on `recover`'s own points (triplet-2816, a rotated
  box and four NIST parts) the worst was 1.6e-14 mm off its edge; the inside case was measured on the rotated box
  only, as no NIST part has a point inside a flat patch: a limit of that evidence, not of the check. A point inside a patch is that patch's alone: on no other patch's
  triangles and on no triangle the undo compares. Which patch a triangle is
  compared with is decided by its surface nodes among all the tag's patches, flat or of one triangle, and where they
  are on more than one (a crease, a corner) by the patch whose surface triangle holds one of its directed edges (the
  surface is closed and wound outward, so a directed edge is one triangle's: exact, CR [#3336], the user's "Approve as
  written", 2026-12-16), and where none does by the patch whose surface triangle's directed edge one of its edges runs
  along, from a reported point to that edge's end or from its start to the point, the point within `PLANAR_SNAP` of
  the edge (CR [#3342], the user's "Approve both", 2026-12-16: a wall swap inside a split triangle leaves a triangle with one surface node and no
  surface edge), and where none does by the patch whose triangles are nearest to its centroid in `f64` (a
  face may have two patches in one plane, CR [#3626]), which the exact tests then check, so a wrong choice is a refusal
  ([#3248]). A flat patch that holds all of a triangle's surface nodes is still not
  compared with it when the triangle has a directed edge of another patch's surface triangle, or a reported point more
  than `PLANAR_SNAP` from the patch's plane: the triangle lies beside the patch, as half of a wall swap does, and is
  compared by the undo (CR [#3626]). A point on two flat patches' chains must be on the same edge from
  both sides. A patch of one triangle (a curved face's) keeps the undo above; a point on the outline between a flat
  patch and such a triangle has two triangles on that side, which merge back into one when the patch's chain runs
  the other way between the same two nodes, points newer than it skipped. Any other extra vertex, a point with another star, or
  a winding that breaks the merge or the tiling is refused. `mesh_solids`' boundary check accepts exactly that
  difference and refuses any other (`Failed "boundary"`). A triangle on a face the overlay bonded stays strict: it must equal the overlaid surface's, and a swap there
  is refused (`Failed "boundary"`; the assembly item [#2485]), because two solids must hold the same triangles there. Before that check, a quad of two shared triangles that one solid's restoring step (E4-08 step 1) puts on its other diagonal is put on
  it in both solids' surfaces, and both are tetrahedralized again, at most `SHARED_SWAP_ROUNDS` times. The check is unchanged: a quad
  the solids still disagree on is refused. A
  Steiner point on a bonded face is refused too (`Failed "boundary"`, CR [#3223]): the other solid would not share it.
- `refined.exception`: the ascending indices of the tets the driver does not promise (the exception, below).
- Outside the exception no tet has a radius-edge ratio above `bound`. **Nothing is promised about the dihedral**, and no
  edge length is promised (rule v2); the improvement pass is what lifts the dihedral. `refine_frozen_sized` also
  promises that no tet outside the exception has an edge longer than `max_edge` (rule v3, ADR-0071); a tet on a boundary
  edge longer than that is in the exception, since the boundary is never split. A `max_edge` no edge reaches gives
  `refine_frozen`'s mesh, bit for bit. `refine_frozen_graded` promises instead that no tet outside the exception has an
  edge longer than the size field at the tet's centroid c (rule v4, ADR-0083). The field is h(c) = min(`max_edge`, min_i
  (s_i + `slope` × |c − p_i|)). Here p_i runs over the boundary nodes of the patches received, and s_i is the mean
  length of p_i's boundary edges. The centroid sums the tet's nodes in ascending id order; the edges are taken in
  ascending node order, and a node's lengths are summed in that order.
- `inserted`: the interior points added. `refused`, `coincident`: the tets (sorted vertices) still in the mesh whose
  circumcentre did not go in, and the subset whose circumcentre was within `COINCIDENT` of a node; both are in the
  exception.
- Errors: `InvalidBound` (not finite or not above 2, as `RadiusEdge`; or, for `refine_frozen_sized` and
  `refine_frozen_graded`, a `max_edge` not finite and positive; or, for `refine_frozen_graded`, a `slope` not finite and
  positive), `NodeCap` (the input over the cap, or an insertion that would pass it: the cap is a hard stop, as in
  E4-08), `NotDelaunay` (the restored mesh is not constrained Delaunay, E4-08), `InvalidSurface` (the queue ended with a
  bad interior tet left that is not in the exception: a bug, not an input property). **A refused circumcentre is never
  an error**: it joins the exception.

`Improved` (from `improve`):

- `refined.mesh`: the improved mesh, Tet4, positively oriented, passing `Check::ALL`. Its `boundary` is the input's and
  **every boundary node is at its input coordinates, bit for bit**; `steiner` is empty.
- `refined.exception` is empty: `improve` holds nothing back (CR [#2535]). The input's exception tets and nodes are not
  locked; they are improved like any other (`refine_frozen`'s exception is unchanged, and is the input here).
- The worst dihedral over every tet never decreases: an operation is applied only when the worst dihedral of the tets it
  replaces rises by more than `IMPROVE_MIN_GAIN` (an undone insertion changes nothing).
- Nodes are added (insertion), moved (smoothing) or taken out (merging), interior nodes only. The nodes kept stay in order,
  and every boundary node keeps its index; an interior node's index may change.
- `ops.capped` is true when an insertion was refused by `max_nodes`; that is not an error. Errors: `NodeCap` for an input
  already over the cap.

`Overlaid` (from `overlay`):

- `meshes[i]` is `meshes_in[i]` with each bonded face's triangles replaced (the tag stays) and the projection of part 3
  step 1 applied; `Check::SURFACE` still passes for it (checked after the projection and the overlay, else `Failed` naming
  the mesh). Every other face of every mesh is unchanged triangle for triangle (the same node ids; a projected node keeps its
  id, so a triangle of another face that uses it moves with it), and so are the edges of the bonded face's own
  boundary loops: the overlay adds nodes and edges inside a face, never on its loops, so its neighbours still conform.
- **Projection** (part 3 step 1): the only nodes whose coordinates differ from the input's are the nodes of the faces of a
  pair that was not exactly coplanar; each moves on the pair's axis only, to `c`, by at most `COINCIDENT`; its other two
  coordinates are bit for bit the input's, and no node is added, removed or renumbered by it. `meshes_in` is not mutated
  (the result is a copy). A mesh with no such pair is returned with its node coordinates bit for bit.
- For each bond `(a, b)`: the shared triangles cover the overlap of the two faces exactly once, `shared[k].1` is
  `shared[k].0` reversed with each node id mapped to the same point of mesh `b`, and no shared triangle's node is
  duplicated (one node id per point per mesh). A shared triangle is in both meshes' tag lists, with opposite winding.
- Every triangle of every overlaid face (shared or exposed) has its smallest angle at or above `OVERLAY_MIN_ANGLE`, or the caller's minimum angle where
  that is smaller. Two boundaries close together can keep a triangle from a larger angle, so between 20 degrees and that angle it is kept.
- Errors, `rumi_core::Error`:
  - `NotImplemented { what: "mesh-inhouse overlay: shared edge with different nodes" }`
    (two faces of coplanar opposite-normal planes share part of an edge, or a node of one lies on an edge of the other,
    with different node sets, step 3; the sets are compared after the projection, so nodes a few ulps apart on the pair's
    axis are the same node, and nodes apart in the plane are still different);
  - `NotImplemented { what: "mesh-inhouse overlay: crossing boundaries" }` (two boundary edges cross properly, step 3);
  - `NotImplemented { what: "mesh-inhouse overlay: a face meets more than one face" }` (a face overlaps two or more
    faces of other solids, or two faces of one other solid, counted on the stored coordinates, so a chain is this error,
    step 1; also a node that two pairs would project to different `c` on one axis);
  - `NotImplemented { what: "mesh-inhouse overlay: plane not axis-aligned" }` (a nested overlay, step 4, on a plane that is
    not axis-aligned within `COINCIDENT` (step 1); identical loops, step 4, have no such limit);
  - `Failed { what: "mesh-inhouse overlay", detail }` naming the face (`<mesh index>:<tag>`) with the triangle's smallest
    angle against `OVERLAY_MIN_ANGLE`, or the point budget run out (`OVERLAY_POINT_BUDGET`, spade's
    `refinement_complete == false`), which names `max_face_points` whether or not it was given (CR [#3541]).

## Algorithm

### 1. `refine_frozen` (rule v2), `refine_frozen_sized` (rule v3) and `refine_frozen_graded` (rule v4)

A frozen branch on the one `Driver` of E4-08's `refine` (a `frozen: bool`, folded into the shared bodies as guards, not a
copy of them, [#2330]); `refine`'s own behaviour and tests are unchanged.

1. As E4-08 step 1: validate the inputs, run the restoring step on a copy of the store (`restore`), refuse a mesh that is
   not constrained Delaunay (`NotDelaunay`), record `received`.
2. The exception nodes `exc_nodes` come from `Recovered` alone, as in E4-08 ("The input-derived exception": acute dihedral
   segments and acute vertices, with `PLANAR_SNAP` and `FEATURE_ANGLE`). A tet with a vertex in `exc_nodes` is never bad.
3. **No subsegment and no subfacet is queued, split or tested for encroachment.** Only tets are on the queue (`seg_q` and
   `facet_q` are cleared after the seed).
4. A tet is bad if it is inside the solid, not in the exception, not in `refused`, and its radius-edge ratio
   (circumradius over shortest edge) exceeds `bound`. No edge is compared with a size (rule v2). `refine_frozen_sized`
   also takes a tet with an edge longer than `max_edge` as bad (rule v3, E4-08's size rule). `refine_frozen_graded`
   instead takes a tet with an edge longer than the size field at its centroid as bad (rule v4, ADR-0083); the field is
   never above `max_edge`. Step 5 treats either alike.
5. A bad tet's circumcentre goes in by the walled insertion of E4-08 step 3 (`insert_walled`). Its three outcomes:
   `Inserted`: the node is added, the tets around it that are bad are queued, the original tet is requeued if it survived;
   `Coincident` (the point is within `COINCIDENT` of a node) or `Refused` (it lies beyond a wall or inside a subsegment's or
   subfacet's ball, or, CR [#3223], a new face of its star would not be locally Delaunay): the tet is added to `refused`
   (and, for `Coincident`, to `coincident`), **and nothing is split**. A refused tet is the exception's, by its vertices.
   **The new-face test** (CR [#3223], the user's "Add the refusal (Recommended)", 2026-12-14; the frozen driver only):
   before the cavity is retriangulated, each new face (`c` and an edge that two boundary facets of the cavity share)
   is checked: the far node of one facet must not be strictly inside the circumsphere (`insphere`) of `c`'s new tet on
   the other. Bowyer-Watson's lemma makes every new face locally Delaunay except across a reflex wedge of walls, where a
   subsegment that a vertex encroaches can leave one that is not; E4-08 step 1's split points make such wedges (a
   split point inside the diametral ball of a subsegment on the barrel of `fixtures/repro/triplet-2816`). A refused
   insertion changes nothing, so the output stays constrained Delaunay (the debug check below) and, where the test
   never refuses, is the same mesh bit for bit.
   The driver finds a queued tet, and the tets around a new node, from an index of the tets by their sorted vertices and
   the interior flags it keeps from each insertion (the cavity's tets go, the new ones come in ascending id order, a tet
   moved into a freed slot is re-indexed), not by a scan; debug builds compare both with a scan when the queue is empty
   (ADR-0071). The queue sees the same tets in the same order as with a scan.
6. The queue empties (or `max_nodes` stops it: `NodeCap`). The final check of E4-08 (`finished`) finds no bad interior tet
   outside the exception and `refused`.
7. Carve (E4-07's `carve`), set `exception` to every tet with a vertex in `exc_nodes` or whose sorted vertices are in
   `refused`, and return.

Degenerate cases: a circumcentre outside the domain or beyond a wall is `Refused`, never snapped inward; a slivery tet whose
circumsphere is undefined (`circumsphere` is `None`) is skipped as not bad. Termination: every insertion adds a node under
`max_nodes`, and a tet that fails to take its point leaves the queue for good.

### 2. `improve`

Rounds of operations on the mesh's tets, **the boundary locked and nothing else** (CR [#2535]): a boundary node is any
node of a `boundary` triangle, and it never moves; a boundary triangle is never removed. No tet is locked, and the input's
`exception` is not read. A tet with all four nodes on the boundary is not locked: a flip or an edge removal may replace it
(the measured case, [#2531]: rule B, the old lock on exception tets, alone held two solids under 15 degrees). The structure is a tet list with `alive`, a
star (the tets at each node) and a face table; a tet's quality `q` is its smallest dihedral, computed in `f64`. Orientation
decisions are `orient3d` (a new tet must be positive, exactly).

Each round, in order:

1. **Smoothing** (sweep over all interior nodes whose star has a tet with `q` below `IMPROVE_SMOOTH_BELOW`): move the
   node to the best of the 26 directions at each of `SMOOTH_STEPS` (times the shortest edge of its link) and the
   `SMOOTH_PULLS` fractions toward its link's centroid, accepting a position only if every tet of the star stays positive
   (`orient3d`), no node of the link is within `COINCIDENT` of it, and the star's worst `q` rises by more than `IMPROVE_MIN_GAIN`; repeat up to `SMOOTH_ITERATIONS`.
2. **Topology pass** over the tets with `q` below `IMPROVE_TOPO_BELOW`, worst first; each tet takes the best of its
   candidates (the largest new worst `q`) if any beats the old worst by `IMPROVE_MIN_GAIN`:
   - **Edge removal** of each of its six edges whose ring (the tets around it) is closed, has 3 to
     `IMPROVE_MAX_RING_REMOVE` tets: the ring's polygon is triangulated by dynamic programming over
     sub-polygons maximising the worst `q` of the 2 tets each triangle makes with the edge's ends (every one positive by
     `orient3d`), replacing the ring's `n` tets by `2(n - 2)`. A ring of 3 is the 3-2 flip.
   - **2-3 flip** of each of its four faces shared by exactly two tets, when the three new tets around the line of
     the two apexes are all positive.
3. **Smoothing** again.
4. **Merging** over the tets with `q` below `IMPROVE_INSERT_BELOW`, worst first, a tet that an earlier merge replaced being
   skipped. *Merging* a node `v` into a node `u` of its link takes out the tets that hold both and puts `u` for `v` in the
   other tets of `v`'s star. It is allowed only if `v` is an interior node past the last boundary node and every tet it makes
   is positive (`orient3d`); `v`'s star is then a ball that the new tets fill exactly, and its surface is unchanged. For each
   corner `v` of the tet, until one helps:
   - the merge whose new tets have the largest worst `q`, applied if that beats the worst `q` of `v`'s star by more than
     `IMPROVE_MIN_GAIN`;
   - else, for a tet with `q` below `IMPROVE_MERGE_TRY_BELOW`, a trial of the `IMPROVE_MERGE_TRIES` best merges in turn:
     merge, smooth each interior node of `v`'s link once (item 1), and keep the result if the new tets' worst `q` beats the
     worst `q` of `v`'s old star by more than `IMPROVE_MIN_GAIN` and the worst `q` over the stars of those link nodes and
     `v`'s old star has not fallen.

   A tet with `q` below `IMPROVE_MERGE_TRY_BELOW` that no corner helped, in a pass that began with fewer than
   `IMPROVE_MERGE_AROUND_MAX` such tets, then tries every node of its interior corners' stars, each with its
   `IMPROVE_MERGE_AROUND_TRIES` best merges, kept if the worst `q` over the same stars rises by more than
   `IMPROVE_MIN_GAIN`. A trial that is not kept is undone exactly: positions, tets and their ids.
5. **Insertion** over the tets with `q` below `IMPROVE_INSERT_BELOW`, worst first, while the node count is under
   `max_nodes` (else `ops.capped`, stop): for a tet, try in order the point where the plane bisecting the tet's largest
   dihedral meets the opposite edge (kept if inside `SPLIT_WINDOW`, and refused when its direction sum is under
   `BISECTOR_DIR_FLOOR` or the denominator is under `BISECTOR_DEN_FLOOR`), then the midpoints of its six edges, shortest
   `q` first. A try splits the edge (a closed ring of at most `IMPROVE_MAX_RING_SPLIT` tets, each ring tet becoming
   two), smooths the new node, and **keeps it only if the star's worst `q` rises by more than `IMPROVE_MIN_GAIN`**.
   **An undone try restores the ring's tets under their old ids** (`alive` set again, `star` and `face` re-indexed, the node
   dropped), so the pass's list of bad tets stays valid (\[#2342\]: the spike gave the ring new ids and skipped its other bad
   tets for the rest of the round).

The pass ends when:

- a round changes nothing;
- `IMPROVE_PATIENCE` rounds in a row have not raised the worst `q` over every tet by `IMPROVE_ROUND_GAIN`;
- a round has left more tets with `q` under `IMPROVE_INSERT_BELOW` than were there before it (before round 0: the refined
  mesh), while raising the worst `q` by less than `IMPROVE_STALL_GAIN` (CR [#3299], 2026-12-15); or
- `IMPROVE_MAX_ROUNDS` rounds have run.

It then compacts the live tets, drops the nodes that merging took out, keeps the others in order, and returns.

### 3. The overlay: which faces

For each pair of meshes `(i, j)`, `i < j`, and each pair of faces (`ti` of `i`, `tj` of `j`) whose bounding boxes overlap
(a comparison of stored coordinates, never an approximate test: disjoint boxes mean disjoint faces):

1. **Planar and coplanar.** Two routes, on the stored coordinates of the input meshes.
   - *Axis-aligned, within `COINCIDENT`* (CR [#2529]). A face is axis-aligned on axis `k` when the spread of its nodes'
     coordinates on `k` (largest minus smallest) is at most `COINCIDENT`. `ti` and `tj` are coplanar when both are
     axis-aligned on the same `k` and every node of both is within `COINCIDENT` of `c`, where `c` is the coordinate on `k`
     of the lowest-indexed node of `ti` (`i < j`: the lower-indexed mesh's face; node order is the mesh's own). That is one
     rule, deterministic, independent of the face order and of the order of the pairs. If the face is axis-aligned on
     more than one axis (a face inside `COINCIDENT` of a point), it is not planar, and not a face of this step. The
     bounding-box overlap test above is widened by `COINCIDENT` on each axis for this route.
   - *Exactly coplanar, any plane* (as before). A face is planar when `orient3d` is zero for every node of it against one
     non-degenerate triangle of it (the first whose `orient3d` against a fourth node is zero for all nodes); the two are
     coplanar when every node of `tj` is on the plane of `ti` by `orient3d`. Exact. Only an identical-loops pair (step 4)
     can use it off the axes; a pair of axis-aligned faces exactly coplanar is the first route's.
   - A near-coplanar pair that is not axis-aligned (a tilted plane within `COINCIDENT` but not exactly coplanar) is not a
     pair: nothing is moved, and the faces are meshed unbonded.
   **Projection.** After every pair of every mesh pair is decided (on the stored coordinates, so the order of the pairs
   changes nothing), for each axis-aligned pair every node of `ti` and of `tj` has its coordinate on `k` set to `c`. Only
   that coordinate moves, by at most `COINCIDENT` (it was within `COINCIDENT` of `c`); the node keeps its id, so the other
   faces that use it follow, and a node already at `c` is not touched. After it, steps 2 to 4 read the projected
   coordinates and every sign is an exact predicate (`orient3d`; the in-plane coordinates are the input's). The
   projected meshes must still pass `Check::SURFACE`, else `Failed` naming the mesh and the check (a node moved by
   `COINCIDENT` cannot invert a surface triangle of any size the surface mesher makes, but the check, not the argument,
   decides). A node that two pairs would project to different `c` on one axis is `NotImplemented` (a face meets more than
   one face), not resolved by an order.
2. **Opposite normals.** Take any node `x` of either mesh off the plane (exists, a solid has volume): the normals are
   opposite when `orient3d(t_i0, t_i1, t_i2, x)` and `orient3d(t_j0, t_j1, t_j2, x)` have different signs for one outward
   triangle of each (a point off the plane is on opposite sides of two coplanar, oppositely oriented triangles). A coplanar pair with the same normal is
   not a pair (the solids lie on one side of the plane: their faces overlap only if the solids interpenetrate, which the
   overlay does not detect, Out of scope).
3. **Boundary loops and crossings.** The loops of a face are its boundary edges (edges used by one triangle of the tag), as
   closed cycles of node ids. An edge of `ti` and an edge of `tj` are *the same edge* when their endpoint coordinates are
   equal as `f64` (exact equality, no tolerance). For every other pair of an edge of each, in the plane (`orient3d` against
   `x`): a proper crossing is `NotImplemented` (crossing boundaries); any other intersection that is not a shared endpoint
   (an endpoint of one on the interior of the other, or collinear overlap) is `NotImplemented` (shared edge with different
   nodes). An endpoint shared by both with different edges is fine (a corner two faces share).
4. **At most one partner.** A face that has a pair with more than one face is `NotImplemented` (a face meets more than one
   face). The count is on the stored coordinates, and a *chain* (a face within `COINCIDENT` of the planes of two others,
   which need not be within `COINCIDENT` of each other: `A`, `B`, `C` at `z = 0`, `0.8·COINCIDENT`, `1.6·COINCIDENT`, with
   `B` overlapping both) is still two partners for `B`, so `NotImplemented`, and nothing is projected: the rule never
   picks which neighbour `B` joins. A pair whose faces' interiors do not overlap (the loops disjoint and neither inside the other) is not a bond;
   overlap is decided by separating edges of triangle pairs (exact, `orient3d` against `x`).

### 4. The overlay: copy or overlay

- **Identical loops** (after the projection of step 1; every loop of `ti` is the same cycle of the same edges as a loop of `tj` and the reverse, so the two
  faces are the same region): `tj`'s triangles are replaced by `ti`'s, each reversed and with `ti`'s node ids mapped to
  `j`'s by coordinate equality (every node of the loops has its counterpart, the loop's equal node sets; interior nodes of
  `ti` get new nodes of `j`, and `tj`'s old interior nodes, now unused, are removed from `j`'s node list, the ids of the
  rest compacted). `shared` lists every triangle. No CDT, no new angle: `ti`'s triangles keep the surface mesher's quality.
- **Otherwise (nested or partly overlapping loops that do not cross; the triplet's annuli):** on a plane that is axis-aligned
  (step 1's first route; after the projection all nodes of both faces share one exact coordinate `c` on axis `k`, else
  `NotImplemented`), project to the other two
  axes in the cyclic order `(k+1, k+2)` (a positive normal along `k` is counter-clockwise) and build one spade
  `ConstrainedDelaunayTriangulation` of every loop edge of both faces (the same edge once). Then
  `refine(RefinementParameters::default().keep_constraint_edges().with_angle_limit(AngleLimit::from_rad(OVERLAY_MIN_ANGLE)) .with_max_allowed_area(OVERLAY_AREA_FACTOR · √3/4 · h²).with_max_additional_vertices(OVERLAY_POINT_BUDGET) .exclude_outer_faces(false))`:
  `keep_constraint_edges` so no loop edge is split (the faces' neighbours conform), and spade's own odd-winding exclusion is
  **not** used, because the overlap of two faces lies inside two loops and spade would read it as outside.
  **Classification is by flood fill over the CDT's faces** from the unbounded face across non-constraint edges, toggling
  face membership of `ti` when crossing an edge of a `ti` loop and of `tj` when crossing an edge of a `tj` loop (a shared
  edge toggles both): a CDT triangle is *shared* if in both, *only `ti`* or *only `tj`* if in one, and dropped if in
  neither (the gap inside both, between and outside). It is combinatorial: no float decides membership.
  The shared triangles go to both faces (the second reversed), only-`ti` triangles to `ti`'s tag, only-`tj` to `tj`'s;
  the winding is the outward winding of the face (from `x`'s side by `orient3d` against the plane). A CDT vertex becomes a
  node of every mesh that has a triangle using it; a loop vertex keeps its old id there. The new points are lifted to the
  plane at exactly `c` on axis `k`.
  A caller's minimum angle takes `OVERLAY_MIN_ANGLE`'s place in the angle limit. Every kept triangle must have its smallest angle at or above
  `OVERLAY_MIN_ANGLE`, or the caller's angle where that is smaller, else `Failed` naming the face; a
  triangle in a dropped region is not checked. The refinement runs over the dropped regions too (spade's angle limit does
  not know they are dropped), so the budget includes their points; M1's record prints used against budget.

Degenerate cases: a loop of 2 nodes or a face with no boundary edge (a closed surface) is not planar and is not a face of
this step. A pair that is nested with a loop of one face passing through a node of the other (a touch) is "different nodes"
(step 3). Two faces whose nodes were discretised from opposite ends of a shared edge, one ulp
apart **in the plane** (on an axis other than the pair's), still read as different nodes: that is `NotImplemented` and
[#2478]'s two-slab test's behaviour; the projection only equates coordinates on the pair's own axis, and a shared edge
that fails there goes to the human as a CR (a `COINCIDENT` equality of in-plane nodes is a tolerance on a topological
decision, ADR-0007, not made here).

## Conventions touched

CONVENTIONS.md: right-handed frames, outward face normals (the shared triangle is outward for `i`, so reversed for `j`),
mm and rad internally, VTK node ordering in the `mesh.vtk` the pipeline writes, mesh face tags are `rumi-brep` face tags
(a bonded face keeps its tag in both meshes; the assembly tag `brep:<k>:<i>` is M2's ADR, not this spec's). No new
convention.

## Complexity and performance budget

Measured, [#2458] (release, rumi's sized surface, boundary frozen), the design this spec ports:

| Input | Nodes (× Gmsh) | Exception | Min dihedral outside the exception | Whole mesh | Gmsh's whole-mesh min | Wall |
| -- | -- | -- | -- | -- | -- | -- |
| hex (5 mm) | 68 (0.24×) | 0 of 148 | 28.2° | 28.2° | 15.0° | 0.0 s |
| triplet barrel (1 mm) | 8962 (1.03×) | 1509 of 32710 (4.6%) | 18.6° | 17.9° | 11.1° | 84.3 s |
| triplet lens 1 (1 mm) | 2369 (1.21×) | 0 of 9281 | 25.0° | 25.0° | 13.5° | 25.1 s |
| Cooke Lens 1 (1 mm) | 1702 (1.28×) | 0 of 7010 | 25.0° | 25.0° | 12.8° | 65.3 s |

The table is the pass with the exception locked. Measured for CR [#2535], doc 14 "Does rule B or the 90 degree limit cause
the exception's low minima?" ([#2531], 2026-11-29): with the exception unlocked and the boundary locked (its V1), all seven
solids (the triplet's four, three of the Cooke export) pass 15° over the whole mesh, worst 22.7° (locked: triplet lens 2 0.8°,
Cooke Barrel 1.9°), with the boundary triangles, tags and node coordinates bit for bit unchanged, and neither rounds nor wall rose (rounds 8 to 7 on the triplet barrel, 10 to 8 on Cooke Barrel; Cooke Barrel's wall 68.3 s to 64.1 s). **Not measured:** any `h` but 1 mm, any other STEP, the debug profile, a tet with four boundary nodes whose
dihedral no flip lifts (none remained there), and the node count's change beyond the table.

The frozen driver is the walled insertion's cost (E4-08: a linear scan for the tet to take, `take_tet`'s position search,
which is why the barrel takes 84 s; since ADR-0071 the frozen driver keeps an index instead, and the sized slab of
`fixtures/heat_load`, 2917 points inserted, refines in 0.9 s where the scan took 442 s); `improve` is linear per round in the tets under `IMPROVE_TOPO_BELOW`. Budget: no new
asymptotic cost over the spike; the dev profile is opt-level 2 ([#2438]) and `rumi-validate`'s debug hook runs once per
public call. **The barrel's whole-mesh minimum is 17.9° and its exception is 4.6%, the one record near R6's 15° (with the exception unlocked, [#2531]: 22.9°);** the
overlay and triplet lenses 2 and 3 are unmeasured, M1's record ([#2481]) is their first measurement. The overlay is
`O(E_i · E_j)` per face pair for the crossing test and one CDT per bond; on the triplet's three annuli that is hundreds of
edges.

## Test plan

- Unit: `frozen.rs::hex_prism_refines_frozen` (boundary unchanged, every tet outside the exception at or below the bound);
  `frozen.rs::improve_lifts_the_hex_prism` (minimum dihedral rises, the boundary nodes bit-identical, the exception tets
  untouched, `Check::ALL`; unchanged: the hex prism's exception is empty, so the exception assertion holds vacuously), and,
  for CR [#2535], `frozen.rs::improve_ignores_the_exception` (a frozen mesh whose `exception` is set to every tet: the
  minimum dihedral over the whole mesh rises, the returned exception is empty, the boundary and its nodes are bit for bit
  the input's, `Check::ALL`); `improve.rs::tests::an_undone_split_keeps_its_ring` (a refused insertion leaves every tet id and
  `alive` as before); for CR [#3300], `rumi-mesh-inhouse`'s `a_wall_swap_at_a_reported_point_passes` and
  `a_bent_an_off_or_a_cross_tag_swap_at_a_reported_point_is_failed` (a saddle patch split at a reported point, its quad
  on the other diagonal within `FEATURE_ANGLE`; bent past it, the point off its edge, or across two tags is refused),
  `a_wall_swap_at_a_point_on_a_flat_patch_outline_passes` (two triangles on a chain),
  `a_wall_swap_that_removed_a_diagonal_through_the_point_passes_within_mesh_angle` (three triangles at the point) and
  `a_bent_wall_swap_hidden_by_another_put_back_is_failed` and
  `a_put_back_next_to_a_swapped_surface_quad_passes_only_within_mesh_angle` (a put-back's triangles are the surface's,
  or half of a quad E4-08 may swap);
  for CR [#3324], `rumi-mesh-inhouse`'s `a_quad_folded_past_mesh_angle_at_a_reported_point_is_refused` (the saddle at
  h = 3, its quad left on the other diagonal, 1.4706 rad, by two swaps at a reported point) and
  `a_two_triangle_quad_folded_past_mesh_angle_is_refused` (the same quad with no point, refused at h = 3 and passed at
  h = 0.2), `a_swapped_quad_is_within_mesh_angle_by_its_surface_triangles` and
  `a_swapped_quad_is_judged_by_its_own_pair_not_by_a_lost_neighbour` (the bound on the swapped pair alone);
  for CR [#3299], `improve.rs::tests::a_round_that_grows_the_bad_set_and_gains_under_a_degree_ends_the_pass`
  (the stall end test on hand-picked counts and angles) and `rumi-mesh-score`'s `tests/stall.rs` (nist ftc_09 under the
  committed baseline's size and budget ends `refused` or better, not `over-budget`); `interface.rs::tests::identical_faces_share_triangles` (`two_slab`: the z = 30 faces, shared triangles
  are `a`'s reversed, `Check::SURFACE`), `::nested_annuli_cover_each_face_once` (two concentric annuli: each face's area, the
  shared triangles' area and the exposed triangles' area sum as the closed-form areas, every triangle at or above
  `OVERLAY_MIN_ANGLE`), `::a_shared_edge_with_different_nodes_is_not_implemented`, `::crossing_boundaries_are_not_implemented`;
  for CR [#2529]: `::faces_within_coincident_share_triangles` (`two_slab` with one slab's z = 30 nodes moved by
  `COINCIDENT / 2`: bonded as identical loops, `Check::SURFACE`, every moved node differs from the input on z only and by
  at most `COINCIDENT`, the other coordinates bit for bit, the input meshes unchanged), `::nested_annuli_within_coincident_bond`
  (the annuli test with a z offset of `COINCIDENT / 2`, the same areas), `::c_is_the_lower_meshs_node` (swap the offset's
  sign: the projected z is mesh 0's), `::a_pair_beyond_coincident_is_not_a_bond` (offset `2 · COINCIDENT`: no bond, no
  node moved), `::a_tilted_near_coplanar_pair_is_not_a_bond`, `::a_chain_is_not_implemented` (a face within `COINCIDENT`
  of two others: the error, no node moved), and the projected neighbour face's triangles follow its moved node;
  `tolerance.rs`: each constant's unit and range.
- Property (named generators from `rumi-validate::gen`): `Check::ALL` on every `Frozen` and `Improved` mesh; boundary
  triangle sets equal before and after; every tet positively oriented by `orient3d`.
- Metamorphic: the improved mesh's worst dihedral over every tet is at least the frozen mesh's; a uniform scaling of
  the input by 2 scales the outputs' nodes by 2 (the constants are relative except `BISECTOR_DEN_FLOOR`, which is why this
  holds only for parts of mm scale: asserted on the hex prism at 5 mm and 10 mm).
- Oracle (tagged in the tests): `reference` doc 14's [#2458] table for the four solids (the pipeline test's floor is R6's
  15°, a `user` oracle on [#2471]); `closed-form` annulus areas, `fixture` `two_slab.step` and `triplet.step` (ADR-0022).
- Checkers run: `Check::ALL` on every volume mesh, `Check::SURFACE` on every overlaid surface mesh; `Check::Conformity` on the
  merged mesh (M2).
- Corpus impact: none (no corpus entry meshes in-house); [#2481]'s record adds the triplet's four solids and the Cooke's.

## Out of scope

- Splitting boundary triangles or subsegments (that is `refine`, E4-08, and `split`, E4-15 [#1878]); a size bound or a
  continuous size penalty in the pass (rule v2; the user, 2026-11-21).
- Interpenetrating solids and same-normal coplanar faces; contact other than on axis-aligned faces within `COINCIDENT` or
  exactly coplanar planar faces (a rim on a bore, tilted near-coplanar exports, crossing boundaries: `NotImplemented` or
  meshed unbonded; nothing is moved except the projection of part 3 step 1, and no in-plane coordinate ever is); bonded faces on
  a plane that is not axis-aligned, other than identical loops; a chain of faces within `COINCIDENT` (`NotImplemented`).
- Locking the exception in `improve` (removed by CR [#2535]: nothing is held back now); changing `refine_frozen`'s exception or E4-08's acute limit (a separate decision, [#2531]'s V2).
- Merging the bonded solids into one `VolumeMesh`, regions by product and assembly tags (plan [#2470], M2, [#2485] and its
  ADR).
- The probe (`fb_probe.rs`, `NODES`, `PATCH_AREAS`, the watcher): not ported ([#2343], [#2335]).
- Tet10, axisymmetric meshes, a mesh minimizer (E4-10, E4-13, E4-12).

## Open points for the approver

1. `refine_frozen` loses the spike's `max_edge` parameter (rule v2 ignores it); `improve` takes `max_nodes` (the plan's
   sketch `improve(&Refined)` had none, and the spike's insertion needs the cap).
2. Node identity across two solids' surfaces is exact `f64` equality (step 3). If two `Brep`s discretise a shared edge an ulp
   apart, [#2478]'s two-slab test is where it shows, as `NotImplemented`.
3. `BISECTOR_DEN_FLOOR` is absolute (mm²) as measured; `OVERLAY_POINT_BUDGET` is a guard, not a measurement.
4. spade's refinement also refines the dropped regions of the overlay CDT (it cannot exclude by our classification); the
   budget and the 20° floor apply to what is kept only. If this makes the budget bind on the triplet's annuli, M1's record
   shows it and the course check on M1 reads it.
5. The projection moves nodes of the input meshes by up to `COINCIDENT` (1 nm), so a bonded solid is no longer exactly the
   `Brep`'s discretisation on that face; the plan's reading is that this is below every tolerance the physics reads. A node
   that two pairs project to different `c` reuses the error text "a face meets more than one face"; a text of its own would
   be an API change, the approver's.
6. `c` comes from the lower-indexed mesh's lowest-indexed node, so the order of the solids in `meshes` decides which
   solid's face stays put to a nanometre. The alternative (the mean, the lowest coordinate) is as deterministic.

[#1878]: https://github.com/ELEOptics/rumi/issues/1878
[#2278]: https://github.com/ELEOptics/rumi/issues/2278
[#2319]: https://github.com/ELEOptics/rumi/issues/2319
[#2330]: https://github.com/ELEOptics/rumi/issues/2330
[#2335]: https://github.com/ELEOptics/rumi/issues/2335
[#2341]: https://github.com/ELEOptics/rumi/issues/2341
[#2343]: https://github.com/ELEOptics/rumi/issues/2343
[#2438]: https://github.com/ELEOptics/rumi/issues/2438
[#2458]: https://github.com/ELEOptics/rumi/issues/2458
[#2470]: https://github.com/ELEOptics/rumi/issues/2470
[#2471]: https://github.com/ELEOptics/rumi/issues/2471
[#2472]: https://github.com/ELEOptics/rumi/issues/2472
[#2475]: https://github.com/ELEOptics/rumi/issues/2475
[#2478]: https://github.com/ELEOptics/rumi/issues/2478
[#2481]: https://github.com/ELEOptics/rumi/issues/2481
[#2485]: https://github.com/ELEOptics/rumi/issues/2485
[#2494]: https://github.com/ELEOptics/rumi/issues/2494
[#2531]: https://github.com/ELEOptics/rumi/issues/2531
[#2536]: https://github.com/ELEOptics/rumi/issues/2536
[#2535]: https://github.com/ELEOptics/rumi/issues/2535
[#2527]: https://github.com/ELEOptics/rumi/issues/2527
[#2529]: https://github.com/ELEOptics/rumi/issues/2529
[#2553]: https://github.com/ELEOptics/rumi/issues/2553
[#2614]: https://github.com/ELEOptics/rumi/issues/2614
[#2615]: https://github.com/ELEOptics/rumi/issues/2615
[#2617]: https://github.com/ELEOptics/rumi/issues/2617
[#2605]: https://github.com/ELEOptics/rumi/issues/2605
[#3223]: https://github.com/ELEOptics/rumi/issues/3223
[#3248]: https://github.com/ELEOptics/rumi/issues/3248
[#3249]: https://github.com/ELEOptics/rumi/issues/3249
[#3299]: https://github.com/ELEOptics/rumi/issues/3299
[#3300]: https://github.com/ELEOptics/rumi/issues/3300
[#3324]: https://github.com/ELEOptics/rumi/issues/3324
[#3325]: https://github.com/ELEOptics/rumi/issues/3325
[#3336]: https://github.com/ELEOptics/rumi/issues/3336
[#3342]: https://github.com/ELEOptics/rumi/issues/3342
[#3363]: https://github.com/ELEOptics/rumi/pull/3363
[#3364]: https://github.com/ELEOptics/rumi/issues/3364
[#3370]: https://github.com/ELEOptics/rumi/issues/3370
[#3414]: https://github.com/ELEOptics/rumi/issues/3414
[#3417]: https://github.com/ELEOptics/rumi/issues/3417
[#3486]: https://github.com/ELEOptics/rumi/issues/3486
[#3513]: https://github.com/ELEOptics/rumi/issues/3513
[#3432]: https://github.com/ELEOptics/rumi/issues/3432
[#3508]: https://github.com/ELEOptics/rumi/issues/3508
[#3488]: https://github.com/ELEOptics/rumi/issues/3488
[#3520]: https://github.com/ELEOptics/rumi/issues/3520
[#3541]: https://github.com/ELEOptics/rumi/issues/3541
[#3626]: https://github.com/ELEOptics/rumi/issues/3626
[#3630]: https://github.com/ELEOptics/rumi/issues/3630
[#3689]: https://github.com/ELEOptics/rumi/issues/3689
[#3679]: https://github.com/ELEOptics/rumi/issues/3679
