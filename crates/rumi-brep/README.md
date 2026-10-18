# rumi-brep

The B-rep model of spec E1-06 (ON_Brep port, ADR-0026, ADR-0027): vertices, edges, trims (ON_Brep's coedges),
loops, faces, shells and solids in one `Vec` arena per kind, over `rumi-nurbs` curves and surfaces. Depends on
`rumi-core`, `rumi-nurbs`, `rumi-predicates` and `thiserror`.

## Key types
- `Brep`: the arenas, read by slice (`vertices()`, ...) or id (`vertex(id)`, ...). Built only through `BrepBuilder`. `move_vertex(id, point)` sets a vertex's point and leaves every tolerance (no widening) and, in a debug build, runs the stored checker and panics naming the failed check (release builds do not). The `BrepChecker` the builder was given is kept out of `PartialEq` and `Debug`; there is no `Default`.
- `VertexId`, `EdgeId`, `TrimId`, `LoopId`, `FaceId`, `ShellId`, `SolidId`, `Curve3DId`, `Curve2DId`, `SurfaceId`:
  `Copy` index newtypes. Geometry is stored once and referenced by id.
- `BrepChecker` (`check(&Brep) -> Result<(), CheckFailure>`), `CheckFailure { check, site, detail }` and `NoChecker`, the visible no-op (ADR-0026). `rumi-validate::BrepChecks` implements the trait; `build()` and every mutator (today `move_vertex`) call it under `cfg(debug_assertions)`.
- `BrepBuilder::new(checker)`: takes the checker in every build profile and `build()` stores it on the `Brep`; in a debug build `build()` then runs it and panics naming the failed check. `add_*` returns ids (an id may name an entity added later); `build()` resolves every id, derives
  `Vertex::edges`, `Edge::trims`, `Trim::loop_`, `Loop::face` and, for `TrimInput { kind: None, .. }`, the trim kind
  (`Boundary`, `Mated`, `Seam`, `Singular`).
- `BrepError`: `DanglingReference { entity, id }`, `DomainEmpty`, `Mismatch`; converts to
  `rumi_core::Error::Failed { what: "brep", .. }`.
- `query::bbox(&Brep, SolidId) -> Result<(Point3, Point3), rumi_core::Error>` (`src/query.rs`, spec E3-06 "Bounding box"): the box of
  the edges and non-planar faces sampled at 16 points per knot span (`spans()`), a face sample kept when its `(u, v)` is
  inside the loops (winding over the pcurve polygons, each loop tested at every whole period of a closed surface its uv
  box reaches, signs by `orient3d` on lifted points), each axis extreme refined by Newton on the NURBS. `Brep::solid_ids()`
  lists the solids.
- `query::point_on_face(&Brep, FaceId, Point3) -> Result<bool, rumi_core::Error>` (spec E3-05): `Surface::invert` from the nearest
  knot-grid sample, then the distance within the face tolerance (largest `Edge.tolerance` on its loops, `BREP_DEFAULT` with
  none) and the same loop winding test as `bbox`; a point on a loop is on the face.
- `query::closest_point(&Brep, FaceId, Point3) -> Result<ClosestPoint, Error>`, `query::face_normal(&Brep, FaceId, Param, Param) -> Result<Vector3, Error>`
  and `query::edge_tangent(&Brep, EdgeId, Param) -> Result<Vector3, Error>` (spec E3-05): `closest_point` is the nearer of an
  interior candidate (`Surface::invert` from the nearest in-loop grid sample) and a boundary candidate (1D Newton on every
  loop edge, `on_edge` set; an edge wins a tie); `face_normal` is `S_u x S_v` unit, negated by `Face.reversed`, `Failed` at a
  pole or apex (parallel tangents, or one tangent much shorter than the other); `edge_tangent` is the unit `C'(t)` in increasing `t` of the edge's curve.

Tolerances (ADR-0027, spec E1-06 "Tolerances"): `add_vertex` and `add_edge` take `BREP_DEFAULT`; `add_vertex_tol` and
`add_edge_tol` take an explicit `DistTol` (the importer's). `build()` rejects a tolerance below `BREP_FLOOR`
(`ToleranceBelowFloor`) or above the ceiling (`ToleranceAboveCeiling`, `needed` = the given value), widens each vertex and edge to its vertex-to-edge-end gap, never tightening, and rejects a gap
above the ceiling (`with_ceiling`, default `IMPORT_BOOLEAN`; `ToleranceAboveCeiling`). `BrepBuilder::widened()` lists
what would be widened (call it before `build()`, which consumes the builder). A trim's `ParamTol` is its edge's (a
singular trim: its vertex's) tolerance over the maximum `|S_u|`, `|S_v|` on a 5 x 5 grid, not below `KNOT_ROUND_OFF`.
`move_vertex` is the only mutator.

## Test
`cargo test -p rumi-brep`.
