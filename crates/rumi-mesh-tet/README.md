# rumi-mesh-tet

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

The Delaunay tetrahedralization of a finite point set, made in-house (ADR-0005). Spec E4-06; plan #1220. It also holds `recover`, the surface-conforming tetrahedralization (spec E4-07; plan #1310), `refine`, its Delaunay refinement (spec E4-08; plan #1772), and `refine_frozen` and `refine_frozen_sized` (spec E4-09; plan #2470; ADR-0071).

Status: `tetrahedralize` (E4-06): every finite set that passes the refusals below is meshed (Bowyer-Watson insertion), degenerate ones
included (cospherical, a point on a facet or edge): ties are broken by `insphere_sos`, ordered by input index.
The tets are Tet4 in one region `delaunay`; the hull is the boundary, under the tag `hull`. The `rumi-validate`
debug hook runs once per call. `TooFewPoints`, `Coincident` and `Coplanar` are returned before insertion.

## Key types

- `tetrahedralize(&[Point3]) -> Result<VolumeMesh, TetError>`: the tetrahedralization of the points as a
  `rumi_mesh::VolumeMesh`.

- `TetError`: `TooFewPoints` (under four points), `Coincident { a, b }` (input indices of two points
  within `COINCIDENT`, found by a hash grid) and `Coplanar` (every point in one plane or line), all returned
  before insertion. `NotImplemented` is no longer returned by `recover` or `tetrahedralize`. It also has
  `UnrecoverableEdge`, `UnrecoverableFacet`, `InvalidSurface` and `NoProgress { a, b, tag }` for `recover` (spec E4-07), and `NotDelaunayAfterSplits { faces, rounds }` for `recover_split` (CR #3223); `NoProgress` is a Steiner point that falls on an existing node, where the star split (below) did not help either, so the split of the missing edge `a < b` makes no progress.
  `Circling { search, steps, limit }` is a search for the tet that holds a point which took more than its limit in `SearchLimits`.

- `SearchLimits { find_steps_per_tet, place_steps_per_tet }`: the most steps of such a search, for each tet stored; both 10 by default (`DEFAULT_SEARCH_STEPS_PER_TET`). `recover_split_within` and
  `refine_restored_graded_within` take the caller's; every other function uses the default. `tests/search_limits.rs`.

- `recover(&SurfaceMesh, protected: &[&str]) -> Result<Recovered, TetError>`: the conforming mesh of one solid's
  surface, with a Steiner point on a face whose tag is in `protected` only as the last resort (ADR-0038); `Recovered { mesh, flips, steiner, patches }`, `Flip { old, new, tag }`, `Steiner { at, tag }`, `RecoveredPatch { tag, triangles }`.
  Built (plan #1310, M1, M2): first it planarizes the surface's axis-aligned flat faces (a tag whose nodes agree on
  an axis within `PLANAR_SNAP` get that coordinate's majority value, so the returned nodes may differ from the
  surface's by at most `PLANAR_SNAP`; indices kept); then it pre-flips the surface (spec E4-07 step 1, ADR-0039): an edge shared by two
  triangles of one tag named in `protected` that is reflex seen from outside becomes the quad's other diagonal, the hull's, over the same nodes, and each flip is
  reported in `flips` in order (so `mesh.boundary` is the input surface after the flips, then the Steiner splits, each patch replaced by its triangles); then the Delaunay mesh of the surface's nodes and the patches of the working surface (spec E4-07 step 6.0, ADR-0040: same-tag, edge-connected, exactly coplanar triangles; a *segment* is a patch outline or an edge between two patches). The segments are recovered by flips (a crossing tet edge, a hull edge included (its ring holds ghost tets), is removed by edge removal first, 3-2 being its ring-of-3 case, then by 4-4; a crossed facet by 2-3) and, when flips cannot, by a Steiner point on the segment at Si's split point (step 6.1), put in by a located split, or, for a segment crossed by an in-plane edge that Si's point would keep, at the crossing on that edge by its n-2n (the crossing split, CR #3185), or, where Si's points end on a node, at the crossing nearest that place by replacing the tets in the way, after starting over from before the first point (the star split, #3331), and reported in `steiner` in insertion order, on an unprotected segment first and a protected one as the last resort, with its tag. Then each patch is recovered as one facet with no point (a patch of one triangle by flips; any missing patch by the cavity of the tets it crosses, with the tets around a store diagonal inside the missing region, retetrahedralized by Delaunay, gift-wrapped or, when convex, coned, a closed half that nothing fills taking the tets around its reflex edges; the cut is the part of the patch the cavity crosses, the rest left to the store's own in-plane triangles, step 6.2, CR #3210), then the carve of the exterior; one region `solid`, the surface's nodes and face tags kept. An edge inside a patch is no segment: a patch the store covers by another triangulation of its polygon is reported by the store's triangles in `patches` and `mesh.boundary` (step 6.3); the outline, plane, tag and area are the input's. Past the cap of
  `4 * triangles` Steiner points, with a segment still missing, the result is `UnrecoverableEdge`; a patch the cavity cannot fill is `UnrecoverableFacet`. A refill can take out facets or a segment of a patch recovered before it, so the patches are checked after a pass and gone over again while fewer are broken; one no pass mends is `UnrecoverableFacet` too (spec E4-07 step 6.2 (6)).
  A patch is computed once at step 6.0 and its membership is carried across splits (plan #2746, ADR-0056): when a segment
  is split each half joins its parent's patch, and the patch's plane stays its seed triangle's three input nodes (`Patch.plane`),
  so a Steiner point rounded to `f64` and off that plane does not split the patch. In step 6.2 a patch's own vertices are on its plane
  by definition; every other side decision is still an exact predicate. A Steiner point that falls on an existing node ends in
  `NoProgress { a, b, tag }` when the star split there does not help; Cooke solid 4's cone no longer does at any of the 11 chord settings, but rotated copies of its STEP do
  (backlog #2766).

- `recover_split(&SurfaceMesh, protected, max_rounds) -> Result<Recovered, TetError>`: `recover` with spec E4-08 step 1's
  split rounds (CR #3223): while the restoring step would leave interior faces that are not locally Delaunay, each
  subsegment that pins such a face (an edge of it that the segment between its two tets' apexes does not pass strictly
  inside; with none, each encroached one at a node of such a face pair, CR #3419) is split at E4-07 step 6.1's point and the
  split surface is recovered again, at most `max_rounds` times. `recover_split_within`, which the in-house mesher calls, ends instead
  after `max_rounds` (`DEFAULT_STALLED_ROUNDS`, 12) rounds in a row that leave no fewer faces than the fewest left so far, as
  `SplitsStalled { faces, rounds, limit }` (CR #3689; the faces of NIST ctc_02 ap203 fall slowly, over up to 10 rounds). Each round's recovery carries step 6.0's patches from the round before, split as the surface was
  (ADR-0056 across rounds, #3294): recomputed, the halves of a curved face's triangle split at a rounded point fall into
  two patches, and the segments between them fan out until step 6.1 makes no progress (NIST ftc_09 ap242-e1 under A-circ). `steiner` reports every point past the input's nodes, the rounds' recovery points and split points,
  in node order. Faces still left after a round are `NotDelaunayAfterSplits { faces, rounds }`; with no round it is
  `recover`. A patch that recovery refuses (`UnrecoverableFacet`) takes a facet round first (E4-07 step 6.2 (5), CR
  #3294): its outline subsegments that a surface node strictly encroaches are split at 6.1's point and the surface is
  recovered again, at most `rumi_core::tolerance::FACET_SPLIT_ROUNDS` (8) times, not counted against `max_rounds` (NIST
  stc_08 ap242-e3's `brep:264` under #3294's direction F recovers after one). With no encroached outline subsegment, each
  triangle of the patch whose diametral sphere a node strictly encroaches is split at its circumcentre inside the patch
  (Bowyer-Watson in the plane by `orient3d` and `insphere` against an apex off it), or the outline subsegment that point
  encroaches is split instead (type-1 rule; CR #3380, the user's "Split the facet fix out": NIST ctc_03 rc's thin wall `brep:138`,
  whose opposite face's nodes lie under its triangles). The refused patch is found by the nodes of recovery's reported
  triangle that the surface has, when one patch of its tag holds them; when several do, as the two sides of one segment can, it is
  the one in the plane that the refused patch carries (three input nodes, ADR-0056). With no point to insert, or after the
  cap, the refusal stands.

- `refine(&Recovered, RadiusEdge, Option<Length>, max_nodes) -> Result<Refined, TetError>`: Shewchuk's Delaunay refinement of
  a `recover`ed solid (spec E4-08), with `DEFAULT_RADIUS_EDGE` (2.5; `RadiusEdge::new(Ratio)` is `InvalidBound` at 2 or below or not finite, where the
  termination argument fails; so is a `max_edge` that is not finite and positive). The queue is encroached subsegments, then encroached subfacets, then bad tets (a radius-edge
  ratio above the bound, or an edge over the size bound); a bad tet's circumcentre goes in through the walled insertion, and one
  that a wall refuses splits what it encroaches. The boundary is not frozen: each boundary point is reported in
  `Refined { mesh, steiner, exception }` with its tag, as `recover`'s are. `NodeCap { nodes, max_nodes }` past the cap (no partial
  mesh) and `NotDelaunay { faces }` for an input with interior faces that fail `Check::ConstrainedDelaunay` after the restoring step (spec E4-08 step 1) has flipped away what it can: 2-3 and 3-2 flips of the interior faces, and the in-plane diagonal flips of each patch (`flatten`; where `flip.rs` cannot reduce a flat wall pair's ring to four tets and two of its tets are inside the solid, the flip is made as if the store were carved, the ring's outside tets replaced by ghosts, CR #3343); `InvalidSurface` when an interior tet is still bad once the queue is empty. `exception` holds the tets with a vertex at an endpoint of a feature segment whose faces meet below spec E4-08's 90° in a convex wedge (a concave rim is not acute), at an acute vertex, or at a point that split such a segment; the queue and the final check skip them. Encroachment is decided in `f64` (the spec's recorded decision); the debug build runs the
  `rumi-validate` hook once per call. Measured 2026-11-07, plan #1772: the bar at a 10 mm size bound refines from 8 to 154 nodes (cap 360), no tet above 2.5
  (`cargo test --release -p rumi-mesh-tet --test refinement bar_refines -- --nocapture` prints the line and writes
  `target/refine/bar.vtk`).

- `refine_frozen(&Recovered, RadiusEdge, max_nodes) -> Result<Frozen, TetError>`: `refine` under rule v2 (spec E4-09; plan #2470): the boundary is frozen (no subsegment or subfacet is queued or split, so `steiner` is empty), no size bound applies, a bad tet's circumcentre goes in by the walled insertion, and a tet whose circumcentre does not go in joins the exception. `Frozen { refined, received, restore_flips, inserted, refused, coincident }`: `refined` is the result (its boundary is `received`'s), `received` the triangles per tag of the patches the driver started from (after the restoring step), `restore_flips` that step's flips, `inserted` the interior points put in, `refused` the refused tets still in the mesh (sorted vertices; each is in the exception), `coincident` those whose circumcentre was within `COINCIDENT` of a node (a subset of `refused`). `NodeCap` counts the input's nodes too; `NotDelaunay` as for `refine`; `InvalidSurface` when a tet outside the exception is still bad once the queue is empty. The frozen driver finds its tets from an index it keeps from each insertion, not by a scan (ADR-0071; debug builds compare the index and the interior flags with a scan at the end).
  Its walled insertion also refuses a point when a new face of its star would not be locally Delaunay (across a reflex
  wedge of walls, where Bowyer-Watson's lemma does not hold; CR #3223): the tet joins `refused`, the exception's, and the
  store is unchanged. `refine` does not apply this test.

- `refine_frozen_sized(&Recovered, RadiusEdge, max_edge, max_nodes) -> Result<Frozen, TetError>`: `refine_frozen` with a size bound (rule v3, ADR-0071): a tet with an edge longer than `max_edge` is bad too, and one whose circumcentre does not go in joins the exception, so a tet on a boundary edge longer than `max_edge` ends there. No tet outside the exception has an edge over `max_edge`; a `max_edge` no edge reaches gives `refine_frozen`'s mesh bit for bit; `InvalidBound` for one not finite and positive. `tests/frozen_sized.rs`.

- `refine_frozen_graded(&Recovered, RadiusEdge, max_edge, slope: Ratio, max_nodes) -> Result<Frozen, TetError>`: `refine_frozen_sized` with a size field in place of its one bound (rule v4, ADR-0083, CR #3370): a tet is bad too when its longest edge is over h(c) = min(`max_edge`, min_i (s_i + `slope` |c - p_i|)), c its centroid, p_i the boundary nodes received and s_i the mean length of p_i's boundary edges, so the interior grows from the surface's size by at most `slope` per unit of distance; one over it whose circumcentre does not go in joins the exception. No tet outside the exception has an edge over the field; `InvalidBound` for a `max_edge` or `slope` not finite and positive. The in-house mesher calls it with `GRADE_SLOPE` (0.35). `tests/frozen_graded.rs`.

- `restore_walls(&Recovered, max_nodes) -> Result<Restored, TetError>`, then `refine_restored_graded(Restored, RadiusEdge, max_edge, slope, max_nodes) -> Result<Frozen, TetError>`: `refine_frozen_graded` in two steps, bit for bit, for a caller that reads the walls (`Restored::walls` over `Restored::nodes`) before it refines: the frozen driver changes no wall after the wall swap (CR #3488). `tests/frozen_graded.rs`.

- `improve(&Refined, max_nodes) -> Result<Improved, TetError>`: the improvement pass over a frozen-boundary mesh (spec E4-09; plan #2470),
  `Improved { refined, ops }`, `Ops { smooth, flip23, removal, merged, inserted, rounds, capped }` (`removal[n - 3]` counts rings of `n`). Rounds of smoothing, edge removal
  (rings of 3 to 7, the 3-2 flip included), 2-3 flips, merging an interior node into a neighbor (`improve/merge.rs`, ADR-0095) and, last, interior insertion, each kept only if the worst dihedral of what it touches rises
  (the constants are `rumi-core::tolerance`'s `IMPROVE_*`, `SMOOTH_*`, `SPLIT_WINDOW`, `BISECTOR_*`). Only the boundary and its nodes are locked, and they are the input's bit for bit; the
  input's exception is ignored (its tets are improved like any other) and the result's is empty; `NodeCap` for an input over `max_nodes`, and an insertion refused by the cap sets `ops.capped`. An undone
  insertion or merge restores its tets under their own ids (#2342). The nodes kept stay in order, so a boundary node keeps its index and an interior one may not. The probe of the spike (`fb_probe.rs`) is not ported. Tested by
  `tests/frozen.rs::improve_lifts_the_hex_prism`, `improve_ignores_the_exception` and `improve.rs::tests::an_undone_split_keeps_its_ring`,
  `a_flat_tet_has_dihedrals_near_0_and_180` and `improve_removes_a_flat_tet`; merging by `improve/merge.rs`'s tests and `rumi-mesh-score`'s `tests/merging.rs`.
  The smooth search reads a node's star worst tet first and takes one `acos` a tet, of its smallest cosine
  (plus any within `ACOS_ORDER_SLACK` of it, CR #3421: `one_acos_gives_the_minimum_of_all_six`);
  neither changes a decision or a kept value, so the result is the full read's bit for bit
  (`improve_with_the_floor_does_what_it_does_without`, `the_in_tet_stop_is_the_minimum_above_the_floor`,
  `a_star_with_a_nan_reading_tet_decides_as_the_full_read_in_any_order`). A NaN dihedral (a face normal overflowed)
  is dropped by `f64::min` and stops no read, so a tet's quality is never NaN.

Measured line for O3 (plan #1772; MacMini2, 2026-11-18, release build; `agent_docs/knowledge/14-refinement-planar-walls-study.md`, #2219 and #2220): `refine` ends on none of the three solids under its cap.
Cooke Lens 1 (1 mm, cap 5328): `NodeCap`, 5329 nodes against 5328, 13 to 18 s (15 s in #2220's base run).
`triplet_barrel` (1 mm, cap 34688): did not end; 15940 nodes at the last record against Gmsh's 8672, stuck in `locate` at about 960 s, killed (#2219); a 900 s run in #2220 got to 13000 nodes at 787 s.
The exact hex prism (5 mm, cap 2000): `NodeCap`, 2001 nodes against 2000; the study does not record its seconds for the base run.
The kill fired for boundary-splitting refinement on rumi-mesh-surf's current surface (#2230): Gmsh stayed the mesher for these solids (ADR-0005's Verdict). `fixture_solids_refine` stays ignored for #2233.

## Throughput and the Gmsh comparison

`cargo run --release -p rumi-mesh-tet --example random_points -- <n> <seed> <out-dir>` meshes `n` uniform random
points in a 50 mm cube and prints `points <n> tets <m> seconds <s> tets/min <r>` (the seconds cover
`tetrahedralize` only). It writes `points.txt` (one `x y z` per line) and `tets.txt` (four 0-based point indices
per line) to `<out-dir>`.

The manual cross-check against Gmsh 4.15.2 (not gated), from the repo root, with the pinned venv first on `PATH`
(`tools/oracle-gmsh/README.md`): read `points.txt`, call `gmsh.algorithm.tetrahedralize(coordinates)` with the
coordinates as concatenated `x, y, z` triplets (it returns 1-based point indices), and check that Gmsh's tets,
as sorted quadruples, are a subset of rumi's. Gmsh's `tetrahedralize` leaves out tets near the hull instead of
filling the convex hull, so equal sets is the wrong check (`agent_docs/knowledge/11-quirks.md`):

```python
import sys
import gmsh
d = sys.argv[1]
pts = [float(v) for line in open(f"{d}/points.txt") for v in line.split()]
mine = {tuple(sorted(map(int, l.split()))) for l in open(f"{d}/tets.txt")}
gmsh.initialize()
tets, steiner = gmsh.algorithm.tetrahedralize(pts)
gmsh.finalize()
theirs = {tuple(sorted(i - 1 for i in tets[k:k + 4])) for k in range(0, len(tets), 4)}
print(theirs <= mine, len(mine), len(theirs), len(steiner))
```

Save it as `compare.py` and run `python3 -I compare.py <out-dir>`. `theirs <= mine` and no Steiner points is agreement; the counts differ.

Measured line: 5.4e7 tets/min on 10^5 uniform random points, random insertion order, no spatial sort (release, MacMini2, 2026-10-29, plan #1220).
Gmsh comparison result (2026-10-29, plan #1220): Gmsh's set is a subset of rumi's, no Steiner points; 1048 of 1131 tets at 200 points, 65357 of 66410 at 10^4.

## Test

`cargo test -p rumi-mesh-tet`.
