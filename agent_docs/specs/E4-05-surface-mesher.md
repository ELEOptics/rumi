# E4-05 ([#1081]): Surface mesher

- Status: approved 2026-10-24 ([#1106])
- Amended: plan [#2051] ([#2054]): the `mesh-surf gap` error, the chord gate on a face's largest edge or vertex tolerance (ADR-0045); the user approves it on [#2054] (ADR-0012)
- Amended: plan [#2351] ([#2353]): `Params.sizing` (bisection of every edge to a maximum length, spade's angle limit and maximum area, a step-6 3D-angle rule), step 4's scaling held beside the CDT on every path; the user approves it on [#2353] (ADR-0012)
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
  30 degrees (spade guarantees termination of its angle refinement only up to 30 degrees), else
  `Failed { what: "mesh-surf params" }` with the same detail style. `None` is the default path: nothing below marked
  *sized* runs, and the mesh is the one the unamended spec produced, apart from step 4's scaling. `chord` and `angle`
  keep their meaning when sized: they bound the sag and the normal turn on top of `sizing`, so a sized mesh meets all
  four, and the finer of the sag rule and `h` sets an edge's piece length (step 2).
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
     `theta <= angle`). *Sized:* a fourth acceptance, the chord `|C(a)C(b)|` is at most `h`, so every piece of every edge
     is at most `h` long (the chord is within the arc length, so the arc may exceed `h` only by the sag, at most
     `chord`; the acceptance tests measure the chord). It is the same bisection, with the same depth limit of 24 and
     the same closed-piece rule, run once per edge and cached by `EdgeId`, so both faces of an edge still share its
     nodes. A cut is uniform in the edge's parameter, so the pieces are not graded: an edge next to a feature much
     smaller than `h` keeps `h`-sized pieces there (edge grading is out of scope). Interior sample points get one node each; the end samples are the vertex nodes (step 1). The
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
5. **Classify** by `refine(RefinementParameters::default().keep_constraint_edges().with_max_additional_vertices(0) .exclude_outer_faces(true))`: spade marks the faces outside the constraints by odd winding in
   `RefinementResult::excluded_faces`, holes included, and with zero additional vertices adds none and splits no
   constraint (spade's `refine`, `cdt.rs`). Keep the others. This is the only classification: no ray cast, no
   `bbox` winding.
   *Sized:* the same call, before step 6 and again after it, with `with_angle_limit(AngleLimit::from_rad(min_angle))`,
   `with_max_allowed_area(3 * (sqrt(3) / 4) * h^2)` and `with_max_additional_vertices(max_points_per_face - n)`, `n`
   the points the face has added so far (step 6's and an earlier call's). The area is in the scaled plane, where a unit
   is about 1 mm, so it is a 3D area; three times an equilateral triangle's, because the edges at `h` already set the
   count and the equilateral area alone puts the curved inputs over the node bar (#2352). Constraint edges are still
   kept, so a segment is never split and an under-floor triangle that touches a constraint edge can remain (grading the boundary
   to the interior is the edge grading that is out of scope). Each vertex
   spade adds is lifted: a new node id from `node_of.len()` on, at `S(wrap(to_uv(p)))`, with `uv` the stored unscaled
   point. A call that returns `refinement_complete == false` is `Failed { what: "mesh-surf face", detail: "face <i>
   over its insertion budget of <n>" }`, the budget error of step 6e: spade ran out of vertices before the limit held.
   The classification's `excluded_faces` is read from the final call. With `sizing: None` the call is the one above
   (zero additional vertices); nothing else changes.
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
   *Sized:* the loop runs between the two step-5 calls, with a second bad test in (b) beside the sag and normal ones. A
   kept triangle is bad when its smallest angle, in 3D from its three lifted corners, is under `min_angle`. For such a
   triangle that has no corner at a pole node, the point to insert is its 3D circumcentre, inverted to `uv` by
   `Surface::invert` seeded from the triangle's `uv` centroid (`query::closest_point` costs about 1 ms a call and a lens run
   did not finish with it, #2352); the circumcentre removes a small angle where the centroid of a skinny triangle leaves skinny children
   (Ruppert 1995). It is inserted under (d)'s rules (`OnFace` only, never on a constraint edge, never on a vertex); it
   is skipped when `invert` does not converge, when the inverted point is not within `COINCIDENT` of the circumcentre,
   or when it lands outside the triangle's face. A triangle at a pole is not given a circumcentre: one scale per face
   means nothing where `|S_u|` goes to zero, so such a triangle is left to spade's call. The loop ends when no triangle
   is bad, when every bad one was skipped, or when a round leaves the count of bad triangles no lower; the budget (e)
   counts these points too. Reading of #2352: spade's limit in scaled `(u, v)` clears a radius-edge ratio of 2.5 on a
   plane, a cylinder and a B-spline face, and fails on the two polar faces of a sphere lens, where this circumcentre
   rule, tried without the pole exemption, did not terminate; whether the pole exemption holds the floor there is
   what plan [#2351] M2 tests, and a rule that does not is a change request, not a silent widening.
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
- Sized: every edge piece is at most `h` (a straight edge of length `L` bisects into the fewest equal pieces, a power of two, with `L / pieces <= h`); step 4's scale on a stretched cylinder gives a CDT whose
  triangles are near-equilateral in 3D, and the default path is identical with and without `sizing: None`; the vertices
  spade adds lie on the face (`S(uv)` exactly) and are numbered after the existing nodes; a face whose `max_points_per_face`
  is too small for the limit is `Failed` and names it; on a sphere's polar face the floor test of step 6 inserts no point
  at a pole node. The acceptance tests are plan [#2351]'s O1 and O2 (`rumi-mesh-tet/tests/surface_source.rs`): the
  sized hex prism, `triplet_barrel`, triplet lens 1 and Cooke Lens 1 have every triangle's 3D radius-edge ratio at most
  2.5, every boundary edge piece at most `h`, a watertight surface, nodes at most 1.5 times Gmsh's, and `recover` adds
  no Steiner point.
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
  When `sizing` is `Some`, `min_angle` is the target of steps 5 and 6, not a guarantee: a triangle that touches a
  constraint edge, or sits at a pole, can stay under it.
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
