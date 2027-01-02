# E4-08 ([#1779]): Delaunay refinement with boundary splits

- Status: approved 2026-11-06 (the user's `cap2x` on [#1801], the escalation of [#1779], ADR-0012; plan [#1772], row AB). The user's `split` on [#1774] is the
  scope: the boundary is not frozen.
- Amended: plan [#2351] (CR [#2455]): an acute dihedral segment is also convex; the user accepts it on [#2455], 2026-11-25
- Amended 2026-12-14: step 3 names the frozen driver's new-face refusal (E4-09, CR [#3223], the user's "Add the
  refusal (Recommended)")
- Amended 2026-12-14: step 1 gains the split rounds before its refusal, `recover_split` and
  `TetError::NotDelaunayAfterSplits` (CR [#3223], decided by the user, "(A') split and recover (Recommended)")
- Amended 2026-12-17: step 1's carved wall flip and step 0's note on it, by CR [#3343] (the user's "Approve",
  2026-12-17, relayed by the director)
- Amended 2026-12-18: step 1's split rounds carry step 6.0's patches from round to round (CR [#3294], the user's
  "Approve both", 2026-12-18, relayed by the director)
- Amended 2026-12-18: step 1's `recover_split` also runs E4-07 step 6.2 (5)'s facet rounds (CR [#3294], the user's
  "Approve, cap 8", 2026-12-18, relayed by the director)
- Amended 2026-12-23: a split round of step 1 splits the subsegments that pin a remaining face, and the encroached ones only
  when none does (CR [#3419], decided by the director under the user's delegation of 2026-12-23; ADR-0091)
- Amended: CR [#3689] (the user approved the sentences on 2027-01-01): in the in-house mesher, step 1's split rounds end after a number of them in a row that do not help,
  which the caller can set
- Source: Shewchuk, "Tetrahedral Mesh Generation by Delaunay Refinement", Proc. 14th Annual Symposium on Computational
  Geometry (1998): the encroachment rules, the subsegment midpoint and concentric shells, the subfacet split, the
  radius-edge bound above 2 and its termination argument; Cheng, Dey, Shewchuk, *Delaunay Mesh Generation* (2012), ch. 8,
  the same algorithm and its proofs; ch. 4, the Delaunay lemma, and ch. 5, the flips, as in E4-06 and E4-07. Papers and
  textbooks only (`07-references.md`); no TetGen (AGPL), Gmsh, CGAL or Netgen source is read (ADR-0002, ADR-0013,
  ADR-0016). Section numbers are filled in `07-references.md` by the item that reads the papers; this spec cites steps.
- Crate: `rumi-mesh-tet`; public entry points (ADR-0009, no bare `f64`):
  - `refine(recovered: &Recovered, bound: RadiusEdge, max_edge: Option<Length>, max_nodes: usize) -> Result<Refined, TetError>`
  - `RadiusEdge` (a newtype over `rumi_core::Ratio`): `RadiusEdge::new(Ratio) -> Result<RadiusEdge, TetError>`, which
    refuses a value that is not finite or not above 2 (`TetError::InvalidBound`); `DEFAULT_RADIUS_EDGE`
  - `Refined { mesh: VolumeMesh, steiner: Vec<Steiner>, exception: Vec<usize> }`; `Steiner` is E4-07's
    (`Steiner { at: Point3, tag: String }`)
  - `TetError` (`#[non_exhaustive]`) gains `InvalidBound { detail: String }`, `NodeCap { nodes: usize, max_nodes: usize }`
    and `NotDelaunay { faces: usize }`
  - `recover_split(surface: &SurfaceMesh, protected: &[&str], max_rounds: usize) -> Result<Recovered, TetError>` (step 1's
    split rounds, CR [#3223]); `TetError` gains `NotDelaunayAfterSplits { faces: usize, rounds: usize }`; the cap is
    `rumi_core::tolerance::RESTORE_SPLIT_ROUNDS` (6, count)
  - `recover_split_within(surface: &SurfaceMesh, protected: &[&str], max_rounds: u32, limits: SearchLimits) -> Result<Recovered,
    TetError>` (the frozen mesher's, CR [#3689]): `max_rounds` counts only rounds in a row without gain (step 1);
    `DEFAULT_STALLED_ROUNDS` (12, count); `TetError` gains `SplitsStalled { faces: usize, rounds: usize, limit: u32 }`
  - Predicates used, from `rumi-predicates`: `orient3d`, `insphere_sos` (E4-06), `insphere`. No new predicate.
  - `rumi-validate` gains `Check::ConstrainedDelaunay` and `constrained_delaunay(&VolumeMesh) -> Report` (E4-02, item
    [#1781]), beside `Check::ALL`, not in it (ADR-0021).

## Purpose

Turn `recover`'s conforming mesh of one solid (E4-07) into a mesh whose tets have a radius-edge ratio at most the
bound, by Delaunay refinement: Shewchuk's algorithm on the piecewise linear complex `recover` produced. The boundary is
not frozen: an encroached subsegment or subfacet is split, so a boundary triangle above the bound is split rather than
excepted, and each new boundary node is reported with its tag, as `recover`'s Steiner points are (ADR-0038 amendment of
2026-11-06). It does no sliver removal and no dihedral control (E4-09 and the rest of "Volume mesher"; 3D Delaunay
bounds the radius-edge ratio, never the dihedral, `04-meshing.md`).

## Inputs and preconditions

- `recovered`: the output of `recover` (E4-07) for one solid: `mesh` (Tet4, region `"solid"`, passes `Check::ALL`),
  `patches` (the facets, ADR-0040) and the crate-private store `recover` keeps (item [#1782]): its pre-carve
  `Triangulation` (the ghost shell and the exterior tets intact, Shewchuk's setting) and its working-surface triangles.
  `Recovered`'s public fields are unchanged.
- `bound`: the radius-edge bound, above 2 (below). `DEFAULT_RADIUS_EDGE` is 2.5 (strictly above 2 with a margin for the
  `f64` circumcentre; the nearer 2, the more points: the proof's chain constant is `bound / 2`, below). A caller may
  pass any value above 2.
- `max_edge`: when `Some(l)`, a tet with an edge longer than `l` is bad too (step 3). `None`: no size bound. `l` must be
  finite and positive (`InvalidBound`). No default (ADR-0009).
- `max_nodes`: the cap on the result's node count, input nodes included. No default. An input already over the cap is
  `NodeCap` at once. Plan [#1772]'s tests pass the larger of 4 x Gmsh's count on the solid alone and 2 x the input's
  node count (the user's `cap2x` on [#1801]; Facts).
- Tolerance: `COINCIDENT` (a refinement point within it of a node is a refusal of that point, step 3), `PLANAR_SNAP` and
  `FEATURE_ANGLE` for the exception (below), all of `rumi-core::tolerance`. **No new constant** (plan [#1772] Non-goals).
  Every other decision is a predicate sign or the encroachment test of "The `f64` decision".

## Outputs and postconditions

`Refined`:

- `mesh`: a `VolumeMesh`, Tet4, each tet positively oriented, region `"solid"`.
  - `nodes`: the input's nodes at their indices, then every inserted point (interior and boundary) in insertion order.
  - `boundary`: the facets of the tets that face outside, each under the tag of the input facet it refines. It
    **refines** the input's: per tag the area equals the input's (to rounding); every boundary node is an input node or a
    point of `steiner`; each point of `steiner` is a node of a boundary triangle of its tag and lies on an input
    triangle of that tag (within `COINCIDENT`, no projection onto the B-rep: ADR-0038, Non-goals of the plan).
  - It passes `Check::ALL` and `Check::ConstrainedDelaunay` (every face shared by two tets that is not a boundary
    face is locally Delaunay).
  - No tet has a radius-edge ratio above `bound` outside `exception`; with `max_edge = Some(l)` no edge is longer than
    `l` outside `exception`.
- `steiner`: every inserted point that lies on the boundary, in insertion order, with its tag (the Steiner tag rule).
  Interior points are not reported.
- `exception`: the indices of the tets of `mesh` that the input-derived exception covers, ascending (below).

Errors: `InvalidBound` (a bound at most 2 or not finite, a non-positive or non-finite `l`); `NodeCap`: the next point
would exceed `max_nodes` (no partial mesh is returned); `NotDelaunay { faces }`: the input still has `faces` interior
faces that fail the constrained Delaunay check after the restoring step (below), so a mesh from a non-Delaunay cavity is
never returned; `InvalidSurface` when an interior tet is still bad once the queue is empty.
Debug builds run the `rumi-validate` hook once per call (as `tetrahedralize`
does).

## Algorithm

0. **The store.** `refine` works on the closed triangulation `recover` kept (ghost tets over the hull and the exterior
   tets), so `locate`, `insphere_sos` and the flips of `flip.rs` apply unchanged; it carves the exterior tets at the
   end. A carved wall flip (step 1) removes some exterior tets early and closes the hole they leave with ghost tets, so
   the store's hull is then not convex there.
   The **walls** are the facets of the input: the triangles of `patches` (subfacets) whose edges include the
   **subsegments** (the edges of a patch outline: an edge used by exactly one triangle of its patch). A wall is never
   flipped and never crossed by a flood or a walk.

1. **The restoring step** (item [#1787]). `recover` is conforming, not constrained Delaunay: on the baseline four Cooke
   solids have 1 to 9 interior faces that fail `insphere` (Facts). Before any insertion, every interior face (not a
   wall) shared by two tets that is not locally Delaunay is flipped (2-3 on a convex pair, 3-2 on a degree-3 edge,
   E4-07 ch. 5), repeatedly, under a cap of `8 * tets + 32` flips in all (E4-07's step 4 constants). Before them, and
   after each boundary split (on the ring of the new node), an **in-plane wall-flip step** keeps each patch constrained
   Delaunay in its plane (CR [#1964] defect 3, [#1968]): a wall triangle with another in-patch node strictly inside its
   circumdisc has its in-patch diagonal flipped, decided by `insphere` with an off-plane apex, the store kept valid by
   `flip.rs`; never across a subsegment, never changing a patch's outline, plane or tag. Where `flip.rs` cannot make that
   flip (the tets around the diagonal cannot be reduced to four), and exactly two of those tets are inside the solid, the
   diagonal is flipped as if the store were carved ([#3343]): the two inside tets become the two on the new walls, the
   tets around the diagonal outside the solid are removed, and the hole they leave is closed by a ghost tet on each new
   wall and on each outer face of the removed tets. A sliver wall's circumcentre then
   no longer lands next to a subsegment. After a split, `split_at` starts `place` from a tet found by scan that holds the
   point (no `orient3d` Negative), so `locate` cannot cycle on a valid store that is not Delaunay (CR [#2030]). A face that
   remains is counted: `NotDelaunay { faces }`. **Split rounds** (CR [#3223]): a face that remains is pinned by walls (all five
   nodes of its pair on the recovered surface, its flip would remove a subfacet or a subsegment), and a subsegment at one
   of those nodes is encroached. `recover_split`, which the frozen mesher calls in place of `recover` as
   `recover_split_within`, runs this step on a copy after each recovery; while faces remain it splits the
   subsegments that pin one: each edge of a remaining face that the segment between the apexes of its two tets does not pass
   strictly inside, by exact `orient3d`. With none at any remaining face, it splits every subsegment at a node of a remaining
   face pair that a vertex of the tets around either end strictly encroaches (inside its diametral ball, decided as "The
   `f64` decision"). Each is split at E4-07 step 6.1's point by the type-0 rule, and the recovered surface with those splits
   is recovered again (CR [#3419]). Each round recovers with the patches of the round before it (E4-07 step
   6.0, ADR-0056): the two halves of a split triangle stay in that triangle's patch, and the patches are not computed
   again from the split surface, whose rounded split points may leave the halves off each other's plane (CR [#3294]).
   `recover_split` also runs E4-07 step 6.2 (5)'s facet rounds: a patch recovery refuses (`UnrecoverableFacet`) has
   its encroached outline subsegments split and the surface recovered again, at most `FACET_SPLIT_ROUNDS` times, not
   counted against `max_rounds` (CR [#3294]).
   The points are boundary points that recovery places and reports in
   `steiner` (E4-07), so the frozen contract (E4-09: refinement splits no subsegment or subfacet) holds. After
   `max_rounds` rounds, or when no subsegment at the remaining faces can be split, faces still left are
   `NotDelaunayAfterSplits { faces, rounds }` ("N interior faces are not locally Delaunay after R subsegment-split
   rounds"); with no round made, `refine`'s own `NotDelaunay { faces }` stands. `recover_split_within` has no limit on all
   rounds. It ends after `max_rounds` rounds in a row that leave no fewer faces than the fewest left so far, as
   `SplitsStalled { faces, rounds, limit }` (CR [#3689]). It ends always, because the number of faces is whole and has to fall
   at least once in every `max_rounds` rounds. Measured (CR [#3419]): nist ftc_08
   ap242-e2 leaves 11 faces, and none after one round of 11 splits; ftc_08 rc 8, then 2, then none (6 and 1 splits); stc_08
   ap242-e3 14, 2, 1, 1, then none (13, 2, 1 and 1 splits); stc_10 ap242-e2 1, then none (1 split);
   `fixtures/repro/triplet-2816` 4, then 1, then none (1 split each). A flip never changes a patch's outline, plane or tag, except that two
   single-triangle patches of one tag on a near-planar quad may swap their diagonal. The exceptions are 3-2 flips on an
   edge of degree 3 whose ring is two interior tets and one exterior tet, the two ring faces on the exterior tet being the
   two wall triangles of a quad (CR [#1943], CR [#1950]):

   - both triangles are in one patch: the flip puts the quad's other diagonal in that patch (a diagonal flip in the patch's
     plane, which is exact: a patch is exactly coplanar);
   - they are in two single-triangle patches of one tag and the angle between their outward normals is at most
     `FEATURE_ANGLE` (0.3 rad): the two patches become the two single-triangle patches of the other diagonal, with the tag and
     the outward winding kept, in `patches` and in the store's wall triangles. `FEATURE_ANGLE` because it is, by default, the surface
     mesher's own bound on the angle between neighbouring triangles of one smooth face, so the swap moves the surface by no
     more than a sag the mesh already admits (ADR-0039's pre-flip does the same); `PLANAR_SNAP` (1e-9 mm) is a distance
     for float noise and refuses every quad of a curved face, whose triangles are in separate patches because they are not
     coplanar. The new walls must keep the quad's remaining vertex on their inner side. A quad so swapped may be swapped back, but neither of
     its walls is swapped with a third triangle (CR [#3531], for [#3522]), so the walls stay the surface's but for whole quads on their other diagonal, each within that angle, which is
     what E4-09's check accepts. The swap count is not reported: it
     is one of the flips (the cap above counts it) and `Refined` has no field for it.

2. **The queue and its order** (Shewchuk 1998; the order is the termination argument's, so it is part of the spec):

   1. encroached subsegments,
   2. encroached subfacets (only when no subsegment is encroached),
   3. bad tets (only when neither is encroached).
      The queue starts with every subsegment and subfacet that a vertex of an adjacent tet encroaches, then every tet that
      is bad. An item is dropped from the queue when it no longer exists or is no longer encroached or bad when it is taken.
      *Encroached*: a vertex other than its own lies strictly inside the subsegment's diametral ball or the subfacet's
      equatorial ball (the smallest ball with its circumcircle on its boundary). *Bad*: a radius-edge ratio (circumradius
      over the shortest edge) above `bound`, or, with `max_edge`, an edge longer than `l`; a tet in the exception is never
      bad.

3. **A bad tet** has its circumcentre `c` computed in `f64` (its circumradius is the size of the new point's
   insertion radius). The walled insertion (item [#1783]) walks from the tet toward `c`:

   - it stops at the first wall on the way: `c` is outside the domain or beyond that wall, and **the rejected circumcentre
     splits what it encroaches** (the wall it hit, if it is a subfacet; the subsegments of that subfacet's outline `c`
     encroaches, if any, first);
   - else `c` is in a tet of the domain; if `c` is strictly inside the ball of any subsegment or subfacet of the cavity's
     walls, it is rejected and splits those (subsegments first, then subfacets);
   - else it is inserted: the cavity floods from the tet containing `c` by `insphere_sos`, not crossing a wall; each
     cavity facet is checked visible from `c` by `orient3d` (a facet `c` does not see strictly means `c` lies on or past
     a wall: the point is rejected as above); the cavity is retriangulated as a star of `c`.
     (A point on a wall, step 4 or 5, is on the wall facets it splits by construction, to `f64` rounding; every other
     star facet is `orient3d`-tested, and a wall it is not strictly beyond diverts the split to that wall, ADR-0044.)
     A point within `COINCIDENT` of an existing node is refused, and the tet is dropped from the queue (never a
     duplicate node). A point that would exceed `max_nodes` is `NodeCap`.
     The frozen driver (E4-09) also refuses a point a new face of whose star would not be locally Delaunay (E4-09 part 1
     step 5, CR [#3223]); this driver does not, since it splits the encroached subsegment that makes such a face.

4. **A subsegment split** (Shewchuk 1998; CDS ch. 8) puts the new point `m` on the subsegment `[a, b]`, by the point's
   own insertion, not by flooding through the ball:

   - **midpoint** when neither end is an *acute vertex* (below) or both are;
   - **concentric shell** when exactly one end `v` is: `m` is at distance `2^k * u(v)` from `v` along the subsegment,
     with `u(v)` the length of the shortest input subsegment at `v` (the same `u` for every subsegment at `v`, so the
     shells are concentric) and the integer `k` that makes `2^k * u(v)` nearest `|ab| / 2` in ratio (so the distance is
     within a factor `sqrt(2)` of half, hence inside the subsegment).
     The point lies on the subsegment to `f64` rounding (as `recover`'s Steiner points do) and is a node of both
     subsegments and of every patch incident to the subsegment. Every subfacet incident to the subsegment is split in two
     by it, the new point being on their common edge.
   - **The facet-to-subsegment ratio** (Shewchuk 1998, the rule his termination proof uses; `FACET_SEGMENT_RATIO`,
     1/sqrt(2)): when a subfacet's split is refused because its circumcentre encroaches a subsegment `s`, and the
     circumcentre is within the ratio times the subfacet's circumradius of `s`, `s` is not split for that subfacet.
     The subfacet takes its fallback (step 5's longest-edge split) or stays unsplit. Without it a facet circumcentre
     a hair from an edge splits that edge again and again ([#2072]: 224 of 251 splits on one prism edge, within 1e-4 mm
     of it). The decision is in `f64`, like the other encroachment decisions; no new predicate.

5. **A subfacet split** puts the point at the circumcentre `c` of the subfacet in its plane (computed in `f64`). It is
   on the wall by construction, not by a predicate's answer: the cavity starts with both tets across the subfacet
   (ghosts included), and the insertion floods both sides of that one wall (the other walls stay walls). "By
   construction" holds only for the wall facets the point is on (the open walls); every other facet that bounds the
   cavity, a seed tet's too, is `orient3d`-tested, and a wall the point is not strictly beyond (on or past it) refuses
   the split, which is diverted to that wall (ADR-0044), so no flat or inverted tet is built. The wall
   surface must stay a surface: the fan of the new faces around the point must hold each edge from the point in
   exactly two faces, and no face of it may hold both ends of an edge that two open walls share; a point whose fan
   does not is refused as blocked (nothing changes), as is one whose open walls are not star-shaped from it.

   - A subfacet that is **right at a corner** by the exception's own angle test (`|dot(u, w)| <= PLANAR_SNAP * max(|u|, |w|)` for the two edges at that corner) has its circumcentre on its hypotenuse, which `f64` rounding
     puts on neither side of the plane or the edge. It is split at the hypotenuse's midpoint as an **edge split**: both
     subfacets on that edge are split in two, both walls are opened by construction, and the cavity is seeded with
     every tet around the edge, as step 4 does for a subsegment. When the hypotenuse is itself a subsegment, the
     circumcentre is its midpoint and the subsegment is split (step 4).
   - If `c` is outside the subfacet's patch, or strictly inside the diametral ball of a subsegment, the subfacet is not
     split: the subsegments that `c` encroaches are split instead (step 4), and the subfacet goes back on the queue.
     For `c` outside the patch, the first outline subsegment crossed on the way from the subfacet's centroid toward `c`
     decides: when the ray leaves the patch exactly at a node of the outline (within `COINCIDENT` of it), no subsegment
     is crossed, nothing is split and the subfacet is dropped (halving a subsegment that ends at the node never moves
     the crossing); when that subsegment is an edge of the subfacet it is split (step 4); when it is not (a sliver
     whose circumcentre is far outside its patch), the subfacet's **longest edge** is split instead, as an edge split
     (a subsegment as step 4 says), so every split changes the subfacet.
   - The ratio of step 4 applies to every subsegment split made for a subfacet here: the encroached subsegments of a
     refused circumcentre, of a blocked split, and of the longest-edge split of a sliver.
   - A split that is blocked by walls (the point is on or past them, or the fan is refused as above) splits the walls it
     encroaches, never the others: a wall in the blocked set that no vertex encroaches is left alone.

   The patch keeps the tag; its triangles become the faces of the flooded cavity on that wall. In-plane Delaunayhood of
   a patch is not required for validity (the flood makes it the in-plane Delaunay triangulation when nothing encroaches
   a subfacet); where a flip would restore it, the decision is `insphere` with a tet apex off the plane, never a new
   `incircle` (a sphere through a plane's circumcircle meets the plane in it).

6. **Termination.** With `bound > 2` and a complex with no input angle below 90° (a dihedral between two facets, an angle
   between two segments), Shewchuk 1998 and CDS ch. 8 prove that the algorithm halts: each inserted point `p` has an
   *insertion radius* `r(p)` (the distance to the nearest earlier vertex when it was inserted), and the chain from a bad
   tet to a rejected circumcentre to a subfacet to a subsegment loses a factor at most `1 / sqrt(2)` per step after the
   tet's gain of `bound`, so `r(p)` is at least `bound / 2` times its parent's: a constant above 1, which is why the
   bound must be above 2. A point's insertion radius is bounded below by the local feature size, and a packing argument
   bounds the points. Where the input has an acute angle the proof does not cover the tets near it: those are the
   exception (below), and the node cap (`max_nodes`, `NodeCap`) is what guarantees `refine` halts in every case,
   including a `f64` ping-pong at a ball's surface. With `max_edge = Some(l)` a size-bad tet has circumradius at least
   `l / 2`, so its point has insertion radius at least `l / 2`, and the same argument holds.

7. **The carve.** At the end the exterior tets and the ghost tets are removed (as `recover` does), the mesh is built from
   the interior tets and the facets that face outside, each under the tag of its patch.

### The `f64` decision

ADR-0007 reads "All kernel and mesher decisions call these [the exact predicates]". Encroachment, the one decision this
spec makes outside them, is computed in `f64`: the test is "inside the diametral ball of a subsegment" or "the
equatorial ball of a subfacet", whose centres and radii are constructed (a midpoint, a circumcentre), so no
`insphere` on input points decides it exactly. It only chooses which point goes in: `segment.rs::split_point` (E4-07, W,
reviewed) does the same for its diametric-ball test. A misjudged encroachment (a point at a ball's surface) costs one
needless or one missed split, never validity: the flood decides by `insphere_sos`, each cavity facet is checked by
`orient3d`, and the node cap bounds any ping-pong. The user's approval of this spec on [#1779] records the decision.

### The Steiner tag rule

A point on a subfacet is reported under that subfacet's patch tag. A point on a subsegment is reported **once**, under
the lexicographically smallest (byte order) tag among the patches incident to the subsegment; it is a node of the
boundary triangles of every incident patch, so a check that accepts any tag of a triangle it is a node of accepts it.
No `protected` list reaches `refine`: every tag is split under the same rule.

### The input-derived exception

Shewchuk's proof needs no input angle below 90°. The exception is the part of the mesh the proof does not cover, computed
**from `Recovered` alone** (never from `refine`'s own output), with `PLANAR_SNAP` for the angle test and `FEATURE_ANGLE` for
smoothness:

- A **feature segment** is a segment (outline edge of a patch) whose two boundary triangles have different tags or whose
  outward normals differ by more than `FEATURE_ANGLE` (the surface mesher's normal-angle bound by default, so a turn below it is a
  smooth face; with a caller's surface angle above it, two triangles of one smooth face can differ by more, and their edge then counts as a feature). A segment inside a smooth curved face is not a feature: every one-triangle patch of such a face is a
  patch of its own, and counting its edges makes the whole mesh the exception (Facts).
- Two vectors `u`, `w` form an angle **below 90°** when `dot(u, w) > PLANAR_SNAP * max(|u|, |w|)` (the projection of the
  shorter on the longer lies farther than `PLANAR_SNAP` past the right angle; a right angle that `f64` writes as
  `1e-17` is not acute).
- An **acute dihedral segment** is a feature segment whose two faces meet inside the solid below 90°: the vectors
  perpendicular to the segment in each face, pointing into the face, form an angle below 90°, and the wedge is convex:
  the vector into one face points out of the other face's outward side (`dot(w, n_u) < -PLANAR_SNAP * |w|`, `n_u` the
  unit outward normal of `u`'s face). A concave rim, 270° inside the solid, has in-face vectors at 90° whose sag tilt
  can read below 90°, and is not acute (CR [#2455], from plan [#2351]'s [#2445]: 24 such edges on barrel's sized surface
  flagged 719 tets).
- An **acute vertex** is a node where two feature segments meet below 90° (the same test on their vectors out of the
  node). Concentric shells (step 4) are about these.
- The exception is every tet of the final mesh with a vertex at an endpoint of an acute dihedral segment or at an acute
  vertex, or at a point that split a subsegment of an acute dihedral segment (a split of a subsegment keeps the acute
  segment's ancestry). The queue skips these tets (step 2); encroached subsegments and subfacets are still split. It is
  returned in `Refined.exception`.

On the bar and the triplet the exception is empty (Facts); the plan's kill criterion is the user's to apply to the
numbers below (an exception above 5% of a solid's tets).

## Conventions touched

`CONVENTIONS.md`: positively oriented tets (`orient3d > 0`), outward face normals, mm, VTK node order (Tet4). Tags are
`rumi-brep` face tags, never renumbered; the Steiner points' tags are those of the facets they split. Optical axis and
frames: not touched.

## Complexity and performance budget

Bowyer-Watson insertion by `locate` and a flooded cavity is expected `O(1)` per point for graded meshes; each point
triggers `O(1)` encroachment tests on the walls of its cavity; the queue is a priority list by the order of step 2.

Budget (the gate; `scripts/check.sh` runs debug builds with `rumi-mesh-tet` at `opt-level` 0). Measured release baseline
of `recover` per solid (Facts): bar 0.0 s, triplet barrel 0.9 to 1.3 s, lens1 17 to 28 s, lens2 4 to 7 s, lens3 12 to 18 s,
Cooke 0.2 to 6.3 s (sum about 40 to 56 s, MacMini2, varying with load). `refine` on a solid takes at most twice that
solid's `recover` time in the same profile (the Cooke Barrel and the lenses are where it is tested); the `refinement`
test binary recovers each solid once and refines it once, and stays within 5 minutes in the debug profile on MacMini2. A
solid over its budget is a CR on the O3 shape (a bare `#[ignore]` is not allowed, ADR-0011), not a silent skip. The
restoring step is capped by its flip count (step 1) and the run by `max_nodes`.

## Test plan

- Unit: a regular tet needs no point; V's bipyramid pair in a box returns `NotDelaunay` before the restoring step and
  becomes the triple and refines after it; one of the bar's 10 x 100 mm triangles split at its circumcentre gives
  triangles of its tag whose areas sum to it; a subsegment split is a node of both patches; a shell split near a 45°
  vertex lands at a power-of-two distance; the exception is empty on the bar, and on a wedge of two facets at 60° it
  holds the tets on their shared edge.
- Split rounds (CR [#3223], `tests/split_rounds.rs`): triplet-2816 leaves no face after `recover_split` with 3 points
  reported in node order, each on a boundary triangle of its tag; with no round it is `recover`, bit for bit; a cap of
  one round refuses it with 1 face after 1 round; nist ftc_08 ap242-e2 (by hand, release) leaves no face with 3 points (round 0's recovery point and 2 splits).
- Carried patches (CR [#3294]): `split.rs`'s unit test splits one edge of a tetrahedron, and each half stays in its
  parent's patch; `tests/carried_rounds.rs` recovers nist ftc_09 ap242-e1's surface at 16.9 mm
  (`fixtures/repro/ftc09-e1-acirc-16.9.txt`) through its split rounds, refused `NoProgress` when the patches were
  recomputed each round.
- Property (`rumi-validate`): `Check::ALL` and `Check::ConstrainedDelaunay` on every result.
- Metamorphic: none.
- Oracle: `property` Cheng, Dey and Shewchuk 2012 ch. 8; `fixture` Gmsh 4.15.2 node counts (Facts), the cap only.
- Checkers run: `Check::ALL` and `Check::ConstrainedDelaunay`.
- Corpus impact: none. O2 `bar_refines` (M1) and O3 `fixture_solids_refine` (M2) of plan [#1772].

## Facts

2026-11-06, MacMini2, head cce8835, `rumi-mesh-tet` release build, Gmsh 4.15.2. Scratch tests only; nothing below is
committed.

### The exception's share per solid

A scratch test `crates/rumi-mesh-tet/tests/scratch_exc.rs` (deleted after the run) read each fixture through
`tests/surface/mod.rs`'s `read` (`Params::default()`; every `opt:` tag renamed and protected, as plan [#1310]'s O3),
ran `recover` and applied this spec's rule to `Recovered` (patches, boundary, nodes). Command:

```
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
cargo test --release -p rumi-mesh-tet --test scratch_exc -- --nocapture
```

Measured on `recover`'s output, before any refinement:

| Solid | Tets | Feature segments (of all outline edges) | Acute dihedral segments (min dihedral) | Acute vertices | Exception tets (share) |
| -- | -- | -- | -- | -- | -- |
| bar | 6 | 12 (12) | 0 (90.0°) | 0 | 0 (0.0%) |
| triplet barrel | 4260 | 1504 (2256) | 0 (90.0°) | 0 | 0 (0.0%) |
| triplet lens1 | 13546 | 384 (12333) | 0 (90.0°) | 0 | 0 (0.0%) |
| triplet lens2 | 6809 | 192 (6219) | 0 (90.0°) | 0 | 0 (0.0%) |
| triplet lens3 | 10781 | 344 (9811) | 0 (90.0°) | 0 | 0 (0.0%) |
| Cooke Lens 1 | 1939 | 256 (2379) | 0 (90.8°) | 0 | 0 (0.0%) |
| Cooke Lens 3 | 1577 | 130 (1740) | 0 (94.4°) | 0 | 0 (0.0%) |
| Cooke Image Plane | 378 | 256 (384) | 0 (90.0°) | 0 | 0 (0.0%) |
| Cooke Lens 2 | 995 | 128 (1110) | 128 (75.7°) | 0 | 330 (33.2%) |
| Cooke Barrel | 7144 | 1155 (4555) | 64 (52.2°) | 1 | 360 (5.0%) |

The Barrel's 360 is 348 tets at the 65 nodes of its acute dihedral segments and 12 more at its one acute vertex. These are
the tets of `recover`'s mesh; refinement adds points on the same segments (the ancestry rule), so the share at the end is
re-measured by O3, which prints it. The table and this count are under the rule before CR [#2455]'s convexity clause, not re-measured.

Why the rule counts feature segments only. The same test on **every** patch outline edge (the plan's first reading)
puts the exception at 100% of the tets on every curved solid (triplet lenses 1 to 3, Cooke Lens 1, Lens 3, Lens 2) and
60.5% on the Barrel: `rumi-mesh-surf` makes one patch of each triangle of a curved face, and the 60° corners of those
triangles are segment pairs below 90°. On the bar, the triplet barrel and the Image Plane the two readings agree
(0.0%). The count of acute vertices on all outline edges: lens1 4090, lens2 2063, lens3 3251, Cooke Lens 1 792, Lens 3
580, Lens 2 371, Barrel 1049.

### Gmsh's node counts, each solid alone

A scratch script (`/tmp/e408/count.py`, not committed) imports the STEP, removes every other volume (recursively), meshes
the one left and counts its nodes, `Mesh.MeshSizeMax` as `mesh_step` sets it, `Geometry.ToleranceBoolean` at
`IMPORT_BOOLEAN` (1e-3 mm) for the bar and the triplet and `IMPORT_COOKE` (2e-3 mm) for the Cooke, `removeDuplicateNodes()`
after `generate(3)` (the driver's own steps, without the fragment and the heal sidecar):

```
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
python3 count.py fixtures/step/bar.step 10 1e-3
python3 count.py fixtures/step/triplet.step 1 1e-3
python3 count.py "fixtures/step/Cooke Triplet Barrel Demo.step" 1 2e-3
```

where `count.py` is

```python
import sys, gmsh
step, size, tol = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
def load():
    gmsh.initialize(["gmsh"], readConfigFiles=False)
    gmsh.option.setNumber("General.Terminal", 0)
    gmsh.option.setNumber("Mesh.MeshSizeMax", size)
    gmsh.merge(step)
    gmsh.option.setNumber("Geometry.ToleranceBoolean", tol)
    occ = gmsh.model.occ
    loose = [(1, t) for _, t in gmsh.model.getEntities(1) if not len(gmsh.model.getAdjacencies(1, t)[0])]
    occ.remove(loose); occ.synchronize()
    return occ
occ = load()
vols = [(t, gmsh.model.getEntityName(3, t)) for _, t in occ.getEntities(3)]
gmsh.finalize()
for tag, name in vols:
    occ = load()
    occ.remove([(3, t) for _, t in occ.getEntities(3) if t != tag], recursive=True); occ.synchronize()
    try:
        gmsh.model.mesh.generate(3)
    except Exception as ex:
        print(f"{name!r}: FAILED {ex}"); gmsh.finalize(); continue
    gmsh.model.mesh.removeDuplicateNodes()
    print(f"{name!r}: nodes {len(gmsh.model.mesh.getNodes()[0])} tets {len(gmsh.model.mesh.getElementsByType(4)[0])}")
    gmsh.finalize()
```

| Solid | Mesh size (mm) | Gmsh nodes | Cap (max of 4 x Gmsh, 2 x `recover`) | `recover`'s nodes | Headroom |
| -- | -- | -- | -- | -- | -- |
| bar | 10 | 90 | 360 | 8 | 352 |
| triplet barrel | 1 | 8672 | 34688 | 1504 | 33184 |
| triplet lens1 | 1 | 1963 | 8482 | 4241 | 4241 |
| triplet lens2 | 1 | 544 | 4278 | 2139 | 2139 |
| triplet lens3 | 1 | 1130 | 6774 | 3387 | 3387 |
| Cooke Lens 1 | 1 | 1332 | 5328 | 795 | 4533 |
| Cooke Lens 3 | 1 | 968 | 3872 | 582 | 3290 |
| Cooke Image Plane | 1 | 2948 | 11792 | 256 | 11536 |
| Cooke Lens 2 | 1 | 4990 (`Mesh.Algorithm3D` 4) | 19960 | 372 | 19588 |
| Cooke Barrel (uncut) | 1 | 6623 | 26492 | 2073 | 24419 |

Post-merge note (2026-11-19): the Cooke Lens 1 row above (and the Tets column of the exception table) was measured at head
cce8835. Main's plan [#2171] (AG) moved the Cooke rows after it. On the catch-up merge of `origin/main` (merge 6d41af0),
Cooke Lens 1's `recover` has 804 nodes (was 795) and 12 non-locally-Delaunay faces (was 9); headroom to its cap of 5328 is
4524\. Values from [#2305]'s measurement (ADR-0046). The 2026-11-06 values stay as the record.

Notes. Cooke Lens 2 alone fails Gmsh's default 3D algorithm (`PLC Error: Two facets intersect`) and `Mesh.Algorithm3D`
10 (HXT) fails too; the count above is Frontal (algorithm 4), a second run of the same script with
`gmsh.option.setNumber("Mesh.Algorithm3D", 4)` before `generate(3)`. The Barrel is meshed uncut, as `rumi-mesh-surf`
meshes it (the driver's heal sidecar cuts it by Lenses 1 and 3 and drops Lens 2 and the Image Plane, which is why the
plan's cap is not read from `mesh_step`). The bar at 10 mm is 90 nodes for a 10 x 10 x 100 mm block.

## Points for the user's approval

Facts that bear on plan [#1772]'s kill criterion (the user decides):

1. **The exception exceeds 5% on two solids**: Cooke Lens 2 at 33.2% (its rim: 128 segments meet below 90°, min 75.7°)
   and the Cooke Barrel at 5.0% (min 52.2°), measured before refinement. The row's kill criterion reads "that exception
   holds more than 5% of the solid's tets", with Lens 2's rim named as where it is expected. The triplet, the Image
   Plane and both other Cooke lenses are empty.
2. **The cap on triplet lens2 leaves 37 points.** `rumi-mesh-surf`'s surface of that lens is already 2139 nodes against a
   cap of 2176 (4 x Gmsh's 544). The cap as the plan fixes it (4 x Gmsh's count on the solid alone) is met by `recover`
   alone; `refine` on lens2 will stop at `NodeCap` unless the user changes the rule. A cap that is the larger of 4 x
   Gmsh's count and 2 x the input's node count would keep the plan's other caps and give lens2 4278, and lens1 8482
   (4 x Gmsh gives 7852).
3. **The rule for the exception differs from the plan's wording** ("facet pairs and segment pairs meeting below its
   angle" on all segments, which is 100% of every curved solid): it counts feature segments only (above).

## Out of scope

Sliver removal and dihedral control (E4-09 to E4-12, "Volume mesher"); cross-solid conformity at bonded interfaces (two
solids refined one at a time split a shared face differently; each point is reported with its tag, so a later item can
mirror them); projecting boundary Steiner points onto the B-rep (E4-10); a graded sizing field; a live Gmsh call in a
test; a new `rumi-core::tolerance` constant, a new `rumi-predicates` function and a new ADR number.

[#1310]: https://github.com/ELEOptics/rumi/issues/1310
[#1772]: https://github.com/ELEOptics/rumi/issues/1772
[#1774]: https://github.com/ELEOptics/rumi/issues/1774
[#1779]: https://github.com/ELEOptics/rumi/issues/1779
[#1781]: https://github.com/ELEOptics/rumi/issues/1781
[#1782]: https://github.com/ELEOptics/rumi/issues/1782
[#1783]: https://github.com/ELEOptics/rumi/issues/1783
[#1787]: https://github.com/ELEOptics/rumi/issues/1787
[#1801]: https://github.com/ELEOptics/rumi/issues/1801
[#1943]: https://github.com/ELEOptics/rumi/issues/1943
[#1950]: https://github.com/ELEOptics/rumi/issues/1950
[#1964]: https://github.com/ELEOptics/rumi/issues/1964
[#1968]: https://github.com/ELEOptics/rumi/issues/1968
[#2030]: https://github.com/ELEOptics/rumi/issues/2030
[#2072]: https://github.com/ELEOptics/rumi/issues/2072
[#2171]: https://github.com/ELEOptics/rumi/issues/2171
[#2305]: https://github.com/ELEOptics/rumi/issues/2305
[#2351]: https://github.com/ELEOptics/rumi/issues/2351
[#2445]: https://github.com/ELEOptics/rumi/issues/2445
[#2455]: https://github.com/ELEOptics/rumi/issues/2455
[#3223]: https://github.com/ELEOptics/rumi/issues/3223
[#3294]: https://github.com/ELEOptics/rumi/issues/3294
[#3343]: https://github.com/ELEOptics/rumi/issues/3343
[#3689]: https://github.com/ELEOptics/rumi/issues/3689
[#3419]: https://github.com/ELEOptics/rumi/issues/3419
[#3522]: https://github.com/ELEOptics/rumi/issues/3522
[#3531]: https://github.com/ELEOptics/rumi/issues/3531
