# Plan #2278: Analytic surfaces 2

Status: approved 2026-11-19
Branch: `plan/2278-analytic-surfaces-2` PR: #2298 Depends on: plan #2171 (done) Roadmap: `agent_docs/roadmap.md`, row AH
Course check: M1 — the spike runs all five kinds and M1 builds the curve-free trim on the cylinder (567 of the committed tier's 1247 analytic faces) through every consumer of `Curve2D`; M2 and M3 reuse it at the poles and delete code. Switch signal: the spike finds no `degree()` and `spans()` answer for the lifted kind that keeps both `bspline_class_follows_each_solid` and `sphere.step`'s `MASS_OCCT_REL` green; or, after one CR on the lifted kind, M1's suites or `no_mass_residual_rises` are still red; or the lifted kind needs code changes in more than two of the `Curve2D` consumers (`mass.rs`, `query.rs`, `rumi-validate`'s `brep/tolerance.rs` and `brep/trims.rs`, `rumi-mesh-surf`'s `face.rs`, `edges.rs` and `refine.rs`)

## Problem

Row AG (plan #2171) put the five analytic surfaces in their own parameters, but every trim on a periodic one is still a
cubic fitted to inverted samples (`pcurve::fit_from`, ADR-0042 "Part 1 as built"), and AG ran 37 items against 16, most
of them those fits (the 65-sample check, the pole-row guesses of #2216 and #2223, triplet face 5's spade refusal). Rows Y
to AA's case rules (torus fillet, apex cone, case A, case B) are still in `topology.rs` and `pcurve.rs`, deciding by
sampling what a closed-form inversion now knows. ADR-0042's part 2, on the user's `go` of 2026-11-16 (#2071), removes
both: a trim on an analytic surface is the inversion of its edge plus whole periods fixed by continuity round its loop,
and a loop closes by an integer test. R5 stands at 32 of 32 and must stay there; no solid's mass residual may rise.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A trim on an analytic face carries no fitted curve: on a cylinder, cone, sphere or torus its `(u, v)` is the closed-form inversion of its edge plus whole periods; on a plane it is the edge's exact image | given the committed fixtures that read (`fixtures/step/*.step`; the defect files live in `fixtures/step/defects/`) and the committed NIST tier (`fixtures/step/nist/*.stp`), read by `read` at the tolerance `fixtures.rs` reads each with; when the test walks every trim of every face whose surface has `Surface::analytic()`; then every non-`Singular` trim on a periodic kind is the lifted kind (`Curve2D::lifted()` is `Some`), a plane trim is a NURBS of its edge's degree and knots, and at 65 fractions `s = k/64` each trim's `(u, v)` equals the closed-form inversion of `edge(t(s))` plus a whole number of periods in each closed direction, the count changing only where the raw inversion crosses the period cut, within `KNOT_ROUND_OFF`; and each `Brep` passes `rumi_validate`'s full check; M1 for planes and cylinders, M2 for all five kinds | `spec` E3-06 as amended (the lifted kind), ADR-0042 part 2; `closed-form` the inversion in `rumi-nurbs` (AG's O1) | `crates/rumi-step/tests/curve_free.rs::plane_and_cylinder_trims_carry_no_fitted_curve` (M1), `::every_analytic_trim_carries_no_fitted_curve` (M2) |
| O2 | Each of the file's loops on an analytic face closes by the integer test, to -1, 0 or +1 turns; each built loop closes in `(u, v)`; the pole rows keep their `Singular` trims | given the same files; when the test reads each face's loops as the file bounds them (before seam synthesis) and as built; then each file loop's lifted shifts sum to -1, 0 or +1 turns per closed direction (a ±1 loop is the one a seam rule cuts, row AI's), each built loop's trims meet end to start in `(u, v)` within their `ParamTol` (`rumi-validate`'s `LoopClosure`, no new check), every `Singular` trim lies on a row of `Surface::poles()`, and the count of `Singular` trims per file equals the count at the plan's base head | `reference` AD's Verdict (every loop of 34 files closed to -1, 0 or +1; #1997's comment); `measurement` the `Singular` counts at the base head, recorded in the test with the head | `curve_free.rs::every_loop_closes_by_whole_turns` (M1), `::pole_trims_stay_on_known_rows` (M2) |
| O3 | No solid's mass residual rises | given every fixture solid that `fixtures.rs` compares with its `.mass.json`; when `rumi_brep::mass` runs on the solids read; then each residual (the largest of area, volume and centroid, `\|got - want\| / max(1, \|want\|)`, as `fixtures.rs` computes it) is at most its figure at the plan's base head, and Cooke solid 3's at most 3.562e-4 (AF, CR #2125) | `reference` OCCT `.mass.json` (`record_oracle`); `measurement` each solid's residual at the base head, recorded in the test with the head | `curve_free.rs::no_mass_residual_rises` |
| O4 | AD's surface-swap defect is still caught once the cylinder is a supported surface | given `fixtures/step/defects/surface_swap.step` (plan #1994's `seed.py` defect: `nist_ftc_11_asme1_rb`'s plane face #115 given its neighbour's cylinder #72); when `read` runs on it at `IMPORT_BOOLEAN`; then it is refused or flagged as spec E3-06 names (refuse or flag chosen by the spec item from the spike), with a typed error or report entry naming face #115 | `fixture` plan #1994's `seed.py` (the defect as AD's Verdict defined it, its O3 table) | `curve_free.rs::a_surface_swapped_face_is_caught_naming_it` |
| O5 | The case rules AD's Verdict lets go are gone from `topology.rs` and `pcurve.rs` | given spec E3-06 as amended, naming the rules that stay (the pole-row trims, the period cut's anchor `u0`, the seam rules, row AI's) and listing literally the functions and branches gone; when the demo greps `topology.rs` and `pcurve.rs` for that list; then none remains and every suite is green, the tests of removed functions removed under the ADR the user approved with the `tests-changed-approved` label (ADR-0011) | `spec` E3-06's list | the grep and the suites, in M3's demo (a measurement) |
| O6 | The corpus still matches 32 of 32 | given the 33 fetched NIST files; when `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture` runs at the plan's last head; then it prints 32 of 32 `Matched` by `read`, OCCT-refused 1, and the line stands in the roadmap's Facts with date, machine, head and Gmsh version | `reference` OCCT through Gmsh's `occ` kernel (ADR-0004), R5's oracle | the scoreboard print (a measurement, on its issue) |
| O7 | The specs and the ADR say what the code does | given specs E1-06 (the `Curve2D` row), E3-06 and E4-05 and ADR-0042's part 2; when the user reads them; then they describe the lifted trim, the plane's exact image, the integer test and the rules kept and gone as built, the user has approved the spec amendment on its issue (ADR-0012), and ADR-0042 stays `proposed` (row AI accepts it) with part 2 rewritten to what was built | `user` the approval on the spec issue | the spec issue's approval comment |

## Non-goals

- A full-turn face with no seam edge, the mesher's cut, `mass`'s cut term, `boss.step` meshing (#2064), the seamless cylinder and torus rules: row AI. The seam edge stays in this row (AF's kill option "parts 1 and 2 with seams"), so every built loop closes at 0 turns.
- Trims on a B-spline surface: they keep inversion and fit (ADR-0042 part 2).
- A lifted kind on a plane: a plane's pcurve is already exact (a segment, a conic's rational image) or becomes exact by the affine image of a B-spline edge's control points, a NURBS of the same degree and knots; lifting it would put a non-polynomial curve under mass's Gauss rule and `query.rs`'s polygon for no gain (critic finding 9).
- Part 3's gap rules: done in row AE (ADR-0045); `read` refuses on no gap size, and this row adds none.
- A new `rumi-core::tolerance` constant or `rumi-validate` check: the row's independence of plan #1772 (roadmap Order).
- Speeding `fit_from`'s 65-sample check (#2211's fix): with no fit on an analytic face the cost falls by itself; M3 re-measures it.
- The `(u, v)` scaling of spec E4-05 step 4 (#1178): unchanged by a lifted trim; AI's cut is where it bites.
- Exposing the in-house import to a tool: the user's, at the next interactive `/roadmap` (roadmap Order, finding 12).
- Cleanups of code that stays (#885, #886, #1975, #2092): outside the outcomes.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #1933 | absorb (reuse) | M2: pole membership at the vertex's tolerance against `Surface::poles()`' known rows, the spec's two wordings settled in the M1 spec item |
| #2201 | absorb | M1's spec item rewrites E3-06's analytic rows, the sphere's among them |
| #2226 | absorb (reuse) | M3: `invert_point` and `crossing` start off a pole row, on the B-spline path that keeps Newton |
| #2211 | absorb | M3's scoreboard item re-measures the corpus and mesh-surf fixture times with no analytic fit, on the issue |
| #2150 | supersede | `closure()` lives in `periodic_trims`' fitted branch, which M3's removal deletes |
| #1003, #1734, #1745, #1804 | related | the whole sphere's seam pcurve, the tube cut's mean, the implicit apex's off-circle rim, the debug loop-closure panic: each may go moot with the removal, which M3's demo checks; none is an outcome |
| #885, #886, #1975, #2092 | related | cleanups of code that stays |
| #2064, #2080, #2081, #1733, #1648, #1178 | related | row AI's |

## Constraints and assumptions

- Row base: `main` at `746581c`; R5 at 32 of 32 by `read` (row AG's Facts, head `c67d5cd`).
- A trim's pcurve is a `rumi_nurbs::Curve2D` (`crates/rumi-nurbs/src/lib.rs:223`, a private `Raw<2>`; public `new`,
  `spans`, `degree`, `domain`, `is_rational`, `evaluate`, `derivatives`), held in `rumi-brep`'s arena and read by
  `builder.rs` (`pcurve_edge_sample_gap`, closure widening), `mass.rs` (Gauss rule from `degree()`, `:772`; first
  derivatives, `:781`), `query.rs`, `rumi-validate`'s `brep/trims.rs`, `brep/tolerance.rs` and `brep/topology.rs`, and
  `rumi-mesh-surf`'s `face.rs` (`evaluate` only, `:149`), `edges.rs`, `refine.rs` and `lib.rs`. A lifted kind inside
  `Curve2D` keeps every consumer compiling, as AG's kinds inside `Surface` did. That they stay green is the spike's
  question, not assumed.
- `degree()` is read as a fact about the solid, not only the curve: `tests/common/mod.rs:82-83`'s `bspline_class` is
  "some pcurve has degree above 1", `corpus.rs:591` asserts `("sphere", false)`, and `corpus.rs:275` picks each
  solid's mass bound (1e-10 or 1e-2) from that class. A lifted trim that reports degree 1 or less would move
  all-analytic NIST solids to the 1e-10 bound (AD measured 4.5e-8 at best); one above 1 makes `sphere.step` B-spline
  class. #2189's `keep` was this wall. The spike reports each candidate answer against both (critic finding 2).
- The lifted kind holds the edge's `Curve3D`, its sub-domain and sense, the surface's `Analytic` kind (frame and radii,
  no box), the whole-period counts and the unwrap anchors that make `evaluate(s)` a pure function across the cut. It
  holds no `Surface`, so the face's box can be set from the lifted loops after they are built, in one pass (critic
  findings 4, 5, 12).
- A lifted trim is parametrised as E1-06's `PcurveOnEdge` map (`s` linear in the edge parameter), so the pcurve-to-edge
  distance at any `s` is the edge's distance to its surface: zero for an edge on its surface, the widening ADR-0045
  reports otherwise.
- `rumi-validate`'s `LoopClosure` (`brep/trims.rs:41-58`) compares each pcurve end with the next start with no period
  wrap; the seams stay in this row, so a built loop closes at 0 turns, and the integer test's ±1 is a property of the
  file's loop before seam synthesis (critic finding 3).
- `periodic_trims` (`topology.rs:2681-2961`) writes the trims on a cylinder, cone, sphere or torus; `plane_trims`
  (`:2521`) on a plane; `whole_sphere` (`:1339`) and the seam synthesisers through them or `pcurve::fit_from` (`:2337`).
  The sphere arm of `Quadric::patch` (`geometry.rs`) still builds the patch (#2189's `keep`, deferred to this row).
- `scripts/check-immutable.sh` fails on any removed `#[test]` or assertion line without the `tests-changed-approved`
  label (ADR-0011); `topology.rs:5035` asserts on `classify`, which O5 removes. So the tests O5's removal deletes are
  named by the spike and approved by the user on an ADR before M3 (critic finding 1).
- `read` on the surface swap at `746581c`: AD's run refused it `Unsupported` on cylinder #72 at its base, before AG made
  the cylinder a kind; what `read` does at `746581c` is the spike's first line.
- phos-core does not use `rumi_nurbs` (its `tools/src/geometry/nurbs` has its own `Curve2D`; checked 2026-11-19), so the
  lifted kind changes no consumer outside rumi.
- Rows of this shape ran about four times their planned items (roadmap Facts; AG 37 of 16); the kill row AH / R5 fires
  at four times this plan's planned count.

## Decisions

- ADR-0042 (`proposed`): part 2 is this row; M3 rewrites its part 2 to what was built; it stays `proposed` until row AI.
- ADR-0045: `read` refuses on no gap size; a lifted trim on an edge off its surface is a widening, as today.
- ADR-0011: no existing assertion, tolerance or expected value changes except the tests the new ADR below names, under
  the user's `tests-changed-approved` label. Any other existing test that goes red is a stop and a CR, never an edit.
- New ADR (`proposed`, the next free number; 0043 and 0044 are plan #1772's), M1: the tests AH removes or changes, from
  the spike's list (the inline tests of the case-rule functions O5 deletes; and, if no `degree()` answer keeps both,
  `bspline_class_follows_each_solid`'s sphere row, #2189's `test` option). The user decides it with the label; M3's
  removal and any test change run After it.
- ADR-0012: the spec amendment is approved by the user on its issue before the code that rests on it.
- ADR-0009: `Curve2D::lifted` takes `Curve3D`, `Analytic`, `Param` ranges and whole-period counts, no bare `f64`.

Core changes, approved with this plan:

- `agent_docs/specs/E1-06-onbrep-port.md`: the `Curve2D` row gains the lifted kind (what `spans`, `degree`, `domain`,
  `is_rational`, `evaluate` and `derivatives` answer, the unwrap anchors, the pole end).
- `agent_docs/specs/E3-06-step-reader.md`: "Pcurves" (no fit on an analytic face; the plane's exact image; the
  per-loop period and the integer test), the `SPHERICAL_SURFACE` row (`Surface::sphere`), "Poles, seams, the whole
  sphere" naming the rules that stay and listing literally those gone (the `Pole` rule at the vertex's tolerance,
  #1933), the surface swap's refusal or flag, and #2201's rows.
- `agent_docs/specs/E4-05-surface-mesher.md`: step 3 reads a lifted pcurve as any other; the knot-range clause for an
  analytic box.
- `agent_docs/adr/0042-import-topology-analytic-surfaces-measured-gaps.md`: part 2 rewritten, still `proposed`.
- The new ADR on AH's test changes (`agent_docs/adr/`).
- `rumi_nurbs::Curve2D`'s public API: additive (`lifted` constructor and accessor); no consumer outside rumi.

## Milestones

### M1: plane and cylinder trims carry no fitted curve, read end to end GitHub: `P2278 M1: Plane and cylinder trims`

Demo: the spike's table on its issue; `cargo test -p rumi-step --test curve_free -- --nocapture`, printing per file the
lifted trims on cylinders and the exact plane trims, each file loop's turn count, each solid's mass residual beside its
base figure, and the surface swap's refusal or flag naming face #115; the `rumi-nurbs`, `rumi-step`, `rumi-brep`,
`rumi-validate` and `rumi-mesh-surf` suites green with no existing test changed; O6's scoreboard at M1's head, 32 of 32
(the kill row read early).
Proves: O1 (plane, cylinder), O2 (turns, closure), O3, O4, O7 (the approval).

Docs exemption, as plan #2171's: a crate README or `11-quirks.md` beside an item's source file does not count against
its two files.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2279 | Spike, timeboxed to one session: in a scratch copy outside the tree (as AD's, AF's and AG's), a lifted `Curve2D` kind holding `Analytic`, `periodic_trims` lifting every trim on the four periodic kinds (the sphere on `Surface::sphere`), plane B-spline edges by their affine image, the period by continuity and the integer test per file loop; report: what `read` does on AD's surface swap at `746581c` and with lifted trims; each red of the `rumi-nurbs`, `rumi-step`, `rumi-brep`, `rumi-validate` and `rumi-mesh-surf` suites; each fixture solid's mass residual before and after (Cooke solid 3 and `triplet` named); for each candidate `degree()` and `spans()` answer, `bspline_class_follows_each_solid`, `sphere.step`'s residual and each NIST solid's class; which consumer file needed a change; per AD case rule the functions and branches no read reaches, and every existing test that calls one; the fetched scoreboard; as an issue comment | spike before the spec because AG's spike turned an existing assertion red that changed its plan (#2189) and this row's kill clause is a mass residual; considered writing the spec from ADR-0042 alone, which fixes the rules gone and the `degree()` answer before anything has run | none (an issue comment) | the comment's table (a measurement) |  |
| #2280 | Amend spec E1-06's `Curve2D` row, spec E3-06 (Pcurves, the plane's exact image, the sphere row, the rules kept and the literal list gone, the `Pole` rule at the vertex's tolerance (#1933), the integer test's error, the swap's refusal or flag, #2201's rows) and spec E4-05 (step 3, the analytic box) from the spike's numbers; the user approves on the issue | forced (ADR-0012: an approved spec is amended and approved before the code that rests on it; `CLAUDE.md` Core); one issue for the three because they describe one trim kind and one approval is asked, as plan #2171's | `agent_docs/specs/E1-06-onbrep-port.md`, `agent_docs/specs/E3-06-step-reader.md`, `agent_docs/specs/E4-05-surface-mesher.md` | the user's approval on the issue (O7) | #2279 |
| #2281 | ADR, `proposed`: the existing tests AH removes or changes, named from the spike (O5's deleted functions' inline tests, and #2189's sphere row if no `degree()` answer keeps it); the user decides it with the `tests-changed-approved` label | forced (ADR-0011: a removed test or assertion needs an ADR and the label; `check-immutable.sh:11-14`); considered keeping the tested functions with no production caller, which leaves rows Y to AA's code the row's exit says is gone | `agent_docs/adr/<next>-ah-test-changes.md` | the user's decision on its escalation | #2279 |
| #2282 | `Curve2D::new_lifted(edge, sub-domain, reversed, analytic, periods, anchors)`: `evaluate` is the kind's closed-form inversion of `edge(t(s))`, unwrapped by its anchors, plus the periods; `derivatives` by the chain rule; `degree` and `spans` as the spec fixes them; `lifted()` returns the parts; `PartialEq` kept | a kind inside `Curve2D` because every consumer then compiles and reads it through `evaluate`, as AG's kinds inside `Surface` did; considered `Trim.curve: Option<Curve2DId>` with the uv computed by each consumer, which breaks `rumi-brep`'s public `Trim` and edits seven consumer files | `crates/rumi-nurbs/src/lifted.rs` (new), `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/README.md` | `lifted::tests::{a_rim_on_a_cylinder_is_its_angle_and_height, derivatives_match_differences, a_trim_across_the_cut_stays_continuous}` (`closed-form`) | #2280 |
| #2283 | `fixtures/step/defects/surface_swap.py` writes `surface_swap.step` from `nist_ftc_11_asme1_rb.stp` with face #115's surface reference set to #72 (plan #1994's `seed.py`, its first defect) | a script over a committed file because the defect is a one-reference edit and `seed.py` already defines it; considered a hand-written STEP, which loses the tie to AD's run; `defects/` because O1 and O2 glob `fixtures/step/*.step` and must not read it (critic finding 6) | `fixtures/step/defects/surface_swap.py`, `fixtures/step/defects/surface_swap.step`, `fixtures/README.md` | `python3 fixtures/step/defects/surface_swap.py` run twice writes the same sha256 (a measurement) |  |
| #2316 | Spec E3-06's amended Error order names the second flipped-edge test at its real path, `rumi-step`'s `gap.rs::a_flipped_oriented_edge_is_flagged_by_its_loop_closure` (CR #2312) | forced (CR #2312, accepted by the user on #2315: the spec is Core and named the test in the wrong crate); considered leaving it to ADR-0047, which names it right but leaves the approved spec wrong | `agent_docs/specs/E3-06-step-reader.md` | `grep` of the test name in the spec shows `rumi-step` (a measurement) |  |
| #2284 | O1 to O4 acceptance tests for planes and cylinders, skipped; `no_mass_residual_rises`' figures measured at the base head `746581c`, recorded with it | forced (`workflow.md`, TDD: the first item writes them skipped); After the API item because the tests call `Curve2D::lifted()` (CR #2191's lesson in plan #2171) | `crates/rumi-step/tests/curve_free.rs` | `plane_and_cylinder_trims_carry_no_fitted_curve`, `every_loop_closes_by_whole_turns`, `no_mass_residual_rises`, `a_surface_swapped_face_is_caught_naming_it` (ignored, citing this item) | #2282, #2283 |
| #2318 | `Curve3D` exposes `knots()`, `control_points()` and `weights()` read-only, as `Curve3D::new` takes them (CR #2317) | forced (CR #2317: #2285's affine image needs the edge's control points, knots and weights, which `Raw<3>` keeps private); considered rebuilding each span's Bezier points from evaluations, which is not exact for rational curves and repeated knots | `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/README.md` | `curve3d_accessors_round_trip_through_new` |  |
| #2285 | A B-spline edge on a plane is its exact affine image (the control points projected, the same degree, knots and weights); a line and a conic keep their exact pcurves | in `fit`'s plane branch because it already takes a line and a conic exactly (`pcurve.rs:741-751`); considered the lifted kind on planes too, which trades exact polynomial pcurves for a non-polynomial one under mass's Gauss rule (critic finding 9) | `crates/rumi-step/src/pcurve.rs` | `pcurve::tests::a_bspline_edge_on_a_plane_is_its_exact_image` | #2280, #2318 |
| #2286 | `pcurve::lift`: a trim's lifted curve, its periods and anchors fixed so it starts where the previous trim ends; a file loop's turns summed per closed direction, a sum other than -1, 0 or +1 refused with the error spec E3-06 names | beside `fit` because every trim writer in `topology.rs` already calls `pcurve.rs`; considered computing the periods inside `Curve2D`, which cannot see the loop | `crates/rumi-step/src/pcurve.rs`, `crates/rumi-step/src/lib.rs` (the error, if the spec adds one) | `pcurve::tests::{a_loop_round_a_cylinder_turns_once, a_loop_that_winds_twice_is_refused}` | #2282 |
| #2331 | Spec E3-06's integer test rounds the turn sum in a direction with no pole: only a rounded sum outside -1, 0, +1 is `LoopNotClosed`, and the fractional remainder is the loop's closing joint, widened as Error order (c) and ADR-0045 say (CR #2327); the user approves on the issue | forced (CR #2327, accepted by the user on #2328: the approved spec refuses a loop closing within its declared uncertainty, which turns `a_closure_gap_within_the_declared_uncertainty_reads` and `read_healed_keeps_an_unbounded_loop_closure` red; ADR-0012); considered a tolerance of the summed trim tolerances over the radius in `lift_loop` only, which still contradicts the spec's `KNOT_ROUND_OFF` | `agent_docs/specs/E3-06-step-reader.md` | the user's approval on the issue |  |
| #2332 | `pcurve::lift_loop` rounds the turn sum and returns the closing remainder with the lifted curves, so `periodic_trims` widens the worst edge as the fitted path does (CR #2327) | forced (CR #2327); in `lift_loop` because it already sums the turns; considered widening inside `lift_loop`, which cannot see the shell's edges | `crates/rumi-step/src/pcurve.rs` | `pcurve::tests::a_loop_closing_within_its_tolerance_lifts` | #2331 |
| #2339 | ADR-0047 also names the second half of `topology.rs` `tests::read_healed_keeps_an_unbounded_loop_closure` (`BadParameter { id: 80, .. }` becomes `LoopNotClosed { .. }`), places its order-(a) changes in #2287, and moves the removal of `tests::a_cylinder_rim_on_an_angle_surface_lies_on_its_edge` from #2295 to #2287; spec E3-06's "Surface extent" keeps the periodic direction the fixed turn `(u0, u0 + tau)`, only the other direction growing to cover the lifted loops (CR #2337) | forced (CR #2337, accepted by the user on #2338: the cylinder lift turns these tests red, and ADR-0011 needs the ADR to name them before the edit); one item for both because they are docs of one accepted CR; considered amending only the ADR, which leaves the spec's box wider than `Surface::cylinder` accepts | `agent_docs/adr/0047-ah-test-changes.md`, `agent_docs/specs/E3-06-step-reader.md` | `grep` of the test name in the ADR and of `u0 + tau` in the spec (a measurement) |  |
| #2287 | The cylinder arm of `periodic_trims` builds lifted trims through `pcurve::lift`; the face's box is then set to cover its lifted loops in `v`, anchored at `u0`, `u` the fixed turn; under the label, ADR-0047's order-(a) expected errors (both `gap.rs` tests and the inline `read_healed_keeps_an_unbounded_loop_closure`) and the removal of `a_cylinder_rim_on_an_angle_surface_lies_on_its_edge` (CR #2337) | at the one writer of cylinder trims (`topology.rs:2681`) because every one is written there; considered lifting in `Solid::finish_face` after the fits, which fits first and replaces | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/tests/gap.rs`, `crates/rumi-mesh-surf/tests/gap.rs`, `crates/rumi-step/README.md`, `agent_docs/knowledge/11-quirks.md` | `topology::tests::a_cylinder_rim_is_lifted_not_fitted` | #2286, #2285, #2331, #2332, #2339 |
| #2288 | `read` refuses or flags the swapped face as spec E3-06 names, naming face #115 (the mechanism the spike found) | in the reader because the lifted loops are built there and no gap flags the swap (AD's Verdict, O3 table); considered the mesher's chord gate, which a caller that only reads never reaches | `crates/rumi-step/src/pcurve.rs`, `crates/rumi-step/src/topology.rs` | `topology::tests::the_swapped_plane_face_is_caught` | #2287 |
| #2348 | `crates/rumi-step/README.md` says circles at one height are `Error::Unsupported` naming the `ADVANCED_FACE`; a whole torus and a `VERTEX_LOOP` bound keep the surface's own id (CR #2347) | forced (CR #2347, a stale doc from #2288's worker: #2288 made the one-height refusal name the face); considered leaving the README to M3's rewrite, which does not touch the reader's errors | `crates/rumi-step/README.md` | `grep` of `ADVANCED_FACE` in the README (a measurement) | #2288 |
| #2365 | Every non-`Singular` trim on a cylinder face of the Cooke Triplet Barrel Demo is lifted: find the trim that still reaches the fitted path after #2287 and lift it at its writer (CR #2349) | forced (CR #2349, accepted by the user on #2350: O1's and O2's tests name the Cooke barrel when unskipped); at the writer that builds the trim because #2287 lifted at the one writer it knew; considered widening `curve_free.rs`'s walk to skip the face, which changes an acceptance test | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/pcurve.rs` | `topology::tests::a_cooke_barrel_cylinder_face_is_lifted` | |
| #2372 | ADR-0047 names one more changed expected value: `curve_free.rs` `BASE_RESIDUAL`'s `nist_ftc_07_asme1_rd#0` from `1.603e-6` to `1.605e-6`, in #2366, with its cause (CR #2369) | forced (CR #2369, accepted by the user on #2370: #2287 removed the old fitted rim pcurves' fit error, which sat nearer OCCT; ADR-0011 needs the ADR to name the figure before the edit); in ADR-0047 because it already names AH's test changes under the PR's label; considered a new ADR, a second record of one decision | `agent_docs/adr/0047-ah-test-changes.md` | `grep` of the row in the ADR (a measurement) |  |
| #2366 | `nist_ftc_07_asme1_rd#0`'s base figure in `curve_free.rs` `BASE_RESIDUAL` re-recorded at `1.605e-6`, re-measured at the head, as ADR-0047 names (CR #2349, re-scoped by CR #2369) | forced (CR #2369, accepted by the user on #2370: no source change brings the residual back under `1.603e-6` without the fit error #2287 removed); re-scoped rather than a new item because its old Behaviour is the one the CR shows cannot hold; After #2372 because the ADR names the edit first | `crates/rumi-step/tests/curve_free.rs` | `no_mass_residual_rises` passes on `nist_ftc_07_asme1_rd#0` | #2365, #2372 |
| #2378 | ADR-0047 names one more changed expected value: `curve_free.rs` `BASE_RESIDUAL`'s `Cooke Triplet Barrel Demo#3` from `1.234e-4` to `1.277e-4`, in #2368, with its cause (CR #2374) | forced (CR #2374, accepted by the user on #2375: #2365 removed the old fitted barrel rim pcurves' fit error, which sat nearer OCCT; ADR-0011 needs the ADR to name the figure before the edit); in ADR-0047 because it already names AH's test changes under the PR's label; considered a new ADR, a second record of one decision | `agent_docs/adr/0047-ah-test-changes.md` | `grep` of the row in the ADR (a measurement) | #2372 |
| #2368 | `Cooke Triplet Barrel Demo#3`'s base figure in `curve_free.rs` `BASE_RESIDUAL` re-recorded at `1.277e-4`, re-measured at the head, as ADR-0047 names (CR #2367, re-scoped by CR #2374) | forced (CR #2374, accepted by the user on #2375: the rise is the fitted barrel rims' fit error removed by #2365, a finer fit approaching the lift, quadrature converged); re-scoped rather than a new item because its old Behaviour is the one the CR shows cannot hold; After #2378 because the ADR names the edit first | `crates/rumi-step/tests/curve_free.rs`, `agent_docs/knowledge/11-quirks.md` | `no_mass_residual_rises` passes on `Cooke Triplet Barrel Demo#3` | #2366, #2378 |
| #2383 | ADR-0047 names every `curve_free.rs` `BASE_RESIDUAL` figure the head's residual rises above, `nist_ftc_10_asme1_rb#0` (`3.089e-6`) first, each with its new figure and its cause measured against `746581c` (CR #2381) | forced (CR #2381, accepted by the user on #2382: the figure is recorded to four digits and the lift moves residuals; ADR-0011 needs the ADR to name the figure before the edit); one pass over every entry because three CRs in a row (#2369, #2374, #2381) each found one solid; considered one more single-solid row, which leaves near ties such as `triplet#1` to a fourth CR | `agent_docs/adr/0047-ah-test-changes.md` | `grep` of `nist_ftc_10_asme1_rb#0` in the ADR (a measurement) | #2378 |
| #2384 | Each figure ADR-0047 names in #2383 re-recorded in `curve_free.rs` `BASE_RESIDUAL`, re-measured at the head (CR #2381) | forced (CR #2381, accepted by the user on #2382); After #2383 because the ADR names the edit first, and After #2368 because both edit `BASE_RESIDUAL`; considered folding it into #2289, which only unskips | `crates/rumi-step/tests/curve_free.rs` | `no_mass_residual_rises` passes with the skip removed locally | #2368, #2383 |
| #2289 | Unskip the M1 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-step/tests/curve_free.rs` | all green | #2279, #2280, #2281, #2282, #2283, #2316, #2318, #2284, #2285, #2286, #2287, #2288, #2331, #2332, #2339, #2348, #2365, #2366, #2368, #2372, #2378, #2383, #2384 |
| #2394 | The `Error::LoopNotClosed` rustdoc names both sources, the circle cursor and `lift_loop`'s integer test, each with its `gap` formula (CR #2389, review M1 round 1) | forced (CR #2389: the public API's doc says the circle cursor is the only source); docs only; considered leaving it to spec E3-06's amendment, which rustdoc readers never see | `crates/rumi-step/src/lib.rs` | `grep` of `lift_loop` in `lib.rs` (a measurement) |  |
| #2395 | `rumi-step`'s README and the `periodic_trims` doc describe `bspline_on_plane` and the lifted cylinder; the comments citing E3-06's old "Pcurves" step numbers cite its named paragraphs (CR #2390, review M1 round 1) | forced (CR #2390: the crate docs describe the fitted path #2285 and #2365 replaced); comments and Markdown only; considered leaving it to M3's rewrite, which touches only the rules it deletes | `crates/rumi-step/README.md`, `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/pcurve.rs` | `grep` of `bspline_on_plane` in the README and no old step citations (a measurement) |  |
| #2393 | `Lifted::check` accepts `s` past `[0, 1]` by `KNOT_ROUND_OFF`'s relative slack, as `basis::span_index` does, and clamps (review M1 round 1, finding 5) | the B-spline kind's slack because a consumer computing a span end with round-off should read both kinds alike; considered leaving the strict check, which fails such a consumer on the lifted kind only | `crates/rumi-nurbs/src/lifted.rs` | `lifted::tests::a_parameter_past_its_end_by_round_off_evaluates` |  |
| #2396 | A degree-1 polyline edge (more than two control points) on a plane takes `bspline_on_plane`, its exact affine image (review M1 round 1, finding 6) | widening `bspline_on_plane`'s guard because the image is exact at any degree; considered inverting every vertex in the segment branch, which builds the same curve twice | `crates/rumi-step/src/pcurve.rs` | `pcurve::tests::a_polyline_edge_on_a_plane_is_its_exact_image` | #2395 |
| #2401 | Spec E3-06 agrees with its amended "Pcurves" section: the one-height circle refusal names the `ADVANCED_FACE`; :49, :98 and :558 name both `LoopNotClosed` sources, the circle cursor and `lift_loop`'s integer test; the old numbered-step citations cite the named paragraphs (CR #2388, review M1 round 1) | forced (CR #2388, accepted by the user on #2398: the spec is Core and contradicts its own amended section); spec text only; considered folding it into M3's ADR-0042 rewrite, which leaves the spec stale for M2's workers | `agent_docs/specs/E3-06-step-reader.md` | the user's approval on the issue; `grep` of old step citations (a measurement) |  |
| #2406 | `rumi-step`'s README and the `bspline_on_plane` comment in `pcurve.rs` say a polyline of more than two points on a plane is its exact affine image too, as the guard decides since #2396 (CR #2404, review M1 round 2) | forced (CR #2404: #2395 edited both docs before #2396 widened the guard); comments and Markdown only; considered leaving it to M3's rewrite, which touches only the rules it deletes | `crates/rumi-step/README.md`, `crates/rumi-step/src/pcurve.rs` | `grep` of `polyline` in the README and the comment (a measurement) |  |
| #2405 | The `Error::LoopNotClosed` rustdoc names its one exception: on a seamless face's rims the integer test fails as `Unsupported` naming the surface (review M1 round 2, finding 3) | in the rustdoc because the mapping at `topology.rs:1249-1258` is the reader's intended error; considered changing the mapping to return `LoopNotClosed`, which changes an error a caller can see | `crates/rumi-step/src/lib.rs` | `grep` of `seamless face` in the rustdoc (a measurement) |  |

### M2: cone, torus and sphere, the poles kept as known rows GitHub: `P2278 M2: Cone, torus, sphere and poles`

Demo: the same command, now printing the four periodic kinds per file; `pole_trims_stay_on_known_rows`' counts against
the base; the suites green as in M1.
Proves: O1, O2.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2290 | `Curve2D::lifted` takes a pole end's `u` at construction; `pcurve::lift` passes the trim's own angle from its interior sample (a meridian's), not `invert`'s guess | from the constructor because `pcurve::lift` already has the neighbouring samples and `evaluate` then needs no pole case (critic finding 19); considered a pole case inside `evaluate`, which repeats the search on every call | `crates/rumi-nurbs/src/lifted.rs`, `crates/rumi-step/src/pcurve.rs` | `pcurve::tests::a_meridian_to_the_pole_keeps_its_angle` | #2289 |
| #2291 | O1 and O2 acceptance tests for the cone, torus and sphere, skipped; the `Singular` counts per file measured at the base head | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-step/tests/curve_free.rs` | `every_analytic_trim_carries_no_fitted_curve`, `pole_trims_stay_on_known_rows` (ignored) | #2290 |
| #2292 | The sphere arm of `Quadric::patch` builds `Surface::sphere`, its box snapped to the poles; `whole_sphere`'s seam lifted (#2189's deferral), under the `degree()` answer the spec fixed | at the constructor because every sphere face reaches its surface there, as AG's other arms; considered building the kind in `whole_sphere` only, which leaves case A's sphere patches on the patch | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/src/topology.rs` | `geometry::tests::sphere_reads_analytic`, `topology::tests::the_whole_sphere_seam_is_lifted` | #2290 |
| #2293 | The cone, torus and sphere arms of `periodic_trims` lift through `pcurve::lift`; `insert_pole_trims` takes the rows from `Surface::poles()` | through M1's `pcurve::lift` because its continuity rule is the same on every periodic kind; considered keeping the fit on the cone's apex generators, which leaves the pole-row Newton starts of #2216 and #2223 | `crates/rumi-step/src/topology.rs`, `agent_docs/knowledge/11-quirks.md` | `topology::tests::{an_apex_cone_rim_is_lifted, a_torus_fillet_lifts_across_its_tube_cut}` | #2292 |
| #1933 reuse | A vertex is on a pole row when it lies within its own tolerance of the known row, in `PoleRows::at` and `pcurve::Face::pole_at` alike (spec E3-06's `Pole` rule as amended) | one comparison at both sites because #1933's two tolerances disagree between 1e-6 and 1e-3 mm; considered `COINCIDENT` at both, which keeps a vertex 1e-5 mm off the row without its `Singular` trim | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/pcurve.rs` | `topology::tests::a_vertex_1e_5_mm_off_the_pole_row_gets_its_singular_trim` | #2293 |
| #2294 | Unskip the M2 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-step/tests/curve_free.rs` | all green | #2290, #2291, #2292, #2293, #1933 |

### M3: the case rules out, measured and written GitHub: `P2278 M3: Case rules out and measured`

Demo: the grep for E3-06's literal list over `topology.rs` and `pcurve.rs` empty; the suites green with only the ADR's
named tests removed, under the label; the scoreboard print (32 of 32) and its Facts line; #2211's times on its issue;
ADR-0042's part 2 as built.
Proves: O5, O6, O7. (O5 and O6 are measurements, so M3 writes no skipped acceptance test.)

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2295 | Remove what spec E3-06 lists as gone from `topology.rs` and `pcurve.rs` (the spike's list: `classify`'s sampled runs, the fitted branch of `periodic_trims` with its far-end retry, the apex and tube-cut rules, case A's pole sampling on an analytic face) and their inline tests, exactly the ADR's list | deleting what no read reaches because the spec lists it, the suites prove it and the ADR approves the tests; considered keeping the functions with no production caller, which the row's exit rules out ("gone from `topology.rs` and `pcurve.rs`") | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/pcurve.rs` | the existing suites green; `check-immutable.sh` green under the label | #2294, #2281 |
| #2226 reuse | `invert_point` and `crossing` start Newton off a pole row (`grid_guess_off_poles`), on the B-spline path that keeps Newton | the same fallback as #2224's because plain `grid_guess` can return a pole-row node; considered proving the sites unreachable, which the review could not | `crates/rumi-step/src/pcurve.rs` | `pcurve::tests::{invert_point_starts_off_a_pole_row, crossing_starts_off_a_pole_row}` | #2295 |
| #2296 | Re-run the scoreboard and put its line in the roadmap's Facts; time the corpus and `rumi-mesh-surf` fixtures against #2211's figures, on #2211 | forced (the row's exit: the scoreboard at the row's end in Facts); `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture` prints `32 of 32 matched` | `agent_docs/roadmap.md` | the print, on the issue (a measurement) | #2226 |
| #2297 | Rewrite ADR-0042's part 2 to what was built (the lifted kind, the plane's exact image, the integer test, the rules kept and gone, the spike's and the milestones' numbers); the ADR stays `proposed` | forced (the row's exit; `workflow.md`, Plans) | `agent_docs/adr/0042-import-topology-analytic-surfaces-measured-gaps.md` | read by the user with the PR (O7) | #2296 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| No `degree()` answer keeps both `bspline_class_follows_each_solid` (`sphere` not B-spline class) and the scoreboard's per-class mass bound (`corpus.rs:275`) | a red existing test, or NIST solids held to 1e-10: #2189's wall | the spike tries each answer; the test ADR pre-registers #2189's `test` option for the user; the course check's first switch signal |
| `mass.rs`'s Gauss rule (`:772`, from `degree()`) under-integrates a lifted pcurve, which is not polynomial; the sphere is held to 1e-10 and a short rule gave 2.3e-10 (`tolerance.rs:290`) | O3 red, the kill row | the spike measures every fixture solid before the spec; a rise after one CR is the course check's switch signal |
| A lifted trim leaves the analytic box (case B, a loop across the cut) and `evaluate` refuses | a file refused | the lifted kind holds no box; M1's cylinder item sets the box from the lifted loops; the spike runs the fetched tier first |
| The swap is neither refused nor flagged with lifted trims | O4 red | the spike's first line; the spec item chooses refuse or flag from it; a mechanism outside `rumi-step` is a CR |
| `topology.rs` (7067 lines) reads a fitted pcurve's knots somewhere beyond the trim writers | items grow | the spike runs every suite and names each red; a change past the planned files is a CR; the kill row at four times the planned items |
| Plan #1772 (row AB) touches a shared file | a merge conflict | none shared (roadmap Order); both append `11-quirks.md` |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-11-19 headless: planned row AH with no interview; outcomes, oracles and Non-goals from the row, its note in `roadmap-history.md` and ADR-0042 (row: Choose, add or reorder rows).
- 2026-11-19 headless: the curve-free trim is a lifted kind inside `rumi_nurbs::Curve2D`, as AG's kinds inside `Surface`, so the consumer files of the row note (`mass.rs`, `query.rs`, `tolerance.rs`, `face.rs`) are reached through the suites and the spike, not planned items; spec E1-06's `Curve2D` row added to the spec item (row: Choose, add or reorder rows).
- 2026-11-19 headless: issue buckets: #1933, #2201, #2211, #2226 absorbed; #2150 superseded; #1003, #1734, #1745, #1804, #885, #886, #1975, #2092, #2064, #2080, #2081, #1733, #1648, #1178 related (row: Choose, add or reorder rows).
- 2026-11-19 headless: plan critic (fable), 23 findings. Accepted: 1 (deleting tests fails `check-immutable.sh`: a test-change ADR item in M1, decided by the user with the label before M3's removal); 2 (`degree()` drives `bspline_class` and the corpus mass bound: spike output, a Risks row, the switch signal, #2189's `test` option pre-registered in the ADR); 3 (the integer test is on the file's loops; built loops close at 0 under `LoopClosure`); 4, 5, 12 (the lifted kind holds `Analytic`, not `Surface`, with unwrap anchors, sub-domain and sense; O1's period count may change at the cut); 6 (the defect file under `fixtures/step/defects/`); 7 (O1 asserts `rumi-validate`'s full check); 8 (the swap's fixture and catch moved to M1, refuse or flag chosen by the spec from the spike, today's behaviour the spike's first line); 9 (planes keep exact NURBS pcurves, a B-spline edge by its affine image; a new item); 10 (E3-06 lists the rules gone literally); 11 (the docs exemption stated; the fixture split from its test); 13 (the rumi-nurbs acceptance file folded into the lifted item's unit tests); 14 (phos-core checked: it does not use `rumi_nurbs`); 19 (the pole `u` passed at construction); 20, 21 (filler alternatives replaced); 23 (switch signal widened). None rejected; no contested Approach cell (row: Choose, add or reorder rows).
- 2026-11-19 headless: kept as one plan of 21 items over the 15-item guideline, because the row's exit is one set of outcomes and splitting the row is a roadmap change (row: Choose, add or reorder rows).
- 2026-11-19 headless: plan approved after the critique (row: Choose, add or reorder rows).
- 2026-11-20 #2299 (user): retry
- 2026-11-20 #2309 (user): retry, and also remove the 30 min timeout limit. Instead, use a 1 hr timer that just notifies me instead of canceling the run
- 2026-11-20 #2313 (user): approve
- 2026-11-20 #2314 (user): accept
- 2026-11-20 #2315 (user): accept
- 2026-11-20 CR #2312 (user, #2315): accept; its fix is #2316 in M1, After none, and #2289 runs After it. #2280 done (spec approved on #2313) and #2281 done (ADR-0047 accepted on #2314, its Status set accepted).
- 2026-11-20 headless: #2282's constructor is `Curve2D::new_lifted` so the accessor keeps spec E1-06's name `lifted()` (Rust allows one inherent item per name); the plan row renamed (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-20 headless: CR #2317 accepted (additive read-only `Curve3D` accessors; phos-core does not use `rumi_nurbs`); its item #2318 in M1, #2285 and #2289 run After it (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-21 #2328 (user): accept
- 2026-11-21 CR #2327 (user, #2328): accept; its fix is #2331 (spec E3-06's integer test, the user approving on the issue) and #2332 (`lift_loop` rounds and returns the remainder, After #2331) in M1; #2287 and #2289 run After both, #2287 unblocked.
- 2026-11-21 #2333 (user): approve
- 2026-11-21 #2338 (user): accept
- 2026-11-21 CR #2337 (user, #2338): accept; its fix is #2339 (ADR-0047 names the inline `read_healed_keeps_an_unbounded_loop_closure` change and places the order-(a) changes and the `a_cylinder_rim_on_an_angle_surface_lies_on_its_edge` removal in #2287; spec E3-06's box keeps `u` the fixed turn) in M1, #2287 and #2289 After it; the test edits themselves go in #2287, not a separate item before it, because they hold only once the lift lands (a separate item would leave them red), under the `tests-changed-approved` label on PR #2298.
- 2026-11-21 #2340 (user): labeled
- 2026-11-21 headless: stale-doc CR #2347 accepted (`crates/rumi-step/README.md`, not Core); its item #2348 in M1, After #2288, and #2289 runs After it (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-22 #2350 (user): accept
- 2026-11-22 CR #2349 (user, #2350): accept; its fix is #2365 (the Cooke Triplet Barrel Demo's last cylinder trims lifted) and #2366 (`nist_ftc_07_asme1_rd#0`'s residual fixed at the source, After #2365 since both edit `topology.rs` and `pcurve.rs`) in M1; #2289 runs After both, unblocked. This is the Course check's one CR on the lifted kind.
- 2026-11-22 headless: CR #2367 accepted (Cooke Triplet Barrel Demo#3's residual rose to 1.2760e-4 against 1.234e-4 with #2365's lift; no test changed); its item #2368 in M1, After #2366, and #2289 runs After it (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-22 #2370 (user): accept
- 2026-11-22 CR #2369 (user, #2370): accept; its fix is #2372 (ADR-0047 names `nist_ftc_07_asme1_rd#0`'s re-recorded base figure, `1.603e-6` to `1.605e-6`), and #2366 is re-scoped to that `BASE_RESIDUAL` edit in `curve_free.rs`, After #2372, unblocked; #2289 runs After #2372.
- 2026-11-23 #2375 (user): accept
- 2026-11-23 CR #2374 (user, #2375): accept; its fix is #2378 (ADR-0047 names `Cooke Triplet Barrel Demo#3`'s re-recorded base figure, `1.234e-4` to `1.277e-4`, After #2372), and #2368 is re-scoped to that `BASE_RESIDUAL` edit in `curve_free.rs` (with its `11-quirks.md` line), After #2378, unblocked; #2289 runs After #2378.
- 2026-11-23 #2382 (user): accept
- 2026-11-23 CR #2381 (user, #2382): accept; its fix is #2383 (ADR-0047 names every `BASE_RESIDUAL` figure the head rises above, `nist_ftc_10_asme1_rb#0` first, each cause measured against `746581c`, After #2378) and #2384 (those figures re-recorded in `curve_free.rs`, After #2368 and #2383) in M1; #2289 runs After both, unblocked.
- 2026-11-23 headless: review M1 round 1, 3 blocking (all stale docs): CR #2389 (`LoopNotClosed` rustdoc) and CR #2390 (README, `periodic_trims` doc, old step citations) accepted, docs not Core, their items #2394 and #2395 in M1; CR #2388 (spec E3-06, Core) to the user (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-23 headless: backlog #2393 into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-23 headless: backlog #2396 into M1, After #2395, which also edits `pcurve.rs` (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-23 #2398 (user): accept
- 2026-11-23 CR #2388 (user, #2398): accept; its fix is #2401 (spec E3-06's one-height refusal, both `LoopNotClosed` sources and the named-paragraph citations) in M1, After none.
- 2026-11-23 #2402 (user): approve
- 2026-11-23 headless: review M1 round 2, 2 blocking: stale-doc CR #2404 (README and `pcurve.rs` omit the polyline) accepted, not Core, its item #2406 in M1; CR #2403 (spec E3-06's seamless-face refusal id, Core) to the user (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-23 headless: backlog #2405 into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-23 #2407 (user): accept
