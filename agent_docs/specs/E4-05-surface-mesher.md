# E4-05 ([#1081]): Surface mesher

- Status: approved 2026-10-24 ([#1106])
- Amended: plan [#2278] ([#2280]): step 3 reads a lifted pcurve as any other, and the analytic box; the user approves it on [#2280] (ADR-0012)
- Amended: plan [#2051] ([#2054]): the `mesh-surf gap` error, the chord gate on a face's largest edge or vertex tolerance (ADR-0045); the user approves it on [#2054] (ADR-0012)
- Amended: plan [#2664] ([#2667]): the cut of a face whose loops turn (step 3, step 6, "Why the mesh is closed"), `EdgeCache` holding it, and the wording of "The loop's end" (#2421, #2469); the user approves it on [#2667] (`keep-splits`, the user on [#2796], 2026-12-03) (ADR-0012)
- Amended: plan [#2351] ([#2353]): `Params.sizing` (every edge cut into equal pieces of at most a maximum length, spade's maximum area, a step-6 3D-angle rule with a boundary-piece split, a chord-gated intrinsic flip pass, a projected chart for a face with a pole), step 4's scaling held beside the CDT on every path; the user approves it on [#2353] (ADR-0012)
- Amended: plan [#2351] (CR [#2449]): a sized bad triangle (chord or normal) gets its circumcentre; the user accepts it on [#2449], 2026-11-25
- Amended: CR [#3150] (engines lane-5, [#3151]): a face that asks collects its asks across its passes, and `SPLIT_ROUND_CAP` at 120; the user approves it on 2026-12-11 ("Both (Recommended)", then "Both halves + ADR (Recommended)", ADR-0076)
- Amended: CR [#3147] (engines lane-5, [#3151]): step 4's chart limit at 75 degrees, the "past a hemisphere" refusal and the lift's pole restart; the user approves it on 2026-12-11 ("Approve (Recommended)", in the director's session)
- Amended: CR [#3296]: step 6's boundary-piece split on a two-use piece (a piece of the face's cut or of a seam edge): a point within `COINCIDENT` of one is on it, and one is not asked for a point across it; the user approves it on 2026-12-16 ("Accept, with the dependency")
- Amended: CR [#3332]: step 6's "no lower" end needs `MESH_FLOOR_PATIENCE` (3) rounds in a row with no fewer triangles under the floor, not one; the user chooses "P, re-record ctc_03 rc" on 2026-12-16 (ADR-0081)
- Amended: B2 of [#3325] ([#3363]): the chord per face, `mesh_with_chords` (Inputs); the user's "Approve as written" for the spec text and "Approve all three" for departures 1 to 3, 2026-12-16, relayed by the director on #3363
- Amended: CR [#3362]: step 6 (b)'s normal test leaves out the fan of a wide pole (a `Singular` trim whose limit normals spread past `angle`, such as a cone's apex); the user approves it on 2026-12-17 ("Approve"), relayed by the director
- Amended: CR [#3375] (flat faces): the plane snap (Outputs, step 8), and step 6's bowed piece, sized or not, with the Termination sentence it corrects; the user approves it on 2026-12-19 ("Approve"), relayed by the director (ADR-0085)
- Amended: CR [#3414]: the thin-wall cap (its own part after step 8), the graded pieces (step 2) and the too-big pass (step 5); the user approves it on 2026-12-23 ("Approve", and "Stop at 1/30" for `MESH_THIN_LEAST`), relayed by the director; four corrections of its wording to what the code does, approved under the user's delegation of 2026-12-23
- Amended: CR [#3428]: step 3's cut keeps off the face's own turning loops; accepted by the director on 2026-12-23 under the user's delegation of that day
- Amended: CR [#3432]: a file gap (step 6 (b)) is meshed and listed (`file_gaps`), and the `mesh-surf gap` error is gone (ADR-0093); the user approves it on 2026-12-23 ("Approve all"), relayed by the director
- Amended: CR [#3429]: step 4's stereographic chart for the sphere faces the tangent-plane chart refuses, and its 150 degree limit; the user approves it on 2026-12-23 ("Approve, prototype first"), relayed by the director (ADR-0092)
- Amended: CR [#3436]: step 4's stereographic chart also for the sphere faces that end within 30 degrees of a pole without having one; the user approves it on 2026-12-24 ("Approve all three (Recommended)"), relayed by the director (ADR-0094)
- Amended: CR [#3445]: step 2 keeps a piece whole when its turn lies within the edge's own tolerance of the edge's end; the user approves it on 2026-12-25 ("Approve (Recommended)"), relayed by the director
- Amended: CR [#3520]: the thin-wall cap's growth and limits are the caller's to set (`Grading`); the user asked for the settings on 2026-12-26 and approved the sentences on 2026-12-27
- Amended: plan [#3559] ([#3653]): only the two endpoints of a `Singular` trim's segment map to the pole's vertex node (step 3); the user approved it on [#3633] (`accept` of CR [#3632]; ADR-0012)
- Amended: CR [#3679] (the user approved the sentences on 2027-01-01): an edge may be off its face by its tolerance plus the chord (step 3, and the postcondition on nodes)
- Amended: CR [#3691] (the user approved the sentence on 2027-01-01): a circumcentre on a node of its triangle counts as outside the face (step 6)
- Source: Chew, "Constrained Delaunay triangulations", Algorithmica 4 (1989); Ruppert, "A Delaunay refinement
  algorithm for quality 2-dimensional mesh generation", J. Algorithms 18 (1995); Shewchuk, "Delaunay refinement
  algorithms for triangular mesh generation", Comput. Geom. 22 (2002); the sag of a chord on a circle of radius R,
  `s = R (1 - cos(theta / 2))` (any geometry text); spade 2.15.1's own docs and source (MIT OR Apache-2.0,
  `delaunay_core/refinement.rs`, `cdt.rs`); Weisstein, "Stereographic Projection", MathWorld, eqs. 1 to 7
  (https://mathworld.wolfram.com/StereographicProjection.html); Onshape REST API 1.222, `getPartStudioFaces` (`GET /partstudios/d/{did}/{wvm}/{wvmid}/e/{eid}/tessellatedfaces`).
  No Gmsh, OCCT (BRepMesh), Netgen or Triangle source is read (ADR-0002, ADR-0016); truck-meshalgo (Apache-2.0) may be
  read as a design reference.
- Crate: `rumi-mesh-surf`; public entry points (ADR-0009, no bare `f64`):
  - `mesh(brep: &Brep, solid: SolidId, params: &Params) -> Result<SurfaceMesh, Error>`
  - `Params { chord: DistTol, angle: AngTol, max_points_per_face: usize, sizing: Option<Sizing> }` with
    `Params::default()` from `rumi_core::tolerance::{MESH_CHORD, MESH_ANGLE}`, `DEFAULT_FACE_BUDGET` and
    `sizing: None`
  - `file_gaps(brep: &Brep, solid: SolidId, params: &Params, chords: &BTreeMap<FaceId, DistTol>) -> Vec<FileGap>` (CR [#3432]):
    the file gaps (step 6 (b)) of the solid's faces, each face at its own chord as in `mesh_with_chords`, the largest first.
    `FileGap { face: FaceId, at: GapAt, size: Length, chord: DistTol }`, `GapAt` being `Edge(EdgeId)` or `Vertex(VertexId)`;
    `FileGap::advised_chord()` is a chord at which it is none. The caller warns of them: `mesh` itself says nothing.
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
every B-rep edge is sampled once up front (sized, step 6 can later add a node to an edge's list, shared by both of its
faces, or in the one face of a seam edge: ADR-0050), and every face is triangulated in its own `(u, v)` plane with those samples as fixed
boundary nodes, so two faces that share an edge share its nodes and the mesh is closed by construction, with no node
merge by coordinate.

## Inputs and preconditions

- A `Brep` that passes `Check::BREP` (a debug build of `rumi-step` runs it) and a `SolidId` of it. Loops close in
  `(u, v)` after shifting by whole periods of a closed surface (E3-05, Inputs). The outer loop of a face runs with the
  material on the left seen along the outward normal (E3-05; `CONVENTIONS.md`).
- The chord per face (B2 of [#3325], the user's "Both: B1 default, B2 override" and "Allow finer", 2026-12-16):
  `mesh_with_chords(brep, solid, &Params, &BTreeMap<FaceId, DistTol>) -> Result<(SurfaceMesh, SplitReport), Error>`
  meshes each face named in the map at its own chord and every other face at `params.chord`. An edge is cut at the
  smallest chord of its faces, so a curve two faces share is sampled once at the finer of their chords. A face cut is
  held to its own face's chord. Every Output bound on `chord` (centroid sag, segment sag, the file gaps) reads "the
  face's chord". A key that is not a face of `solid`, or a chord not finite or not above zero, is
  `Failed { what: "mesh-surf params" }` naming the face. An empty map is `mesh_capped`, mesh for mesh. A chord finer
  than `MESH_CHORD` is taken as given; the face budget still refuses a runaway.
- `Params`: `chord` is the largest distance from the true surface to a triangle at its centroid and the largest sag of
  an edge's chord; `angle` is the largest angle between the face normals at two corners of one triangle, and between
  tangents of one edge segment's test points. Both must be finite and above zero, else `Failed { what: "mesh-surf params" }`. `max_points_per_face` is the insertion budget (below). An edge or a cut of over
  100,000 pieces, and a face with over 100,000 points on its boundary, is `Failed` (`DEFAULT_FACE_BUDGET`): they are not inserted in a face, so the budget does not count them.
  A budget over 100,000 raises both limits to itself, and one under it does not lower them (CR [#3541]).
  `sizing`, when `Some`: `max_edge` (`h`) must be finite and above zero, and `min_angle` finite, above zero and at most
  30 degrees (the bound is kept from the first draft; #2377 measured 30 degrees failing on barrel even with step 6's
  piece split, 1.36 times Gmsh's nodes and 1 Steiner point, and the acceptance floor is 20 degrees; step 6), else `Failed { what: "mesh-surf params" }` with the same detail style. `None` is the default
  path: nothing below marked *sized* runs, and the mesh is the one the unamended spec produced, apart from step 4's
  scaling. `chord` and `angle` keep their meaning when sized: they bound the sag and the normal turn on top of
  `sizing`, so a sized mesh meets all four, and the count of equal pieces of an edge is the least one that meets `h`,
  the sag rule and the angle rule together (step 2). `min_angle` drives step 6's 3D-angle rule and its boundary-piece split and nothing else: spade's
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
  `PcurveOnEdge` bounds, or up to `chord` farther between its samples, step 3); interior nodes are `S(u, v)` exactly. A node of a face whose surface is a plane normal to an
  axis has that plane's coordinate exactly (the plane snap, CR [#3375]): a vertex or edge sample off it by rounding
  (an inch file's import, a rational edge) is moved onto it, by at most `COINCIDENT`; a node farther off is left where
  it is (on the face within its edge's or vertex's tolerance, which may be over `chord`: a file gap, step 6 (b)). The volume mesher's
  facet split (ADR-0040) needs a planar patch's triangles exactly coplanar, and one node an ulp off breaks the patch
  (NIST ftc_08 rc's vertices 354 and 355, 1.8e-15 mm off z = 0 from the inch import). A node on two such faces lies on
  two planes normal to different axes and takes both coordinates. Every triangle's centroid lies within `chord` of the
  face (per-triangle rule of the insertion loop) and every edge segment's sag is within `chord`. A triangle at a file gap
  (step 6 (b), ADR-0093) is within `chord` plus the gap of the face instead.
- Errors: `Failed` for a numerical failure (an inversion that does not converge, a loop that crosses itself in `(u, v)`,
  a face that is over its insertion budget, a generated tag that collides with a given one, a non-finite value);
  the detail names the face index. An edge or vertex tolerance over the chord is no error (ADR-0093): `file_gaps` lists it.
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
     `angle`, or both ends of the piece lie closer than `tol / tan(a)` to one end of the edge, `a` being the larger of `angle` and `MESH_ANGLE`
     (CR [#3520]) and `tol` the edge's own tolerance (0 for a face's cut) (*a turn at the very end*, CR [#3445]). Over that length the tolerance alone can turn the
     curve by `a`, so the file does not say that it turns there, and halving the piece only stacks nodes at the end: NIST
     ftc_07 ap242-e2 has edges of tolerance 0.001 mm that turn 90 degrees at their last point, and pieces of 1.6e-8 mm there. A
     turn farther from the ends than that, such as a tangent break inside the edge, is split as before;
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
     every face of an edge still shares its nodes (the one face of a seam edge, ADR-0050); a face's cut (step 3) is cached by `FaceId` the same way, fixed on first use. The pieces are graded only under the thin-wall cap (below): after the cut, a piece whose chord is over the field at its midpoint is
     halved, until none is; a piece already shorter than step 6's smallest piece (CR #3377) is kept whole. More than `MESH_GRADE_HALVINGS` halvings of
     one piece is `Failed`. The halves are cached with the edge, so every face of the edge shares them.
     Reading of #2373: this cut puts barrel at
     8370 nodes against power-of-two bisection's 9341, and the chord, not `h`, sets most of a curved edge's piece length. Interior sample points get one node each; the end samples are the vertex nodes (step 1). The
     sample list is cached by `EdgeId`: its parameters, 3D points and node ids, in the edge's own direction. *Sized:* step 6's
     piece split inserts one parameter, point and node into this list, so the list is the one place a boundary node is born
     after step 2 and every face of the edge sees it (the one face of a seam edge, ADR-0050).
3. **Pull each loop into `(u, v)`.** For trim `T` over edge `E`, the parameters of edge sample `t` on the pcurve are the
   linear map the checker `PcurveOnEdge` validates: `s = T.domain.0 + (t - E.domain.0) / (E.domain.1 - E.domain.0) * (T.domain.1 - T.domain.0)`, flipped end for end when `T.reversed`. Evaluate the pcurve at `s` for `uv`. Check
   `|S(uv) - C(t)| <= max(E.tolerance, BREP_DEFAULT)`; for a sample that misses by more, invert: `Surface::invert` from
   `uv` as the seed, and `Failed` if it does not converge or the inverted point is farther than the tolerance plus `chord`
   (never a silent snap; the Risks table of plan [#1077]). The tolerance is the largest distance over the samples the
   builder took, and an edge sample between two of them may be farther off. Edge samples are traversed in loop order, so the trim's list is
   the edge's list or its reverse.
   - **Closed surfaces.** Within a loop, shift each trim's `uv` by whole periods (`query::surface_periods`,
     `query::wrap_period`; spec E1-06, E3-05) so consecutive trims join continuously; the loop is then closed in the
     unwrapped `(u, v)` plane, which may leave the knot range (the O1 sector). A hole loop is shifted by whole periods
     to the copy whose first point is nearest the outer loop's `(u, v)` bounding-box centre. The surface and its normal
     are always evaluated at `wrap_period(uv)`.
   - **A lifted pcurve** (E1-06's `Curve2D` row, plan [#2278]) is evaluated at `s` like any other: `evaluate` is the closed-form inversion of the edge at that parameter, so its `uv` is the one the edge's own point has on the surface, plus the whole periods of its loop. The mesher reads no part of it (no anchor, no period count) and its `spans()` and `degree()` play no role here. The check above passes by construction on an edge on its surface; the `invert` fallback is for a widened edge only.
   - **The analytic box.** An analytic surface is stored over a box that the reader sets from the face's lifted loops (E3-06 "Surface extent"), and `evaluate` refuses a parameter outside it. The unwrapped loop may leave the box by whole periods (the O1 sector), and the surface and its normal are evaluated at `wrap_period(uv)` as above, which brings an angle back into the box; a coordinate that is not periodic (a cylinder's height, a cone's, a sphere's latitude) is inside the box by the reader's construction, and one outside it by more than `KNOT_ROUND_OFF` is `Failed`, never clamped.
   - **Seam.** (A face with a seam trim: a builder-made face, a B-spline face's seam.) The seam edge appears in two trims of one loop (`TrimKind::Seam`), at both ends of the period. Its samples
     are one list; each use has its own `(u, v)` point, and both points map to the same node id.
   - **The cut** (plan [#2664]). A face whose loops turn (E1-06) has no seam trim, so the mesher closes its polygon itself. The cut is a
     path on the surface from the **first node of the `Outer` loop** (the first sample of its first trim: where a seam ran) to a node of the
     other turning loop, **fixed on first use and never recomputed**: its two end nodes and its `(u, v)` points, kept in `EdgeCache`
     keyed by `FaceId`. Its end on the other loop is the sample of that loop nearest the start in `u` (modulo the period), which is
     the rim's own vertex when the rim has one at that angle (the Cooke's); a pole loop's end is the pole's node. Its interior points
     are sampled by step 2's rule, default and sized, and it splits like a seam edge in step 6 (below). The polygon of the face is the `Outer`
     loop, the cut up, the other loop, the cut down: the cut has **two uses**, at the two ends of the period, one list of samples, the
     same node ids, exactly as a seam edge's two trims; in the chart of a face with a pole the cut is the interior line a seam is. A hole
     loop the cut would cross, or a turning loop it would meet anywhere but at its own two ends, is a refusal of that start: the cut then
     starts at the **next node of the `Outer` loop** in order and the test repeats, until one start meets neither (the hole across the
     closing line, #1733; a step along the axis in a rim, CR [#3428]); a turning loop's node counts as met when it lies within
     `COINCIDENT` of the cut, measured in mm: the `(u, v)` difference scaled to length by `(|S_u|, |S_v|)` at that node; when every start
     meets one the face is `Failed { what: "mesh-surf face", detail: "no free cut" }` and nothing is meshed, a typed error on a builder-made face
     (a file's, spike [#2666], measured three of six stand-ins).
   - **Singular trim** (`TrimKind::Singular`, a pole): it has no edge. It is the constraint segment between the `uv` of
     the previous and the next trim at the pole; both endpoints map to the pole's vertex node. A triangle that then has
     two equal node ids is dropped (see step 6).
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
   Jacobian is `(e_i . S_u, e_i . S_v)`), at most 30 iterations. Where that Jacobian is singular (a seed on a pole, such
   as a cone's apex) the iteration restarts once from the best of 16 seeds about the pole, `|(x, y)|` out along the
   other parameter (CR [#3147]); the node is `S(wrap(u, v))`, and a lift that ends more
   than `COINCIDENT` from `(x, y)` is `Failed`. Chart triangles are counter-clockwise seen along `n`, which is outward,
   so step 7 does not swap for `Face::reversed` on a chart face. The chart is a graph over the tangent plane, which
   holds where the surface normal stays well inside 90 degrees of `n`; the condition is checked, not assumed:
   - a face with more than one singular trim (a whole sphere's two poles) is
     `NotImplemented { what: "rumi_mesh_surf::mesh: sized face with more than one pole" }`, unless the face is on a sphere,
     which gets the stereographic chart below;
   - a face whose boundary normals' mean is no longer than `cos` 75 degrees (0.26; a hemisphere, whose equator's normals
     cancel) is `NotImplemented { what: "rumi_mesh_surf::mesh: sized pole face wider than its chart" }`, unless the face is
     on a sphere, as above: `n` is not taken from so short a mean;
   - otherwise, a face whose normal at any boundary vertex makes 90 degrees or more with `n` is
     `NotImplemented { what: "rumi_mesh_surf::mesh: sized pole face past a hemisphere" }`, unless the face is on a sphere,
     as above: no plane is a chart for it;
   - otherwise, a face whose normal at any boundary vertex makes 75 degrees or more with `n` (a cap wider than about 75
     degrees of half-width) is `NotImplemented { what: "rumi_mesh_surf::mesh: sized pole face wider than its chart" }`,
     unless the face is on a sphere, as above.
     The 75 degrees is a choice (CR [#3147]; 45 until then): the radial direction is foreshortened by `cos` of the tilt,
     0.26 there. The widest pole face of the NIST parts the limit decides tilts 62.3 degrees after step 6's splits, and
     lens 1's caps about 18. The boundary vertices include the seam's, so `n` leans toward the seam and a cap's widest
     tilt is its half-width plus that lean (about 8 degrees on a 60-degree sphere cap);
   - after step 6, a chart triangle whose lifted 3D normal has a non-positive component along `n` is `Failed`.
   A non-spherical pole (a cone's apex) is not refused: the chart reads normals, not the surface kind, but none has
   run. With `sizing: None` a face with a pole is triangulated in `(u, v)` as before, and this paragraph does not apply.
   *Sized, a face on a sphere that the list above refuses: a stereographic chart* (CR [#3429], ADR-0092). It is used where
   the surface's analytic kind is a sphere (center `c`, radius `R`) and one of the refusals above would be returned; every
   other face keeps the chart above, unchanged. A sphere stored as a spline surface has no such kind: its faces keep the chart
   above, and past that chart's limits they are still refused. Let the face's
   *outline* be the loop segments that are constraints above (those traversed an odd number of times), in travel order, and
   `a` the unit vector along `sum (p - c) x (q - c)` over the outline's segments `p` to `q`. This is the direction of the
   face's mean outward normal over its area; a seam, traversed both ways, cancels, so `a` does not lean toward it. Let `s`
   be `+1` where the face's outward normal points away from `c` and `-1` where it points to it, `m = s a` the direction
   from `c` to the face's middle, and `(e1, e2, a)` a right-handed frame. A node `x`, with `d = (x - c) / |x - c|`, is the
   chart point `2 R (d . e1, d . e2) / (1 + d . m)`, in mm: the projection from the point `c - R m` onto the plane touching
   the sphere at `c + R m`. A point tilted `t` from `m` lies `2 R tan(t / 2)` from the chart's origin, so lengths there are
   stretched by `1 / cos^2(t / 2)` along the tilt (its derivative over `R`) and across it (over `R sin t`) alike: angles are
   kept, and a circle on the sphere, the cut of a plane linear in `d`, is a circle in the chart.
   - *A pole* is one more vertex of the chart, on the outline or inside it, whether the face has one or two. The chart has
     nothing singular there.
   - *The lift* is closed: with `(X, Y)` the chart point over `2 R` and `q = X^2 + Y^2`, `d = (2 X e1 + 2 Y e2 + (1 - q) m) /
     (1 + q)`, then `query::closest_point` at `c + R d` for `(u, v)`, and the node is `S(wrap(u, v))`. A node more than
     `COINCIDENT` from `c + R d` is `Failed`.
   - *Steps 5 and 6* run on this chart as on the one above, with their 3D tests. A triangle's circumcenter is placed at the
     sphere point along the triangle's own normal, the center of its circle on the sphere. The area limit of step 5 is read
     in the chart, where areas are never smaller than on the sphere, so it still bounds the true area; near a wide rim it
     asks for more triangles than it needs (at the size of 1 mm on a radius of 10 mm, a cap of 130 degrees gets about 8
     times the triangles its area does).
   - *Refusals:* a face with no outline (a whole sphere) stays `sized face with more than one pole`. A face whose outline has
     a non-positive signed area in the chart holds the point `c - R m`, and one with an outline node tilted 150 degrees or
     more from `m` is stretched 15 times or more; both are `NotImplemented { what: "rumi_mesh_surf::mesh: sized pole face
     wider than its chart" }`. The 150 degrees is a choice: the widest NIST face is at 130, stretched 5.6 times.
   - After step 6, a triangle whose 3D normal does not point to the face's outward side at its own centroid is `Failed`.
   *Sized, a face on a sphere that ends near a pole without having one: the same stereographic chart* (CR [#3436], ADR-0094). It
   is used where the surface's analytic kind is a sphere, no trim of the face is singular, a node of its loops is less than 30
   degrees from the sphere's axis, seen from the center (at either end of it), and the chart does not refuse the face.
   Otherwise the face is triangulated in `(u, v)`, so a refusal of the chart is not one of the face. Splits only add nodes, so
   between rounds a face can go from `(u, v)` to the chart, never back. The 30 degrees is a choice: made-up faces that end less
   than that from both poles go over the insertion budget in `(u, v)` or end under the minimum angle, and from 30 degrees out none
   did; no sphere face of the NIST parts ends between 9 and 35 degrees from a pole.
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
   the limit-off reading); the floor is step 6's. Constraint edges are still kept, so spade never splits a segment (step 6's piece split does, outside spade). Each
   vertex spade adds is lifted: a new node id from `node_of.len()` on, at `S(wrap(to_uv(p)))` with `uv` the stored
   unscaled point (a chart face: the chart's lift, step 4). A call that returns `refinement_complete == false` is
   `Failed { what: "mesh-surf face", detail: "face <i> over its insertion budget of <n>" }`, the budget error of step
   6e: spade ran out of vertices before the area held. The classification's `excluded_faces` is read from the final
   call. With `sizing: None` the call is the one above (zero additional vertices); nothing else changes.
   Under the thin-wall cap, each sized call is followed by a too-big pass: a kept triangle whose longest 3D side is over
   `MESH_GRADE_TOO_BIG` times the field at its centroid, where the field there is under `h`, takes its uv centroid, lifted as any vertex step 5 adds and counted in the
   face's budget, until none does. A centroid inside the diametral sphere of a boundary piece that is still longer than
   `MESH_GRADE_TOO_BIG` times the field at its midpoint (one at its smallest piece) is left out, and any other goes in only strictly inside a kept triangle, so no face cuts a boundary piece alone.
   *Sized, the sequence:* step 5, then step 6, then step 5, and so on, until a step-5 call adds no vertex. The mesh
   that ends it is one step 6 last accepted and spade then left alone (#2373: without the repeat an area above 1 times
   the equilateral's breaks the chord on barrel). Every point added counts toward the budget, so a sequence that does
   not settle ends in the budget error, never in a silent stop; inside step 6, (a) is the zero-vertex classification
   above.
6. **Insertion loop and boundary-piece split** (Chew 1989, Ruppert 1995's insertion of a triangle's centre, driven by 3D
   sag instead of circumradius ratio; Ruppert's split of an encroached segment, here of a boundary piece, *sized* only;
   spade refines by `uv` area and angle only and is blind to sag). Repeat:
   a. classify (step 5);
   b. for each kept triangle, let `G` be the mean of its three lifted corners and `c` the mean of its three `uv`
   corners; the triangle is *bad* when its sag (the Chord read below) exceeds `chord`, or the largest angle between the unit normals at
   its three corners (`face_normal`, with `Face::reversed` applied) exceeds `angle`; a triangle whose longest lifted 3D edge is under `MESH_MIN_PIECE`, or that lies in a wide pole's fan, is never bad by
   normal angle, and the chord test still applies to it;
   - **A wide pole** (CR [#3362]) is the vertex of one of the face's `Singular` trims whose limit normals spread more
     than `angle`.
     - **Limit normal:** the limit of the unit normal along a meridian as it reaches the pole. With the pole on a line
       of `v`, where `S_u` vanishes, it is along `S_uv x S_v`; on a line of `u`, along `S_u x S_uv`.
     - **Where it's read:** at 16 meridians (the chart's pole ring, step 4), the midpoints of 16 equal steps over the
       trim's span.
     - **Spread:** the largest angle between two of the limit normals.
     - **Sphere-like poles are untouched by construction:** a sphere's or a revolved cap's pole has one limit normal
       (spread 0), so it is never wide. A cone's apex has a circle of them, with spread 180° less the cone's included
       angle: 62° at a 118° drill point.
   - **A triangle lies in the pole's fan** when its nearest lifted corner is closer to the pole than its longest lifted
     edge. Every triangle with a corner on the pole is in it.
   - **Why:** about a wide pole, a triangle at distance `r` from the pole and of size `s` turns its normals by about
     `s / r` whatever its size, so the normal test would refine the fan down to `MESH_MIN_PIECE` (#2776, cause 1).
     - The chord test still holds every fan triangle to the surface.
     - Outside the fan (`s < r`), the normal test grades the mesh toward the pole as before, and stops where a
       triangle's size reaches its distance from the pole.
   - **File gap** (CR [#3432], ADR-0093). An edge or vertex of the face whose tolerance is over the face's `chord` is a
     *file gap*, of the size of that tolerance.
     - The sag of a triangle with corners on file gaps is read with those corners' own offsets taken out: `G` is moved by
       minus a third of `P - S(uv)` for each such corner, `P` its node and `S(uv)` the surface at its `uv`. The Bowed piece
       test moves the two ends of its side in the same way.
     - On a triangle with a side on a piece of a file-gap edge that is under its floor (Smallest piece), the sag's limit is
       `chord` plus the gap, and the normal test leaves out the pair of corners at that piece's ends: no split may shorten
       the piece, and no interior point changes those two normals.
     - Every other triangle is held to `chord` and `angle` as before, and so is every triangle of a face with no file gap.

     So every triangle at a file gap is within `chord` plus the gap of the face: its corners are within the gap, and the
     rest is held to `chord`. A piece under its floor is within the same sum, because the piece is within `chord` of the
     edge and the edge within the gap of the face; without that limit the insertion loop would not end.
   c. with none bad, stop;
   d. for each bad triangle in index order, `locate(c)` in the CDT; insert it when the result is `OnFace`; skip it for
   `OnEdge` (a constraint edge: a point is never inserted on a boundary, which the neighbouring face shares; the sized
   split below and a bowed piece's ask are the ways a boundary gets a node) and `OnVertex`; a point
   that falls into a face since marked excluded is skipped. A new point gets a new node id and the position `S(wrap(c))`;
   e. count the inserted points; if the count passes `max_points_per_face`, return `Failed { what: "mesh-surf face",    detail: "face <i> over its insertion budget of <n>" }`. This is the kill signal of plan [#1077]'s Risks table:
   a face that does not meet the chord without a point on a trim boundary.
   Termination: each insertion halves a triangle's `uv` area at least, so on a surface of bounded curvature the sag
   of a triangle with no side on a boundary piece falls as the square of the size and the loop ends; a triangle on a
   piece the surface bows away from does not (its centroids converge on the piece's `uv` midpoint), so it asks for the
   piece (Bowed piece, below, CR [#3375]); the budget stops the rest. A sized mesh's split rounds end by the
   rule under "Boundary-piece split". A triangle whose `uv` edge is below
   `KNOT_ROUND_OFF` times the domain size is not split (counted as bad and left, then reported as the budget error).
   *Sized:* the loop runs between the step-5 calls (step 5's sequence), on the face's CDT, or the chart's.
   - **Chord read.** Two reads, as #2377 and #2380 ran them. The loop's trigger (b) reads the surface at the uv centroid,
     `|S(wrap(c)) - G|`, on a face in `(u, v)`, and `query::closest_point` from `G` on a chart face (a chart face has no
     uv centroid: a seam and a pole make the average of its corners' `(u, v)` meaningless); a triangle that fails gets its
     centroid inserted (a chart face: the centroid's chart point, lifted as in step 4). The *chord test* is `closest_point`
     from the 3D centroid `G` of the triangle's three lifted corners, on every face: the flip gate (below) and the
     acceptance read (Test plan) use it. *Sized:* a bad triangle (by chord or normal, (b)) gets its circumcentre
     instead of its centroid, placed, skipped and split exactly as the 3D-angle rule's (`Plane::place`; an encroaching
     one asks for its boundary piece's split); where that rule neither inserts nor asks (its placement fails, or it is off the face, on a constraint edge or on
     a vertex with no piece of its own to ask for, or its piece is refused), the centroid is inserted as above. Reading of #2445: centroids inserted in rounds on barrel's r 6 mm cylinders,
     whose rims the chord cuts at about 0.7 mm under h = 1 mm, land 0.24 mm apart, and the frozen driver refuses the
     tets on those wall edges (CR #2449). The uv read is never smaller than `closest_point` (the surface point nearest
     `G` is at most that far), so a triangle the loop passes also passes the chord test. Reading of #2380: the two reads
     differ by up to about 0.003 mm on a triangle and agree to 4 decimals on the four barrel triangles that were over; the
     0.0118 mm "over" triangles of #2373 were the flip pass's (below). With the flip pass gated, the final meshes of hex,
     barrel, lens 1 and Cooke Lens 1 have 0 triangles over `chord` by either read (max 0.0100, 0.0081 and 0.0100 mm by
     `closest_point` on barrel, lens 1 and Cooke Lens 1). The
     normal-turn test of (b) runs on a chart face too, its normals from `face_normal` at the corners' lifted `(u, v)`;
     the pole corner's normal is skipped (undefined). It never binds on lens 1 (at most 1.95 degrees against 17.19).
   - **Bowed piece** (sized or not; CR [#3375]). A chord-bad triangle with a side on a boundary piece whose own read,
     `|S(M) - (A + B) / 2|` with `A` and `B` the piece's end nodes and `M` the side's `uv` midpoint, is over 3/2 of
     `chord` asks for that piece (the longest such side, by 3D length, as a sliver asks its longest) and takes no point;
     a piece with equal end nodes is never asked. When a pass has such an ask, the face gives its asks to the round at
     once and is abandoned for it, as a face that asks is after its last pass (Boundary-piece split); the piece is split
     as there. Why: a triangle `(P, A, B)` on the piece has its centroid at `P / 3 + 2 M / 3`, so the loop's centroids
     converge on `M`, and the triangle's miss on 2/3 of the piece's read; past `chord` no interior point ends it. On
     NIST ftc_07 rd's sphere octants such cascades put 50 to 90 points onto one `uv` point and ended only when one
     landed exactly on the constraint edge. 3/2 is that limit, not a new tolerance: a piece over `chord` but under 3/2
     of it ends by itself (the periodic hole's cylinder arcs, 4% over). Refining on after the ask (CR [#3150]'s rule)
     lets the fan triangles at the piece's ends cascade the same way (ftc_07 rd's face 53), so the face stops at the
     ask.
   - **3D-angle rule.** A second bad test: a kept triangle is bad when its smallest angle, in 3D from its three lifted
     corners, is under `min_angle`. A triangle bad by sag or normal gets its circumcentre, or its centroid where that is
     skipped, as the Chord read's *Sized* sentence says (CR [#2449]); one bad by angle only gets its 3D circumcentre,
     inverted to `uv` by `Surface::invert` seeded from the triangle's `uv` centroid (`query::closest_point` costs about
     1 ms a call and a lens run did not finish with it, #2352), and on a chart face projected into the chart and lifted
     as in step 4. It is inserted under (d)'s rules (`OnFace` only, never on a constraint edge, never on a vertex). It
     is skipped when `invert` does not converge or when it lands in no kept triangle of the face. The circumcentre
     removes a small angle where the centroid of a skinny triangle leaves skinny children (Ruppert 1995).
     - **Input corner** (CR [#3377]). A triangle whose smallest angle, at the corner opposite its shortest 3D side, lies
       between two constraint edges that are both its sides is not bad by angle, and is not counted under the floor:
       that angle is the corner's input angle, which no split of a piece and no point inside lifts (Ruppert 1995,
       Shewchuk 2002: a triangle at an input angle `a` keeps an angle of at most `a`).
       - **Why:** before, such a corner asked for its pieces round after round, each split leaving the same angle. A wedge
         with a 14 degree corner took 23 rounds and split its pieces to 0.89 um
         (`rumi-mesh-surf/tests/small_angle.rs`), and NIST stc_10 ap242-e2's node 329, a 14.6 degree corner, rode
         the round cap.
       - Its chord and normal tests still apply.
   - **Boundary-piece split** (*sized*; Ruppert 1995's segment split, in 3D). A boundary piece is a segment between two
     consecutive samples of one edge (step 2). A bad triangle (by chord, normal or angle: CR [#2449]) that has a 3D
     circumcentre `c` (inverted
     as above) asks for a piece to be split instead of inserting `c` when `c` is outside the face (the `(u, v)` or chart
     point of `c` is in no kept triangle, each taken as closed, so a point on a side two kept triangles share is in the
     face, and a point on a boundary piece or on a vertex counts as outside: ADR-0075; a point within `COINCIDENT`, in the
     face's step-4 plane, of a side of its kept triangle that is a two-use piece (a piece of the face's cut or of a seam
     edge, which the face uses at both ends of its period, step 3) is on that piece, CR [#3296]; and a point within `COINCIDENT`, in
     the same plane, of a vertex of its kept triangle is on that vertex, CR [#3691]) or inside the diametral sphere of one of
     the triangle's own boundary pieces (the sphere whose diameter is the piece's chord; the triangle's three sides are
     the only pieces tested). The piece is:
     1. when `c` is in one or more of those spheres: the piece in whose sphere `c` is deepest (least squared distance from
        the sphere's centre over its squared radius), whether `c` lands in the face or outside it;
     2. when `c` is outside the face and in no sphere: the piece of the triangle nearest `c` (3D distance to the segment),
        as #2377 measured it, unless that piece is a two-use piece and `c` is not on it: then none, and the triangle is
        one whose piece is refused (a point across the cut is on the face one period over, and no split of the cut brings
        it into the strip; CR [#3296]);
     3. when `c` is inside the face and in no sphere: none; `c` is inserted as above.
     A piece with equal end nodes (a pole's singular segment) is never asked for. The piece is split at its arc-length
     midpoint on the edge's curve (read off a polyline of 200 chords between its two parameters); the new parameter, point
     and node join the edge's list (step 2) and so the node is shared by both faces of a mated edge, in opposite directions
     as before, or is in the one face of a seam edge (ADR-0050); the faces of the edge are triangulated again from scratch, and so is any face of any other piece asked for in the same
     round. Rounds: all faces run steps 4 to 6 on the node lists as they stand. A face that asks keeps running steps 5
     and 6: it inserts the points of the triangles that do not ask, skips the ones that do (a chord-bad one that asks
     gets no centroid), and stops when a pass inserts nothing, or by one round of the angle rule's "no lower" counted on
     the triangles under the floor that do not ask (CR [#3332]'s patience is not applied there); then it gives all its asks to the round and is abandoned for it (its
     triangles discarded) (CR [#3150]: before, a face was abandoned at its first asking pass, so each round settled only
     that pass's asks and the tail was serial). The asks of the round, read against each face's CDT as it stood when it
     asked, are applied together after the last face; a piece asked by several faces or triangles
     is split once. The faces of the split pieces' edges, and the faces that asked, run again; the rounds end when no
     face asks. The new node is an ordinary boundary node: a later round can split either half.
     - **Smallest piece.** A piece whose chord (the distance between its end nodes) is under its floor is not split:
       it is refused, never asked for again, and the triangle that asked is left as it is, except that one bad by chord or normal gets its centroid (Chord read)
       (a refused piece is counted and
       is not an error). `MESH_MIN_PIECE` is a new `rumi_core::tolerance` constant, 1e-3 mm (`DistTol`, distance), added by
       the implementing item (a Core path the plan lists): ten times under `MESH_CHORD`, so a piece it spares is far under
       any sag the mesh is held to, and three decades over `COINCIDENT`, so each half of a piece it splits (at least 5e-4
       mm) cannot put two nodes within `COINCIDENT` of each other (`Check::SURFACE`). #2377 measured it with no piece
       refused on any of the four inputs (hex, barrel, lens 1, Cooke Lens 1); it is a guard, not a tuned value.
       - **The floor** (CR [#3377]) is `MESH_MIN_PIECE`, or `tol / tan(MESH_PIECE_TURN)` when that is longer, where
         `tol` is the tolerance of the piece's edge (the largest when several edges hold it, 0 for a piece of a face's cut).
         It applies to every ask: chord, normal, angle and bowed.
       - **Why:** under that length the edge's own tolerance can turn the piece by more than `MESH_PIECE_TURN`, so a
         split chases the file's noise. NIST stc_10 ap242-e2's fillet face 139, a strip 0.67 mm wide between edges of
         tolerance 1.9 and 4.1 um, had its angle-bad triangles' circumcentres land outside the strip and ask for its
         pieces down to 1.2 um, to the round cap. Pieces split that far leave nodes that read as one point in the volume
         mesher ("points coincide").
       - **The value is the user's** ("Approve at 1° (57×)", 2026-12-19). Over the fetched corpus and the committed tier,
         10 and 30 times `tol` (5.7 and 1.9 degrees) dropped ftc_07 rd and ftc_10 rb to refusals in the volume mesher, as
         no floor did; 1 degree dropped nothing and freed stc_10 ap242-e2 from the round cap (farm jobs rumi-9b6ac27,
         rumi-082664d and rumi-142fdfa, against rumi-3cae05e).
     - **Termination.** Each round's splits add nodes to a finite set of edges, and a piece under `MESH_MIN_PIECE` is
       refused, so the rounds are finite; the cap is `SPLIT_ROUND_CAP` = 120 rounds (a count, in `rumi-mesh-surf` like
       `DEFAULT_FACE_BUDGET`; CR [#3150], 60 until then). With asks collected across a face's passes the worst measured is
       19 rounds (NIST stc_08 at a twentieth of its diagonal, with ftc_08 ap242-e2 and rc at 18; 2026-12-11); without
       that the same parts needed 100 to 107, and #2377's worst was 31. 120 is over six times the worst and past the old
       serial tail. When the 120th round still has asks, the call is
       `Failed { what: "mesh-surf face", detail: "face <i> still asks to split a boundary piece after the round cap of 120" }`,
       naming a face that asked and the cap, like the flip pass's 200th pass: no fallback to an unsplit mesh, and no
       partial mesh. The cap is a kill signal, not an expected stop: #2377 reached it on no input. A face's insertion
       budget (e) is per triangulation and is spent again on each retriangulation; a face over it is `Failed` as before,
       in any round.
     - **What this does not do.** Only a triangle that step 6 finds bad (by chord, normal or angle: CR [#2449]) and that has a circumcentre asks. A
       piece whose diametral sphere holds a node that no bad triangle shares is not split (full Ruppert would):
       #2377's barrel at 30 degrees has one such piece, and its Steiner point.
     The first draft did not split: it inserted an encroaching circumcentre if `OnFace` and left the corner at the piece's
     node under `min_angle`. #2377 measured that (and the split) on the two barrel triangles over 2.5 (2.64 and 2.52, each
     with one boundary piece): 4 splits at 11.54 and 20 degrees clear both. The user's decision (plan #2351, 2026-11-23):
     spade's angle limit stays off, and step 6 splits.
   - **The loop's end.** The loop within one triangulation ends when no triangle is bad, or, in a round with no triangle bad by chord or
     normal, when every triangle bad by angle only was skipped or refused, or their count under `min_angle` has been no lower than in the last such round in `MESH_FLOOR_PATIENCE` (3) rounds in a row that had no triangle bad by chord or normal (each compared with the last such round, not with the best so far; a round with a chord- or normal-bad triangle in between is not counted and does not start the count again) ("no lower", fired 55 times on barrel at 30 degrees, none
     at 20, when one such round ended it; one ended a ring's planar ends with most of their triangles under the floor, where a pass drops most of its placed points and so counts as many slivers as before, CR [#3332]; #2421, #2469: a round with a chord- or normal-bad triangle never ends the loop by this rule, so a chord miss is never left unrefined, unless every such triangle asks for a split); triangles left under `min_angle` are not an error. A face that asks for a split keeps its loop until a pass inserts nothing, or by one round of "no lower" counted on the triangles under the floor that do not ask (above, CR [#3150]; CR [#3332]'s patience is not applied there).
     The budget (e) counts these points too; a chart lift counts as a point.
   - **Flip pass.** After the loop and the drop below, on each face's triangles: an interior edge, one shared by two of
     the face's triangles that is not a boundary piece (a loop segment whose nodes occur an odd number of times among
     the face's trims) and, on a face in `(u, v)`, not a seam piece, is flipped when the two angles opposite it, measured
     in 3D from the four lifted corners, sum to more than 180 degrees, its quad is convex (both new triangles have a
     positive normal along the sum of the two old normals), and the chord holds: the 3D centroid of each of the two new
     triangles is within `chord` of the face by `query::closest_point` (the chord test above; a read that fails refuses the
     flip). An edge whose new diagonal already exists is not flipped. A refused flip leaves the edge as it is, and is
     not retried in that pass unless a neighbouring flip changes its triangles. Reading of #2380: the 3D Delaunay rule
     alone laid a longer diagonal across the curved direction twice on barrel (new diagonals of 1.29 and 1.55 mm, new
     triangles sagging 0.0117/0.0118 and 0.0136/0.0142 mm against 0.0037 to 0.0080 before), the only 4 triangles over
     `chord` on any input; gated, barrel flips 0 edges (2 before), lens 1 11 and Cooke Lens 1 47, and `recover` adds 0
     Steiner points on all four. Each candidate costs four `closest_point` reads (about 1 ms each, #2352); cost is reported,
     not bounded. On a chart face the seam is interior and flips like any edge. Passes repeat until none flips, at most 200,
     the 200th that still flips being `Failed`. A flip adds no node. An edge is flipped only when the new diagonal's own two opposite angles do not sum to more than 180 degrees, so a flip never makes an edge the same rule flips back; on a planar quad this is the rule above, and on a non-planar quad where both diagonals read over 180 degrees the edge is left (CR #2411: the plain rule ran barrel solid 2 to the cap). The pass runs on the face's CDT triangles before the node mapping, and a pole sliver takes no part (none of its edges is flipped), so the outcome is that of a pass after the drop. It runs only when sized; `sizing: None` is unchanged. Reading of #2373: on lens 1 it clears the one Steiner
     point `recover` added, with 33 flips and 2109 nodes unchanged, and every other input kept 0. The chart's edge is
     Delaunay in the plane but not on the sphere (the opposite angles sum to 184.4 degrees there), because projection
     foreshortens the radial direction by `cos` of the tilt.
   Then drop each kept triangle with two equal node ids (a pole sliver: its two other edges coincide in 3D, so its
   neighbours become mates), and with area zero in `uv` (cannot occur after step 5; `Failed` if it does).
7. **Lift and orient.** A triangle is `[a, b, c]` of its three vertices' node ids in the CDT's counter-clockwise order,
   which is `(S_u x S_v)`-positive in the surface; when `Face::reversed`, swap `b` and `c`.
8. **Assemble.** Collect the nodes (vertex nodes, edge nodes, interior nodes) in creation order, *sized*: only those in
   a kept triangle (the interior nodes of a triangulation step 6's split discarded are in none), renumbered in the same
   order, a boundary triangle's ids renumbered with them; append each face's
   triangles to its tag's list; move each node of a face on a plane normal to an axis onto the plane, by at most
   `COINCIDENT` (the plane snap, Outputs); set `shells`. In a debug build run `Check::SURFACE` and return `Failed` if one fails.
   Node identity comes from the edge cache, never from a coordinate merge: a merge could weld nodes of different edges
   (the Gmsh path's hazard, [#711]).

### Why the mesh is closed

Every interior edge of a face's triangulation is shared by two of its triangles. Every boundary segment of a face is a
segment between consecutive samples of one edge, constrained in the CDT (`keep_constraint_edges`; spade never splits it),
and the two faces that meet at the edge use the same sample list with the same node ids, in opposite directions. Step 6's
piece split (sized only) changes that list, but in one place and for both faces (on a seam edge, or a face's cut, the one face, which reads the list in both
directions: ADR-0050): the new node is in the list each reads, and the faces of the edge are triangulated again against the new list before any triangle is kept, so no face keeps a triangle against
the old piece. A face never inserts a node on a boundary by itself (step 6d skips `OnEdge`). The pole sliver is the one
place a segment is dropped, and its neighbours then share the surviving edge. Nodes that only a discarded triangulation
used are in no triangle; step 8 drops them, so the mesh has no isolated node.

### Thin-wall cap (sized)

A tet on a surface triangle of inradius `r` across a wall of thickness `t` has a dihedral of at most `atan(t / r)`, so no interior
rule lifts a wall meshed at many times its thickness. A sized surface is therefore meshed twice when it has a thin wall. The first
mesh is the one above at `h`. From the centroid of each of its triangles a ray is cast along the inward normal; the nearest triangle
it meets that shares no node with its own and whose normal is within `MESH_THIN_OPPOSED` of anti-parallel gives the wall's thickness `t` there. The centroid is a feature
point of size `k t` where that is under `h` (so `t` is under `h / k`) and `t` is not under `m h`; one
is kept per cell of side `MESH_THIN_CELL · h`, the smallest. With no feature point the first mesh is the result. Otherwise the
surface is meshed again under the field `h_s(x) = min(h, min_i(s_i + g |x - p_i|))` (steps 2 and 5). `g`, `k` and `m` are the
caller's `Grading`: `growth`, above zero, by default `GRADE_SLOPE`; `ThinWalls::size_per_thickness`, above zero, by default `MESH_THIN_K`;
and `ThinWalls::thinnest_per_size`, from 0 to `1 / k`, by default `MESH_THIN_LEAST / MESH_THIN_K` (1/30). `m` is a wall's thickness over `h`, so
another `k` does not change which walls are too thin to treat. With `thin_walls: None` there is no feature point. The ray test is
`f64` (Möller and Trumbore 1997): it chooses a size, never topology (ADR-0007). A `Failed` error of the second pass says that it ran under
the cap.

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
- `MESH_FLOOR_PATIENCE` = 3 angle-only rounds in a row (a count), added by CR [#3332]: the "no lower" end's patience.
  It is the least that brings a ring's planar ends to the floor: in the first triangulation one end counts 234, 234, 234
  and the other 234, 234, 237 before it falls, and each later split round likewise.
- `MESH_PIECE_TURN` = 1 degree (`AngTol`), added by CR [#3377]: a piece of an edge of tolerance `tol` is not split below
  `tol / tan(MESH_PIECE_TURN)`, about 57 `tol` (step 6, "Smallest piece"). The user's value, chosen from 10, 30 and 57
  times `tol` measured over the corpus.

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

- Unit, step 2's turn at the very end (`edges.rs`, CR [#3445]): a 90 degree corner 0.0005 mm from either end of an edge of tolerance 0.001 mm is kept whole, with the piece count in closed form; the same corner at tolerance 1e-6 mm, and one at twice the limit, are `Failed`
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
  by angle only (sized, a chord-bad triangle's first insert is its circumcentre, and its centroid when `place` skips
  it: CR [#2449]), inserts none on a constraint edge or a vertex, and never inserts on a constraint edge (a point on a boundary piece is not inserted; the piece is split only by the rule below); a sphere cap's
  polar face meshes in the chart with its pole one interior node, every added vertex on the surface within `COINCIDENT`
  of its chart point, the seam's nodes ordinary, and no triangle dropped as a pole sliver; a sphere with two poles and
  a hemisphere are `NotImplemented`; a flip is made on an edge whose opposite angles sum to over 180 degrees and not
  on a boundary piece, a plain face's seam piece or a non-convex quad, and not when either new triangle's centroid is
  over `chord` from the surface (a refused flip leaves the edge, a unit test on a patch whose longer diagonal sags past
  the chord); a triangle under the floor whose circumcentre is in a boundary piece's diametral sphere splits that piece
  at its arc-length midpoint, the new node is in both faces' triangulations (the one face's on a seam edge, ADR-0050),
  and no triangle uses the old piece; a
  circumcentre outside the face in no sphere splits the nearest piece, unless that piece is a two-use piece the
  circumcentre is across, and a circumcentre within `COINCIDENT` of a two-use piece counts as off the face (CR [#3296]:
  `refine.rs`'s `a_two_use_piece_is_asked_for_a_point_on_it_or_in_its_sphere_never_for_one_across_it`, and `lib.rs`'s
  `a_ring_bore_settles_within_twelve_split_rounds` and `no_node_lands_a_hair_off_a_ring_cut`); so does one within `COINCIDENT` of a
  vertex of its triangle (CR [#3691]: `refine.rs`'s `a_circumcentre_on_an_existing_node_goes_in_no_triangle`); a piece under `MESH_MIN_PIECE` is refused and
  the mesh still returns; a corner under the floor between two constraint edges asks for none of its pieces (CR [#3377]:
  `small_angle.rs`'s `a_corner_under_the_floor_does_not_ask_for_its_pieces`, and the fetched
  `rumi-mesh-inhouse/tests/round_cap.rs`, stc_10 ap242-e2's surfaces inside the round cap); the round cap is `Failed` and names the face and the cap (a test with the cap set to 1 on barrel at 20 degrees, where
  more than one round is needed).
  The acceptance tests are plan [#2351]'s O1 and O2 (`rumi-mesh-tet/tests/surface_source.rs`), at `min_angle` 20 degrees
  (the user's floor, 2026-11-23): the sized hex prism, `triplet_barrel`, triplet lens 1 and Cooke Lens 1 have every
  triangle's 3D radius-edge ratio at most 2.5, every boundary edge piece at most `h`, every triangle's centroid within
  `chord` (0.01 mm) of the surface by `closest_point` from the 3D centroid, a watertight surface, nodes at most 1.25 times Gmsh's (the user's
  bar, 2026-11-22: at most 287, 7110, 1803 and 1045 against Gmsh's 230, 5688, 1443 and 836), no piece refused as too short, and `recover` adds 0 Steiner points. #2380 measured all of it at 20 degrees: 62, 6100,
  1356 and 854 nodes (0.27, 1.07, 0.94 and 1.02 times Gmsh's), worst radius-edge 0.93, 1.61, 1.03 and 1.44, 0 over
  `chord`, 0 Steiner points, and splits 0, 4, 0 and 0 in 1, 3, 1 and 1 rounds. (#2373 had 1.19 times at worst with
  spade's limit on; 30 degrees fails barrel, 1.36 times and 1 Steiner point.) The longest interior edge is recorded, not
  bounded.
  *What the floor does not promise.* A triangle may stay under 20 degrees where step 6 skips its circumcentre; #2380's
  barrel kept one at 18.11 degrees (radius-edge 1.61), from 4 circumcentres skipped as "in a face not live" (after #2456,
  #2458's barrel has 20.8 degrees and 1.410 at worst). The bound that
  holds is the radius-edge bar: a triangle's radius-edge ratio is `1 / (2 sin(smallest angle))`, so at most 2.5 means
  every smallest angle is at least 11.54 degrees, and that is what the tests assert, not 20. The tests record the
  count of triangles under `min_angle` and the smallest angle and do not bound the count.
- Oracle: O2 (`closed-form` `bar`: 10000 mm^3, 4200 mm^2 within `MASS_OCCT_REL`, 6 face tags, 8 nodes, 12 triangles);
  O3 (`reference` OCCT `<stem>.mass.json`, `property` the surface checks, node-on-face and centroid-sag by
  `query::closest_point`); O4 (`fixture` Onshape `<stem>.tess.json`).
- Checkers run: `Check::SURFACE` on every mesh in the tests and in debug builds.
- Corpus impact: none; the fixtures are read only.

- CR [#3332]: `rumi-mesh-inhouse/tests/ring_ends.rs`, `a_ring_s_planar_ends_reach_the_angle_floor` (Ring 17.5 x 40 x
  100 at 20 mm: no triangle of either planar end under the 20 degree floor; on main 238 of 268 and 237 of 265), and `refine.rs`'s
  `the_angle_loop_ends_on_the_third_pass_in_a_row_with_no_fewer_under`.
- CR [#3362]: `rumi-mesh-surf/tests/cone_apex.rs`, `a_wide_poles_fan_piles_no_nodes_at_the_apex` (the 60-degree cone
  `cone/apex_wide.step`, sized at 2 mm and unsized: the apex is the only surface node within `MESH_CHORD` of it; 75 and
  60 before the CR), and `refine.rs`'s `a_cones_apex_is_a_wide_pole_and_a_spheres_poles_are_not`.
- CR [#3375]: `lib.rs`'s `a_node_within_coincident_of_its_faces_axis_plane_is_moved_onto_it_and_one_farther_is_not`
  (a triangle on z = 10 with a corner an ulp above it, snapped, and one 10 x `COINCIDENT` above it, left), and
  `refine.rs`'s `a_triangle_on_a_piece_the_surface_bows_away_from_asks_for_the_piece` (z = 3 sin(pi u / 20)(1 - v / 20) on
  a 20 mm square, unsized: no inserted point within 1 mm of the bowed piece, and the piece asked; 91 points and no ask
  before the CR). The shared coordinate's test is spec E1-05's, `rumi-nurbs/tests/shared_coordinate.rs`.

## Out of scope

- Healing: a 3D gap between two faces' surfaces within the edge tolerance cannot open the mesh (each edge is sampled
  once), but a gap beyond it is E3-10's. A `Brep` that fails `Check::BREP` is refused by the checker, not repaired here.
- `NotImplemented { what: "rumi_mesh_surf::mesh: slit loop or trim" }`; a trim that has no edge and is not `Singular`;
  a face with no loop (a whole closed surface with no trim, which `rumi-step` always trims).
- Quality targets when `sizing` is `None`: the tet mesher's thresholds are R6's; spade's own angle limit is not used.
  When `sizing` is `Some`, `min_angle` is step 6's target, not a guarantee: a triangle stays under it where its
  circumcentre is skipped (`invert` does not converge, it lands in a face not live, in no kept triangle), where its
  boundary piece is refused as too short, and where the "no lower" stop fires. Grading other than
  the thin-wall cap's, and a full Ruppert split (every encroached piece, whether or not a bad triangle asks) are out of scope.
- Sized faces with a pole that no chart covers: a whole sphere, a sphere face 150 degrees or more from its middle (CR
  [#3429]), and, on a surface that is no analytic sphere, more than one pole, a cap of 75 degrees or more, and a face past
  a hemisphere (CR [#3147]). They are `NotImplemented`; an atlas of charts is a later item.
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
[#2278]: https://github.com/ELEOptics/rumi/issues/2278
[#2280]: https://github.com/ELEOptics/rumi/issues/2280
[#2449]: https://github.com/ELEOptics/rumi/issues/2449
[#2664]: https://github.com/ELEOptics/rumi/issues/2664
[#2666]: https://github.com/ELEOptics/rumi/issues/2666
[#2667]: https://github.com/ELEOptics/rumi/issues/2667
[#2796]: https://github.com/ELEOptics/rumi/issues/2796 [#2796]: https://github.com/ELEOptics/rumi/issues/2796
[#3147]: https://github.com/ELEOptics/rumi/issues/3147
[#3296]: https://github.com/ELEOptics/rumi/issues/3296
[#3151]: https://github.com/ELEOptics/rumi/pull/3151
[#3332]: https://github.com/ELEOptics/rumi/issues/3332
[#3325]: https://github.com/ELEOptics/rumi/issues/3325
[#3363]: https://github.com/ELEOptics/rumi/pull/3363
[#3362]: https://github.com/ELEOptics/rumi/issues/3362
[#3375]: https://github.com/ELEOptics/rumi/issues/3375
[#3377]: https://github.com/ELEOptics/rumi/issues/3377
[#3414]: https://github.com/ELEOptics/rumi/issues/3414
[#3428]: https://github.com/ELEOptics/rumi/issues/3428
[#3429]: https://github.com/ELEOptics/rumi/issues/3429
[#3436]: https://github.com/ELEOptics/rumi/issues/3436
[#3445]: https://github.com/ELEOptics/rumi/issues/3445
[#3432]: https://github.com/ELEOptics/rumi/issues/3432
[#3520]: https://github.com/ELEOptics/rumi/issues/3520
[#3559]: https://github.com/ELEOptics/rumi/issues/3559
[#3632]: https://github.com/ELEOptics/rumi/issues/3632
[#3633]: https://github.com/ELEOptics/rumi/issues/3633
[#3653]: https://github.com/ELEOptics/rumi/issues/3653
[#3541]: https://github.com/ELEOptics/rumi/issues/3541
[#3691]: https://github.com/ELEOptics/rumi/issues/3691
[#3679]: https://github.com/ELEOptics/rumi/issues/3679
