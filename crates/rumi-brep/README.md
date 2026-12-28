# rumi-brep

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

The B-rep model of spec E1-06 (ON_Brep port, ADR-0026, ADR-0027): vertices, edges, trims (ON_Brep's coedges),
loops, faces, shells and solids in one `Vec` arena per kind, over `rumi-nurbs` curves and surfaces. Depends on
`rumi-core`, `rumi-nurbs`, `rumi-predicates` and `thiserror`.

## Key types

- `Brep`: the arenas, read by slice (`vertices()`, ...) or id (`vertex(id)`, ...). Built only through `BrepBuilder`. `move_vertex(id, point)` sets a vertex's point and leaves every tolerance (no widening) and, in a debug build, runs the stored checker and panics naming the failed check (release builds do not). The `BrepChecker` the builder was given is kept out of `PartialEq` and `Debug`; there is no `Default`.
- `VertexId`, `EdgeId`, `TrimId`, `LoopId`, `FaceId`, `ShellId`, `SolidId`, `Curve3DId`, `Curve2DId`, `SurfaceId`:
  `Copy` index newtypes. Geometry is stored once and referenced by id.
- `Brep::set_face_tags(&[(FaceId, String)])`: sets the listed faces' tags (the in-house mesher tags a STEP's faces matched by value with it, row `step-faces`); geometry and tolerances unchanged.
- `BrepChecker` (`check(&Brep) -> Result<(), CheckFailure>`), `CheckFailure { check, site, detail }` and `NoChecker`, the visible no-op (ADR-0026). `rumi-validate::BrepChecks` implements the trait; `build()` and every mutator (today `move_vertex`) call it under `cfg(debug_assertions)`.
- `BrepBuilder::new(checker)`: takes the checker in every build profile and `build()` stores it on the `Brep`; in a debug build `build()` then runs it and panics naming the failed check. `add_*` returns ids (an id may name an entity added later); `build()` resolves every id, derives
  `Vertex::edges`, `Edge::trims`, `Trim::loop_`, `Loop::face` and, for `TrimInput { kind: None, .. }`, the trim kind
  (`Boundary`, `Mated`, `Seam`, `Singular`).
- `pcurve_edge_sample_gap(brep, edge, trim, surface, period, k) -> Result<Length, SampleGapError>` and `PCURVE_EDGE_SAMPLES`: the distance at sample `k` (`s = k / PCURVE_EDGE_SAMPLES`) from a trim's pcurve, mapped through its surface (uv wrapped by `period`), to its edge's curve. `build()`'s widening and `rumi-validate`'s `PcurveOnEdge` both call it, so they round alike. `SampleGapError` says whether a curve or the surface failed to evaluate.
- `point_gap(a, b) -> Length`: the distance between two points. `build()` widens a vertex's tolerance to it, and `rumi-validate`'s `VertexOnEdge` and `LoopClosure` measure with it, so both round alike on every platform.
- `BrepError`: `DanglingReference { entity, id }`, `DomainEmpty`, `Mismatch`; converts to
  `rumi_core::Error::Failed { what: "brep", .. }`.
- `query::bbox(&Brep, SolidId) -> Result<(Point3, Point3), rumi_core::Error>` (`src/query.rs`, spec E3-06 "Bounding box"): the box of
  the edges and non-planar faces sampled at 16 points per knot span (`spans()`), a face sample kept when its `(u, v)` is
  inside the loops (winding over the pcurve polygons, each loop tested at every whole period of a closed surface its uv
  box reaches, signs by `orient3d` on lifted points; the polygon of a loop that doesn't turn gets its first point again at its end, because the two pcurve ends that meet there can differ in their last digits; a face's two turning loops, one `+1` and one `-1` in one direction, are first joined into one closed polygon, the second moved by whole periods to start where the first ends, so a seam-free face tiles like a seamed one and a hole keeps the every-period test), each axis extreme refined by Newton on the NURBS. `Brep::solid_ids()`
  lists the solids.
- `query::surface_periods(&Brep, &Face, what) -> Result<[Option<Param>; 2], Error>` and
  `query::wrap_period(period, uv, lo) -> [Param; 2]`: the period of each direction in which a surface closes on itself
  (else `None`), and a `(u, v)` moved by whole periods into the domain starting at `lo`. `surface_periods` is
  called by the builder, `mass::properties`, `rumi-validate`'s `PcurveOnEdge` and `LoopClosure`, and `rumi-mesh-surf`'s
  chart, face, edges and refine; `wrap_period` by the builder and `rumi-mesh-surf`'s chart, face,
  edges and refine.
- `query::turns(&Brep, LoopId) -> Result<[i32; 2], Error>` (spec E3-05, plan #2664): the whole periods a loop's pcurves travel in `u` and `v`: minus the sum over every joint, the closing one included, of the joint's gap over the surface's period, rounded (0 where the surface does not close). `Failed` only when a pcurve cannot be evaluated. The one answer for the builder, checker, mass, queries and mesher.
- `query::face_bbox(&Brep, FaceId) -> Result<(Point3, Point3), rumi_core::Error>` (spec E3-09 v2, row `step-faces`): `bbox`'s rule on one
  face (its edges and, when not planar, its surface samples inside its loops); the extent a face match derives its direction tolerance from.
- `query::point_on_face(&Brep, FaceId, Point3) -> Result<bool, rumi_core::Error>` (spec E3-05): `Surface::invert` from the nearest
  knot-grid sample, then the distance within the face tolerance (largest `Edge.tolerance` on its loops, `BREP_DEFAULT` with
  none) and the same loop winding test as `bbox`; a point on a loop is on the face.
- `query::closest_point(&Brep, FaceId, Point3) -> Result<ClosestPoint, Error>`, `query::face_normal(&Brep, FaceId, Param, Param) -> Result<Vector3, Error>`
  and `query::edge_tangent(&Brep, EdgeId, Param) -> Result<Vector3, Error>` (spec E3-05): `closest_point` is the nearer of an
  interior candidate (`Surface::invert` from the nearest in-loop grid sample) and a boundary candidate (1D Newton on every
  loop edge, `on_edge` set; an edge wins a tie); `face_normal` is `S_u x S_v` unit, negated by `Face.reversed`, `Failed` at a
  pole or apex (parallel tangents, or one tangent much shorter than the other); `edge_tangent` is the unit `C'(t)` in increasing `t` of the edge's curve.
  The `Brep` keeps each face's loop polygons, knot-grid samples (point, in-loop flag) and loop-edge samples from its first `closest_point`
  (`query::Sweeps`, private): every later query of the face reads them, bit for bit as if rebuilt. A `Brep` is
  built with none; `move_vertex` and `set_face_tags` clear them (row chart-speed).
- `mass::face_area(&Brep, FaceId) -> Result<Area, rumi_core::Error>`: the area of one face, by the face integral of
  `mass::properties` below (same rules, same errors); for the closed-form check of a tagged face (ADR-0063).
- `mass::properties(&Brep, SolidId) -> Result<MassProperties, rumi_core::Error>` (`src/mass.rs`, spec E3-05 Algorithm 4):
  `MassProperties { area: Area, volume: Volume, centroid: Point3, closure: Ratio }` of a solid (every face of every shell,
  voids subtracted by their outward-from-material normals) by Gauss-Green: each face integral becomes
  `closed-integral F dv` over the face's pcurves, `F` the integrand integrated along `u` over the surface's knot spans,
  on the exact surface with no tessellation. Gauss-Legendre rules are tabulated in `mass.rs` (A&S 25.4, orders 2 to 10,
  12, 16, 20, 24, 32, 40, 48, 64) at the polynomial order plus 8 points; pcurves are cut at their own knots and at every
  crossing of a surface knot line. A face with turning loops (`query::turns`) has no seam trim: its `+1` and `-1` loops (one period in `u`, opposite senses; any other count or sense is `Failed`) are joined by a there-and-back segment, whose term is `integral F(u1, v) dv` from the `+1` loop's `v` to the `-1` loop's (a surface not closed in `v`). `closure` is `|sum of vector areas| / area` (zero for a closed shell; reported, not
  enforced). `Failed { what: "brep mass" }` when a face's loops enclose no positive `(u, v)` area (loops counter-clockwise
  on a face that is not reversed, clockwise on a reversed one, as `CONVENTIONS.md`), a loop leaves the domain of an
  open surface direction by more than its trim's parameter tolerance (a closed direction is extended by whole periods,
  so a loop may cross its seam), or the volume is not positive.

Tolerances (ADR-0027, spec E1-06 "Tolerances"): `add_vertex` and `add_edge` take `BREP_DEFAULT`; `add_vertex_tol` and
`add_edge_tol` take an explicit `DistTol` (the importer's). `build()` rejects a tolerance below `BREP_FLOOR`
(`ToleranceBelowFloor`) or above the ceiling (`ToleranceAboveCeiling`, `needed` = the given value), widens each vertex and edge to its vertex-to-edge-end gap, and each edge to its edge-to-face gap (the largest distance from its 3D curve to the surface of each face whose loops use it, at 64 samples per span: a fitted pcurve can overshoot an open direction of the domain between sparser samples, past the trim's `ParamTol`, and `mass` then refuses; an edge that widens for that gap also covers its pcurve-to-edge distance at the `PcurveOnEdge` checker's samples), never tightening, and rejects a gap
above the ceiling (`with_ceiling`, default `IMPORT_BOOLEAN`; `ToleranceAboveCeiling`). `BrepBuilder::widen_edge(edge, to)` records a widening the caller measured (a loop that closes only within `to`): `build()` keeps it when it is in `[BREP_FLOOR, ceiling]` (else `ToleranceBelowFloor` or `ToleranceAboveCeiling`), never tightens, and the trims' `ParamTol` derive from it as from any edge tolerance. `BrepBuilder::widened()` lists
what would be widened, the recorded ones included, largest `to` first (call it before `build()`, which consumes the builder); it is empty while an id is unresolved and when an edge's gap to a face cannot be measured (no sample evaluates), where `build()` returns `Mismatch`. A trim's `ParamTol` is its edge's (a
singular trim: its vertex's) tolerance over the maximum `|S_u|`, `|S_v|` on a 5 x 5 grid, not below `KNOT_ROUND_OFF`; `build()` then raises a trim's to its pcurve end's gap to the next trim's start in its loop when the surface points there lie within the two edges' tolerances together (the surface's scale is smaller where they meet than its maximum), and leaves a gap past that, or one of half a period or more in a closed direction (a pcurve on the wrong branch), to the loop-closure check.
`BrepBuilder::heal(heal)` (spec E3-10, before `build()`) moves each vertex whose edges' ends lie within `heal` of each other, but outside the vertex's tolerance, to the midpoint of their farthest pair. It keeps the vertex tolerance, moves no curve, pcurve or surface, and returns a `HealReport` (`moved`: one `Moved` per vertex, in vertex order; `widened`: left empty for the caller to fill from `build()`). `move_vertex` and `set_face_tags` (a face's tag only, spec E3-09 v2; the stored checker runs after it in a debug build) are the only mutators on a built `Brep`.

## Test

`cargo test -p rumi-brep`.
