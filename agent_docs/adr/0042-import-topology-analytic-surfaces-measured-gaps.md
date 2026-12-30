# ADR-0042: The import takes topology from the file, keeps analytic surfaces in their own parameters, and measures gaps instead of refusing on them

Status: accepted 2026-12-06 (user, #2969: M2's demo of plan #2664)
Date: 2026-11-11

No plan yet: drafted at the user's request after a review of the roadmap's reader rows (Y, Z, AA, AC) on 2026-11-11.
Would supersede in part ADR-0003 (every trim a fitted pcurve over a NURBS patch), ADR-0027 (the builder's ceiling as
`read`'s refusal), and ADR-0037 and ADR-0041 (`read`'s declared ceiling). A spike ADR: it is accepted or dropped on
the spike's numbers, and nothing in it is built before then.

## Context

Four rows have extended the reader case by case: 1 of 32 NIST models matched after X, 15 after Z, 24 after AA, and
AC's bound is 26 under ADR-0041, against R5's 29 (the roadmap, rows X to AC and Facts). Each row ran about four times
its planned items (Facts: 66 against 16).

The refusals are of two kinds, and neither says the part is wrong.

- **Parameter-space cases.** The fillet torus, the apex cone, the seamless cylinder and torus, the sphere pole patch
  (case A) and the cylinder fillet split at `u = 0` (case B) are all seams, poles and period wraps. They exist
  because spec E3-06 ("Pcurves") reads no STEP pcurve and turns every analytic surface into a rational NURBS patch,
  whose knot parameter is not the angle. The reader then recognises circles and seams from four samples compared with
  the import tolerance (`classify` in `crates/rumi-step/src/topology.rs`), fits every other trim by Newton inversion
  and cubic interpolation (`crates/rumi-step/src/pcurve.rs`), and synthesises seam and `Singular` trims.
- **Gap gates.** `PcurveFit`, `LoopNotClosed` and `ToleranceAboveCeiling` refuse a file whose edges lie 1e-3 to
  5e-2 mm off their surfaces. Six of the eight refusals at AA's end are these, and `read_healed` matches all six.
  ADR-0041's spike measured that a looser ceiling changes nothing on a file that already reads.

The user's first answer on [#1770] was `unbounded`, provided `tests/gap.rs` and the corpus test did not break;
ADR-0041's `healed-apart` was the way to keep them. ADR-0041 records two objections to no ceiling: those two
immutable tests, and the refusal being the reader's only alarm for a wrong mapping (a pcurve a period off, the
wrong surface).

Constants are being added per file: `IMPORT_COOKE` is read by one fixture, and row AC asks for a band-split constant
for one NIST face ([#1947], [#1949]).

Measured for this ADR, 2026-11-11, at `bfcd262`: a census by entity reference (each `ADVANCED_FACE`'s surface, each
`EDGE_CURVE`'s curve) of the 8 committed NIST files and the Cooke. The fetched tier was not on the machine.

| Files | Faces | On a plane, cylinder, cone, sphere or torus | B-spline | Edges | `LINE` or `CIRCLE` | `ELLIPSE` | B-spline |
| -- | -- | -- | -- | -- | -- | -- | -- |
| 8 NIST (`fixtures/step/nist`) | 1278 | 1248 (97.7%) | 30 | 3066 | 2919 (95.2%) | 84 | 63 |
| The Cooke | 26 | 18 | 8 | 22 | 16 | 0 | 6 |

Of the 1248 analytic NIST faces, 758 are on a periodic surface (567 cylinder, 78 torus, 76 cone, 37 sphere).

## Decision

Three parts. Each can be taken alone (Options).

1. **Analytic surfaces stay analytic.** Built (plan [#2171], row AG; "Part 1 as built" below): a plane, cylinder,
   cone, sphere or torus is a kind inside `rumi_nurbs::Surface`, evaluated, differentiated and inverted in closed
   form in its own parameters (angle in radians, the other parameter a length or an angle), over a box. Poles and
   the cone's apex are known rows, not found by sampling. A NURBS is the other kind. The sphere is a kind, but
   `read` gives it its patch until row AH.
2. **A trim on an analytic surface carries no fitted curve, with one exception.** Built (plan #2278, row AH;
   "Part 2 as built" below). On a cylinder, cone, sphere or torus a trim is the lifted kind of `rumi_nurbs::Curve2D`:
   it holds its edge, and its `(u, v)` at `s` is the closed-form inversion of the edge's point, plus a whole number of
   periods fixed once per trim by continuity around its loop. On a plane it is the edge's exact image, a NURBS of the
   edge's own degree and knots. A loop of the file on a periodic surface closes by an integer test, not a distance:
   its lifted shifts sum to -1, 0 or +1 turns, and the fractional remainder is the open joints' arcs, widened as ADR-0045
   says. Trims on a NURBS surface keep inversion and fit. The exception, which this part promised to remove and does
   not: `closed_seam_trims` still fits a cone, sphere or torus face with a loop of two whole rims, at least one of
   them off-circle, and synthesised seams.
3. **Gaps are measured, not gated.** `read` takes vertex and edge identity from the file (shared `VERTEX_POINT` and
   `EDGE_CURVE` instances) and does not refuse on the size of a geometric gap. Every entity's edge-to-surface,
   vertex-to-edge and loop-closure distance goes into the report ADR-0041 built, and the tolerance argument becomes
   the threshold above which an entity is flagged. The consumer decides: `rumi-mesh-surf` refuses a face whose gap
   exceeds the chord the caller chose for the analysis, and names the entity. `read_healed` stays for what needs a
   distance, sewing edges the file does not share (spec E3-10), and the builder's ceiling stays for programmatic
   callers.

The alarm for a wrong mapping moves from `read`'s refusal to three places: part 2's integer test, the mesher's
chord gate, and the corpus comparison with OCCT. Two limits, from the roadmap review of 2026-11-11: a loop closed
in 3D unwraps to a whole number of turns by construction, so the integer test catches a wrong turn count and
nothing else; and a pcurve one period off, ADR-0041's example, lies on the same 3D points, so no gap flags it. Under
part 2 that defect cannot arise, because the period is recomputed and no file carries a pcurve.

This does not remove tolerances. Round-off floors, oracle comparisons and the caller's mesh chord stay. It removes
the import constants fitted to fixtures.

Which case rules it reaches: the analytic ones (torus fillet, apex cone, seamless cylinder and torus, cases A and
B) through parts 1 and 2, and cases C and E through part 3. Cases D, F and G are B-spline faces, which this ADR
does not change, so row AC's work stands either way.

## Part 1 as built

Plan [#2171] (row AG), milestones M1 and M2. This ADR stays `proposed` (row AI accepts it). Plan #2171 builds neither
part 2 nor part 3.

- **The kinds.** `Surface` holds an optional `Analytic` (`crates/rumi-nurbs/src/own.rs`): `Plane`, `Cylinder`,
  `Cone`, `Sphere`, `Torus`, each with an orthonormal `Frame` and its radii (a cone also its half angle; radius 0
  puts the apex at the frame's origin, `v = 0`). The constructors are `Surface::{plane, cylinder, cone, sphere,
  torus}`; `Surface::analytic()` names the kind. Every `Surface::new` caller and every existing test compiles
  unchanged, because the kind sits inside `Surface` and `Surface` keeps `PartialEq`. The public change is additive,
  and phos-core names no rumi geometry crate, so there is no paired PR.
- **The box.** A kind is stored over a box, the face's parameter range. A parameter within `KNOT_ROUND_OFF` of a box
  end evaluates as that end, as `span_index` does for a patch (CR [#2195]); farther outside, `evaluate` refuses as a
  patch does.
- **The patch's answers.** A kind keeps the patch it replaces, so `domains`, `spans`, `degrees` and `is_rational`
  answer as that patch: the same box, the quarter-turn breaks, degree 2 in an angle direction, a plane `(1, 1)` and
  not rational. Gauss order in `mass.rs`, plane detection in `pcurve.rs`, and the boxes read by `face.rs`,
  `refine.rs`, `builder.rs` and `query.rs` therefore run on their code paths unchanged.
- **Closed form.** `invert` is closed form on all five: projection for the plane; `atan2` about the axis and the
  height for the cylinder; the foot on the generator line for the cone; the latitude for the sphere;
  `atan2(height, rho - R)` for the torus. An angle is wrapped into the box by whole turns (the nearest end when the
  box is partial). A B-spline keeps Newton and its sampled start grid.
- **The known rows.** `Surface::poles()` returns the rows inside the box that collapse to a point, exact: a sphere's
  `v = -pi/2` and `v = +pi/2`, an apex cone's `v = 0`. A plane, cylinder, torus and a patch report none. On the axis
  `invert` returns the pole's row with the guess's `u`, clamped to the box, and is `Ok`; Newton was singular there.
  `pcurve.rs`'s `poles` takes an analytic surface's rows and keeps the sampled test for a B-spline.
- **What `read` builds.** `Geometry::face_plane`, the cylinder arm of `Quadric::patch`, and its cone and torus arms
  with `cone_surface` (the apex cone reframed at its apex by `frame_along_axis`) build the kinds. The sphere arm keeps
  its patch until row AH ([#2189]): `whole_sphere`'s seam is a second place that relies on the patch's shared knots.
- **The fitted segment trims.** A patch's circle rims and seams were exact straight pcurves only because the edge's
  rational arc shares the patch's knots, which an angle surface breaks. `periodic_trims` therefore fits every
  `Horizontal` and `Vertical` segment on an analytic surface with `pcurve::fit_from`, as it already did for the torus
  and the synthesised sphere seam. `fit_from` accepts a fit at 65 samples `s = k/64` (spec E3-06, CR [#2204]), and
  `gap` and `invert_samples` start off a pole-row guess (kill-row escalations [#2216], [#2223]). Part 2 removes
  these fits; part 1 keeps them.
- **The spike (#2172).** On a scratch copy the scoreboard held at 32 of 32 and no mass bound moved (sphere 4.30e-16
  before and 6.15e-16 after, triplet barrel 3.63e-13 and 3.65e-13). Fitting the segments turned one existing assertion
  red on `sphere.step` under both variants tried (`analytic_fixtures_match_the_oracle`, then
  `bspline_class_follows_each_solid`), the kill row AG / R5's signal; the user answered `keep` on [#2189], so the sphere stays on its patch until row AH. Over `MESH_CHORD`: 8 of
  32 before, 7 after (`ftc_06_asme1_ap242-e2`'s widening 0.2546 mm to 0.0034 mm).
- **Read, at M2's head.** The 8 committed NIST files hold 1277 faces reachable from their solids, 1247 of them
  analytic and 30 B-spline (`every_analytic_face_reads_to_its_own_surface` counts them from the file and from the
  B-rep): 489 planes, 567 cylinders, 76 cones and 78 tori read as kinds, 37 spheres on their patches. The Cooke's 26
  faces are 9 planes, 8 cylinders, 1 cone and 8 patches. Row AG's end-of-row scoreboard on the 33 fetched NIST files,
  head `c67d5cd` after #2185: OCCT refused 1 (outside the denominator); of the 32 it reads, 32 matched, 0 mismatched,
  0 refused; over `MESH_CHORD` 8 of 32, as at AE. The kill check did not fire.
- **Not built.** The sphere as a kind in `read`; a trim with no fitted curve (part 2); the seam-free face (question 3).

## Part 2 as built

Plan #2278 (row AH), on the user's `go` of 2026-11-16 (#2071; Question 3 below), milestones M1 to M3; spec E3-06
as amended ("Pcurves", "The integer test", "Poles, seams, the whole sphere", "The rules kept and the rules gone") and
spec E1-06's `Curve2D` row, the spec approved by the user on #2313 (#2280); the spike is the comment of
issue #2279. This ADR stays `proposed` (row AI accepts it). Plan #2278 builds neither part 3 (row AE did, ADR-0045) nor
the seam-free face (row AI).

- **The lifted kind.** A `Curve2D` is a B-spline, or the lifted kind: `Curve2D::new_lifted`
  (`crates/rumi-nurbs/src/lifted.rs`) holds the edge's `Curve3D`, the sub-domain of it the trim covers, the sense, the
  surface's `Analytic` kind (never a box), a whole-period count per closed direction, at least 33 unwrap anchors (the
  `(u, v)` at `s = k/N`, `N >= 32`) and a pole radius; `Curve2D::lifted()` returns the parts, `None` for a B-spline.
  `evaluate(s)` is the closed-form inversion of `edge(t(s))`, unwrapped against the nearest anchor, so it is continuous
  across the angle's cut. It exists on a cylinder, cone, sphere and torus; `new_lifted` refuses a plane. It needed
  read-only `Curve3D` accessors in `rumi-nurbs` (CR #2317; phos-core does not use `rumi_nurbs`). It sits inside
  `Curve2D` as part 1's kinds sit inside `Surface`.
- **What the consumers see.** `degree()` is 1, `spans()` the edge's knot spans inside the sub-domain, `is_rational()`
  false. The spike tried nine pairs (degree 1, 2 and 3 against the whole domain, the edge's spans and the anchors): any
  degree above 1 turned `sphere.step` B-spline class and failed `corpus.rs:601`, and one span under-integrates in
  `mass.rs`, which cuts on `spans()`; degree 1 with the edge's spans kept every class, so [#2189]'s `test` option
  (changing that test's sphere row) was not needed. In the spike no `Curve2D` consumer file (`mass.rs`, `query.rs`,
  `rumi-validate`'s `brep/*`, `rumi-mesh-surf`'s `face.rs`, `edges.rs`, `refine.rs`) needed a change.
- **The plane's exact image.** A plane trim is a NURBS of its edge's degree, knots and weights: a segment, a conic's
  exact rational image, a B-spline edge's control points projected by the plane's affine inverse. It is not lifted,
  because a non-polynomial curve under `mass`'s Gauss rule and `query.rs`'s polygon gains nothing there. The spike
  found the image lowers `ctc_04_ap242-e1`'s residual from 2.36e-7 to 1.81e-7.
- **The period and the integer test.** `pcurve::lift_loop` lifts one loop of the file, before any seam is synthesised:
  the first trim takes the whole periods that put its start nearest the anchor `u0` (kept), each later trim the periods
  that start it where the last ended. The shifts are summed per closed direction and rounded; only a rounded sum
  outside -1, 0, +1 is `LoopNotClosed { face, gap }`, `gap` the arc of the missing turns, `r * tau * ceil(|turns| / 2)`
  so that a loop two turns round still reports one full turn as the existing test pins. The fractional remainder comes
  back as the sum of the loop's open joints' arcs, each joint's step at its own radius (the previous trim's end),
  per closed direction and the larger direction's, and is widened as ADR-0045 says, never an error, so `read_healed` never raises
  `LoopNotClosed` for it. With or without a pole the whole turns are the
  rounded sum of the edge trims' own changes in `u` (and `v` on a torus); the joints' steps are not in it, and the
  `Singular` trim, inserted afterwards by `insert_pole_trims`, is not one of them. A pole's joint adds nothing to the
  remainder (the `Singular` trim of zero length closes it). Placing the trims: when a loop has a pole joint before its
  closing joint, the whole turns by which the lifted loop ends away from its start are taken back at the first pole
  (the trims after it are lifted again, a half-turn tie decided by the loop's direction), and the `Singular` trim
  runs across the step. The
  built loop, with its synthesised seam, closes at 0 turns under `rumi-validate`'s `LoopClosure`, which wraps no period.
  A loop of -1 or +1 is the one a seam rule cuts. The order of errors is the integer test, then the edge-use
  `BadParameter`, then the widening; two tests of the flipped `ORIENTED_EDGE` copy changed their expected error under it
  (ADR-0047).
- **Poles.** Not removed, replaced, as caveat 2 said. `insert_pole_trims` takes `Surface::poles()`' known rows, tested at
  the vertex's own tolerance, and the sphere is now `Surface::sphere` in `read`; `snap_to_poles` puts a rebuilt box
  end on the row. One constant was added where the plan listed none, `rumi-core::tolerance::POLE_TIE` (1e-6 rad, how near a half turn the `u` change across a pole row counts as a tie that continuity cannot settle; CR #2447, kept by the user on #2493).
- **The face box.** A periodic face's box is set from its lifted loops, so `add_surface` runs after them; without it
  `mass` refused `ctc_02_rc`, and 48 faces left their `v` box (spike). A face that goes through `closed_seam_trims`
  keeps its patch box from the edges' samples.
- **The surface swap (O4).** `surface_swap.step` was already refused at the base, as `Unsupported` naming surface `#72`,
  out of seam synthesis. It now names the face: `Unsupported { entity: "ADVANCED_FACE", id: 115 }`
  (`curve_free.rs::a_surface_swapped_face_is_caught_naming_it`). A swap onto a torus or a plane is still not refused:
  it is flagged by how far its edges widen (12.58 mm against 0.01 mm declared in the spike).
- **The rules kept.** The pole-row trims, the period cut's anchor `u0`, the seam rules (`set_tube_cut`,
  `synthesise_seam`, `synthesise_closed_seam`, `plan_split`, `apex_rim_split`, `band_seam`, `closed_seam_trims`,
  `synthesised_off_analytic`), `plane_trims`, and `classify` as `synthesised_off_analytic` reaches it; `fit_from`,
  `invert_samples`, `interpolate`, `snap_into`, `unwrap_near` and `grid_guess_off_poles` for B-spline faces, seams and
  plane trims. Every read reaches the seam machinery; the seam rules and the seamless cylinder and torus go with row AI.
  `set_tube_cut` places the torus box: without it `read` refused `boss` and 16 NIST files (spike).
- **The rules gone** (spec E3-06's list; #2295): the fitted branch of `periodic_trims` with its far-end retry, its
  analytic-runs branch, the apex end rule, the partial-turn generator rule, `classify`'s call from `periodic_trims`, the
  torus fillet's tube-cut rule as a rule on trims, case A's pole sampling on an analytic face, and the sphere's fitted
  seam in `whole_sphere`. Four inline tests went with them (`circle_rim_classifies_horizontal`,
  `concave_fillet_face_reads_across_the_tube_cut`, `torus_seam_pcurve_lies_on_its_edge_and_keeps_the_wrap`,
  `a_cylinder_rim_on_an_angle_surface_lies_on_its_edge`), under ADR-0047 and the `tests-changed-approved` label.
- **Read, at row AH's end.** Row AH's end-of-row scoreboard on the 33 fetched NIST files (roadmap Facts, head
  `35ab5cec`, the merge of main `b3fa1250` then #2637, 2026-11-30, Gmsh 4.15.2): OCCT refused 1 (outside the
  denominator); of the 32 it reads, 32 matched, 0 mismatched, 0 refused, as at row AG. Over `MESH_CHORD` 7 of 32 against
  AG's 8 of 32; `ftc_06_ap242-e2` now widens 3.41e-3 mm, was 2.546e-1; the same 7 files as at `2c113ff5`, before the
  merge. No loop closes to a count other than -1, 0 or +1. Cooke solid 4 is out of the recovery test under ADR-0052, in
  its own ignored test: its recovery on the merged surface is unproven until [#2635] lands. `hex_prism#0`'s base mass
  figure is `3.101e-13`, also under ADR-0052; neither touches the reader.

**What did not go as this part promised.**

- **A fitted exception remains.** "A trim on an analytic surface carries no fitted curve" holds except in
  `closed_seam_trims`, which fits the rims of a cone, sphere or torus face whose loop is two whole rims, at least one of
  them off-circle (`synthesised_off_analytic`), and its synthesised seams. A cylinder's such loop is lifted. Spec
  E3-06 keeps the branch, and CR #2568, accepted, corrected `crates/rumi-step/README.md`, which had said M3 removes
  it. `fit_from` therefore runs on these faces as well as on B-spline faces, seams and plane trims.
- **The rules gone are fewer than "the analytic case rules".** The Decision named the torus fillet, apex cone, seamless
  cylinder and torus, and cases A and B. The seam rules, the seamless cylinder and torus among them, are kept for row
  AI, because the seam edge stays here (AF's `parts 1 and 2 with seams`), and the pole rules were replaced, not
  removed. The Verdict's caveats 2 (poles) and 6 (the seam rules wait on the seam-free face) held.
- **The mass kill criterion's literal wording was exceeded.** The kill criterion read "a mass residual gets worse". Three
  base figures in `curve_free.rs` were re-recorded upward, each because lifting removed a fit error that happened to sit
  nearer OCCT's `.mass.json`, not because a lifted loop closes worse (ADR-0047): `nist_ftc_07_asme1_rd#0` 1.603e-6 to
  1.605e-6 (CR #2369, accepted on #2370), `Cooke Triplet Barrel Demo#3` 1.234e-4 to 1.277e-4 (CR #2374, #2375;
  under AF's 3.562e-4) and `nist_ftc_10_asme1_rb#0` 3.089e-6 to 3.092e-6 (CR #2381, #2382). The user restated the
  outcome on #2493: each residual at most ADR-0047's figure, floored at `MASS_OCCT_REL`. The row's kill check did
  not fire on that reading, and the Facts say the literal wording was exceeded and accepted.
- **#2293 widened the pole loops, and the end-of-row scoreboard found it.** From #2293 (`60b3114f`) until
  issue #2567, 21 of 32 files read over `MESH_CHORD`, against 8 at the base; a loop through a pole widened an edge by the
  pole's own angle. The end-of-row print read it, a bisection named #2293 (CR #2566), and #2567 fixed it: 7 of 32.
- **The integer test is weaker than "an integer test, not a distance".** A loop closed in 3D unwraps to a whole number
  of turns by construction (Decision, above), so it catches a wrong turn count only; the sum is rounded, with or without a pole,
  so a fractional sum at a pole (the Verdict's caveat 2) is read as its nearest whole turns; and an open joint is a distance, widened, not refused. The alarm for a
  wrong mapping that the Decision moved to the mesher's chord gate and the OCCT comparison is not part of this row.
- **The plan ran long, as every reader row has.** 83 work-item rows in the plan's three milestones (34, 23 and 26; the
  rows starting `| #` or `| [#`, reuse rows included) against 21 planned, under the four times (84) the roadmap's kill
  check allows, 1 below it; row AG ran 37 against 16 (above).

## The spike

Timeboxed, in a scratch copy outside the tree as ADR-0041's was, no production code. Three questions:

1. Part 3: with the gap refusals turned into report entries, how many of the 32 fetched files match, and what is
   each file's largest gap over the mesher's default chord?
2. Parts 1 and 2: on the committed tier and the Cooke, does every loop on an analytic face close by the integer
   test? How many faces still need a synthesised seam, a pole trim or a fit? Does `triplet`'s mass residual against
   OCCT fall once its circle trims are no longer cubic fits (ADR-0029)?
3. Can `rumi-mesh-surf` cut a full-turn face on its sampled boundary, so the B-rep carries no seam edge, and do
   face and edge counts still match OCCT's?

Kill criteria: drop parts 1 and 2 if fewer than half of the analytic case rules above become unnecessary, or if a
mass residual gets worse. Drop part 3 if a defect seeded on purpose that a STEP file can carry (a face on a
neighbouring surface, a flipped edge or bound orientation) passes both question 2's checks and the mesher's gate.

Roadmap row AD runs questions 1 and 2. Question 3 and `triplet`'s mass residual need prototype edits to production
types and wait for a follow-up row. In row AD the external check on question 2 is the area of each solid whose faces
are all analytic, computed from the unwrapped loops and compared with the area OCCT recorded.

## Options

| Choice (type this) | Option | Trade-off |
| -- | -- | -- |
| `spike` (proposed) | Run the three questions, then decide each part on its numbers | One timeboxed row before any code; no test or API changes yet |
| `gaps-only` | Part 3 alone | The smallest change and the six gated files; changes existing refusal tests; the parameter-space cases stay |
| `analytic-only` | Parts 1 and 2 alone | Removes the largest class of cases; the largest API change; ADR-0041 stands |
| `keep` | ADR-0041 stands | No change; R5's bar is decided at AC's end (`count-healed`, `lower` or `wait`) |

## Consequences

- Easier: an analytic face needs no fit, so no fit error (the cubic circle pcurve on `triplet` is about 5e-4 mm off
  its circle) and no convergence refusal; a dirty file reads with its gaps listed; one number chosen by the caller
  replaces `IMPORT_BOOLEAN`, `IMPORT_COOKE` and the declared ceiling on the read path.
- Harder: `rumi_nurbs::Surface` and `rumi-brep`'s trims are public API that phos-core consumes, so a follow-up there
  (roadmap Risks, API churn); `mass.rs`, `query.rs`, `rumi-validate`'s `PcurveOnEdge` and `rumi-mesh-surf`'s
  `face.rs` all read a trim's `Curve2D`; `CONVENTIONS.md` ("the surface parameter domain is the knot range") gains an
  analytic clause; specs E1-06, E3-06 and E4-05 are amended. All Core.
- Existing tests change: `tests/gap.rs` asserts `read` refuses `gap.step`, and
  `off_surface_edges_widen_within_the_uncertainty` asserts a `PcurveFit` refusal. Part 3 needs this ADR and the
  user's `tests-changed-approved` (ADR-0011).
- A gate at the mesher's default chord would refuse files that read and match today: at AA's end three of the 24
  matched files carry a widened gap above `MESH_CHORD` (0.01 mm): CTC 2 rc 3.86e-2 mm, FTC 7 ap242-e2 3.46e-2 and
  CTC 5 rd 1.82e-2 (roadmap Facts). The spike counts them, and part 3's verdict decides whether the gate refuses or
  reports.
- Parts 1 and 2 leave the Cooke's 8 B-spline faces alone, its optical faces among them; they change its 18 analytic
  faces.
- The scoreboard's rate changes meaning under part 3 (the healed column merges into the read), so R5's bar is asked
  of the user again.
- Much of rows Y to AA's code in `topology.rs` is replaced, not extended.
- Not measured: everything in Decision beyond the census above and the cited numbers. That half or more of the
  analytic case rules fall away is a hypothesis, the spike's question 2.
- Not decided here, each its own ADR: tying non-matching meshes across an assembly's interfaces (ADR-0019's "no
  multi-point constraints"), lens solids built from a prescription instead of read from STEP (ADR-0014), and
  meshing from a tessellation.
- Revisit if the spike's numbers contradict the Decision, or if a corpus of other CAD systems' exports shows mostly
  B-spline faces.

## Verdict

The spike ran (plan [#1994], roadmap row AD). This ADR stays `proposed`: the Verdict is the numbers and their reading,
and the user's answers (part 3 go or drop; parts 1 and 2 go, drop, or the question 3 row first; R5's bar) are asked on
one escalation and recorded in the plan's Change log. Every figure below cites the issue comment that printed it;
nothing is from memory.

- **Runs:** 2026-11-12 and 2026-11-13, Isaacs-MacBook-Pro, `BASE` `e1450ff74d62f5ff2eb54475d8269af4d320e6ee`, Gmsh 4.15.2
  (OCCT is the oracle through it), the 33 fetched NIST files (all sha256 match `fixtures/corpus.toml`) and the Cooke.
- **Commands**, each `agent_docs/plans/1994-import-redesign-spike/run.sh <name>` ([`run.sh`][run.sh] exports `BASE` with
  `git archive` into `$TMPDIR` and applies the folder's patches there): `baseline` ([baseline][]), `q1`
  ([q1 table][], [q1 re-run][]), `q2` ([loops][], [loops units][], [areas][]), `cases` ([cases][]), `seeded`
  ([seeded][]), `census` ([census][]). Sources: [`q1.patch`][q1.patch], [`ad_probe.rs`][ad_probe.rs],
  [`cases.patch`][cases.patch], [`seed.py`][seed.py], [`census.patch`][census.patch].
- **Baseline:** the unpatched scoreboard reproduces the roadmap's Facts: 24 matched, 0 mismatched, 8 refused, 1
  OCCT-refused, a healed column of 6 ([baseline][]).

### Question 1: part 3, gaps measured and not gated

From [q1 table][] (counts unchanged on [q1 re-run][]):

| Count | Files |
| -- | -- |
| Matched by `read` today | 24 of 32 |
| `read` refuses and `read_healed` (no ceiling) matches: the healed column | 6: `ctc_04_ap242-e1`, `ctc_05_ap242-e1`, `ftc_06_ap242-e2`, `ftc_11_ap242-e2`, `stc_07`, `stc_10` |
| `read_healed` matches, nothing moved (the count that reads with no gate and no healing) | 29 |
| `read_healed` matches, healing moved a vertex (named healed, not ungated) | 1: `ftc_11_ap242-e2`, 20 vertices moved, largest 3.75e-3 mm |
| Not read by either: `ctc_02_ap203` (`Unsupported`), `ctc_02_ap242-e2` (`Nurbs`), and `ftc_08_ap242-e1-tg` (OCCT refused) | 3 |

**Matched files over `MESH_CHORD` (1e-2 mm):** 3 of the 24 today, by largest widened edge: `ctc_02_rc` 3.86e-2 mm,
`ftc_07_ap242-e2` 3.46e-2, `ctc_05_rd` 1.82e-2 (the three of AA's Facts, edge-only and edge-or-vertex alike). Of the
healed column, 4 of 6: `ftc_06_ap242-e2` 2.55e-1, `ctc_04_ap242-e1` 5.06e-2, `ctc_05_ap242-e1` 2.07e-2,
`ftc_11_ap242-e2` 1.40e-2; `stc_07` (5.19e-3) and `stc_10` (5.98e-3) are under. A mesher gate at the default chord
would refuse 3 files that match today and 4 of the 6 that part 3 adds: 7 of the 30. The largest closure gap of any
fitted periodic loop is 2.6e-4 mm on a matched file (`ctc_05_rd`) and 1.0e-5 mm on the healed column (`stc_10`),
orders below the edge widenings above.

**The Cooke** ([q1 table][]): at `IMPORT_COOKE` nothing widens, so part 3 changes none of its 26 faces. At
`IMPORT_BOOLEAN`, `read_healed` widens one edge by 1.25e-3 mm (under the chord); part 3 would put a report entry on
the two faces either side of it, solid 3's faces 0 and 1. Their geometry does not change.

**Reading.** Part 3's own kill criterion needs a seeded defect that passes both question 2's checks and the gate; none
does (below). The count is a measurement of `read_healed`, which is part 3 without its report: it is not a run of part
3. Two limits. Without healing, `ftc_11_ap242-e2` does not close: 11 of its 42 faces have loops over `IMPORT_COOKE`
(2.5e-3 to 3.75e-3 mm), and its case B loops close at the file's declared 5e-3 ([loops][], [cases][]). And on the seeded
defects (below) the widening misses the flipped copy; part 3's loop-closure distance flags it (201 mm), and question 2's area stage
flags both copies.

### Question 2: parts 1 and 2, analytic surfaces

**Loops** ([loops][], units corrected on [loops units][]; `IMPORT_COOKE` as the closure limit): 34 files, 37 solids, 22
of them all-analytic, 7707 analytic faces and 10210 loops. Every loop that closed has a turn count of -1, 0 or +1.
11 faces fail, all in `ftc_11_ap242-e2`, the file above (10 not closed, 1 edges not meeting). The Cooke: 5 solids, 2
all-analytic, 18 analytic faces and 8 other, 34 loops of which 18 make a turn, none at a pole, none failed, largest
residual 6.2e-14 mm.

**Areas** ([areas][], after #2027; Green's theorem on the unwrapped loops against `.mass.json`): 22 all-analytic solids,
21 measured, 1 not measured (`ftc_11_ap242-e2`). Green's residual: median 4.5e-11, worst 4.5e-8 (`ctc_04_rd`, where the
reader's is 6.0e-8). 8 above the scoreboard's 1e-10. Worse than the reader: 5 solids, 4 at round-off (≤1e-12) and
`stc_09` at 2.3e-12, under the bar (Green 2.5e-15 to 2.3e-12). Where the reader refuses and Green is above 1e-10: 0. #2027 removed the one worse-than-reader solid above
round-off, `ftc_06_rd`: it was a probe defect (face #351, a hemisphere, took its area from a level with the wrong turn
count), 2.4e-9 on [areas before][] and 1.1e-12 after.

**The kill check, as the user ruled on it.** On [areas before][] the check fired formally on 6 of 21 solids. The user:
"I don't think the kill signal applies here, and the errors here are small" (2026-11-12). After #2027 it fires on 5: 4 at round-off and `stc_09` at 2.3e-12, under the bar. The case-rule count reads "falls away" three ways ([cases][]): *user* (Green at most the reader's, or
Green within round-off 1e-12, or both under the solid's scoreboard bar), *no-bar* (the same without the bar clause) and
*strict* (Green at most the reader's):

| Rule | Faces | On measured solids (at `IMPORT_COOKE`) | Closure at `IMPORT_COOKE` (user / no-bar / strict) | Closure at the declared uncertainty (same) |
| -- | -- | -- | -- | -- |
| torus fillet | 365 | 149 | falls away / falls away / stays | falls away / falls away / stays |
| apex cone | 502 | 126 | falls away / falls away / falls away | falls away / falls away / falls away |
| seamless cylinder | 437 | 234 | falls away / falls away / stays | falls away / falls away / stays |
| seamless torus | 24 | 14 | falls away / falls away / falls away | falls away / falls away / falls away |
| case A | 172 | 144 | falls away / falls away / stays | falls away / falls away / stays |
| case B | 692 | 289 | stays / stays / stays | falls away / falls away / stays |

Kill check: **no kill** under the user and no-bar readings, 5 of 6 rules fall away at `IMPORT_COOKE` and 6 of 6 at the
declared uncertainty (half is 3). Under the strict reading it **is a kill** at both limits, 2 of 6. The solids that make
the strict reading fire are the 3 solids behind measured firings, at round-off, the case the user ruled not a kill. This Verdict reads the kill check as
not fired, and says the strict count is 2.

**What the numbers do not show.** A separate review of #1999 ([review inputs][], 2026-11-13) found the result holds with
caveats; on 21 of 22 all-analytic solids closed-form unwrapping reproduces OCCT's area to 4.5e-8 or better, and the kill
check does not fire under any reading with a round-off floor. Its seven caveats, each as it stands after #2027 and #2028:

1. **The strict "0 of 6" was a probe defect** (CR #2025, #2027): face #351 of `ftc_06_rd`. After the fix the strict
   reading is 2 of 6, and 5 of 6 with a round-off floor and no bar clause (6 of 6 at the declared uncertainty).
2. **The pole rules are replaced, not removed.** On loops through a pole the turn count depends on the sampling: 39
   apex-cone and case-A faces in 4 solids change turn count between quadrature levels (`ctc_04_ap242-e1` 18,
   `ctc_04_rd` 14, `ftc_06_ap242-e2` 6, `ftc_06_rd` 1; [areas][]). Part 2's "fixed by continuity, an integer test" is
   not well defined at a pole, so parts 1 and 2 still need a pole-row trim for the apex cone and case A. What goes is
   detecting them by sampling.
3. **Case B's "stays" is about one file, not the rule.** It stays at `IMPORT_COOKE` only because of
   `ftc_11_ap242-e2`, a vertex gap (part 3) of 3.75e-3 mm against a declared uncertainty of 5e-3 mm; judged at the
   declared value, case B falls away (692 of 692 close). Case B has no code of its own (CR #1807), so its count is
   where the fitted branch sees `u = 0` inside the unwrapped arc.
4. **The six verdicts are not six measurements.** A loop that closes in 3D closes after unwrapping by construction, so
   the loop check cannot detect a rule that is needed; the area check works per solid, and of the 2192 rule-and-face
   firings at `IMPORT_COOKE` (the sum of the table's Faces column), 956 are on measured solids and 1236 (56%) have no
   area comparison (the review counted 1256 of 2226 before #2028). The 21 measured solids are about 8 distinct parts
   plus the Cooke's two. On `ctc_04_rd`, "Green at most the reader" may be two errors of opposite sign (unconfirmed:
   about -0.061 mm² on three pole-vertex sphere faces). "5 of 6 fall away" is one observation over the corpus, not a
   test per rule.
5. **"Both under the bar" means under 1%.** The 1e-2 bar of a solid with a curved pcurve would pass a 1% area error.
   The data are far inside it (worst 4.5e-8), so "the errors are small" holds on the data, not on the clause; the
   no-bar column removes the clause and the verdicts do not change.
6. **The seam rules depend on question 3.** The seamless cylinder and torus fall away for closure and area, but whether
   `rumi-brep` and the mesher can do without the seam edge is this ADR's question 3, which row AD leaves out. Until
   it is run, those two rules fall away in the probe and are still needed in the code. (answered: Question 3 below)
7. **The probe has case logic of its own:** the tube cut by circular mean, pole inheritance, the pole constants, an
   apex inferred from the net turn, and the hemisphere fix. So the spike shows that closed-form unwrapping reproduces
   the areas, not that it needs no case logic: the cases that remain sit at poles and period cuts.

**Not run (the row leaves them out):** question 3 (the mesher cutting a full-turn face on its sampled boundary, face and
edge counts against OCCT's) and `triplet`'s mass residual with exact trims; both need prototype edits to
`rumi-mesh-surf`, `rumi-brep` and `rumi-nurbs`. And a pcurve one period off, as an argument: no file carries a pcurve
(the reader reads none), so none can be a period off, and part 2 recomputes the period; the same 3D points lie on
either period, so no gap measure would flag it.

**The Cooke.** Parts 1 and 2 change its 18 analytic faces and leave its 8 B-spline faces, the optical faces among them,
alone ([loops][]): 9 cylinder and cone faces whose loop pair makes a full turn (entity ids #245 of solid #297, #248
of #298, and #251, #253, #255, #257, #259, #261, #263 of #299: the seam is where part 1 and question 3 act) and 9
planes (#246 and #247, #252 to #264 even; their circle trims are recomputed, not fitted). Parts 1 and 2 change none
of the other 8.

### The seeded defects (O3)

From [seeded][] on `nist_ftc_11_asme1_rb` (6 faces, the smallest committed-tier file with a cylinder beside a plane):

| Defect | Widening over the chord | Loop-closure distance over the chord | Question 2 at `IMPORT_COOKE` | Question 2 at the declared 1e-2 mm | OCCT comparison |
| -- | -- | -- | -- | -- | -- |
| plane face #115 given its neighbour's cylinder #72 | refused (`Unsupported`, cylinder #72) | refused (same) | flagged | flagged | flagged |
| `ORIENTED_EDGE` #81 of face #95's outer bound, `.F.` to `.T.` | not flagged (0) | flagged (201 mm) | flagged | flagged | not flagged |

Question 2 flags both without a record: the first as a face whose two loops turn in opposite directions (-1 and +1) and
cancel to a zero area, which the probe does not implement as such (it flags the face when the signed area comes out
negative, `flipped = signed < 0.0`, and the cancelled value is round-off); the second as a face omitted for a net turn of
2 (outer and inner loops both +1). Question 2's own loop-closure check flags neither (each loop is closed in 3D); both
flags come from the area stage. Part 3's report holds the loop-closure distance as well as the widening (above): the
flipped copy's three fitted periodic loops close 201 mm apart, which flags it, and the widening of 0 does not. The
first copy was refused by both readers on the cylinder (`Unsupported`), which is a refusal, not a gap or a loop flag;
with part 1 the cylinder is a supported surface, and the check then rests on question 2's flag. No defect is flagged by
neither part 3's gap measures nor question 2, so part 3's kill criterion does not fire.

### Beyond NIST (O5)

From [census][] (calibration first: the 8 committed NIST files and the Cooke reproduce this ADR's table, 1278 / 1248 /
30 faces and 26 / 18 / 8, so no stop). The user's exports are 4 SolidWorks files, named by system only:

| System | Files | Faces | Analytic | Edges | `LINE` or `CIRCLE` | B-spline edges | Loops | Failed | Largest residual |
| -- | -- | -- | -- | -- | -- | -- | -- | -- | -- |
| SolidWorks 2009 | 1 | 162 | 162 (100%) | 912 | 475 (52.1%) | 437 | 0 (no solid) | 0 | none walked |
| SolidWorks 2014 | 1 | 165 | 165 (100%) | 731 | 424 (58.0%) | 307 | 236 | 0 | 8.4e-14 mm |
| SolidWorks 2018 | 2 | 125 | 121 (96.8%) | 688 | 342 (49.7%) | 346 | 203 | 0 | 3.9e-13 mm |
| All | 4 | 452 | 448 (99.1%) | 2331 | 1241 (53.2%) | 1090 | 439 | 0 | 3.9e-13 mm |

- 99.1% of the faces are analytic (NIST 97.7%) and none of the 439 loops fails, so the revisit clause (a corpus that
  is mostly B-spline faces) does not apply to this sample.
- 46.8% of the edges are B-spline curves (NIST 2.1%), on analytic faces too. The probe inverts sampled points and does not
  depend on the curve type; the reader cannot assume an edge on an analytic face is a `LINE` or a `CIRCLE`.
- Seams and full turns are rare in these files: every cylinder loop has no turn (the exports cut cylinders at the
  seam), and 5 cone loops make a full turn. The cases parts 1 and 2 address hardly occur here.
- One system, four files, one of them with no solid: a sample, not a statistic.

### Question 3: the mesher cuts a full-turn face (plan [#2063], roadmap row AF)

A spike on a scratch copy, as AD's was: no production code, no test or tolerance changed. Every figure cites the
comment of the issue that printed it; the count, area and mass bounds, the per-face references and the count rule were
fixed in the plan before the run.

- **Runs:** 2026-11-14 and 2026-11-17 (UTC, as the scripts print it), Isaacs-MacBook-Pro, `BASE`
  `fff63b8e88391ece5ab4d94a610ed90cff8b6ff4` (main at the row's pin commit), Gmsh 4.15.2 (OCCT is the oracle through it).
  The orchestrator re-ran `mass` a minute later with the same numbers.
- **Commands**, each `agent_docs/plans/2063-seam-free-mesh-spike/run.sh <name>` ([`run.sh`][af-run.sh] exports `BASE`
  with `git archive` into `$TMPDIR` and applies the folder's patches there): `baseline` ([baseline table][af-2065]),
  `counts sphere boss` ([counts][af-2066]), `q3 sphere boss` ([q3][af-2067]), `counts cooke` and `q3 cooke`
  ([Cooke][af-2068]), `mass sphere boss cooke` ([mass][af-2069], re-run unchanged at `22716e7`: [#2139][af-2139]). Sources: [`seam.patch`][af-seam.patch],
  [`cut.patch`][af-cut.patch], [`mass.patch`][af-mass.patch], [`af_probe.rs`][af-af_probe.rs], [README][af-readme].
  The links are to plan [#2063]'s head `22716e7`, which carries the fixes of #2132, #2130, #2137 and #2139; the `af-20xx` links
  below are the issue comments that printed each table.
- **Answer:** yes on the three files. `rumi-mesh-surf` cuts every full-turn face of `sphere.step`, `boss.step` and the
  Cooke on its sampled boundary with no seam edge; every solid passes `Check::SURFACE`; every face and solid area and
  volume is within its bound; `rumi_brep::mass` gives each solid its area, volume and centroid within the bound it
  has today. The count rule holds on every solid except Cooke solid 3, which breaks it in both columns, as it does
  today. No CR was raised on the cut. Not run: below.

**Full-turn faces:** 13 across the three files: `sphere.step` 1 (the sphere, face 0), `boss.step` 3 (torus face 1,
cylinder face 6, torus face 8; each a rim, seam, rim, seam bound in the file), the Cooke 9 (8 cylinders and 1 cone).
Each has one closed direction. The Cooke's B-spline faces have none and keep their seams.

**Counts** ([#2066][af-2066], [#2068][af-2068]; the rule: faces equal OCCT's, and rumi's edges plus one per closed
direction of each full-turn face equal OCCT's edges less its degenerate ones):

| File / solid | Faces (rumi = OCCT) | Today: edges | Seam-free: edges + closed directions | OCCT edges less degenerate | Split edges | Rule |
| -- | -- | -- | -- | -- | -- | -- |
| sphere / 0 | 1 = 1 | 1 | 0 + 1 | 3 - 2 = 1 | 0 | holds |
| boss / 0 | 10 = 10 | 19 | 16 + 3 | 19 | 0 | holds |
| Cooke / 0 | 3 = 3 | 3 | 3 + 0 | 3 | 0 | holds |
| Cooke / 1 | 3 = 3 | 3 | 3 + 0 | 3 | 0 | holds |
| Cooke / 2 | 3 = 3 | 3 | 2 + 1 | 3 | 0 | holds |
| Cooke / 3 | 3 = 3 | 3 | 2 + 1 | 4 | 0 | **breaks, in both columns** |
| Cooke / 4 | 14 = 14 | 21 | 14 + 7 | 21 | 0 | holds |

Cooke solid 3 (Lens 2, instance 298) is the `healed` +1 that `cooke_matches_the_oracle` already allows; the seam-free
reader adds nothing to it and removes nothing. Every face pairs between the columns by index, surface kind and box.
The plan had expected the count to hold only because the reader's rim splits (`plan_split`) stay, 25 edges being 22
`EDGE_CURVE`s plus 3 halves; the probe printed **0 split edges on every solid of the three files**, so the rule reads
the same with or without them, and the "31 without the splits" arithmetic does not apply to them. The splits exist for
other shapes (`band_skew.step` prints 1) and `read_seam_free` leaves `plan_split` untouched.

**Meshes** ([#2067][af-2067], [#2068][af-2068]; `Params::default()`; per-face bound `MESH_OCCT_REL` (5e-3) times
`max(1, |reference|)`, per-solid the same with `MASS_OCCT_BSPLINE_REL` (1e-2) where the file has B-splines):

| Face | Seam-free area (mm²) | Reference | diff/bound | Nodes / triangles seam-free | Today |
| -- | -- | -- | -- | -- | -- |
| sphere face 0 | 1255.910 | 1256.637 (400π) | 0.116 | 6380 / 12756 | 6422 / 12840, area 1255.924 (diff/bound 0.002) |
| boss face 1 (torus 6, 1) | 52.915 | 52.934 (6π² − 2π) | 0.074 | 947 / 1766 | refused |
| boss face 6 (cylinder) | 251.226 | 251.327 (80π) | 0.081 | 128 / 128 | refused |
| boss face 8 (torus 4, 1) | 45.709 | 45.762 (4π² + 2π) | 0.231 | 1052 / 1976 | refused |

| Solid | `Check::SURFACE` | Nodes / triangles | Area (OCCT) | diff/bound | Volume (OCCT) | diff/bound |
| -- | -- | -- | -- | -- | -- | -- |
| sphere / 0, today | pass | 6422 / 12840 | 1255.924 (1256.637) | 0.114 | 4183.311 (4188.790) | 0.262 |
| sphere / 0, seam-free | pass | 6380 / 12756 | 1255.910 (1256.637) | 0.116 | 4183.307 (4188.790) | 0.262 |
| boss / 0, today | refused | | | | | |
| boss / 0, seam-free | pass | 2007 / 4010 | 1487.119 (1487.192) | 0.010 | 2784.751 (2786.001) | 0.090 |
| Cooke / 0 | pass | 795 / 1586 | 640.794 (641.109) | 0.049 | 604.231 (607.140) | 0.479 |
| Cooke / 1 | pass | 582 / 1160 | 408.138 (408.775) | 0.156 | 347.889 (350.092) | 0.629 |
| Cooke / 2 | pass | 256 / 508 | 2085.572 (2086.412) | 0.040 | 103.708 (103.750) | 0.040 |
| Cooke / 3 | pass | 372 / 740 | 227.852 (228.183) | 0.145 | 126.437 (125.982) | 0.361 |
| Cooke / 4 | pass | 2073 / 4146 | 3095.986 (3096.462) | 0.015 | 5376.373 (5376.267) | 0.002 |

On the Cooke the seam-free mesh equals today's on every number, node and triangle counts included, and each of its 9
full-turn faces has diff/bound 0.000 against today's mesher ([#2068][af-2068]; areas in mm², nodes / triangles: solid
2 face 0 cylinder 11.417, 256 / 256; solid 3 face 0 cylinder 68.939, 128 / 128; solid 4 face 0 97.645, 144 / 144; face
2 120.403, 128 / 128; face 4 cone 64.205, 1049 / 1970; face 6 95.276, 128 / 128; face 8 177.807, 128 / 128; face 10
341.635, 240 / 240; face 12 1459.285, 256 / 256). The rims of the Cooke's cylinders and cone are fitted, not circles,
and the mesher's patch reached them with no change; `seam.patch` changes one, solid 3 face 0's top rim, in the mass
column (below). The cut ran in raw `(u, v)` ([#1178], radians against mm) and no
sliver showed on the 13 faces.

**Mass** ([#2069][af-2069]; residual as `fixtures.rs` computes it, the largest of area, volume and centroid, each
`|got − want| / max(1, |want|)`; the bound each solid has today). Control: with `seam.patch` and no `mass.patch`, `sphere`
fails `brep mass: face 0: its loops enclose a (u, v) area of 0, not positive`, and `boss` the same.

| File / solid | Residual seam-free | Residual today | Bound | |
| -- | -- | -- | -- | -- |
| sphere / 0 | 4.3e-16 | 4.3e-16 | 1e-10 | within |
| boss / 0 | 1.2e-14 | 8.9e-13 | 1e-2 | within |
| Cooke / 0 | 4.958e-3 | 4.958e-3 | 1e-2 | within |
| Cooke / 1 | 4.178e-3 | 4.178e-3 | 1e-2 | within |
| Cooke / 2 | 5.5e-14 | 5.5e-14 | 1e-2 | within |
| Cooke / 3 | 3.562e-4 | 1.961e-4 | 1e-2 | within |
| Cooke / 4 | 2.6e-15 | 2.6e-15 | 1e-2 | within |

Cooke solid 3 is the only solid where seam-free and today differ by more than about 1e-12; its residual rises from
1.961e-4 to 3.562e-4 and stays 28 times under its bound. It is also the solid whose count rule breaks. No solid is over
its bound, which is the plan's rule for a finding. It is nonetheless a residual that got worse, and this ADR's kill
criterion for parts 1 and 2 reads "a mass residual gets worse": by that letter it fires on this solid, by 1.6e-4 and
under the bound. The rise is the rim's pcurve, not the cut's term. A per-face diagnostic ([#2133's comment][af-2133]) kept in the scratch copy only
(`run.sh mass cooke`, the scratch's `face_sums` printing each face's area, first moment in y and trim pcurves; nothing
in the tree) printed: on solids 2 and 4 every face has the same sums in both columns, so the cut term reproduces
today's seam trims; on solid 3 only face 0 (the cylinder) changes, its area from 68.968181 to 68.971615 and its first
moment in y from 0.00416 to 0.04436. Today its top rim's pcurve is a degree-3 fit with v between 1.09756 and 1.09812;
seam-free, `seam.patch` reads that rim as a degree-1 iso-v line at v = 1.09795 (the bottom rim stays degree 3 in both
columns). The strip between them is about 1.3e-4 mm by 2π·5 mm, about 4e-3 mm², which is the 3.4e-3 area change. So
the worsening is an exact trim replacing a fit on a healed rim that is not iso-v: part 2's own change, which makes
this number closer to the criterion's own measurement than "the cut's term" says. It is the user's to read (the
escalation says so).

**`triplet`'s residual today** ([baseline table][af-2065], `mass_properties_match_the_oracle`, unpatched at `BASE`):
barrel 3.6e-13, lens1 2.0e-13, lens2 1.8e-13, lens3 1.7e-13: lens1 to lens3 the centroid's; the barrel's area differs
in the ninth printed decimal (at most ~4e-13). **`triplet` was not run seam-free**
(`run.sh mass` takes `sphere`, `boss` and `cooke`), so this ADR's question 2, whether its residual falls once its circle
trims are no longer cubic fits, is still unmeasured: today's residual is already at round-off, so a fall can show
only below 1e-13. It is the number a build of parts 1 and 2 would first check.

**Today's `boss.step` failure** ([#2064]): `rumi-mesh-surf` refuses `boss.step` at `BASE`, `face 1: insert: TooSmall`.
[#2067][af-2067] printed the point spade refused: `(u, v) = (-5.47e-48, 1.7557)` on torus face 1, edge 5 sample 1, a
pcurve value that should be 0. The seam-free path never inserts it, so nothing was cleared in the copy; whether the cause is
the torus's parametrisation or its seam trims is not decided here (the seam-free column avoids it either way). [#2064]
stays open.

**What the patches change**, from their own diffs (scratch copy only; nothing under `crates/` changed in the tree):

| Patch | File | Function |
| -- | -- | -- |
| [`seam.patch`][af-seam.patch] | `crates/rumi-step/src/topology.rs` | new: `SEAM_FREE` and `PROBE` thread-locals, `SolidProbe`, `take_probe`, `read_seam_free`, `seam_free`, `Solid::without_seams`; changed: struct `Solid` (field `last`), `solid`, `Solid::face`, `Solid::whole_sphere`, `Solid::periodic_surface`, `Solid::periodic_trims` |
| | `crates/rumi-validate/src/brep/trims.rs` | `loop_closure` |
| [`cut.patch`][af-cut.patch] | `crates/rumi-mesh-surf/src/edges.rs` | `sample`, `bisect` and `accepts` (the tangent as a closure, the label a string), new `sample_curve` |
| | `crates/rumi-mesh-surf/src/face.rs` | `triangulate`; new `Pt`, `Turn`, `put`, `cut` |
| | `crates/rumi-mesh-surf/src/lib.rs` | `mesh` (an edgeless pole trim's vertex gets a node) |
| | `crates/rumi-mesh-surf/src/refine.rs` | `refine` (the refused `(u, v)` in the error text; a probe aid) |
| [`mass.patch`][af-mass.patch] | `crates/rumi-brep/src/mass.rs` | `face_sums`, `FaceIntegrator::trim`; new `ends`, `segment`, `along` |

`+218 −2`, `+290 −41` and `+100 −6` lines. `rumi-brep`'s `builder.rs` needed no patch. `rumi-validate`'s `EulerPoincare`,
`TrimSense` and `Referential` needed none: the seamless cylinder solid has V 2 − E 2 + F 3 − R 1 = 2, and the sphere's
two edgeless `Singular` pole trims pass with equal vertices.

**The case logic the patches carry** (as AD's caveat 7 listed it):

1. **The poles.** `whole_sphere` gives the sphere two loops of one edgeless pole trim each, the north one the outer, and
   no meridian. `mesh` gives such a trim's vertex a node, which the tree lacks too; `cut` goes pole to pole.
2. **What a full-turn face is.** `face` counts a non-plane, non-apex face as full-turn when the file has a seam edge
   (an edge used twice in its bounds) or `synthesise_seam`'s forms (a band beside a circle, two circles) would give it
   one. Apex faces keep their seam in both readers.
3. **`without_seams`.** A file's seam trims are left out; each bound is split into one loop per run that closes at its
   first vertex; loop 0 is the outer. The split assumes a bound starts at a rim's start: a bound that starts mid-rim
   would mix two rims ([#2080]; no boss, sphere or Cooke face has that shape).
4. **`u0`'s anchor.** With no seam to anchor the cut angle, `periodic_surface` takes the angle of the first rim vertex
   of the first bound; `periodic_trims` takes each seamless loop's closure gap modulo a period, and reads Cooke solid 3
   face 0's top rim as a degree-1 iso-v line where today it is a cubic fit (the mass rise above).
5. **The whole-period test.** `loop_closure` accepts a gap of one period at exactly one junction of a loop whose total
   travel in that direction is one period, within the trims' `ParamTol`; a loop that winds twice or is open still
   fails (that refusal has no run of its own: untested). It is exact where the mesher is not: `cut` holds a loop back
   when its ends are a period apart within 1e-6 (relative on the closed axis, absolute on the other), so a fitted
   rim that closes looser than the validator would pass the mesher and fail the check ([#2081]); no Cooke loop did.
6. **The cut.** `triangulate` takes exactly two held-back loops going opposite ways (one loop plus holes is
   unhandled): a straight `(u, v)` segment from the first loop's first point to the nearest point in 3D of the second,
   that loop rotated to start there and shifted to the strip; the segment's interior points come from the edge sampler's
   own bisection on the lifted segment, each a fresh node shared by the segment and its copy one period on. A cylinder's
   cut needs no interior node; the tori's are bisected.
7. **The mass cut term.** `face_sums` treats a loop whose ends are over half a period apart in a closed direction as
   closing by a whole period; exactly two are joined by two straight `(u, v)` segments, there and back, integrated as
   a pcurve is. One such loop, or three, fail the face; so do two that do not turn opposite ways in a direction both turn in
   (untested: no pair on the three files does).

**What stays unrun.** `rumi_brep::query` (`closest_point`, the box) on a seam-free face; a hole across the cut
([#1733]'s case: `cut` takes exactly two loops, `face_sums` exactly two); a face with a single turning loop, or two turning loops that turn the same way (mass
returns `Failed`, not a number); a torus closed in both directions (no fixture has one); a closed B-spline band
without its seam (ADR-0042 leaves B-spline faces alone); the 33 fetched NIST files; `triplet` seam-free; the
`(u, v)` scaling of spec E4-05 step 4 ([#1178]): the cut ran in raw radians against mm without a sliver, which says the
13 faces do not need it, not that a long thin band would not; a loop that winds twice, in `loop_closure`. Each is
owed by parts 1 and 2 if built, and a fixture that meets one before it is built is a stop.

**Reading.**

| What the numbers support | What they do not |
| -- | -- |
| The seam edge is not needed to mesh a full-turn face of the three files: 13 of 13 mesh, watertight under `Check::SURFACE`, within the bounds, equal to today's mesher on the Cooke, and the sphere's area within 0.116 of its bound of 400π; `boss.step`, which today's mesher refuses, meshes | The count rule breaks on Cooke solid 3 in both columns, an existing mismatch the seam does not touch; the rule holds on the other six solids |
| `rumi_brep::mass` holds each solid within the bound it has today, with a cut term; on solids 2 and 4 the cut reproduces today's seam trims exactly | Cooke solid 3's residual is worse than today's (1.961e-4 to 3.562e-4), under its bound, which the ADR's own mass kill criterion reads as a kill; the rise is `seam.patch` reading face 0's top rim as an iso-v line instead of today's cubic fit, not the cut; the term fails a face with one or three turning loops, or two that turn the same way |
| Caveat 6 of the Verdict above: the seamless cylinder and torus rules do not need a seam edge in `rumi-brep` or the mesher on these files | Case logic remains at the poles, the cut and `u0`'s anchor, as in AD's caveat 2 and 7; `query.rs`, holes across the cut, `triplet` and the NIST tier are not run; three files, 13 faces |

Row AF's kill criteria do not fire: no full-turn face failed watertightness, the cut needed no CR (the two CRs, #2077
and #2084, were on the probe's reporting), and the one count mismatch is the Cooke's known `healed` +1, present in
today's column. The ADR's own criterion on mass residual is the open reading above. The user's go or drop for parts 1 and 2 is asked on the escalation of plan [#2063]; this ADR
stays `proposed` until it is answered. **Answered 2026-11-16 (user): `go`** for parts 1 and 2, asked with Cooke solid 3's mass reading and `triplet`'s unrun seam-free column named; recorded in plan [#2063]'s Change log. The Cooke faces parts 1 and 2 change are the 9 full-turn faces of AD's Verdict
(8 cylinders and 1 cone, solid 2 face 0, solid 3 face 0, solid 4 faces 0, 2, 4, 6, 8, 10 and 12 here; entity ids #245,
#248, #251, #253, #255, #257, #259, #261, #263 there) and its 9 planes (#246 and #247, #252 to #264 even), and not its 8
B-spline faces.

### Question 3 as built (plan [#2664], roadmap row AI)

The spike's answer was built for every analytic face but a B-spline's, a torus closed in both directions (both stay
as they were; the latter is `Unsupported`, naming the surface) and a sphere zone (a band between two rims, whose file
carries a meridian seam; it keeps that file seam, `seam trims 2` on a zone of R 10 with rims at z=0 and z=5; reading it
seam-free needs a relink and pairing path that is backlog #2947). `read` gives a cylinder, cone, torus band, whole sphere,
cap and apex face no seam edge and no seam trim: a band has a rim at each end and the cut runs between them in the
mesher; the whole sphere is two one-trim `Singular` pole loops (the south one, which turns +1, is Outer; the north one Inner) and no meridian; a cap or
apex face is a rim and a one-trim pole loop, by the rim's turn, whatever its shape. A cone's off-circle rims are lifted,
not fitted. A torus band's tube range runs from the rim that turns with the face to the one against it. The mesher
joins a face's two turning loops into one ring, fixes the cut on first use in `EdgeCache`, and gives a pole vertex a
node; the sized chart takes a rim and a one-trim pole loop as they are. `SolidSummary::turns` counts the turns, and the
count rule reads edges plus turns. `plan_split` and what it calls are **kept** (the user answered `keep-splits` on
[#2796]): the spike's count rule held with 0 split edges on its three files, but `band_skew.step` and other shapes
need the splits, so O7's "seam rules gone" means the seam trims and the synthesised seams, not the rim splits. ADR-0057
names every test the row changed or removed. What the row learned beyond the spike is in `11-quirks.md` (2026-12-05,
#2689).

**Accepted as built 2026-12-06 (user):** `continue` on [#2969], M2's demo and course check, with the sphere-zone
exception above to be named in roadmap row AI.

### Reading per part

| Part | What the numbers support | What they do not |
| -- | -- | -- |
| 3 | 30 of 32 match with no ceiling (29 with nothing moved), against 24 today; 7 of those 30 carry a widened gap over `MESH_CHORD`; no kill | The widening missed the flipped copy and the loop-closure distance flagged it (201 mm); the surface copy was refused, not measured; `ftc_11_ap242-e2` needs 20 vertices moved by at most 3.75e-3 mm or a loop limit of 5e-3; `tests/gap.rs` and `off_surface_edges_widen_within_the_uncertainty` change (ADR-0011) |
| 1 and 2 | No kill under the user and no-bar readings; closed-form areas within 4.5e-8 on 21 solids; 99.1% analytic faces beyond NIST | Strict kill (2 of 6); poles keep a row; the seam rules wait on question 3 (answered for the three files in the Question 3 section above: the seam is not needed there; Cooke solid 3's mass reading is open); 56% of firings are on unmeasured solids; the probe carries case logic; the sample beyond NIST has hardly any seams |

R5's bar: 24 of 32 (75%) matched today; with part 3 the healed column becomes the read, 30 of 32 (94%), 29 (91%) with
nothing moved, against the bar of 29 (90%); the reader alone reaches at most 26 (81%) under ADR-0041.

[#1770]: https://github.com/ELEOptics/rumi/issues/1770
[#1947]: https://github.com/ELEOptics/rumi/issues/1947
[#1949]: https://github.com/ELEOptics/rumi/issues/1949
[#1994]: https://github.com/ELEOptics/rumi/issues/1994
[#2171]: https://github.com/ELEOptics/rumi/issues/2171
[#2189]: https://github.com/ELEOptics/rumi/issues/2189
[#2195]: https://github.com/ELEOptics/rumi/issues/2195
[#2204]: https://github.com/ELEOptics/rumi/issues/2204
[#2216]: https://github.com/ELEOptics/rumi/issues/2216
[#2223]: https://github.com/ELEOptics/rumi/issues/2223
[#2635]: https://github.com/ELEOptics/rumi/issues/2635
[baseline]: https://github.com/ELEOptics/rumi/issues/1995#issuecomment-6831455913
[q1 table]: https://github.com/ELEOptics/rumi/issues/2019#issuecomment-6836849555
[q1 re-run]: https://github.com/ELEOptics/rumi/issues/2023#issuecomment-6837936220
[loops]: https://github.com/ELEOptics/rumi/issues/1997#issuecomment-6839682396
[loops units]: https://github.com/ELEOptics/rumi/issues/1997#issuecomment-6840738654
[areas before]: https://github.com/ELEOptics/rumi/issues/1998#issuecomment-6840738350
[areas]: https://github.com/ELEOptics/rumi/issues/2027#issuecomment-6845600613
[cases]: https://github.com/ELEOptics/rumi/issues/2028#issuecomment-6846233720
[seeded]: https://github.com/ELEOptics/rumi/issues/2000#issuecomment-6859231731
[census]: https://github.com/ELEOptics/rumi/issues/2001#issuecomment-6846942984
[review inputs]: https://github.com/ELEOptics/rumi/issues/2002#issuecomment-6845381623
[run.sh]: https://github.com/ELEOptics/rumi/blob/f1c2f9ef72a18e76b3e952278cf066609b0200ed/agent_docs/plans/1994-import-redesign-spike/run.sh
[q1.patch]: https://github.com/ELEOptics/rumi/blob/f1c2f9ef72a18e76b3e952278cf066609b0200ed/agent_docs/plans/1994-import-redesign-spike/q1.patch
[ad_probe.rs]: https://github.com/ELEOptics/rumi/blob/f1c2f9ef72a18e76b3e952278cf066609b0200ed/agent_docs/plans/1994-import-redesign-spike/ad_probe.rs
[cases.patch]: https://github.com/ELEOptics/rumi/blob/f1c2f9ef72a18e76b3e952278cf066609b0200ed/agent_docs/plans/1994-import-redesign-spike/cases.patch
[seed.py]: https://github.com/ELEOptics/rumi/blob/f1c2f9ef72a18e76b3e952278cf066609b0200ed/agent_docs/plans/1994-import-redesign-spike/seed.py
[census.patch]: https://github.com/ELEOptics/rumi/blob/f1c2f9ef72a18e76b3e952278cf066609b0200ed/agent_docs/plans/1994-import-redesign-spike/census.patch
[#1178]: https://github.com/ELEOptics/rumi/issues/1178
[#1733]: https://github.com/ELEOptics/rumi/issues/1733
[#2063]: https://github.com/ELEOptics/rumi/issues/2063
[#2064]: https://github.com/ELEOptics/rumi/issues/2064
[#2080]: https://github.com/ELEOptics/rumi/issues/2080
[#2081]: https://github.com/ELEOptics/rumi/issues/2081
[af-2065]: https://github.com/ELEOptics/rumi/issues/2065#issuecomment-6880804176
[af-2066]: https://github.com/ELEOptics/rumi/issues/2066#issuecomment-6882352069
[af-2067]: https://github.com/ELEOptics/rumi/issues/2067#issuecomment-6883133277
[af-2068]: https://github.com/ELEOptics/rumi/issues/2068#issuecomment-6935010369
[af-2139]: https://github.com/ELEOptics/rumi/issues/2139#issuecomment-6939333831
[af-2133]: https://github.com/ELEOptics/rumi/issues/2133#issuecomment-6938373192
[af-2069]: https://github.com/ELEOptics/rumi/issues/2069#issuecomment-6936027959
[af-run.sh]: https://github.com/ELEOptics/rumi/blob/22716e7b9382727e0ddff7dec14a9e8935f040e9/agent_docs/plans/2063-seam-free-mesh-spike/run.sh
[af-seam.patch]: https://github.com/ELEOptics/rumi/blob/22716e7b9382727e0ddff7dec14a9e8935f040e9/agent_docs/plans/2063-seam-free-mesh-spike/seam.patch
[af-cut.patch]: https://github.com/ELEOptics/rumi/blob/22716e7b9382727e0ddff7dec14a9e8935f040e9/agent_docs/plans/2063-seam-free-mesh-spike/cut.patch
[af-mass.patch]: https://github.com/ELEOptics/rumi/blob/22716e7b9382727e0ddff7dec14a9e8935f040e9/agent_docs/plans/2063-seam-free-mesh-spike/mass.patch
[af-af_probe.rs]: https://github.com/ELEOptics/rumi/blob/22716e7b9382727e0ddff7dec14a9e8935f040e9/agent_docs/plans/2063-seam-free-mesh-spike/af_probe.rs
[af-readme]: https://github.com/ELEOptics/rumi/blob/22716e7b9382727e0ddff7dec14a9e8935f040e9/agent_docs/plans/2063-seam-free-mesh-spike/README.md
[#2664]: https://github.com/ELEOptics/rumi/issues/2664
[#2796]: https://github.com/ELEOptics/rumi/issues/2796
[#2969]: https://github.com/ELEOptics/rumi/issues/2969
