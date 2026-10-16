# rumi-brep

The B-rep model of spec E1-06 (ON_Brep port, ADR-0026, ADR-0027): vertices, edges, trims (ON_Brep's coedges),
loops, faces, shells and solids in one `Vec` arena per kind, over `rumi-nurbs` curves and surfaces. Depends on
`rumi-core`, `rumi-nurbs` and `thiserror`.

## Key types
- `Brep`: the arenas, read by slice (`vertices()`, ...) or id (`vertex(id)`, ...). Built only through `BrepBuilder`. `move_vertex(id, point)` sets a vertex's point and leaves every tolerance (no widening) and, in a debug build, runs the stored checker and panics naming the failed check (release builds do not). `checker()` is the `BrepChecker` the builder was given, kept out of `PartialEq` and `Debug`; `Default` holds `NoChecker`.
- `VertexId`, `EdgeId`, `TrimId`, `LoopId`, `FaceId`, `ShellId`, `SolidId`, `Curve3DId`, `Curve2DId`, `SurfaceId`:
  `Copy` index newtypes. Geometry is stored once and referenced by id.
- `BrepChecker` (`check(&Brep) -> Result<(), CheckFailure>`), `CheckFailure { check, site, detail }` and `NoChecker`, the visible no-op (ADR-0026). `rumi-validate::BrepChecks` implements the trait; `build()` and every mutator (today `move_vertex`) call it under `cfg(debug_assertions)`.
- `BrepBuilder::new(checker)`: takes the checker in every build profile and `build()` stores it on the `Brep`; in a debug build `build()` then runs it and panics naming the failed check. `add_*` returns ids (an id may name an entity added later); `build()` resolves every id, derives
  `Vertex::edges`, `Edge::trims`, `Trim::loop_`, `Loop::face` and, for `TrimInput { kind: None, .. }`, the trim kind
  (`Boundary`, `Mated`, `Seam`, `Singular`).
- `BrepError`: `DanglingReference { entity, id }`, `DomainEmpty`, `Mismatch`; converts to
  `rumi_core::Error::Failed { what: "brep", .. }`.

Tolerances (ADR-0027, spec E1-06 "Tolerances"): `add_vertex` and `add_edge` take `BREP_DEFAULT`; `add_vertex_tol` and
`add_edge_tol` take an explicit `DistTol` (the importer's). `build()` rejects a tolerance below `BREP_FLOOR`
(`ToleranceBelowFloor`) or above the ceiling (`ToleranceAboveCeiling`, `needed` = the given value), widens each vertex and edge to its vertex-to-edge-end gap, never tightening, and rejects a gap
above the ceiling (`with_ceiling`, default `IMPORT_BOOLEAN`; `ToleranceAboveCeiling`). `BrepBuilder::widened()` lists
what would be widened (call it before `build()`, which consumes the builder). A trim's `ParamTol` is its edge's (a
singular trim: its vertex's) tolerance over the maximum `|S_u|`, `|S_v|` on a 5 x 5 grid, not below `KNOT_ROUND_OFF`.
`move_vertex` is the only mutator.

## Test
`cargo test -p rumi-brep`.
