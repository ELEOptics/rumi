# E4-06 ([#1226]): Delaunay core

- Status: approved 2026-10-28 ([#1245]). Amended by CR [#3630] (the user approved the sentence on 2026-12-31): the last sentence of step 3.
- Source: Bowyer, "Computing Dirichlet tessellations", Comput. J. 24 (1981); Watson, "Computing the n-dimensional
  Delaunay tessellation with application to Voronoi polytopes", Comput. J. 24 (1981); Devillers, Pion, Teillaud,
  "Walking in a triangulation", Int. J. Found. Comput. Sci. 13(2) (2002), the remembering stochastic walk; Edelsbrunner
  and Mucke, "Simulation of Simplicity", ACM Trans. Graph. 9(1) (1990); Devillers and Teillaud, "Perturbations for
  Delaunay and weighted Delaunay triangulations", Comput. Geom. 44(3) (2011), the in-sphere perturbation (the lifting
  map, which `insphere_sos` of [#1225] implements); Cheng, Dey, Shewchuk, *Delaunay Mesh Generation* (2012), ch. 4,
  the Delaunay lemma. Papers and textbooks only (`07-references.md`); no CGAL, geogram, TetGen, Gmsh or Netgen source
  is read (ADR-0002, ADR-0013, ADR-0016).
- Crate: `rumi-mesh-tet`; public entry points (ADR-0009, no bare `f64`):
  - `tetrahedralize(points: &[Point3]) -> Result<VolumeMesh, TetError>`
  - `TetError { TooFewPoints, Coincident { a: usize, b: usize }, Coplanar, NotImplemented }`, `Debug + Clone + PartialEq + Display + std::error::Error`. `a < b` are input indices.
  - Predicates used, from `rumi-predicates`: `orient3d`, `insphere`, `insphere_sos(points: [Point3; 5], ids: [usize; 5]) -> Orientation` (M1 of plan [#1220]).

## Purpose

Tetrahedralize a finite 3D point set into its Delaunay tetrahedralization, exactly: every topological decision is an
exact predicate (ADR-0007), so no tolerance decides a tet. It is the point-set half of the in-house volume mesher
(ADR-0005): boundary recovery and refinement (R6, row "Volume mesher") build on it. This item adds no
boundary recovery, no sizing and no quality control.

## Inputs and preconditions

- `points`: `Point3` in mm. Every coordinate finite and of magnitude below 1e9 mm (the hash grid of step 1 indexes
  cells of `COINCIDENT` = 1e-6 mm by `i64`); a debug build asserts it. No other precondition: duplicates, coplanar
  sets and too few points are typed refusals, not preconditions.
- Tolerance: only `rumi_core::tolerance::COINCIDENT` (1e-6 mm, distance), to refuse a coincident pair. No new constant.
  Every other decision is a predicate sign, never compared with an epsilon.
- The input index `i` of a point is its identity: it is its node index in the output and its order in the
  perturbation. The caller's order is the insertion order (no sort, no shuffle).

## Outputs and postconditions

`VolumeMesh` (`rumi-mesh`):

- `nodes` = `points`, same order and values: every input point is a node (no Steiner point, no dropped point).
- `tets`: Tet4, each positively oriented (`orient3d` of its four corners in VTK order is `Positive`). They tile the
  convex hull of the input.
- `regions`: `"delaunay"` for every tet (one region). Opaque (`CONVENTIONS.md`, Meshes).
- `boundary`: one tag, `"hull"`, holding every hull triangle, outward (counter-clockwise seen from outside, normal
  `(b - a) x (c - a)` pointing out). A caller that wants the faces split by the B-rep's tags does boundary recovery
  (row "Volume mesher"); this item has no B-rep.
- `tet_mids`, `boundary_mids`: empty (Tet4; ADR-0024).
- The mesh passes `rumi-validate`'s `VolumeMesh` checks (index, orientation, conformity, watertightness,
  manifoldness, Euler) and is the Delaunay tetrahedralization of `points`: the one in general position, and on
  cospherical points the one the perturbation of step 4 picks. The closed-form Delaunay check below is the test of it.
- Errors, all returned before any insertion, and no partial mesh is ever returned:
  - `TooFewPoints`: fewer than four points.
  - `Coincident { a, b }`: points `a < b` closer than or equal to `COINCIDENT`. The pair is the first `b` in index
    order that has an earlier point within `COINCIDENT`, with the smallest such `a`. The caller dedupes; a silent skip
    would hide a broken input (`CLAUDE.md`: no fake numbers).
  - `Coplanar`: no four points span a tet: every point is `Zero` by `orient3d` against the first non-collinear triple,
    or every triple is collinear.
  - `NotImplemented`: returned by the skeleton ([#1227]) until `tetrahedralize` is built ([#1232]); no path of the
    finished crate returns it.

### The Delaunay check (a test helper, not a public function)

`tests/common` holds it until refinement needs it (row V; not `rumi-validate`, E4-02). Given a mesh and its points, in
closed form, with every `Zero` allowed because points on the hull and cospherical sets are legal:

1. Every input point is a node.
2. No point is strictly outside a hull facet: for every `boundary` triangle `(a, b, c)` and every point `p`,
   `orient3d(a, b, c, p)` is not `Positive` (outward winding makes `Positive` the outside). With the mesh being a closed
   conforming surface, this makes the boundary the convex hull's.
3. Every interior facet is locally Delaunay: for the two tets `(f, u)` and `(f, v)` sharing facet `f`, `v` is not
   strictly inside the circumsphere of `(f, u)` and `u` is not strictly inside that of `(f, v)` (`insphere` is not
   `Positive`), one call per facet and side.

By the Delaunay lemma (Cheng, Dey, Shewchuk 2012, ch. 4), a triangulation of the convex hull in which every interior
facet is locally Delaunay is the Delaunay triangulation. The all-nodes form (no node strictly inside any tet's
circumsphere) is used only on small sets, as a cross-check of the local form.

## Algorithm

Incremental Bowyer–Watson with ghost tets (Bowyer 1981; Watson 1981; ghost tets as in the usual treatment of the
convex hull as a closed surface). A bounding super-tet is not used: removing it leaves a non-convex boundary on sets
near its faces and needs coordinates far outside the input.

1. **Refuse.** In this order:
   a. `TooFewPoints` if `n < 4`.
   b. `Coincident`: a hash grid of cell size `COINCIDENT` (cell = `floor(coordinate / COINCIDENT)` per axis, as `i64`).
   Visit the points in index order; for point `b` look in its own and the 26 neighbour cells for an earlier point
   `a` at distance `<= COINCIDENT`; the first `b` with any, and its smallest `a`, are the error. Then insert `b`.
   Two points closer than the cell size lie in neighbouring cells, so the 27 cells find every pair. The distance is
   compared once per candidate pair, a refusal threshold and not a topological decision.
   c. **First tet.** `p0` is point 0 and `p1` the first point after it (distinct from `p0` by b). `p2` is the first
   later point not collinear with `p0, p1`, and `p3` the first later point with `orient3d(p0, p1, p2, p3)` not
   `Zero`. Collinearity is the exact sign of the 2D orientation in each of the three coordinate planes, taken as
   `orient3d` of the three points with the dropped coordinate set to 0 and a fourth point at 1 on that axis (the
   signed volume is then the 2D cross product), so it goes through `rumi-predicates` (ADR-0007) and needs no new
   predicate. The three are collinear when all three signs are `Zero`. If no `p2` or no `p3` exists, `Coplanar`.
2. **Store.** A tet has four vertex ids, `0..n` or the sentinel `INF`; adjacency is the tet across each face. A tet with
   `INF` is a *ghost*: stored with `INF` last, `(a, b, c, INF)`, where `(a, b, c)` is its facet and winds outward, so
   the "tet" lies on the outside (the abstract orientation: `INF` is on the positive side of `(a, b, c)`). Every
   finite tet is stored positively oriented. The ghosts together form the closed shell over the hull, so every finite
   facet, hull or interior, is two-sided and the hull needs no removal step.
   Initial store: `(p0, p1, p2, p3)` swapped to be positive, and the four ghosts over its four facets, wound outward.
   The remaining points are then inserted in index order, skipping `p0..p3`.
3. **Locate** (Devillers, Pion, Teillaud 2002, the remembering stochastic walk). Start at the finite tet created last.
   At a tet, test its four faces in a cyclic order starting at a pseudo-random face (a fixed-seed xorshift64 inside the
   crate: the order only changes the path, never the result, and there is no `rand` dependency). For a face, `orient3d`
   of the face's three corners and `p`: `Negative` means `p` is across the face, so step across it unless that is the
   tet just left (the remembered one). `Zero` or `Positive` never steps. When no face steps, the tet is finite and
   contains `p` in its closed set (a point on a face, edge or vertex of it has `Zero`s). When the step enters a ghost,
   its facet's `orient3d` against `p` was `Negative` from inside, hence `Positive` for the ghost's outward winding: stop
   at the ghost. A closed tet containing `p` that is not a vertex has `p` strictly inside its circumsphere, so the
   walk's result is in conflict. The walk terminates on a Delaunay tetrahedralization with exact predicates (Devillers,
   Pion, Teillaud 2002). A `Zero` never steps, so the perturbation plays no part in the walk.
   A walk of more steps than the caller's limit times the tets stored ends in `TetError::Circling`, which has the search, the steps and the limit.
4. **Conflict** (the cavity test). A tet is in conflict with `p` when:
   - finite `(a, b, c, d)`: `insphere_sos([a, b, c, d, p], [ida, idb, idc, idd, idp]) == Positive`, the ids being the
     input indices. When the plain `insphere` is non-zero it is the same sign; on cospherical sets it is the Devillers
     and Teillaud perturbation of the lifting map, ordered by index, and is never `Zero` for a non-flat tet.
   - ghost `(a, b, c, INF)`: `orient3d(a, b, c, p)` is `Positive` (`p` strictly outside the hull facet's plane) — in
     conflict; `Negative` — not; `Zero` (`p` in the facet's plane) — in conflict if and only if the finite tet across
     the facet is in conflict by the finite rule. A coplanar point inside the facet's circumcircle is inside that tet's
     circumsphere, and one outside it is not, since the sphere meets the plane in the circumcircle; only the tie on the
     circle needs the perturbation.
     Any fixed total order on the points is a valid perturbation order. The input index is used because it is free and
     because a later spatial sort (not planned) would change the output on cospherical sets if the order were the
     insertion order.
5. **Cavity.** From the located tet (in conflict), flood across faces over tets in conflict. The cavity is connected and
   star-shaped about `p` because the predicates are exact and the perturbation is a genuine lifting (Devillers and
   Teillaud 2011).
6. **Re-triangulate.** For every face of a cavity tet whose neighbour is not in the cavity, take the face as three
   vertices wound so that the cavity tet's fourth vertex is on its positive side (the abstract orientation; `INF`
   counts), and add the tet `(f0, f1, f2, p)`. It is positive by the same orientation: `p` is on the cavity tet's side
   of every boundary face. If the face holds `INF`, the new tet holds `INF` and `p`: it is a ghost over the new hull
   facet, rotated by an even permutation to put `INF` last. Link each new tet to the non-cavity neighbour across its
   boundary face, and to the other new tets across the edges of the boundary by a map keyed on the sorted edge. Delete
   the cavity tets. The last new finite tet is the next walk start.
   A new finite tet is never flat: a cavity boundary face coplanar with `p` would need `p` inside the circumcircle of
   the face for the cavity tet and outside it for the neighbour, which the shared circle excludes, and the ghost rule of
   step 4 is what keeps it for hull faces. A debug build asserts `orient3d` of every new finite tet is `Positive`.
7. **Output.** Nodes are `points`. The live finite tets are `tets`, with region `"delaunay"`. Every ghost `(a, b, c, INF)` gives the hull triangle `[a, b, c]` under tag `"hull"`. Debug builds then run the `rumi-validate` hook (below).

Degenerate cases, once each:

| Case | Where | Handling |
| -- | -- | -- |
| duplicate or near-duplicate point | step 1b | `Coincident`, before insertion |
| fewer than 4 points; all collinear; all coplanar | step 1a, 1c | `TooFewPoints`, `Coplanar` |
| `p` on a face, edge or vertex of the located tet | step 3 | no step on `Zero`; the tet contains `p`; vertices excluded by 1b |
| `p` cospherical with a tet (grid, sphere points, cube corners) | step 4 | `insphere_sos` by input index |
| `p` in a hull facet's plane (grid, cube) | step 4 | ghost `Zero` rule through the finite tet across |
| `p` outside the hull | steps 3, 4 | the ghost is `Positive`: the cavity grows over the ghosts and the hull is rebuilt |
| a flat tet, an invariant breach | step 6 | not produced; the debug assert and the `rumi-validate` orientation check catch it |

### The debug hook

`#[cfg(debug_assertions)]`, once per `tetrahedralize` call (not per insertion), after step 7: run
`rumi_validate::Validate` on the `VolumeMesh` and `debug_assert!` the report passes, as ADR-0026 describes and as
`rumi-mesh-surf` does. `rumi-validate` is a `dependency` of the crate for this, as of `rumi-mesh-surf`. A failing
report is a bug in this crate, not a refusal of the caller's input, which is why it is an assertion and not a
`TetError` (see "Decisions for approval").

## Conventions touched

- `CONVENTIONS.md`, Meshes: VTK node order, every Tet4 positively oriented, boundary triangles outward, face tags
  opaque strings. The tag `"hull"` and region `"delaunay"` are this crate's; boundary recovery replaces them with the
  B-rep's tags.
- Right-handed frames, mm (`Point3`); no new convention, so no ADR.

## Complexity and performance budget

Expected O(n log n) time for points in random order (walk and cavity sizes are constant in expectation, Devillers,
Pion, Teillaud 2002); worst case O(n^2), reached by adversarial insertion orders, with no mitigation in this item (no
spatial sort). O(n) memory. There is no gated time budget. The throughput is measured, not asserted: the example
`random_points` prints `tets/min` at 10^5 points (plan [#1220], O3), recorded in the plan's Change log. It is
ADR-0005's first evidence; the verdict stays with row "Volume mesher". The orchestrator-side gate stays fast: the
acceptance tests use 1000 points or fewer.

## Test plan

- Unit:
  - `insphere`, `insphere_sos`: the plan's M1 items.
  - The tet store: four points give 1 finite and 4 ghost tets, every facet two-sided ([#1229]).
  - Insertion: five points in general position give 4 tets when one is inside the hull of the other four, else 2 or 3
    by the closed-form configuration (two tets sharing a facet, or three sharing an edge); a point outside the hull
    grows it and the ghost shell stays closed ([#1230]).
  - Walk: on a hand-built 5-tet star each query point is located in the tet that contains it ([#1231]).
  - The Delaunay check: two tets across a non-locally-Delaunay facet fail, the flipped pair passes, a cospherical pair
    passes ([#1228]).
  - Refusals: 3 points, two points `COINCIDENT` apart, all collinear, all coplanar, each the matching error.
- Property (named generators from `rumi-validate::gen` where one fits, else a `proptest` strategy in `tests/common`):
  uniform random points; the Delaunay check and `Check::` set on every result. Insertion-order independence is not
  claimed for cospherical sets.
- Metamorphic: permuting a general-position set (the grid is not one) gives the same tet set as sorted quadruples of the
  points' coordinates, not of indices.
- Oracle: O2 `property` (the Delaunay lemma, above). O3 `reference` Gmsh 4.15.2 `gmsh.algorithm.tetrahedralize`,
  manual, not gated: the tet sets of 200 and 10^4 uniform random points equal as sets of sorted node quadruples;
  where Gmsh's output has zero-volume tets (degenerate sets) it is not compared.
- Checkers run: `VolumeMesh::validate` on every result (index, orientation, conformity, watertightness, manifoldness,
  Euler) and the Delaunay check above, in `tests/acceptance.rs`: `uniform_random_is_delaunay`, `grid_is_delaunay`,
  `sphere_is_delaunay`, `cube_with_centre_is_delaunay`, `refusals_are_typed`.
- Corpus impact: none.

## Decisions for approval

1. **The debug hook is an assertion**, not a `TetError` variant: the plan fixes `TetError` at four variants, and a
   failing report is a defect of this crate, not an input. `rumi-mesh-surf` returns `Error::Failed` because it returns
   `rumi_core::Error`; this crate has its own error type. Alternative: a fifth variant `Failed { detail }`.
2. **Boundary tag `"hull"` and region `"delaunay"`**: placeholder tags until boundary recovery maps tets to the B-rep's.
3. **`NotImplemented` stays in `TetError`** though the finished crate never returns it, so M2's skeleton ([#1227])
   compiles against the final type; a later item may drop it.
4. **Coordinates beyond 1e9 mm are a precondition**, not an error (the `i64` cell index), as the mesher is for mm-scale
   sets (plan [#1220], Non-goals).

## Out of scope

- Boundary recovery, refinement, sliver removal, Tet10, sizing fields, the corpus and the scoreboard (E4-07–E4-12,
  E1-08): row "Volume mesher".
- `incircle` and the 2D CDT (E4-13; `rumi-mesh-surf` uses spade, ADR-0031).
- A `Mesher` implementation, a `rumi` CLI tool or MCP tool, and a `rumi-jobs` run (ADR-0010): no outcome needs one
  before boundary recovery.
- The Delaunay check in `rumi-validate` (E4-02's property): a test helper until refinement.
- A spatial sort (BRIO, Hilbert), parallel insertion, point removal, and weighted (regular) triangulation.
- Non-finite coordinates and coordinates beyond 1e9 mm (preconditions above).
- Any Gmsh oracle script or change to `agent_docs/oracles/gmsh.md`: the Gmsh comparison is manual.

[#1220]: https://github.com/ELEOptics/rumi/issues/1220
[#1225]: https://github.com/ELEOptics/rumi/issues/1225
[#1226]: https://github.com/ELEOptics/rumi/issues/1226
[#1227]: https://github.com/ELEOptics/rumi/issues/1227
[#1228]: https://github.com/ELEOptics/rumi/issues/1228
[#1229]: https://github.com/ELEOptics/rumi/issues/1229
[#1230]: https://github.com/ELEOptics/rumi/issues/1230
[#1231]: https://github.com/ELEOptics/rumi/issues/1231
[#1232]: https://github.com/ELEOptics/rumi/issues/1232
[#1245]: https://github.com/ELEOptics/rumi/issues/1245
[#3630]: https://github.com/ELEOptics/rumi/issues/3630
