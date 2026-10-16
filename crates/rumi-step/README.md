# rumi-step

STEP (AP214, AP242) B-rep reader into `rumi-brep` (spec `agent_docs/specs/E3-06-step-reader.md`). Own Part 21
reader, no STEP dependency (ADR-0028). The syntax layer and planar geometry exist so far; topology and the
analytic and B-spline entities land with the plan #834 items after them.

## Key types
- `part21::parse(bytes) -> Result<File, Error>` (`src/part21.rs`, the one module that knows the file syntax, so
  ADR-0028's choice changes one file): `File { header, instances }`, `Instance { id, parts }` (a complex instance has
  several `Part { name, params }`), `Param` (`Int`, `Real`, `Str`, `Enum`, `Ref`, `List`, `Typed`, `Null` for `$`,
  `Star` for `*`).
- Subset: one `HEADER` and one `DATA` section, `/* */` comments, string encodings apostrophe doubling, `\\`, `\X\`,
  `\X2\`...`\X0\`, `\S\`. An `ANCHOR` or `REFERENCE` section, a repeated instance number or anything else outside the
  grammar is `Error::Parse { offset, detail }`.
- `geometry::Geometry::new(&File)` indexes instances and reads the length unit (`SI_UNIT` metre with no, milli, centi
  or kilo prefix; else `Error::Units`). `point`, `vector`, `frame` (right-handed: Z = `axis`, X =
  `ref_direction` made perpendicular, Y = Z x X), `face_plane` (degree-1 `Surface` over a uv box in mm) and `line`
  (degree-1 `Curve3D` between two vertices) return mm. Any other surface or curve entity is
  `Error::Unsupported { entity, id }`; `Dangling` and `BadParameter` name a bad reference or value.
- `pcurve::fit(&Trim) -> Result<Curve2D, Error>`: the pcurve of an edge on a face's surface, computed by
  `Surface::invert` at 8 samples (doubled to 64) and a cubic interpolation, or one segment for a straight edge on a
  plane; accepted when the 3D gap is within the edge tolerance at `PcurveOnEdge`'s samples and midpoints, else
  `Error::PcurveFit { face, edge, gap, spans }`. Over `[0, 1]`, linear in the trim fraction; a closed direction is
  unwrapped (values may leave the domain). A circle on a plane is fitted, not `circle_arc_2d`.
- Instance numbers are kept as written; references are not resolved here.

## Test
`cargo test -p rumi-step`. `tests/fixtures.rs` holds O3 (`planar_fixtures_match_the_oracle`, ignored until #846)
and reads the recorded `fixtures/step/<stem>.oracle.json`. Depends on `rumi-core`, `rumi-nurbs`, `thiserror`; `serde` and
`serde_json` are dev-dependencies.
