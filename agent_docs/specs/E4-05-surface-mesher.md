# E4-05 ([#1081]): Surface mesher

- Status: approved 2026-10-24 ([#1106])
- Amended: plan [#2051] ([#2054]): the `mesh-surf gap` error, the chord gate on a face's largest edge or vertex tolerance (ADR-0045); the user approves it on [#2054] (ADR-0012)
- Amended: plan [#2351] ([#2353]): `Params.sizing` (every edge cut into equal pieces of at most a maximum length, spade's maximum area, a step-6 3D-angle rule, an intrinsic flip pass, a projected chart for a face with a pole), step 4's scaling held beside the CDT on every path; the user approves it on [#2353] (ADR-0012)
- Source: Chew, "Constrained Delaunay triangulations", Algorithmica 4 (1989); Ruppert, "A Delaunay refinement
  algorithm for quality 2-dimensional mesh generation", J. Algorithms 18 (1995); Shewchuk, "Delaunay refinement
  algorithms for triangular mesh generation", Comput. Geom. 22 (2002); the sag of a chord on a circle of radius R,
  `s = R (1 - cos(theta / 2))` (any geometry text); spade 2.15.1's own docs and source (MIT OR Apache-2.0,
  `delaunay_core/refinement.rs`, `cdt.rs`); Onshape REST API 1.222, `getPartStudioFaces` (`GET /partstudios/d/{did}/{wvm}/{wvmid}/e/{eid}/tessellatedfaces`).
  No Gmsh, OCCT (BRepMesh), Netgen or Triangle source is read (ADR-0002, ADR-0016); truck-meshalgo (Apache-2.0) may be
  read as a design reference.
- Crate: `rumi-mesh-surf`; public entry points (ADR-0009, no bare `f64`):
  - `mesh(brep: &Brep, solid: SolidId, params: &Params) -> Result<SurfaceMesh, Error>`
  - `Params { chord: DistTol, angle: AngTol, max_points_per_face: usize, sizing: Option<Sizing> }` with
    `Params::default()` from `rumi_core::tolerance::{MESH_CHORD, MESH_ANGLE}`, `DEFAULT_FACE_BUDGET` and
    `sizing: None`
  - `Sizing { max_edge: Length, min_angle: Angle }` (`rumi_core` newtypes, ADR-0009): both fields are required, with no
    default and no `rumi_core::tolerance` constant (the caller's size and floor, as `RadiusEdge` is for the volume
    mesher)
  - `rumi_mesh::SurfaceMesh { nodes: Vec<Point3>, boundary: BTreeMap<String, Vec<[usize; 3]>>, shells: Vec<Vec<String>> }`:
    the same shape as `VolumeMesh::boundary` (triangles by face tag, outward), and the face tags of each shell, outer
    shell first, so a checker can take one shell's volume.
  - `Error` is `rumi_core::Error`: `Failed { what: "mesh-surf <stage>", detail }` and `NotImplemented { what }`.

## Purpose

Mesh the boundary of a `rumi-brep` solid into a watertight triangle surface whose triangles carry the B-rep face tags,
within a chord tolerance of the true surface, made in-house (ADR-0005). The volume mesher (R6) consumes it. Edge-first:
every B-rep edge is sampled once, and every face is triangulated in its own `(u, v)` plane with those samples as fixed
boundary nodes, so two faces that share an edge share its nodes and the mesh is closed by construction, with no node
merge by coordinate.

## Inputs and preconditions

- A `Brep` that passes `Check::BREP` (a debug build of `rumi-step` runs it) and a `SolidId` of it. Loops close in
  `(u, v)` after shifting by whole periods of a closed surface (E3-05, Inputs). The outer loop of a face runs with the
  material on the left seen along the outward normal (E3-05; `CONVENTIONS.md`).
- `Params`: `chord` is the largest distance from the true surface to a triangle at its centroid and the largest sag of
  an edge's chord; `angle` is the largest angle between the face normals at two corners of one triangle, and between
  tangents of one edge segment's test points. Both must be finite and above zero, else `Failed { what: "mesh-surf params" }`. `max_points_per_face` is the insertion budget (below).
  `sizing`, when `Some`: `max_edge` (`h`) must be finite and above zero, and `min_angle` finite, above zero and at most
  30 degrees (an angle above 30 degrees is out of reach of inserting circumcentres beside constraint edges that are
  never split; step 6), else `Failed { what: "mesh-surf params" }` with the same detail style. `None` is the default
  path: nothing below marked *sized* runs, and the mesh is the one the unamended spec produced, apart from step 4's
  scaling. `chord` and `angle` keep their meaning when sized: they bound the sag and the normal turn on top of
  `sizing`, so a sized mesh meets all four, and the count of equal pieces of an edge is the least one that meets `h`,
  the sag rule and the angle rule together (step 2). `min_angle` drives step 6's 3D-angle rule and nothing else: spade's
  own angle limit is off (step 5).
- Tolerances by name, all from `rumi_core::tolerance`:
  - `MESH_CHORD` (`DistTol`, 0.01 mm) and `MESH_ANGLE` (`AngTol`, 0.3 rad), the defaults;
  - `MESH_OCCT_REL` (`RelTol`, 5e-3), the bound on O3's area and volume match, used by tests only;
  - `BREP_DEFAULT`, the edge tolerance of an edge that has none; `Edge.tolerance` otherwise, for the pull-back test;
  - `KNOT_ROUND_OFF`, a parameter within it of a domain end is the end; `COINCIDENT` for the surface checks.
    `DEFAULT_FACE_BUDGET` (a count, not a tolerance) lives in `rumi-mesh-surf` (below).
- `AngTol` is the type `CONVENTIONS.md`, Tolerances, names, and `rumi_core::tolerance` does not have it yet. The crate
  item that first needs it (`Params::angle`, plan #1077 M2) adds it beside `DistTol`, in rad, with a checked
  constructor and an accessor, and the constants item then adds `MESH_ANGLE`.

## Outputs and postconditions

- A `SurfaceMesh` that passes `Check::SURFACE` (plan [#1077], M2: each undirected edge in exactly two triangles of
  opposite direction; no two nodes within `COINCIDENT`; signed volume above zero per shell; V - E + F = 2 per shell
  of genus 0, from the shell's declared genus otherwise). The debug build of `mesh` runs them before it returns.
- One key in `boundary` per distinct face tag of the solid's faces (the tag rule below), each with at least one
  triangle. `shells[k]` lists the keys of shell `k`'s faces.
- Triangle `[a, b, c]` runs counter-clockwise seen from outside: its normal `(b - a) x (c - a)` points along the
  outward face normal (`Face::reversed` applied).
- Every node lies on its face: edge nodes are the edge's curve samples (on the face within the edge tolerance, which
  `PcurveOnEdge` bounds); interior nodes are `S(u, v)` exactly. Every triangle's centroid lies within `chord` of the
  face (per-triangle rule of the insertion loop) and every edge segment's sag is within `chord`.
- Errors: `Failed` for a numerical failure (an inversion that does not converge, a loop that crosses itself in `(u, v)`,
  a face that is over its insertion budget, a generated tag that collides with a given one, a non-finite value);
  the detail names the face index. `Failed { what: "mesh-surf gap", detail }` for a face whose largest edge or vertex
  tolerance exceeds `params.chord` (ADR-0045): the detail names the face, the entity (`edge <i>` or `vertex <i>`), its
  tolerance, the chord it would need (that tolerance) and `read_healed`. The gate fires at `mesh`'s entry, before any
  sample, so no partial mesh exists; it adds no `rumi-core::tolerance` constant, reading the caller's chord.
  `NotImplemented` for the unsupported forms listed under "Out of scope".
  A partial mesh is never returned.

### Tag rule (ADR-0032)

A face's key is `Face::tag` when it is `Some`, else `brep:<FaceId::index()>`. Two faces with the same given tag share a
key. A given tag equal to a generated one is `Failed`. `CONVENTIONS.md`, Meshes, carries the line.

## Algorithm

1. **Collect.** Take the solid's shells and their faces. Refuse (`NotImplemented`) a face with a `LoopKind::Slit` loop
   or a `TrimKind::Slit` trim. Build the tag table. Allocate a node per `VertexId` used by the solid, in vertex-index
   order, at `Vertex::point`.
2. **Sample each edge once** (edge-first; ADR-0005; roadmap Risks). For `edge` with curve `C` over `edge.domain`,
   cut the domain at the curve's knots inside it; then for each piece with parameters `[a, b]` take the five
   test parameters `a + k (b - a) / 4`, k = 0..4. The piece is accepted when
   - the distance from `C` at the test parameters k = 1, 2, 3 to the segment `C(a)..C(b)` is at most `chord`;
   - the largest angle between the tangents (`edge_tangent`, E3-05) at any two of the five test parameters is at most
     `angle`;
   - and `C(a)` and `C(b)` are not the same point (a closed piece is always bisected: its sag against a zero-length
     segment is undefined).
     Otherwise bisect at the midpoint and test both halves; the depth is limited to 24, past it `Failed`. A straight edge
     is therefore two nodes, a circle of radius R is the fewest equal arcs with `R (1 - cos(theta/2)) <= chord` (and
     `theta <= angle`). *Sized:* each edge is cut into `n` pieces of equal arc length instead (no knot cut, no bisection
     first), `n` the least integer at or above `ceil(L / h)`, `L` the edge's arc length, for which every piece is
     accepted by the three acceptances above and by a fourth, the chord `|C(a)C(b)|` is at most `h`. `L` and the cut
     points are read off a fixed fine polyline of the edge (#2373's spike used 4000 chords), so the pieces are equal to
     that polyline's accuracy; the acceptance tests measure the chord. The search for `n` stops at 64 times
     `ceil(L / h)`; a piece that is still refused there (a tangent break inside it) is bisected by the rule above, with
     the same depth limit of 24 and the same closed-piece rule. The cut is run once per edge and cached by `EdgeId`, so
     both faces of an edge still share its nodes. The pieces are not graded: an edge next to a feature much smaller
     than `h` keeps pieces of about `h` there (edge grading is out of scope). Reading of #2373: this cut puts barrel at
     8370 nodes against power-of-two bisection's 9341, and the chord, not `h`, sets most of a curved edge's piece length. Interior sample points get one node each; the end samples are the vertex nodes (step 1). The
     sample list is cached by `EdgeId`: its parameters, 3D points and node ids, in the edge's own direction.
3. **Pull each loop into `(u, v)`.** For trim `T` over edge `E`, the parameters of edge sample `t` on the pcurve are the
   linear map the checker `PcurveOnEdge` validates: `s = T.domain.0 + (t - E.domain.0) / (E.domain.1 - E.domain.0) * (T.domain.1 - T.domain.0)`, flipped end for end when `T.reversed`. Evaluate the pcurve at `s` for `uv`. Check
   `|S(uv) - C(t)| <= max(E.tolerance, BREP_DEFAULT)`; for a sample that misses by more, invert: `Surface::invert` from
   `uv` as the seed, and `Failed` if it does not converge or the inverted point is still farther than the tolerance
   (never a silent snap; the Risks table of plan [#1077]). Edge samples are traversed in loop order, so the trim's list is
   the edge's list or its reverse.
   - **Closed surfaces.** Within a loop, shift each trim's `uv` by whole periods (`query::surface_periods`,
     `query::wrap_period`; spec E1-06, E3-05) so consecutive trims join continuously; the loop is then closed in the
     unwrapped `(u, v)` plane, which may leave the knot range (the O1 sector). A hole loop is shifted by whole periods
     to the copy whose first point is nearest the outer loop's `(u, v)` bounding-box centre. The surface and its normal
     are always evaluated at `wrap_period(uv)`.
   - **Seam.** The seam edge appears in two trims of one loop (`TrimKind::Seam`), at both ends of the period. Its samples
     are one list; each use has its own `(u, v)` point, and both points map to the same node id.
   - **Singular trim** (`TrimKind::Singular`, a pole): it has no edge. It is the constraint segment between the `uv` of
     the previous and the next trim at the pole; both endpoints, and any other CDT point at that `v`, map to the pole's
     vertex node. A triangle that then has two equal node ids is dropped (see step 6).
     Every CDT point carries `(u, v)` and the mesh node id it stands for.
4. **Constrained triangulation.** On every path, sized or not: scale `u` and `v` by the mean `|S_u|` and `|S_v|` on a
   3 x 3 grid over the bounding box of the outer loop's `(u, v)` points (the loop after step 3's period shifts, not
   every loop's box), for the CDT only (the stored `uv` is unscaled), so the Delaunay property is near the 3D one on a
   stretched patch. The scale is held beside the CDT as one pair `(k_u, k_v)` per face with `to_cdt` and `to_uv`
   conversions, and every read of a CDT position as a `(u, v)` (the locate and insert of step 6, the lift of added
   vertices, the classification's bad-triangle test) goes through `to_uv`, so no site converts on its own. A scale
   that is not finite and above zero is `Failed`. Insert the loops' points into a `spade::ConstrainedDelaunayTriangulation<Point2<f64>>`; two points
   at the same `uv` are one vertex (spade merges them, keep both node ids when they agree and `Failed` when they do
   not). Add each loop segment with `can_add_constraint` first; a refusal means the loop crosses itself or another loop
   in `(u, v)` and is `Failed`.
   *Sized, a face with a singular trim (a pole): triangulated in a projected chart, not in `(u, v)`.* Let `n` be the
   mean of the face normals (`face_normal`, `Face::reversed` applied, so outward) at the face's boundary vertices, `o`
   the pole's node and `(e1, e2, n)` a right-handed frame. A node `x` is the chart point `((x - o) . e1, (x - o) . e2)`
   (orthographic projection along `n` onto the tangent plane at the pole, in mm, so no scale `(k_u, k_v)` is used on
   this face). The chart's CDT takes the face's loop nodes, so the pole is one ordinary interior point and a node seen
   at two `(u, v)` points (the pole's, a seam's) is one chart point. A loop segment whose two nodes occur an odd number
   of times among the face's trims is a constraint; a segment that occurs twice (the seam, traversed once per trim) and
   a segment with equal ends (the singular trim) are not, so the seam is an interior line of the chart and its nodes
   are ordinary vertices. Steps 5 and 6 run on this CDT. A point the chart adds is lifted: a height above the tangent
   plane from the mean of its already-lifted neighbours, the 3D target `o + x e1 + y e2 + z n`, `query::closest_point`
   to that target for the seed, then Newton on the two equations "the chart point of `S(u, v)` is `(x, y)`" (the
   Jacobian is `(e_i . S_u, e_i . S_v)`), at most 30 iterations; the node is `S(wrap(u, v))`, and a lift that ends more
   than `COINCIDENT` from `(x, y)` is `Failed`. Chart triangles are counter-clockwise seen along `n`, which is outward,
   so step 7 does not swap for `Face::reversed` on a chart face. The chart is a graph over the tangent plane, which
   holds where the surface normal stays well inside 90 degrees of `n`; the condition is checked, not assumed:
   - a face with more than one singular trim (a whole sphere's two poles) is
     `NotImplemented { what: "rumi_mesh_surf::mesh: sized face with more than one pole" }`;
   - a face whose normal at any boundary vertex makes 45 degrees or more with `n` (a cap wider than 45 degrees of
     half-width, a hemisphere) is `NotImplemented { what: "rumi_mesh_surf::mesh: sized pole face wider than its chart" }`.
     The 45 degrees is a choice: the radial direction is foreshortened by `cos` of the tilt, 0.71 there, and lens 1's
     caps, the only ones run (#2371), are about 18 degrees (0.95);
   - after step 6, a chart triangle whose lifted 3D normal has a non-positive component along `n` is `Failed`.
   A non-spherical pole (a cone's apex) is not refused: the chart reads normals, not the surface kind, but none has
   run. With `sizing: None` a face with a pole is triangulated in `(u, v)` as before, and this paragraph does not apply.
5. **Classify** by `refine(RefinementParameters::default().keep_constraint_edges().with_max_additional_vertices(0) .exclude_outer_faces(true))`: spade marks the faces outside the constraints by odd winding in
   `RefinementResult::excluded_faces`, holes included, and with zero additional vertices adds none and splits no
   constraint (spade's `refine`, `cdt.rs`). Keep the others. This is the only classification: no ray cast, no
   `bbox` winding.
   *Sized:* the same call with spade's angle limit off (`with_angle_limit(AngleLimit::from_rad(0.0))`),
   `with_max_allowed_area(1.5 * (sqrt(3) / 4) * h^2)` and `with_max_additional_vertices(max_points_per_face - n)`, `n`
   the points the face has added so far (step 6's, a chart lift's and an earlier call's). The area is in the scaled
   plane (the chart, on a chart face), where a unit is about 1 mm, so it is a 3D area, a fixed 1.5 times an equilateral
   triangle's on `h`, with no calibration. spade bounds area only, so an equilateral triangle at that area has edges of
   about `1.22 h` (`sqrt(1.5) h`); `max_edge` bounds the boundary pieces (step 2) and nothing bounds an interior edge as
   a rule. A triangle at or over `min_angle` has a longest edge of at most `2 sqrt(A / tan(min_angle))` for area `A`
   (about `2.1 h` at 30 degrees; worked out from the area of the thinnest such triangle, not measured), and a triangle
   under it, which can touch a constraint edge, has no bound. Measured only at area 1 times the equilateral's, on the old cut (#2373): interior edges had a 95th percentile of
   1.09 `h` on barrel and 1.07 `h` on Cooke Lens 1; at 1.5 times none was recorded. spade's limit is off because it cost barrel 11 percent
   of its nodes and Cooke Lens 1 4 percent without removing the under-floor triangles beside constraint edges (#2373,
   the limit-off reading); the floor is step 6's. Constraint edges are still kept, so a segment is never split. Each
   vertex spade adds is lifted: a new node id from `node_of.len()` on, at `S(wrap(to_uv(p)))` with `uv` the stored
   unscaled point (a chart face: the chart's lift, step 4). A call that returns `refinement_complete == false` is
   `Failed { what: "mesh-surf face", detail: "face <i> over its insertion budget of <n>" }`, the budget error of step
   6e: spade ran out of vertices before the area held. The classification's `excluded_faces` is read from the final
   call. With `sizing: None` the call is the one above (zero additional vertices); nothing else changes.
   *Sized, the sequence:* step 5, then step 6, then step 5, and so on, until a step-5 call adds no vertex. The mesh
   that ends it is one step 6 last accepted and spade then left alone (#2373: without the repeat an area above 1 times
   the equilateral's breaks the chord on barrel). Every point added counts toward the budget, so a sequence that does
   not settle ends in the budget error, never in a silent stop; inside step 6, (a) is the zero-vertex classification
   above.
6. **Insertion loop** (Chew 1989, Ruppert 1995's insertion of a triangle's centre, driven by 3D sag instead of
   circumradius ratio; spade refines by `uv` area and angle only and is blind to sag). Repeat:
   a. classify (step 5);
   b. for each kept triangle, let `G` be the mean of its three lifted corners and `c` the mean of its three `uv`
   corners; the triangle is *bad* when `|S(wrap(c)) - G| > chord`, or the largest angle between the unit normals at
   its three corners (`face_normal`, with `Face::reversed` applied) exceeds `angle`;
   c. with none bad, stop;
   d. for each bad triangle in index order, `locate(c)` in the CDT; insert it when the result is `OnFace`; skip it for
   `OnEdge` (a constraint edge: never split a boundary, which the neighbouring face shares) and `OnVertex`; a point
   that falls into a face since marked excluded is skipped. A new point gets a new node id and the position `S(wrap(c))`;
   e. count the inserted points; if the count passes `max_points_per_face`, return `Failed { what: "mesh-surf face",    detail: "face <i> over its insertion budget of <n>" }`. This is the kill signal of plan [#1077]'s Risks table:
   a face that does not meet the chord without a point on a trim boundary.
   Termination: each insertion halves a triangle's `uv` area at least, so on a surface of bounded curvature the sag
   falls as the square of the size and the loop ends; the budget stops the rest. A triangle whose `uv` edge is below
   `KNOT_ROUND_OFF` times the domain size is not split (counted as bad and left, then reported as the budget error).
   *Sized:* the loop runs between the step-5 calls (step 5's sequence), on the face's CDT, or the chart's.
   - **Chord read.** The sag test of (b) reads the surface at the uv centroid, `|S(wrap(c)) - G|`, as above, on a face
     in `(u, v)`. A chart face has no uv centroid (a seam and a pole make the average of its corners' `(u, v)` meaningless),
     so there the test reads `query::closest_point` from `G` and a triangle that fails it gets its centroid's chart
     point inserted (lifted as in step 4). The two reads are the two that #2373's runs used on those faces; they differ by
     up to about 0.003 mm on the same triangle (barrel's closest-point read has 2 triangles at up to 0.0118 mm over the
     0.01 chord after the loop), so a test of the sag by `closest_point` records its maximum and does not bound it by
     `chord`. The normal-turn test of (b) runs on a chart face too, its normals from `face_normal` at the corners' lifted
     `(u, v)`; the pole corner's normal is skipped (undefined). It never binds on lens 1 (at most 1.95 degrees against 17.19).
   - **3D-angle rule.** A second bad test: a kept triangle is bad when its smallest angle, in 3D from its three lifted
     corners, is under `min_angle`. A triangle bad by sag or normal gets its centroid as above; one bad by angle only
     gets its 3D circumcentre, inverted to `uv` by `Surface::invert` seeded from the triangle's `uv` centroid
     (`query::closest_point` costs about 1 ms a call and a lens run did not finish with it, #2352), and on a chart
     face projected into the chart and lifted as in step 4. It is inserted under (d)'s rules (`OnFace` only, never on a
     constraint edge, never on a vertex). It is skipped when `invert` does not converge or when it lands in no kept
     triangle of the face. The circumcentre removes a small angle where the centroid of a skinny triangle leaves
     skinny children (Ruppert 1995).
   - **An encroaching circumcentre.** Ruppert splits a boundary segment whose diametral circle a circumcentre falls in;
     this mesher never splits a constraint (the neighbouring face shares it). A circumcentre that encroaches a boundary
     piece is inserted like any other if it lands `OnFace`; the piece is not split and the triangle's corner at the
     piece's node can stay under `min_angle`. The loop ends when no triangle is bad, when every bad one was skipped, or
     when a round leaves the count of bad triangles no lower; triangles left under `min_angle` are not an error.
     Whether this reaches the two triangles that break the 2.5 radius-edge bar on barrel once spade's limit is off
     (2.64 and 2.52, each with one boundary piece and its smallest angle at that piece's node, #2373) is untested:
     the reading that found them ran no 3D-angle rule. Plan [#2351] M2 measures it, and a triangle over the bar that
     remains is a change request (splitting boundary pieces, or grading), not a wider bar and not a looser `min_angle`.
   - **The loop's end.** The budget (e) counts these points too; a chart lift counts as a point.
   - **Flip pass.** After the loop and the drop below, on each face's triangles: an interior edge, one shared by two of
     the face's triangles that is not a boundary piece (a loop segment whose nodes occur an odd number of times among
     the face's trims) and, on a face in `(u, v)`, not a seam piece, is flipped when the two angles opposite it, measured
     in 3D from the four lifted corners, sum to more than 180 degrees and its quad is convex, meaning both new triangles
     have a positive normal along the sum of the two old normals; an edge whose new diagonal already exists is not
     flipped. On a chart face the seam is interior and flips like any edge. Passes repeat until none flips, at most 200,
     the 200th that still flips being `Failed`. A flip adds no node. Reading of #2373: on lens 1 it clears the one Steiner
     point `recover` added, with 33 flips and 2109 nodes unchanged, and every other input kept 0. The chart's edge is
     Delaunay in the plane but not on the sphere (the opposite angles sum to 184.4 degrees there), because projection
     foreshortens the radial direction by `cos` of the tilt.
   Then drop each kept triangle with two equal node ids (a pole sliver: its two other edges coincide in 3D, so its
   neighbours become mates), and with area zero in `uv` (cannot occur after step 5; `Failed` if it does).
7. **Lift and orient.** A triangle is `[a, b, c]` of its three vertices' node ids in the CDT's counter-clockwise order,
   which is `(S_u x S_v)`-positive in the surface; when `Face::reversed`, swap `b` and `c`.
8. **Assemble.** Collect the nodes (vertex nodes, edge nodes, interior nodes) in creation order; append each face's
   triangles to its tag's list; set `shells`. In a debug build run `Check::SURFACE` and return `Failed` if one fails.
   Node identity comes from the edge cache, never from a coordinate merge: a merge could weld nodes of different edges
   (the Gmsh path's hazard, [#711]).

### Why the mesh is closed

Every interior edge of a face's triangulation is shared by two of its triangles. Every boundary segment of a face is a
segment between consecutive samples of one edge, constrained in the CDT (`keep_constraint_edges`, never split), and the
two faces that meet at the edge use the same sample list with the same node ids, in opposite directions. The pole
sliver is the one place a segment is dropped, and its neighbours then share the surviving edge.

## Conventions touched

`CONVENTIONS.md`: right-handed frames and outward normals (orientation by `Face::reversed`); mm and rad; the surface
parameter domain is the knot range (the unwrapped plane is a working copy, never stored); VTK node order and Tri3 =
VTK_TRIANGLE 5 for the writer; mesh face tags are `rumi-brep` face tags, never renumbered, with the ADR-0032 line for an
untagged face. Exact predicates (ADR-0007, ADR-0031): spade's own predicates decide the CDT's orientation and in-circle;
rumi's decisions (the surface checks' signed volume, the loop orientation) go through `rumi-predicates`. No new
convention beyond ADR-0032.

## Tolerance constants

All in `rumi_core::tolerance`, each with unit, kind and a justification comment, added by plan [#1077]'s M3.

- `MESH_CHORD` = 0.01 mm (`DistTol`). The sag of a flat facet of edge L on a sphere of radius R is `L^2 / (8 R)`, so
  at 0.01 mm a 25 mm radius (the triplet's smallest optical radius) takes segments of `sqrt(8 R s) = 1.4 mm`, about
  1000 triangles a face; the Cooke's 6460 mm^2 total area gives tens of thousands of triangles, so each golden
  tessellation is far under the 5 MB fixture limit (E0-05). It is a quarter of `FACET_SAG` (0.04 mm), the Gmsh path's
  bound, because this mesher controls the sag and Gmsh only its edge size.
- `MESH_ANGLE` = 0.3 rad (`AngTol`). For chord `s` and radius `R` the sag rule gives a corner angle
  `theta = sqrt(8 s / R)`, which equals 0.3 rad only at `R = 0.9 mm`, so the angle binds on the finest features
  (fillets under 1 mm) and is inactive on a lens. It is the backstop for a patch whose sag test passes by cancellation
  (a saddle).
- `MESH_OCCT_REL` = 5e-3 (`RelTol`). The bound on a mesh's area and volume against OCCT's `<stem>.mass.json` for a solid
  without a B-spline face. An inscribed polyhedron lies inside the solid, by at most `chord` everywhere on a curved
  face, so the volume deficit is at most `chord * A_curved` and the relative deficit at most `chord * A / V`; a sphere
  of radius R has `A / V = 3 / R`, so `3 chord / R` = 3e-3 at R = 10 mm (the `sphere` fixture, the smallest curved
  radius among the analytic fixtures, to be confirmed against `cutters` and `overlap3` by the constants item). The area
  deficit of the same mesh is at most `chord / (2 R)` relative on a sphere, below it. 5e-3 is 1.7 times the volume
  bound. A solid with a B-spline face or a fitted pcurve (`triplet`, the Cooke) is compared at
  `MASS_OCCT_BSPLINE_REL` (1e-2, ADR-0029), where that is larger, routed as `rumi-step`'s `fixtures.rs` routes it. If
  a fixture exceeds the bound, that is a finding for a CR, not a reason to widen it.
- `DEFAULT_FACE_BUDGET` = 100 000 inserted points per face (a count: it lives in `rumi-mesh-surf`). At 0.01 mm the
  densest face estimated above needs about 1000 inserted points; the budget is two decades above, so a face over it is
  mis-sampled or degenerate, not large. The constants item measures the largest insertion count over the fixtures and
  records it here.

## Onshape tolerance mapping (O4)

`getPartStudioFaces` takes `chordTolerance`, `angleTolerance`, `maxFacetWidth` (numbers; no unit or default documented
in the OpenAPI document), and coordinates are in meters. `tools/oracle-onshape/tess.py` (E3-11) sends
`chordTolerance` = the golden chord in meters, `angleTolerance` = the golden angle in rad, `maxFacetWidth` unset, and
converts vertices to mm. The units of the tolerances are not stated by Onshape, so `tess.py` pins them from the live
run and refuses to write a golden unless the `sphere` fixture's facet vertices lie on r = 10 mm (within `COINCIDENT`
times 10) and its facets' sag, from the vertices, is at most the requested chord times 1.5; a tolerance read in the
wrong unit fails one of the two.

**Golden chord:** the goldens are taken at `MESH_CHORD` and `MESH_ANGLE`; the size above puts the Cooke's file under
1 MB. If it is over 5 MB the item stops and returns a CR (plan [#1077], Risks).

**O4's comparison:** per part by STEP product name (Onshape face ids do not map to B-rep faces without E3-09 v2), the
symmetric distance between rumi's vertices and Onshape's facets is at most `2 * chord` (each lies within `chord` of the
true surface), and the areas agree within `MESH_OCCT_REL`, or `MASS_OCCT_BSPLINE_REL` for a solid with a B-spline face
(ADR-0030).

## Complexity and performance budget

Edge sampling is linear in the samples. A face is `O(n log n)` for `n` points in spade's CDT, with `O(n)` per insertion
round in the classification (`refine` walks every face): the loop runs in rounds, each round one `refine`, and rounds are
few (the sag falls as the square of the size; the budget bounds the rest). Budget: the bar meshes in well under a
second; each fixture in the debug test build in under 60 s, the Cooke last; the run time is reported, not asserted.

## Test plan

- Unit: a straight edge is two nodes; a circle of radius 10 at chord 0.01 has every segment's sag at most 0.01
  (`R (1 - cos(theta/2))`); a planar square with a square hole gives triangles of area outer minus hole; a sphere octant
  patch meets the chord at every centroid (closed-form sag on R = 10); a point on a constraint edge is not inserted;
  `sphere.step`'s faces mesh with one node per pole and the seam's nodes shared; a face over a budget of 1 is `Failed`
  and names it.
- Property: none new; the surface checks are the properties.
- Metamorphic: meshing `bar.step` with a coarser chord leaves the same 8 nodes (every face is planar).
- Sized: every edge piece is at most `h`, and a straight edge of length `L` has `ceil(L / h)` equal pieces (a
  circle's has the least count that also meets the chord and the angle); step 4's scale on a stretched cylinder gives
  a CDT whose triangles are near-equilateral in 3D, and the default path is identical with and without `sizing: None`;
  the vertices spade adds lie on the face (`S(uv)` exactly) and are numbered after the existing nodes; a face whose
  `max_points_per_face` is too small for the area is `Failed` and names it; spade's angle limit is off (a sized plane's
  CDT has spade's area bound and no angle refinement); step 6's 3D-angle rule inserts a circumcentre for a triangle bad
  by angle only, inserts none on a constraint edge or a vertex, and never splits a boundary piece; a sphere cap's
  polar face meshes in the chart with its pole one interior node, every added vertex on the surface within `COINCIDENT`
  of its chart point, the seam's nodes ordinary, and no triangle dropped as a pole sliver; a sphere with two poles and
  a hemisphere are `NotImplemented`; a flip is made on an edge whose opposite angles sum to over 180 degrees and not
  on a boundary piece, a plain face's seam piece or a non-convex quad, and `recover` adds no Steiner point on lens 1.
  The acceptance tests are plan [#2351]'s O1 and O2 (`rumi-mesh-tet/tests/surface_source.rs`): the sized hex prism,
  `triplet_barrel`, triplet lens 1 and Cooke Lens 1 have every triangle's 3D radius-edge ratio at most 2.5, every
  boundary edge piece at most `h`, a watertight surface, nodes at most 1.25 times Gmsh's (the user's bar, 2026-11-22;
  #2373 measured the design at 1.19 times at worst without the 3D-angle rule, and at 1.07 with spade's limit off), and
  `recover` adds no Steiner point. The longest interior edge is recorded, not bounded.
- Oracle: O2 (`closed-form` `bar`: 10000 mm^3, 4200 mm^2 within `MASS_OCCT_REL`, 6 face tags, 8 nodes, 12 triangles);
  O3 (`reference` OCCT `<stem>.mass.json`, `property` the surface checks, node-on-face and centroid-sag by
  `query::closest_point`); O4 (`fixture` Onshape `<stem>.tess.json`).
- Checkers run: `Check::SURFACE` on every mesh in the tests and in debug builds.
- Corpus impact: none; the fixtures are read only.

## Out of scope

- Healing: a 3D gap between two faces' surfaces within the edge tolerance cannot open the mesh (each edge is sampled
  once), but a gap beyond it is E3-10's. A `Brep` that fails `Check::BREP` is refused by the checker, not repaired here.
- `NotImplemented { what: "rumi_mesh_surf::mesh: slit loop or trim" }`; a trim that has no edge and is not `Singular`;
  a face with no loop (a whole closed surface with no trim, which `rumi-step` always trims).
- Quality targets when `sizing` is `None`: the tet mesher's thresholds are R6's; spade's own angle limit is not used.
  When `sizing` is `Some`, `min_angle` is step 6's target, not a guarantee: a triangle that touches a constraint edge
  can stay under it, and splitting a boundary piece to fix one is a change request.
- Sized faces with a pole that the chart does not cover: more than one pole on a face, and a cap of 45 degrees or more
  (a hemisphere, a whole sphere). They are `NotImplemented`; an atlas of charts is a later item. A non-spherical pole
  and a cap between 18 and 45 degrees are accepted and untested.
- Edge grading and a size that varies over the solid (one `h` per call); a triangle count or wall-time bar.
- Curved-edge midpoints, higher-order elements, anisotropic sizing and a size field.
- A `rumi` CLI or MCP tool and its `rumi-jobs` run (the volume mesher adds them, ADR-0010).
- Tags from STEP names (E3-09 v2).

[#1077]: https://github.com/ELEOptics/rumi/issues/1077
[#2351]: https://github.com/ELEOptics/rumi/issues/2351
[#2353]: https://github.com/ELEOptics/rumi/issues/2353
[#1081]: https://github.com/ELEOptics/rumi/issues/1081
[#711]: https://github.com/ELEOptics/rumi/issues/711
[#1106]: https://github.com/ELEOptics/rumi/issues/1106
[#2051]: https://github.com/ELEOptics/rumi/issues/2051
[#2054]: https://github.com/ELEOptics/rumi/issues/2054
