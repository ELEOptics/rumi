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
