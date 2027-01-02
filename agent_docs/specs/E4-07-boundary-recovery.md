# E4-07 ([#1311]): Boundary recovery

- Status: approved 2026-10-29 (the user on [#1324], ADR-0012; plan [#1310]). Amended 2026-10-30: step 3 gains edge
  removal and steps 4 and 5 use it (CR [#1413], accepted by the user on [#1414], option a; item [#1416]). Amended
  2026-10-30: edge removal applies to hull edges too, the ghost tets joining the ring (CR [#1419], accepted by the user
  on [#1422], option a; item [#1425]). Amended 2026-10-30: step 6 puts a Steiner point on a protected tag as the last
  resort ([ADR-0038](../adr/0038-steiner-points-on-protected-tags.md), CR [#1443] from the diagnosis in [#1442], accepted by
  the user on [#1444], option b; item [#1446]); `UnrecoverableEdge`/`Facet` are the point-cap error only. Amended
  2026-10-30: step 1 gains the pre-flip of same-tag surface diagonals to the convex hull's, `Recovered` reports the
  flips and `boundary` is the surface after the flips then the splits
  ([ADR-0039](../adr/0039-recover-pre-flips-surface-diagonals.md), CR [#1482], decided by the user on [#1483],
  option d; spec item [#1485], code item [#1486]). Amended 2026-11-01: the pre-flip applies to protected tags only
  (ADR-0039 amended, CR [#1537], accepted by the user on [#1538]; item [#1539]). Amended 2026-11-01: step 6 splits an
  edge between a surface node and a Steiner point at a concentric shell (CR [#1543], accepted by the user on [#1544],
  option a; spec item [#1545], code item [#1547]; superseded below). Amended 2026-11-05: step 6 recovers each coplanar
  patch as one facet, Steiner points on segments only by Si's reference-point rule, facets by cavity
  retetrahedralization with no Steiner point; the concentric shells go
  ([ADR-0040](../adr/0040-coplanar-patches-as-one-facet.md), CR [#1685], accepted by the user on [#1688]; ADR item
  [#1691], spec item [#1692], code items [#1694] to [#1696]). Amended 2026-12-02 (approved by the user
  on [#2750], ADR-0012): step 6 computes the patches once and carries each patch's membership across splits, with the
  seed's plane; a patch's own vertices are on that plane in step 6.2; step 6.3 winds from the outline; Cooke solid 4
  is no exception to O3
  ([ADR-0056](../adr/0056-patch-membership-across-splits.md), accepted by the user at the M1 demo; plan [#2746], spec item [#2750]; also closes
  [#2647] and [#2696]). Amended 2026-12-11: the Errors and degenerate table names a known limit, a segment crossed by an
  in-plane hull edge that edge removal cannot remove with no vertex encroaching, which ends in `NoProgress` (CR [#3166],
  decided by the user, "Name the limit, fix later"; the split at the crossing point is row `coplanar-crossing`).
  Amended 2026-12-12: step 6.1 gains rumi's crossing split, and the named limit narrows to a crossing edge no point near
  the crossing can split, a near-flat tet around it (CR [#3185], decided by the user, "Land fix, narrow limit").
  Amended 2026-12-13: step 6.2's cavity takes the tets around a store diagonal inside the missing region, its cut is
  the part of the patch the cavity crosses, and its fallback cones a convex half and expands a closed half across a
  reflex edge (CR [#3210], decided by the user, "Approve the amendment").
  Amended 2026-12-14: step 6.1's split point also places the points of E4-08 step 1's split rounds, on a subsegment of a
  face the restoring step leaves, by the type-0 rule, and `recover_split` reports them in `steiner` with recovery's own,
  in node order (CR [#3223], decided by the user, "(A') split and recover (Recommended)").
  Amended 2026-12-16: step 6.2's fallback cones a closed half of several pieces meeting only at vertices piece by piece
  (CR [#3342], decided by the user, "Approve both"). Amended 2026-12-18: step 6.2 (5) splits a refused patch's
  encroached outline subsegments and recovers again, at most `FACET_SPLIT_ROUNDS` times (CR [#3294], the user's "Add
  Steiner points" and "Approve, cap 8", 2026-12-18, relayed by the director). Amended 2026-12-24: the patches are checked and
  gone over again after 6.2, and 6.3 takes one sheet per patch (CR [#3443], the user's
  "Approve (Recommended)", 2026-12-24, and, asked again with a corrected reason, "Keep as a safeguard (Recommended)", 2026-12-25,
  both relayed by the director: no fetched part needs it today). CR [#3679] (the user approved the sentences on 2027-01-01): step 6.1 gains rumi's star split. CR [#3380] (the user's "(A) Split inside the facet" and
  "Split the facet fix out", 2026-12-20): step 6.2 (5) splits a refused patch inside. CR [#3689] (the user approved the sentences on 2027-01-01): (5) finds the patch by its plane.
- Source: Si, "TetGen, a Delaunay-Based Quality Tetrahedral Mesh Generator", ACM Trans. Math. Softw. 41(2) (2015), the
  paper only: its boundary recovery by flips and by Steiner points (edge recovery, then facet recovery); Cheng, Dey,
  Shewchuk, *Delaunay Mesh Generation* (2012), ch. 5, the flips (2-3, 3-2, 4-4) and the Schönhardt polyhedron (a
  polyhedron with no tetrahedralization without a Steiner point); Shewchuk, "Two discrete optimization algorithms for
  the topological improvement of tetrahedral meshes" (2002), the paper only: edge removal; ch. 4, the Delaunay lemma, as in E4-06. The
  exact-predicate framework and the Delaunay store are those of E4-06 ([#1226]). Papers and textbooks only
  (`07-references.md`); no TetGen (AGPL), Gmsh, CGAL or Netgen source is read (ADR-0002, ADR-0013, ADR-0016). Section
  numbers of the two sources are filled in `07-references.md` by the item that reads them; this spec cites steps.
- Crate: `rumi-mesh-tet`; public entry points (ADR-0009, no bare `f64`):
  - `recover(surface: &SurfaceMesh, protected: &[&str]) -> Result<Recovered, TetError>`
  - `Recovered { mesh: VolumeMesh, flips: Vec<Flip>, patches: Vec<Patch>, steiner: Vec<Steiner> }`, `Patch { tag: String, triangles: Vec<[usize; 3]> }`, `Flip { old: [usize; 2], new: [usize; 2], tag: String }`,
    `Steiner { at: Point3, tag: String }`
  - `TetError` gains `UnrecoverableEdge { a: usize, b: usize, tag: String }`, `UnrecoverableFacet { nodes: [usize; 3], tag: String }`
    and `InvalidSurface { detail: String }`, `NoProgress { a: usize, b: usize, tag: String }` (the enum is
    `#[non_exhaustive]`).
  - Predicates used, from `rumi-predicates`: `orient3d`, `insphere_sos` (E4-06). No new predicate.

## Purpose

Turn one solid's closed outward `SurfaceMesh` (E4-05) into a conforming tetrahedral `VolumeMesh` of its inside: every
surface triangle is a facet of the mesh, tagged as in the surface, and the tets cover exactly the solid. It is the
middle of the in-house volume mesher (ADR-0005): E4-06 gives the Delaunay tetrahedralization of the surface
nodes, which fills the convex hull and may miss surface edges and triangles; this item recovers them by flips and, where
the caller's policy allows, by Steiner points, then removes the tets outside. It does no refinement, sizing or quality
control (E4-08 onward).

## Inputs and preconditions

- `surface`: the `SurfaceMesh` of one solid, as `rumi_mesh_surf::mesh` returns it: `nodes` in mm, `boundary` by face
  tag, triangles outward, one node set across all faces, closed and manifold (passes `Check::SURFACE`), exactly one
  shell (`shells.len() == 1`). An inner void shell is refused (`InvalidSurface`; issue [#1122] keeps the surface mesher
  refusing it too). The debug assertion that every coordinate is finite and of magnitude below 1e9 mm (E4-06) is
  deferred to [#1294] (it needs a Core constant in `rumi-core::tolerance`); nothing asserts it yet.
- `protected`: face tags the caller wants kept unsplit: a Steiner point goes on one only as step 6's last resort
  (ADR-0038). Tags are opaque strings (ADR-0014, ADR-0032): the crate
  matches no prefix; the caller (the tests, later the volume mesher) lists the tags, for instance every `opt:` tag. A
  tag in `protected` that the surface lacks is ignored.
- Tolerance: `COINCIDENT`, for the refusal of a coincident pair of nodes and of a Steiner point that falls on an
  existing node (step 6); and a new `rumi-core::tolerance` constant, `PLANAR_SNAP` (distance, 1e-9 mm: a few decades
  above the `f64` round-off of a coordinate on a part of 1 m or less, about 1e-13 mm, and far below `COINCIDENT` and
  `MESH_CHORD`), for the planarize of step 1. Every other decision is a predicate sign.
- Node `i < surface.nodes.len()` of the result is the surface's node `i` at its coordinates, except a coordinate
  snapped by step 1's planarize (indices are always kept; a move is at most `PLANAR_SNAP`).

## Outputs and postconditions

`Recovered`:

- `mesh`: a `VolumeMesh`, Tet4, each positively oriented.
  - `nodes`: the surface nodes at their indices, then the Steiner points in insertion order (the same order as `steiner`).
  - `regions`: `"solid"` for every tet (one region; opaque, `CONVENTIONS.md`, Meshes).
  - `boundary`: the facets of the tets that face outside, each under the tag of the surface triangle it is, outward.
    It is the surface after step 1's flips, with each patch replaced by its triangles (step 6.3), as sets of node
    triples per tag: the two triangles of a flip are replaced by the two of the other diagonal, with their tag; a
    Steiner point on a segment replaces each triangle of a patch incident to the segment by its two halves, with the
    original's tag (step 6.1), and then step 6.2 may retriangulate the inside of the patch, keeping its outline, plane,
    tag and area. For a run that flips nothing, adds no Steiner point and whose patches keep their triangles, the
    boundary equals the surface's, as sets of node triples per tag; a triangle inside a patch of more than one
    triangle is not guaranteed to survive (ADR-0040).
  - `tet_mids`, `boundary_mids`: empty (Tet4; ADR-0024).
  - It passes `rumi-validate`'s `VolumeMesh` checks (index, orientation, conformity, watertightness, manifoldness,
    Euler) and its boundary is the surface (after the flips and the splits).
- `flips`: every pre-flip of step 1 in the order made: `old` the removed edge and `new` the added edge (each a sorted
  pair of surface node indices) and the `tag` of the two triangles. A caller, and O3's replay, reproduce the
  working surface by applying them in order, then the `steiner` splits in order, then comparing each patch by outline,
  plane, tag and area, not triangle by triangle (step 6.3). Empty when nothing flips. The
  geometry moves by the quad's sag (ADR-0039).
- `patches`: for each patch of step 6.0 (in its order, after the splits), the tag and the node triples that now represent
  it (step 6.3). Their union is `boundary`, each patch replaced by its triangles.
- `steiner`: every Steiner point in insertion order, with its coordinates and the tag it lies on. A point splits a
  segment; the tag is the least, by string order, of the tags of the triangles incident to that segment (a protected tag
  only in step 6.1's last resort); its coordinates are step 6.1's split point. `recover_split` (E4-08 step 1, CR [#3223]) reports every
  point past the input's nodes the same way: its rounds' recovery points and its split points, each split point at step
  6.1's point for its subsegment (type-0 rule) under the least tag of the subsegment's triangles. The caller mirrors the point onto a neighbouring solid or projects it (E4-10); this item neither.
- Errors, all returned with no partial mesh:
  - `TooFewPoints`, `Coincident`, `Coplanar`: from the Delaunay store of the surface nodes (E4-06 semantics).
  - `InvalidSurface { detail }`: not one closed shell; a boundary edge that does not have two triangles; the carve
    reaches a tet of the volume across a facet of the surface from the wrong side (the surface is not outward or
    self-intersects); a Steiner point that falls on a recovered surface triangle.
  - `NoProgress { a, b, tag }`: a Steiner point (step 6.1) falls within `COINCIDENT` of an existing node, and the star
    split there did not help, so the split makes no progress; `a < b` are the node ids of the missing segment being split and `tag` is its least
    tag. The input can be valid: a Steiner point that rounds onto an existing node, as on an ulp-flat tilted face
    whose splits converge on a point (planarize cannot fix it, step 1). A patch's own rounded Steiner points no longer
    split it (step 6.0), so they no longer cause this error by themselves; a tilted input can still end here
    (ADR-0056, backlog [#2766]).
  - `UnrecoverableEdge { a, b, tag }`: the point cap of step 6.1 is reached while segment `a < b` (node ids) is
    missing; `tag` is the least tag of the segment. One of the two ways to this error (ADR-0038).
  - `UnrecoverableFacet { nodes, tag }`: step 6.2 cannot recover a patch (gift-wrapping fails): `nodes` is the least
    triangle of the patch (sorted node ids), `tag` the patch's tag. With no Steiner point in a facet, this is a
    defect or a Schönhardt-like cavity, never a point cap (ADR-0040).
  - `NotImplemented`: no path of `recover` returns it. A missing edge past the point cap is `UnrecoverableEdge` (step
    6.1) and a patch the cavity cannot fill is `UnrecoverableFacet` (step 6.2). The helper `missing_edge` keeps a
    `NotImplemented` arm for an edge with no tag in `protected`, but `recover` calls it with every tag protected and
    only on segments that come from tagged patches, so the arm is unreachable from `recover`.

## Algorithm

1. **Check the surface.** One shell; every edge of the triangles shared by exactly two triangles (a `BTreeMap` keyed on
   the sorted pair); else `InvalidSurface`. Then **planarize**, before anything is stored: for each tag in string
   order, for each axis x, y, z: when every node of the tag's triangles has that coordinate within `PLANAR_SNAP` of the
   others (max minus min) and they are not all equal, set that coordinate of each of those nodes to the value most of
   them carry (ties to the least). A node already snapped on that axis by an earlier tag keeps its value. Node indices
   are kept. Only an axis-aligned plane can be made exactly coplanar in `f64`; a tilted flat face is left as it is
   (see step 6.0). Build the *working surface* (from the planarized nodes): the triangle list with tags, and for each
   edge the set of its tags.
   Then **pre-flip**, on the working surface (ADR-0039; before step 2, because no step 3 move changes a hull edge).
   For each edge `ab` shared by exactly two triangles `abc`, `bad` (as wound) of one tag **named in `protected`** (an
   edge inside an unprotected tag never pre-flips, even a valley; the rule is keyed on the tag, not the geometry), in a fixed order (sorted
   node pair), flip it to the quad's other diagonal `cd` (triangles `adc`, `bcd`) when all hold: the two triangles
   lie on the wrong side of `ab` for the convex hull, that is `orient3d` places `d` on the outer side of triangle
   `abc` (the side its outward normal points to; the edge is reflex seen from outside, so the hull's diagonal is
   `cd`); the new edge `cd` is not already an edge of the working surface (the shell stays manifold); and both new
   triangles keep the tag's winding (each is wound as the quad's boundary cycle, outward as the old pair, by
   `orient3d` against the quad's fourth node). A flip is appended to `flips` (old edge, new edge, tag). Repeat the
   pass over the edges until a pass flips none, at most `4 * (number of surface triangles)` passes (the bound; reaching
   it stops the pre-flip, no error). A coplanar quad (`orient3d` `Zero`) is not flipped. The flips change only the
   triangle list and tags, never the nodes.
2. **Store.** Build the Delaunay `Triangulation` of the surface nodes with E4-06's refusals, seed and insertion, in
   node order (`delaunay(points)`, factored out of `tetrahedralize`; the debug hook of E4-06 does not run here). Node
   `i` has id `i`.
3. **Flips.** Four local moves on the store, each applied only if the new tets are all `Positive` by `orient3d` and
   every new ghost facet `(a, b, c, INF)` is `Negative` against its live vertex across it (the ghost validity rule:
   the ghost lies outside, so the live vertex is on the negative side of its facet), and never if it removes a
   recovered surface edge or facet (step 4, 5) from the store:
   - **2-3**: two tets sharing facet `f = (a, b, c)` with apexes `d`, `e`, when segment `de` crosses `f`'s interior
     (`orient3d` signs of `d`, `e` against the three edges of `f`), become three tets around `de`.
   - **3-2**: the inverse, for three tets around an edge `de` whose link is a triangle.
   - **4-4**: four tets around an edge whose link is a planar quadrilateral (the two diagonals coplanar, the flat
     middle tet of a 2-3 then 3-2 would be `Zero` and refused) swap the diagonal. It includes hull flips with two ghost
     tets: the bar's coplanar hull quads need it.
   - **Edge removal** (Shewchuk 2002): the `n` tets around an edge `de`, whose link is a closed polygon
     `v0 .. v(n-1)` of `n` vertices, become `2n - 4` tets: `d` and `e` are each joined to the `n - 2` triangles of one
     triangulation of the link (`(d, vi, vj, vk)` and `(e, vi, vk, vj)` for each triangle `vi vj vk`, oriented so each
     is `Positive`). 3-2 is its `n = 3` case; 4-4 stays for a planar-link ring of 4, hull rings of 4 included. Rules:
     - *Hull edges* (CR [#1419]): for a hull edge `de` the ghost tets around it join the ring, so `n` counts them, and
       the link polygon holds the infinite vertex as one of its vertices. A triangle of the link triangulation that
       contains the infinite vertex gives ghost tets (`(d, INF, vj, vk)` and `(e, INF, vk, vj)`); the others give
       finite tets. Both ends `d`, `e` are finite. The move is the same, so the ring bound and the deterministic
       choice below hold unchanged, with the infinite vertex ordered after every node id for the rotation.
     - *Ring bound*: `3 <= n <= 8` (a larger ring is refused, the store unchanged).
     - *Validity*: step 3's rule: every new finite tet `Positive` by `orient3d`, and every new ghost facet `(a, b, c)`
       `Negative` against its live vertex (which keeps the hull convex); a triangulation of the link with any new tet
       failing it is invalid. The edge `de` must not be a recovered surface edge, and no recovered facet is
       removed (none contains `de`; the ring facets `(d, vi, v(i+1))` and `(e, vi, v(i+1))` are kept).
     - *Deterministic choice*: the link is rotated to start at its least node id and oriented as the tets around `de`
       wind; the triangulations are enumerated by taking the base edge `(v0, v(n-1))` and the apex `vk` for `k`
       ascending, then recursing on the two sub-polygons, left first; the first triangulation whose `2n - 4` tets are
       all `Positive` is applied. None valid: refused, the store unchanged.
   Each keeps adjacency two-sided, so the ghost shell stays closed (`is_closed()`).
4. **Segment recovery by flips** (Si 2015, edge recovery by flips). The constraints are the *segments* of step 6.0 (patch
   outlines and edges between non-coplanar triangles), not every surface edge (ADR-0040). For each segment `ab` in a
   fixed order (sorted node pair), in the store or not. If missing: find the tets crossed by segment `ab` and the facets
   and edges they cross, by
   `orient3d` signs (a facet is crossed by a segment when its endpoints are on opposite sides and the segment is on the
   inner side of each edge of the facet; an edge is crossed when the segment passes through it, all four signs `Zero`
   or opposite as the case needs). Remove crossing edges by edge removal first (3-2 is its `n = 3` case), then by 4-4 (a planar-link ring of 4, hull rings of 4 included), and crossing facets by 2-3 flips, a work
   list of crossing elements, until `ab` is an edge. **Flip bound**: at most `8 * k + 32` flips per missing segment,
   `k` the number of tets crossed at the start; reaching it leaves the segment missing (never an infinite loop and
   not an error by itself). Recovered segments are marked and never flipped away again.
5. **Facet recovery by flips**, only for a patch of one triangle (after all segments, because a missing segment leaves
   its triangles unrecoverable by flips). For a patch `abc` of one triangle whose three edges are present but which is
   not a facet of the store, flip away the tet edges that cross it (edge removal, hull edges included, then 4-4 for a planar-link ring of 4, hull rings of 4 included; a 2-3 only where the crossing is a facet) with the
   same bound; recovered facets are marked. A patch of more than one triangle gets no flips: step 6.2 recovers it as
   one facet. A triangle that flips cannot recover is missing and goes to step 6.2 too.
6. **Patches, segment points and facets** (ADR-0040; Si 2015 sections 4.1 and 4.2; study
   `agent_docs/knowledge/13-boundary-recovery-study.md`, section 5). Edges, triangles and tags here are those of the
   working surface after step 1's flips. Replaces ADR-0038's per-edge midpoints and CR [#1543]'s concentric shells.
   **6.0 Patches.** A *patch* is a maximal set of working-surface triangles that share a face tag, are connected
   through shared edges (two triangles sharing an edge are adjacent), and all of whose vertices are exactly coplanar:
   `orient3d` of every vertex of the set against the plane of one triangle of the set is `Zero` (after step 1's
   planarize; exactness is by `rumi-predicates`, no tolerance). Holes in the outline are allowed (an annulus is one
   patch with two outline loops). A triangle in no larger patch is a patch of one. Patches are built by growing from
   the triangle of least index among those not yet in a patch, adding an adjacent triangle of the same tag whose
   vertices are all coplanar with the patch; so the patches are ordered by their least triangle index. A *segment* is an
   edge of the working surface that is on a patch outline (used by one triangle of the patch, or by none) or shared by
   triangles of two patches (two non-coplanar triangles, or two patches of different tags); an edge inside a patch
   (shared by two of its triangles) is not a segment. The segments are ordered by sorted node pair. The patches are
   computed once, here, at the first round (ADR-0056, amending ADR-0040's recomputation); the segments follow the
   patches as each split updates them (6.1d). Each patch keeps its *plane*: the three input nodes of its seed
   triangle (the triangle it was grown from), whatever nodes join it later. The exact coplanarity above is a test of
   the input, made once; a Steiner point rounded to `f64` is not exactly on the plane, and the patch it joins stays one
   patch.
   **6.1 Segment recovery.** Repeat until every segment is an edge of the store, with one point per round and a total of
   `4 * (number of surface triangles)` points (reaching it with a segment missing is `UnrecoverableEdge`, for the first
   missing segment of the order below). A round picks the first missing segment, in sorted node-pair order, whose tags
   are all unprotected; only when none is left (ADR-0038's order, kept) the first missing segment of any tag, protected
   too. The tags of a segment are those of the triangles incident to it. The segment `ab` gets a point at its *split
   point* (below; on the surface mesh, not projected onto the B-rep: E4-10). Then the point is inserted by 6.1c, the
   working surface is updated, and steps 4 and 5 repeat as after any point. No point is put inside a patch or inside the
   volume, ever; on a protected tag only as the last resort.
   *Split point* (Si 2015 section 4.1, p. 11 to 13 and Fig. 9).
   What is Si's is marked so; what the paper leaves open is marked *rumi's*.
   - *Types and acute vertices (Si, p. 11).* A vertex of the input is *acute* if at least two segments incident at it
     form an angle less than 60 degrees. A segment is *type-0* if neither endpoint is acute, *type-1* if exactly one is
     acute; a segment with both endpoints acute is type-0 at the start and becomes two type-1 segments once a point is
     put on it. A subsegment inherits the type of its segment. For a point `v` put on a type-1 segment, `R(v)` is the
     acute vertex of that segment; for an input vertex `R(v) = v`. In a type-1 segment or subsegment `eiej`, `ei` is the
     end on the acute side (`ei` or `R(ei)` is acute) and `ek = R(ei)`. Rumi's: acute is decided once, on the segments
     of step 6.0 at the first round, by `dot > 0` and `4 * dot * dot > ww1 * ww2` in `f64`, `dot` the dot product of the
     two segment vectors out of the vertex and `ww1`, `ww2` their squared lengths (the angle test of Si's 60 degrees:
     `cos > 1/2`); a Steiner point is never acute and carries its `R` as Si defines it. The halves of a segment with both
     endpoints acute are type-1 with `R` the acute end of each half.
   - *Reference point (Si, p. 12).* A vertex *encroaches* upon a segment if it lies inside its diametric circumball
     (the smallest circumscribed ball). Let `P` be the set of vertices encroaching the missing segment `eiej`. The
     reference point `p` is in `P` and maximizes the angle between `p ei` and `p ej` over `P`. Rumi's: strictly inside
     (`|p - m|^2 < d2 / 4`, `m = (ei + ej) / 2`, `f64` in the order written, no fused multiply-add); the angle is
     compared by `cos = ((ei - p) . (ej - p)) / sqrt(|ei - p|^2 * |ej - p|^2)`, the least `cos` winning; ties
     (the paper picks one at random) go to the lowest node id. `d = |ei - ej|`, `d2 = d * d` (the sum of the squared
     coordinate differences, in the order x, y, z). `P` empty (Si's Fact 4.1 says it cannot be for a missing segment in
     general position; rumi's guard for a degenerate input): the rounded midpoint of the segment.
   - *Rule 1, type-0 (Si, p. 12, Fig. 9 left).* `ei` is the end with the lower node id, `ej` the other.
     `v = eiej ∩ Σ(c, r)`: if `|ei - p| < d / 2`, `c = ei`, `r = |ei - p|`; else if `|ej - p| < d / 2`, `c = ej`,
     `r = |ej - p|`; else `c = ei`, `r = d / 2`.
   - *Rule 2, type-1 (Si, p. 12, Fig. 9 middle).* `ek = R(ei)`; `v = ek ej ∩ Σ(c, r)`, `c = ek`, `r = |ek - p|`. If
     `|v - ej| < |v - p|`, reject `v` and use Rule 3.
   - *Rule 3 (Si, p. 12, Fig. 9 right).* `v'` is the `v` rejected by Rule 2. `v = ek ej ∩ Σ(c, r)`, `c = ek`; if
     `|p - v'| < |ei - v'| / 2` then `r = |ek - ei| + |ei - v'| - |p - v'|`, else `r = |ek - ei| + |ei - v'| / 2`.
   - *Rumi's evaluation of the intersection.* The point is `c + (q - c) * (r / L)` per coordinate, `q` the other end of
     the segment the sphere cuts (`ej` in Rule 1 when `c = ei`, `ei` when `c = ej`, `ej` in Rules 2 and 3 for the
     line `ek ej`), `L = |q - c|`, every length `sqrt` of the `f64` sum in the order x, y, z, no fused multiply-add, so
     `recover` and O3's replay compute the same point. The result is the rounded coordinates (no snap). A segment with
     `d` zero is `NoProgress` before this; so is a `v` with `r >= L` (the paper's analysis excludes it) or one that lies
     within `COINCIDENT` of an endpoint (step 6.1c). The point is on `ek ej`, which contains the missing subsegment,
     so it splits that subsegment; it is reported with the least tag of the triangles incident to it.
   - *Crossing split (rumi's, CR [#3185]).* Si's point keeps an in-plane crossing edge (CR [#3166]): when it lands
     (6.1c's locate) on a facet of the store that holds an edge `de` crossing the missing segment `ab` in its own plane
     (`orient3d(a, b, d, e)` zero, no facet crossed), the point goes on `de` instead. It is the crossing of the lines,
     `d + (e - d) * t` per coordinate with `t = (((a - d) x (b - a)) . ((e - d) x (b - a))) / |(e - d) x (b - a)|^2`
     (cross products and dots in the order x, y, z, no fused multiply-add), used only for `0 < t < 1`. If the n-2n on
     `de` there makes a finite tet that is not `Positive` (a near-flat tet around `de`), the point is the first `f64`
     point within 4 steps (`next_up` / `next_down`) per coordinate of it, ordered by largest step, then sum of squared
     steps, then the steps, at which every new finite tet is `Positive`. It is inserted by 6.1c's n-2n on `de` (its
     `COINCIDENT` check and the surface-edge check as for any point), so `de` leaves the store; the point rounds off
     `ab` (allowed, below), and the halves are new segments as for any split point. With no such point, a point
     failing those checks, or an n-2n refused, Si's point is inserted as above.
   - *Star split (rumi's, #3331).* Where a split point falls within `COINCIDENT` of a node, steps 4 to 6.1 start over
     from the state before the first Steiner point, and the place is remembered. A missing segment that holds a remembered
     place (within `COINCIDENT` of its line) is split by this rule before Si's: the point goes where the segment crosses a
     facet or an edge of the store, the crossing nearest to the remembered place first. The tets that hold that facet or
     edge are removed, and with them every tet across an outer facet that does not make a `Positive` tet with the point,
     ghosts included. The point is joined to the outer facets that are left. The split is refused, and the next crossing
     tried, when it would remove a triangle of the surface, a recovered edge or a node, when the point is within
     `COINCIDENT` of a node of the removed tets, or when the hull would not stay convex. With no crossing left, Si's point is
     used as before. It is `NoProgress` only when a try ends within `COINCIDENT` of where an earlier one ended.
   *Termination:* the subsegment lengths are bounded below by a constant that depends on the input (Si and Gaertner
   2005, via Si 2015 section 4.1); the count has no polynomial bound (Si 2015 section 4.4), so the point cap is the
   guard and the typed error its outcome.
   c. **Located split** (the star split above is the one exception), never Bowyer-Watson `insert` (its cavity would remove recovered facets). Locate the point in
      the store (E4-06's walk). In a tet interior: **1-4**. On a facet interior: **2-6** (the two tets sharing it).
      On an edge interior: **n-2n** (the `n` tets around it). On a node, or within `COINCIDENT` of one: the **backstop**,
      `NoProgress { a, b, tag }` (the segment being split, by node id, and its least tag), not `InvalidSurface`: the
      input can be valid, and a split that lands on a node would repeat forever. Every other facet of the store is kept;
      a facet that is a recovered surface triangle on which the point lies (a 2-6 on one) is `InvalidSurface` (the chord
      crosses the surface: self-intersection). Each tet is `Positive`; the new node gets the next id; the point and its
      tag are appended to `steiner`.
   d. **Update the working surface**: every surface triangle incident to the split segment is replaced by its two halves
      (same tag); the segment's two halves are new segments, recovered by steps 4 and 5 as any other. The patches are
      not recomputed: each half joins the patch of its parent segment (the patch of each triangle that was incident to
      the segment), and that patch's triangles, outline and segments are updated in place, its plane unchanged
      (ADR-0056). A segment between two patches becomes two segments between the same two patches.
   **6.2 Facet recovery.** After 6.1, every segment is an edge of the store, and every subsegment is strongly Delaunay
   by Si 2015 Theorem 4.3 (Shewchuk's CDT theorem). For each patch not yet represented in the store (its outline
   polygon, with holes, is not a union of faces of the store), in the order of 6.0, with no Steiner point of its own (a
   refused patch may be split, on its outline or inside it, (5)):
   1. Collect the missing region of the patch: the tets crossed by the patch polygon, found by `orient3d` signs of
      their vertices against the patch's carried plane (6.0) (rumi finds them from the tets of the patch's own
      vertices, across facets to crossed neighbours: a region of crossed tets is bounded in the plane by store edges
      between the patch's vertices, so each is reached; CR [#3210]). A vertex that is one of the patch's own (a node of its
      triangles, a rounded Steiner point among them) is on the plane by definition: its side is `Zero` and `orient3d`
      is not called for it. This is a combinatorial rule, not a tolerance (ADR-0056, narrowing ADR-0007 for this one
      decision); every other vertex is classified by `orient3d` against the carried plane, and every other
      orientation and insphere decision stays an exact predicate.
      *Rim edges (rumi's, CR [#3210]).* A *rim edge* is an edge in the plane (both ends on it) that the cavity's
      outside facets above the plane use an odd number of times. While a rim edge is no edge of a missing triangle
      of the patch, every finite tet around it joins the cavity: such an edge is the store's own diagonal inside the
      missing region, crossed by the patch's, so part of that region is an in-plane store facet that no tet crosses.
      *The cut.* The face the two halves share is the missing triangles' regions (split at rim edges) whose outline
      is all rim edges. A missing region the cavity does not reach is left as the store's own in-plane triangles
      (another triangulation of that region; step 6.3 reports it).
   2. Remove those tets. Split the cavity by the patch plane into two half-cavities (nodes on the plane are on both).
   3. Retetrahedralize each half-cavity with the Delaunay tetrahedralization of its vertices, with `insphere_sos` by node
      index standing in for Si's Assumption 4.2 (symbolic perturbation). The patch's polygon is a face of both.
   4. If a boundary triangle of a half-cavity is missing from its tetrahedralization, expand the cavity by the tets
      across it and repeat from step 2; bound: `8 * k + 32` rounds, `k` the number of tets removed at the start.
   5. *Fallback*: when a half-cavity's tetrahedralization overlaps the other across the patch, or the bound is
      reached, gift-wrap the cavity (Diazzi et al. 2023 sections 3.5 and 4.4): from each boundary triangle, in sorted
      node-triple order, add the apex that makes a positive tet with no other cavity vertex strictly inside its
      circumsphere under `insphere_sos`, until the cavity is closed. A half gift-wrapping cannot close that is
      convex (no vertex strictly outside a boundary triangle's plane) is coned from its least vertex off the plane of
      every boundary triangle not incident to it (rumi's, CR [#3210]: on planar quad faces the insphere apex can take
      the quad's other diagonal and leave a face nothing closes). A closed half of two or more pieces that meet
      only at vertices (its boundary triangles grouped by shared edges), none of which gift-wraps or cones as a whole,
      is coned piece by piece, each piece closed and convex (rumi's, CR [#3342], the user's "Approve both", 2026-12-16: two convex pieces
      pinched at one vertex have no reflex edge, yet their union is not convex, as on NIST ftc_08 ap242-e2
      `brep:224` under B1's chord). A closed half (each boundary edge in two of its
      triangles) that neither fills, with a reflex boundary edge (one triangle's far vertex on the outer side of the
      other's plane), takes the tets around each reflex edge that may join the cavity (finite, on one side, no facet
      in the plane); the rim edges and the cut are taken again and step 5 repeats, under the same bound (a half with
      no tetrahedralization, as on NIST ftc_08 ap242-e2; an open half, as on ctc_03 rc, is not expanded). If no fill
      and no expansion exists, the patch's outline subsegments that a node of the recovered surface strictly
      encroaches (inside its diametral ball, decided as E4-08's "The `f64` decision") are split, each at 6.1's point by
      the type-0 rule; the patches are carried and split as in 6.1 (ADR-0056), and recovery starts again on the split
      surface, at most `FACET_SPLIT_ROUNDS` times (Si and Gärtner 2010, section 6: Steiner points on segments make the
      subsegments Delaunay, and the facet then recovers with none; CR [#3294], the user's "Add Steiner points", 2026-12-18). With no encroached
      subsegment, each triangle of the patch whose diametral sphere a node of the recovered surface strictly encroaches
      (decided as E4-08's "The `f64` decision") is split at its circumcentre inside the patch, unless that point encroaches an
      outline subsegment of the patch, which is then split at 6.1's point instead (Shewchuk 1998, the type-1 rule). The point
      goes in by Bowyer–Watson in the patch's plane with the outline kept, each side and circumcircle decided by `orient3d`
      and `insphere` against a point off the carried plane, and is reported under the patch's tag (CR [#3380]). The refused
      patch is the one of the reported tag holding a triangle with every node of the reported triangle that the surface has
      (recovery reports a triangle of its own split patch, which may hold a point it added). When not exactly one does, as for the two
      sides of one segment, it is the patch of that tag in the refused patch's carried plane (6.0: the same three input nodes;
      CR [#3689]). With no such patch, with no point to insert, or after the cap, the patch is `UnrecoverableFacet`.
   6. *Every patch, again* (CR [#3443]). A refill can take out facets of a patch recovered before it, or a segment, where a
      subsegment is not strongly Delaunay after all (seen on NIST ftc_07 ap242-e2 and ctc_05 rd). So after a pass over the patches, each
      patch's triangles (6.3) are looked up in the store. While some patch lacks one, and fewer patches do than after the pass
      before, the segments are recovered again (6.1) if such a patch's outline lost an edge, and the pass is repeated. When a pass
      leaves as many broken patches as the one before, the first of them is `UnrecoverableFacet`, and (5)'s rounds take it as
      any other. *Termination:* the count falls with every repeat.
   The patch's triangles in the store are now the patch's recovered triangles (6.3). No point is inserted inside the
   patch but by (5).
   *Termination:* Si 2015 Lemmas 4.4 and 4.5, Theorem 4.6, given that after 6.1 every subsegment is strongly Delaunay
   and symbolic perturbation stands in for Assumption 4.2, and given that a patch's own vertices are on its plane
   (above), so a patch is one planar polygon in the proof as it is in the lemmas (rounding has not split it); the
   gift-wrap fallback terminates because each step closes one boundary triangle of a finite cavity. A refused patch
   takes at most `FACET_SPLIT_ROUNDS` rounds of splits.
   **6.3 Output.** Per patch, `Recovered.patches` holds the triangles that now represent it, as node
   triples wound outward as the patch's input triangles were: each triangle is wound from the outline, so that it runs
   one of its outline edges in the direction the input triangle that owned that edge ran it (an edge of the patch's
   outline, not an interior chord, and no geometric sign against a witness vertex, which with a member off the plane
   would be noise; ADR-0056). A patch of one triangle is its input triangle. For a
   patch of several, the outline, the plane (the carried plane of 6.0), the tag and the area (the sum of triangle
   areas, equal within `COINCIDENT` squared) are exact; the triangulation inside is the algorithm's, not the input's
   (ADR-0040). *Which facets* (`represent`, `pick`): when every input triangle is a facet of the store, those are the
   triangles. Otherwise the candidates are the store's facets whose three vertices are among the patch's. On an
   outline edge, the facet taken is, of the candidates on the edge on the input triangle's side, the one whose third
   vertex is angularly nearest the input triangle's third vertex around the edge, told by `orient3d` (no angle is
   computed); across an interior edge, the nearest candidate on the far side, from the facet being flooded from,
   taken once (a far-side facet already taken ends the flood there). A tie between candidates on opposite sweeps
   around the edge goes to the lesser node id. For an exactly coplanar patch there is one candidate per side of an
   edge, so the rule is a no-op there; it chooses only where a fold (a patch vertex off the plane) puts several
   facets on one side. *One sheet* (CR [#3443]): a flat tet of four of the patch's nodes can be reached through all four of its
   facets. It counts as outside the solid: the two facets that have it on their inner side are left out. The facets taken then
   stand for the patch only if they cover it once, each edge of the outline in one of them and every other edge in two;
   otherwise the patch keeps its triangles and counts as missing from the store (6.2 (6)). The
   working surface of step 8 replaces each patch by those triangles. A Steiner point lies on a segment; its two halves
   carry the segment's tags.
7. **Carve.** All triangles of the working surface (step 6.3's, each patch replaced by its triangles) are now facets
   of the store. Flood from the ghost tets across every facet that is
   not a surface triangle (a set of sorted triples). The tets reached are outside and are dropped; the tets left are
   the volume, with the ghosts dropped too. Check the boundary: each surface triangle is a facet between a kept tet
   and a dropped one, wound as the surface winds it (the outward side is the dropped tet's); else `InvalidSurface`.
   The recovered surface separates inside from outside and the ghost shell is already outside, so no point-in-solid
   test is needed. (The surface has one shell, so no tet is unreachable from outside and wrongly kept.)
8. **Tag.** The boundary of the volume mesh is the list of the working surface's triangles (the surface after the
   flips and the splits, each patch replaced by its triangles, step 6.3) under their tags. Node
   order: surface nodes, then Steiner points.
9. **Debug hook.** `#[cfg(debug_assertions)]`, **once per `recover` call** (not per flip or point), after step 8: run
   `rumi_validate::Validate` on the `VolumeMesh` and `assert!` the report passes (ADR-0026, as E4-06). A failure is
   a defect of this crate, not a refusal.

Degenerate cases, once each:

| Case | Where | Handling |
| -- | -- | -- |
| cospherical surface nodes (a box's corners, a cylinder's rings) | step 2 | `insphere_sos` by node index; the Delaunay diagonals may differ from the surface's, which is what recovery fixes |
| a surface edge present, a segment through a vertex | step 4 | an edge crossing with a vertex on the segment cannot happen for a manifold surface; collinear nodes on one edge are `NoProgress` via step 6.1c's node check |
| a flat face whose nodes are coplanar only to an ulp (triplet solid 0, z = -1.914: five `f64` z values over 9e-16 mm) | steps 1, 6.0, 6.1c | axis-aligned: planarized in step 1, so it is one patch and the hull 4-4 applies; tilted: left as is, its triangles are not exactly coplanar (several patches, their shared edges segments), and the splits may converge, so `NoProgress`. A tilted face that is exactly coplanar as input is one patch, and splits of its segments keep it one patch (ADR-0056); a tilted input can still end in `NoProgress` (backlog [#2766]) |
| a Steiner point on a patch's segment, rounded to `f64`, so not exactly on the patch's plane (Cooke solid 4's cone at 0.01, 0.0105 and 0.011 mm chord; [#2635]) | steps 6.0, 6.1d, 6.2 | the half joins its parent's patch, the patch stays one, and its own vertices are on the carried plane by definition in 6.2; before ADR-0056 the patch split in two on the next round, its chords became segments and split again, ending in `NoProgress` |
| two triangles of an unprotected tag, or a valley inside one | step 1 | no pre-flip: the rule is keyed on the tag (ADR-0039); steps 3 to 6 handle the edge. A valley inside a protected tag still flips |
| a coplanar quad of two same-tag triangles (`orient3d` `Zero`) | steps 1, 6.0 | no flip: neither diagonal is the hull's; the two are one patch and the diagonal is no segment |
| a flip whose new edge is already an edge, or whose new triangles would not keep the tag's winding | step 1 | no flip; the edge stays and steps 3 to 6 handle it |
| coplanar quad around a crossed edge | step 3 | 4-4, not 2-3 then 3-2 (the flat middle tet is `Zero`) |
| a missing in-plane edge on an exactly planar face crossing an in-plane tet edge, no facet crossed, ring of 5 to 8 (or 4 with a non-planar link), as on triplet solid 0 (CR [#1413]) | steps 3, 4, 5 | edge removal of the crossing edge; 3-2 and 4-4 cannot remove it and 2-3 has no facet to cross. Only if no link triangulation is valid does the segment stay missing, and then the Steiner point (step 6.1); an in-plane edge inside a patch is no segment, so step 6.2 recovers it |
| a missing in-plane edge on an exactly planar face crossing an in-plane hull edge, no facet crossed (a hull ring of 5, 817 of the 851 stuck crossings on triplet solid 0; CR [#1419]) | steps 3, 4, 5 | edge removal of the hull edge, the ghost tets in the ring and the infinite vertex in the link; 4-4 stays for a planar-link ring of 4, hull rings of 4 included. The new ghost facets must be `Negative`, so a triangulation that would make the hull non-convex is skipped; if none is valid the item stays missing, and then the Steiner point (step 6.1) |
| a missing segment crossed by an in-plane edge that edge removal cannot remove (no triangulation of its ring is valid: step 3, CR [#1419]), no facet crossed (CR [#3166]) | steps 4, 6.1, 6.1c | the crossing split (step 6.1, CR [#3185]) puts the point on the crossing edge at the crossing, as on NIST stc_10 ap242-e2 (the plane x = 141.5) and ctc_04 ap203 (the notch mouth at y = 0). When no point within the crossing split's steps gives a valid n-2n, as between two near-flat tets (ctc_04 ap203's plane y = 2), Si's points converge on the crossing and the star split takes it from there |
| a patch the store covers in part by its own in-plane triangles, the other diagonal of a quad (NIST stc_08 ap242-e3, ftc_08 rc and ap242-e2, stc_10 ap242-e2; CR [#3210]) | step 6.2 | a store diagonal across the missing region brings the tets around it into the cavity; a missing region the cavity never reaches is left to the store and reported by 6.3; before CR #3210 the halves were open and the patch `UnrecoverableFacet` |
| flips cycle or fail | steps 4, 5 | the bound; the item is missing; step 6 decides: a segment gets a point (6.1) or a typed error, a patch goes to 6.2 |
| Schönhardt-like configuration | steps 1, 6.1 | a prism whose side quads each carry one protected tag is pre-flipped at step 1 to the hull's diagonals and needs no Steiner point; one tag per triangle reaches step 6 as patches of one, the three diagonals are segments (each side quad is two triangles of different tags), and with every tag protected: step 6.1 puts one Steiner point on a protected diagonal by Si's splitting rules (step 6.1) (lowest sorted node pair first), reported with its tag; no typed error (ADR-0038) |
| a missing segment on a protected tag that crosses many facets and no edge, no unprotected segment left (triplet solid 1's `opt:0` edge (0, 5): 68 facets crossed, no flip clears it; CR [#1443]) | step 6.1 | the last resort: a Steiner point by Si's splitting rules (step 6.1), reported with its tag; steps 4 and 5 repeat |
| a Steiner point on a recovered triangle | step 6.1c | `InvalidSurface` |
| a Steiner point within `COINCIDENT` of a node | step 6.1c | `NoProgress { a, b, tag }` |
| a fan-triangulated cocircular cap (`disc-fan-N128`; Cooke solid 2's two 128-gon caps on a 0.1 mm rim; CR [#1685]) | steps 6.0 to 6.2 | one patch whose outline is the rim; its interior chords are not segments, so no point is split into the cap; the rim edges are strongly Delaunay (study section 4), 0 rim points predicted (the untested prediction of ADR-0040), and 6.2 recovers the cap as one facet under `insphere_sos` |
| a patch with a hole (an annulus) | step 6.0 | one patch, two outline loops; both loops are segments |
| the split point rounds off the segment | step 6.1 | allowed: the point is a node of the working surface by definition; conformity is of the working surface |

## Conventions touched

- `CONVENTIONS.md`, Meshes: VTK node order, every Tet4 positively oriented, boundary triangles outward, face tags
  opaque strings (the surface's tags are kept, never renumbered).
- Right-handed frames, mm (`Point3`); no new convention, so no ADR.

## Complexity and performance budget

Delaunay store as E4-06 (O(n log n) expected). Each recovery step is local to the tets crossed by the segment or facet:
O(k) per item with the bound above, `k` small on a surface mesh. Memory O(n). No gated time budget; the debug runs of
the Cooke solids must stay tolerable (plan [#1310], Risks).

## Test plan

- `PLANAR_SNAP` and the `NoProgress` backstop: tested by the items that implement step 1 and step 6.1c.
- Unit: `recover.rs` pre-flip (a V-valley on a box's top face reports no flip under an unprotected tag and one flip
  `ab` to `cd` under a protected tag; a near-flat protected cap whose same-tag surface diagonals are not the hull's recovers
  with no Steiner point, its flips reported in order; a coplanar quad is not flipped; a flip whose new edge already
  exists is refused; a surface with nothing to flip returns an empty `flips` and its boundary unchanged); `recover.rs` (five-point bipyramid whose apex edge is
  missing gets it by one 2-3 flip; a box's 8 corners with fixed faces have all 18 edges after; a triangle crossed by one
  tet edge is recovered by a 3-2); `flip.rs` (2-3 on a bipyramid then 3-2 undoes it; 4-4 on an octahedron; 4-4 with two
  ghost tets on the cube; `is_closed()` and every ghost facet `Negative` after each).
- Property: none new; the Delaunay generators of E4-06 cover the store.
- Metamorphic: none.
- Oracle: O2 `property` (the bar: boundary facets equal the surface's per tag, no Steiner point); O3 `property`
  (triplet and Cooke solids: the boundary equals the surface with the reported flips replayed in order, then the
  reported Steiner points, closed form in the test; a point on a protected tag only when no unprotected split was left, ADR-0038); Schönhardt's twisted
  prism with one tag per triangle and every tag protected recovers with one Steiner point on a diagonal, by Si's splitting rules (step 6.1),
  reported with its tag (closed form, Cheng, Dey and Shewchuk ch. 5); the same prism with single-tag side quads and every tag protected is
  pre-flipped at step 1 and recovers with no Steiner point; a constructed surface whose one unprotected segment no flip recovers
  gets one Steiner point on it. Per-patch replay (ADR-0040): O3's replay compares the boundary per patch (outline after
  the replayed segment splits, plane, tag, area), and each Steiner point lies on exactly one current segment within
  `COINCIDENT`, at the split point of step 6.1 (the replay recomputes it from the formula and compares within
  `COINCIDENT`); Cooke solid 2 recovers (acceptance, [#1321]). Cooke solid 4 is in O3 with no exception: it recovers at
  every chord setting of the frozen surfaces (`fixtures/repro/cooke4-*.txt`), and the recovery test takes it back
  (ADR-0052's way back, [#2635]; plan [#2746]; closes [#2647]).
- Unit, ADR-0056 (plan [#2746]): a patch's membership is carried (`patch.rs`: a fan quad on a plane such as
  3x + 5y + 7z = 105 stays one patch over 199 splits, [#1720]); `represent` winds from the outline (`recover.rs`: a
  two-triangle patch with a fold, in a store whose witness sees the facets from opposite sides); a patch with one
  vertex one ulp off its plane recovers as one facet (`cavity.rs`).
- Unit, step 6.0 (`patch.rs`, [#1694]): a box (6 patches, 12 segments); a fan 16-gon slab (one patch per cap, the rim
  its outline); an ulp-off tilted pair (two patches); an annulus (one patch, two loops).
- Unit, step 6.1 (`segment.rs`, [#1695]): the fan 16-gon slab (every segment an edge, 0 rim points); Schönhardt's prism
  (one point on a segment); the acute test (an angle just under and just over 60 degrees); a Rule 1, a Rule 2 and a Rule 3 split in closed form (Si's Fig. 9; Rule 3 after Rule 2's rejection); `disc-fan-N128`'s rim point count in release.
- Unit, step 6.2 (`cavity.rs`, [#1696]): a square patch recovered as one facet with no point; a constructed cavity whose
  half-cavities overlap, recovered by the gift-wrap fallback; CR [#3210]: a store diagonal across the missing region
  brings its tets into the cavity, a missing region the cavity never reaches stays the store's, a convex half
  gift-wrap cannot close is coned (NIST stc_10 `brep:237`'s cavity), a half with no tetrahedralization takes the tets
  around its reflex edge (ftc_08 ap242-e2 `brep:224`'s), a dented tet's reflex edges and closedness, and the local
  scans (`crossed_from`, `represent_near`) equal the scans of every tet.
- Unit, step 6.2 (5) (`split.rs`, CR [#3294]): a refused patch's split subsegments are those a node strictly
  encroaches, in closed form (a node on the diametral sphere does not); one facet round on a tetrahedron. Integration
  (`tests/facet_split.rs`): NIST stc_08 ap242-e3 cut to `brep:264`'s neighborhood, its surface under #3294's direction
  F (`fixtures/repro/stc08-e3-cut264-19.3.txt`), refused at the strip without the facet rounds, recovers with them.
  For CR [#3380]: a square pyramid's base split inside at its circumcentre, the lookup by the known nodes, and NIST ctc_03
  rc's thin wall (`fixtures/repro/ctc03-rc-cut138-29.7.txt`), which recovers with points inside its patch. For CR [#3689]: two
  patches that share the known nodes are told apart by the refused one's plane, and without that plane the refusal stands.
- Unit, steps 6.2 (6) and 6.3 (`recover.rs`, CR [#3443]): ftc_07 ap242-e2's nine tets, whose refill takes out a finished patch,
  which is there at the end; a segment a refill takes out is recovered again; a flat tet of patch nodes is read on one side
  only; a patch read with a hole, and one that crosses another triangle, are `UnrecoverableFacet` by name.
- Checkers run: `VolumeMesh::validate` on every result; the boundary tag-map comparison above, in
  `tests/recovery.rs`.
- Corpus impact: none.

## Decisions for approval

1. **The Steiner policy** (amended by ADR-0038, then ADR-0040): none inside the volume or a patch; on a segment only,
   by Si's reference-point rule (step 6.1), unprotected segments first, a protected segment only as the last resort.
   Each coplanar patch is one facet, recovered with no Steiner point (step 6.2). Alternatives: keep every edge a
   constraint (rejected on the study: eight CRs), interior points near a patch or George et al.'s partition (keep the
   input triangles; uncosted), ADR-0040.
2. **`protected` is a tag list** (`&[&str]`), not a predicate and not an `opt:` prefix match: the crate knows no optics
   (ADR-0014), and the error and the docs name the tags from data.
3. **Located split, not `insert`**, so recovered facets survive; flips and the split live beside `Triangulation`, which
   is unchanged ([#1280] stays deferred).
4. **The flip bound** `8 * k + 32` per item (and per cavity round in step 6.2) and `4 * triangles` Steiner points per call: generous, finite, and a cycle
   is a work-item bug the triplet test finds.
5. **Region `"solid"`**, one region; a void shell is `InvalidSurface` ([#1122]).
6. **The debug hook is an assertion**, as E4-06, not a `TetError` variant.

## Out of scope

- Refinement, sizing, sliver removal, Tet10, min dihedral (E4-08 onward); the corpus and scoreboard.
- Cross-solid conformity (mirroring a Steiner point onto the neighbouring solid): row "Volume mesher".
- Projecting a Steiner point onto the B-rep: E4-10.
- Steiner points inside the volume; a void (inner shell); multiple solids in one call.
- A `Mesher` implementation, a `rumi` tool, an MCP tool, a `rumi-jobs` run.
- A new predicate; making a tilted flat face coplanar.

[#1122]: https://github.com/ELEOptics/rumi/issues/1122
[#1226]: https://github.com/ELEOptics/rumi/issues/1226
[#1280]: https://github.com/ELEOptics/rumi/issues/1280
[#1294]: https://github.com/ELEOptics/rumi/issues/1294
[#1310]: https://github.com/ELEOptics/rumi/issues/1310
[#1311]: https://github.com/ELEOptics/rumi/issues/1311
[#1312]: https://github.com/ELEOptics/rumi/issues/1312
[#1317]: https://github.com/ELEOptics/rumi/issues/1317
[#1319]: https://github.com/ELEOptics/rumi/issues/1319
[#1324]: https://github.com/ELEOptics/rumi/issues/1324
[#1413]: https://github.com/ELEOptics/rumi/issues/1413
[#1414]: https://github.com/ELEOptics/rumi/issues/1414
[#1416]: https://github.com/ELEOptics/rumi/issues/1416
[#1419]: https://github.com/ELEOptics/rumi/issues/1419
[#1422]: https://github.com/ELEOptics/rumi/issues/1422
[#1425]: https://github.com/ELEOptics/rumi/issues/1425
[#1442]: https://github.com/ELEOptics/rumi/issues/1442
[#1443]: https://github.com/ELEOptics/rumi/issues/1443
[#1444]: https://github.com/ELEOptics/rumi/issues/1444
[#1446]: https://github.com/ELEOptics/rumi/issues/1446
[#1482]: https://github.com/ELEOptics/rumi/issues/1482
[#1483]: https://github.com/ELEOptics/rumi/issues/1483
[#1485]: https://github.com/ELEOptics/rumi/issues/1485
[#1537]: https://github.com/ELEOptics/rumi/issues/1537
[#1538]: https://github.com/ELEOptics/rumi/issues/1538
[#1539]: https://github.com/ELEOptics/rumi/issues/1539
[#1486]: https://github.com/ELEOptics/rumi/issues/1486
[#1543]: https://github.com/ELEOptics/rumi/issues/1543
[#1544]: https://github.com/ELEOptics/rumi/issues/1544
[#1545]: https://github.com/ELEOptics/rumi/issues/1545
[#1547]: https://github.com/ELEOptics/rumi/issues/1547
[#1685]: https://github.com/ELEOptics/rumi/issues/1685
[#1688]: https://github.com/ELEOptics/rumi/issues/1688
[#1691]: https://github.com/ELEOptics/rumi/issues/1691
[#1692]: https://github.com/ELEOptics/rumi/issues/1692
[#1694]: https://github.com/ELEOptics/rumi/issues/1694
[#1695]: https://github.com/ELEOptics/rumi/issues/1695
[#1696]: https://github.com/ELEOptics/rumi/issues/1696
[#1321]: https://github.com/ELEOptics/rumi/issues/1321
[#2635]: https://github.com/ELEOptics/rumi/issues/2635
[#2647]: https://github.com/ELEOptics/rumi/issues/2647
[#2696]: https://github.com/ELEOptics/rumi/issues/2696
[#2746]: https://github.com/ELEOptics/rumi/issues/2746
[#2750]: https://github.com/ELEOptics/rumi/issues/2750
[#2766]: https://github.com/ELEOptics/rumi/issues/2766
[#3166]: https://github.com/ELEOptics/rumi/issues/3166
[#3185]: https://github.com/ELEOptics/rumi/issues/3185
[#3210]: https://github.com/ELEOptics/rumi/issues/3210
[#1720]: https://github.com/ELEOptics/rumi/issues/1720
[#3223]: https://github.com/ELEOptics/rumi/issues/3223
[#3294]: https://github.com/ELEOptics/rumi/issues/3294
[#3342]: https://github.com/ELEOptics/rumi/issues/3342
[#3443]: https://github.com/ELEOptics/rumi/issues/3443
[#3689]: https://github.com/ELEOptics/rumi/issues/3689
[#3380]: https://github.com/ELEOptics/rumi/issues/3380
[#3679]: https://github.com/ELEOptics/rumi/issues/3679
