# rumi-step

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

STEP (AP214, AP242) B-rep reader into `rumi-brep` (spec `agent_docs/specs/E3-06-step-reader.md`). Own Part 21
reader, no STEP dependency (ADR-0028). It reads the syntax layer, planes and lines, `CIRCLE`,
`ELLIPSE` (an edge curve, trimmed on its eccentric angle),
`CYLINDRICAL_SURFACE`, `CONICAL_SURFACE`, `SPHERICAL_SURFACE`, `TOROIDAL_SURFACE` (a fillet torus, closed in `u` only), `SEAM_CURVE`, `SURFACE_CURVE` (its 3D curve), `VERTEX_LOOP`, pole
`Singular` trims, the synthesised seam of a closed-in-u B-spline face (a cylinder, cone band, torus band, whole sphere or cap has none, below; a sphere zone, a band between two rims, keeps its file seam until #2947), and a closed B-spline face's own seam edge (a loft or a swept pipe, below).
A single-bound `B_SPLINE_SURFACE_WITH_KNOTS` face and `B_SPLINE_CURVE_WITH_KNOTS` edges, rational or not (the `RATIONAL_B_SPLINE_*` complex instances, weights checked before the
constructor). Anything else outside the spec's coverage table is `Error::Unsupported`.

## Key types
- `part21::parse(bytes) -> Result<File, Error>` (`src/part21.rs`, the one module that knows the file syntax, so
  ADR-0028's choice changes one file): `File { header, instances }`, `Instance { id, parts }` (a complex instance has
  several `Part { name, params }`), `Param` (`Int`, `Real`, `Str`, `Enum`, `Ref`, `List`, `Typed`, `Null` for `$`,
  `Star` for `*`).
- Subset: one `HEADER` and one `DATA` section, `/* */` comments, string encodings apostrophe doubling, `\\`, `\X\`,
  `\X2\`...`\X0\`, `\S\`. An `ANCHOR` or `REFERENCE` section, a repeated instance number, parameter lists nested past
  64 levels (`MAX_NESTING`) or anything else outside the grammar is `Error::Parse { offset, detail }`.
- `geometry::Geometry::new(&File)` indexes instances and reads the units of the first `LENGTH_UNIT` and `PLANE_ANGLE_UNIT`
  complexes (for a fragment with no solids). `read` binds the units of the `GLOBAL_UNIT_ASSIGNED_CONTEXT` of each
  solid-holding representation instead: an unused context is ignored, contexts that disagree are `Error::Units`, and a
  representation whose context is `$` falls back to the first units in the file. A length is an `SI_UNIT` metre
  (no, milli, centi or kilo prefix) or a `CONVERSION_BASED_UNIT` of one (measure value times the SI scale, one level);
  an angle is radians or a `CONVERSION_BASED_UNIT` on radians (degrees); else `Error::Units`. A cone's `semi_angle`
  is converted to radians. `point`, `frame` (right-handed: Z = `axis`, X =
  `ref_direction` made perpendicular, Y = Z x X), `face_plane` (the analytic plane over a uv box in mm; `Quadric::patch` likewise builds the analytic cylinder, cone, sphere and torus) and `line`
  (degree-1 `Curve3D` between two vertices) return mm. Any other surface or curve entity is
  `Error::Unsupported { entity, id }`; `Dangling` and `BadParameter` name a bad reference or value.
- `pcurve::fit(&Trim) -> Result<Curve2D, Error>`: the pcurve of an edge on a face's surface, tried in
  this order: a rational quadratic edge (a circle or ellipse arc) on a plane is its exact image (`conic_on_plane`,
  each span split in 4); a straight edge on a plane is one segment; a B-spline edge of degree 2 or more, or a polyline of more than two points, on a plane is its exact affine image (`bspline_on_plane`, #2285; the guard is `degree > 1 || control points > 2`); any other trim is inverted by `Surface::invert`
  at 8 samples (doubled to 64) and cubic-fitted. Accepted when the pcurve's surface point is within the edge tolerance of the edge point's projection
  `S(invert(p))` at 65 evenly spaced fractions `s = k/64` of the trim (`PcurveOnEdge`'s samples and midpoints among them; spec E3-06, "A B-spline surface keeps the fit"), else `Error::PcurveFit { face, edge, gap, spans }` (a fit past 64 spans; `read` sets no edge ceiling, ADR-0045). An edge off its surface is
  widened to the gap by `BrepBuilder::build()` (ADR-0027) and listed in `StepSolid::widened`. Over `[0, 1]`, linear in the trim fraction; a closed direction is
  unwrapped (values may leave the domain), but a value outside the knot range whose surface point moves by no more
  than the edge tolerance when clamped is snapped to the range end (inversion noise).
  Every trim on a cylinder, cone, torus or sphere face is lifted, not fitted: `topology::periodic_trims` lifts each loop
  (`lifted_trims`, through `pcurve::lift_loop`; the lifted `Curve2D` kind, the first trim at the period nearest `u0`), and where a loop
  meets a pole row it inserts a `Singular` trim (`insert_pole_trims`, rows from `Surface::poles()`). The face's box is the fixed turn
  `(u0, u0 + tau)` in `u` and, in `v`, grown to cover every lifted trim at 65 samples (`lifted_box`), a torus's seeded empty box, and
  the ends snapped onto the pole rows. A loop that closes only within `lift_loop`'s remainder widens its last edge; a joint at a pole is not part of that remainder (the `Singular` trim closes it, spec E3-06, "The integer test"), only a joint open elsewhere is.
- `topology::StepModel { solids, free_curves }`, `FreeCurveSet { id, curves }` (one per `GEOMETRIC_CURVE_SET`: the Cooke's 40 sets of 279 `TRIMMED_CURVE`s, in no solid), `StepSolid { brep, product, instance, occurrence, reversed_loops, declared, widened, seam_pieces }` (`declared`: the uncertainty the solid's own context declares, `Option<DistTol>`; `widened`: what `BrepBuilder::widened()` reports for the solid, largest `to` first; `reversed_loops`: the ids of the `FACE_BOUND`s the shell-wide edge-use repair reversed, as OCCT writes a concave fillet's loop running the same way as its neighbours over two edges; `seam_pieces`: per full-turn cylinder face the reader gave no seam edge, the distinct seam edges the file gave there per closed direction `[u, v]`, which `SolidSummary::turns` counts, CR #2848), and
  `rumi_step::read(bytes, tolerance: DistTol, checker) -> Result<StepModel, Error>` (`src/topology.rs`): one `Brep` per
  `MANIFOLD_SOLID_BREP` per placement, in the file's `SHAPE_DEFINITION_REPRESENTATION` order. `tolerance` is every
  vertex's and edge's tolerance; `read` refuses on no gap size (no builder ceiling; `tolerance` is the threshold above which an edge or vertex is listed in `widened`, ADR-0045); `StepSolid::declared` keeps the length uncertainty the solid's own context declares (`GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT`, converted by its length unit; spec E3-06 "Inputs", ADR-0037); `checker` goes to each `BrepBuilder::new`. `same_sense` of face, bound
  and edge compose into `Face::reversed` and `Trim::reversed`; the outer loop is a `FACE_OUTER_BOUND`, a lone bound, or
  the one loop with positive signed area seen with the outward normal (`rumi-predicates` `orient3d` on lifted points,
  as there is no `orient2d`), else `Error::OuterBound`. Genus is `(2 - (V - E + F - R)) / 2` per shell, else
  `Error::Genus`. A placement (`NEXT_ASSEMBLY_USAGE_OCCURRENCE` + `ITEM_DEFINED_TRANSFORMATION`) is applied by
  rewriting a copy of the file's points and directions, so a part under two occurrences gives two solids. An unreached
  solid (named by its own entity and number), an ABSR `MAPPED_ITEM` (named `MAPPED_ITEM`, with its own number) or a nested `NEXT_ASSEMBLY_USAGE_OCCURRENCE` is `Error::Unsupported`.
  Covered: planes, cylinders, cones, spheres, fillet tori (closed in `u` only, with a per-face tube cut opposite the
  seam; a seamless face not closed in `u`, a partial turn, has its tube cut opposite the circular mean of its samples' tube angles), lines, circles and ellipses; a `SEAM_CURVE` or `SURFACE_CURVE` reads as its 3D
  curve; a `VERTEX_LOOP` bound that is a whole sphere face gets two loops of one pole `Singular` trim each, and no meridian or edge.
  A cap or apex face (a cone or sphere face whose one bound, with the seam the file may give dropped, turns once about the axis, whatever the rim's shape; NIST FTC 6 rd's sphere caps, FTC 7 rd's drill-point cones) has no seam (plan #2664, `cap_face`): a loop of the rim's lifted trims and a loop of one pole `Singular` trim that turns back, the pole the cone's apex or the sphere's pole the rim's turn and the face's sense say is inside. A rim off the surface is no cap and the face is read as any other. A sphere face bounded by one great circle through the poles (a hemisphere) splits it at the far pole, each half a meridian.
  A sphere face of three edges with a vertex at a pole (an octant, Plan #1752 case A) closes its loop at the pole whatever the `u` there, and `insert_pole_trims` adds the `Singular` trim between the two meridians.
  A B-spline face's collapsed row (found at any of the four ends of its domain by `pcurve::poles`, NIST CTC 2 ap242-e2's `#2891`) gets its `Singular` trim the same way, where two trims meet at the row with different coordinates along it.
  A cylinder face, a cone band (a cone whose edges do not reach the apex; one that does is a cap, above) and a torus band have no seam edge (plan #2664, spec E3-06 "Seam-free analytic faces"): an edge the face uses twice in
  opposite senses is dropped and the rest of that bound relinks end vertex to start vertex into loops (`relink`), so a
  bound that starts mid-rim and a hole across the seam both come out closed. Each loop is lifted and its turns summed
  (`pcurve::lift_loop`'s `turns`); the loops that turn are none or one `+1` and one `-1` (`pair_rims`), the one that turns
  `+1` (`-1` on a reversed face) `Outer`, the other `Inner`, both starting at the angle of the `Outer` rim's first vertex
  that the other has a vertex at too. A rim with no partner is `LoopNotClosed` when the file had a seam, else
  `Error::Unsupported` naming the surface; two rims at one height are `Error::Unsupported` naming the `ADVANCED_FACE`. A rim at another
  angle than the other's is split there (`plan_split`, still run). A bound of several arcs that round a full turn
  beside a closed circle is two rims too. A torus band's tube range runs from the `Outer` rim's tube angle on to the other rim's, so the cut
  lies opposite its middle and a band past half the tube reads on the side the rims say (`tube_cut_between_rims`, #1648);
  a torus closed in both directions, whose only edges are seams, is `Error::Unsupported` naming the surface. Bounds beside
  those two circles that are not a lone circle about the axis (NIST FTC 10 rb's cross holes, closed B-spline edges) are
  holes in the wall and stay inner loops of their own (`split_holes`). A cone face bounded by one closed circle (about the axis) and one bound of several arcs that round a
  full turn (the seamless band) has no seam; when the circle's vertex is at another angle than the first arc's start, `plan_split` splits the circle at that angle (`band_beside_circle`, `full_turn`, `seam_point`); arcs short of a full turn or with no circle beside them are not read (the face stays `Error::Unsupported`).
  A cone and a torus read as the analytic `Surface::cone` and `Surface::torus`. A cone placed at its apex (radius 0, or `|r| <= COINCIDENT`, read as 0), or whose edges reach it within the import tolerance (`Quadric::at_apex`, by `frame_along_axis`), is framed at the apex, so the reader's apex row is `v = 0`,
  with an apex `Singular` trim; a cone face bounded by its rim and a `VERTEX_LOOP` at the apex, by its rim and a seam to the apex, or by its rim alone (NIST FTC 7 rd's `#6710`, the apex implicit) reads as a cap (above), a rim whose vertex is off the reference direction split there (`plan_split`); a lone `VERTEX_LOOP` on a cone, with no rim, stays `Error::Unsupported`.
  A partial-turn cone face bounded by two generator `LINE`s meeting at the apex vertex and a rim arc (the NIST corpus
  form) is lifted, not fitted: an anchor at the apex takes the angle `u` of its neighbouring anchor on the
  same edge (`pcurve::lift_anchors`), and a `Singular` trim joins two trims that meet there with different `u`.
  The same face placed off its apex (radius above `COINCIDENT`, NIST CTC 5 rd's `#4932`) has its generators at their own
  angles inside the `u` range: the pcurve after a generator that ends at the apex leaves from that next generator's angle.
  A whole torus (a face closed in `u` and `v`) and a seamless periodic face bounded by a `VERTEX_LOOP` is `Error::Unsupported` with the surface's own id; a seamless periodic face whose circles are all at one height is `Error::Unsupported` naming the `ADVANCED_FACE` (spec E3-06, "The surface swap").
  A `B_SPLINE_SURFACE_WITH_KNOTS` face, rational or not, reads on its own surface, its bounds fitted as a plane's are (but for a loop with a seam, the file's or synthesised, below); a
  `B_SPLINE_CURVE_WITH_KNOTS` edge reads as itself, cut to its vertices (each projected onto the curve, the curve split there by knot insertion, degree kept) when they lie inside it. An edge across a closed curve's closing point reads as its piece, the two pieces joined at a C0 knot; an open curve with the end vertex not after the start is `Error::Unsupported`. A B-spline face closed in u or v (first and last ends coincide; u is checked first)
  bounded by two closed edges and no seam edge gets a synthesised seam on the closed direction's iso-line through the first rim's
  vertex: the iso-curve, interpolated through the surface and doubled until within the import tolerance (`pcurve::iso_curve`); a seam
  that cannot be fitted is `Error::Unsupported` with the surface's id. A loop that uses one edge both ways on a closed B-spline surface (the file's own seam, #3560) has each trim's fit start where the one before ended (`own_seam_trims`), so the two uses of the seam land on the two ends of the closed direction; the loop starts after a collapsed row, and one that lands a whole period outside the range is fitted again from the shifted start. A small gap reads, its edge widened and listed in `widened`. A loop off by a period (a joint half a period or more apart, joints at a pole aside; an edge the loop uses once still past the range by more than the largest joint gap and, in space, the import tolerance, as a hole across the seam is; or the seam edge half a period or more past it) is `Error::Unsupported` naming the surface. The seam edge's own strays short of that are gaps, so a seam that misses its pole reads; there the `Singular` trim runs between its neighbours' ends. A closed B-spline side whose loop uses the file's own seam and has a second joint at a collapsed row (a pole) is `Unsupported`, naming the surface. A pole whose vertex is off the collapsed row by more than the import tolerance is not counted, so such a side can still read with no area (#3706). On a side with at most one pole, where the loop starts, no seam gap tried put a hole on the other side (292 reads, #3612). When the second rim's vertex is off that line, the rim is
  split where it crosses it (`plan_split`, so the cap sharing the rim uses the halves too) and the loop runs the halves from that
  point; the rims' pcurves start at their vertices, unwrapped across the knot range's end, and rims' ends that meet match by surface
  distance within the import tolerance, not `KNOT_ROUND_OFF`. A cone band's or torus band's fitted rims are lifted; a sphere face with fitted rims (the exception to the lift, above) keeps a straight seam at the ends of its closed direction.
  The AP242 solid chain is read: only an SDR whose definition is a `PRODUCT_DEFINITION_SHAPE` yields a solid (a
  geometric-validation-property SDR, on a `SHAPE_ASPECT`, is skipped silently); its `SHAPE_REPRESENTATION` that lists a
  `MANIFOLD_SOLID_BREP` yields it, and one joined by a plain `SHAPE_REPRESENTATION_RELATIONSHIP` (either order)
  to an `ADVANCED_BREP_SHAPE_REPRESENTATION` yields that ABSR's solids, named from the SDR's product (also through
  `PRODUCT_DEFINITION_FORMATION_WITH_SPECIFIED_SOURCE`); a solid listed by two representations (an SR and the ABSR an SRR
  joins to it) is built once, with the placements of both merged; a sketch's curve-set representation yields none. `classify`
  compares against the import tolerance; the trims on a cylinder, cone, torus or sphere face are lifted
  (#2365, #2293, `lifted_trims`).
  Anything else (any other entity) is `Error::Unsupported`.
- `rumi_step::read_healed(bytes, import: DistTol, heal: DistTol, checker) -> Result<HealedModel { model: StepModel, reports: Vec<HealReport> }, Error>` (`src/topology.rs`, spec E3-10): `read` with healing. `import` is the tolerance the build starts from (the Cooke reads at `IMPORT_COOKE`); `read` and the build here have no edge ceiling (ADR-0041, ADR-0045), so an edge any distance past its declared value reads and is listed in `widened`; each solid's vertices move to their edges' ends within `heal` (`BrepBuilder::heal`) before `build()`, and `reports` (one per solid, in order) list what moved and what was widened. A `LINE` edge is built through the healed vertices; surfaces and B-spline curves are not changed.
- `StepModel::summary(&self) -> Result<Summary, Error>
  { solids: Vec<SolidSummary { faces, edges, turns, bbox }>, free_curves }` (`src/summary.rs`): the spec's comparison rule, not
  a `Brep` method. `edges` counts distinct edges of non-singular trims; `turns` counts, per closed direction a face's loops turn in, the distinct seam edges the file gave there (`StepSolid::seam_pieces`, set by `relink`), one when it gave none (the oracle compares `edges + turns`); `bbox` (a `Point3` min and max) is `rumi_brep::query::bbox` (knot-grid samples of edges and non-planar faces kept
  inside the loops, Newton extremes), so a whole sphere's box reaches its equator whatever its frame's rotation.
  `free_curves` is the number of `StepModel::free_curves` sets (one parse, no second pass over the file). `ORACLE_BBOX_TESS`
  (`rumi-core::tolerance`) is the looser tessellation-box tolerance for B-spline solids; the Cooke comparison uses it.
  The Cooke's Lens 2 (#298) has 3 edges against the recorded 4: a known healed split the comparison allows (spec E3-06).
- Instance numbers are kept as written; `Geometry` does not resolve references (the topology layer reads them
  through its `pub(crate)` instance map).

## What plan #1569 learned (NIST corpus, 33 files)
- Declared uncertainty is a ceiling, not noise: 7 of the 8 `PcurveFit` files measured edge curves 1e-3 to 2e-2 mm off their face's surface, above the import tolerance and inside the `UNCERTAINTY_MEASURE_WITH_UNIT` the file declares. `read` no longer refuses on it (ADR-0045): the gap is widened and reported in `StepSolid::widened`, against the file's `declared` value (roadmap Facts, "Row Z's count by case").
- A cone's apex is a point, not a loop: a radius with `|r| <= COINCIDENT` at the placement is read as 0, the apex. A face bounded by its rim alone has the apex implicit. An anchor at the apex takes the neighbouring anchor's `u` on the same edge (`lift_anchors`), and the trim there is `Singular`.
- `ELLIPSE` occurs only as an edge curve between a plane and a cylinder or B-spline face, never free, so it needs no free-curve path.
- Seamless periodic faces carry no seam edge in the file. A cylinder face bounded by two closed circles reads as two rims and no seam; a cone band and a torus band read the same way; a rim whose vertex is elsewhere is split there. A sphere cap reaches an implicit pole, and a hemisphere splits at the far pole (see Covered above). The hemisphere's rim is split into two meridian halves (`hemisphere_split`, no seam edge), each lifted like any sphere trim, with `Singular` trims at the poles (#1717 fitted them before the lift).
- A periodic loop that does not close widens the edge where it fails (ADR-0045). An edge used the same way twice that no loop reversal repairs is refused as `BadParameter` on its `EDGE_CURVE`. The remaining failures are the circle-cursor `LoopNotClosed` (a whole turn) and other typed errors; see Facts, "Row Z's scoreboard run".

## Test
`cargo test -p rumi-step`. `tests/corpus.rs` scores every `.stp`/`.step` of a tier (`RUMI_CORPUS`, default `fixtures/step/nist`) against its `step_import` records: OCCT-refused (apart), matched, mismatched (the field), or refused by `Error` variant and entity, per `FILE_NAME` originating system; it prints a table and writes `corpus-scoreboard.json` to `CARGO_TARGET_TMPDIR` (`target/tmp`). `tests/common/mod.rs` holds the record types and comparison helpers `fixtures.rs` and `corpus.rs` share. `tests/fixtures.rs` holds O3 (`planar_fixtures_match_the_oracle`:
`Check::BREP`, then faces, edges and bbox matched one to one per solid)
and reads the recorded `fixtures/step/<stem>.oracle.json`. `tests/coverage.rs` holds plan #1366's O1-O3:
`boss` and `rational` match `<stem>.oracle.json` and `<stem>.mass.json`; a whole torus (closed in `u` and `v`) is refused as
`Unsupported` `TOROIDAL_SURFACE` with the surface's id. Depends on `rumi-brep`, `rumi-core`, `rumi-nurbs`,
`rumi-predicates`, `thiserror`; `rumi-validate` (for `Check::BREP` in the tests), `serde` and `serde_json` are
dev-dependencies.
