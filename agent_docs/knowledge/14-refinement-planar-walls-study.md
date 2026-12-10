# Refinement on planar walls: the study (#2157)

Last verified: 2026-11-18. Sources: the issue comments and the Change log of
`agent_docs/plans/1772-delaunay-refinement.md`. Later study items (#2218, #2219, #2220) append their sections.

## Study question

How should `refine` represent walls whose nodes are coplanar only to rounding, so that a node of a
subfacet's own patch never causes a split? Spec E4-08 step 1 assumes "a patch is exactly coplanar".
#2122 measured 0 of 4488 encroachers exactly coplanar, and all 4488 were nodes of the subfacet's own patch.

## Ledger: M2's measurements and refuted fixes

One row per item. "Rules out" is what no later item should propose again without new evidence.
Prism means `hex_prism_refines` (exact) and `sincos_hex_prism_refines`, release, `--include-ignored`;
both end `NodeCap { nodes: 2001, max_nodes: 2000 }` unless a row says otherwise.

| Item | Measured or tried | Result | Rules out |
| -- | -- | -- | -- |
| [#2072] (CR #2030) | What triggered each split of edge x=10, y=0 on both prisms | Splits of that edge: 125 exact, 126 sin/cos. Rejected facet circumcentre: 113 and 111. `split_crossed`: 12 and 15. An existing node encroaching: 0 and 0. Deepest chain 8 and 9 halvings in a row, 7.8e-2 to 6.1e-4 mm. Scratch cap 6000: about 3900 nodes, 411 splits on the edge, pieces down to 2.4e-6 mm, still growing. Only that edge was instrumented | The corner-edge cascade is Shewchuk's facet-circumcentre cascade, not node encroachment. Raising the cap (CR #1964 C) is no fix. #1968's in-plane flips do not stop it (they still fix the `locate` cycle). Fix taken: the ratio of #2075 |
| [#2104] (CR #2102) | Why Steiner points cluster on the side faces | 1688 boundary Steiner points: 1636 side, 33 bottom, 19 top; none on a subsegment. 1582 (94%) from `take_facet`, about 106 from a refused tet circumcentre. 1576 side splits with a recorded apex: all coplanar with the subfacet (height over circumradius at most 3.6e-11, median 2e-15), 1564 wall nodes, 990 the opposite vertex of an edge-adjacent wall triangle, median 15 nodes old, median margin 53% of r². Plane drift at most 1.1e-15 mm. Wall edges under 0.01 mm: 0 at step 200, 18 at 500, 121 at 1200 (shortest 5.07e-5 mm). The sin/cos prism ended `InvalidSurface` (bad interior tet [2, 8, 9, 13]) after 2 boundary splits | Plane drift (#1961) and off-plane circumcentres as the side-face cause. Subsegment splits as the cause. The "in-plane Delaunay by flipping, then recheck" fix was proposed, not tested (see #2122) |
| [#2110] (CR #2109) | Bounded 900 s run of `refine` on `triplet_barrel` (1 mm, cap 34688), profile, and Cooke Lens 1 alone | Not a livelock. Nodes: 2473 at 5 s, 5311 at 60 s, 11693 at about 590 s, 13588 at 900 s, against Gmsh's 8672. 116k iterations, 77.5k tets, 201k tet-queue entries. `take_tet` 9410 calls: 3736 inserted, 3989 `Walled::Refused`. About 8.3k of about 12k new nodes from boundary splits. `insert_on_walls` about 55% of samples, `Complex::subsegments` about 20%. Lens 1 alone: `NodeCap { nodes: 5329, max_nodes: 5328 }` after 17 s release, 312 s debug; no `orient3d` panic (#1787's prediction did not happen) | A livelock or cycle in `refine` on the barrel. A wall-clock cap (hides the defect). #1787's predicted `orient3d` panic |
| [#2116] | Fix: `insert_on_walls` finds its tets by adjacency and tests walls against a kept set; `Driver` keeps the subsegment set incrementally. Output unchanged | Nodes at 30 s: 8402 (was 4133); at 60 s: 8808 (was 5311); at 600 s: 14319; at 900 s: 16489 (was 13588). Passes Gmsh's 8672 at about 40 s, still growing at about 8 nodes/s late | Per-attempt cost as the barrel's blocker: after the fix it still does not end. The cascade is what remains. Whole-mesh scans still left in `flatten`'s `interior_edges`, `split_at`'s tet scan and the patch lookups |
| [#2119] (CR, option c) | Proposal, not a measurement: #2113 (flip a coplanar encroacher, not split it) cannot be built as scoped | `recover` snaps every wall node exactly onto its plane and flattens each patch, so an encroacher can only be a rounding-flat sliver. On a convex hull wall the ring around the diagonal is two ghosts and one finite tet. Pyramid fixture: `flatten` made 0 flips and the subfacet was split anyway. On a concave wall (pocket floor) the ring held 6 tets and `swap_edge` could not shorten it | An exactly coplanar fixture for the encroachers. Option (a) (widen #2113 to a hull flip) without a measurement. The CR recorded the hull fold that CR #2134 then proposed |
| [#2122] (CR #2119, c) | Classify each `take_facet` encroacher on the exact prism; replay `flatten_edge` on the wall pairs | `take_facet` took 4486 subfacets with 4488 encroachers; 1534 takes inserted a point, max relative height 3.59e-11. `orient3d == Zero`: 0 of 4488. All 4488 are nodes of the subfacet's own patch. No wall on an edge of the subfacet through the apex: 570 (of 1534 split), 1744 (of 4488). Wall pair with a diagonal: 964, all convex hull edges, 913 with a ring of 3 tets (sliver plus two ghosts). `flatten_edge` on the 964: flipped 0; 305 refused by `insphere` against a rounding-flat `off` node (Negative, but Positive against the farthest node); 562 refused as right, `swap_edge` has no ring-3 branch; about 31 refused in `flip_diagonal`; 56 not tried (duplicate triangle gives the edge 4 users); 9 not inside either way. A global `flatten` on 556 sampled subfacets: 0 flips in 533, 1 in 23; all still encroached. Sin/cos prism: `InvalidSurface` at 0.00 s, never reaches an encroached subfacet | The spec E4-08 step 1 premise (an exactly coplanar patch). #2113 as scoped (flips nothing). A diagonal flip for the 570 with no wall pair. The `off` node taken as the first nonzero `orient3d` (confirmed defect: disagrees with the far node on 305 of 964). The reasons of the sin/cos prism's ignore (stale) |
| [#2141] (CR #2144, A) | Find the first step that writes a reversed or folded patch triangle on the exact prism | The first fold is written by `flatten_edge`'s `flip_diagonal`, not by `insert_on_walls`, `split_at`, a `subdivide.rs` split or `committed`. Node 63 (degree 3, patch "side") has fan `[63,37,61]`, `[63,60,37]`, `[63,61,60]`; flipping edge 60-63 to 37-61 writes `[61,63,37]`, a reversed copy of `[63,37,61]` (dot -2.83e2). Area·N of (d,e,b), (e,d,c), (b,e,c): -634.77, -341.97, -283.03; sum -1259.77. e is inside (d,b,c); quad reflex at e; `orient3d` and `insphere` both pass, so `swap_edge` accepts. At nodes 395, 1034, 1595..1620 a triangle has non-positive area·N at `committed` entry, before `flatten`, from `insert` or `split_at` (not diagnosed). The earlier worker's convexity-guard fixtures were never red: the 3D flip already refused | A fold written before `flatten` as the first fold. Inline `restore.rs` fixtures for the reflex flip (about 40k randomised fans never go red; `recover` splits non-coplanar fans) |
| [#2154] (CR #2155) | Fix: `flatten_edge` flips d-e to b-c only if the quad (d, b, e, c) is strictly convex, by exact `orient3d`; test in `refine.rs` | Red: `a_flatten_flip_never_duplicates_a_patch_triangle_on_the_exact_hex_prism` failed with a duplicate triangle (31 against 32). Green after the guard. Prism rerun: node 63's reflex flip gone; one non-positive triangle left at `committed` entry, side `[788, 777, 775]`, 1212 events from node 788 on, written by `insert` or `split_at` of node 788; run still ends `NodeCap` 2001/2000. Duplicate keys past 100 nodes ([287,361], [369,370], [411,431]) seen by CR #2155's worker not rechecked | The reflex flip as the cause of the duplicate triangle (fixed, but the prism still caps). It does not stop the cascade. A fold from `insert` or `split_at` remains |
| [#2156] (CR, rejected on #2157) | Proposal from #2113's worker: CR #2134 item 2's ring-3 hull branch of `swap_edge` (3-2 flip of the sliver and its two ghosts) | The flip cannot be built without folding the convex hull: swapping to b-c leaves the hull folded by the sliver's height on every such pair. `remove_edge` with link `{b, c, INFINITE}` is always refused by `flip.rs::replace` through `hull_stays_convex`; pinned by `edge_removal_of_a_hull_edge_is_refused` and `edge_removal_of_a_convex_hull_edge_is_refused_and_leaves_the_store`. With `hull_stays_convex` disabled, 4 tests failed, and `hex_prism_refines` panics at `locate.rs:22` (a folded hull breaks point location). The largest-\|orient3d\| `off` pick works. The user rejected the CR ("reject d, with a study before any further fix") | The ring-3 hull flip, and any waiver of `hull_stays_convex` (a fold of the E4-07 step 3 hull guarantee). Re-labelling wall triangles in the patch only (option c; breaks the constrained check). Bounded hull fold (option b) as a first move. Taking the prisms out of M2 stands as the user's answer: they left M2 and #1878 is on the roadmap as E4-15. No new fix on the encroachment rule, the in-plane flips or the restoring step until the study's CR is decided |

[#2072]: https://github.com/ELEOptics/rumi/issues/2072
[#2104]: https://github.com/ELEOptics/rumi/issues/2104
[#2110]: https://github.com/ELEOptics/rumi/issues/2110
[#2116]: https://github.com/ELEOptics/rumi/issues/2116
[#2119]: https://github.com/ELEOptics/rumi/issues/2119
[#2122]: https://github.com/ELEOptics/rumi/issues/2122
[#2141]: https://github.com/ELEOptics/rumi/issues/2141
[#2154]: https://github.com/ELEOptics/rumi/issues/2154
[#2156]: https://github.com/ELEOptics/rumi/issues/2156

## Literature: coplanar facet vertices, hull facets, separate facet triangulations (#2218)

Last verified: 2026-11-18. Papers and lecture notes only (ADR-0002); no code was read. Item 2 of the study; it answers
three questions before the probes (#2219, #2220), so candidate (iv) of #2157 and the own-patch rule are weighed against
the termination argument that spec E4-08 rests on. Every claim below cites a source. "Not covered" marks what no source
says. "Inference" marks a step I derived, not one a source states.

### Sources and what was read

- **S98**: Shewchuk (1998), "Tetrahedral Mesh Generation by Delaunay Refinement", read in full from the author's page
  (`people.eecs.berkeley.edu/~jrs/papers/delref3d.pdf`). Cited by section: 4 PLCs, 5 orthogonal projections, 6 the
  algorithm, 7 termination and grading, 9 conclusions. The PDF carries no proceedings page numbers.
- **LN**: Shewchuk, *Lecture Notes on Delaunay Mesh Generation* (5 Feb 2012 edition of his 1997 thesis;
  `people.eecs.berkeley.edu/~jrs/meshpapers/delnotes.pdf`), ch. 7, the author's longer text of the same algorithm.
  Cited by section and printed page.
- **CDS**: Cheng, Dey, Shewchuk, *Delaunay Mesh Generation* (2012). **Chapter 8 was not read**: the author's page serves
  only chapters 1, 2, 9, 13 and the contents, and the book is not in the repo. The contents give 8.1 "A tetrahedral
  Delaunay refinement algorithm" (p. 171), 8.2 implementation and running time (p. 175), 8.3 proof of termination and
  good grading (p. 177), 8.5 constrained Delaunay tetrahedral refinement (p. 184). Ch. 8's content below is LN ch. 7
  (the same algorithm, called DelTetPLC in the book) plus what ch. 9 says about ch. 8 (Definition 9.3, p. 195, and the
  intro of ch. 9). Ch. 8 itself is unverified; read it before relying on a detail that only it could carry (its
  Definition 8.2, its implementation notes in 8.2).

### Q1. Facet vertices coplanar with a subfacet

1. **A coplanar vertex does not encroach a subfacet, by definition.** "A subfacet is encroached if a non-coplanar vertex
   lies inside or on its equatorial sphere" (S98 section 6, second rule; LN section 7.2.1, p. 106). So a vertex of the
   subfacet's own facet, lying in its plane, is not an encroacher in the first source. CDS states it differently:
   Definition 9.3 (p. 195) counts a vertex as an encroacher by power distance "unless v lies on aff h and the power
   distance is zero", and says the exception is "analogous to the exception for cocircular vertices in Definition 8.2".
   Here a vertex in the plane can encroach when strictly inside; only the cocircular case is exempt.
2. **Why the two agree: the facet's own triangulation is Delaunay.** The sphere meets the plane in the circumcircle
   (inference, plain geometry). A subfacet is a triangle of the facet's 2D Delaunay triangulation, so its circumcircle
   holds no vertex of the facet: "f is a Delaunay subfacet of F, its circumcircle (in the plane containing F) encloses no
   vertex of F" (S98 section 6, proof of Lemma 1; LN p. 112, proof of Lemma 46). CDS Definition 9.3 defines subpolygons
   as the triangles of the 2D Steiner triangulation Del(S ∩ h) "whether they appear in Del S or not" (p. 195). So an
   own-facet vertex never encroaches provided the facet's triangulation is Delaunay in the facet plane and the vertex is
   in that plane.
3. **Vertices coplanar with a facet but outside it are ignored by the facet.** "Each facet triangulation can safely
   ignore vertices that lie outside the facet (coplanar though they may be)", because facets are segment-bounded and
   segments are recovered first (S98 section 6; LN p. 109). Such a vertex can still encroach a subsegment of the facet
   (S98 section 6, Lemma 1 and Figure 8: a vertex whose projection falls outside the facet encroaches a boundary
   subsegment).
4. **The triangulation is determined by the in-plane vertices only.** "If a facet appears in a Delaunay
   tetrahedralization as a union of faces, then the triangulation of the facet is determined solely by the vertices of
   the tetrahedralization that lie in the plane of the facet. If a vertex lies near a facet, but is not coplanar with
   the facet, it may cause a subfacet to be missing ... but it cannot otherwise affect the shape of the triangulation"
   (S98 section 6; LN p. 109). The proof is that a face of a Delaunay tetrahedron has an empty circumcircle, a
   cross-section of the empty circumsphere (LN p. 109, Figure 7.6).
5. **The termination proof has no case for an own-facet vertex as the encroacher.** For a subfacet circumcenter v, the
   cases are: the parent is an input vertex or a nonincident feature point; the parent is a rejected tetrahedron
   circumcenter; the parent lies on an incident segment (S98 section 7, Lemma 3 and its proof; LN section 7.2.3,
   Lemma 47, p. 117 to 118). The dataflow graph has arcs from tetrahedron circumcenters to subfacet circumcenters and
   to subsegment midpoints, and from subfacet circumcenters to subsegment midpoints; none from a facet vertex to a subfacet
   of its own facet (S98 Figure 12; LN Figure 7.16, p. 119). The projection condition is stated as "no vertex can split
   a subfacet in a facet region incident to a facet region containing that vertex" (LN p. 116) and as "no vertex in the
   interior of one segment or facet can cause the splitting of a subsegment or subfacet in an incident segment or facet,
   except that a vertex in the interior of a facet may encroach upon a subsegment of that facet" (S98 section 7, first
   paragraph). Inference: a subfacet split caused by a vertex of its own facet is a case the proof excludes by the
   "non-coplanar" clause, not one it bounds. The own-patch encroachers of #2122 (all 4488) fall in that gap.
6. **Cocircular vertices are the one in-plane exception the sources name.** When the facet's Delaunay triangulation is
   not unique, the tetrahedralization may hold faces that differ from the independent facet triangulation; "an
   implementation must detect these cases and correct the triangulation so that it matches the tetrahedralization"
   (S98 section 6; LN p. 109 to 110, Figure 7.7). "It is not always possible to force the tetrahedralization to match the
   triangulation" (LN p. 110). LN adds: "if exact arithmetic is not used, nearly-degenerate cases may team up with
   floating-point roundoff error to make this circumstance more common" (LN p. 109).

**Not covered.** Neither source nor CDS ch. 9 says how "coplanar" is decided when vertices are coplanar only to rounding:
no tolerance, no snapping, no rule for a vertex a rounding error off the plane. LN p. 109 is the only remark on roundoff, and
it concerns cocircularity. Whether a near-coplanar own-facet vertex may encroach is therefore not answered by the
literature. Both sources assume exact coplanarity of a facet's vertices (S98 section 4 defines a facet as a planar
surface).

### Q2. Facets on the convex hull of the input

1. **The hull appears only for the exterior tetrahedra.** The first time every segment and facet is represented, "all
   external tetrahedra (lying in the convex hull of the input vertices, but outside the region enclosed by the
   facet-bounded PLC) are removed prior to splitting any skinny tetrahedra", to avoid "overrefinement and failure to
   terminate because of spurious small angles formed between the PLC and its convex hull" (S98 section 6; LN section
   7.2.1, p. 110 to 111, which adds "exterior small angles").
2. **No source treats a hull facet differently.** The facet definition requires only that "tetrahedralized and
   untetrahedralized regions of space must be separated by facets so that ... any triangular face not shared by two
   tetrahedra is a subfacet" (S98 section 6; LN p. 106). A hull facet, with tetrahedra on one side only, fits that
   sentence. The encroachment rule, the Projection Lemma and Lemma 47 carry no hull case.
3. **Not covered.** Whether a hull subfacet missing from the tetrahedralization can be recovered by a flip, how a
   rounding-flat sliver on the hull is handled, and any hull-fold guard like `hull_stays_convex`. CDS ch. 9 has no
   mention of the convex hull (searched the chapter text). CDS ch. 8 was not read. Inference: the sources never
   modify the tetrahedralization of a facet by a flip. They recover it by inserting the circumcenter of the missing
   subfacet (S98 section 6, Figure 7), or, as an improvement, by a conforming CDT with no added vertex (LN p. 110), so
   the ring-3 hull flip of #2156 has no counterpart there.

### Q3. Facet triangulations kept as separate 2D Delaunay triangulations (candidate (iv))

**What the sources prescribe.** "For each facet, it is necessary to maintain a two-dimensional Delaunay triangulation of
its vertices, independently from the tetrahedralization in which we hope its subfacets will eventually appear" (S98
section 6; LN p. 108). A subfacet whose matching face is missing from the tetrahedralization gets its circumcenter
inserted "independently ... into both the facet triangulation and the tetrahedralization"; a subsegment midpoint goes
"into each facet triangulation that contains the subsegment" (S98 section 6, Figure 7; LN p. 109). CDS Definition 9.3
defines subpolygons the same way (p. 195).

**What it costs, as the sources state it.**
- Each vertex on a segment or a facet is inserted into the tetrahedralization and into every 2D triangulation that
  contains it; the algorithm "maintains a list of the vertices on each segment, ready to be called upon when a facet
  triangulation is initially formed" (S98 section 6; LN p. 109).
- Facet edges are not permanent and "are subject to flipping (within the facet) according to the Delaunay criterion"
  (LN p. 106; S98 section 4), so each 2D triangulation needs its own flips.
- The two structures can disagree on cocircular vertices; an implementation must detect and correct it, and the
  tetrahedralization cannot always be forced to match (item 6 of Q1).
- The recovery test is a comparison of each facet triangle against the faces of the tetrahedralization (S98 section 6).
- Running time: S98 section 7 (end) says the implementation runs in constant time per vertex insertion in practice
  and gives no figure for the facet triangulations. CDS 8.2 "Implementation and running time" (p. 175) exists but was
  not read.

**What the termination proof needs from them.** It needs the property, not the data structure:
- The Projection Lemma needs f to be "a subfacet of the Delaunay triangulated facet F" and uses that "the triangulation
  of F is Delaunay" (S98 section 6, Lemma 1 and proof; LN Lemma 46, p. 112 to 113). Lemma 47's incident-segment case uses
  that the shared vertex cannot lie in the equatorial sphere "because the facet F is Delaunay triangulated. (This is true
  even if f does not appear in the tetrahedralization.)" (LN p. 117).
- Lemma 36 (cited at LN p. 107; its proof was not read): with no encroached subsegment, every subfacet circumcenter
  lies in the containing facet. S98 section 6 says the same, "the proof is omitted".
- The factor 1/√2 for a subfacet circumcenter holds only if the algorithm never splits an encroached subfacet that does not
  contain the projection of the encroacher (LN p. 116 to 117; S98 section 7, "Lemma 3").
- The proof is stated for the unconstrained Delaunay variant of the facet recovery: LN p. 110 says a conforming CDT
  "recovering the facets without inserting additional vertices" is better in practice, but "for the purposes of analysis"
  the variant with unconstrained triangulations is used.

**Not covered.** No source derives the 2D triangulation from the 3D one, or from the faces of the tetrahedralization;
the facet triangulation is always its own object. No source discusses keeping it consistent when the vertices of a facet
are not exactly coplanar (the 2D triangulation would need in-plane coordinates, so projection or a fitted plane is not
discussed). No source gives a cost in memory or time for the second structure.

### Reading for #2157's candidates (inference, not measurement)

- The literature never has the own-patch rule as a separate rule: it follows from the "non-coplanar" clause plus a
  Delaunay facet triangulation. A rule "an own-patch vertex never encroaches" is the definition of S98 section 6 and LN
  p. 106, not an invention. What the literature omits is how the implementation decides own-patch when the nodes are
  coplanar only to rounding.
- Candidate (iv) is the structure the termination proof is stated for (the Projection Lemma and Lemma 47 assume a
  Delaunay-triangulated facet). Its cost is the second triangulation with its flips, the vertex lists and the
  cocircularity mismatch repair. The proof does not need the second structure itself, only a facet triangulation that
  is Delaunay in the plane, whether stored or derived.
- A hull-fold waiver or a hull ring flip has no support in S98, LN or CDS ch. 9; the sources recover facets by insertion
  or by a CDT.

[#2218]: https://github.com/ELEOptics/rumi/issues/2218

## Measurement: the boundary Steiner points on `triplet_barrel` and Cooke Lens 1 (#2219)

Last verified: 2026-11-18. Item 3 of the study (the user on #2157, item 3b). Release build at `fc6eb1e`, with scratch
instrumentation in `refine.rs` and a scratch test, both removed (the tree is unchanged). Each solid as
`refines_at_one_mm` runs it: `recover` with the `opt:` tags protected, `max_edge` 1 mm, cap 34688 (barrel) and 5328
(Lens 1), a 900 s bound. Each boundary point that `committed` takes is classed by where it was placed and by the
encroacher of the item that caused it.

Classes. Origin is the queue item: `facet` (`take_facet`), `seg` (`take_seg`), `tet` (a refused tet circumcentre in
`take_tet`, the "rejected circumcentre"). Site is the rule that placed the point: `facet` (`split_subfacet` at the
circumcentre), `crossed` (`split_crossed`), `seg_for_facet` (a subsegment split to let a facet split through), `seg`
(`take_seg`), `tet_seg` (a subsegment split for a refused tet). The encroacher of a facet is an apex strictly inside its
equatorial ball: `own` if it is a vertex of the subfacet's own patch, `other` if not; `flat` if its height over the
subfacet's plane is under 1e-9 of the circumradius, `off` if not. The encroacher of a subsegment is classed by the same
apex rule against the patches that hold the subsegment (`adjpatch`), other patches (`otherpatch`), and whether the
node is the input's (`input`) or added by `refine` (`new`) and lies on a subsegment (`segnode`).

### Outcomes

| Solid | Ended | Nodes | Boundary Steiner | Time |
| -- | -- | -- | -- | -- |
| Cooke Lens 1 | `NodeCap { nodes: 5329, max_nodes: 5328 }` | 5328 | 4533 (all of the 4533 new nodes) | 13 to 18 s, three runs, identical counts |
| `triplet_barrel` | did not end: stuck inside `locate`, an endless loop | 15940 at the last record (Gmsh: 8672) | 10700 at the last record, about 890 s | killed at about 960 s |

The barrel's hang: the stack in two runs (one sampled after 33 CPU minutes) is `split_facet` -> `split_walls` ->
`split_facet` (depth 1) -> `Complex::split_subfacet` -> `split_at` -> `Triangulation::place` -> `locate`, and `locate`
does not return. It is not the 900 s bound (my deadline is read between queue items and never fired), and it is not
`NodeCap`. #2110 and #2116 saw no hang on this solid (16489 nodes at 900 s after #2116); `#2154`'s flatten guard is the
change since. I did not find out why `locate` cycles here. The rest of the run is deterministic: a 240 s rerun with the
flatness class has the same counts for the classes shared with the 900 s run.

### Lens 1: 4533 boundary points, all `origin=seg`

No facet split and no refused-tet split: 0 of 4533. Every point is a subsegment midpoint placed by `take_seg`, and every
encroacher is a node on a subsegment (`segnode`), none interior.

| Encroacher of the subsegment | Points |
| -- | -- |
| `adjpatch`, added by `refine` | 4170 |
| `adjpatch`, input node | 79 |
| `otherpatch`, added by `refine` | 239 |
| `adjpatch` input and new together | 26 |
| `adjpatch` new and `otherpatch` new together | 12 |
| `adjpatch` input with `otherpatch` (input 1, new 3) | 4 |
| `otherpatch`, input node | 3 |

Tags: `opt:0` 4238, `opt:1` 295. At the cap: 6912 subsegments, shortest 1.03e-6 mm, median 4.3e-2 mm. 1586 patches, 1090
single-triangle. 31956 patch edges, shortest 1.01e-6 mm. Rule split: it is the subsegment-on-subsegment cascade (a
subsegment halved because a midpoint of a neighbouring subsegment of the same edge chain lies inside its diametral
ball), with a facet or a tet in none of it. Why that chain does not stop is not diagnosed (no angle between the edges
was measured).

### `triplet_barrel`: 10700 boundary points at the last record (about 890 s)

759 patches, 0 single-triangle. Tags: `brep:1` 10113, `brep:10` 236, `brep:2` 310, `brep:6` 41.

| Origin | Site | Encroacher | Points |
| -- | -- | -- | -- |
| facet | `facet` | own-patch node | 7591 |
| facet | `facet` | other-patch node | 4 |
| facet | `crossed` | own-patch node | 160 |
| facet | `seg_for_facet` | own-patch node | 14 |
| seg | `seg` | `adjpatch` new, `segnode` | 1598 |
| seg | `seg` | `adjpatch` new with `otherpatch` new | 44 |
| seg | `seg` | `otherpatch` new | 145 |
| seg | `seg` | `otherpatch` input | 5 |
| tet (rejected circumcentre) | `facet`, subfacet not encroached | none | 748 |
| tet | `facet` | own-patch node | 8 |
| tet | `seg_for_facet` | none | 18 |
| tet | `tet_seg` | `adjpatch` new, `segnode` | 31 |
| tet | `tet_seg` | none | 334 |

Own-patch encroachers: 7773 of 10700 (73%): 7591 + 160 + 14 + 8. From the 240 s rerun (10489 nodes, 5249 boundary
points, same first 5249 points of the run), every own-patch facet encroacher was `flat` but 9 (`crossed`, `own/off`):
2223 + 72 + 13 + 8 `flat` against 9 `off`. Other-patch encroachers of a facet: 4 (1 in the rerun). Facet splits caused by
a refused tet circumcentre: 774 (748 + 8 + 18), 7%. Subsegment splits: 1792 from `take_seg`, 365 from tets. Every
facet encroacher, in both reruns, was a node of a multi-triangle patch.

### Answer: is the hex prism's cascade theirs?

- **`triplet_barrel`: yes.** 73% of its boundary points come from `take_facet` with an own-patch node strictly inside
  the equatorial ball, and all but 9 of those nodes sit within 1e-9 of the subfacet's plane (rounding-flat), the
  kind #2104 and #2122 found on the prism (all 4488 own-patch, none exactly coplanar). The patches are multi-triangle
  (759 of 759). It does not end as the prism does (`NodeCap`): it hangs in `locate` at about 16000 nodes, a separate
  defect the prism runs never reached.
- **Cooke Lens 1: no.** It has no facet split at all. Its cascade is subsegments halved by neighbouring subsegment
  nodes, 4533 of 4533, with 1090 single-triangle patches that no rule touched.
- So: partly. The own-patch rounding-flat cascade is the barrel's, not the lens's; the lens's is a different one that
  this item did not diagnose. A fix aimed at the own-patch rule (candidates (iii), (iv)) is scored against the barrel and
  does nothing for Lens 1 as measured here; the 1 mm cap alone (`NodeCap` 5328) is not what stops the lens.

### Not measured

- Why the barrel's `locate` does not return, and whether it comes from a node of the same cascade.
- The barrel past the hang (the 34688 cap was not reached) and the other nine solids of O3 (`triplet_lens*`,
  `cooke_*`).
- The edge angles of Lens 1's cascading chain.
- Whether a facet encroacher on the barrel is a node of a patch that is planar, or a flat piece of a curved patch (flat
  here means 1e-9 of the circumradius over the subfacet's own plane).

[#2219]: https://github.com/ELEOptics/rumi/issues/2219

## Probes: the planar-wall candidates in scratch, and the conclusion (#2220)

Last verified: 2026-11-18. Item 4 of the study (the user on #2157, items 3c and 4). Release build of a scratch copy of the
tree at `3592d1c` (a detached worktree outside the repo; the diff and the test are not committed, the tree's code is
unchanged). One binary, one candidate per `SCRATCH_CAND` value, each run on one input with a 900 s alarm. Inputs and caps
as the ledger: the exact hex prism (`refine` at 5 mm, cap 2000), `triplet_barrel` (1 mm, cap 34688) and Cooke Lens 1
(1 mm, cap 5328), each from `recover` as `refines_at_one_mm` runs it. **The runs shared the machine** (up to 9 processes
on 12 cores), so the barrel's node counts at 900 s are lower bounds on what an idle machine reaches, and a timeout
there does not tell a slow run from a stuck one (I sampled one stack, `ii`, and it was in `refine`'s own loops, not
`locate`). "Ended" means `refine` returned; "last record" is the last `PROGRESS` line (every 500 boundary nodes).

What each probe is:

- **base**: the tree.
- **(i)**: `facet_encroached` ignores an apex that is a node of the subfacet's own patch (a patch-to-node map, rebuilt
  after each boundary split).
- **(ii)**: after each boundary split, a flat tet (`|vol6| < 1e-9 * longest^3`) whose two walls face the outside (a ghost,
  or an exterior tet) and whose two other faces are interior gets its walls moved onto those two other faces (walls,
  `store.tris` and the patch triangles rewritten, winding from the old wall's normal), so it is exterior and `interior()`
  carves it; repeated until none moves. Alone and with (i) it behaved the same on the hex prism (no own-patch encroacher is
  left to skip), so one row.
- **(iii)**: eight corner nodes at 100 times the bounding-box diagonal inserted by the plain Bowyer-Watson `insert` after
  `restore`, so no wall is on the hull. At 10 times the diagonal the corners destroyed 2 walls on Lens 1 (16 at 1x, 4 at
  3x); at 100x, 1000x and 1e5x none. The 8 corner nodes count against the cap.
- **v (added)**: a node of a patch that holds the subsegment never encroaches it (the (i) rule for `seg_encroached`).
  Reason: #2219 found Lens 1's cascade is subsegment-only and its encroachers `adjpatch` (4170 of 4533).
- **u (added, with (ii))**: when a refused tet's subfacets all fail to split, retry them with the facet-to-subsegment ratio
  waived. Reason: (ii) on the hex prism ends on that failure (below).

### Probe table

| Candidate | Hex prism (exact, cap 2000) | `triplet_barrel` (cap 34688, 900 s) | Cooke Lens 1 (cap 5328) |
| -- | -- | -- | -- |
| base | `NodeCap` 2001. Boundary points: 1913 from facets, 50 from refused tets. `flatten` flips: 25 | killed at 900 s, last record 13000 nodes (787 s). #2219's earlier run hung inside `locate` at about 16000 | `NodeCap` 5329, 4533 subsegment splits, 15 s |
| (i) | `NodeCap` 2001. Facet-origin points fall from 1913 to 68; refused-tet points rise from 50 to 1106 | killed at 900 s, last record 22000 (774 s) | `NodeCap` 5329, 4533 subsegment splits, same as base |
| (ii) (and (i)+(ii)) | `InvalidSurface`: "bad interior tet [11, 36, 113, 115] left", at 200 nodes, 0.04 s. 41 slivers moved; 135 boundary points, all from refused tets; 0 from facets | alone: killed at 900 s, last record 28000 (594 s). With (i): killed, last record 28000 (431 s) | `NodeCap` 5329, 4533 subsegment splits, 486 slivers moved, 109 s |
| (iii) | `NodeCap` 2001, 1921 facet-origin points, 43 refused-tet points, 69 s. `flatten` flips: 2738 (base 25) | killed at 900 s, last record 30000 (733 s) | `NodeCap` 5329, 4525 subsegment splits (the box nodes are 8 of the 5329), 23 s |
| (i)+(iii) | `NodeCap` 2001, 82 facet-origin, 1250 refused-tet points | killed at 900 s, last record 29500 (655 s) | `NodeCap`, 4525 subsegment splits |
| v | `NodeCap` 2001, same counts as base | not run alone | `NodeCap` 5329: 2414 subsegment, 316 facet, 215 refused-tet points; 17858 facet splits that made no progress, 92 s |
| (i)+v | `NodeCap` 2001, facet 68 / tet 1106 as (i) | killed at 900 s, last record 31000 (860 s) | `NodeCap`: 2403 subsegment, 284 facet, 212 tet points, 111 s |
| (iv) | not prototyped; costed below | not prototyped | not prototyped |

No candidate ends under the cap on any input except (ii) on the hex prism, which ends with an error. None ends on the
barrel or the lens. On the barrel every candidate got past Gmsh's 8672 nodes by 1.5 to 3.5 times and stopped being
recorded between 22000 and 31000 nodes, before the 34688 cap.

### (ii): the check it breaks

The first check it breaks is `refine`'s own final one, `Driver::finished`: `InvalidSurface { detail: "refinement ended
with the bad interior tet [11, 36, 113, 115] left" }`. With that check bypassed (scratch switch), the carved result
passes `m.validate()` (all of `Check::ALL`), `constrained_delaunay` and `boundary_refines` on the hex prism, with the one
tet left above the size bound (longest edge 5.14 mm against 5). So the moved walls break none of the output checks; they
break termination of the tet queue. The left tet is a refused circumcentre (a tet with three nodes on the top face,
circumcentre beyond the wall): `insert_walled` refuses it with 4 subfacets, `split_facet` returns false for each because
`Refused::Subsegments` has every subsegment shielded by `FACET_SEGMENT_RATIO` (413 of 425 such refusals), and `take_tet`
drops the tet without requeueing it. Base has the same drop (32 on the hex prism) but never reaches the queue's end. Waiving
the ratio for such a tet (u) made 11 of those splits go through and still left a tet (nodes 202, tet [9, 35, 105, 172],
5.04 mm). The sin/cos prism with (i)+(ii): 14 nodes, the same `InvalidSurface` (a bad tet [13, 8, 2, 9]), as the ledger's
#2104 row had without them.

### (iii): does the ring-3 case become an ordinary flip?

Yes, and it does not matter. With the box, `flatten` flipped 2738 times on the hex prism against 25 for base, so the hull
slivers are flipped like any other edge, and the cascade is unchanged: 1921 facet-origin points against 1913. The hull
guard of #2156 was not the cause of the own-patch encroachment; an in-plane Delaunay patch does not stop it. The box
makes the store carry exterior tets, and on Lens 1 the walls survive only if the box is 100 times the input's diagonal.

### Why Lens 1 is outside all of them

Input wall angles, from `input.store.tris` after the restoring step:

| Input | Walls | Patches (single-triangle) | Obtuse walls (max angle) | Walls with an angle under 30 / 20 degrees (min) |
| -- | -- | -- | -- | -- |
| hex prism | 20 | 8 (0) | 4 (119.7) | 4 / 0 (30.00) |
| Cooke Lens 1 | 1586 | 1586 (1586) | 569 (163.6) | 595 / 161 (4.89) |
| `triplet_barrel` | 3008 | 759 (0) | 560 (93.0) | 2904 / 2368 (1.73) |

Lens 1's every wall is its own patch, so every edge of its surface is a subsegment, and the surface has triangles of
163 degrees and 4.9 degrees. A subsegment is encroached by the apex of an obtuse neighbour; its split makes new
subsegments with the same kind of neighbour. This is #2219's subsegment cascade (4533 of 4533), and it is a property of the
input surface, not of the wall representation: (i), (ii), (iii) leave the 4533 untouched. The one candidate aimed at it,
v, halves the subsegment splits and moves the work to facets that cannot be split (17858 attempts without progress). The
barrel has a similar spread (1.73 degrees) but multi-triangle patches, which is where (i) helped most (22000 nodes at 774
s against 13000).

### (iv): Shewchuk 1998's separate facet triangulations, costed, not prototyped

From #2218: a 2D Delaunay triangulation per patch in plane coordinates, kept beside the 3D store, with its own flips, the
vertex lists, a comparison of each patch triangle against the store's faces, and a repair for cocircular mismatches. The
termination proof needs the property "each patch is Delaunay in its plane and an own-patch vertex never encroaches", not
the structure. Both halves are already probed: `flatten` keeps the patches Delaunay (iii: 2738 flips) and (i) is the
own-patch rule; (i) moved the hex prism's cascade from facets to refused tets (1913 to 68 and 50 to 1106) and did not end
it, so (iv) would add a second structure to a property that is already enforced, and its measured effect on the three
inputs is bounded by (i) and (iii). An unmeasured claim: with (iv) the facet circumcentre would be taken in the 2D
triangulation, which the hex prism's rectangles would make exact; I did not test it.

### Conclusion

**No design was found.** No candidate ends all three inputs under their caps in scratch: (ii) is the only one that ends
the hex prism, and it ends in `InvalidSurface`; the barrel is not ended by any candidate within 900 s; Lens 1 reaches
`NodeCap` under every candidate because its cascade is the input surface's angles (4533 subsegment splits independent of
every wall rule). This is the study's answer for kill row AB / R6: **recommend `keep gmsh`**. What the study leaves
unmeasured: whether the barrel's timeouts are slow runs or the `locate` hang of #2219 (one sample, `ii`, was in `refine`'s
own loops); the sin/cos prism beyond (i)+(ii); the other nine O3 solids; and whether a surface remesh upstream with a
minimum triangle angle would remove Lens 1's cascade (not tried; nothing in this study measures it).

[#2220]: https://github.com/ELEOptics/rumi/issues/2220

## Frozen boundary: Gmsh's surface with the boundary never split (#2325, plan #2319)

Run 2026-11-21 on Isaacs-MacBook-Pro, `BASE` 36b771d (main after PR #1791's merge and AG's merge), Gmsh 4.15.2, release,
one process per run. Commands (scratch in `agent_docs/plans/2319-frozen-boundary-spike/`): `run.sh gmsh`,
`run.sh surfaces`, `run.sh frozen hex lens1 barrel cooke1`, `run.sh summary`, `run.sh split hex barrel lens1 cooke1`. The
tables are the issue comments' of #2320 to #2324 and #2336, row for row; every count was measured at `BASE`. Papers and
documentation only (ADR-0002); no production code, test or constant changed. Plan:
`agent_docs/plans/2319-frozen-boundary-spike.md`.

### Hypothesis and verdict

Fixed before the run (#2233): with edges and surfaces already at size and well shaped, a volume step that never changes
the boundary ends under the cap. "At size" is the premise on the input's edges and surfaces; the interior's size is
recorded, not required. "Well shaped" holds of the volume too: every tet outside the exception has all dihedrals at
least 15° (the user, 2026-11-21).

**Verdict: go.** On rule v2 with the improvement pass (#2336), all four inputs meet go: the run ends `Ok` under the cap,
the exception holds at most 5% of the tets (the barrel's does only after the pass adds interior tets; below), `validate()` passes with every `Check::ALL` run, no tet outside the exception
is under 15°, and the boundary triangles equal the ones the driver received with no Steiner point. No input fails, so
nothing sets failing inputs apart. What sets the *earlier* failures apart is below (v1 and v2 without the pass).

| Input | Gmsh nodes | Frozen v2+improve nodes (x Gmsh, cap 4x) | Exception | Min dihedral outside the exception (before, after the pass) | Gmsh's own volume min | Wall (refinement, before-measurement and pass) |
| -- | -- | -- | -- | -- | -- | -- |
| hex | 280 | 477 (1.70x) | 0.0% | 0.8° to 24.5° | 15.0° | 5.1 s |
| lens1 | 1963 | 3134 (1.60x) | 0.0% | 0.3° to 25.0° | 13.5° | 39.1 s |
| barrel | 8672 | 8613 (0.99x) | 3.9% (1237 of 31724; before the pass 1237 of 17642, 7.0%) | 0.1° to 21.5° | 11.1° | 60.8 s |
| cooke1 | 1332 | 1431 (1.07x) | 0.0% | 0.3° to 24.9° | 12.8° | 10.2 s |

### What a go means here, and what it does not

- **It means** the run ends valid with the boundary unchanged: Gmsh's surface goes in, the volume comes out, nothing on
  the surface is split, and no tet outside the exception is under 15° (tets with all four vertices on the boundary
  included: 21.5° to 25.1° after the pass).
- **It does not mean the interior is at size.** Nodes grow 1.60x to 1.70x Gmsh's on hex and lens1; barrel (0.99x) and
  cooke1 (1.07x) sit near Gmsh's. The growth is the improvement pass's interior insertion (hex 247 points, lens1 1681,
  barrel 2776, cooke1 595), not the refinement's (0, 10, 149, 0). Without it v2's counts were 0.82x, 0.74x, 0.67x and
  0.63x Gmsh's: the refinement alone leaves a coarse interior.
- **Interior edge length is unbounded above.** Interior edges over the longest boundary edge (max, median, p95): hex
  3.59x, 0.87x, 1.71x; lens1 3.20x, 0.78x, 1.55x; barrel 3.96x, 0.97x, 2.06x; cooke1 2.53x, 0.84x, 1.43x. Over
  `max_edge`: lens1 4.20x, 1.02x, 2.03x; barrel 5.51x, 1.34x, 2.87x. Size is a recorded number, never a test.
- **Wall times** (the table's Wall column) cover the refinement, the before-measurement (which
  includes a full `constrained_delaunay`) and the pass, not the refinement alone: a stricter guard than the plan's.
  The records' "after improvement" seconds, which time the before-measurement and the pass together: hex 5.1, lens1 39.1,
  barrel 53.4, cooke1 10.2.
- **It does not mean the interior is well regularised.** Radius ratio gamma_K (min, mean) after the pass: 0.142 and 0.516
  (hex), 0.113 and 0.518, 0.015 and 0.521 (barrel: the minimum is inside the exception, whose own min dihedral is 1.0°),
  0.130 and 0.549. The share of edges within 1/sqrt2 to sqrt2 of the size field is 13.0%, 70.3%, 65.5% and 72.4%. The hex's tau 0.612 and its 13.0% are against the 5 mm `max_edge` (the size field),
  at which Gmsh's own surface sits at 0.35x to 0.56x; they are not evidence that the hex is badly regularised.
- **`constrained_delaunay` passes before the pass and fails after it, on all four** (recorded, not required: improving
  dihedrals leaves a mesh non-Delaunay).
- **The barrel's exception** is 1236 input-derived tets (Gmsh's barrel surface has 392 exception nodes: acute dihedral
  segments, which `rumi-mesh-surf`'s surface did not) plus one refused tet, all with a boundary face; its needles reach
  1.0°. It is 1237 tets before and after the pass: 7.0% of the refinement's 17642 tets, 3.9% of the 31724 after. It is
  under 5% only because the pass adds interior tets; the 5% bar was set before rule 7. Where this input is not well
  shaped, it is here.
- **A go does not clear #1878** (the split path's overlap on the exact hex prism's own 20-triangle surface), **#2222** (the
  `locate` hang) or **#2234** (the dropped refused tet): the frozen driver runs none of that code, and the hex prism
  here is Gmsh's 456-triangle surface of it.

### Surface table (O1, #2321)

| Input / surface | Nodes | Tris | Min angle | Edges (mm) | recover flips / Steiner | Min angle after `recover` | Differs | Moved | Exception nodes | Gmsh solid nodes / cap | Gmsh min dihedral |
| -- | -- | -- | -- | -- | -- | -- | -- | -- | -- | -- | -- |
| hex / gmsh | 230 | 456 | 44.9° | 1.76 to 2.78 | 0 / 0 | 44.9° | 0 | 0 | 0 | 280 / 1120 | 15.0° |
| hex / rumi-mesh-surf | 12 | 20 | 30.0° | 10.00 to 20.00 | 0 / 0 | 30.0° | 2 | 0 | 0 | | |
| barrel / gmsh | 5688 | 11376 | 33.6° | 0.58 to 1.39 | 0 / 0 | 33.6° | 0 | 0 | 392 | 8672 / 34688 | 11.1° |
| barrel / rumi-mesh-surf | 1504 | 3008 | 1.7° | 0.44 to 21.43 | 0 / 0 | 1.7° | 1292 | 679 | 0 | | |
| lens1 / gmsh | 1443 | 2882 | 34.8° | 0.59 to 1.51 | 0 / 0 | 34.8° | 0 | 0 | 0 | 1963 / 7852 | 13.5° |
| lens1 / rumi-mesh-surf | 4241 | 8478 | 0.0° | 0.01 to 2.59 | 9464 / 0 | 1.5° | 7617 | 158 | 0 | | |
| cooke1 / gmsh | 836 | 1668 | 38.7° | 0.50 to 1.30 | 0 / 0 | 38.7° | 0 | 0 | 0 | 1332 / 5328 | 12.8° |
| cooke1 / rumi-mesh-surf | 804 | 1604 | 4.2° | 0.12 to 5.84 | 5 / 0 | 4.2° | 10 | 0 | 0 | | |

`recover` leaves every Gmsh surface as it is (0 flips, 0 Steiner points, 0 changed triangles; smallest angle 33.6° or
more), and every Gmsh surface passes `Check::SURFACE`. `restore` flipped once on lens1 (two triangles differ from Gmsh's);
the boundary check (triangles equal the driver's, tag by tag, no Steiner point) holds on all four runs. The
`rumi-mesh-surf` rows are the comparison: smallest angles of 0.0° to 4.2° and edges from 0.01 to 21.43 mm against Gmsh's
33.6° and a 0.5 to 2.8 mm band. Lens1's 9464 flips on 8478 triangles is `recover`'s count as reported, not investigated; `recover` lifts its smallest angle from 0.0° to 1.5° (rumi-mesh-surf), still far under Gmsh's 34.8°.

### Frozen runs (O2, #2323, #2336), v1, v2 and v2 with the improvement pass

| Input | Rule | Nodes (x Gmsh) | Exception | Min dihedral | Go |
| -- | -- | -- | -- | -- | -- |
| hex | v1 (size on) | 280 (1.00x) | 0.0% | 2.0° | met the earlier go |
| hex | v2 | 230 (0.82x) | 0.0% | 0.8° | met the earlier go |
| hex | v2+improve | 477 (1.70x) | 0.0% | 24.5° | meets |
| lens1 | v1 (size on) | 6450 (3.29x) | 18.3% (6662 of 36383) | 0.1° | fails: exception over 5% |
| lens1 | v2 | 1453 (0.74x) | 0.0% | 0.3° | met the earlier go |
| lens1 | v2+improve | 3134 (1.60x) | 0.0% | 25.0° | meets |
| barrel | v2 | 5837 (0.67x) | 7.0% (1237 of 17642) | 0.1° | fails: exception over 5% |
| barrel | v2+improve | 8613 (0.99x) | 3.9% | 21.5° outside the exception | meets |
| cooke1 | v2 | 836 (0.63x) | 0.0% | 0.3° | met the earlier go |
| cooke1 | v2+improve | 1431 (1.07x) | 0.0% | 24.9° | meets |

v1 and v2 were judged on the earlier go (`constrained_delaunay` required, no dihedral bar) and stand as built; none of
them clears 15°: the v2 minimum dihedrals are 0.1° to 0.8° against Gmsh's 11.1° to 15.0°, which is why the plan gained
the 15° bar and the improvement pass.

**The size cause of lens 1's v1 exception.** All 6662 exception tets were size only (0 radius-edge), and 97.6% of them
touched the frozen boundary (1343 with a boundary face, 5161 with a boundary node only, 158 with neither). The boundary's
own edges reach 1.51 mm at a 1 mm target, so a tet on such an edge fails the interior-edge bound for a reason no
interior point can remove. The size bound, not the boundary, made that exception; rule v2 dropped it.

**The barrel under v2** has 1237 exception tets, 1236 of them input-derived: the acute dihedral segments of Gmsh's
surface (392 nodes), each tet with a boundary face. That is a property of the surface, not of the driver; the improvement
pass leaves the exception untouched and the share falls to 3.9% only because the pass's insertion adds interior tets.

### Split-on runs (O3, #2324): the merged `refine` on the same Gmsh surfaces

A record, never the decision. `git apply --numstat` shows the patch deleted no line of `refine.rs`, and the crate's
targets pass on the patched copy.

| Input | End | Nodes (x Gmsh) | Patch areas | Go |
| -- | -- | -- | -- | -- |
| hex | `Ok`, 0.0 s | 280 (1.00x) | 1.000x | fails: min dihedral outside the exception 2.0° < 15° |
| barrel | killed at 900 s, slow (17988 nodes at 450 s, 29623 at 900 s) | 29623 (3.42x), cap 34688 | 1.000x | not ended |
| lens1 | `NodeCap`, 474.1 s (7521 nodes at 450 s) | 7846 (cap 7852) | 1.000x | `NodeCap` |
| cooke1 | `NodeCap`, 34.7 s | 5317 (cap 5328) | 1.000x | `NodeCap` |

Slow, not hung: the barrel's count rose from 17988 to 29623 between 450 s and 900 s, so the run was still growing when
killed, as the 2026-11-18 study's barrel was (16489 nodes at 900 s). A hung run is one whose count stands still; none was
seen, so #2222's `locate` hang did not recur on Gmsh's surface. No #1878-style overlap shows as an area change on the
hex prism (area is only a rough overlap check). On a good surface the split path still ends under the cap on one input
of four and that run (hex) fails the 15° bar; the other three end in the cap or the kill. No split-on run met go's
thresholds. The record does not say `refine`'s split path is sound: it says the path does not end on Gmsh's surfaces of
lens1, cooke1 and the barrel either, where the input surface has no small angle to cascade from.

### Reading for `Volume-mesher`

- A volume mesher that never touches a good surface ends valid with shape in hand on all four inputs. The surface source
  is what moved the result: `rumi-mesh-surf`'s surfaces (smallest angle 0.0° to 4.2°) are the earlier study's cascade;
  Gmsh's (33.6° and up) are not.
- **The user's direction (2026-11-21):** shape and geometry fit first, size a soft target. Not a hard edge cap or an
  arbitrary size multiple (v1's cap made lens 1's exception, and a slack factor would be a constant fitted to one input):
  a continuous penalty on departure from the size field, as in the GRUMMP user guide's treatment (documentation only).
  This spike measured no penalty function: it records size and thresholds none.
- Rule 7's multi-face removal beyond the 2-3 flip was not built: the pass has 2-3 flips and edge removal for rings of 3
  to 7, and the numbers here are those of that narrower pass.
- The improvement pass (smoothing, edge removal N to 2N-4 for N up to 7, 2-3 and 3-2 flips, interior insertion) is what
  cleared 15°. Ollivier-Gooch's 3D results with the boundary fixed put the overall minimum dihedral at 3.8° to 10°
  because tets with four boundary vertices are immune to smoothing; here those tets clear 21.5° to 25.1° because edge
  removal and insertion reach them.

### What stays unrun

The sin/cos prism and the other nine O3 solids; a frozen run on `rumi-mesh-surf`'s own surface; the angle-limit run on
`rumi-mesh-surf` (cut, 2026-11-20); a size-on run on the barrel or cooke1; a split-on run with the worst tet first (cut);
any continuous size penalty; a frozen run with the exception's needles improved; the barrel's exception at a coarser
Gmsh size; the MacMinis' 900 s (every wall time here is this Mac's; the frozen runs took 5 to 61 s, so none came near the
kill); Gmsh's `opt:`-style tag protection (Gmsh's surface tags are entity numbers, so no `recover` tag is protected).
Gmsh's volume minimum dihedral is over all its tets; ours is outside the exception, so the two minima are not the same
measure.

### Images (the frozen result, coloured by `exception`)

Drawn with `tools/render/render.py <input>-frozen.vtk <input>-frozen.png --cell exception` from the v2+improve run; a
volume mesh shows its exterior faces, so a coloured patch is an exception tet with a boundary face. No run was killed, so
no kill record stands in for an image.

| Input | Image |
| -- | -- |
| hex | `agent_docs/plans/2319-frozen-boundary-spike/hex-frozen.png` |
| lens1 | `agent_docs/plans/2319-frozen-boundary-spike/lens1-frozen.png` |
| barrel | `agent_docs/plans/2319-frozen-boundary-spike/barrel-frozen.png` |
| cooke1 | `agent_docs/plans/2319-frozen-boundary-spike/cooke1-frozen.png` |

## Frozen boundary on rumi's sized surfaces (#2362, plan #2351, O3)

Run 2026-11-24 on Isaacs-MacBook-Pro, `BASE` d162759 (M2's last code commit is 5f44ca9; d162759 adds plan-log commits only),
Gmsh 4.15.2, release, one process per input: `agent_docs/plans/2351-surface-source/run.sh d162759 frozen hex barrel lens1 cooke1`
(`frozen.deps` names #2319's `frozen.patch`; `ss_probe.rs` is #2319's `fb_probe.rs` with `rumi_mesh_surf::mesh` sized,
`max_edge` h (5 mm hex, 1 mm the rest), `min_angle` 20°, as the surface source and Gmsh's solid counts hard-coded). The rule
is #2319's v2 with the improvement pass; go is #2319's (ended `Ok`, exception at most 5%, `validate` with every `Check::ALL`,
the boundary unchanged, every tet outside the exception at least 15°) plus O3's two bars (under 4 × Gmsh's solid nodes, no
refused tet). No test, constant or production code changed.

**Verdict: three of four meet go; barrel does not (the kill row's signal).** Barrel ends `Ok` at 8860 nodes (1.02× Gmsh,
cap 34688) but has an exception of 2296 of 31963 tets (7.18%, over 5%), one tet outside the exception at 12.6° (under 15°) and
6 refused tets.

### Surface table (rumi's sized surface beside Gmsh's)

| Input / surface | Nodes | Tris | Min 3D angle | Worst radius-edge | Edges (mm) | `recover` flips / Steiner |
| -- | -- | -- | -- | -- | -- | -- |
| hex / gmsh | 230 | 456 | 44.9° | 0.708 | 1.76 to 2.78 | 0 / 0 |
| hex / rumi | 62 | 120 | 32.6° | 0.927 | 3.33 to 6.17 | 0 / 0 |
| hex / rumi, spade only | 62 | | 32.64° | 0.93 | | 0 / 0 |
| barrel / gmsh | 5688 | 11376 | 33.6° | 0.903 | 0.58 to 1.39 | 0 / 0 |
| barrel / rumi | 6098 | 12196 | 20.0° | 1.459 | 0.23 to 1.65 | 0 / 0 |
| barrel / rumi, spade only | 6074 | | 10.92° | 2.64 | | 0 / 0 |
| lens1 / gmsh | 1443 | 2882 | 34.8° | 0.877 | 0.59 to 1.51 | 0 / 0 |
| lens1 / rumi | 1348 | 2692 | 26.4° | 1.125 | 0.69 to 1.67 | 0 / 0 |
| lens1 / rumi, spade only | 1356 | | 28.95° | 1.03 | | 0 / 0 |
| cooke1 / gmsh | 836 | 1668 | 38.7° | 0.800 | 0.50 to 1.30 | 0 / 0 |
| cooke1 / rumi | 854 | 1704 | 20.4° | 1.437 | 0.37 to 1.66 | 0 / 0 |
| cooke1 / rumi, spade only | 854 | | 20.37° | 1.44 | | 0 / 0 |

The rumi rows are this run's (`ss_probe.rs`, `Check::SURFACE` passes on all four). Gmsh's rows: nodes, triangles, smallest
angle and edges are the table of #2321 above; the worst radius-edge ratio is new, read from the same MSH files
(`run.sh gmsh` of plan #2319, a Gmsh Python script with Crelle's formula on each triangle's three corners). The spade-only
rows are #2373's and #2376's "limit off, no step-6 rule" readings of plan #2351's M1 spikes (nodes, worst radius-edge and
smallest angle as recorded there; triangle count and edges were not recorded, and they are not the shipped surface: M1's
splitting and chord items and the step-6 rule came after). Rumi's smallest angle is the 20° floor on barrel and cooke1
(Gmsh 33.6° to 38.7°); its worst radius-edge is at most 1.459 against Gmsh's at most 0.903.

### Frozen runs on rumi's surfaces

| Input | Gmsh solid nodes | Nodes (× Gmsh, cap 4×) | Exception | Min dihedral outside the exception | Refused | Restore flips | Wall | Go |
| -- | -- | -- | -- | -- | -- | -- | -- | -- |
| hex | 280 | 68 (0.24×) | 0 of 148 (0.0%) | 28.2° | 0 | 0 | 0.0 s | meets |
| barrel | 8672 | 8860 (1.02×) | 2296 of 31963 (7.18%) | 12.6° (1 tet under 15°) | 6 | 2 | 39.1 s | does not meet |
| lens1 | 1963 | 2369 (1.21×) | 0 of 9281 (0.0%) | 25.0° | 0 | 0 | 13.4 s | meets |
| cooke1 | 1332 | 1412 (1.06×) | 0 of 5372 (0.0%) | 25.0° | 0 | 0 | 5.7 s | meets |

`validate` passes with every `Check::ALL` on all four; the boundary equals the driver's (no Steiner point) on all four;
Gmsh's minimum dihedral (hard-coded from the table above) is 15.0°, 11.1°, 13.5°, 12.8°.

**Barrel.** The exception is 2296 tets: 2290 input-derived (the acute dihedral segments of rumi's barrel surface) and 6
refused, of which 19 are over the radius-edge bound, 2240 are size only and 37 are not bad (worst radius-edge 3.5); 1797
have a boundary face and 499 a boundary node. `restore` flipped 2 triangles (2 differ from rumi's input). Before the
improvement pass: 1459 tets under 15° outside the exception, minimum 0.3°. After it (27.9 s, 5 rounds, 2307 points inserted,
455 by the refinement): 1 tet under 15° outside the exception, minimum 12.6°, with all four vertices on the boundary (2251
such tets, minimum 12.6°; with an interior vertex 27416, minimum 20.2°). The exception's own minimum dihedral is 1.4°.
Interior edges over `max_edge`: max 5.34×, median 1.33×, p95 2.67×. On Gmsh's barrel surface the same driver met go with an
exception of 3.9% (1237 tets, 392 exception nodes, 1 refused) and 21.5° outside it; on rumi's surface the input-derived
exception is nearly twice as large (2290 input-derived tets against 1236). The cause is not traced: the stop condition forbids
tuning, and the surface's acute dihedral segments are the likely place to look.

**Other inputs.** Lens1 (13.4 s) and cooke1 (5.7 s) have no exception; their improvement passes inserted 997 and 542
points (refinement 24 and 16) and lifted the minimum dihedral outside the exception from 0.0° to 25.0° on both. The hex
prism's 62-node surface gives a 68-node volume (0.24× Gmsh's 280): the frozen driver's interior is coarse where the
surface is, as #2319 recorded for the hex.

Records: `$TMPDIR/rumi-fb-out/<input>-{surface,frozen}.txt` of the run.

## Frozen boundary on rumi's sized surfaces, rerun on the fixed head (#2458, plan #2351, O3)

Run 2026-11-25 on Isaacs-MacBook-Pro, `BASE` ec84c22 (after #2456's circumcentre for a bad sized triangle and #2457's
convex rule for an acute dihedral segment), Gmsh 4.15.2, release, one process per input:
`agent_docs/plans/2351-surface-source/run.sh ec84c22 frozen hex barrel lens1 cooke1`. Same `frozen.deps`, same surface source
(`rumi_mesh_surf::mesh` sized, `max_edge` h, `min_angle` 20°) and same driver as #2362's section above, which stays as the
history of the first run. Only the go line changed: it is O3's bars, not #2319's. **Go:** ended `Ok`, under 4 × Gmsh's solid
nodes, no refused tet, `validate` with every `Check::ALL`, the boundary unchanged, and every tet outside the exception at 15° or
more; the exception is recorded by count. There is no share bar; #2319's 5% is context only. No test, constant or production
code changed.

**Verdict: all four meet go.** #2362's barrel failure (6 refused tets, one tet at 12.6° outside the exception) is gone: barrel
has no refused tet and 18.6° is its minimum dihedral outside the exception.

### Surface table (rumi's sized surface beside Gmsh's)

| Input / surface | Nodes | Tris | Min 3D angle | Worst radius-edge | Edges (mm) | `recover` flips / Steiner |
| -- | -- | -- | -- | -- | -- | -- |
| hex / gmsh | 230 | 456 | 44.9° | 0.708 | 1.76 to 2.78 | 0 / 0 |
| hex / rumi | 62 | 120 | 32.6° | 0.927 | 3.33 to 6.17 | 0 / 0 |
| barrel / gmsh | 5688 | 11376 | 33.6° | 0.903 | 0.58 to 1.39 | 0 / 0 |
| barrel / rumi | 6004 | 12008 | 20.8° | 1.410 | 0.37 to 1.66 | 0 / 0 |
| lens1 / gmsh | 1443 | 2882 | 34.8° | 0.877 | 0.59 to 1.51 | 0 / 0 |
| lens1 / rumi | 1348 | 2692 | 26.4° | 1.125 | 0.69 to 1.67 | 0 / 0 |
| cooke1 / gmsh | 836 | 1668 | 38.7° | 0.800 | 0.50 to 1.30 | 0 / 0 |
| cooke1 / rumi | 853 | 1702 | 27.2° | 1.094 | 0.67 to 1.66 | 0 / 0 |

The Gmsh rows are #2362's, unchanged. The rumi rows are this run's (`Check::SURFACE` passes on all four); against #2362's they
move on barrel (6098 to 6004 nodes, worst radius-edge 1.459 to 1.410, edges from 0.23 to 0.37 mm at the short end) and cooke1
(854 to 853 nodes, 20.4° to 27.2°); hex and lens1 are unchanged.

### Frozen runs on rumi's surfaces

| Input | Gmsh solid nodes | Nodes (× Gmsh, cap 4×) | Exception | Min dihedral outside the exception | Refused | Restore flips | Wall | Go |
| -- | -- | -- | -- | -- | -- | -- | -- | -- |
| hex | 280 | 68 (0.24×) | 0 of 148 (0.0%) | 28.2° | 0 | 0 | 0.0 s | meets |
| barrel | 8672 | 8962 (1.03×) | 1509 of 32710 (4.6%) | 18.6° | 0 | 0 | 84.3 s | meets |
| lens1 | 1963 | 2369 (1.21×) | 0 of 9281 (0.0%) | 25.0° | 0 | 0 | 25.1 s | meets |
| cooke1 | 1332 | 1702 (1.28×) | 0 of 7010 (0.0%) | 25.0° | 0 | 0 | 65.3 s | meets |

`validate` passes with every `Check::ALL` on all four; the boundary equals the driver's (no Steiner point) on all four.
Gmsh's minimum dihedral (hard-coded) is 15.0°, 11.1°, 13.5°, 12.8°; this run's overall minimum is 28.2°, 17.9°, 25.0°, 25.0°.
Wall times are on a loaded machine and are not comparable with #2362's.

**Barrel.** The exception is 1509 tets under the convex rule of #2457, all input-derived (0 refused, 0 coincident): 1509 have a
boundary face, none only a boundary node; 1483 are size only and 26 are not bad (worst radius-edge 1.6, none over the bound).
That is 1509 against #2362's 2296 (2290 input-derived), and 4.6% of the tets against 7.18%, under #2319's 5% as context but
with no bar on it. Spec E4-08's Facts "Barrel 360" is the Cooke Barrel on its own surface, another solid, so this count does not replace it.
Before the improvement pass: 1655 tets under 15° outside the exception, minimum 0.2°. After it (65.7 s, 6 rounds, 2652 points
inserted, 306 by the refinement): none under 15° outside the exception, minimum 18.6° (all four vertices on the boundary: 2575
tets, minimum 18.6°; with an interior vertex: 28626 tets, minimum 21.0°). The 12.6° tet of #2362 is not there: the minimum
outside the exception rose from 12.6° to 18.6°. The exception's own minimum dihedral is 17.9°. Interior edges over `max_edge`:
max 5.56×, median 1.31×, p95 2.72×.

**Other inputs.** Hex, lens1 and cooke1 have no exception. Lens1's improvement pass inserted 997 points (refinement 24) and
cooke1's 849 (refinement 0), lifting the minimum dihedral outside the exception from 0.0° to 25.0° on both. Cooke1's node count
rose from 1412 to 1702 (1.06× to 1.28× Gmsh) with #2456's change to its surface, still under the cap.

Records: `$TMPDIR/rumi-fb-out/<input>-{surface,frozen}.txt` of the run.

## Every triplet and Cooke solid in-house, the kill and course checks (#2481, plan #2470, O2, O4)

Run 2026-11-27 on MacMini2, `HEAD` a075bccb, `h` 1.0 mm, one process per STEP, 20° surface minimum angle, the pipeline of
`mesh_solids` (`recover`, `refine_frozen`, `improve`) run per solid by `examples/solids.rs`; every line is `Ok` with every
`Check::ALL` passing. Commands: `cargo run --release -p rumi-mesh-inhouse --example solids -- fixtures/step/triplet.step 1.0`,
the same with `"fixtures/step/Cooke Triplet Barrel Demo.step"`, and, in the dev profile, `cargo run -p rumi-mesh-inhouse
--example solids -- … --only "Lens 1"` (Cooke) and `--only barrel` (triplet). No test, constant or production code changed.
Size share is the share of tet edges within 1/√2 to √2 of h.

| Input / solid | Nodes | Exception | Min dihedral | Outside the exception | Size share | Wall |
| -- | -- | -- | -- | -- | -- | -- |
| triplet / barrel | 9107 | 1509 of 33486 | 17.9° | 18.6° | 0.57 | 73.8 s |
| triplet / lens1 | 2457 | 0 of 9807 | 25.0° | 25.0° | 0.65 | 7.8 s |
| triplet / lens2 | 1435 | 252 of 5661 | **2.5°** | 21.9° | 0.59 | 4.7 s |
| triplet / lens3 | 1673 | 0 of 6871 | 25.0° | 25.0° | 0.68 | 5.2 s |
| Cooke / Lens 1 | 1806 | 0 of 7533 | 25.0° | 25.0° | 0.66 | 5.5 s |
| Cooke / Lens 3 | 1107 | 0 of 4402 | 25.0° | 25.0° | 0.68 | 2.9 s |
| Cooke / Barrel | 8883 | 1163 of 34959 | **1.9°** | 24.3° | 0.57 | 79.4 s |
| Cooke / Lens 2 | 491 | 281 of 1487 | **1.7°** | 23.0° | 0.70 | 0.4 s |
| Cooke / Image Plane | 3901 | 6396 of 11110 | **0.1°** | 0.5° | 0.48 | 4.5 s |

Dev profile: Cooke Lens 1 6.8 s, triplet barrel 122.6 s (the workspace's dev profile is not unoptimised enough to show a
tenfold gap; wall times are on a machine in use).

**Kill check (AK / R6): signalled, for the orchestrator.** R6 is a minimum dihedral above 15° over the whole mesh. Triplet
lens2 is at 2.5° (all 252 exception tets, 21.9° outside it) and Cooke Barrel, which `heal.json` keeps, is at 1.9° (1163
exception tets, 24.3° outside it): both are under 15° after `read`. The plan's kill row ("Triplet lens 2 or lens 3, or a Cooke
solid kept by `heal.json` (Barrel, Lens 3), lands under 15° alone") is met by those two. Cooke Lens 1 and Lens 3 and triplet
lens1, lens3 and barrel are above 15°. Cooke Lens 2 and Image Plane are not kept by `heal.json`; they are under 15° too.

**Course check's counts: the overlay bonded nothing.** `interface::overlay` returned 0 bonds on `triplet.step` at h 1.0, so
the annulus columns (tets with a vertex on an annulus, the overlaid triangles' minimum angle) have no value (`-` in every
line) and the switch signals about them could not be read. Cause, from the surface meshes: the planar faces that should
bond are not exactly coplanar in the file as read. The barrel shoulder `brep:12` has z from 0.92595158776499975 to
0.92595158776500019 and lens1's flat `brep:1` from 0.92595158776499975 to 0.92595158776500008 (the same pair on lens 2
against `brep:8`, lens 3 against `brep:4`: ulp-level spread); `orient3d` is exact, so no pair is coplanar and `overlay`
passes over them without an error. The overlay's tests use exactly coplanar fixtures (`two_slab`).

## Gmsh alone on the failing solids, and what flags their exceptions (#2530, plan #2470, O2, O4, from #2527 ideas 1 and 2)

Run 2026-11-29 on MacMini2, `HEAD` 5bf779ea, `h` 1.0 mm, Gmsh 4.15.2 (`tools/oracle-gmsh` venv, `PATH` first). No test, constant
or production code changed; the new file is `crates/rumi-mesh-inhouse/examples/exception.rs`.

### 1. Gmsh alone

Each solid alone: the STEP is read with `gmsh.merge`, every other volume is removed (`occ.remove(..., recursive=True)`), and the
one left is meshed at `Mesh.MeshSizeMax` 1.0, Tet4, no `heal.json`, no fragment. `Geometry.ToleranceBoolean` is `IMPORT_BOOLEAN`
(0.001) for the triplet and `IMPORT_COOKE` (0.002) for the Cooke. This is the same input the in-house run of #2481 reads (the STEP
as read, no heal). The script is below (kept in `$TMPDIR`, not in the repo; Gmsh stays a subprocess of Python, ADR-0005). Min dihedral
and tets under 15° are computed from the tets' corner coordinates, as `solids.rs` does. "Nodes" are the nodes some tet uses; Gmsh's
node table also holds the nodes of lower-dimension entities, so the Cooke solids' tables are larger (9419 and 3763, "all dims" in the
output), not their volume meshes.

```sh
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
python3 -I $TMPDIR/gmsh-alone/alone.py fixtures/step/triplet.step 1.0 0.001 lens2 lens3 barrel
python3 -I $TMPDIR/gmsh-alone/alone.py "fixtures/step/Cooke Triplet Barrel Demo.step" 1.0 0.002 Barrel "Lens 3"
```

```python
import math, sys, gmsh

def dihedrals(p):
    sub = lambda a, b: [a[i] - b[i] for i in range(3)]
    dot = lambda a, b: sum(a[i] * b[i] for i in range(3))
    cross = lambda a, b: [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]
    n = []
    for i in range(4):
        f = [p[j] for j in range(4) if j != i]
        c = cross(sub(f[1], f[0]), sub(f[2], f[0]))
        if dot(c, sub(f[0], p[i])) < 0:
            c = [-x for x in c]
        l = math.sqrt(dot(c, c))
        n.append([x / l for x in c])
    return [180 - math.degrees(math.acos(max(-1, min(1, dot(n[i], n[j]))))) for i in range(4) for j in range(i + 1, 4)]

path, h, tol, names = sys.argv[1], float(sys.argv[2]), float(sys.argv[3]), sys.argv[4:]
for name in names:
    gmsh.initialize(["gmsh"], readConfigFiles=False)
    gmsh.option.setNumber("General.Terminal", 0)
    gmsh.option.setNumber("Mesh.MeshSizeMax", h)
    gmsh.option.setNumber("Geometry.ToleranceBoolean", tol)
    gmsh.merge(path)
    occ = gmsh.model.occ
    vols = occ.getEntities(3)
    keep = [t for _, t in vols if gmsh.model.getEntityName(3, t).split("/")[-1] == name]
    assert len(keep) == 1, (name, [gmsh.model.getEntityName(3, t) for _, t in vols])
    occ.remove([(3, t) for _, t in vols if t != keep[0]], recursive=True)
    occ.synchronize()
    gmsh.model.mesh.generate(3)
    ts, tags, nd = gmsh.model.mesh.getElements(3)
    ntag, ncoord, _ = gmsh.model.mesh.getNodes()
    pos = {t: tuple(ncoord[3*i:3*i+3]) for i, t in enumerate(ntag)}
    tets = [nd[0][4*i:4*i+4] for i in range(len(nd[0]) // 4)]
    ds = [min(dihedrals([list(pos[t]) for t in tt])) for tt in tets]
    used = len({t for tt in tets for t in tt})
    print(f"{name}: nodes {used} (all dims {len(pos)}), tets {len(tets)}, min dihedral {min(ds):.1f}, tets under 15 deg {sum(d < 15 for d in ds)}")
    gmsh.finalize()
```

(The run's script also held three unused lines, `_, coords, _ = ...getNodes()` and `nodes = len(coords) // 3`; they are left out here.)

| Solid | Gmsh nodes | Gmsh tets | Gmsh min dihedral | Gmsh tets under 15° | In-house nodes | In-house min dihedral (#2481) | Gmsh better on min dihedral |
| -- | -- | -- | -- | -- | -- | -- | -- |
| triplet / lens2 | 544 | 1856 | 12.3° | 6 | 1435 | **2.5°** | yes, 12.3° against 2.5° |
| triplet / lens3 | 1130 | 3995 | 12.7° | 15 | 1673 | 25.0° | no, in-house 25.0° |
| triplet / barrel | 8672 | 35748 | 11.1° | 94 | 9107 | 17.9° | no, in-house 17.9° |
| Cooke / Barrel | 6312 | 26908 | 10.9° | 64 | 8883 | **1.9°** | yes, 10.9° against 1.9° |
| Cooke / Lens 3 | 656 | 2200 | 13.1° | 3 | 1107 | 25.0° | no, in-house 25.0° |

Findings. On both failing in-house solids Gmsh's minimum is far higher (12.3° against 2.5° on lens2, 10.9° against 1.9° on the
Cooke Barrel), but **Gmsh is itself under 15° on all five solids alone** (10.9° to 13.1°), with 3 to 94 tets under 15°. R6 as
stated (a whole-mesh minimum dihedral above 15°) is therefore not a bar Gmsh meets on any of these solids at 1 mm, and the two
in-house failures are 9.8° (lens2) and 9.0° (Cooke Barrel) below Gmsh's minimum, not below a bar Gmsh clears. Gmsh meshes lens2,
lens3 and Cooke Lens 3 with fewer nodes than the in-house run (0.38×, 0.68×, 0.59×), and the triplet barrel's 8672 equals the
"Gmsh solid nodes" of #2321's table. The triplet barrel's 35748 tets and 11.1° are a measurement of Gmsh alone; the 11.1° of
#2321's table is the same figure.

### 2. What the exception flags

`examples/exception.rs` runs the pipeline of `solids.rs` on one solid (`--only`), then lists the groups. `input_exception` of
`rumi-mesh-tet/src/refine.rs` is private, so the example's `flagged` mirrors its rule from `Recovered`'s public fields (`mesh.nodes`,
`patches`); it does not call it. The exception tets the example counts are the pipeline's own
(`improved.refined.exception`, sizes equal to #2481's: 252 of 5661, 1509 of 33486, 1163 of 34959); the groups come from the mirror,
whose agreement with the private rule is by reading, not by a test. A group is the sorted pair of face tags of an acute dihedral segment. "Facet
angle" is the angle between the two faces' in-face vectors perpendicular to the segment, from the facets' third vertices
(degrees); "under 90 by" is 90 minus it. "Convex but not flagged" are the segments of the same tag pair that the rule does not
flag because their facet angle is 90° or more. A tet "touches" a group when a vertex is an endpoint of one of its segments or lies
on one of them (`PLANAR_SNAP`, so the subsegment points count). Only exception tets with a dihedral under 15° are counted.

```sh
cargo run --release -p rumi-mesh-inhouse --example exception -- fixtures/step/triplet.step 1.0 --only lens2
cargo run --release -p rumi-mesh-inhouse --example exception -- fixtures/step/triplet.step 1.0 --only barrel
cargo run --release -p rumi-mesh-inhouse --example exception -- "fixtures/step/Cooke Triplet Barrel Demo.step" 1.0 --only Barrel
```

| Solid | Exception tets | Of them under 15° | Flagged segments | Groups | Acute vertices | Tets under 15° touching no group |
| -- | -- | -- | -- | -- | -- | -- |
| triplet / lens2 | 252 of 5661 | 14 | 67 | 1 | 0 | 0 |
| triplet / barrel | 1509 of 33486 | 0 | 429 | 9 | 0 | 0 |
| Cooke / Barrel | 1163 of 34959 | 1 | 336 | 8 | 0 | 0 |

The three solids have no acute vertex. Per group (segments; facet angle min to max; under 90 by; exception tets under 15° that
touch it; the convex segments of the same pair at 90° or more):

| Solid | Group | Segments | Facet angle | Under 90 by | Tets under 15° touching | Convex, not flagged |
| -- | -- | -- | -- | -- | -- | -- |
| lens2 | brep:1 / brep:2 | 67 | 88.71° to 89.96° | 0.04° to 1.29° | 14 of 14 | 45 (90.03° to 90.97°) |
| barrel | brep:0 / brep:1 | 3 | 89.70° to 89.94° | 0.06° to 0.30° | 0 of 0 | 89 (90.00° to 90.86°) |
| barrel | brep:0 / brep:13 | 73 | 88.88° to 89.96° | 0.04° to 1.12° | 0 of 0 | 4 (90.00° to 90.13°) |
| barrel | brep:1 / brep:2 | 1 | 89.65° | 0.35° | 0 of 0 | 91 (90.00° to 90.85°) |
| barrel | brep:10 / brep:9 | 47 | 88.67° to 89.95° | 0.05° to 1.33° | 0 of 0 | 8 (90.05° to 90.22°) |
| barrel | brep:12 / brep:13 | 74 | 89.07° to 89.99° | 0.01° to 0.93° | 0 of 0 | 3 (90.00° to 90.10°) |
| barrel | brep:2 / brep:3 | 67 | 88.85° to 89.89° | 0.11° to 1.15° | 0 of 0 | 5 (90.22° to 90.37°) |
| barrel | brep:4 / brep:5 | 61 | 88.94° to 89.97° | 0.03° to 1.06° | 0 of 0 | 7 (90.00° to 90.31°) |
| barrel | brep:6 / brep:7 | 54 | 88.61° to 89.99° | 0.01° to 1.39° | 0 of 0 | 8 (90.00° to 90.41°) |
| barrel | brep:8 / brep:9 | 49 | 88.58° to 89.95° | 0.05° to 1.42° | 0 of 0 | 6 (90.05° to 90.22°) |
| Cooke Barrel | brep:0 / brep:13 | 58 | 88.60° to 89.98° | 0.02° to 1.40° | 0 of 1 | 3 (90.00° to 90.07°) |
| Cooke Barrel | brep:1 / brep:2 | 52 | 88.91° to 89.99° | 0.01° to 1.09° | 0 of 1 | 7 (90.00° to 90.32°) |
| Cooke Barrel | brep:10 / brep:11 | 68 | 88.82° to 89.75° | 0.25° to 1.18° | 0 of 1 | 1 (90.00°) |
| Cooke Barrel | brep:11 / brep:12 | 3 | 89.73° to 89.82° | 0.18° to 0.27° | 0 of 1 | 75 (90.00° to 91.02°) |
| Cooke Barrel | brep:12 / brep:13 | 6 | 89.26° to 89.97° | 0.03° to 0.74° | 0 of 1 | 73 (90.09° to 91.13°) |
| Cooke Barrel | brep:4 / brep:5 | 48 | **55.03° to 56.56°** | **33.44° to 34.97°** | 0 of 1 | 0 |
| Cooke Barrel | brep:6 / brep:7 | 44 | 88.42° to 89.86° | 0.14° to 1.58° | 0 of 1 | 6 (90.00° to 90.47°) |
| Cooke Barrel | brep:8 / brep:9 | 57 | 88.64° to 89.90° | 0.10° to 1.36° | 1 of 1 | 2 (90.00° to 90.10°) |

Findings.

- **Lens2's flagged edges are 90° edges tipped under by the faceting, as far as the mesh shows.** All 67 flagged segments are one
  pair (brep:1 and brep:2), 0.04° to 1.29° under 90°, and the same pair has 45 more segments at 90.03° to 90.97°: the facet angles
  of the pair scatter on both sides of 90° by about 1°, so the rule's one-sided test (`dot > PLANAR_SNAP * ...`) flags the segments
  whose facet leans under. This is the mesh's evidence, not the B-rep's: the example reads the facets, not the surface
  normals, so it does not prove the surfaces meet at exactly 90° (the example cannot call `rumi-brep`'s `face_normal`: the crate
  does not depend on `rumi-brep`).
- All 14 lens2 exception tets under 15° touch that one group; none touches no group, and there is no acute vertex. The same holds
  for the other two solids' few tets under 15° (barrel 0, Cooke Barrel 1, touching brep:8 / brep:9).
- **The triplet barrel's exception holds no tet under 15°**: its overall minimum is #2481's 17.9°. The nine groups are all under 90° by 0.01° to 1.42°, 429 segments, each with a larger number of segments at
  90° or more in the same pair on some groups (e.g. brep:0 / brep:1: 3 flagged, 89 not).
- **Cooke Barrel has one genuinely acute group: brep:4 / brep:5**, 48 segments at 55.03° to 56.56° (33° to 35° under 90°, none of
  its pair at 90° or more). Its exception tets under 15° do not touch it (0 of 1). The other seven Cooke Barrel groups are 90°
  edges tipped under by 0.01° to 1.58°. Its one exception tet under 15° (the 1.9° tet, as the minimum outside the exception is
  24.3°) touches brep:8 / brep:9, a 90° pair tipped under by 0.10° to 1.36°, not the genuinely acute brep:4 / brep:5; the other
  1162 exception tets are 15° or more.
- On both failing solids the tets under 15° are all exception tets (the minimum outside the exception is 21.9° and 24.3°) and all
  touch a group that is a tipped 90° edge, not the one real acute wedge (Cooke Barrel brep:4 / brep:5).

Records: the output of the three example runs above and the two Gmsh runs, this session.

## Does rule B or the 90 degree limit cause the exception's low minima? Improve over the exception, an acute limit under 90 degrees (#2531, plan #2470, O2, O4, from #2527 ideas 3 and 4)

Run 2026-11-29 on MacMini2, `HEAD` c4be0034 (the overlay bonds the triplet now), `h` 1.0 mm, release, one process per STEP, 20 degree
surface minimum angle, `examples/solids.rs` with the patch `agent_docs/plans/2470-exception-trial/trial.patch` (`git apply` on c4be0034;
`crates/` is restored after, no production code kept). The triplet's solids are meshed on their overlaid surfaces (`interface::overlay`,
as `solids.rs` reads at this head); the Cooke export's are meshed alone, as read (`solids.rs` does not overlay it). Every line is `Ok`
with every `Check::ALL` passing, and the boundary is unchanged in every run: the boundary triangles and tags equal `refine_frozen`'s and
every boundary node is bit for bit the same (`boundary_same true` in the output). Debug builds were not run.

The variants, switched by environment in the patched code:

- **base**: no variable.
- **V1** (`TRIAL_V1=1`): `improve` locks no exception tet and no exception node (`Mesh::new(src, &[])`); boundary nodes and triangles stay locked
  (`improve.rs`, the `locked_v` of the boundary triangles' nodes, and the ring test at `:386` no longer sees a locked tet).
- **V2** (`TRIAL_ACUTE_DEG=85`): `input_exception`'s dihedral-segment test is "the two facet vectors form an angle under 85 degrees" instead of
  "under 90 degrees less `PLANAR_SNAP`" (acute-vertex test unchanged; no acute vertex on these solids, #2530).
- **V3**: both.

Why 85, and not a value fitted to a pass: #2530's facet angles put every tipped 90 degree edge on these solids within 1.58 degrees of 90 (88.42 to
89.99, the worst on Cooke Barrel's brep:6 / brep:7), and the one real acute wedge, Cooke Barrel brep:4 / brep:5, at 55.03 to 56.56 degrees. A
limit has to lie under 88.42 to leave the tipped edges out and over 56.56 to keep the wedge in; on those 429 + 67 + 336 flagged segments every value
in that gap flags the same set, and 85 is the round number with 3.4 degrees of margin to the worst tipped edge (the faceting's tip, measured on
the mesh, not the B-rep, #2530) and 28 degrees to the wedge. Only 85 was run; no other limit was tried, and 85 was not changed after a result.

"Input exception" is `refine_frozen`'s tet count, before `improve` (`exc0`; its mesh's total was not printed, so it is no share). "Exception after
`improve`" is the final mesh's, of its tets: in V1 and V3 `improve` locks nothing, so it is 0. "Outside" is the minimum over the tets with no vertex among the input exception's
vertices. Rounds are `Ops::rounds`. Wall is `recover` + `refine_frozen` + `improve`, on a machine in use.

```sh
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
git apply agent_docs/plans/2470-exception-trial/trial.patch
cargo build --release -p rumi-mesh-inhouse --example solids
# per variant: no variable (base), TRIAL_V1=1, TRIAL_ACUTE_DEG=85, or both exported
target/release/examples/solids fixtures/step/triplet.step 1.0
target/release/examples/solids "fixtures/step/Cooke Triplet Barrel Demo.step" 1.0 --only Barrel   # also "Lens 1", "Lens 3"
```

### Minimum dihedral over the whole mesh (degrees; in brackets: tets under 15 degrees)

| Solid | base | V1 | V2 | V3 |
| -- | -- | -- | -- | -- |
| triplet / barrel | 17.9 (0) | 22.9 (0) | 22.9 (0) | 22.9 (0) |
| triplet / lens1 | 25.2 (0) | 25.2 (0) | 25.2 (0) | 25.2 (0) |
| triplet / lens2 | **0.8** (15) | 22.7 (0) | 22.7 (0) | 22.7 (0) |
| triplet / lens3 | 25.0 (0) | 25.0 (0) | 25.0 (0) | 25.0 (0) |
| Cooke / Barrel | **1.9** (1) | 25.0 (0) | 19.3 (0) | 25.0 (0) |
| Cooke / Lens 1 | 25.0 (0) | 25.0 (0) | 25.0 (0) | 25.0 (0) |
| Cooke / Lens 3 | 25.0 (0) | 25.0 (0) | 25.0 (0) | 25.0 (0) |

Every solid is above 15 degrees in V1, V2 and V3. Base's two failures are the #2481 pair, triplet lens2 (now 0.8, it was 2.5 on the
unbonded surface; not investigated) and Cooke Barrel (1.9, as before).

### Nodes, exception, outside the exception, rounds, wall

| Solid | Variant | Nodes | Input exception | Exception after `improve` | Outside | Rounds | Wall |
| -- | -- | -- | -- | -- | -- | -- | -- |
| triplet / barrel | base | 9653 | 1562 | 1562 of 35739 (4.4%) | 20.4 (23.1 by vertices) | 8 | 70.3 s |
| | V1 | 9613 | 1562 | 0 of 35531 | 22.9 | 7 | 69.2 s |
| | V2 | 9613 | 0 | 0 of 35531 | 22.9 | 7 | 68.7 s |
| | V3 | 9613 | 0 | 0 of 35531 | 22.9 | 7 | 69.1 s |
| triplet / lens1 | all four | 2490 | 0 | 0 of 9985 | 25.2 | 8 | 8.5 s to 8.6 s |
| triplet / lens2 | base | 1468 | 255 | 255 of 5796 (4.4%) | 22.0 (25.2 by vertices) | 7 | 4.4 s |
| | V1 | 1448 | 255 | 0 of 5711 | 22.7 | 7 | 4.2 s |
| | V2 | 1448 | 0 | 0 of 5711 | 22.7 | 7 | 4.2 s |
| | V3 | 1448 | 0 | 0 of 5711 | 22.7 | 7 | 4.2 s |
| triplet / lens3 | all four | 1799 | 0 | 0 of 7416 | 25.0 | 8 | 5.5 s |
| Cooke / Barrel | base | 8883 | 1163 | 1163 of 34959 (3.3%) | 24.3 (25.0 by vertices) | 10 | 68.3 s |
| | V1 | 8798 | 1163 | 0 of 34424 | 25.0 | 8 | 64.1 s |
| | V2 | 8778 | 157 | 157 of 34355 (0.5%) | 25.0 | 8 | 64.2 s |
| | V3 | 8798 | 157 | 0 of 34424 | 25.0 | 8 | 64.0 s |
| Cooke / Lens 1 | all four | 1806 | 0 | 0 of 7533 | 25.0 | 7 | 5.4 s |
| Cooke / Lens 3 | all four | 1107 | 0 | 0 of 4402 | 25.0 | 7 | 2.7 s |

"Outside" for base is `solids.rs`'s figure (outside the exception's tets); the bracket is the same minimum over tets with no vertex among
the input exception's vertices, the figure used for the other variants' comparison. Where V1, V2 or V3 is "outside the exception", it is the
whole mesh in the variants that lock nothing (all tets are "outside"). The annuli's minimum dihedral on the triplet is 22.9 (barrel, V1 to V3)
and 22.7 (lens2) and 0.8 in base lens2; the overlaid annuli's minimum triangle angle is 27.9, 36.3, 27.9 and 37.6 degrees (barrel, lens1,
lens2, lens3) in every variant (the surface does not change).

### Which constraint binds

In base, every one of the 16 tets under 15 degrees (15 on triplet lens2, 1 on Cooke Barrel) has **all four nodes on the boundary**: the
output's `tets under 15 by boundary-node count 0..4` is `[0, 0, 0, 0, 15]` and `[0, 0, 0, 0, 1]`. A node lock cannot lift such a tet (its four nodes
never move in any variant); only a connectivity change, a flip or an edge removal, can, and rule B forbids that for a tet in the exception
(`locked_t`, `improve.rs:386` and `:498`). In V1, with the boundary nodes still locked, the same tets are flipped away and the minimum is 22.7 degrees on lens2 and 25.0 on
Cooke Barrel: **rule B alone is what holds lens2 and Cooke Barrel under 15 degrees**, not the node lock and not the surface, which is
unchanged. V2 reaches the same end for the tipped edges by never putting their tets in the exception; what it leaves in is the real wedge (157 tets of
Cooke Barrel, brep:4 / brep:5), which stays locked and at 19.3 degrees, the minimum of that mesh. That 19.3 is what `refine_frozen` and the
insertion rule make of a 55 degree wedge without `improve`; it is one wedge on one solid, not a guarantee for other wedges.

### The smallest spec change

Either one alone puts all seven above 15 degrees on these inputs; V3 adds nothing in the minimum (it equals V1 on Cooke Barrel and V1 and V2 on the triplet).

- **V2, the limit**: one number in spec E4-08's acute-dihedral test (85 degrees for "below 90"), and no change to E4-09. It leaves the
  exception's tets locked, so it passes only while the real wedge's own tets stay above 15 degrees without `improve` (19.3 here). It also depends on the
  faceting's tip staying under the margin (1.58 degrees was the worst here at h = 1 mm; a coarser or a finer surface was not run).
- **V1, improve over the exception**: E4-09's "the exception's tets are never touched" becomes "boundary nodes and triangles never change"; the
  locked-tet rule and the `Refined::exception` hand-off to `improve` go. It does not depend on the faceting, and it improves the real wedge's tets
  where they can be (Cooke Barrel 25.0 against V2's 19.3), at the cost of the output's `exception` list no longer meaning "untouched" (it is empty in V1).
  A tet whose four nodes are on the boundary and whose dihedral no flip lifts would still bind; none remained here.

Neither was tried on another `h`, another STEP or in the debug profile; whether V2 alone or V1 alone is enough beyond these seven solids is not
measured. Ideas 5 and 6 of #2527 are not needed on these seven: every solid is above 15 degrees in V1 and in V2.

The orchestrator re-ran all four variants on the seven solids from the patch on 2026-11-29: the same nodes, minima, exceptions and rounds.

## Every triplet and Cooke solid again, on the bonded overlay (#2534, plan #2470, O2, O4)

Run 2026-11-29 on MacMini2, `HEAD` 892ee485, `h` 1.0 mm, one process per STEP, 20° surface minimum angle, the pipeline of
`mesh_solids` per solid by `examples/solids.rs`, after #2539 and #2540 (`improve` works on the exception's tets with the
boundary locked) and #2541 (the example reads `refine_frozen`'s exception). Every line is `Ok`, boundary `same`. Commands:
`cargo run --release -p rumi-mesh-inhouse --example solids -- fixtures/step/triplet.step 1.0`, the same with
`"fixtures/step/Cooke Triplet Barrel Demo.step"`, and in the dev profile `… --example solids -- "fixtures/step/Cooke Triplet
Barrel Demo.step" 1.0 --only "Lens 1"` and `… -- fixtures/step/triplet.step 1.0 --only barrel`. No test, constant or production
code changed. Raw output: `/tmp/rec2534/{triplet,cooke,dev-cooke-lens1,dev-triplet-barrel}.txt` (MacMini2, not committed).

**The exception column is not comparable with #2481's.** It is now a share of the frozen mesh's tets (`refine_frozen`'s
exception over the frozen mesh's tet count, #2541), where #2481 printed a share of the improved mesh's tets, so a percentage
here against a percentage there compares two denominators. The whole-mesh minima, nodes and wall times compare. "Outside the
exception" does not either: here it is over the tets with no vertex among the exception's vertices, in #2481 over the tets not in it.

| Input / solid | Nodes | Exception (of the frozen mesh) | Min dihedral | Outside the exception | Annuli min dihedral | Annulus min triangle angle | Under 15° | Size share | Wall |
| -- | -- | -- | -- | -- | -- | -- | -- | -- | -- |
| triplet / barrel | 9613 | 1562 of 20521 | 22.9° | 23.1° | 22.9° | 27.9° | 0 | 0.57 | 77.7 s |
| triplet / lens1 | 2490 | 0 of 3993 | 25.2° | 25.2° | 25.3° | 36.3° | 0 | 0.65 | 8.6 s |
| triplet / lens2 | 1448 | 255 of 2015 | 22.7° | 25.2° | 22.7° | 27.9° | 0 | 0.59 | 4.3 s |
| triplet / lens3 | 1799 | 0 of 2720 | 25.0° | 25.0° | 25.7° | 37.6° | 0 | 0.71 | 5.6 s |
| Cooke / Lens 1 | 1806 | 0 of 2477 | 25.0° | 25.0° | - | - | 0 | 0.66 | 5.4 s |
| Cooke / Lens 3 | 1107 | 0 of 1701 | 25.0° | 25.0° | - | - | 0 | 0.68 | 2.7 s |
| Cooke / Barrel | 8798 | 1163 of 16556 | 25.0° | 25.0° | - | - | 0 | 0.56 | 77.1 s |
| Cooke / Lens 2 | 470 | 281 of 1131 | 25.1° | 25.3° | - | - | 0 | 0.71 | 0.4 s |
| Cooke / Image Plane | 9780 | 6396 of 10354 | **5.3°** | 6.7° | - | - | 14560 | 0.17 | 221.0 s |

Dev profile: Cooke Lens 1 6.8 s, triplet barrel 105.4 s (#2481: 6.8 s and 122.6 s).

**Kill check (AK / R6): not signalled.** The roadmap's row asks whether any solid of `triplet.step`, or of the Cooke export that
its `heal.json` keeps (Barrel, Lens 1, Lens 3), meshed alone, has a tet under 15° anywhere or fails after `read`. None does: triplet lens2 is at 22.7° (2.5° in #2481), lens3
25.0°, Cooke Barrel 25.0° (1.9° in #2481), Cooke Lens 3 25.0°. All four triplet solids and all kept Cooke solids are above
15° over the whole mesh. The one solid under 15° is Cooke Image Plane (5.3°, 14560 tets under 15°); `heal.json` drops it (and Lens 2), so it is
outside the kill row. It is still a bad mesh
(size share 0.17, 221 s): reported, not worked on here.

**Course check's counts: the overlay bonds now, and neither switch signal fires.** Every triplet solid has annulus values
(the overlay bonded), where #2481 had `-`:

| Count | Value | Switch signal |
| -- | -- | -- |
| Tets under 15° with a vertex on an annulus | 0 (annuli minima 22.7° to 25.7°) | any: not met |
| Overlay annulus triangles under 20° | 0 (minima 27.9° to 37.6°) | any: not met |

The Cooke solids are meshed one at a time with no overlay (its assembly is Gmsh-only), so their annulus columns are `-`.
The third signal (a change inside `rumi-mesh-surf`) is not a measurement of this run.

## Which boundary triangles change on Cooke Barrel, Lens 2 and Image Plane (#2605, spike, plan #2470, O2, O4)

Run 2026-11-30 on MacMini2, `h` 1.0 mm, `IMPORT_COOKE`, release profile, 20° surface minimum angle, the pipeline of `mesh_solids`
(no overlay), on `fixtures/step/Cooke Triplet Barrel Demo.step` (`--only Barrel`, `"Lens 2"`, `"Image Plane"`). The measuring
code is `agent_docs/plans/2470-boundary-trace/trace.patch` against `e94e1e0c` (an example `trace.rs`, a `trace_restore` hook in
`rumi-mesh-tet`, `TRACE_FLIPS` prints, and two switches that are the two fixes measured below). No production code or test is kept.
It reads `recover`'s and the restoring step's patches through the same public and crate-internal paths the pipeline uses, so every
stage is compared with the surface mesh's triangles per tag, by node ids, winding kept, rotation ignored.

Reproduce, from the repo root (about 7 minutes with the Image Plane run, which is 221 s on its own):

```text
git apply agent_docs/plans/2470-boundary-trace/trace.patch
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
cargo build --release -p rumi-mesh-inhouse --example trace
for p in Barrel "Lens 2" "Image Plane"; do
  TRACE_FLIPS=1 timeout 1500 target/release/examples/trace "fixtures/step/Cooke Triplet Barrel Demo.step" 1.0 --only "$p"
done
# the two fixes, nine solids (the three above, Cooke Lens 1 and 3, the four triplet solids); one verdict line each:
#   NO_WALL_SWAP=1 and DIAG_BACK=1 are the two switches, set either, both or neither before the command above, and
#   `triplet` is `fixtures/step/triplet.step` with `--only barrel|lens1|lens2|lens3`
git apply -R agent_docs/plans/2470-boundary-trace/trace.patch
```

Stdout has one `[stage]` line per stage (`recover: mesh.boundary`, `recover: patches`, `restore: after flatten`, `restore: after
settle`, `frozen.received`, `refine_frozen: mesh.boundary`, `improve: mesh.boundary`) saying `same as the surface` or `DIFFERS`, and
for a differing tag the lost and gained triangles with node ids and coordinates; stderr has `TRACE` lines for each restoring flip.

### Measured: where the boundary first changes

| Solid | First differing stage | Step inside it | Triangles of the surface / changed tag | Lost / gained | `recover` flips, Steiner | `refine_frozen`'s `restore_flips` |
| -- | -- | -- | -- | -- | -- | -- |
| Cooke Barrel | `restore`, after `settle` (`flatten` changes nothing) | `swap_diagonal` (the wall swap of `flip_face`), 3 times | 9876 / `brep:4` 437 | 6 / 6 | 0, 0 | 3 |
| Cooke Lens 2 | `restore`, after `settle` (`flatten` changes nothing) | `swap_diagonal`, once | 812 / `brep:2` 233 | 2 / 2 | 0, 0 | 1 |
| Cooke Image Plane | `recover`, step 6.3 (`represent`); `restore` then changes nothing | `recover_facet` then `represent` | 7394 / `brep:0` 920 | 440 / 440 | 0, 0 | 0 |

Every later stage (`frozen.received`, `refine_frozen`'s mesh boundary, `improve`'s) carries the same difference unchanged:
`frozen.received` equals the settled patches on all three, and `improve` changes no boundary triangle. No other tag differs. No `flatten` flip
was made on any of the three (`TRACE flatten` never prints). `recover` moved 350 of 4938 (Barrel), 0 of 408 (Lens 2) and 404 of 3699
(Image Plane) surface nodes by its planar snap. No node is moved, lost or gained by any stage after that: every changed triangle uses
nodes that are in the surface mesh and in `recover`'s with the ids they have in both.

### Measured: the triangles lost and gained

All three: the lost and the gained triangles have the same node set (no node lost, gained or moved by the change), the same outline
edges, and are 2-for-2 quads: the other diagonal of a quad of two triangles.

- **Barrel, `brep:4`**: 3 disjoint quads, nodes 466 2869 2913 2914 (lost diagonal 466-2869 for 2913-2914), 499 2881 2938 2950 (499-2881
  for 2938-2950) and 502 2883 2941 2943 (502-2883 for 2941-2943). `brep:4` is a curved face (z 10.89 to 12.54 mm over an x extent of
  11.4 mm) of 437 one-triangle patches. The four nodes of each quad are **not coplanar** (exact `orient3d`: the fourth node off the plane
  of the other three, by 3.1e-2, 3.2e-2 and 3.2e-2 mm); the triangle normals differ by up to 4.56, 4.59 and 4.60°. The lost diagonal's
  far apex lies 8.6%, 5.2% and 3.9% of the circumradius from the near triangle's circumcircle: not cocircular. Smallest triangle angle
  37.8° lost, 39.2° gained (the surface's triangles are not degenerate). Area 1.405331 lost, 1.405264 gained mm² (the surface moves by the quad's sag).
- **Lens 2, `brep:2`**: 1 quad, nodes 98 335 349 383 (98-335 for 349-383) on a curved face of 233 one-triangle patches, off the plane by 3.5e-3 mm, normals
  0.37° apart, apex 1.3% of the radius from the circle, smallest angle 33.9° lost, 34.3° gained, area 1.0476229 against 1.0476228 mm².
  Coordinates of the four nodes of each quad are in the `trace` output (lost and gained triangles are printed with them).
- **Image Plane, `brep:0`**: the side wall (a cylinder, z 60.18 to 60.28 mm, 920 triangles, **460 patches of two triangles**, each the
  rectangle of a strip between two rings). 220 of the 460 patches hold the other diagonal after `recover` (440 of 920 triangles lost and
  gained). All 220 are exactly planar (`orient3d` zero) and exactly cocircular (`insphere` of the fourth corner against the sphere through
  the other three and an off-plane node is zero in all 220), as a rectangle is. The flat faces `brep:1` and `brep:2` (3240 and 3234
  triangles, one patch each) do not change. Smallest triangle angle 21.9° both ways.

### Why `recover` differs on Image Plane with 0 flips (measured, then read)

`Recovered::flips` counts the ADR-0039 pre-flips only, and `preflip` considers a tag named in `protected` only; `mesh_solids` passes `&[]`,
so it is 0 by construction. The change is step 6.3: `recover_facet` makes each patch a union of faces of the Delaunay store; for a
two-triangle patch the store holds one of the two diagonals, and `represent` reports the store's when it is not the input's. The four
corners of each rectangle are cocircular (measured), so the store's diagonal is a tie. That the tie is broken by the symbolic
perturbation of `insphere_sos`, by node id, is read from the code and not traced. The store's diagonal is the surface's for 240 of the
460 patches and the other for 220 (`TRACE recover: 220 patches represented by other triangles` is the count). The restoring step keeps it: `flatten` flips only when the apex is **strictly** inside the circle
(`flatten_edge`), and a cocircular quad is not.

### The guess in #2602 against what was found

#2602 guessed "in-plane diagonal flips of the restoring step". **It does not hold for any of the three.**

- Barrel and Lens 2: the restoring step does change the boundary, but not by `flatten` (the in-plane flips: none were made) and
  not in a plane. It is `swap_diagonal`, the 3-2 wall swap of `settle` that CR #1943/#1950 allow for two single-triangle patches of one tag whose normals
  are within `MESH_ANGLE`: a diagonal of a curved quad, 4 nodes not coplanar, the surface moving by the sag (3.5e-3 to 3.2e-2 mm here).
  The lost diagonal's apex is 4 to 9% of the radius from the circle, so this is no tie.
- Image Plane: the change is made by `recover`, before the restoring step, on exactly cocircular planar rectangles. That is an in-plane
  diagonal change of a planar quad, so the guess is right about the kind of change and wrong about the step.

### Fixes tried in the patch (measured on the three solids and the six that pass today)

Each row: does `improve`'s boundary equal the surface's, per solid. Both switches are in the patch and off by default.

| Variant | Barrel | Lens 2 | Image Plane | Cooke Lens 1, Lens 3, triplet barrel, lens1, lens2, lens3 (6) |
| -- | -- | -- | -- | -- |
| base (HEAD) | differs | differs | differs | all 6 same |
| `NO_WALL_SWAP=1`: `swap_diagonal` refuses | `NotDelaunay { faces: 3 }` | `NotDelaunay { faces: 1 }` | differs | all 6 same |
| `DIAG_BACK=1`: after `represent`, flip each changed 2-triangle patch back with `flip_diagonal` | differs | differs | **same** (220 of 220 flipped back) | all 6 same |
| both | `NotDelaunay { faces: 3 }` | `NotDelaunay { faces: 1 }` | **same** | all 6 same |

Not measured on these runs: that the `DIAG_BACK` Image Plane mesh passes `mesh.validate()` and the `rumi-validate` checks in `mesh_solids`
(the example does not run them; the mesh is Delaunay-checked only by the stages' own debug assertion, which release builds skip), its
dihedral quality (the base mesh is 5.3°, #2534) or its wall time; any solid with more than the three diagonals changed.

### Possible fixes the evidence supports (it does not choose; the user decides, by CR)

1. **Image Plane: keep the input diagonal in `recover`** (what `DIAG_BACK` does: one `flip_diagonal` per changed patch of two triangles).
   Measured: the boundary is then the surface's on Image Plane and nothing changes on the six. Consequence for M2: both solids of a bonded
   pair get the surface's diagonal, the same on each side, which is what a shared triangle needs. Unmeasured: a patch of more than two triangles
   that `represent` re-triangulates (none changed on these nine solids: Image Plane has 460 two-triangle patches and two patches of 3240 and
   3234 triangles, and only the two-triangle ones changed); the validation noted above.
2. **Barrel and Lens 2: keep refusing the wall swap** does not work alone: without it `refine_frozen` returns `NotDelaunay` (3 and 1
   faces), because those interior faces are only Delaunay after the swap. A fix there is to let `refine_frozen` start from a store that is not
   Delaunay at a wall quad (a change to the walled insertion's precondition, E4-08/E4-09) or to split the quad with a Steiner point
   (not allowed when the boundary is frozen). Neither was tried.
3. **Accept the change**: `check_boundary` compares with the triangles after the restoring step (`Frozen::received`) instead of the
   surface's, so Barrel, Lens 2 and Image Plane mesh. Measured: `received` equals the final boundary on all three, nodes and winding
   included. Consequence for M2: a triangle shared by two solids is moved independently per solid by each one's
   own interior (the swap depends on the tets behind the wall; Image Plane's tie depends on node ids), so the two meshes can disagree on a shared
   quad, unless the shared triangles are protected from the swap and the cocircular choice is fixed by the same rule for both (not tested: no two-solid
   run was made, so this is inference). On the six solids that pass today `refine_frozen`'s `restore_flips` is 0 (Cooke Lens 1 and 3, triplet barrel, lens1, lens2, lens3), and
   their boundaries equal the surface's in every variant, so no swap or tie is at work there; this run meshed each triplet solid
   on its own surface with no overlay, as `mesh_solids` does.
4. **Keep refusing** these three: they are three of the nine solids and, of the three, Image Plane is already outside `heal.json` (#2534). Barrel is one of
   the three kept Cooke solids, so the kill row's Cooke Barrel (AK / R6) is a solid this refuses.

### `mesh_solids` once `check_boundary` accepts a wall quad's other diagonal (#2618)

`check_boundary` now accepts the triangles lost and gained of one tag when they pair off two for two, each pair the same four nodes and the
same directed outline edges, traded for the quad's other diagonal (spec E4-09). Measured with `mesh_solids` in release, each solid alone,
`IMPORT_COOKE`, h 1 mm (a temporary example, not kept; the minimum dihedral is over the final tets):

| Solid | Result | Nodes | Tets | Minimum dihedral | Wall time |
| -- | -- | -- | -- | -- | -- |
| Cooke Barrel | Ok | 8798 | 34424 | 25.02° | 66.0 s |
| Cooke Lens 2 | Ok | 470 | 1368 | 25.12° | 0.4 s |
| Cooke Image Plane | Ok | 9780 | 36640 | 5.28° | 174.9 s |

Barrel, Lens 2 and Image Plane all mesh. This is a narrower form of option 3 above: the check accepts a diagonal per quad, not whatever `received` holds. Image Plane's 5.28° is the figure #2534 noted; it is under R6's 15° (it is outside `heal.json`).

## Sizing the interior (ADR-0071, rule v3)

Run 2026-12-09 on a MacBook Pro, release, `examples/solids.rs` with `--sized` (bound `h`) and `--band` (bound sqrt 2 `h`),
Gmsh 4.15.2 for the reference. The table and the choice are ADR-0071's; in short: with no size bound (rule v2) the slab of
`fixtures/heat_load` at 0.1 mm has interior edges (edges of no boundary triangle) to 6.72 `h`, median 1.45 `h`, and 54% of
all edges at size (h / sqrt 2 to sqrt 2 h); a bound of `h` gives a median of 0.71 `h`, 4.3 times Gmsh's nodes and 50% at
size; a bound of sqrt 2 `h` gives a median of 1.00 `h`, 1.8 times Gmsh's nodes and 90% at size (Gmsh's own: 67%), minimum
dihedral 25.9°, in 7.7 s against rule v2's 22.3 s. Cooke lens 1 at 1 mm, the solid whose size-only exception ended rule v1
(above): sqrt 2 `h` gives 1517 nodes (rule v2 1806), 91% at size, minimum dihedral 29.9°, 6.7 s against 38.9 s. The
exception grows with size-only refusals at the surface (840 of 22087 tets on the slab, 411 of 6692 on lens 1); `improve`
ignores it, as CR #2535 made it, so it is no longer where a bad tet is left. Not run: the triplet's barrel, lenses 2 and
3, the Cooke barrel, the disc and mirror fixtures at 1 mm (`fixtures/disc/disc.step` at 1 mm did not end in 900 s under rule
v2 either).
