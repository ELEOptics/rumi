# E4-07 ([#1311]): Boundary recovery

- Status: approved 2026-10-29 (the user on [#1324], ADR-0012; plan [#1310]). Amended 2026-10-30: step 3 gains edge
  removal and steps 4 and 5 use it (CR [#1413], accepted by the user on [#1414], option a; item [#1416]). Amended
  2026-10-30: edge removal applies to hull edges too, the ghost tets joining the ring (CR [#1419], accepted by the user
  on [#1422], option a; item [#1425]). Amended 2026-10-30: step 6 puts a Steiner point on a protected tag as the last
  resort ([ADR-0033](../adr/0033-steiner-points-on-protected-tags.md), CR [#1443] from the diagnosis in [#1442], accepted by
  the user on [#1444], option b; item [#1446]); `UnrecoverableEdge`/`Facet` are the point-cap error only. Amended
  2026-10-30: step 1 gains the pre-flip of same-tag surface diagonals to the convex hull's, `Recovered` reports the
  flips and `boundary` is the surface after the flips then the splits
  ([ADR-0034](../adr/0034-recover-pre-flips-surface-diagonals.md), CR [#1482], decided by the user on [#1483],
  option d; spec item [#1485], code item [#1486]). Amended 2026-11-01: the pre-flip applies to protected tags only
  (ADR-0034 amended, CR [#1537], accepted by the user on [#1538]; item [#1539]). Amended 2026-11-01: step 6 splits an
  edge between a surface node and a Steiner point at a concentric shell (CR [#1543], accepted by the user on [#1544],
  option a; spec item [#1545], code item [#1547]).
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
  - `Recovered { mesh: VolumeMesh, flips: Vec<Flip>, steiner: Vec<Steiner> }`, `Flip { old: [usize; 2], new: [usize; 2], tag: String }`,
    `Steiner { at: Point3, tag: String }`
  - `TetError` gains `UnrecoverableEdge { a: usize, b: usize, tag: String }`, `UnrecoverableFacet { nodes: [usize; 3], tag: String }`
    and `InvalidSurface { detail: String }`, `NoProgress { a: usize, b: usize, tag: String }` (the enum is
    `#[non_exhaustive]`).
  - Predicates used, from `rumi-predicates`: `orient3d`, `insphere_sos` (E4-06). No new predicate.

## Purpose

Turn one solid's closed outward `SurfaceMesh` (E4-05) into a conforming tetrahedral `VolumeMesh` of its inside: every
surface triangle is a facet of the mesh, tagged as in the surface, and the tets cover exactly the solid. It is the
middle of the in-house volume mesher (ADR-0005, proposed): E4-06 gives the Delaunay tetrahedralization of the surface
nodes, which fills the convex hull and may miss surface edges and triangles; this item recovers them by flips and, where
the caller's policy allows, by Steiner points, then removes the tets outside. It does no refinement, sizing or quality
control (E4-08 onward). The verdict on ADR-0005 stays with row "Volume mesher".

## Inputs and preconditions

- `surface`: the `SurfaceMesh` of one solid, as `rumi_mesh_surf::mesh` returns it: `nodes` in mm, `boundary` by face
  tag, triangles outward, one node set across all faces, closed and manifold (passes `Check::SURFACE`), exactly one
  shell (`shells.len() == 1`). An inner void shell is refused (`InvalidSurface`; issue [#1122] keeps the surface mesher
  refusing it too). The debug assertion that every coordinate is finite and of magnitude below 1e9 mm (E4-06) is
  deferred to [#1294] (it needs a Core constant in `rumi-core::tolerance`); nothing asserts it yet.
- `protected`: face tags the caller wants kept unsplit: a Steiner point goes on one only as step 6's last resort
  (ADR-0033). Tags are opaque strings (ADR-0014, ADR-0032): the crate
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
    It is the surface after step 1's flips and then the splits, as sets of node triples per tag: the two triangles of
    a flip are replaced by the two of the other diagonal, with their tag, and the two triangles of the surface that a
    Steiner point split are replaced by their halves, with the original's tag. For a run that flips nothing and adds
    no Steiner point the boundary equals the surface's, as sets of node triples per tag.
  - `tet_mids`, `boundary_mids`: empty (Tet4; ADR-0024).
  - It passes `rumi-validate`'s `VolumeMesh` checks (index, orientation, conformity, watertightness, manifoldness,
    Euler) and its boundary is the surface (after the flips and the splits).
- `flips`: every pre-flip of step 1 in the order made: `old` the removed edge and `new` the added edge (each a sorted
  pair of surface node indices) and the `tag` of the two triangles. A caller, and O3's replay, reproduce the
  working surface by applying them in order, then the `steiner` splits in order. Empty when nothing flips. The
  geometry moves by the quad's sag (ADR-0034).
- `steiner`: every Steiner point in insertion order, with its coordinates and the tag it lies on. A point splits an
  edge; the tag is the least, by string order, of the tags of the triangles incident to that edge (a protected tag
  only in step 6's last resort); its coordinates are the split position of step 6. The caller mirrors the point onto a neighbouring solid or projects it (E4-10); this item neither.
- Errors, all returned with no partial mesh:
  - `TooFewPoints`, `Coincident`, `Coplanar`: from the Delaunay store of the surface nodes (E4-06 semantics).
  - `InvalidSurface { detail }`: not one closed shell; a boundary edge that does not have two triangles; the carve
    reaches a tet of the volume across a facet of the surface from the wrong side (the surface is not outward or
    self-intersects); a Steiner point that falls on a recovered surface triangle.
  - `NoProgress { a, b, tag }`: a Steiner point (step 6c) falls within `COINCIDENT` of an existing node, so the split
    makes no progress; `a < b` are the node ids of the missing working-surface edge being split and `tag` is its least
    tag. The input can be valid: an ulp-flat tilted face, whose midpoint splits converge on a point instead of
    recovering the edge (planarize cannot fix it, step 1).
  - `UnrecoverableEdge { a, b, tag }`: the point cap of step 6 is reached while surface edge `a < b` (surface node
    indices) is missing; `tag` is the least tag of the edge. The only way to this error (ADR-0033).
  - `UnrecoverableFacet { nodes, tag }`: the point cap of step 6 is reached while surface triangle `nodes` (sorted) is
    missing with all its edges present; `tag` is the triangle's own tag. The only way to this error (ADR-0033).
  - `NotImplemented`: returned by the skeleton ([#1312]) and, after `recover` is built ([#1317]), for a missing edge or
    facet that needs a Steiner point until Steiner points land ([#1319]); no path of the finished crate returns it.

## Algorithm

1. **Check the surface.** One shell; every edge of the triangles shared by exactly two triangles (a `BTreeMap` keyed on
   the sorted pair); else `InvalidSurface`. Then **planarize**, before anything is stored: for each tag in string
   order, for each axis x, y, z: when every node of the tag's triangles has that coordinate within `PLANAR_SNAP` of the
   others (max minus min) and they are not all equal, set that coordinate of each of those nodes to the value most of
   them carry (ties to the least). A node already snapped on that axis by an earlier tag keeps its value. Node indices
   are kept. Only an axis-aligned plane can be made exactly coplanar in `f64`; a tilted flat face is left as it is
   (see step 6c). Build the *working surface* (from the planarized nodes): the triangle list with tags, and for each
   edge the set of its tags.
   Then **pre-flip**, on the working surface (ADR-0034; before step 2, because no step 3 move changes a hull edge).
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
4. **Edge recovery** (Si 2015, edge recovery by flips). For each surface edge `ab` in a fixed order (sorted node pair),
   in the store or not. If missing: find the tets crossed by segment `ab` and the facets and edges they cross, by
   `orient3d` signs (a facet is crossed by a segment when its endpoints are on opposite sides and the segment is on the
   inner side of each edge of the facet; an edge is crossed when the segment passes through it, all four signs `Zero`
   or opposite as the case needs). Remove crossing edges by edge removal first (3-2 is its `n = 3` case), then by 4-4 (a planar-link ring of 4, hull rings of 4 included), and crossing facets by 2-3 flips, a work
   list of crossing elements, until `ab` is an edge. **Flip bound**: at most `8 * k + 32` flips per missing edge or
   facet, `k` the number of tets crossed at the start; reaching it leaves the item missing (never an infinite loop and
   not an error by itself). Recovered edges are marked and never flipped away again.
5. **Facet recovery** (Si 2015, facet recovery by flips; after all edges, because a missing edge leaves its triangles
   unrecoverable by flips). For each surface triangle `abc` whose three edges are present but which is not a facet of
   the store, flip away the tet edges that cross it (edge removal, hull edges included, then 4-4 for a planar-link ring of 4, hull rings of 4 included; a 2-3 only where the crossing is a facet) with the
   same bound; recovered facets are marked. A triangle that flips cannot recover is missing.
6. **Steiner points** (Si 2015, the fall-back on edges and facets that flips cannot recover; the protected-tag
   last resort is ADR-0033). Edges, triangles and tags here are those of the working surface after the flips. Repeat until nothing is missing, with one point per round and a total of
   `4 * (number of surface triangles)` points (a missing item when the cap is reached is `UnrecoverableEdge`/`Facet`,
   the item being tried: the first of the order below). Each round picks the first of:
   a. A missing edge `ab` with all its tags unprotected, in sorted node-pair order, gets a point at its *split position*
      (below; on the surface mesh, not projected onto the B-rep: E4-10).
   b. A missing triangle whose edges are all present: its *longest edge whose tags are all unprotected* (ties to the
      lowest sorted node pair) is split at its split position, as in (a). A triangle none of whose edges is unprotected
      is not (b)'s.
   (a) and (b) come first: while any missing item can be split on an unprotected tag, one is. Only when none can:
   a'. A missing edge with a protected tag (lowest sorted node pair first) gets a point at its split position, as in
      (a).
   b'. Else a missing triangle none of whose edges is unprotected splits its longest edge (ties to the lowest sorted
      node pair) at its split position.
   Each point is reported with the least tag of the triangles incident to the split edge, protected or not. After a
   point, steps 4 and 5 repeat as after any point. No point is put inside the volume, ever; on a protected tag only
   as (a') and (b').

   **Split position** (CR [#1543]; Ruppert 1995, Shewchuk's concentric shells; it makes splits toward one surface node
   converge instead of crowding it). The edge being split is a working-surface edge `uv`. A *surface node* is a node
   of the input surface (index below the input's node count); a *Steiner point* is a node `recover` added. All
   arithmetic is `f64`, in mm, in the order written, with no fused multiply-add, so `recover` and O3's replay compute
   the same point.
   - *Both endpoints surface nodes, or both Steiner points*: the **rounded chord midpoint**, each coordinate
     `(u.c + v.c) / 2`.
   - *One endpoint a surface node `a`, the other a Steiner point `s`*: let `dc = s.c - a.c` for `c` in `x, y, z`,
     `d = sqrt((dx*dx + dy*dy) + dz*dz)` (the chord length) and `h = d / 2`. Let `k` be the integer for which `2^k` is
     nearest `h` (by `|2^k - h|`; exactly `2^k` for every `k`, so with `lo = 2^m`, `m = floor(log2 h)` taken exactly
     (`lo <= h < 2 * lo`), `k = m + 1` when `h > 1.5 * lo` and `k = m` otherwise, a tie going to the smaller). The
     point is `a.c + dc * (r / d)` per coordinate, `r = 2^k`; `r / d` lies in `[1/3, 2/3]`, so the point is on the chord,
     within its middle third, `r` mm from `a` before rounding. The coordinates are the rounded results (no snap). A
     chord with `d` zero is `NoProgress` (step 6c) before this is computed.
   - The rule is by the endpoints' kinds only, in 6a, 6b, 6a' and 6b' alike; a point's tag and its report are as
     before.
   c. **Located split**, never Bowyer–Watson `insert` (its cavity would remove recovered facets). Locate the point in
      the store (E4-06's walk). In a tet interior: **1-4**. On a facet interior: **2-6** (the two tets sharing it).
      On an edge interior: **n-2n** (the `n` tets around it). On a node, or within `COINCIDENT` of one: the **backstop**,
      `NoProgress { a, b, tag }` (the edge being split, by node id, and its least tag), not `InvalidSurface`: the input
      can be valid, and a split that lands on a node would repeat forever. Every other facet of the store is kept; a
      facet that is a recovered surface triangle on which the point lies (a 2-6 on one) is `InvalidSurface` (the chord
      crosses the surface: self-intersection). Each tet is `Positive`; the new node gets the next id; the point and its
      tag are appended to `steiner`.
   d. **Update the working surface**: every surface triangle incident to the split edge is replaced by its two halves
      (same tag); the edge's two halves are new surface edges, recovered by steps 4 and 5 as any other.
7. **Carve.** All surface triangles are now facets of the store. Flood from the ghost tets across every facet that is
   not a surface triangle (a set of sorted triples). The tets reached are outside and are dropped; the tets left are
   the volume, with the ghosts dropped too. Check the boundary: each surface triangle is a facet between a kept tet
   and a dropped one, wound as the surface winds it (the outward side is the dropped tet's); else `InvalidSurface`.
   The recovered surface separates inside from outside and the ghost shell is already outside, so no point-in-solid
   test is needed. (The surface has one shell, so no tet is unreachable from outside and wrongly kept.)
8. **Tag.** The boundary of the volume mesh is the list of the working surface's triangles (the surface after the
   flips, then the splits) under their tags. Node
   order: surface nodes, then Steiner points.
9. **Debug hook.** `#[cfg(debug_assertions)]`, **once per `recover` call** (not per flip or point), after step 8: run
   `rumi_validate::Validate` on the `VolumeMesh` and `assert!` the report passes (ADR-0026, as E4-06). A failure is
   a defect of this crate, not a refusal.

Degenerate cases, once each:

| Case | Where | Handling |
| -- | -- | -- |
| cospherical surface nodes (a box's corners, a cylinder's rings) | step 2 | `insphere_sos` by node index; the Delaunay diagonals may differ from the surface's, which is what recovery fixes |
| a surface edge present, a segment through a vertex | step 4 | an edge crossing with a vertex on the segment cannot happen for a manifold surface; collinear nodes on one edge are `NoProgress` via the Steiner step's node check |
| a flat face whose nodes are coplanar only to an ulp (triplet solid 0, z = -1.914: five `f64` z values over 9e-16 mm) | steps 1, 6c | axis-aligned: planarized in step 1, so the hull 4-4 applies; tilted: left as is, and the midpoint splits converge, so `NoProgress` |
| two triangles of an unprotected tag, or a valley inside one | step 1 | no pre-flip: the rule is keyed on the tag (ADR-0034); steps 3 to 6 handle the edge. A valley inside a protected tag still flips |
| a coplanar quad of two same-tag triangles (`orient3d` `Zero`) | step 1 | no flip: neither diagonal is the hull's |
| a flip whose new edge is already an edge, or whose new triangles would not keep the tag's winding | step 1 | no flip; the edge stays and steps 3 to 6 handle it |
| coplanar quad around a crossed edge | step 3 | 4-4, not 2-3 then 3-2 (the flat middle tet is `Zero`) |
| a missing in-plane edge on an exactly planar face crossing an in-plane tet edge, no facet crossed, ring of 5 to 8 (or 4 with a non-planar link), as on triplet solid 0 (CR [#1413]) | steps 3, 4, 5 | edge removal of the crossing edge; 3-2 and 4-4 cannot remove it and 2-3 has no facet to cross. Only if no link triangulation is valid does the item stay missing, and then the Steiner point (step 6) |
| a missing in-plane edge on an exactly planar face crossing an in-plane hull edge, no facet crossed (a hull ring of 5, 817 of the 851 stuck crossings on triplet solid 0; CR [#1419]) | steps 3, 4, 5 | edge removal of the hull edge, the ghost tets in the ring and the infinite vertex in the link; 4-4 stays for a planar-link ring of 4, hull rings of 4 included. The new ghost facets must be `Negative`, so a triangulation that would make the hull non-convex is skipped; if none is valid the item stays missing, and then the Steiner point (step 6) |
| flips cycle or fail | steps 4, 5 | the bound; the item is missing; policy decides Steiner or typed error |
| Schönhardt-like configuration | step 6 | a prism whose side quads each carry one protected tag is pre-flipped at step 1 to the hull's diagonals and needs no Steiner point; one tag per triangle reaches step 6, and with every tag protected: step 6a' puts one Steiner point at the chord midpoint of a protected diagonal (lowest sorted node pair first), reported with its tag; no typed error (ADR-0033) |
| a missing edge on a protected tag that crosses many facets and no edge, no unprotected edge left (triplet solid 1's `opt:0` edge (0, 5): 68 facets crossed, no flip clears it; CR [#1443]) | step 6 | the last resort, 6a': a Steiner point at its chord midpoint, reported with its tag; steps 4 and 5 repeat |
| a Steiner point on a recovered triangle | step 6c | `InvalidSurface` |
| a Steiner point within `COINCIDENT` of a node | step 6c | `NoProgress { a, b, tag }` |
| midpoint splits crowd one surface node at a small input angle (Cooke solid 2, node 749: 1598 midpoint points, split lengths falling to 0.0002 mm, ending in `NoProgress`; CR [#1543]) | step 6 | an edge between a surface node and a Steiner point splits at the concentric shell `2^k` mm from the surface node (the split position), so the splits around the node settle at fixed radii and the missing count falls |
| the chord midpoint rounds off the segment | step 6a | allowed: the point is a node of the working surface by definition; conformity is of the working surface |

## Conventions touched

- `CONVENTIONS.md`, Meshes: VTK node order, every Tet4 positively oriented, boundary triangles outward, face tags
  opaque strings (the surface's tags are kept, never renumbered).
- Right-handed frames, mm (`Point3`); no new convention, so no ADR.

## Complexity and performance budget

Delaunay store as E4-06 (O(n log n) expected). Each recovery step is local to the tets crossed by the segment or facet:
O(k) per item with the bound above, `k` small on a surface mesh. Memory O(n). No gated time budget; the debug runs of
the Cooke solids must stay tolerable (plan [#1310], Risks).

## Test plan

- `PLANAR_SNAP` and the `NoProgress` backstop: tested by the items that implement step 1 and step 6c.
- Unit: `recover.rs` pre-flip (a V-valley on a box's top face reports no flip under an unprotected tag and one flip
  `ab` to `cd` under a protected tag; a near-flat protected cap whose same-tag surface diagonals are not the hull's recovers
  with no Steiner point, its flips reported in order; a coplanar quad is not flipped; a flip whose new edge already
  exists is refused; a surface with nothing to flip returns an empty `flips` and its boundary unchanged); `recover.rs` (box surface returns `NotImplemented` in the skeleton; five-point bipyramid whose apex edge is
  missing gets it by one 2-3 flip; a box's 8 corners with fixed faces have all 18 edges after; a triangle crossed by one
  tet edge is recovered by a 3-2); `flip.rs` (2-3 on a bipyramid then 3-2 undoes it; 4-4 on an octahedron; 4-4 with two
  ghost tets on the cube; `is_closed()` and every ghost facet `Negative` after each).
- Property: none new; the Delaunay generators of E4-06 cover the store.
- Metamorphic: none.
- Oracle: O2 `property` (the bar: boundary facets equal the surface's per tag, no Steiner point); O3 `property`
  (triplet and Cooke solids: the boundary equals the surface with the reported flips replayed in order, then the
  reported Steiner points, closed form in the test; a point on a protected tag only when no unprotected split was left, ADR-0033); Schönhardt's twisted
  prism with one tag per triangle and every tag protected recovers with one Steiner point at a diagonal's midpoint,
  reported with its tag (closed form, Cheng, Dey and Shewchuk ch. 5); the same prism with single-tag side quads and every tag protected is
  pre-flipped at step 1 and recovers with no Steiner point; a constructed surface whose one unprotected edge no flip recovers
  gets one Steiner point at its midpoint. The split position (step 6): a unit test of the shell rule on a chord from a
  surface node to a Steiner point (`d = 6` gives `h = 3`, `lo = 2`, `3 > 3` false so `k = 1`, `r = 2`, `r / d = 1/3`; `d = 6.2`
  gives `k = 2`; a chord of two surface nodes gets the midpoint); the O3 replay recomputes it with the formula above
  and compares the node within `COINCIDENT`; Cooke solid 2 recovers (acceptance, [#1321]).
- Checkers run: `VolumeMesh::validate` on every result; the boundary tag-map comparison above, in
  `tests/recovery.rs`.
- Corpus impact: none.

## Decisions for approval

1. **The Steiner policy** (amended by ADR-0033): none inside the volume; on an edge with all tags unprotected, at its
   chord midpoint, not projected; a missing triangle splits its longest unprotected edge; on a protected tag only
   as the last resort, when no unprotected split is left (a missing protected edge at its chord midpoint, a missing
   triangle with no unprotected edge at its longest edge). Alternatives: a point inside a
   triangle (leaves a point off every edge, harder to mirror across solids), or interior points as a conforming Delaunay would add (the kill
   row's alternative, not W's policy).
2. **`protected` is a tag list** (`&[&str]`), not a predicate and not an `opt:` prefix match: the crate knows no optics
   (ADR-0014), and the error and the docs name the tags from data.
3. **Located split, not `insert`**, so recovered facets survive; flips and the split live beside `Triangulation`, which
   is unchanged ([#1280] stays deferred).
4. **The flip bound** `8 * k + 32` per item and `4 * triangles` Steiner points per call: generous, finite, and a cycle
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
[#1321]: https://github.com/ELEOptics/rumi/issues/1321
