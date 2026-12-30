# E1-05 ([#730]): NURBS move, phos-core to rumi-nurbs

- Status: approved
- Amended: CR [#3375] (flat faces): a coordinate every control point of a curve shares is the curve's exactly, and its derivatives' 0 (Outputs); the user approves it on 2026-12-19 ("Approve"), relayed by the director (ADR-0085)
- Source: Piegl and Tiller, The NURBS Book, 2nd ed. (A2.1-A2.3 basis, A3.1-A3.6 B-spline, A4.1-A4.4 rational), as implemented in ELEO's phos-core `tools/src/geometry/{b_spline.rs,b_spline/,nurbs/}` (moves under ADR-0013, no relicensing); oracle references truck-geometry 0.5.0 (Apache-2.0, `06-licenses.md:10`: read, port, depend) and the closed-form circle and cylinder (The NURBS Book, §7.3)
- Crate: `rumi-nurbs`. Public entry points (all `rumi-core` types, ADR-0009):
  `Curve2D::new(degree: usize, knots: Vec<Param>, control_points: Vec<Point2>, weights: Option<Vec<Ratio>>) -> Result<Curve2D, Error>`,
  `Curve3D::new(.., control_points: Vec<Point3>, ..)`,
  `Surface::new(degree_u: usize, degree_v: usize, knots_u: Vec<Param>, knots_v: Vec<Param>, control_points: Vec<Vec<Point3>>, weights: Option<Vec<Vec<Ratio>>>) -> Result<Surface, Error>`,
  `Curve2D::{degree, domain, is_rational, evaluate, derivatives}`, same for `Curve3D`, `Surface::{degrees, domains, is_rational, evaluate, partials}`.
  Surveyed phos-core SHA: `e7b5cc4befa9add0c569894239fefc32ed5b93da` (2026-10-06, branch `main`, clean tree, 2026-10-15). The phos-core plan diffs `tools/src/geometry/{nurbs,b_spline}` from it.

## Purpose

Move phos-core's tested B-spline and NURBS evaluation (basis functions, curve point and derivatives, surface
point and partials) into `rumi-nurbs`, because rumi's B-rep (ADR-0003) carries NURBS curves, surfaces and
pcurves and may not depend on an ELEO crate (ADR-0014). The numerics are moved, not rewritten. What changes is the
boundary (`rumi-core` types, an explicit degree, a surface type), the error type, and the external crates and
inline epsilons the code used.

## What moves, what stays

Surveyed at the SHA above. The moved set's `use` closure is `crate::error` (`Error`, `InvalidInput`, which logs
through `log`) and `crate::geometry::b_spline` only: `b_spline.rs:10`, `b_spline/curve.rs:8-10`,
`b_spline/surface.rs:8-11`, `nurbs/curve.rs:23-30`, `nurbs/surface.rs:25-37` (the last also names `bvh` and
`sample`, but only for `project_pt` and `bounding_volume_hierarchy`, which stay). No optical type: kill
criterion N / R5 does not fire.

| phos-core item (`tools/src/geometry/`) | Fate | Lands in `rumi-nurbs/src/` |
| -- | -- | -- |
| `b_spline.rs`: `num_control_pts`, `degree`, `KNOT_TOLERANCE`, `span_index` (A2.1), `values` (A2.2), `derivatives` (A2.3), `value`, `derivative` | moves | `basis.rs` (crate-private, below) |
| `b_spline.rs`: `multiplicity`, `span_multiplicity`, `continuity` | stays: used only by knot insertion | none |
| `b_spline/curve.rs`: `curve_point` (A3.1), `curve_derivative` (A3.2), `curve_derivative_control_pts` (A3.3) | moves, becomes private helpers | `curve.rs` |
| `b_spline/surface.rs`: `surface_point` (A3.5), `surface_derivative` (A3.6), `surface_derivative_control_pts`, `setup::bspline_surface` (test fixture) | moves, private helpers and test fixture | `surface.rs` |
| `nurbs/curve.rs`: `Curve2D`, `Curve3D` (`new`, `degree`, `evaluate`, `derivatives`), `curve_point` (A4.1), `curve2d_derivative`, `curve3d_derivative`, `curve_derivative` (A4.2) | moves | `curve.rs` |
| `nurbs/curve.rs`: `evaluate_pts`, `control_point` | dropped: a caller maps over points; control points are read through `control_points()` | none |
| `nurbs/curve.rs`: `insert_knot` (method and A5.1), `curve_point_corner_cut` | stays (plan Non-goals: knot insertion, moves at E3-10) | none |
| `nurbs/surface.rs`: `surface_point`, `surface_point_homogeneous`, `surface_derivative_homogeneous`, `surface_derivative` (A4.3, A4.4) | moves, reshaped onto `Surface` | `surface.rs` |
| `nurbs/surface.rs`: `insert_knot_u`, `insert_knot_v` | stays (as `insert_knot`) | none |
| `nurbs/surface.rs`: `project_pt`, `bounding_volume_hierarchy`; `nurbs.rs` (`SurfacePoint`, `tri_intercept`, serde derives); `bvh`, `sample`, `spade`, `interpolation::delaunay` | stays (Non-goals) | none |

Consequence for phos-core: it cannot delete `b_spline.rs`. Its retained knot insertion needs `span_index`,
`span_multiplicity`, `degree` and `values`, so the phos-core plan keeps those few functions until E3-10 moves knot
insertion. `rumi-nurbs::basis` is therefore `pub(crate)`: its signatures use bare `f64` slices, which ADR-0009
forbids in a public one. E3-10 makes it public with typed signatures when a second consumer needs it.

## Inputs and preconditions

Public types are `rumi-core` types. Added to `rumi-core::units` (item [#731]):

| Type | Meaning | Notes |
| -- | -- | -- |
| `Param` | a curve or surface parameter, dimensionless, in the knot range (`CONVENTIONS.md:46`: not normalised) | `quantity!` shape: `new`, `value` |
| `Point2` | `{ x, y: Length }`, mm, as `Point3` | 2D curves are pcurves (trims) |
| `Vector2`, `Vector3` | `{ x, y, (z): Length }`: a position vector, or a derivative whose components are mm per `Param^k` for the order `k` the call fixed | the one place a unit is by contract, not by type (see Decisions) |
| weights | `Ratio` (existing, dimensionless) | no new weight type |

- `degree`: `usize`, at least 1 (degree, not order: `CONVENTIONS.md:47`). The B-spline degree was inferred from the
  knot count in phos-core (`degree(num_knots, num_points)`); here it is an argument and checked.
- Knots: finite, non-decreasing, `knots.len() == control_points.len() + degree + 1`, `control_points.len() >= degree + 1`,
  and `knots[degree] < knots[n + 1]` (a non-empty domain). Clamped ends are not required: the domain is
  `[knots[degree], knots[n + 1]]` (`CONVENTIONS.md:46`).
- Weights: `None` is a B-spline (explicit flag, `CONVENTIONS.md:48`, `is_rational() == false`); `Some(w)` has one
  finite weight, strictly greater than 0, per control point (a surface: the same net shape).
- Control points: finite; a surface net is `control_points[i][j]`, `i` along `u`, `j` along `v`
  (phos-core's `b_spline/surface.rs:12-15` row-major order), rectangular.
- Evaluation parameter: within the domain, widened by `KNOT_ROUND_OFF` at each end (below); a parameter beyond
  that, or NaN, is `Error::OutOfDomain`.
- Derivative order: 0, 1 or 2. Higher is `rumi_core::Error::NotImplemented` (the oracle tests stop at 2). phos-core
  allows any order; that is not carried over until a consumer and an oracle exist.
- Debug-build `rumi-validate` hook: none. Evaluation mutates nothing (plan Non-goals).

## Outputs and postconditions

- `evaluate(u) -> Result<Point2 | Point3, Error>` (surface: `evaluate(u, v) -> Result<Point3, Error>`).
- `derivatives(u, order) -> Result<Vec<Vector2 | Vector3>, Error>`: `out[k]` is the `k`th derivative, `0 <= k <= order`;
  `out[0]` is the position as a vector. Rational curves use A4.2, B-splines A3.2.
  When every control point of a curve has the same value `c` in a coordinate, `out[0]` has `c` in that coordinate
  exactly at every parameter, and every derivative 0 there (CR [#3375]). With positive weights each point is a
  convex combination of the control points (P4.2, P4.3), so `c` is the exact value; A4.1 and A4.2 in f64 round it off
  by an ulp or two (a z = 10 circle: 882 of 1,000 parameters off in position or a derivative), which takes a planar
  face's edge samples off the face's plane. A coordinate is constant along a curve exactly when all its control points
  share it, so the rule removes rounding only: it reads the curve's own control points at each call and keeps no
  state, and knot insertion or degree elevation cannot make it fire on a curve not in the plane. It holds for the
  axis-aligned planes `x = c`, `y = c` and `z = c` (a tilted plane has no exact f64 points), for curves only (a
  surface's control net is not covered).
- `partials(u, v, order) -> Result<Vec<Vector3>, Error>`: the prefix of `[S, S_u, S_v, S_uu, S_uv, S_vv]` for the order
  (1, 3 or 6 entries; `CONVENTIONS.md:50`). phos-core's `out[k][l]` (`k` times in `u`, `l` in `v`) maps
  `S_u = out[1][0]`, `S_v = out[0][1]`, `S_uu = out[2][0]`, `S_uv = out[1][1]`, `S_vv = out[0][2]`.
- `Error` (`thiserror`, `#[non_exhaustive]`): `Degree`, `Knots` (length, order, domain, non-finite), `ControlPoints`
  (count, shape, non-finite), `Weights` (count, not positive, not finite), `OutOfDomain { param, first, last }`.
  Each carries the offending value. `From<Error> for rumi_core::Error` gives `Failed { what: "nurbs", detail }`; no new core
  variant. phos-core's `Box<dyn Error>`/`InvalidInput` and its `log::error!` in `InvalidInput::new` are not carried over.
- Invariant guaranteed: a value `Curve*`/`Surface` that exists passes every precondition above (fields private,
  built only through `new`), so evaluation errors only on the parameter.

## Algorithm

Moved unchanged: the numerics of A2.1-A2.3, A3.1-A3.6, A4.1-A4.4. The deltas, each a deliberate change:

1. `span_index`: the lopsided end check and round-off band stay as phos-core's `span_index` has them
   (`b_spline.rs:36-70`; the band is `KNOT_TOLERANCE * max(|first|, |last|, last - first)`), now `KNOT_ROUND_OFF`.
   The last knot belongs to the last span. Degenerate: NaN or outside the band is an error, never a span.
2. `relative_eq!(x, 0.0)` in the basis (`b_spline.rs:315-415`) is `|x| <= f64::EPSILON`; it becomes
   `|x| <= BASIS_ZERO`, the same value, so behaviour is unchanged. The degenerate case is a zero knot span
   (repeated knots), where the divide-by-zero is skipped (A2.2's `0/0 := 0`).
3. `relative_eq!(knot, knot_pt)` at `b_spline.rs:67` (end-knot test) uses `KNOT_ROUND_OFF` scaled as in step 1.
4. `rayon` parallel sums become sequential iterator sums (at most `degree + 1` terms). The result is deterministic;
   it may differ from phos-core in the last bit where rayon's reduction tree summed in another order.
5. `num_integer::binomial(n, k)` (A4.2, A4.4; `k <= order <= 2`) becomes a private `binomial` over `usize`, exact for
   the values used. Order is capped at 2, so `k <= 2` and `n <= 2`; no overflow case exists.
6. Generic `T: Send + Sync + Mul + Add + Sum` helpers keep their shape minus `Send + Sync`; the curve/surface
   types convert to homogeneous coordinates `(w x, w y, w z, w)` internally with a private `[f64; N]`-backed type,
   not nalgebra: `rumi-nurbs` depends on `rumi-core` and `thiserror` only (no `nalgebra`, so nalgebra 0.32
   (phos-core) vs 0.33 (rumi) never meets).
7. Dropped from the moved code: `log` calls, commented-out code, the `simple_logger` test setup, and the broken
   rustdoc link `crate::geometry::b_spline::basis.rs`. The code must pass edition 2024, clippy `--all-targets -D warnings`
   and rustdoc `-D warnings` (`scripts/check.sh:41-44`).

Dropped dependencies: `rayon`, `itertools` (one `.join` in an error text), `approx` (inline epsilons), `num-integer`,
`nalgebra`, `log`, `simple_logger`. Added: none at runtime. Dev-dependency: `truck-geometry` 0.5.0 (below), and
`proptest` (already in `[workspace.dependencies]`).

## Tolerances (item [#732], `rumi-core::tolerance`)

`ParamTol` is added (`CONVENTIONS.md:41`): dimensionless, in the parameter space of a specific curve or surface, never
compared to a distance; accessor `param() -> Param`, as `RelTol::ratio` returns a `Ratio`.

| Constant | Kind | Value | Role and justification |
| -- | -- | -- | -- |
| `KNOT_ROUND_OFF` | `ParamTol` | 1e-12 | An evaluation parameter within this fraction of the knot scale, `max(\|first\|, \|last\|, last - first)` of the span range, outside `[first, last]` is round-off, taken as the end knot; farther is an error. 1e-12 (fraction of the knot scale). |
| `BASIS_ZERO` | `ParamTol` | `f64::EPSILON` (about 2.2e-16) | A basis value at or below this is zero in A2.2/A2.3's `saved` update. It replaces `relative_eq!(x, 0.0)`, which compares to `f64::EPSILON`; same value, so no behaviour change. Basis values are in [0, 1], so absolute equals relative. |
| `NURBS_ORACLE` | `RelTol` | 1e-9 | Oracle comparison for truck, closed-form and book-example values: `abs(a - b) <= NURBS_ORACLE * max(1, abs(b))`. Both sides are f64 evaluations of the same function by different algorithms: rational second derivatives carry error about `cond * 1e-16`, with weights in [0.5, 2] and coordinates in [-10, 10] giving `cond` up to about 1e3 (see Test plan), so about 1e-13; 1e-9 is four decades above that. A wrong term in a derivative changes a value by order 1e-2 or more, five decades above. Also the epsilon of phos-core's `convex_unit_hemisphere_ders` (1e-9), unchanged. If the proptest finds a case between 1e-13 and 1e-9, widen nothing: file a CR. |
| `NURBS_FD_STEP` | `ParamTol` | 1e-6 | Step of the central difference that stands in for truck-geometry 0.5's `uuder` and `vvder` in `surfaces_match_truck` (wrong at degree 3 in the differentiated direction, rational or not; CR [#760], `11-quirks.md`, [#766]). Spans are at least 0.05, so a step never reaches a knot from a span centre. `f'''` reaches about 2.5e7 on a 0.05 span with weights in [0.5, 2] (CR [#763]; 1e4 was a wrong estimate) and `f'` about 1e3, so truncation `h^2/6 * f'''` is about 4e-6 and round-off `eps * f' / h` about 2e-7, both under `NURBS_FD_ORACLE`; at 1e-5 truncation was about 4e-4. At the ends of the knot range the three-point one-sided form is used, so no point leaves the range. |
| `NURBS_FD_ORACLE` | `RelTol` | 1e-5 | Bound for that difference: `abs(a - b) <= NURBS_FD_ORACLE * max(1, abs(b))`. The difference's own error is about 4e-6 at worst, so this clears it; a wrong term in a second partial is order 1e-2 or more. Looser than `NURBS_ORACLE` because a difference is not exact. |
| `ROUNDED_3DP` | `RelTol` | 1e-3 | geomdl values rounded to 3 decimals: error up to 5e-4 per component; twice that. Same `max(1, abs(b))` scaling, so a coordinate of 50 is allowed 5e-2 where phos-core allowed an absolute 1e-3; the truck proptest covers the same curves and surfaces at `NURBS_ORACLE`. A test whose data turns out to have more digits uses `NURBS_ORACLE` instead. |
| `ROUNDED_4DP` | `RelTol` | 1e-4 | The same for values rounded to 4 decimals (`geomdl_compare_curve_pt` uses 1e-4). |

The comparison helper, `fn close(a, b, tol: RelTol) -> bool`, lives in `rumi-nurbs`'s test support, not in `tolerance.rs`.

## Conventions touched

`CONVENTIONS.md:46-50` (knot-range domain, degree not order, positive weights, explicit rational flag, partials order);
`:41-42` (`ParamTol`); units mm and rad internally (`CONVENTIONS.md`, Units); right-handed frames.
No new convention: no ADR.

## Complexity and performance budget

Per evaluation `O(p^2)` for the basis plus `O(p)` for the sum (curve), `O(p q + p^2 + q^2)` (surface), times `O(order)`
for derivatives, no allocation beyond small `Vec`s (basis columns). Budget on the sample assembly: none; `rumi-nurbs`
is not on it yet. A caller parallelises over points (Non-goals). No benchmark is claimed.

## Test plan

Every moved test keeps its oracle and compares with a named constant. Test data and expected values move verbatim.
Kinds per `workflow.md`, Oracles. `fixture` = recorded values; the source is stated where the test names it.

| Moved test (phos-core, file) | Oracle | Constant |
| -- | -- | -- |
| `a_parameter_outside_the_knots_is_an_error`, `a_parameter_a_round_off_step_past_either_end_is_on_that_end` (`b_spline.rs`) | `spec` (this section, Inputs) | `KNOT_ROUND_OFF` |
| `num_control_pts_ex2_3`, `span_index_ex2_3`, `basis_fn_gen_ex2_3`, `basis_derivative_gen_ex2_4`, `one_basis_fn_ex2_5`, `one_derivative_ex2_4` (`b_spline.rs`) | `paper` Piegl and Tiller Ex. 2.3, 2.4, 2.5 | `NURBS_ORACLE` |
| `derivative_eval`, `derivative_all_orders_eval` (`b_spline.rs`) | `fixture` phos-core `e7b5cc4` table (source not stated in the test) | `NURBS_ORACLE` |
| `prop3_3`, `curve_2d_ex2_3`, `curve_3d_ex2_3`, `curve_derivative_2d_ex2_3`, `curve_derivative_2d_fig3_14_a`, `control_pt_derivatives_eq3_9` (`b_spline/curve.rs`) | `paper` Prop. 3.3, Ex. 2.3, Fig. 3.14, Eq. 3.9 | `NURBS_ORACLE` |
| `derivative_eval` (`b_spline/curve.rs`, `b_spline/surface.rs`) | `fixture` phos-core `e7b5cc4` table, geomdl-sourced for the surface (`setup::bspline_surface` says so) | `NURBS_ORACLE`; `ROUNDED_3DP` where phos-core used 1e-3 |
| `surface_ex3_4`, `surface_ex3_4_complex`, `surface_eval` (`b_spline/surface.rs`) | `paper` Ex. 3.4; `surface_eval`: `reference` geomdl (MIT), 3 dp | `NURBS_ORACLE`; `ROUNDED_3DP` |
| `curve_eval_ex4_1`, `curve2d_derivative_ex4_2` (`nurbs/curve.rs`) | `paper` Ex. 4.1, 4.2 | `NURBS_ORACLE` |
| `geomdl_compare_curve_pt`, `geomdl_compare_2d_derivative` (`nurbs/curve.rs`) | `reference` geomdl (MIT), values rounded | `ROUNDED_4DP` (phos-core: 1e-4) |
| `surface_eval_ex4_3`, `python_surface_ders` (`nurbs/surface.rs`) | `paper` Ex. 4.3; `reference` geomdl, 3 dp | `NURBS_ORACLE`; `ROUNDED_3DP` |
| `convex_unit_hemisphere_ders` (`nurbs/surface.rs`) | `fixture` phos-core table for a unit hemisphere (normalised tangents; the point is on the unit sphere, so `closed-form` for the radius) | `NURBS_ORACLE` (phos-core: 1e-9) |

Not moved (their code stays): `insert_knot_ex5_1`, `insert_knot_ex5_2`, `bspline_curve2d_knot_insert`, `curve_cut`
(ignored there), `bspline_insert_knot_u_dir`, `bspline_insert_knot_v_dir`, `project_pt_is_unsupported`.
The `.rs` test names are also the names in `rumi-nurbs` unless a collision with the new tests forces a prefix.

New tests (the plan's acceptance tests O3 and O4, `crates/rumi-nurbs/tests/oracle.rs`, first line `oracle: reference truck-geometry 0.5 NurbsCurve/NurbsSurface; closed-form circle and cylinder`):

- `curves_match_truck`: proptest-generated curves, 2D and 3D, degree 1-3, 4 to 8 control points, coordinates in
  [-10, 10], weights in [0.5, 2.0], clamped knots `0 .. L` with a strictly increasing interior (generated as sorted
  distinct values), `L` in [1, 10]. Parameters: both ends and the midpoint of every distinct knot span (never an
  interior knot, where the second derivative of degree-1 and degree-2 curves is discontinuous and truck and rumi may
  pick different sides). Compares `evaluate`, `derivatives(.., 2)` with truck's `subs`, `der`, `der2`, under `NURBS_ORACLE`.
- `circle_is_exact`: the unit circle as the rational quadratic of The NURBS Book §7.3 (nine control points, weights
  `1` and `sqrt(2)/2`, knots `0,0,0,.25,.25,.5,.5,.75,.75,1,1,1`); every point at radius 1 under `NURBS_ORACLE`, and `C'` perpendicular to `C`.
- `surfaces_match_truck`: the same generators for nets of 3x3 to 5x5, degrees 1-3 each way; the six partials against
  `subs`, `uder`, `vder`, `uuder`, `uvder`, `vvder`, at the span centres and the four corners. `S`, `S_u`, `S_v`,
  `S_uv` are compared directly at `NURBS_ORACLE`. `S_uu` and `S_vv` are compared at `NURBS_FD_ORACLE` with a central
  difference (`NURBS_FD_STEP`) of truck's `uder` and `vder`, because truck's `uuder` and `vvder` are wrong at
  degree 3 in the differentiated direction, rational or not (CR [#760], accepted on [#761]; `11-quirks.md`, [#766]).
- `truck_second_partials_by_difference_match_closed_form`: CR [#760]'s minimal input (degrees (3, 1), one nonzero
  corner control point z = -3.3164, all weights 0.5, so z = -3.3164 u^3 v); the difference at (0.9, 1) and (1, 1)
  matches `S_uu = 6 * -3.3164 * u` under `NURBS_FD_ORACLE`. Oracle: `closed-form`. Not ignored.
- `fd_second_partial_matches_on_a_narrow_rational_span` ([#771], [#773]): CR [#763]'s shrunk case, degrees (1, 2), v knots
  `[0, 0, 0, 0.05, 1, 1, 1]`; the difference at `NURBS_FD_STEP` matches truck's `vvder` (correct at degree 2) under
  `NURBS_FD_ORACLE`. Oracle: `reference`. Not ignored.
- `cylinder_is_exact`: the circle swept along a line (a 9 x 2 net, degrees 2 and 1); every point at the radius from
  the axis, `S_v` parallel to the axis, under `NURBS_ORACLE`.
- Constructor tests (item [#733]): `curve_rejects_a_decreasing_knot_vector`, `curve_rejects_a_nonpositive_weight`,
  plus one per `Error` variant that has a reachable cause.
- Property: `basis_is_a_partition_of_unity` (item [#734]), over generated clamped knots and parameters.
- `a_coordinate_every_control_point_shares_is_the_curves_exactly` (`tests/shared_coordinate.rs`, CR [#3375]): full
  circles of radius 0.35 in z = 10, x = 146.01825 and y = 434.0098, position and two derivatives at 1,000 parameters,
  the plane's coordinate exact and both derivatives' 0 (oracle: the convex hull, P4.2 and P4.3); before the CR 882 of
  1,000 parameters are off on z = 10.

truck-geometry conversion for the oracle: truck's `NurbsCurve<Vector4>` holds homogeneous control points
`(w x, w y, w z, w)` (`src/nurbs/nurbscurve.rs`); the test builds them from rumi's points and weights, with
`KnotVec::from(Vec<f64>)` and `BSplineCurve::try_new(knot_vec, points)` (`bspcurve.rs:31`), `BSplineSurface::try_new`
(`bspsurface.rs:31`) and `NurbsCurve::new`/`NurbsSurface::new`. `der`/`der2` are on the `ParametricCurve` trait
(`truck-geotrait`), `uder`... on `NurbsSurface` (`nurbssurface.rs:231-261`). The implementing item records the
homogeneous-coordinate quirk in `agent_docs/knowledge/11-quirks.md`.

- Checkers run: none (nothing mutates, no `rumi-validate` checker applies to a NURBS).
- Corpus impact: none.

## truck-geometry check (scratch crate, 2026-10-15)

`cargo fetch` of `truck-geometry = "0.5.0"` in `/tmp` (a throwaway crate, not committed) locked 44 packages;
`cargo deny check licenses` with rumi's own `deny.toml` reports `licenses ok` (the scratch crate given
`license = "Apache-2.0"` so only its tree is judged). `cargo info`: `license = "Apache-2.0"`, repository
`ricosjp/truck`. Its tree adds, beyond what rumi has: `cgmath`, `approx` 0.4, `matext4cgmath`, `katexit`, `num-complex`,
`rustc-hash`, `thiserror` 1 (rumi uses 2: two majors in `Cargo.lock`, no ban rule in `deny.toml`), `rand` 0.8 and
`getrandom`/`ppv-lite86`/`zerocopy`, plus `serde`. As a dev-dependency none reaches a release build of `rumi-nurbs`
or any binary. Not run: `cargo deny check bans`/`advisories`, which `scripts/check.sh` does not run.

## Decisions for the user (the escalation, one bundle)

1. Approve this spec (Status: draft to approved).
2. Approve the O3 and O4 oracles: `reference` truck-geometry 0.5 `NurbsCurve` and `NurbsSurface`; `closed-form` circle and cylinder.
3. Approve `truck-geometry = "0.5.0"` as a dev-dependency of `rumi-nurbs` only (`[workspace.dependencies]`, with a `verified 2026-10-15` comment).
4. Approve the typing compromise in ADR-0009 terms: derivative vectors are `Vector2`/`Vector3` of `Length` with the
   unit by contract (mm per `Param^k`). The alternative, one type per order, is four more types for no consumer; a
   `[f64; 3]` is a bare-`f64` public signature, which ADR-0009 forbids.
5. Approve the cap at derivative order 2 (higher is `NotImplemented`) and knot insertion staying in phos-core until E3-10.
6. Note the consequence for phos-core's plan: no `pub use` swap; it wraps `rumi_nurbs::{Curve2D, Curve3D, Surface}`
   behind its nalgebra types, keeps `insert_knot`, `project_pt` and the few basis functions they use, and diffs from the SHA above.

## Out of scope

Knot insertion, degree elevation, splitting, inversion and projection (`project_pt`), sampling, `bvh`, `spade`,
`delaunay`, `SurfacePoint`, serde derives, parallel evaluation, derivative order above 2, any `rumi-brep` type,
the phos-core half of E3-01, a `rumi-validate` checker for NURBS.

[#730]: https://github.com/ELEOptics/rumi/issues/730
[#731]: https://github.com/ELEOptics/rumi/issues/731
[#732]: https://github.com/ELEOptics/rumi/issues/732
[#733]: https://github.com/ELEOptics/rumi/issues/733
[#734]: https://github.com/ELEOptics/rumi/issues/734
[#760]: https://github.com/ELEOptics/rumi/issues/760
[#763]: https://github.com/ELEOptics/rumi/issues/763
[#761]: https://github.com/ELEOptics/rumi/issues/761
[#766]: https://github.com/ELEOptics/rumi/issues/766
[#771]: https://github.com/ELEOptics/rumi/issues/771
[#773]: https://github.com/ELEOptics/rumi/issues/773
[#3375]: https://github.com/ELEOptics/rumi/issues/3375
