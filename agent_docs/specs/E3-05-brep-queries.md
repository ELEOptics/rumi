# E3-05 ([#970]): B-rep queries

- Status: approved 2026-10-18 ([#992])
- Amended: plan [#2664] ([#2667]): turning loops in `bbox`, `closest_point`, `point_on_face` and `mass` (the cut term), and the new entry point `query::turns`; the user approves it on [#2667] (`keep-splits`, the user on [#2796], 2026-12-03) (ADR-0012)
- Amended: plan [#3559] ([#3624]): a pole's `Singular` trim need not have `dv = 0` ("Gauss-Green" and the degenerate cases); the user approved it on [#3621] (`accept` of CR [#3620]; ADR-0012)
- Source: Piegl and Tiller, *The NURBS Book* 2nd ed., §6.1 (point inversion; the Newton `Surface::invert` already
  implements) and §2.5 (surface partials); Sommariva and Vianello, "Gauss-Green cubature and moment computation over
  arbitrary geometries", J. Comput. Appl. Math. 231 (2009) (trimmed-domain integrals as boundary integrals); Abramowitz
  and Stegun, *Handbook of Mathematical Functions*, 25.4 (Gauss-Legendre nodes and weights); the divergence theorem
  (any calculus text). OCCT's GProp is the oracle, read only through its output (`mass.json`, plan [#965] O4); no OCCT,
  Gmsh or CalculiX source is read (ADR-0002).
- Crate: `rumi-brep`. Public entry points (all `rumi-core` types, ADR-0009; a new `Area` and `Volume`, see
  "Core changes this spec asks for"):
  - `query::bbox(brep: &Brep, solid: SolidId) -> Result<(Point3, Point3), Error>` (built, [#920])
  - `query::point_on_face(brep: &Brep, face: FaceId, point: Point3) -> Result<bool, Error>`
  - `query::closest_point(brep: &Brep, face: FaceId, point: Point3) -> Result<ClosestPoint, Error>`
  - `query::turns(brep: &Brep, lp: LoopId) -> Result<[i32; 2], Error>` (plan [#2664]; E1-06, "Turning loops"): the whole periods the loop's
    pcurves travel in `u` and in `v`, one answer for the builder, checker, `mass`, the queries and the mesher
  - `query::face_normal(brep: &Brep, face: FaceId, u: Param, v: Param) -> Result<Vector3, Error>`
  - `query::edge_tangent(brep: &Brep, edge: EdgeId, t: Param) -> Result<Vector3, Error>`
  - `mass::properties(brep: &Brep, solid: SolidId) -> Result<MassProperties, Error>`
  - `ClosestPoint { point: Point3, uv: (Param, Param), distance: Length, on_edge: Option<(EdgeId, Param)> }`
  - `MassProperties { area: Area, volume: Volume, centroid: Point3, closure: Ratio }`
  - `Error` is `rumi_core::Error`: `Failed { what: "brep <query>", detail }` for a numerical failure, as `bbox` does;
    the tangent and normal degeneracies are `Failed` too. `NotImplemented` is not returned.

## Purpose

Let a caller ask a `Brep` the questions the surface mesher (E4-05) and the area and volume comparison against OCCT and
Onshape (plan [#965] O4, O5) need, computed on the exact NURBS geometry with no tessellation. Every query takes the
`Brep` and an id; none mutates it.

## Inputs and preconditions

- A `Brep` that passes `Check::BREP` (a debug build of `rumi-step` already runs it). Loops are closed in `(u, v)`
  after shifting by whole periods of a closed surface, as `bbox` does. Each loop's trims run in travel order with the
  face material on the left when viewed with the outward normal toward the viewer (`CONVENTIONS.md`, E1-06 and the
  STEP reader). On a face that is not `reversed` that is counter-clockwise for the outer loop and clockwise for an
  inner one in `(u, v)`. On a `reversed` face the outward normal is `-S_u x S_v`, so the same loops run the other
  way in `(u, v)`: the outer loop clockwise, an inner loop counter-clockwise. `mass::properties` checks this and
  refuses otherwise (below).

  *Turning loops (plan [#2664]).* A full-turn face of a periodic surface has no seam trim: its two rims (or a rim and a pole
  loop) are loops that close a whole period from where they start (`query::turns` is `+-1` in one direction). They pair: a face
  with a turning loop has exactly two, each turning by one period in one closed direction, in opposite senses; any other
  count or sense is `Failed` here. The orientation rule above reads off the turn: the loop that turns `+1` is the outer loop
  on a face that is not `reversed` (it runs counter-clockwise: along `+u` at the low `v` side, `+v` at the high `u` side), the
  loop that turns `-1` the inner one; on a `reversed` face the two swap. A hole loop does not turn.
  **The cut.** The two turning loops bound one region only with a line joining them. The cut is that line: a path on the
  surface from the first point of the outer loop to a point of the other loop, traversed there and back, which a query
  uses as a joiner and does not store (the mesher's cut, E4-05, is a stored constraint and the same line when it exists).
  For a query it is `u = u_c`, `u_c` the first point's `u`, from the outer loop's `v` to the other's.

  *Erratum (CR #1018, accepted by the user on #1019):* this spec first said the `(u, v)` orientation is the same
  whatever `reversed` says. That contradicts `CONVENTIONS.md`, E1-06 and the STEP reader, and a check built on it
  refuses every imported fixture (a negative `(u, v)` area). The convention above is the real one.
- `Face.reversed` negates the normal `S_u x S_v`; every face normal in this spec is the outward normal after that flip.
  A solid's faces all have normals pointing out of the material, so a void shell needs no special case.
- Tolerances used by name, none new for the geometric queries:
  - `INVERT_POINT`, `INVERT_COSINE`: the Newton stops of `Surface::invert`. The edge Newton reuses `INVERT_POINT`
    only; `INVERT_COSINE` is also the pole and apex threshold of `face_normal`.
  - `KNOT_ROUND_OFF`: a parameter at a knot within this is the knot, for the crossing search of mass properties.
  - The face tolerance for `point_on_face` is `max` of the `Edge.tolerance` of every edge on the face's loops. A `Face`
    carries none, and the edges are what the face meets its neighbours with (Jackson-style local tolerance,
    `CONVENTIONS.md`, Tolerances). A face with no edge (a whole sphere before it is trimmed) uses `BREP_DEFAULT`.
- Samples per knot span: 16, in every direction, on every edge, surface and pcurve (`bbox`'s `SAMPLES_PER_SPAN`,
  shared, not duplicated).

## Outputs and postconditions

- `bbox`: the axis-aligned box of the solid, `(min, max)`, as E3-06 "Bounding box" defines and [#920] built. Not
  restated here; this spec does not change it. `Failed` when a curve or surface cannot be evaluated or the solid has
  nothing to bound.
- `point_on_face`: `true` when the point is within the face tolerance of the surface and the nearest surface point's
  `(u, v)` is inside the loops (a point on a loop counts inside, as in `bbox`). `Failed` when inversion does not converge
  and no grid sample is inside the loops.
- `closest_point`: the point of the trimmed face nearest the query, its `(u, v)` when interior (the pcurve point's
  `(u, v)` when on an edge), the distance, and `on_edge: Some((edge, t))` when the nearest point is on a loop (then
  `uv` is that trim's `(u, v)` at `t`, moved by whole periods into the surface domain in each closed direction).
  `point` is always the surface at `uv`, on an edge too, and `distance` is `|point - query|`, so an edge lying off its
  face (a fitted edge curve a hair above the surface) reports its distance to the face, not to the edge point. Interior when the unconstrained nearest point is inside the loops.
  The result is the nearest of the candidates found (Algorithm 3): a local minimum from the best start, not a proven
  global one. A surface that folds back on itself under the face, or two disjoint nearest regions, can return the
  second nearest; the spec accepts that for the fixtures and the mesher's use (a query point near a face).
- `face_normal`: the unit outward normal at `(u, v)` (a `Vector3` whose components are dimensionless by contract,
  as `Vector3` documents for derivatives). At a pole or apex (`|S_u x S_v| <= INVERT_COSINE * |S_u| |S_v|`, the sine of
  the tangents' angle, or `min(|S_u|, |S_v|) <= INVERT_COSINE * max(|S_u|, |S_v|)`, one tangent collapsing) it is `Failed`, never a guessed direction. `(u, v)` outside the surface domain is `Failed`.
- `edge_tangent`: the unit tangent `C'(t) / |C'(t)|` in the direction of increasing `t` of the edge's curve, `t` in the
  edge's `domain`. A zero derivative is `Failed`. (A trim's travel direction is the edge's or its reverse by
  `Trim.reversed`; the caller flips.)
- `mass::properties`: `area` (sum of face areas), `volume`, `centroid` of the solid (all shells, voids subtracted by
  their outward-from-material normals), and `closure`: `|sum over faces of the vector area| / area`, which is zero for a
  closed shell. It is reported, not enforced (a consumer decides; the M3 tests assert it small). `Failed` when the loops
  of a face do not enclose a positive `(u, v)` area, which is the orientation precondition above, or when
  `volume <= 0`.

## Algorithm

### 1. point_on_face

1. Build the face's loop polygons and `Region` as `bbox` does (16 points per pcurve span, periods).
   *Turning loops:* the two turning loops are joined into **one closed polygon** by the cut (outer loop, the cut out, the other
   loop, the cut back) and `contains` tiles it by periods as it does any loop; hole loops keep the every-period test. A point exactly on the
   cut is inside. (Without the join `Region` closed a turning loop by a chord across the face, and `closest_point`'s answers were
   0.03 to 6.4 mm off: spike [#2666].)
2. The start: the surface sample (knot grid, 16 per span) nearest the point.
3. `Surface::invert(point, start)` gives `(u, v)`; the distance `|S(u, v) - point|` must be `<=` the face tolerance.
4. Inside the loops by `Region::contains`: non-zero winding number over the loop polygons, each orientation test an
   exact `orient3d` of points lifted to 3D (ADR-0007; there is no `orient2d`). The point must pass both 3 and 4.

Degenerate: a point exactly on a loop is inside (`contains` says so for a point on a segment); a pole is a Jacobian
singularity and `invert` reports `Error::Inversion`. The start then answers when it is itself within the tolerance of
the point (`true` if the start is inside the loops), so a query at the apex still answers; otherwise the answer is
`false` when some grid sample is inside the loops, and `Failed` when none is (as the Outputs say).

### 2. face_normal and edge_tangent

`partials(u, v, 1)` gives `S_u` and `S_v`; `n = S_u x S_v / |S_u x S_v|`, negated if `Face.reversed`. The cross product
and norm are plain floating point: they are a value, not a topological decision, and the pole test is a relative
threshold, not a sign. An edge: `Curve3D::derivatives(t, 1)[1]` normalised.

### 3. closest_point

1. Interior candidate: the grid sample nearest the point among samples inside the loops (so a fold-over outside the trim
   does not mislead), then `Surface::invert` from it. Accept when the result is inside the loops.
2. Boundary candidate: for every trim of every loop, sample its edge at 16 points per span and, from each of the three
   best local minima of the sampled distance, run 1D Newton on `g(t) = (C(t) - P) . C'(t) = 0` with
   `g' = |C'|^2 + (C - P) . C''`, clamped to the edge `domain` (stop on `INVERT_POINT` of the step, a non-positive `g'`,
   a failed derivative evaluation, or after 30 steps; keep the sample when Newton ends farther than it). Starting
   from three minima, not only the best sample, matters: the two ends of a closed edge sample alike, and Newton
   clamped to the domain cannot cross the seam from the wrong end (the miss of #1154). The result's point is the
   surface at the trim's `(u, v)` (the surface's inverse of the edge point when the pcurve's surface point misses it),
   its distance to the query. Nearest over all edges.
3. The answer is the nearer of 1 and 2. When 1 is rejected as outside the loops, 2 is the answer (the nearest point of
   a trimmed face to an outside point is on its boundary or interior; 1's rejection makes the boundary the better
   bet, and taking the nearer of both candidates when both exist covers a convex or mildly curved face). Interior
   Newton that fails to converge (a pole) falls back to the best sample, as `bbox` does.

### 4. mass::properties

For one face with parameter domain `D` (its loops in `(u, v)`) and `sigma = -1` if `reversed`, else `+1`, with
`N = S_u x S_v`, the integrands are:

| Quantity | Integrand `f(u, v)` over `D` |
| -- | -- |
| area | `norm(N)` |
| volume | `(1/3) sigma S . N` |
| first moment `M_x` | `(1/2) sigma S_x^2 N_x` (`M_y`, `M_z` likewise) |
| vector area (closure) | `sigma N` |

The volume is `(1/3) closed-integral x . n dA` and the moment `M_x = integral x dV = (1/2) closed-integral x^2 n_x dA`
(divergence theorem on `F = x/3` and `F = (x^2/2, 0, 0)`); `n dA = sigma N du dv`. The centroid is `M / V`.

The integrals in the table are over `D` as a positive `(u, v)` measure. The loops of a `reversed` face run clockwise
(Inputs and preconditions), so a boundary (Green) evaluation of `D` from its loops gives `-integral_D`, which is
`sigma integral_D`; the raw loop integral of the volume, moment and vector-area integrands is therefore the face's
contribution with no further `sigma`, and the area is `sigma` times the raw loop integral of `norm(N)`.

1. **Gauss-Green.** For `f` over `D`, `integral_D f du dv = closed-integral_(boundary of D) F dv`, with
   `F(u, v) = integral from u0 to u of f(s, v) ds` (Green's theorem with `P = 0`, `Q = F`; Sommariva and Vianello). `u0` is
   the start of the surface's `u` domain, so a seam trim at `u = u0` contributes zero and a pole's `Singular` trim along
   a `v` row has `dv = 0`; neither needs special treatment, and any other `Singular` trim (one short of its row by the
   file's own gap, or along a `u` row) is integrated like any trim. The boundary integral runs over every trim of every
   loop in travel
   order; the outer loop counter-clockwise and the inner clockwise give the signed total directly. A loop is shifted
   as a whole by the whole number of periods that brings the middle of its `(u, v)` box into the domain.
   In a closed direction nothing more is done and nothing is `Failed`: a loop is integrated where it lies, even across
   the domain end, because step 2 extends `F` by whole periods. In an open direction a loop outside the domain is
   `Failed`, except that a pcurve may overshoot the domain by the trim's own parameter tolerance
   (`Trim::tolerance`, its edge tolerance over the surface's speed: `rumi-step`'s fitted pcurves on the Cooke lenses
   overshoot by up to `5.5e-6`); its parameter is then clamped onto the domain.
   **The cut term (plan [#2664]).** A face whose loops turn has no seam trim, so no trim contributes zero at `u0`. Only a loop
   turning `[1, 0]` (once in `u`) paired with a loop turning `[-1, 0]`, on a surface not closed in `v`, is accepted; any other
   turning loops are `Failed`, naming the face. The two loops are joined by the cut, a there-and-back segment at one `u`, and each
   loop is integrated where it lies with `F` extended by whole periods (step 2) across its turn,
   `F(u + kP, v) = F(u, v) + k F(u1, v)`. The two passes of the segment sit a period apart in that extension, so they do not
   cancel: together they add `integral F(u1, v) dv` from the `+1` loop's `v` to the `-1` loop's `v` (signed by their order),
   the same whatever the path, and the result equals the seamed face's (this is the seamed face's closing side). A loop at constant
   `v` adds nothing of its own (`dv = 0`), a slanted rim adds its `dv` weighted by the period term. Holes need nothing: they are
   loops that do not turn. The seam rule above stays for a face with seam trims.
2. **Inner integral** `F(u, v)`: Gauss-Legendre on each surface `u` knot span (`Surface::spans()`) from `u0` up to `u`,
   the last span cut at `u`. In a closed `u` direction of period `P` with `u1` the end of the domain, `F` is extended
   by whole periods, `F(u + kP, v) = F(u, v) + k F(u1, v)`, with the surface evaluated at `u mod P` (`u0` plus the
   remainder of `u - u0` by `P`); in a closed `v` direction `v` is wrapped into the domain likewise.
3. **Outer integral**: for each trim, the pcurve domain is cut at the pcurve's knots (`Curve2D::spans()`) and at every
   parameter where the pcurve crosses a surface `u` or `v` knot line (`F` is only `C^(p-1)` across a knot line, so a
   rule over such a crossing loses its order). In an open direction the lines are the interior knots; in a closed
   direction they are every knot, the domain ends included, repeated by whole periods across the pcurve's range
   (the extension of step 2 is only `C^(p-1)` there too). A crossing is found from the 16-point-per-span polyline by
   bisection to `KNOT_ROUND_OFF`. On each piece, Gauss-Legendre of `F(u(t), v(t)) v'(t)`.
4. **Order rule.** n Gauss-Legendre points integrate a polynomial of degree `<= 2n - 1` exactly (A&S 25.4). For a
   non-rational surface of degrees `(p, q)` and a non-rational pcurve of degree `d`:
   - volume and moment integrands have degree `3p - 1` in `u` and `3q - 1` in `v`; so `n_u = ceil(3p / 2)`.
   - `F` then has degree `3p` in `u`, `3q - 1` in `v`; composed with the pcurve and multiplied by `v'(t)` (degree
     `d - 1`) the outer integrand has degree `d (3p + 3q) - 1`; so `n_t = ceil(d (3p + 3q) / 2)`.
   - Area has `|N|`, a square root, which is not polynomial and not exact at any order. A rational surface or pcurve
     (weights) makes every integrand rational, also not exact. For both: the polynomial `n` above for the
     numerator degrees (rational: those of the homogeneous control net, counted as `p` and `q`) plus **8** points, on every
     face (the area is always computed). [#977] measured the need on the sphere, the hardest of the seven (a rational
     biquadratic with two poles), against its closed form: with 0 extra points the area is off by `9e-5`, with 2 by
     `1.5e-7`, with 4 by `2.3e-10`, with 8 by `1e-16`. The 8 stays; no refinement was needed.
   - The rule per interval takes the next tabulated order at or above `n` from A&S 25.4: 2 to 10, 12, 16, 20, 24, 32,
     40, 48, 64. Above 64 the interval is split into `ceil(n / 32)` equal parts, each at the next tabulated order at or
     above `n / parts`. Nodes and weights are tabulated constants in `mass.rs` to 17 significant digits, checked in
     a test against the A&S table (the plan's test `legendre_nodes_match_the_table`); the `gauss-quad` crate is not
     added (a dependency is the user's decision, and a few orders are a table).
5. **Sum** over all faces of all shells of the solid. `closure` is `|sum of vector areas| / area`.

Degenerate cases: a face on a sphere, cone or revolution whose loop runs along a pole (`Singular` trim): no special
case, see 1; a face whose loops enclose zero `(u, v)` area (a sliver) is `Failed` rather than a silent zero, but only
when the signed boundary area of its loops is `<= 0`; a closed periodic face with no boundary beyond its seam trims
integrates by the seam rule of 1; a `NotImplemented` surface kind does not occur (every surface in a `Brep` is NURBS).

## Conventions touched

`CONVENTIONS.md`: right-handed frames, outward face normals (the normal is `S_u x S_v`, flipped by `reversed`); mm
internally (area mm^2, volume mm^3); the surface parameter domain is the knot range, not `[0, 1]` (so the seam
reference `u0` is the domain start); degree, not order; derivative order explicit (`partials(.., 1)`). No new
convention.

## Core changes this spec asks for

Approving this spec approves them. They are in `rumi-core`, so Core (`CLAUDE.md`):

1. `rumi-core` units: `Area` (mm^2) and `Volume` (mm^3), `quantity!` shape. ADR-0009 forbids a bare `f64` in a public
   signature, and `Length` is the wrong dimension. Plan [#965]'s item [#977] lists `rumi-core/src/tolerance.rs` but not
   `crates/rumi-core/src/lib.rs` where `units` lives; the orchestrator adds that file to [#977]'s Files if the spec is
   approved.

2. `rumi-core::tolerance`, three new constants, introduced by [#977] with these **provisional** values and reasons, each
   replaced by its measured residual in that item (which updates this section, ADR-0012):

   - `MASS_OCCT_REL` (`RelTol`): `|rumi - occt| <= MASS_OCCT_REL * max(1, |occt|)` for area, volume, and each centroid
     coordinate (mm), for an analytic solid. `1e-10`, measured by [#977] (provisionally `1e-6`): on `bar`,
     `two_slab`, `cutters`, `overlap3` and `sphere` the worst residual against OCCT's `mass.json` values is `1e-15`.
     `1e-10` is five decades above that and fails a short rule: the sphere with 4 extra Gauss points instead of 8 is off
     by `2.3e-10`.
   - `MASS_OCCT_BSPLINE_REL` (`RelTol`): the same for a solid with a B-spline face or a fitted pcurve, which includes
     `triplet`. `1e-2`, twice the worst residual [#977] measured (5.0e-3, a Cooke lens centroid coordinate; 7.8e-4 in
     volume). Two causes, from CR #1018: `rumi-step`'s cubic fit of a planar face's circle pcurves on `triplet`
     (about 5e-4 mm off the circle), and OCCT's default GProp on the Cooke lenses, the less accurate side (lens 1: a
     Gmsh surface mesh extrapolated as h^2 gives 606.712 mm^3, rumi 606.715, OCCT 607.140). The user widened it from
     the provisional `1e-4` on #1019, over this spec's first "a finding, not a reason to widen it"; ADR-0029 records
     it.
   - `MASS_ONSHAPE_REL` (`RelTol`): the same against Onshape's mass properties, for the analytic fixtures. `1e-10`,
     measured by [#978]'s values (from the Onshape API at full precision, not 6 displayed digits): the worst residual
     on `bar`, `two_slab`, `cutters`, `overlap3` and `sphere` is `1.2e-15`, and `1e-10` carries `MASS_OCCT_REL`'s
     margin. A centroid coordinate is compared as `|d| <= MASS_ONSHAPE_REL * max(|c|, 1 mm)`. A solid with a B-spline
     face or a fitted pcurve (`triplet`, the Cooke lenses) is compared against Onshape at `MASS_OCCT_BSPLINE_REL`
     (worst residual `1.7e-3`, Lens 1 centroid z); ADR-0030 records it. [#979] makes the constant and the test match.

   The geometric queries reuse existing constants (`INVERT_POINT`, `INVERT_COSINE`, `KNOT_ROUND_OFF`, `BREP_DEFAULT`).

## Complexity and performance budget

- `point_on_face`, `closest_point`: one sample sweep of the face (16 per span, in each direction) plus a Newton of a
  few evaluations, plus the winding test over the loop polygons: linear in samples and polygon points. Measured
  cost, not a budget: the full 16-per-span sweep is slow on the largest Cooke faces. Worst on "Cooke Triplet Barrel
  Demo.step" in a debug build, over its 26 faces (M2 round 1 review): about 310 ms for `closest_point` (309.5 ms, a
  25 x 17-span face) and about 250 ms for `point_on_face` (249.1 ms). The Algorithm's 16-per-span sweep is
  unchanged. A faster sweep (a per-span uv-box prefilter or a coarser start grid) is decided under [#987], in a
  later plan.
- `mass::properties`: evaluations are `sum over trims of (pieces x n_t x spans_u x n_u)`. A bicubic Cooke lens
  patch (`p = q = 3`, `d = 3`): `n_t = 27 + 8 = 35` (rule 40), `n_u = 5 + 8 = 13` (rule 16), tens of `u` spans.
  Budget: all seven fixtures' solids under 30 s in a debug build. Measured by [#977] in a debug build: all 19
  solids in 17 s with the STEP read (the Cooke lenses 7.7 s, 5.3 s and 3.2 s; `triplet` and the rest under 0.3 s
  each), 2.2 s in a release build.
- `bbox`: as E3-06 and [#921] recorded.

## Test plan

- Unit (`query::tests`, `mass::tests`; all `closed-form`):
  - `point_on_face_inside_outside_and_on_the_boundary`: a planar quad face, a point inside, 1 mm off the face plane,
    outside the loop and on the loop.
  - `closest_point_on_a_sphere_is_radial`: the radial projection; the distance is `|P| - R`.
  - `closest_point_outside_the_trim_is_on_an_edge`: a trimmed cylinder or plane, the point's projection outside the
    loops, the answer on the nearest edge with `on_edge` set.
  - `normal_is_outward_on_a_reversed_face`: the same surface with `reversed` true and false, normals opposite.
  - `edge_tangent_of_a_circle_is_closed_form`; a pole is `Failed`.
  - `legendre_nodes_match_the_table` (`paper` A&S 25.4: the table for orders 2 to 5, and every tabulated order
    integrates `x^k` exactly for `k <= 2n - 1`); `box_and_cylinder_match_closed_form` (area, volume, centroid
    and closure of a box and a cylinder to `MASS_OCCT_REL`); `sphere_matches_closed_form`;
    `reversed_faces_give_the_same_properties` (the box with every face reversed and its loops clockwise);
    `loops_the_wrong_way_for_the_flag_are_failed`.
- Property (named generators from `rumi-validate::gen`): none; the queries take a built `Brep`, and no generator
  produces a trimmed NURBS face yet.
- Metamorphic: a solid translated by `d` has the same area and volume and a centroid moved by `d`; a uniform scale `s`
  scales area by `s^2`, volume by `s^3`. Added with [#977].
- Oracle: O3 (`crates/rumi-step/tests/queries.rs`): on `sphere.step`, the closest point to (20, 5, 3) is its radial
  projection and the normal there is radial; on `bar.step`, a point at a face's centre is on the face and 1 mm off it
  is not; a `triplet.step` seat circle's tangent is the circle's closed form; `bbox` is +-10 on the sphere and
  0..10, 0..10, 0..100 on the bar (fixtures' `sphere.py`, `bar.geo`, `triplet.py`). O4 (OCCT `mass.json`) and O5
  (Onshape `props.json`) in `fixtures.rs`, plan [#965] M3.
- Checkers run: `Check::BREP` on every `Brep` a test builds.
- Corpus impact: none for the geometric queries. `mass::properties` adds an O4/O5 row per fixture solid.

## Out of scope

Curvature, ray-face intersection and face-face distance (plan [#965] Non-goals); `tessellate` (the surface mesher,
E4-05); a global-minimum guarantee for `closest_point`; moments of inertia; a `mass::properties` for a free curve set
or a bare face (a solid only, since the volume needs a closed shell); parallel evaluation.

[#920]: https://github.com/ELEOptics/rumi/issues/920
[#921]: https://github.com/ELEOptics/rumi/issues/921
[#965]: https://github.com/ELEOptics/rumi/issues/965
[#970]: https://github.com/ELEOptics/rumi/issues/970
[#977]: https://github.com/ELEOptics/rumi/issues/977
[#978]: https://github.com/ELEOptics/rumi/issues/978
[#979]: https://github.com/ELEOptics/rumi/issues/979
[#987]: https://github.com/ELEOptics/rumi/issues/987
[#992]: https://github.com/ELEOptics/rumi/issues/992
[#2664]: https://github.com/ELEOptics/rumi/issues/2664
[#2666]: https://github.com/ELEOptics/rumi/issues/2666
[#2667]: https://github.com/ELEOptics/rumi/issues/2667
[#2796]: https://github.com/ELEOptics/rumi/issues/2796 [#2796]: https://github.com/ELEOptics/rumi/issues/2796
[#3559]: https://github.com/ELEOptics/rumi/issues/3559
[#3620]: https://github.com/ELEOptics/rumi/issues/3620
[#3621]: https://github.com/ELEOptics/rumi/issues/3621
[#3624]: https://github.com/ELEOptics/rumi/issues/3624
