# rumi-brep

The B-rep model of spec E1-06 (ON_Brep port, ADR-0026, ADR-0027): vertices, edges, trims (ON_Brep's coedges),
loops, faces, shells and solids in one `Vec` arena per kind, over `rumi-nurbs` curves and surfaces. Depends on
`rumi-core`, `rumi-nurbs` and `thiserror`.

## Key types
- `Brep`: the arenas, read by slice (`vertices()`, ...) or id (`vertex(id)`, ...). Built only through `BrepBuilder`.
- `VertexId`, `EdgeId`, `TrimId`, `LoopId`, `FaceId`, `ShellId`, `SolidId`, `Curve3DId`, `Curve2DId`, `SurfaceId`:
  `Copy` index newtypes. Geometry is stored once and referenced by id.
- `BrepBuilder`: `add_*` returns ids (an id may name an entity added later); `build()` resolves every id, derives
  `Vertex::edges`, `Edge::trims`, `Trim::loop_`, `Loop::face` and, for `TrimInput { kind: None, .. }`, the trim kind
  (`Boundary`, `Mated`, `Seam`, `Singular`).
- `BrepError`: `DanglingReference { entity, id }`, `DomainEmpty`, `Mismatch`; converts to
  `rumi_core::Error::Failed { what: "brep", .. }`.

Entity tolerances are `COINCIDENT` (the value ADR-0027 names `BREP_DEFAULT`) until the ADR-0027 constants land;
tolerance propagation, the floor and ceiling checks, the mutators and the checker hook are later items.

## Test
`cargo test -p rumi-brep`.
