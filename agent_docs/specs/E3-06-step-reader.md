# E3-06 ([#839]): STEP reader: AP214 and AP242 B-reps into `rumi-brep`

- Status: approved 2026-10-16 ([#868])
- Amended: plan [#1366] ([#1368]): the `TOROIDAL_SURFACE` and rational B-spline rows; the user approves it on [#1368] (ADR-0012)
- Amended: plan [#1449] ([#1459]): conversion-based units, units bound through the solids' contexts, plane angles converted, the two solid chains, the unreached solid named by its own entity and id; the user approves it on [#1459] (ADR-0012)
- Amended: plan [#2664] ([#2667]): "Seam-free analytic faces" (a full-turn cylinder, cone, sphere or torus face reads with no seam edge; turning loops, the pairing rule, which rim is `Outer`, the cut anchor), the counting rule (`SolidSummary.turns`, the count of a two-piece seam), the rules gone and kept, and the surface swap's refusal; the user approves it on [#2667], with `keep-splits` or `drop-splits` for the rim splits (ADR-0012)
- Amended: plan [#1569] ([#1573]): `ELLIPSE`; the apex cone; two closed circles at differing angles on a seamless periodic face; the seamless band ([#932]); the partial-turn concave torus ([#1404]); the import ceiling is the wider of the tolerance and the declared uncertainty (ADR-0037); the pcurve fit measured against the samples' projections; the 3 PMI files; the Binding fallback ([#1514]); the user approved it on [#1590] (`decision: approve`; ADR-0012)
- Amended: plan [#1752] ([#1747]): the four loop cases the NIST count names (A: a pole vertex on a partial-turn sphere patch; B: a loop straddling the knot range's end; C: the fitted closure against the ceiling; D: a band of two inner bounds); the import report, `StepSolid::declared` and `StepSolid::widened`, and `read_healed` without an edge ceiling (ADR-0041, accepted 2026-11-06); the bbox note's list of solids ([#1747]); [#883]'s sentence; the user approved it on [#1773] (`decision: approve`; ADR-0012)
- Amended: plan [#1752] ([#1837]): the closed B-spline face rule reads closed in u or in v (u checked first), the seam along the other direction, as [#1815] built; the user approved it on [#1819] (`accept` of CR [#1818]; ADR-0012)
- Amended: plan [#1752] ([#1850]): the B-spline edge clip to its vertices ([#1839], [#1844]); the user approved it on [#1849] (`accept` of CR [#1842]; ADR-0012)
- Amended: plan [#1914] ([#1915]): case F (a collapsed row looked for at all four ends of the domain; a `Singular` trim at a B-spline's collapsed row; the `u`-pole sample) and case G (the band rule for a closed B-spline band whose rims' vertices are off the closed direction's end); [#1795]'s sentence; the user approved it on [#1928] (`decision: approve`, 2026-11-10; ADR-0012)
- Amended: plan [#2051] ([#2054]): the gap rule, from refusal to report: `read` refuses on no gap size, the tolerance is the flag threshold, a fitted loop that does not close widens an edge (ADR-0045); the user approves it on [#2054] (ADR-0012)
- Amended: plan [#2278] ([#2280]): "Pcurves" (no fitted curve on an analytic face: the lifted kind on a periodic one, the exact image on a plane; the period by continuity and the integer test), the `SPHERICAL_SURFACE` row (`Surface::sphere`), "Poles, seams, the whole sphere" (the rules that stay, the rules gone, the `Pole` rule at the vertex's tolerance, [#1933]), the error order, the surface swap's refusal and [#2201]'s rows (spike [#2279]); the user approves it on [#2280] (ADR-0012)
- Amended: the review of PR [#2298]: "Pcurves" (a torus's first tube period, by `tube_cut`; a loop with a pole at its closing joint too takes its side from the face's winding) and "Surface extent" (the box reaches each peak of a lifted trim between its samples); the user approved it in the review session, 2026-12-01 (ADR-0012)
- Amended: plan [#2171] ([#2173]): the plane, cylinder, cone and torus rows build `Surface` analytic kinds in their own parameters; `SPHERICAL_SURFACE` stays on `sphere_patch` until row AH ([#2189]); "Poles, seams, the whole sphere" takes known rows for an analytic surface's poles and "Pcurves" fits an analytic surface's segment trims (spike [#2172]); the user approves it on [#2173] (ADR-0012)
- Amended: plan [#2051] ([#2158]): the fitted-closure paragraph (every joint measured, the largest gap's edge widened; AD's flipped `ORIENTED_EDGE` is refused), "Edge-use repair" and the `BadParameter` row (a same-sense edge use no loop reversal fixes is refused), as M2 built them (CR [#2147]; ADR-0045); the user approves it on [#2158] (ADR-0012)
- Source: ISO 10303-21 (Part 21 syntax); ISO 10303-42 (geometry and topology representation: the entities and the
  `same_sense` / `orientation` semantics read below); ISO 10303-43 (`ITEM_DEFINED_TRANSFORMATION`); ISO 10303-41
  (product structure, `NEXT_ASSEMBLY_USAGE_OCCURRENCE`); AP214 (`AUTOMOTIVE_DESIGN`) and AP242 only for their
  schema names; Piegl and Tiller, *The NURBS Book* 2nd ed., A7.1 (circular arcs), A8.1 (surfaces of revolution),
  §6.1 (point inversion), A9.2 (global curve interpolation). The seven fixtures in `fixtures/step/` are the
  evidence; no STEP library's source is read (ADR-0002; ADR-0028 chose an own Part 21 reader).
- Crate: `rumi-step`. Public entry points are in "Outputs and postconditions".

## Purpose

Read a STEP file into one `rumi_brep::Brep` per solid, so that every solid passes `Check::BREP`, or refuse it with a
typed error naming what fell outside the coverage table. The reader is the first thing that puts a real part
into `rumi-brep`; the in-house surface mesher and healing start from its output. It reads the geometry and
topology of the seven fixtures (six `AUTOMOTIVE_DESIGN` files written by OCCT and one AP242 file exported by
Onshape) and nothing else. An entity it does not cover is an error, never a skip, and never a partial model.

## Inputs and preconditions

- `bytes: &[u8]`: a Part 21 file. Header `FILE_SCHEMA` must name `AUTOMOTIVE_DESIGN...` or
  `AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF...` (prefix match; any other schema is `UnsupportedSchema`).
  Encodings per ADR-0028: apostrophe doubling, `\X\`, `\X2\`, `\S\`; no `ANCHOR` or `REFERENCE` section, no external
  reference (an error naming the byte offset).
- `tolerance: DistTol`: the importer's tolerance (default `rumi_core::tolerance::IMPORT_BOOLEAN`, adjustable by the
  caller: the user 2026-10-14). It is every vertex's and edge's `DistTol` and the `BrepBuilder` ceiling (E1-06,
  "Tolerances"). The `BrepBuilder` ceiling is `max(tolerance, u)` (ADR-0037), `u` the `UNCERTAINTY_MEASURE_WITH_UNIT`
  of the `GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT` of the solid's own representation context (the context its units come
  from, "Units and placements"), converted to mm by that context's length unit. A context that declares no
  uncertainty, or whose units came from the fallback below, gives no `u`: the ceiling stays the caller's tolerance.
  The value is never a vertex's or an edge's starting tolerance (those start at `tolerance` and widen only where the
  geometry needs it, ADR-0027). Plan [#1752] (ADR-0041, `healed-apart`) splits the ceiling by route:
  - `read` refuses on no gap size (plan [#2051], ADR-0045, which supersedes ADR-0037 and ADR-0041 in part): it builds
    with no edge ceiling, as `read_healed` does, and an edge or a vertex keeps the identity the file gave it whatever its
    distance from the surface. `max(tolerance, u)` is the threshold above which an entity is flagged: every edge or
    vertex past it is listed in `StepSolid::widened`, and `mesh` refuses a face whose largest gap exceeds its chord
    (E4-05). What still refuses is not a gap size: `PcurveFit` past 64 spans ("A B-spline surface keeps the fit"), `LoopNotClosed` (the circle cursor's whole turn, and
    `lift_loop`'s integer test), the same-sense edge use no loop reversal fixes (`BadParameter`, "Edge-use repair"),
    `closed_seam_trims`'s `Unsupported`, and every unsupported entity (ADR-0045, plan [#2051]).
  - `read_healed` builds with no edge ceiling: a file read past its declared value is a healed read by construction.
    Its `HealReport` keeps every edge `build()` widened (`Widened { entity, id, from, to }`).
  - There is no multiplier and no constant in `rumi-core::tolerance`: the tolerance a file needs is
    `widened[0].to` ("Outputs and postconditions"), from one read.
- `checker: impl BrepChecker + Clone + 'static`: passed to every `BrepBuilder::new` (ADR-0026). `rumi-step` is a data
  crate and never depends on `rumi-validate` outside `[dev-dependencies]`.
- Tolerances used by name: `IMPORT_BOOLEAN` (default; also the bound for every "same vertex" and "edge lies on its
  surface" comparison of "Poles, seams, the whole sphere", amendment 1 of [#943]), `COINCIDENT` (degenerate-edge
  length only; the vertex-on-pole test is the vertex's own tolerance, "Poles, seams, the whole sphere"),
  `INVERT_POINT` and `INVERT_COSINE` (inversion, `Surface::invert`), `KNOT_ROUND_OFF`, `ORACLE_BBOX`,
  `ORACLE_BBOX_REL` (#1638) and the new `ORACLE_BBOX_TESS` ("Summary and the oracle comparison"). No inline epsilon.

## Outputs and postconditions

```
rumi_step::read(bytes: &[u8], tolerance: DistTol, checker: impl BrepChecker + Clone + 'static)
    -> Result<StepModel, Error>
StepModel { solids: Vec<StepSolid>, free_curves: Vec<FreeCurveSet> }
StepSolid { brep: Brep, product: String, instance: u64 /* MANIFOLD_SOLID_BREP id */, occurrence: Option<u64> /* NAUO id */,
  reversed_loops: Vec<u64> /* FACE_BOUND ids the edge-use repair reversed */,
  declared: Option<DistTol> /* u of "Inputs and preconditions", None when the context declares none */,
  widened: Vec<Widened> /* every edge build() raised above the caller's tolerance, largest `to` first */ }
FreeCurveSet { id: u64, curves: usize }
StepModel::summary(&self) -> Result<Summary, Error>                  // "Summary and the oracle comparison"
```

- The import report (ADR-0041). Every `StepSolid`, from `read` and from `read_healed` alike, carries `declared` and
  `widened`. `widened` is `BrepBuilder::widened()` (`rumi_brep::Widened { entity, id, from, to }`) for that solid,
  sorted by `to`, largest first; an edge within the caller's tolerance is not measured and not listed. An entry whose
  `to` exceeds `declared` is the notice that the file reads past its own accuracy; with `read_healed` it is the only
  place a wrong mapping (a pcurve a period off) shows, as one wide edge. `StepSolid` is `#[non_exhaustive]`, so the
  fields are additive for phos-core and phos.
- One `StepSolid` per `MANIFOLD_SOLID_BREP` reached from a product, per assembly occurrence of that product, in the
  order the file lists its `SHAPE_DEFINITION_REPRESENTATION`s (and, for a repeated part, its NAUOs). Each `Brep`
  has one `Solid`, one `Shell` per `CLOSED_SHELL`, and passes `Check::BREP` built with the caller's checker.
- `Error` (one enum, convertible to `rumi_core::Error::Failed { what: "step", .. }`):

| Variant | Means |
| -- | -- |
| `Parse { offset, detail }` | not Part 21 within the subset above |
| `UnsupportedSchema { schema }` | header schema outside the two prefixes |
| `Unsupported { entity: String, id: u64 }` | an entity reached from a solid is not in the coverage table; also a solid no product reaches (`MANIFOLD_SOLID_BREP`, `BREP_WITH_VOIDS`, `FACETED_BREP`), named by its own entity and instance number, not by the representation listing it ([#902]), an `ADVANCED_BREP_SHAPE_REPRESENTATION` item that is a `MAPPED_ITEM` (entity `MAPPED_ITEM`, its own id, [#902]), and a nested `NEXT_ASSEMBLY_USAGE_OCCURRENCE`; `entity` is the file's spelling (a complex instance names its first geometry part); `id` its instance number |
| `Dangling { id, expected }` | a reference to a missing instance; a reference to an instance of the wrong kind is `Unsupported` (naming that instance), as `topology.rs` does ([#912]) |
| `BadParameter { id, entity, detail }` | a parameter outside its domain (zero direction, non-positive radius, knot count not matching); an edge used the same way twice that no loop reversal fixes, naming its `EDGE_CURVE` ("Edge-use repair"; plan [#2051], ADR-0045) |
| `Units { id, detail }` | a length or angle unit outside "Units and placements", or solid-holding contexts whose units disagree |
| `OuterBound { face }` | zero or several candidate outer loops ("Topology") |
| `LoopNotClosed { face, gap }` | a circle-cursor loop closes a whole turn short, or `lift_loop`'s rounded turn sum falls outside -1, 0, +1; a fitted periodic loop that does not close is an edge widening, not this (ADR-0045) |
| `PcurveFit { face, edge, gap, spans }` | the fit exceeded 64 spans, missed the edge tolerance against the samples' projections (an edge off its surface is a widening, not this: ADR-0045) |
| `Genus { shell, v, e, f, r }` | `V - E + F - R` is odd or above 2 |
| `Brep(BrepError)` | `build()` refused (`ToleranceAboveCeiling` for a programmatic builder's ceiling, ADR-0027; `read` sets none) |
| `Nurbs(rumi_core::Error)` | a `rumi-nurbs` constructor refused |

- Refused, and staying refused ([#883]): `UnsupportedSchema` (a header schema outside the two prefixes), `Units` (a
  unit outside "Units and placements", or solid-holding contexts that disagree), and the zero-length-edge
  `BadParameter`. A plan that adds coverage does not turn any of them into a read.
- Never a partial model: the first error ends the read, in file order of the solids (deterministic), and no
  `StepModel` exists. A face that cannot be mapped is not dropped.
- Entities not reachable from a solid or a free-curve set (products, units, presentation: `STYLED_ITEM`, `COLOUR_RGB`,
  `CURVE_STYLE`, ...) are not read and not an error. Every reached entity not in the table is `Unsupported`.

## Coverage table

"Reached" means reached from a `MANIFOLD_SOLID_BREP` or a `GEOMETRIC_CURVE_SET`. Counts are in the seven fixtures
(ADR-0028's taxonomy).

| Entity | Fixtures | Mapping |
| -- | -- | -- |
| `CARTESIAN_POINT`, `DIRECTION`, `VECTOR`, `AXIS2_PLACEMENT_3D` | all | points in mm after the unit scale; a frame is (origin, `axis` Z, `ref_direction` X, Y = Z x X); `axis` absent is +Z, `ref_direction` absent is any perpendicular; zero or parallel directions are `BadParameter` |
| `AXIS2_PLACEMENT_2D`, `PCURVE`, `DEFINITIONAL_REPRESENTATION`, `PARAMETRIC_REPRESENTATION_CONTEXT` | six OCCT files | read past, never used: every pcurve is computed ("Pcurves") |
| `LINE` | all | a degree-1 `Curve3D` over the edge's two vertices |
| `ELLIPSE` (plan [#1569]) | CTC 1 rd, FTC 6 rd, FTC 7 rd (NIST corpus) | `ellipse_arc_3d` over the sweep between the edge's vertices in the ellipse's sense, the `CIRCLE` row's rule on the eccentric angle: the point at parameter `t` is `c + a cos t X + b sin t Y` (`a` = `semi_axis_1` along the frame's X, `b` = `semi_axis_2` along Y), so a trim's angle is read from the vertex's coordinates scaled by `1/a` and `1/b`; a closed edge sweeps 2 pi. The curve is the circle's net mapped through the two radii with the circle's weights (a NURBS is affine invariant). A semi-axis <= 0 is `BadParameter` |
| `CIRCLE` | triplet 49, Cooke 16 | `circle_arc_3d` over the sweep between the edge's vertices in the circle's sense; a closed edge sweeps 2 pi; the edge's curve domain is the full knot range |
| `B_SPLINE_CURVE_WITH_KNOTS` | Cooke 6 | `Curve3D::new`, knots expanded from (values, multiplicities); weights absent (non-rational) as a simple instance, a rational complex instance reads by the `RATIONAL_B_SPLINE_*` row; `B_SPLINE_CURVE_FORM` ignored; an edge's curve is cut to its vertices by knot insertion, degree kept, when they lie inside it (a closed edge, or an end vertex within `COINCIDENT`, keeps the whole curve); an edge across a closed curve's closing point is its piece, the two pieces joined at a C0 knot, and an open curve with the end vertex not after the start is `Unsupported` ([#1842]) |
| `PLANE` | all but sphere | `Surface::plane` (plan [#2171]: analytic, in the plane's own length parameters; it answers `degrees` `(1, 1)` and not rational, as the bilinear patch did) over the face's uv box ("Surface extent") |
| `CYLINDRICAL_SURFACE`, `CONICAL_SURFACE` (Cooke 1) | triplet, Cooke | plan [#2171] (the cylinder in M1, the cone in M2 of plan [#2278]; before them `cylinder_patch` and `cone_patch` read the cone, [#2201]): `Surface::cylinder`, `Surface::cone` (radius at the placement, `semi_angle`): one analytic surface in ISO 10303-42's own parameters, `u` the angle in radians about the axis over the full revolution, `v` the height along the axis, over the range that covers the face. An apex cone (plan [#1569]) is the exception: see "Poles, seams, the whole sphere" |
| `SPHERICAL_SURFACE` | sphere, Cooke | plan [#2278]: `Surface::sphere` (placement, radius): `u` the angle about the axis, `v` the latitude in `[-pi/2, pi/2]`, its box snapped to the poles, one analytic surface over the face's parameter range as the cylinder's row says; the whole sphere's seam is a lifted pcurve ("Poles, seams, the whole sphere"). Built in M2 of plan [#2278]; until then the face stays on `sphere_patch` (spike [#2172]'s fit made `fixtures.rs::analytic_fixtures_match_the_oracle` red on `sphere.step`, which the lifted kind answers with degree 1: spike [#2279], `sphere.step`'s residual 8.6e-16) |
| `B_SPLINE_SURFACE_WITH_KNOTS` | Cooke 8 | `Surface::new`, non-rational as a simple instance (a rational complex instance reads by the `RATIONAL_B_SPLINE_*` row), knots expanded |
| `TOROIDAL_SURFACE` | `boss.step` (plan [#1366] O1) | `Surface::torus` (plan [#2171], read from M2 of plan [#2278], [#2201];  placement, major, minor): `u` the angle about the axis, `v` the tube angle as ISO 10303-42 parameterises it (0 at the outer equator, increasing toward the axis direction). The `v` cut is per face, opposite its seam's tube angle, so the face's `v` values unwrap into one interval of length 2 pi and the tube seam is never crossed. A seamless face (no edge used twice) that spans a partial turn in `v`, such as a concave fillet along an arc whose rim lies on the default cut, puts the cut opposite the circular mean of the samples' tube angles, so the face's `v` values unwrap into one interval without a seam (plan [#1569], [#1404]). A face closed in `v` too (a whole torus), or a major radius not above the minor, is `Unsupported { entity: "TOROIDAL_SURFACE", id }` naming the surface |
| `RATIONAL_B_SPLINE_CURVE`, `RATIONAL_B_SPLINE_SURFACE` (complex instances: `B_SPLINE_*`, `*_WITH_KNOTS` and `RATIONAL_B_SPLINE_*` parts) | `rational.step` (plan [#1366] O3) | `Curve3D::new`, `Surface::new` with one weight per control point; degree and points from the `B_SPLINE_*` part, multiplicities and knots from the `*_WITH_KNOTS` part, weights from the `RATIONAL_B_SPLINE_*` part. A weight list whose shape differs from the control net, or a weight <= 0, is `BadParameter` (checked before the constructor) |
| `SURFACE_CURVE`, `SEAM_CURVE` | OCCT files | only `curve_3d` is read (a `LINE`, `CIRCLE`); `associated_geometry` and `master_representation` are read past |
| `VERTEX_POINT`, `EDGE_CURVE`, `ORIENTED_EDGE`, `EDGE_LOOP`, `FACE_BOUND`, `FACE_OUTER_BOUND`, `ADVANCED_FACE`, `CLOSED_SHELL`, `MANIFOLD_SOLID_BREP` | all | "Topology". `FACE_OUTER_BOUND` is read as a `FACE_BOUND`: no fixture has one |
| `VERTEX_LOOP` | sphere | as the lone bound of a whole `SPHERICAL_SURFACE` face with its vertex at a pole, and (plan [#1569]) on a `CONICAL_SURFACE` face as the bound beside a rim bound, its vertex the cone's apex ("The apex cone"; CTC 1 rd face #370, CTC 2 ap203 faces #1202 and #1347); a lone `VERTEX_LOOP` on a cone, or anywhere else, is `Unsupported` |
| `ADVANCED_BREP_SHAPE_REPRESENTATION`, `SHAPE_DEFINITION_REPRESENTATION`, `PRODUCT_DEFINITION_SHAPE`, `PRODUCT_DEFINITION`, `PRODUCT_DEFINITION_FORMATION`, `PRODUCT_DEFINITION_FORMATION_WITH_SPECIFIED_SOURCE`, `PRODUCT` | all; the `..._WITH_SPECIFIED_SOURCE` spelling is the Cooke's 45 formations | product name and the solids of a part; the `..._WITH_SPECIFIED_SOURCE` formation is read exactly as `PRODUCT_DEFINITION_FORMATION` (its extra `make_or_buy` parameter is read past) |
| `SHAPE_REPRESENTATION` + `SHAPE_REPRESENTATION_RELATIONSHIP` (plain) in the AP242 solid chain: `SHAPE_DEFINITION_REPRESENTATION` → `SHAPE_REPRESENTATION` → plain SRR → `ADVANCED_BREP_SHAPE_REPRESENTATION` | Cooke (#44-#48, e.g. `SHAPE_REPRESENTATION_RELATIONSHIP('','',#3837,#44)`) | an SRR from an SDR's `SHAPE_REPRESENTATION` to an ABSR yields that ABSR's solids, named from the SDR's product |
| `SHAPE_REPRESENTATION_RELATIONSHIP` (plain) whose `rep_1` is the `ADVANCED_BREP_SHAPE_REPRESENTATION` and `rep_2` the SDR's `SHAPE_REPRESENTATION` (ABSR first) | FTC 7 rd, FTC 10 rb, FTC 11 rb, CTC 4 AP242 (plan [#1449]) | the same join as the row above, in either order: ISO 10303-43 gives a `REPRESENTATION_RELATIONSHIP` no direction for this use, so whichever of `rep_1`, `rep_2` is the ABSR yields its solids, named from the SDR's product |
| `MANIFOLD_SOLID_BREP` listed in the `items` of an SDR's `SHAPE_REPRESENTATION` (no ABSR) | STC 6 (plan [#1449]) | the representation's own solids, named from the SDR's product, with that representation's placements; read as an ABSR's solids are |
| `NEXT_ASSEMBLY_USAGE_OCCURRENCE`, `CONTEXT_DEPENDENT_SHAPE_REPRESENTATION`, `REPRESENTATION_RELATIONSHIP` + `REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION` + `SHAPE_REPRESENTATION_RELATIONSHIP` (complex), `ITEM_DEFINED_TRANSFORMATION` | two_slab, cutters, overlap3, triplet (the OCCT chain) | "Units and placements" |
| `GEOMETRIC_CURVE_SET`, `TRIMMED_CURVE`, `SHAPE_REPRESENTATION` (a sketch's), `SHAPE_REPRESENTATION_RELATIONSHIP` (plain, to a curve-set representation; to an ABSR see the row above) | Cooke 40 sets, 279 trimmed curves | "Free curves" |
| `GEOMETRIC_REPRESENTATION_CONTEXT` complexes: `GLOBAL_UNIT_ASSIGNED_CONTEXT`, `GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT`, `LENGTH_UNIT`, `PLANE_ANGLE_UNIT`, `SOLID_ANGLE_UNIT`, `SI_UNIT`, `NAMED_UNIT`, `UNCERTAINTY_MEASURE_WITH_UNIT` | all | "Units and placements" |
| everything else reached, among them `SURFACE_OF_REVOLUTION`, `OPEN_SHELL`, `BREP_WITH_VOIDS`, `FACETED_BREP`, a `TRIMMED_CURVE` inside a solid | none | `Unsupported { entity, id }` |

Two things in the table differ from what plan [#834] assumed, both measured on the files: (1) none of the seven fixtures has a
rational B-spline complex instance (plan [#1366]'s `rational.step` adds one; the Cooke's 180 complex instances are all contexts and units), so the table did
not cover one and the plan item [#848]'s rational test has no fixture to stand on; (2) no fixture has a
`FACE_OUTER_BOUND` (every face uses `FACE_BOUND`), and the Cooke has no `NEXT_ASSEMBLY_USAGE_OCCURRENCE`,
`CONTEXT_DEPENDENT_SHAPE_REPRESENTATION` or `ITEM_DEFINED_TRANSFORMATION`: its five solids are already placed
(Lens 2 sits at z 14.8 to 18.0 in its own coordinates). The AP242 file needs no placement chain.

## Units and placements

- Binding. Units are read from the `GLOBAL_UNIT_ASSIGNED_CONTEXT` of the representations that hold solids: each
  `ADVANCED_BREP_SHAPE_REPRESENTATION` built, and each SDR `SHAPE_REPRESENTATION` that lists a `MANIFOLD_SOLID_BREP`.
  A context no such representation uses (an unused millimetre context beside an inch one) is ignored. The scale is
  file-wide: the solid-holding contexts must declare the same length scale and the same angle scale exactly (equal as
  computed: two contexts naming one unit compute one `f64`), else `Units` naming the second context. Contexts that
  spell one unit two ways (an inch as 25.4 mm beside an inch as 2.54 cm) are `Units`: a conservative refusal no corpus
  file hits, and no tolerance is added for it. "First unit complex in file order" is never the rule for a context
  that assigns units: a conversion-based unit and the SI unit its measure names are both `LENGTH_UNIT` complexes.
  One fallback (plan [#1569], [#1514]; the code's behaviour, stated): when every solid-holding representation's context is `$`, dangling or not unit-assigning, the
  scale is that of the first `LENGTH_UNIT` complex in file order and the angle scale that of the first
  `PLANE_ANGLE_UNIT`, and the read has no declared uncertainty (the ceiling stays the caller's).
- Length: `SI_UNIT(.MILLI.,.METRE.)` scales by 1; `SI_UNIT($,.METRE.)` by 1000 (the Cooke is in metres); `.CENTI.` by
  10; `.KILO.` by 1e6. A `CONVERSION_BASED_UNIT(name, measure)` scales by its `LENGTH_MEASURE_WITH_UNIT`'s value times
  the scale of the SI unit that measure names, through the same prefix path: 25.4 of `SI_UNIT(.MILLI.,.METRE.)` is
  25.4, 2.54 of `.CENTI.` is 25.4, 1.0 of millimetre is 1. One level: a measure naming another
  `CONVERSION_BASED_UNIT`, a non-positive value, or any other prefix is `Units`. The scale is applied at read and the
  unit is not recorded ([#883]). All lengths in the model are mm.
- Angle: `SI_UNIT($,.RADIAN.)` scales by 1; a `CONVERSION_BASED_UNIT` of a `PLANE_ANGLE_MEASURE_WITH_UNIT` on
  `SI_UNIT($,.RADIAN.)` scales by its value (degrees: pi / 180 as the file states it), one level, else `Units`. Every
  plane angle the reader reads is converted to radians by this scale: today that is the cone's `semi_angle`. No angle
  is read from a pcurve or a circle (circle sweeps are computed from points).
- Placement (OCCT chain). For each `NEXT_ASSEMBLY_USAGE_OCCURRENCE` with `related_product_definition` P, the
  `PRODUCT_DEFINITION_SHAPE` pointing at it is the `definition` of one `CONTEXT_DEPENDENT_SHAPE_REPRESENTATION`;
  its `representation_relation` is the complex `REPRESENTATION_RELATIONSHIP(rep_1, rep_2)` + `..._WITH_TRANSFORMATION`
  (an `ITEM_DEFINED_TRANSFORMATION(transform_item_1, transform_item_2)`). `rep_1` is P's own shape representation
  and `rep_2` the assembly's. The rigid map from the part's coordinates to the assembly's takes the frame
  `transform_item_1` to the frame `transform_item_2`: `T = F2 * F1^-1`, with `F` the 4x4 of a frame. `T` must be
  a rotation and a translation (determinant +1 within `KNOT_ROUND_OFF`, else `BadParameter`). The reader applies `T`
  to every point and frame before it builds the geometry (no transform API is needed in `rumi-nurbs`).
  A part with no NAUO (`bar`, `sphere`, the Cooke) has `T = I`. A part under two NAUOs gives two `StepSolid`s.
  A nested assembly (a NAUO whose relating product is itself a related product of another) is
  `Unsupported { entity: "NEXT_ASSEMBLY_USAGE_OCCURRENCE", id }`: no fixture has one.
- The oracle ordering of solids is not relied on ("Summary and the oracle comparison").

## Topology: the `rumi-brep` mapping

| STEP | `rumi-brep` |
| -- | -- |
| `VERTEX_POINT` | `Vertex` (tolerance = the importer's), one per instance |
| `EDGE_CURVE(start, end, geometry, same_sense)` | `Edge`: the curve is built along the geometry's sense, so `vertices` are `[start, end]` when `same_sense`, else `[end, start]`; `domain` is the curve's full knot range, or the clipped piece's range for a B-spline edge cut to its vertices; tolerance = the importer's. A closed edge (start = end) is one edge with `vertices[0] == vertices[1]` |
| `ORIENTED_EDGE` | each `ORIENTED_EDGE` is one `Trim`. Let `o` be its `orientation` XOR (`FACE_BOUND.orientation` is false). The trim travels start to end of the `EDGE_CURVE` when `o`, else end to start; the 3D edge runs along the geometry. So `reversed = (o != same_sense)`, trim `vertices` in travel order. A `FACE_BOUND` with `orientation` false also reverses the order of its trims |
| `EDGE_LOOP` / `VERTEX_LOOP` | `Loop` (kind `Outer` or `Inner`) |
| `ADVANCED_FACE(bounds, surface, same_sense)` | `Face { reversed: !same_sense }`, loops outer first |
| `CLOSED_SHELL` | `Shell { genus }` ("Genus") |
| `MANIFOLD_SOLID_BREP` | `Solid { shells: [shell] }`, one `Brep` |

Edge-use repair (shell-wide, CR #1389, #1397). ISO 10303-42 has a closed shell use each edge once each way; a use's
direction is its `ORIENTED_EDGE` flag against its `FACE_BOUND`'s. Before a shell's faces are built, a loop is
reversed only when the shell has at least two edges used the same way twice, the loop holds all of them, reversing it
leaves none, and it is the only such loop. Anything else stays a typed error: an edge used the same way twice that no loop reversal fixes is refused with
`BadParameter` naming its `EDGE_CURVE`, after the shell's faces are built and before `build()` (CR [#2114]; ADR-0045,
plan [#2051]). `StepSolid::reversed_loops` lists the
reversed `FACE_BOUND`s (empty for a consistent shell).

- Outer loop. No fixture has a `FACE_OUTER_BOUND`, so the outer loop is decided from the loops. One bound: that
  loop is `Outer`. Several: STEP orients the outer bound counter-clockwise and inner bounds clockwise in the face's
  (u, v) when seen with the outward normal (E1-06, "Orientation rules"); the outer loop is the one whose pcurve polygon (16 samples per span, unwrapped) has
  a positive signed area, taking the sign through `rumi-predicates` `orient2d` on the fan from the polygon's first
  point (ADR-0007, no raw `f64` sign test). Exactly one positive loop is required; zero or several is `OuterBound`.
  A band (case D, plan [#1752]): a face on a surface closed in one direction (a `B_SPLINE_SURFACE_WITH_KNOTS` closed
  in `u`, degree 1 by 3 in CTC 2 ap203) bounded by two closed loops, each one `EDGE_CURVE` from a vertex to itself,
  neither a `FACE_OUTER_BOUND`: both loops wind the closed direction, so their signed areas in (u, v) are both zero
  or both of one sign, and the area rule finds no one positive loop. The outer loop is then the one whose winding in
  the closed direction agrees with the face's orientation (its unwrapped `u` ends at its start plus the period,
  increasing when the outward normal is `S_u x S_v`), and the other is `Inner`. Two loops that wind the same way
  against that rule, or none that wind at all, stay `OuterBound`.
  A `FACE_OUTER_BOUND` present overrides this and the rule is not applied. Trim kinds are `Auto`: `build()` derives
  `Boundary`, `Mated` and `Seam`.
- Edge sharing. Faces share `EDGE_CURVE` instances; the reader maps one `EDGE_CURVE` to one `Edge` and each use to a
  trim. The seam of a cylinder is one `EDGE_CURVE` used twice by the same loop (a `SEAM_CURVE`); `build()` derives
  `Seam` for it.

### Poles, seams, the whole sphere

*Plan [#2664] replaces the seam rules of this section, for a face of a cylinder, cone, sphere or torus, with "Seam-free analytic faces" below: the
bullets "Seam side", "The whole sphere", "The seamless periodic face" (both paragraphs), "The seamless band" (on an analytic
surface), "Import tolerance"'s seam synthesis and "Periodic B-spline rims" describe today's reader until the plan's items land and
stay as written for a B-spline face ("A band whose rims' vertices are off...", "The closed B-spline face"). The pole, apex-cone and
cap-pole rules above stay: they insert the `Singular` trim.*

The OCCT files omit degenerate edges: a pole needs an edge in no file (triplet's 39 `EDGE_CURVE`s equal the 21 + 3 x 6
non-degenerate edges of the oracle). The reader inserts what `rumi-brep` needs.

- Pole. A surface collapses along a boundary iso-curve when it is one of its known rows, or, for a patch, when its five
  samples (ends, middle, quarters) are all within `COINCIDENT` of one another: the sphere's two v-ends, the cone's apex
  end, a B-spline with a collapsed control row. An analytic surface takes `Surface::poles()` (plan [#2171]: the sphere's
  `v = +-pi/2`, the cone's apex row, exact rows in the box, no sampling); only a patch and a B-spline keep the
  sampled test (a `SPHERICAL_SURFACE` face is analytic and takes `Surface::poles()`, [#2292]). If, in a loop, the end vertex of trim `i` and the start vertex of trim `i+1` are one vertex lying at
  such a pole (within the vertex's own tolerance of the known row, in `PoleRows::at` and `pcurve::Face::pole_at` alike; [#1933]: not `COINCIDENT`, and the one comparison serves both sites), and the two pcurve ends differ in the surface's parameter, the reader
  inserts a `Singular` trim between them: no edge, both `vertices` the pole vertex, a degree-1 `Curve2D` along the
  collapsed iso-curve from the end of trim `i` to the start of trim `i+1` (a spherical cap holding the pole has seam,
  pole, seam reversed).
- A collapsed B-spline row (case F, plan [#1914]). A collapsed row is looked for at all four ends of the surface's
  domain (`u` first and last, `v` first and last), not only the two `v` ends: CTC 2 ap242-e2's blend corners collapse
  along `u = 0`. Where the end of trim `i` and the start of trim `i+1` are one vertex at such a row and their pcurve
  ends differ in the coordinate along the row, a `Singular` trim joins them, as for a sphere's pole: no edge, both
  `vertices` the pole vertex, a degree-1 `Curve2D` along the collapsed iso-curve. The trim is inserted even though
  `BrepBuilder::build()`'s loop-closure widening would cover the gap (the two surface points coincide on a collapsed
  row), so the loop's trims, and the `Singular` count, match the oracle's topology and not only its closure.
- A pole vertex on a partial-turn patch (case A, plan [#1752]). A `SPHERICAL_SURFACE` face whose loop is not a
  `VERTEX_LOOP` and has a vertex at a pole (`v = +-pi/2` on the placement, within the vertex's own tolerance) is a patch
  of the sphere, for instance a vertex blend's three-edge corner: two edges leave the pole and a partial-turn arc
  closes the loop opposite. The pole rule above applies to it unchanged: where the end of trim `i` and the start of
  trim `i+1` are the pole vertex and their pcurve ends differ in `u`, the reader inserts a `Singular` trim along
  the constant-`v` iso-curve, from the `u` of the first to the `u` of the second. The pole's `u` is whichever
  the neighbouring trims give (the pole-sample rule of "A cylinder, cone, sphere or torus: the lifted kind"), so each edge is lifted on the sphere ([#2293])
  and the loop closes through the `Singular` trim, not through a gap of the arc's turn. The pole is a vertex of the
  patch only; no seam edge is invented, and the face is not the whole sphere.
- The apex cone (plan [#1569]). A `CONICAL_SURFACE` face reaches the apex row `h = -r / tan(semi_angle)` (`h` the
  height above the placement, `r` its radius there) in two forms, both read as a cone whose apex is a pole: radius 0
  at the placement (Gmsh's `addCone(0,0,0, 0,0,10, 0, 5)`: one seam generator edge used twice, `fixtures/step/apex.step` #58), or a
  positive radius whose bounds are the rim and a `VERTEX_LOOP` at the apex. A radius with `|r| <= COINCIDENT` (STC 7's
  -2.9e-11 mm) is read as 0, and any other non-positive radius stays `BadParameter`. The surface is an analytic
  `Surface::cone` reframed at its apex by `frame_along_axis`, its apex row `v = 0` from `Surface::poles`, not the NURBS
  cone from the ruled patch; the apex row collapses, so the pole
  rule above inserts the `Singular` trim, and a `VERTEX_LOOP` at the apex is expanded as the whole sphere's is: the
  vertex, one generator seam from the apex to the rim, and a loop of seam, apex `Singular`, seam reversed, beside the
  rim bound. A cone whose bound is a `VERTEX_LOOP` away from the apex, or a `VERTEX_LOOP` that is the face's lone
  bound, is `Unsupported`. A partial-turn face bounded by two generators that meet at the apex vertex (CTC 2 e2, face
  #2513) reads through the pole-sample rule of "A cylinder, cone, sphere or torus: the lifted kind": each generator's apex sample takes the apex `v` and
  the `u` of its neighbour, so the generator is a straight pcurve of constant `u`.
- A loop across the knot range's end (case B, plan [#1752]). A partial-turn face on a periodic surface whose
  vertices lie on both sides of `u = 0` (a cylinder fillet split at its seam: its vertices run from `-22.5` to
  `+22.5` degrees) is one loop that straddles the end of the knot range. Unwrapping a trim to its predecessor takes
  the representative of `u` nearer the predecessor's end, which may be one period away from the knot range, and the
  loop as a whole is then shifted by whole periods so that its first `u` lies in the knot range, with no trim left
  outside it by more than the surface's own extent. The face is one patch and the shift is its only change: no seam
  is invented, `build()` derives the trim kinds, and no edge is widened by it.
- Seam side. A pcurve on a periodic direction is unwrapped along its loop so each trim starts where the last
  ended (continuity, within the trims' `ParamTol`). A seam trim is at the u-end of the knot range the loop's
  continuity gives it; the first trim of a loop that has only seams and poles takes `u_last` when its travel
  increases v XOR `face.reversed`, else `u_first` (the CCW rule above).
- The whole sphere. A `FACE_BOUND` whose loop is a `VERTEX_LOOP` on a `SPHERICAL_SURFACE` with the vertex at a pole is
  the whole sphere, on `Surface::sphere`, its seam a lifted pcurve of the meridian (the sphere's segment fit is gone, [#2189]). The reader makes the other pole's vertex, one seam `Edge` from the south to the north pole along
  the meridian at the frame's X axis (a `circle_arc_3d` half circle), and one loop of four trims: the seam up at
  `u_last`, the north pole `Singular`, the seam down at `u_first` (reversed), the south pole `Singular`. V 2, E 1,
  F 1, L 1: 2 - 1 + 1 - 0 = 2. A `VERTEX_LOOP` anywhere else is `Unsupported`.
- The seamless periodic face. A `CYLINDRICAL_SURFACE` (and a `CONICAL_SURFACE`) face whose bounds are two closed
  circles, each one `EDGE_CURVE` from a vertex to itself, and no seam edge is the form OCCT exports for a cylinder
  (the Cooke's lenses). The reader invents the seam the export omits, as for the sphere: one `LINE` `Edge` along the
  surface at the circles' common vertex angle, between the two circles' vertices, and one loop of four trims in place
  of the two bounds: the first circle, the seam, the second circle reversed, the seam back. The seam's angle gives
  `u_first`. It counts once. Circles that lie at one height are `Unsupported` with the `id` of the `ADVANCED_FACE`, not the surface
  ("The surface swap"), and any other seamless face (one closed circle, or a bound of several edges with no seam
  other than the band below) is `Unsupported` with the `id` of the surface.
  Two closed circles at differing angles (plan [#1569]: CTC 3 rc, FTC 11 rb; their vertices 90 or 180 degrees apart),
  on any face periodic in `u` (a cylinder, a cone, a torus's `u`), are the same face: the seam is synthesised at the
  first circle's vertex angle, from that vertex to the point of the second circle at the same angle, which splits
  the second circle there into two edges (its original vertex stays one end of each). The loop is the first circle,
  the seam, the second circle's two parts reversed, the seam back. The seam and the split's new vertex count once, so
  an `EDGE_CURVE` count plus the synthesised seams and splits equals the oracle's edge count (CTC 3 rc: 390 plus its
  synthesised edges is the record's 410); if a split edge does not fit that count the amendment is a CR.
- The seamless band (plan [#1569], [#932]). A bound of several circle arcs whose sweeps sum to a full turn, on a face
  periodic in `u`, beside a closed circle and with no seam edge (CTC 5), gets the seam at the first arc's start
  vertex. When the closed circle's vertex has another angle (FTC 6 rd face #283: 7 degrees apart), the seam runs
  from the first arc's start vertex to the point of the closed circle at the same angle, which splits the circle
  there into two edges, as the two-circle face above does ([#1643]). The loop is the closed circle (its two parts
  from the split point round, or whole when no split is needed), the seam, the arcs in order, the seam back. A bound of arcs whose sweeps do not sum to a full turn, or that has no closed circle
  beside it, is `Unsupported` with the `id` of the surface.
- A band whose rims' vertices are off the closed direction's end (case G, plan [#1914]). The closed B-spline face
  rule above extends the rule for two closed circles at differing angles to a closed B-spline band (CTC 2 ap203:
  surfaces #414 to #417, #506, #507). The seam runs along the closed direction's iso-line through rim a's vertex, at
  whatever parameter that vertex has, not only at an end of the knot range. When rim b's vertex is off that iso-line,
  rim b is split where it crosses it, in two edges that each keep rim b's vertex as one end (OCCT counts 4 edges on
  a skew band against 3 on a band with both vertices on one iso-line: measured on `fixtures/step/band_skew.step`).
  Rims whose vertices lie on one iso-line (within `BAND_SPLIT` of it) need no split. The rims' pcurves start at their own vertices, unwrapped
  across the end of the knot range (a rim's pcurve may begin inside the range and cross its end). The seam's 3D curve
  is that iso-curve of the surface, interpolated through the surface and refined until it lies within the import
  tolerance of it (exact when the other direction is degree 1), not a straight chord. The loop is rim a, the seam,
  rim b's parts reversed, the seam back, as for circles. The refusal stays where the fit does not reach the import
  tolerance, or where rim b does not cross the iso-line: `Unsupported` with the `id` of the surface. The quadric
  caller (the Cooke's rims) keeps its rule: rims starting at an end of the closed direction and a line or arc seam.
- Import tolerance, not `COINCIDENT` (amendment 1 of [#943]). Seam synthesis (both faces above) and `classify` (which
  `synthesised_off_analytic` calls, on a cylinder, cone, sphere or torus alike, to decide whether a rim of a loop of
  two whole rims and two synthesised seams is a plain circle of constant height) compare vertices and an edge's
  distance from its surface against the import tolerance `tolerance`
  (default `IMPORT_BOOLEAN`), not `COINCIDENT`. A CAD kernel's edges lie off their surfaces by its own healing
  tolerance, not by 1e-6 mm: the Cooke's edges lie up to 0.7 um off their cylinders, and Lens 2's circle vertices
  (#121, #122) are 5e-6 mm of arc apart, which `COINCIDENT` (1e-6 mm) refuses as `Unsupported`. `COINCIDENT` stays
  the degenerate-edge length, where the question is a collapse and not a CAD gap; the pole test is the vertex's own tolerance ("Poles, seams, the whole sphere", [#1933]).
- Periodic B-spline rims (amendment 2 of [#943]). A rim of a cylinder or cone face that is a periodic
  `B_SPLINE_CURVE_WITH_KNOTS` (the Cooke's curves #141 and #142, edges #99 and #100) is non-uniform in angle, so a
  constant-v pcurve would be wrong by 2.49e-3 mm, above the 1e-3 mm tolerance. A loop of two whole rims and
  synthesised seams whose rims are all plain circles of constant height is lifted. A loop with an off-circle rim is
  lifted on a cylinder and, on a cone, sphere or torus, fitted whole by `closed_seam_trims` (both rims, the circle
  one included, and the seams; "Pcurves"). No rim takes a constant-v pcurve.
- Rim direction and closed ends (amendment 3 of [#943]). A full-circle rim starts and ends at one point, so which way
  it runs cannot be read from its ends (`end_u > start_u` is noise there); `closed_seam_trims` reads its direction a
  quarter of the way along it. When it fits pcurves on a closed surface (closed in u without being periodic), u = lo and
  u = hi are two ends of the knot range and are not treated as one place when unwrapping a trim to its predecessor
  (the Cooke's face #242 does not refit without it).
- The closed B-spline face. A `B_SPLINE_SURFACE_WITH_KNOTS` face closed in u or in v (u checked first; its surface at
  the first and last knot of that direction coincide along the other, within `COINCIDENT`, without being periodic)
  whose bounds are two closed edges, each one `EDGE_CURVE` from a vertex to itself, and no seam edge (the Cooke's ruled
  annulus, face #239) gets the same synthesised seam: one `LINE` `Edge` between the two rims' vertices, and one loop
  of four trims in place of the two bounds: the first rim, the seam, the second rim, the seam back. The seam runs
  along the other direction, at the ends of the closed one. The first rim's pcurve starts at the end of the closed
  direction it runs away from; the second is fitted from the end the seam reached. The seam counts once. A rim not
  starting at such an end, or a surface not straight along the seam, is `Unsupported` with the `id` of the surface.

## Seam-free analytic faces

Plan [#2664] (specs E1-06, E3-05; ADR-0042 question 3). A face of an analytic cylinder, cone, sphere or torus that goes all the way
round has no edge where it closes; the reader gives it none. The seam of a B-spline face (`synthesise_closed_seam`, `band_seam`,
`plan_band_split`, the B-spline path of `closed_seam_trims`) is outside this section and stays (ADR-0042).

1. **Relink.** The face's file bounds are read as their edges give them. An edge used twice by the face (a `SEAM_CURVE`, or an
   `EDGE_CURVE` both of whose uses are in this face) is a seam edge and is dropped, whatever its position in the bound. The remaining
   oriented edges of every bound are relinked **end vertex to start vertex** into loops, in the order the vertices give (not by "when
   it is back at its first vertex": a bound that starts mid-rim, #2080, and a hole across the seam, whose edges OCCT splits at the
   seam and writes as two open runs in the outer bound, #1733, both relink). A bound that is a `VERTEX_LOOP` keeps the rule of "Poles,
   seams, the whole sphere". A relinking that leaves an edge unused or a vertex with other than one in and one out is `BadParameter`.
2. **Turns.** Each loop is lifted (`pcurve::lift_loop`) and its turns summed per closed direction, as "The integer test" of "Pcurves"
   already sums them; a loop that turns by `-1`, `0` or `+1` in one direction and by none in the other is read, as before.
   The same sum is `rumi_brep::query::turns` (E3-05) on the built loop. A loop of `0` turns is a hole or the bound of a partial face.
3. **The pairing rule.** The face's turning loops are none, or exactly two that turn by one period each in one closed direction, in
   opposite senses. Two rims, or a rim and a pole loop (a cap, an apex cone, the whole sphere's two pole loops). A rim with no partner turns by
   one period, so it is not closed: `LoopNotClosed { face, gap }` as the integer test gives it; two rims that turn the same way
   (a reversed `ORIENTED_EDGE` of one rim, "Edge-use repair") are `LoopNotClosed` too, with that face's `gap` of the
   turn; two opposite rims at one position along the other direction (a cylinder's two circles at one height, a swapped surface:
   "The surface swap") or turning loops in both directions at once (a torus closed in `u` and `v`, no fixture has one) are `Unsupported`:
   the `ADVANCED_FACE`'s id for the first, the surface's for the second. Three or more turning loops are `Unsupported` with the surface's id.
4. **Which rim is `Outer`.** The loop that turns `+1` is `Outer` on a face that is not `reversed`, the one that turns `-1` `Inner`; on a
   `reversed` face the two swap (E1-06, `CONVENTIONS.md`). `loops` is `Outer`, `Inner`, then holes (`Inner`). The first rim of the `Outer`
   loop is the file's first rim bound that turns that way.
5. **No fitted rims.** Every such face goes through `lifted_trims`: a rim that is a B-spline curve (the Cooke's) is lifted, not fitted,
   and `synthesised_off_analytic`'s fitted loop on a cone, sphere or torus is gone with the seam it belonged to. A rim's lifted trim has
   a period (`+1` or `-1`) at its closing joint and `widen_loop_closure` measures that joint modulo it (E1-06).
6. **The cut's anchor.** `u0`, the period cut's anchor, is the angle of the `Outer` loop's first vertex, where today's seam runs
   (the Cooke's default mesh is expected unchanged, spike [#2666]: solid 4's cone moves its 34 cut nodes by at most 1.84e-14 mm).
7. **Caps, apexes and the whole sphere.** A cap or apex face (one rim and one pole) is a rim loop and a pole loop of one `Singular`
   trim turning the other way; the whole sphere is two pole loops of one `Singular` trim each, the one that turns `+1` `Outer` (item 4), no seam edge and no meridian. V 2, E 0, F 1, L 2 (`R` = 1): 2 - 0 + 1 - 1 = 2. A `VERTEX_LOOP`
   anywhere else is `Unsupported`, as before. (Milestone 2 of plan [#2664]; the cylinder is milestone 1.)
8. **The surface swap.** The refusal of a face whose surface is not the one its edges lie on now comes out of the pairing rule's
   "two rims at one position" (item 3), not out of `seam_point` ("The surface swap" below): `Unsupported { entity: "ADVANCED_FACE", id }`
   exactly as written there, for the plane face #115 of `surface_swap.step`.
9. **Rim splits.** *This item has two forms; the user chooses on [#2667] and the first item after the answer deletes the other.*
   - **`keep-splits`.** OCCT splits a rim at the other rim's angle (288 edges in 23 solids, 7 committed and 16 fetched, 4 of them on
     B-spline or bounded surfaces; spike [#2665]); `plan_split` still plans those splits so the edge count equals OCCT's, and so a
     seam-angle rule stays in the reader. The reader reads exactly as today for the files it reads today.
   - **`drop-splits`.** No rim is split by the seam rules; a hemisphere's pole split stays (it is a pole rule, not a seam rule: a
     hemisphere's rim is one closed edge through both poles, and without `hemisphere_split` `nist_ftc_06_asme1_rd` is `Unsupported {
     entity: "SPHERICAL_SURFACE", id: 112 }`, spike [#2785]). The count rule below takes the splits as `SolidSummary.turns`'s second
     and third terms, both read from the seam angle, not acted on: (X) a full-turn face's second rim whose first vertex's angle differs
     from `u0` by more than the import tolerance adds one (the edge `two_circles` and `band_beside_circle` split); (X2) a cap or apex
     rim whose first vertex's angle differs from the surface's `u = 0` adds one (the edge `apex_rim_split` splits). X alone leaves
     9 of the 21 solids that read short of OCCT's edges by 2 to 74; X and X2 hold on all 21 (spike [#2785]). `split_holes`,
     `two_circles` and `band_beside_circle` stay: the seam-free builder calls them. (A split on a B-spline or bounded face stays
     `plan_band_split`'s.) Spike [#2785], on the seam-free reader: 21 of the 23 solids read with their splits skipped, the 55 others are
     unchanged to the hash, and `Check::SURFACE` passes on the same 45 of 78; no new red beyond `nist_ftc_06_asme1_rd`'s eight,
     which this form avoids by keeping `hemisphere_split`. The form is supported by the measurements but unbuilt.

## Pcurves

STEP pcurves are not read: OCCT writes them in the angle parametrisation of its analytic surfaces, which is not the
knot parametrisation of the `rumi-nurbs` patches (a rational quadratic arc is not uniform in angle), and the Cooke
has none. Plan [#2278] (spike [#2279]) takes the fit off an analytic face: a trim is computed from its edge, never
fitted to samples of it, with one exception: on a cone, sphere or torus face, a loop of two whole rims, at least one
off-circle (`synthesised_off_analytic`), and synthesised seams is fitted by `closed_seam_trims`, both rims and the
seams, as ADR-0042's part 2 and `crates/rumi-step/README.md` say; a cylinder's such loop is lifted. Three paths, by
the face's surface:

**A cylinder, cone, sphere or torus: the lifted kind** (E1-06's `Curve2D` row). A non-`Singular` trim is
`Curve2D::new_lifted` over its edge, the surface's `Analytic` kind, its sense, a whole-period count per closed direction
and the unwrap anchors. Its `(u, v)` at `s` is the closed-form inversion of the edge's point at `e(s)` (the E1-06
trim-to-edge map, reversed accounted for) plus the whole periods; no sample is inverted by Newton, no curve is
interpolated, and the 65-sample acceptance of the previous text is gone with the fit (the lifted kind agrees with the
edge at every `s` by construction; the edge's own distance from the surface is still the largest `|p - S(invert(p))|`
over the trim's anchors and the 65 samples `s = k/64`, and when it exceeds `edge.tolerance` the edge is widened to it
as ADR-0045 says, through `BrepBuilder::build()`'s edge-to-face widening, listed in `StepSolid::widened` where it
passes the flag threshold). A pole sample (a point within the vertex's tolerance of a known row) is not inverted: it
takes the pole's row and the angle of the trim's interior neighbour, as the previous rule did.

1. **The period by continuity.** Each trim of a loop takes the whole periods that make it start where the previous
   trim ends (within the two trims' `ParamTol`); the first trim of a loop takes the periods that put its start nearest
   the loop's anchor `u0` (the period cut's anchor, kept). On a torus the first trim's tube angle `v` likewise takes
   the period nearest `tube_cut - pi`, the middle of the face's tube range `(tube_cut - 2 pi, tube_cut]`, so every
   bound of a face (an inner loop too) lands in one tube period and the box stays under a tube turn (PR [#2298]). The
   count changes only where the raw inversion crosses the cut. A hole loop takes the copy nearest the outer loop's `(u, v)` bounding-box centre, as before.
2. **The integer test.** The loop of a file (the bounds as the file gives them, before any seam is synthesised) is
   summed per closed direction: the sum of its trims' lifted shifts, in whole periods. A closed loop sums to an
   integer. A sum of -1, 0 or +1 turns is read (a ±1 loop is a rim: plan [#2664]'s turning loop, "Seam-free analytic faces"; the spike measured
   0 on all 4,108 cylinder and torus loops, and +1 on 152 loops at poles). With or without a pole the sum is
   rounded to the nearest integer, and only a rounded sum outside -1, 0, +1 is `LoopNotClosed { face, gap }`, with `gap`
   the length of the arc of the missing turns (`r * tau * ceil(|turns| / 2)`, so that a loop two turns round still reports
   one full turn as the circle-cursor test does). The fractional remainder is, per closed direction, the sum over the
   joints that are not a pole's of the joint's own step (the next start minus the previous end, the closing joint to
   the nearest period) times that joint's radius (the previous trim's end, [#2597]); the remainder is the larger
   direction's sum. A pole's joint adds nothing to it: the `Singular` trim of zero length closes it ([#2567], [#2576]).
   Placement is separate from the test: where a loop has a pole joint before its closing joint, `u` stays continuous
   across the pole, so the lifted loop ends whole turns from where it started. Those turns (the last trim's end
   minus the first trim's start, rounded) are taken back at the first pole: the trims after it are lifted again that
   many turns back, from where the first of them started. A meridian a half turn (within `POLE_TIE`) from the one
   before the pole is a tie for continuity, and the side that runs the loop counter-clockwise in `(u, v)` (clockwise
   for a reversed face) is taken. That side is taken too, whatever the angle between the two meridians, when the
   loop's closing joint is a pole's as well (a lune between two meridians, which is wider than a half turn as often
   as not): only the poles join its two sides, so continuity says nothing and the rounded turns are the nearer side
   only (PR [#2298]). `insert_pole_trims` then puts the `Singular` trim across the step; it is inserted
   after and is no part of the summed changes.
   The remainder is widened as the fitted closure is (Error order (c), ADR-0045), so `read_healed` never raises
   `LoopNotClosed` for it. The built loop (after seam
   synthesis) closes at 0 turns under `rumi-validate`'s `LoopClosure`, which wraps no period.
3. **Error order.** One read has one first error, in this order: (a) the integer test, as each face's loops are built;
   (b) the edge-use `BadParameter` ("Edge-use repair"), after the shell's faces are built; (c) the widening of an edge
   off its surface or at an unclosed joint (ADR-0045), at `build()`, which is a report, never an error. The integer test
   precedes the edge-use test because the loop is the narrower fact. Spike [#2279] found two existing tests that
   expect (b) where (a) fires first, `rumi-mesh-surf`'s `gap.rs::a_flipped_oriented_edge_is_refused_by_the_gap_gate` and
   `rumi-step`'s `gap.rs::a_flipped_oriented_edge_is_flagged_by_its_loop_closure`, on a flipped `ORIENTED_EDGE`
   whose loop sums to two turns: they are among the test changes the ADR of plan [#2278] M1 decides (ADR-0011), or the
   order of (a) and (b) is swapped for a loop whose edge use is also refused, which the user chooses on [#2280].

**A plane: the edge's exact image.** A trim is a NURBS of the edge's own degree, knots and weights: a line is a
degree-1 segment, a circle on a plane `circle_arc_2d`, a rational quadratic edge its exact rational quadratic image,
and a B-spline edge its exact affine image, the control points projected to the plane's `(u, v)` with the same knots
and weights. No fit, no inversion: the plane's inverse is affine, so the image is exact (spike [#2279]: the image
also lowers `ctc_04_ap242-e1`'s residual from 2.36e-7 to 1.81e-7, and raises four solids' by at most 6% under their
bound, which `no_mass_residual_rises` allows by name).

**A B-spline surface** keeps the fit of the previous text: inversion of 8 samples, global interpolation (A9.2,
degree 3), doubling `N0` until the 65-sample check passes, and `PcurveFit` past 64 spans. A `Singular` trim is a
degree-1 segment along its collapsed row on every surface.

**The surface swap.** A face whose surface is not the one its edges lie on (plan [#1994]'s `surface_swap.step`:
`nist_ftc_11_asme1_rb`'s plane face #115 given its neighbour's cylinder #72) is **refused**. Spike [#2279] found
`read` already refuses it at `746581c` and with lifted trims, as `Unsupported { entity: "CYLINDRICAL_SURFACE", id: 72 }`
out of `seam_point` ("circles at one height"), before any trim is built; plan [#2664] moves it to the pairing rule ("Seam-free analytic faces", item 8), which refuses the same face with the same error; the refusal needed no new mechanism, but
the error names the surface and not the face. The refusal now names the `ADVANCED_FACE`: `Unsupported { entity:
"ADVANCED_FACE", id: 115 }` where a seam rule refuses a face because its bounds fit none, replacing the surface's id
in that one place (circles at one height only; "The seamless periodic face" says `id` of the surface for every other seamless face; this item changes the one, and an existing test
that asserts the surface's `id` there is a stop and a CR, ADR-0011). A swap onto a torus or a plane is not refused:
`read` flags it by how far its edges widen (spike: 12.58 mm against 0.01 mm declared), as ADR-0045 says. Flag, not
refuse, is the whole mechanism there, and it is not claimed to catch every swap.

## The rules kept and the rules gone

Kept (the spike's call counts: every read still reaches them): the pole-row trims (`insert_pole_trims`, now from
`Surface::poles()`), the period cut's anchor `u0`, the seam rules (`set_tube_cut`, `synthesise_seam`,
`synthesise_closed_seam`, `plan_split`, `apex_rim_split`, `band_seam`, `closed_seam_trims`,
`synthesised_off_analytic`), `plane_trims`, and `classify` as `synthesised_off_analytic` reaches it. `fit_from`,
`invert_samples`, `interpolate`, `snap_into`, `unwrap_near` and `grid_guess_off_poles` stay for B-spline faces, seams
and plane trims that need them.

Gone, listed literally (the spike's call counts at the base: 5,043; 1,166; 96; 790; 449; 1,111 reached through
`periodic_trims` after it; all 0 once the four kinds are lifted), from `topology.rs` and `pcurve.rs`:
- the fitted branch of `periodic_trims`, with its far-end retry;
- the analytic-runs branch of `periodic_trims` (the `fit_from` runs on an analytic face);
- the apex end rule and the partial-turn generator rule (the apex cone's and the generator's special pcurves);
- `classify`'s call from `periodic_trims` (the function stays for `synthesised_off_analytic`);
- the torus fillet's tube-cut rule as a rule on trims (the lift's continuity replaces it; `set_tube_cut`'s placing of
  the box stays: without it `read` refuses `boss` and 16 NIST files; it also gives each bound its first tube period,
  "Pcurves" 1);
- case A's pole sampling on an analytic face (the pole-sample rule of "A cylinder, cone, sphere or torus: the lifted kind" is the lifted kind's own);
- the sphere's seam fit (`whole_sphere`'s fitted seam, [#2189]);
- their inline tests: `topology::tests::{circle_rim_classifies_horizontal, concave_fillet_face_reads_across_the_tube_cut,
  torus_seam_pcurve_lies_on_its_edge_and_keeps_the_wrap, a_cylinder_rim_on_an_angle_surface_lies_on_its_edge}`, and
  `tests/analytic.rs` lines 170 and 227, which assert the sphere face is a patch. The `pcurve.rs` tests call code that
  stays. These are the ADR's to approve, under the `tests-changed-approved` label (ADR-0011). Built: the cone,
  torus and sphere are lifted (#2293) and every listed rule is gone (#2295).

**Plan [#2664]: gone and kept in `topology.rs`.** Gone in both forms of item 9, with their inline tests: `synthesise_seam`,
`synthesised_off_analytic`, `classify` (its one caller is `synthesised_off_analytic`) and the analytic path of `closed_seam_trims` (the
call under `synthesised_off_analytic`; its B-spline call, `synthesise_closed_seam`'s, stays). `whole_sphere` stays and builds no seam.
Kept for B-spline faces: `synthesise_closed_seam`, `band_seam`, `plan_band_split`, `closed_seam_trims`' B-spline path, `set_tube_cut`
(box placement), `insert_pole_trims`, `plane_trims`, `split_at` and `expand_splits` (the B-spline split's).

- **`keep-splits`:** nothing more is gone. `plan_split` stays and with it `hemisphere_split`, `apex_rim_split`, `split_holes`,
  `two_circles`, `band_beside_circle` and `seam_point` (each is reached from `plan_split`); `seam_point` no longer refuses (item 8).
- **`drop-splits`:** also gone, literally: `plan_split` (its call `s.plan_split(*f)` in the face pre-pass goes with it; the pre-pass
  calls `hemisphere_split` directly), `apex_rim_split`, `seam_point` and `turned`, with their inline tests
  (`apex_rim_split_leaves_a_rim_of_two_vertices_whole`), about 180 lines (spike [#2785]: 215 with `hemisphere_split`'s 32). Kept, because the seam-free
  reader calls them or a hemisphere needs them: `hemisphere_split`, `split_holes`, `two_circles`, `band_beside_circle`. The earlier
  draft's seven functions, `hemisphere_split`, `split_holes`, `two_circles` and `band_beside_circle` among them, would refuse
  `nist_ftc_06_asme1_rd` and keep 8 reds that ADR-0011 does not name.

Mass: the box of a face's analytic surface is set from the lifted loops once they are built (`add_surface` after the
loops, "Surface extent": the periodic direction keeps its fixed turn, only the other grows); without it `mass` refuses `ctc_02_rc` and 48 faces leave their v box. `no_mass_residual_rises`
carries a round-off floor and names the solids whose residual rises under its bound by the plane image or the
lifted trim (`stc_07` +6%, `ftc_07_ap242-e2` +2%, `ctc_05_ap203` +2%, `ftc_10_ap242-e2` +0.2%, Cooke 3 +3%, spike
[#2279]), never a general allowance.

## Surface extent

A surface is built once per `SURFACE` instance and shared by its faces (one `SurfaceId`). The analytic constructors and `Surface::{plane, cylinder, cone, sphere, torus}`
take the full revolution for the periodic direction; the other range is the smallest that contains every point of
every pcurve on it (a lifted trim's anchors, its 65 samples and each peak of its `v` between two samples, found by golden-section search (PR [#2298]: an oblique rim's top is at no sample), set once the face's loops are built) (plane: the bounding box of the loop vertices and edge samples, enlarged by 1 unit of
length so a pcurve never sits on the patch edge by accident; cylinder and cone: the height range of the samples;
sphere: `[-pi/2, pi/2]`). The extent is a modelling choice with no effect on the model's geometry: trims bound the face.

On a cylinder (and every periodic kind) the box in the periodic direction stays the fixed turn `(u0, u0 + tau)`; only
the other direction grows to cover the lifted loops. A lifted pcurve may lie outside `[u0, u0 + tau]` (boss.step face
#423 runs from `u0` down to `-2 pi`); evaluation wraps it, and `Surface::cylinder` refuses a sweep over `2 pi`.

## Genus

STEP carries no genus. Per shell: V = distinct `Vertex`es reached from its trims, E = distinct `Edge`s (singular trims
add none), F = faces, R = total inner loops. `genus = (2 - (V - E + F - R)) / 2`; an odd numerator or a negative
result is `Genus`. `EulerPoincare` then checks consistency with the loops, not a declared value; the oracle's counts
are the independent check on E and F.

## Free curves

A `GEOMETRIC_CURVE_SET` reached from a `SHAPE_REPRESENTATION` (Onshape's sketch curves) is a free-curve set: its
`TRIMMED_CURVE` members are counted, not mapped. `StepModel::free_curves` has one `FreeCurveSet { id, curves }` per
set; the Cooke has 40 sets of 279 `TRIMMED_CURVE`s in all. "Free curves: 40" below means 40 sets. They belong to no
`StepSolid`, are excluded from every per-solid count and appear in `Summary::free_curves`. The oracle's own
`free_curves` field is 0 on the Cooke (Gmsh drops them): the comparison for the Cooke's free curves is against the
file (the count of `GEOMETRIC_CURVE_SET` instances, by `grep`), not the record. The same holds for the three NIST
files whose PMI sets (CTC 3 e2, FTC 9 e1, STC 9) the reader counts as written: the record's 0 is Gmsh's difference,
not the reader's, and the reader's count stands (plan [#1569]).

## Summary and the oracle comparison

`Summary { solids: Vec<SolidSummary { faces, edges, bbox }>, free_curves: usize }`; `Summary` is the comparison rule
and not a `Brep` method; its `bbox` is `rumi_brep::query::bbox` ("Bounding box" below).

Counting definition (the user approves this on the escalation):

| Quantity | rumi side | Oracle side (`<stem>.oracle.json`, per volume) |
| -- | -- | -- |
| faces | distinct `Face`s of the solid | `faces` |
| edges | distinct `Edge`s referenced by the solid's non-singular trims, plus `turns` (below). A closed circle edge counts once. A B-spline face's seam edge counts once, a synthesised B-spline seam once; a full-turn analytic face has none (plan [#2664]) | `edges - degenerate_edges` |
| degenerate edges | not counted. `Singular` trims have no edge and are not counted | excluded: `degenerate_edges` are the edges no longer than `COINCIDENT` (a pole) |
| seams | a full-turn analytic face's seam is `turns`, once per closed direction and per piece (below) | Gmsh's `edges` lists the OCCT edge once whatever its trim count |
| free curves | `Summary::free_curves`, not in any solid | not compared to the record (the record has 0); compared to the file's `GEOMETRIC_CURVE_SET` count |

**`turns` (plan [#2664]).** `SolidSummary` gains `turns: usize` (public; additive apart from struct literals, phos-core constructs none): per full-turn
analytic face, per closed direction it turns in, the number of seam *pieces* OCCT has there: one, or more when OCCT cuts the seam at a
hole whose edges cross it (two seam edges on one closed direction, `fixtures/step/cut_hole.step`: spike [#2665] measured seven, eight
and nine edges against the rule's one short on three of its six stand-ins). The reader counts the distinct seam edges the file gave in that
direction, and one when it gave none (OCCT's own seam, omitted by the Cooke's export, is one). `edges + turns` then equals OCCT's edges less its degenerate
ones, **including a two-piece seam**: no allowance, no named exception, and the count of Cooke solid 3's `healed` +1 stays the one difference the
record names below. Spike [#2665]: the rule holds on 71 of 72 solids
with one seam piece per closed direction (Cooke solid 3 the exception) and 905 full-turn faces of the committed and fetched tiers.

Known healed split (CR [#943], option (a)). The Cooke's Lens 2 (`MANIFOLD_SOLID_BREP` #298, faces #248 to #250) has
2 `EDGE_CURVE`s in the file (circles #99 and #100); rumi counts 2 edges and one `turns` for the seam OCCT has there, which is no
`EDGE_CURVE`. The recorded oracle volume
(`fixtures/step/Cooke Triplet Barrel Demo.oracle.json`: faces 3, edges 4, degenerate_edges 0) has 4: OCCT's healing
splits a rim edge where the cylinder circle and the cap rim disagree by more than its tolerance (Lens 2 is the lens
with the 1.253 um edge gap, `12-cad-healing.md`), and the extra edge is not derivable from the file. The record stays
as recorded; the comparison of the Cooke tolerates exactly this one named difference and no other: the rumi solid
whose `MANIFOLD_SOLID_BREP` is #298 matches the volume with faces 3 and edges 4 at rumi's 3 edges (oracle edges
minus 1), with the bounding-box tiers unchanged. Every other volume of the Cooke, and every volume of every other
fixture, matches on `edges` as recorded. A different count on Lens 2, or this allowance on any other solid or file,
fails.

Checked against the record: sphere `edges 3, degenerate 2` gives 1, which is the sphere's one `turns` (no seam edge); triplet's lenses
`8, 2` give 6; `bar` 6 and 12. Vertices, trims and loops are not compared (OCCT's counts of them are not recorded).

Per-solid matching. The record's volume order is OCCT's, not the file's, so matching is a relation, not an index: a
rumi solid and an oracle volume match when `faces` and `edges` are equal and the bounding boxes agree ("Bounding
box"). Both lists must match one to one (a perfect matching; greedy in file order suffices because matching volumes
are interchangeable within the tolerance). A failure prints both lists and the unmatched entries. The number of
solids must be equal.

### Bounding box

rumi's box is computed by `rumi_brep::query::bbox(&Brep, SolidId)` ([#915], [#920], [#921], [#922]), exact to the
refinement below, never the tessellation's:

1. Edges: sample each edge at its knots and 16 points per span (`spans()`).
2. Faces: sample the surface on the knot grid at 16 points per span in each direction. Keep a sample when it is inside
   the face's loops: each pcurve polygon uses 16 points per span, and each loop is tested at every whole period
   its uv box reaches; a per-loop uv box rejects points outside it before the winding test; the winding signs are
   `orient3d` (`rumi-predicates`) on the points lifted to 3D (ADR-0007).
3. Refine each axis's min and max by Newton from the best sample: on an edge, `dx/dt = 0`; on a face,
   `dx/du = dx/dv = 0`, the result kept only when it lies inside the loops. A refinement that fails keeps the sample.

Gmsh's default bbox is exact for planar and analytic solids (the records differ from the tessellation box by at most
`1e-7`, its padding, except the curved ones, whose gap is the tessellation's, and the list is examples, not a
complete one: CTC 3 rc is 4.6e-6 mm with no B-spline or torus face, and Cooke Lens 1's volumes[2] and [4] are
2.27e-4 and 1.50e-4 mm ([#1747]); all sit under the 3.05e-4 mm bound below. At `Mesh.StlAngularDeflection` 0.02 rad
(#1702, #1705) 3.05e-4 mm on the sphere, 1.81e-4, 1.55e-4, 8.1e-5 and 1.22e-4 mm on the triplet's four lenses and
6.2e-5 mm on the apex) but loose on B-splines (Cooke Lens 1 at r 12.43 against its 9.5 rim, z up to
4.28 against 3.25). The tessellation box (`Geometry.OCCBoundsUseStl`) is a lower bound: an inscribed polyhedron, at most
3.05e-4 mm inside an analytic solid (the sphere) and 2.85e-3 mm inside Lens 1's rim (x min -9.4972 against r 9.5). So the comparison has two tiers, chosen per solid by whether it has
a `B_SPLINE_SURFACE_WITH_KNOTS` or a `TOROIDAL_SURFACE` face (#1633: OCCT's `bbox` for a torus is loose too, FTC 11 rb:
record 34.095, tessellation 31.5):

- No such face: `|rumi - bbox| <= max(ORACLE_BBOX, ORACLE_BBOX_REL x extent)` per coordinate, `extent` the box's
  largest side (#1638: Gmsh's pad is relative; the tolerance is 1e-6 mm on a small box and 4.85e-6 mm on a 485 mm one, above
  the 4.62e-6 mm pad Gmsh adds on CTC 3 rc).
- A B-spline or toroidal face: `|rumi - tessellation_bbox| <= ORACLE_BBOX_TESS` per coordinate and
  `rumi <= bbox + ORACLE_BBOX` (min) / `>= bbox - ORACLE_BBOX` (max), the loose box as a containing bound.

`ORACLE_BBOX_TESS` is new in `rumi-core::tolerance`: 1e-2 mm, 1.7 times the largest measured gap between the two
records on an analytic solid (the sphere, 5.95e-3), and above the Cooke's measured rim gap (3e-3). If a B-spline lens
exceeds it, that item stops with a CR; the constant is not widened to pass.

The risk is the pole sample and the fit: it is the highest-risk piece of this spec. It is needed for the whole sphere (the equator is
interior, on no edge) and the Cooke lenses (the apex of a B-spline cap is interior); planar solids need neither,
which is what the planar fixtures use.

## Algorithm

1. Parse (`part21.rs`): instances by id, complex instances as part lists, parameters typed. Header schema check.
2. Index the product structure: parts, their `ADVANCED_BREP_SHAPE_REPRESENTATION`s, the NAUO placements, units.
   An SDR may name an `ADVANCED_BREP_SHAPE_REPRESENTATION` directly, or a `SHAPE_REPRESENTATION` that a plain
   `SHAPE_REPRESENTATION_RELATIONSHIP` joins to one (the Cooke's AP242 chain); the ABSR's solids are then the part's,
   named from the SDR's product.
3. For each solid in file order: walk shell, faces, bounds, oriented edges; build vertices and edges (`geometry.rs`,
   a `match` on the entity name; any name outside the table is `Unsupported`).
4. For each face: build or reuse the surface; decide the outer loop; fit the pcurves (`pcurve.rs`); insert pole trims; add the
   loops, trims and the face.
5. Derive the genus per shell; `build()`.
6. Collect the free-curve sets. Return the model.

Degenerate cases: zero-length edge (a vertex coincident with its edge's other end, not closed): `BadParameter`;
a circle with start = end vertex is a full circle; a circle-cursor loop a whole turn short: `LoopNotClosed` (built by the circle cursor and by `lift_loop`'s integer test, and nowhere else); a fitted loop's unmet joint widens its edge as "A B-spline surface keeps the fit" describes, not an error (ADR-0045, plan
[#2051]); an `ORIENTED_EDGE` whose edge is missing: `Dangling`.

## Conventions touched

`CONVENTIONS.md`: right-handed frames, outward face normals (`Face.reversed` from `same_sense`); mm and rad
internally; surface parameter domain is the knot range, not [0, 1]; face tags are `rumi-brep` face tags (none are made
here: face names and colours are not read); VTK ordering does not apply. Exact predicates: the outer-loop and
inside-face decisions go through `rumi-predicates`. No new convention.

## Complexity and performance budget

Parse and mapping are linear in instances. Pcurve fitting is the cost: 8 to 64 inversions per trim, each a few Newton
steps. Budget: the Cooke (7312 instances, 5 solids, 26 faces) reads in under 2 s in a debug build; the other six
files each under 0.5 s. No corpus budget (no corpus reaches the reader yet).

## Test plan

- Unit: `part21::tests::{bar_has_its_instance_count, complex_instance_lists_its_parts}`;
  `geometry::tests::{plane_frame_is_right_handed, toroidal_surface_is_unsupported, toroidal_surface_reads_as_a_torus_quadric, rational_quarter_circle_reads, rational_surface_reads_its_weights, rational_bspline_is_unsupported}`;
  `pcurve::tests::{edge_on_plane_fits_one_segment, arc_on_cylinder_meets_pcurve_on_edge}`;
  plan [#1449]: `geometry::tests::{inch_bar_is_scaled, centimetre_inch_beside_unused_mm_context_reads, factor_one_millimetre_reads, degree_cone_reads_in_radians, mixed_length_units_are_refused}`;
  `topology::tests::{reversed_srr_reads_as_two_slab, solid_in_shape_representation_reads, unreached_solid_names_itself}`;
  `topology::tests::{bar_builds_one_solid, two_slab_places_its_second_solid, concave_fillet_face_reads_across_the_tube_cut, torus_face_closed_in_v_is_unsupported}`;
  `rumi_nurbs` (cross-crate, the torus patch the reader calls): `torus_patch_points_lie_on_the_torus`; a minimal-STEP test for each
  `Error` variant that has a producer in the item that adds it; an `orientation`/`same_sense` table test
  for `reversed` over the four combinations.
- Property: every fixture's solids pass `Check::BREP` through `rumi_validate` in every build profile (the test calls
  it, so a failure is a `Report` naming the fixture); `read` of a file with one face removed from its shell fails (never a partial model).
- Metamorphic: the same file with its length unit rewritten from `.MILLI.` to `$` and its coordinates divided by 1000
  reads to the same `Summary` within `ORACLE_BBOX`; reading with a larger tolerance never changes counts.
- Oracle: `fixture` `fixtures/step/<stem>.oracle.json` (OCCT through Gmsh 4.15.2's `occ` kernel, `step_import`, plan
  [#834] O1) for faces, edges and bbox, by the counting and matching above; `closed-form` `bar.geo` for the bar;
  `fixture` the file's `GEOMETRIC_CURVE_SET` count for the Cooke's free curves.
- Checkers run: `Check::BREP` on every solid of every fixture.
- Corpus impact: none.
- Acceptance tests: plan [#834] O3 (`planar_fixtures_match_the_oracle`), O4 (`analytic_fixtures_match_the_oracle`), O5
  (`cooke_matches_the_oracle`), O6; plan [#1366] O1 (`boss_matches_the_oracle`), O2 (`whole_torus_is_unsupported`),
  O3 (`rational_matches_the_oracle`); plan [#1449] O4 (`corpus::no_unit_or_chain_refusals`).

## Out of scope

Code; area, volume and centroid (E3-05); face names and colours (E3-09); healing (E3-10: sewing and vertex moves; a gap is reported, not refused, ADR-0045); reading the file's own pcurves; surfaces of
revolution and extrusion, offsets, `BREP_WITH_VOIDS`, `OPEN_SHELL`, nested assemblies (each a typed error, added with the fixture that needs it); STEP writing; switching any consumer from the
Gmsh path to `rumi-step`.

## Escalation (answers the user gives on the issue)

1. Approve this spec (Status draft to approved), with the counting definition of "Summary and the oracle comparison"
   and the bounding-box tiers (O4 and O5's acceptance), and the E1-06 edits (Surface row, TrimSense and Referential rows).
2. Decide ADR-0028 (`agent_docs/adr/0028-step-parser.md`): its option, and the pin if a crate is chosen.

[#834]: https://github.com/ELEOptics/rumi/issues/834
[#839]: https://github.com/ELEOptics/rumi/issues/839
[#848]: https://github.com/ELEOptics/rumi/issues/848
[#868]: https://github.com/ELEOptics/rumi/issues/868
[#1366]: https://github.com/ELEOptics/rumi/issues/1366
[#1368]: https://github.com/ELEOptics/rumi/issues/1368
[#1449]: https://github.com/ELEOptics/rumi/issues/1449
[#1459]: https://github.com/ELEOptics/rumi/issues/1459
[#902]: https://github.com/ELEOptics/rumi/issues/902
[#943]: https://github.com/ELEOptics/rumi/issues/943
[#883]: https://github.com/ELEOptics/rumi/issues/883
[#912]: https://github.com/ELEOptics/rumi/issues/912
[#915]: https://github.com/ELEOptics/rumi/issues/915
[#920]: https://github.com/ELEOptics/rumi/issues/920
[#921]: https://github.com/ELEOptics/rumi/issues/921
[#922]: https://github.com/ELEOptics/rumi/issues/922
[#932]: https://github.com/ELEOptics/rumi/issues/932
[#1404]: https://github.com/ELEOptics/rumi/issues/1404
[#1514]: https://github.com/ELEOptics/rumi/issues/1514
[#1569]: https://github.com/ELEOptics/rumi/issues/1569
[#1643]: https://github.com/ELEOptics/rumi/issues/1643
[#1573]: https://github.com/ELEOptics/rumi/issues/1573
[#1590]: https://github.com/ELEOptics/rumi/issues/1590
[#1747]: https://github.com/ELEOptics/rumi/issues/1747
[#1752]: https://github.com/ELEOptics/rumi/issues/1752
[#1773]: https://github.com/ELEOptics/rumi/issues/1773
[#1815]: https://github.com/ELEOptics/rumi/issues/1815
[#1818]: https://github.com/ELEOptics/rumi/issues/1818
[#1819]: https://github.com/ELEOptics/rumi/issues/1819
[#1837]: https://github.com/ELEOptics/rumi/issues/1837
[#1839]: https://github.com/ELEOptics/rumi/issues/1839
[#1842]: https://github.com/ELEOptics/rumi/issues/1842
[#1844]: https://github.com/ELEOptics/rumi/issues/1844
[#1849]: https://github.com/ELEOptics/rumi/issues/1849
[#1850]: https://github.com/ELEOptics/rumi/issues/1850
[#1795]: https://github.com/ELEOptics/rumi/issues/1795
[#1914]: https://github.com/ELEOptics/rumi/issues/1914
[#1915]: https://github.com/ELEOptics/rumi/issues/1915
[#1928]: https://github.com/ELEOptics/rumi/issues/1928
[#2051]: https://github.com/ELEOptics/rumi/issues/2051
[#2054]: https://github.com/ELEOptics/rumi/issues/2054
[#2114]: https://github.com/ELEOptics/rumi/issues/2114
[#2143]: https://github.com/ELEOptics/rumi/issues/2143
[#2147]: https://github.com/ELEOptics/rumi/issues/2147
[#2158]: https://github.com/ELEOptics/rumi/issues/2158
[#2171]: https://github.com/ELEOptics/rumi/issues/2171
[#2172]: https://github.com/ELEOptics/rumi/issues/2172
[#2173]: https://github.com/ELEOptics/rumi/issues/2173
[#2189]: https://github.com/ELEOptics/rumi/issues/2189
[#2278]: https://github.com/ELEOptics/rumi/issues/2278
[#2279]: https://github.com/ELEOptics/rumi/issues/2279
[#2597]: https://github.com/ELEOptics/rumi/issues/2597
[#2576]: https://github.com/ELEOptics/rumi/issues/2576
[#2567]: https://github.com/ELEOptics/rumi/issues/2567
[#2293]: https://github.com/ELEOptics/rumi/issues/2293
[#2292]: https://github.com/ELEOptics/rumi/issues/2292
[#2280]: https://github.com/ELEOptics/rumi/issues/2280
[#2298]: https://github.com/ELEOptics/rumi/pull/2298
[#1933]: https://github.com/ELEOptics/rumi/issues/1933
[#2201]: https://github.com/ELEOptics/rumi/issues/2201
[#1994]: https://github.com/ELEOptics/rumi/issues/1994
[#2664]: https://github.com/ELEOptics/rumi/issues/2664
[#2665]: https://github.com/ELEOptics/rumi/issues/2665
[#2666]: https://github.com/ELEOptics/rumi/issues/2666
[#2785]: https://github.com/ELEOptics/rumi/issues/2785
[#2667]: https://github.com/ELEOptics/rumi/issues/2667
