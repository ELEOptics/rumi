# Plan [#2171]: Analytic surfaces 1

Status: done 2026-11-19
Branch: `plan/2171-analytic-surfaces-1` PR: [#2188] Depends on: none Roadmap: `agent_docs/roadmap.md`, row AG

## Problem

The STEP reader turns every plane, cylinder, cone, sphere and torus into a rational NURBS patch whose knot parameter
is not the angle (spec E3-06, "Pcurves"; ADR-0042, Context). Rows Y to AA then recognised seams, poles and period
wraps case by case, each row about four times its planned items. ADR-0042's part 1, on the user's `go` of 2026-11-16
(AF's question 3, PR [#2071]), keeps the five analytic surfaces in their own parameters with closed-form inversion and
poles as known rows. This row builds part 1 alone, the fitted trims kept, so rows AH (trims with no fitted curve) and
AI (seam-free faces) build on surfaces whose parameter is the angle. It raises no outcome's rate: R5 stands at 32 of
32 and must stay there.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `rumi-nurbs` evaluates and inverts the plane, cylinder, cone, sphere and torus closed-form, in their own parameters | given each of the five built through its `Surface` constructor on a tilted, offset frame (a 9 x 9 grid over its box, the cone also with its apex row in the box); when the test evaluates every grid point, then inverts each from a guess half a box away; then each point satisfies the surface's implicit equation (plane `(p - o).z = 0`, cylinder lateral distance `r`, cone lateral `r + h tan a`, sphere `\|p - o\| = r`, torus `(rho - R)^2 + z^2 = r^2`) within `NURBS_ORACLE` relative to `max(1, size)`; each inversion lands within `INVERT_POINT` of its point; each grid point lies on today's rational patch over the same box (`cylinder_patch`, `cone_patch`, `apex_cone_patch`, `sphere_patch`, `torus_patch`: its `invert` lands within `INVERT_POINT`), as a point set, not matched by parameter (review 2026-11-17 finding 9); the plane, sphere and torus also equal truck-geometry 0.5's `Plane`, `Sphere` and `Torus` at the same parameters, once their parametrisation is mapped (read from truck's source first) | `closed-form` the implicit equations; `closed-form` Piegl and Tiller A7.1, A8.1 (`analytic.rs`'s patches); `reference` truck-geometry 0.5 `Plane`, `Sphere`, `Torus` (E1-05's dev-dependency; review 2026-11-17 finding 11) | `crates/rumi-nurbs/tests/analytic.rs::plane_cylinder_and_sphere_are_closed_form`, `::cone_and_torus_are_closed_form` |
| O2 | Poles and the apex are known rows, with no sampled search | given a sphere whose box reaches `v = -pi/2` and `+pi/2`, one cut short of both, a cone whose box reaches its apex row and one that stops short; when the test asks each surface for its poles and inverts each pole point; then the poles are exactly the rows `v = +-pi/2` and `v = -r / tan a` (the apex, in `rumi-nurbs`'s frame; the reader reframes a cone at its apex, so there it is `v = 0`), equal as `f64`, none on the cut-short boxes, and each pole point inverts to its row with the guess's `u`, `Ok`, not `Error::Inversion` | `closed-form` the sphere's and cone's parametrisation (ISO 10303-42 `spherical_surface`, `conical_surface`) | `crates/rumi-nurbs/tests/analytic.rs::sphere_poles_are_known_rows`, `::poles_and_apex_are_known_rows` |
| O3 | `rumi_step::read` builds every plane, cylinder, cone and torus face on its own surface, sphere faces on today's patch until row AH ([#2189]), and every file reads and matches as it did | given every committed fixture (`fixtures/step/*.step`, the Cooke among them) and the committed NIST tier (`fixtures/step/nist/*.stp`); when `read` runs at `IMPORT_BOOLEAN` (the Cooke at its fixture tolerance, as `fixtures.rs` reads it); then per file and per kind the count of faces on each analytic surface equals the count of its `ADVANCED_FACE`s whose `face_geometry` is that entity, the `SPHERICAL_SURFACE` faces counted on the rational patch instead (the 8 NIST files 1277 faces, 1247 analytic, 30 B-spline ([#2194]); the Cooke 26, 18, 8), no plane, cylinder, cone or torus face is on a NURBS patch, `rumi-validate`'s B-rep checks pass on every solid, the faces counted from those reachable from the solids read (the reader makes one face per `ADVANCED_FACE`, `topology.rs:1322`); and the suites that compare with OCCT and Onshape (`crates/rumi-step/tests/fixtures.rs`, `coverage.rs`, `corpus.rs::scores_a_tier_of_fixtures`, `queries.rs`, `crates/rumi-mesh-surf/tests/fixtures.rs`, `periodic.rs`, `crates/rumi-validate/tests/*`) stay green with no existing assertion changed (`scripts/check-immutable.sh`) | `spec` ISO 10303-42 entity names, each face's surface read by reference from the file; `fixture` ADR-0042's census table (entity references at `bfcd262`); `reference` OCCT through the existing suites' records | `crates/rumi-step/tests/analytic.rs::plane_and_cylinder_faces_read_to_their_own_surfaces`, `::every_analytic_face_reads_to_its_own_surface` |
| O4 | The corpus still matches 32 of 32 | given the 33 fetched NIST files (`python3 tools/corpus/fetch.py`, OCCT records by `record_oracle`); when Facts' command `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture` runs at the plan's last head; then the print reads 32 of 32 `Matched` by `read`, OCCT-refused 1, and the line stands in the roadmap's Facts with the date, machine, head and Gmsh version | `reference` OCCT through Gmsh's `occ` kernel (`rumi_mesh_gmsh::step_import`, ADR-0004), R5's oracle | the scoreboard print (a measurement: the fetched tier is not committed, so the gate cannot run it) |
| O5 | The specs, the conventions and the ADR say what the code does | given spec E1-06's Surface row, spec E3-06's five surface-entity rows, `CONVENTIONS.md`'s parameter-domain clause and ADR-0042's part 1; when the user reads them; then they describe the analytic kinds as built, the user has approved the spec and convention amendment on its issue (ADR-0012), and ADR-0042 stays `proposed` with part 1 rewritten to what was built | `user` the approval on the spec issue | the spec issue's approval comment |

## Non-goals

- Trims with no fitted curve, the period fixed by continuity, the integer closure test, rows Y to AA's case rules out of `topology.rs`, spec E4-05: row AH.
- The reader's sphere arm (sphere faces on `Surface::sphere`, the box snapped to its poles): row AH, whose curve-free trims make the whole sphere's seam fit moot (spike [#2172], [#2189]). `Surface::sphere` is still built and tested in `rumi-nurbs`.
- A full-turn face with no seam edge, the mesher's cut, `boss.step` meshing ([#2064]): row AI.
- Surfaces unbounded in their periodic direction as the stored domain: each analytic surface keeps the box it is built over (the face's range, as today's patch), so no consumer changes; AH and AI widen it when trims leave it.
- A `kind()` switch in `mass.rs`, `query.rs`, `PcurveOnEdge` or `rumi-mesh-surf`'s `face.rs`: they read the analytic surfaces through `Surface`'s existing methods (Constraints); a consumer that needs one is a CR.
- Exact segment trims on an analytic surface (an angle-parametrised circle curve): AH's trims carry no curve at all, which makes it moot; AG fits them.
- `triplet`'s mass residual with exact trims (ADR-0042 question 2): part 2's, row AH.
- Spec E3-05's and E4-05's "knot range" wording: it reads through the amended `CONVENTIONS.md` clause; E4-05 is AH's amendment.
- A new `rumi-core::tolerance` constant or `rumi-validate` check: none needed, and both are on plan [#1772]'s Files (the roadmap's Order paragraph).
- Exposing the in-house import to a tool: the user's, at the next interactive `/roadmap` (roadmap Order, finding 12).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#1790] | related | the containment polygon's samples per pcurve span; this row keeps every pcurve as it is fitted, so the split `rumi-step` makes stays |
| [#800] | related | the NURBS budget test's net sizes; the analytic kinds add no net, the test is unchanged |
| [#886] | related | `pcurve.rs`'s error mapping; this row touches only `poles` there |
| [#1933] | related | pole membership by `COINCIDENT` against edge tolerance; row AH's (its roadmap row) |
| [#1003], [#1648], [#1733], [#1734], [#1745] | related | seam, tube-cut and apex case rules of rows Y to AA; rows AH and AI remove them |
| [#2064], [#2080], [#2081] | related | row AI's |

## Constraints and assumptions

- Row base: `main` at `e777285`; R5 at 32 of 32 by `read` (row AE's Facts, head `f523dd6`).
- `rumi_nurbs::Surface`'s fields are private and its public methods are `new`, `degrees`, `domains`, `spans`,
  `is_rational`, `evaluate`, `partials` and `invert` (`crates/rumi-nurbs/src/lib.rs:229-430`,
  `inversion.rs:84`). An analytic kind inside `Surface` keeps every `Surface::new` caller and every existing test
  compiling; the public change is additive (constructors and an accessor). phos-core names no rumi geometry crate
  (roadmap Risks, 2026-11-13), so no paired PR.
- The read path builds non-plane analytic surfaces in one place, `Quadric::patch` and `cone_surface`
  (`crates/rumi-step/src/geometry.rs:977`, `:1142`), called from `topology.rs:1387` (the whole sphere) and `:2661`
  (`periodic_surface`); planes in `Geometry::face_plane` (`geometry.rs:369`, from `topology.rs:1203`). Today's
  patch has the face's range as its domain, angle-exact at its knots.
- An analytic surface that answers `domains`, `spans`, `degrees` and `is_rational` as the patch it replaces (the
  same box, the quarter-turn breaks, degree 2 in an angle direction, a plane `(1, 1)` and not rational) leaves
  `mass.rs:552-566` (Gauss order), `query.rs:712` and `pcurve.rs:690` (plane detection), `face.rs:43`, `refine.rs:61`,
  `builder.rs:216` and `query.rs:97` (boxes) on their code paths (plan critic, 2026-11-17, read them). It does not leave
  `periodic_trims` exact: a circle rim is a straight pcurve and a seam a straight `v` segment, exact only because the
  edge's rational arc shares the patch's knots (`topology.rs:2676-2679`); `PcurveOnEdge` compares at the same fraction
  of trim and edge (`builder.rs:285-325`, spec E1-06), so on an angle surface a segment drifts off its edge between
  knots (about 0.016 r mm at a quarter span's quarter, critic's arithmetic), and the sphere octant's one-span meridians
  would fail `a_sphere_octant_maps_its_pole_as_a_singular_trim`. The plan fits those segments, as `periodic_trims`
  already fits the torus's and the synthesised sphere seam (`:2909-2911`); the spike measures the cost first.
- Nothing matches on `Error::Inversion` at a pole (`pcurve.rs`, `topology.rs`, `query.rs`, `rumi-mesh-surf`), so a
  pole that inverts `Ok` changes no caller.
- The `geometry.rs` inline tests (`toroidal_surface_reads_as_a_torus_quadric`, `cone_*`, `plane_frame_is_right_handed`)
  evaluate at the box's ends, at `u = 0` or at a single span's centre, where the patch is angle-exact, so they stay green unchanged; one that does not is a stop (ADR-0011).
- `pcurve.rs`'s `poles` (`:61`) finds collapsed rows by sampling five points per box end with `COINCIDENT`; for an
  analytic surface it takes the known rows instead, and keeps sampling for a B-spline's repeated row.
- truck-geometry 0.5 (`[dev-dependencies]` of `rumi-nurbs`) has `Plane`, `Sphere` and `Torus` in
  `src/specifieds/`, each with `ParametricSurface` and `SearchParameter`; its sphere and torus are axis-aligned at a
  centre, so the test maps frames. Verify their parametrisation in the crate source before writing the comparison
  (`agent_docs/knowledge/05-ai-failure-modes.md` [#8]). No new dependency.
- Rows of this shape ran about four times their planned items (roadmap Facts); the kill row AG / R5 fires at four times.

## Decisions

- ADR-0042 (`proposed`): part 1 is this row; the last item rewrites its part 1 to what was built, and it stays
  `proposed` until row AI accepts it (roadmap). Its supersession in part of ADR-0003 ("every surface kind is a NURBS
  surface") takes effect at that acceptance; until then spec E1-06's amendment, approved by the user, carries it.
- ADR-0009: no bare `f64` in a public signature; the constructors take `Frame`, `Length` and `Param`.
- ADR-0011: no existing assertion, tolerance or expected value changes; the acceptance tests are new files.
- ADR-0012: the spec amendment is approved by the user on its issue before the code that rests on it (M1, first item).
- No new ADR: the one choice with an alternative (the analytic kinds inside `Surface`, answering as the patch they
  replace) is part 1's shape, recorded in ADR-0042's rewrite and the spec.

Core changes, approved with this plan:

- `agent_docs/specs/E1-06-onbrep-port.md`: the Surface row (an analytic kind beside NURBS; what `domains`, `spans`,
  `degrees`, `is_rational`, `poles` and `invert` answer for it, and whether `evaluate` accepts a parameter outside the box).
- `agent_docs/specs/E3-06-step-reader.md`: the `PLANE`, `CYLINDRICAL_SURFACE`/`CONICAL_SURFACE`/`SPHERICAL_SURFACE`
  and `TOROIDAL_SURFACE` rows (the analytic surface, not the patch) and the `Pole` rule's known rows.
- `CONVENTIONS.md`: the parameter-domain clause gains the analytic case.
- `agent_docs/adr/0042-import-topology-analytic-surfaces-measured-gaps.md`: part 1 rewritten, still `proposed`.
- Spec E3-06's "Poles, seams, the whole sphere" text: segment trims on an analytic surface are fitted (`topology.rs`, not Core, carries it).
- `rumi_nurbs::Surface`'s public API: additive constructors, `analytic()` and `poles()`.

## Milestones

### M1: plane, cylinder and sphere in their own parameters, read end to end ✅ done 2026-11-18 GitHub: `P2171 M1: Plane, cylinder and sphere`

Demo: the spike's table on its issue; `cargo test -p rumi-nurbs --test analytic` and
`cargo test -p rumi-step --test analytic -- --nocapture`, the second printing per file the plane and cylinder faces
counted from the file and from the B-rep, and the sphere faces on their patch; `cargo test -p rumi-step -p rumi-mesh-surf -p rumi-validate` green with
no test file but the two new ones changed (`fixtures.rs::mass_properties_match_the_oracle` and
`topology::tests::a_sphere_octant_maps_its_pole_as_a_singular_trim` named in the output); and O4's scoreboard command
at M1's head, 32 of 32 (the kill row AG / R5 read early: 567 of 758 periodic NIST faces are cylinders). The demo
comment carries part 1's verdict for the skeleton; ADR-0042 stays `proposed` (roadmap: AI accepts it).
Proves: O1 (plane, cylinder, sphere), O2 (the sphere), O3 (plane, cylinder; sphere faces on their patch), O5 (the approval).

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2172] | Spike, timeboxed to one session: in a scratch copy outside the tree (as AD's and AF's), the analytic plane, cylinder and sphere behind `Surface`, the segment trims of `periodic_trims` (`Horizontal` circles, `Vertical` seams) fitted with `pcurve::fit_from`; run the `rumi-step`, `rumi-mesh-surf` and `rumi-validate` suites and the fetched scoreboard; report each existing assertion that goes red and each fixture's mass residual before and after, as an issue comment | spike before the spec because a segment pcurve is exact today only since the edge's rational arc shares the patch's knots (`topology.rs:2676-2679`), which an angle surface breaks, and fitting is the one fix inside the row; considered writing the spec first and testing in M1's code, which would approve a contract the code may contradict (plan critic, finding 2) | none in the tree (an issue comment) | the comment's table; a red existing assertion is the kill row AG / R5's signal, asked by the orchestrator |  |
| [#2173] | Amend spec E1-06's Surface row, spec E3-06's surface-entity rows (`SPHERICAL_SURFACE` stays on its patch until row AH, [#2189]), its "Poles, seams, the whole sphere" text (segment trims on an analytic surface are fitted) and `Pole` rule, and `CONVENTIONS.md`'s parameter-domain clause, from the spike's numbers; the user approves on the issue | forced (ADR-0012: an approved spec is amended and approved before the code that rests on it; `CLAUDE.md` Core) | `agent_docs/specs/E1-06-onbrep-port.md`, `agent_docs/specs/E3-06-step-reader.md`, `CONVENTIONS.md` | the user's approval comment on the issue | [#2172] |
| [#2174] | O1, O2 and O3 acceptance tests for the plane, cylinder and sphere, skipped; the census counts only faces reachable from the solids read, its totals confirmed at the plan's base head | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-nurbs/tests/analytic.rs`, `crates/rumi-step/tests/analytic.rs` | `plane_cylinder_and_sphere_are_closed_form`, `sphere_poles_are_known_rows`, `plane_and_cylinder_faces_read_to_their_own_surfaces` (ignored, citing this item) | [#2173], [#2175] (CR [#2191]) |
| [#2175] | `Surface::plane`, `Surface::cylinder`, `Surface::sphere`: closed-form `evaluate` and `partials`; `domains`, `spans`, `degrees`, `is_rational` as the patch each replaces; `Surface::analytic()` names the kind and frame; `Surface::poles()` returns the known rows in the box; `Surface` keeps `PartialEq` | an internal kind enum in `Surface` because every `Surface::new` caller, every consumer and every existing test then compile and run unchanged; considered a separate analytic type with a `rumi-brep` face-surface enum, which changes `add_surface`'s signature and every consumer's surface read (6 files) for no outcome of this row | `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/src/own.rs` (new), `crates/rumi-nurbs/README.md` | `own::tests::{sphere_partials_match_differences, sphere_poles_are_exact_rows}`, `lib::tests::cylinder_answers_as_its_patch` | [#2173] |
| [#2176] | Closed-form `invert` for the plane, cylinder and sphere; a pole inverts to its row with the guess's `u` | closed form (projection, `atan2` about the axis, latitude) because ADR-0042 part 1 asks it and a pole is a known row (O2); considered Newton, which already runs on `partial_rows` but leaves `Error::Inversion` at a pole and the sampled start grid | `crates/rumi-nurbs/src/inversion.rs`, `crates/rumi-nurbs/src/own.rs` | `own::tests::{cylinder_inverts_any_turn_into_its_box, sphere_pole_inverts_to_its_row}` | [#2175] |
| [#2193] | `crates/rumi-nurbs/README.md` describes `invert` as built after [#2176]: closed form on the plane, cylinder and sphere, a pole `Ok` at its row; Newton only on a patch (CR [#2192], stale doc) | in the README because it is the crate's record of its key types (`CLAUDE.md`, Workflow); considered folding it into [#2181]'s README edit, which leaves M1's README wrong at its demo | `crates/rumi-nurbs/README.md` | none (a doc): `scripts/check.sh --fast` green | [#2176] |
| [#2177] | `periodic_trims` fits its segment trims (`Horizontal` circles, `Vertical` seams) with `pcurve::fit_from` on an analytic surface, as it already does for the torus and the synthesised sphere seam (`topology.rs:2909-2911`); a patch keeps its segments | at the one place that writes them because the spike measured it; considered an angle-parametrised circle `Curve3D` and `Curve2D` kind, which keeps the segments exact but touches every `spans()` consumer of a curve and is undone by AH's trims with no curve | `crates/rumi-step/src/topology.rs`, `agent_docs/knowledge/11-quirks.md` | `topology::tests::a_cylinder_rim_on_an_angle_surface_lies_on_its_edge` (`PcurveOnEdge` at 64 samples, not 8) | [#2175], [#2176] |
| [#2196] | The analytic kinds' `evaluate` and `partials` take a parameter within `KNOT_ROUND_OFF` of a box end as that end, as `span_index` does for a patch (CR \[#2195\]: [#2178]'s switch turned 19 `rumi-step` tests red, "the surface does not evaluate at the pcurve") | in `analytic_rows` because spec E1-06 says an analytic kind refuses a parameter outside its box "as for a patch", and a patch takes round-off as its end; considered wrapping each pcurve into the box in the reader, which touches every consumer that evaluates a pcurve and leaves the kinds unlike their patches | `crates/rumi-nurbs/src/own.rs` | `own::tests::analytic_box_takes_knot_round_off_as_a_patch_does` | [#2177] |
| [#2178] | `face_plane` and the cylinder arm of `Quadric::patch` build the analytic surfaces; the sphere arm keeps its patch (row AH, [#2189]) | at the constructors because every face reaches its surface through them (`topology.rs:1203`, `:1387`, `:2661`); considered per-builder changes in `topology.rs`, which are AH's | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/README.md` | `geometry::tests::plane_and_cylinder_read_analytic` | [#2177], [#2196] (CR [#2195]) |
| [#2179] | Unskip the M1 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them) | the two test files | all green | [#2172], [#2173], [#2174], [#2175], [#2176], [#2177], [#2178], [#2193], [#2196] |
| [#2202] | `pcurve::fit_from` checks its gap at 64 samples; `a_cylinder_rim_on_an_angle_surface_lies_on_its_edge` asserts `IMPORT_BOOLEAN` at 65 samples; a quirk entry corrects [#2177]'s "`build()` widens that edge" (CRs [#2197], [#2198], [#2199], review M1 round 1) | in `fit_from` because it is where the fit decides it is close enough, and every fitted trim (cylinder, torus, synthesised seam) gains the dense bound; considered widening the edge in `build()` to the dense gap, which keeps the fit 91 times off and moves the cost into `rumi-brep`, outside the row | `crates/rumi-step/src/pcurve.rs`, `crates/rumi-step/src/topology.rs`, `agent_docs/knowledge/11-quirks.md` | `topology::tests::a_cylinder_rim_on_an_angle_surface_lies_on_its_edge` (`fitted <= tol` at 65 samples) | [#2179], [#2206] (CR [#2204]), [#2209] (CR [#2207]) |
| [#2206] | Spec E3-06's pcurve step 4 accepts a fit at 65 samples `s = k/64` (E1-06's `PcurveOnEdge` samples and their midpoints among them), CR [#2204]'s text, accepted by the user on [#2205] | forced (ADR-0012: an approved spec is amended before the code that rests on it; [#2202] contradicts step 4's 8 samples and midpoints); considered widening each edge in `build()` to its dense gap, which leaves the spec as is but moves the fix into `rumi-brep`, outside the row | `agent_docs/specs/E3-06-step-reader.md` | the user's `accept` on [#2205] of the proposed text; `scripts/check.sh --fast` green | [#2179] |
| [#2209] | With [#2202]'s 65-sample check, triplet solid 0's face 5 meshes: diagnose in a scratch copy the uv `cdt.insert` refuses (`TooSmall`), fix it at its source, record spade's `TooSmall` as a quirk (CR [#2207], [#2202]'s gate red at `rumi-mesh-surf` `fixtures.rs:266` and `:103`) | at the source the diagnosis finds because CR [#2207] asks it there and changes no tolerance or assertion; considered `build()` widening each edge to its dense gap (review M1 round 1, finding 1), in `rumi-brep`, outside the row | `crates/rumi-step/src/pcurve.rs` or `crates/rumi-mesh-surf/src/face.rs`, `agent_docs/knowledge/11-quirks.md` | `face::tests::a_sub_minimum_uv_coordinate_inserts` or `pcurve::tests::fit_from_writes_no_sub_minimum_uv` (at the source) | [#2206] |
| [#2214] | `crates/rumi-step/README.md` and the `pcurve::fit` rustdoc state [#2202]'s check: 65 fractions `s = k/64` (CR [#2210], review M1 round 2, stale doc) | in the README and the rustdoc because they are the crate's record of `fit` and its public doc; considered the spec alone, which neither cites | `crates/rumi-step/README.md`, `crates/rumi-step/src/pcurve.rs` (doc comment) | none (a doc): `scripts/check.sh --fast` green | [#2202] |
| [#2212] | `refine.rs`'s refinement insert goes through `insert_uv`, moved beside `Cdt` (review M1 round 2, backlog finding 3) | one snap for every `cdt.insert` in the crate because spade's `TooSmall` refuses any sub-minimum coordinate; considered leaving `refine.rs` unsnapped, which today cannot be hit but is one midpoint away | `crates/rumi-mesh-surf/src/refine.rs`, `crates/rumi-mesh-surf/src/face.rs`, `agent_docs/knowledge/11-quirks.md` | `refine::tests::a_refinement_point_under_spade_minimum_inserts` | [#2209] |
| [#2213] | `a_cylinder_rim_on_an_angle_surface_lies_on_its_edge` asserts `straight > tol` on the rim trims, as its comment says (review M1 round 2, backlog finding 4) | an added assertion because the comment's claim is the test's property; considered dropping the claim, which loses why the rim is fitted | `crates/rumi-step/src/topology.rs` | `topology::tests::a_cylinder_rim_on_an_angle_surface_lies_on_its_edge` | [#2202] |
| [#2215] | `a_cylinder_rim_on_an_angle_surface_lies_on_its_edge` counts the trims that take its `straight > tol` branch and asserts 2, boss.step's two rims (review M1 round 3, backlog finding 1) | a count after the loop because a branch no trim takes passes silently; considered matching trim ids 450 and 196, which ties the test to boss.step's numbering | `crates/rumi-step/src/topology.rs` | `topology::tests::a_cylinder_rim_on_an_angle_surface_lies_on_its_edge` | [#2213] |
| [#2221] | `pcurve::gap` starts its inversion off a pole-row guess: the previous sample's inverse, else `face.grid_guess(p)` (kill-row escalation [#2216], `continue`) | another start because the pcurve's uv at a sample can sit on the pole row while its edge point does not, and Newton's Jacobian is singular there; considered reverting [#2202]'s 65 samples, which reopens CRs [#2197] and [#2198] | `crates/rumi-step/src/pcurve.rs` | `pcurve::tests::gap_starts_off_a_pole_row_guess` |  |
| [#2224] | The `invert` call `read` reaches on `nist_ftc_06_asme1_ap242-e2.stp` starts off a pole-row guess: pin the site, then every fallback guess checked off the pole row (kill-row escalation [#2223], `continue`) | at the pinned site because [#2221]'s `gap` start did not reach the refusal; considered reverting [#2202]'s 65 samples, which reopens CRs [#2197] and [#2198] | `crates/rumi-step/src/pcurve.rs` (the pinned site: `invert_samples`) | `pcurve::tests::invert_samples_starts_off_a_pole_row_guess` |  |
| [#2228] | `gap`'s first-sample fallback is `grid_guess_off_poles(p, Some(tol))`, as [#2224]'s `invert_samples` (CR [#2225], review M1 round 5) | the same fallback as [#2224] because plain `grid_guess` can return a pole-row node; considered making `grid_guess` itself skip poles, which changes `invert_point` and `crossing` ([#2226], undecided) | `crates/rumi-step/src/pcurve.rs` | `pcurve::tests::gap_first_sample_starts_off_a_pole_row_guess` |  |
| [#2203] | `crates/rumi-nurbs/README.md` names analytic `evaluate`'s `KNOT_ROUND_OFF` slack (CR [#2200], review M1 round 1) | in the README because it is the crate's record of its key types; considered leaving it to spec E1-06's "as for a patch", which the README does not cite | `crates/rumi-nurbs/README.md` | none (a doc): `scripts/check.sh --fast` green | [#2196] |

### M2: cone and torus, the apex as a known row, measured and written down ✅ done 2026-11-19 GitHub: `P2171 M2: Cone, torus and corpus`

Demo: the same two commands, now printing all five kinds per file with the 8 NIST files' totals (1277, 1247, 30)
and the Cooke's (26, 18, 8), `poles_and_apex_are_known_rows`'s rows, the full suites green as in M1, the scoreboard
print (32 of 32) and its line in the roadmap's Facts, and ADR-0042's part 1 as built.
Proves: O1, O2, O3, O4, O5.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2180] | O1, O2 and O3 acceptance tests for the cone and torus, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-nurbs/tests/analytic.rs`, `crates/rumi-step/tests/analytic.rs` | `cone_and_torus_are_closed_form`, `poles_and_apex_are_known_rows`, `every_analytic_face_reads_to_its_own_surface` (ignored) | [#2179], [#2181], [#2182] |
| [#2181] | `Surface::cone` (apex row allowed) and `Surface::torus`: closed-form `evaluate` and `partials`, answering as their patches; `poles()` returns the apex row | the apex row from the parametrisation because ADR-0042 part 1 and the kill row AG / R5 forbid a sampled search; considered sampling the box ends as `pcurve.rs` does, the rule this row replaces | `crates/rumi-nurbs/src/own.rs`, `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/README.md` | `own::tests::{torus_partials_match_differences, apex_is_an_exact_row}` | [#2179] |
| [#2182] | Closed-form `invert` for the cone and torus; the apex inverts to its row with the guess's `u` | closed form (`atan2` about the axis, then the height or the tube angle) because the apex is a known row (O2); considered Newton, as M1's item | `crates/rumi-nurbs/src/inversion.rs`, `crates/rumi-nurbs/src/own.rs` | `own::tests::{apex_inverts_to_its_row, torus_inverts_across_its_tube_cut}` | [#2181] |
| [#2237] | `crates/rumi-nurbs/README.md` describes `invert` as built after [#2182]: closed form on the cone and torus, the apex `Ok` at its row (CR [#2236], stale doc) | in the README because it is the crate's record of its key types (`CLAUDE.md`, Workflow); considered folding it into [#2185], which leaves the README wrong until the milestone's last item | `crates/rumi-nurbs/README.md` | none (a doc): `scripts/check.sh --fast` green | [#2182] |
| [#2183] | `pcurve.rs`'s `poles` takes an analytic surface's known rows; a B-spline keeps the sampled test | forced (ADR-0042 part 1: poles are known rows; kill row AG / R5) | `crates/rumi-step/src/pcurve.rs` | `pcurve::tests::analytic_sphere_and_apex_poles_are_known_rows` | [#2181] |
| [#2184] | `Quadric::patch`'s cone and torus arms and `cone_surface` (the apex cone, reframed at its apex by `frame_along_axis` as today, so the reader's apex row is `v = 0`) build the analytic surfaces | at the constructors, as M1's item, because `periodic_surface` reaches them there; considered per-builder changes in `topology.rs`, AH's | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/README.md` | `geometry::tests::cone_and_torus_read_analytic` | [#2181], [#2182], [#2183] |
| [#2185] | Unskip the M2 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them) | the two test files | all green | [#2180], [#2181], [#2182], [#2183], [#2184], [#2237] |
| [#2186] | Re-run the scoreboard on the fetched tier and put its line in the roadmap's Facts | forced (the row's exit: the scoreboard re-run at the row's end stands in Facts); `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture` prints `32 of 32 matched` | `agent_docs/roadmap.md` | the print, on the issue (a measurement) | [#2185] |
| [#2187] | Rewrite ADR-0042's part 1 to what was built (the kinds inside `Surface`, the box, the patch's answers, the known rows, the fitted segment trims, the spike's and M1's numbers); the ADR stays `proposed` | forced (the row's exit; `workflow.md`, Plans: the skeleton's ADR is rewritten to what was built) | `agent_docs/adr/0042-import-topology-analytic-surfaces-measured-gaps.md` | read by the user with the PR (O5) | [#2186] |
| [#2256] | Drop `rumi_nurbs::Error::NotImplemented` and `analytic_invert`'s `Result`, left by [#2181] after [#2182] built every arm (CR [#2252], review M2 round 1) | removed because nothing constructs it and closed-form invert never fails; considered keeping it for a future kind, which `Error`'s `#[non_exhaustive]` already allows | `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/src/own.rs`, `crates/rumi-nurbs/src/inversion.rs`, `crates/rumi-nurbs/README.md` | none (dead code): existing suites green |  |
| [#2254] | `Quadric::patch`, `Geometry::cone` and `cone_surface` rustdoc name the analytic cone and torus (backlog, review M2 round 1) | in the rustdoc because [#2184] changed what the arms build; considered folding it into [#2256], a different crate | `crates/rumi-step/src/geometry.rs` | none (rustdoc): `scripts/check.sh --fast` green |  |
| [#2255] | The two acceptance test files drop their "Skipped until [#2179]" and "[#2185]" comments (backlog, review M2 round 1) | comments only, no assertion changes, so no ADR; considered leaving them, which misdescribes running tests | `crates/rumi-nurbs/tests/analytic.rs`, `crates/rumi-step/tests/analytic.rs` | none (comments): `scripts/check.sh --fast` and `check-immutable.sh` green |  |
| [#2259] | Specs E1-06 (Surface row: the apex cone's `v = 0`, a radius cone reaching its apex refused; the cone's and torus's invert) and E3-06 (the apex cone an analytic `Surface::cone` reframed at its apex) say what M2 built (CR [#2253], review M2 round 1, the user's `accept` on [#2258]) | CR [#2253]'s proposed text because the user approved it as written; considered folding in backlog [#2201] (E3-06:125,128), outside the CR | `agent_docs/specs/E1-06-onbrep-port.md`, `agent_docs/specs/E3-06-step-reader.md` | none (a spec): `scripts/check.sh --fast` green |  |
| [#2260] | `cone_surface` and `Geometry::cone` rustdoc drop their last "patch" phrases (backlog, review M2 round 2) | in the rustdoc because [#2184] changed what the arms build and [#2254] missed two phrases; considered leaving them, which misnames what refuses the half angle | `crates/rumi-step/src/geometry.rs` | none (rustdoc): `scripts/check.sh --fast` green |  |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| Fitting the segment trims raises a mass residual past an analytic fixture's bound (`MASS_OCCT_REL`, 1e-10) or a fit refuses (`PcurveFit`, a closure gap) | an existing assertion red or a file refused: the kill row AG / R5 | the spike runs the suites and the scoreboard before the spec; today's fitted torus and sphere seams hold the sphere at 4.3e-16 (ADR-0042, AF's mass table), the evidence that fits can pass; a red is the kill row's ask, not a tolerance change |
| Mass integrated on the analytic surface moves past a bound (the sphere's 1e-10, `MASS_OCCT_REL`) | an existing assertion red, which this row may not change | same spans and Gauss order as the patch (Constraints); a red mass test is a stop and a CR, not a tolerance change |
| `topology.rs` reads a patch's knot parameter somewhere else than `periodic_trims` (rows Y to AA, 6969 lines) | items grow | the spike runs every suite on the angle surfaces first and names each red; a change past the planned files is a CR; rows of this shape ran four times their items, the kill row's bound |
| truck's sphere and torus parametrisation differs from ISO 10303-42's | O1's truck comparison maps the wrong parameters | read truck's `specifieds/sphere.rs`, `torus.rs` and `plane.rs` before the test; the point-set and implicit-equation checks do not depend on it |
| Plan [#1772] (row AB) changes a shared file | a merge conflict | none shared (roadmap Order: AB's Files are `rumi-mesh-tet`, `rumi-validate`'s Delaunay check, spec E4-08, `tolerance.rs`, ADRs 0043 and 0044); this plan adds spec E3-06, which AB does not touch |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-11-17 headless: planned row AG with no interview; outcomes, oracles and Non-goals from the row, its note and the Order paragraph (row: Choose, add or reorder rows).
- 2026-11-17 headless: spec E3-06's surface-entity rows and `Pole` rule added to the spec item beside E1-06, because the reader stops building the patches E3-06 names; one approval for both (row: Choose, add or reorder rows).
- 2026-11-17 headless: the analytic kinds live inside `rumi_nurbs::Surface` and answer `domains`, `spans`, `degrees` and `is_rational` as the patch they replace, so no consumer file is on the plan (`mass.rs`, `query.rs`, `PcurveOnEdge`, `face.rs` are reached through the existing suites) (row: Choose, add or reorder rows).
- 2026-11-17 headless: issue buckets: none absorbed or superseded; [#1790], [#800], [#886], [#1933], [#1003], [#1648], [#1733], [#1734], [#1745], [#2064], [#2080], [#2081] related (row: Choose, add or reorder rows).
- 2026-11-17 headless: plan critic (fable): finding 1 (segment trims exact only by shared knots, `topology.rs:2676-2679`) accepted: a spike first, the spec after it, a `topology.rs` item fitting the segments, the sphere moved into M1; the angle-parametrised circle curve rejected (undone by AH's curve-free trims), merging AG with AH rejected (a roadmap change; the kill row asks it if the spike goes red) (row: Choose, add or reorder rows).
- 2026-11-17 headless: critic findings 2 to 9 accepted: spec after the spike; the scoreboard run at M1's demo and M3 folded into M2; the sphere box snapped to its pole within `COINCIDENT / r`; the apex row stated per frame; the census over reachable faces, confirmed at the base; `11-quirks.md` on the `topology.rs` item; `quadric.rs` renamed `own.rs` (`rumi-step` has a `Quadric`); part 1's skeleton verdict in M1's demo comment, ADR still `proposed` per the roadmap (row: Choose, add or reorder rows).
- 2026-11-17 headless: plan approved after the critique, with no contested Approach cell left (row: Choose, add or reorder rows).
- 2026-11-17 [#2189] (user): keep
- 2026-11-17 headless: applied [#2189]'s `keep`: O3 counts sphere faces on their patch; [#2173]'s E3-06 sphere row and [#2178]'s sphere arm and pole snap move to row AH; [#2174]'s census test renamed `plane_and_cylinder_faces_read_to_their_own_surfaces`; `Surface::sphere` ([#2175], [#2176]) unchanged (row: changing an oracle or acceptance test, answered by the user on [#2189]).
- 2026-11-17 [#2190] (user): approve
- 2026-11-17 headless: CR [#2191] accepted: [#2174]'s acceptance tests call `Surface::{plane, cylinder, sphere}`, `analytic()` and `poles()`, so [#2174] runs After [#2175], which adds them. No stub item. The tests stay skipped and red before [#2176] to [#2178] (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-17 headless: [#2175] keeps a one-word change outside its Files, `analytic.rs`'s `axes` made `pub(crate)` for `own.rs`, instead of duplicating it; its tests were sent back once to replace inline epsilons with `NURBS_ORACLE`, `NURBS_FD_STEP` and `NURBS_FD_ORACLE` (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-17 headless: CR [#2192] accepted (stale doc `crates/rumi-nurbs/README.md:26`, from [#2176]'s worker): new item [#2193] in M1, After [#2176]; [#2179] runs After it (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-17 [#2194] (user): 1277
- 2026-11-17 headless: applied [#2194]'s `1277`: O3 and the M2 demo give the 8 NIST files 1277 faces, 1247 analytic, 30 B-spline, counted from the faces reachable from the solids read (the 1278th `ADVANCED_FACE` is an `OPEN_SHELL` under a `SHELL_BASED_SURFACE_MODEL` in `nist_ctc_05_asme1_rd.stp`); `crates/rumi-step/tests/analytic.rs` unchanged (row: changing an oracle or acceptance test, answered by the user on [#2194]).
- 2026-11-17 headless: CR [#2195] accepted ([#2178]'s switch turned 19 existing `rumi-step` tests red, "the surface does not evaluate at the pcurve"; the analytic box check is strict where a patch takes `KNOT_ROUND_OFF`): new item [#2196] in M1, After [#2177]; [#2178] and [#2179] run After it. The first CR on the analytic surface types under kill row AG / R5, which fires only if a fixture still refuses after it (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-17 headless: review M1 round 1 (4 blocking, 1 backlog): CRs [#2197], [#2198], [#2199] (fitted cylinder trims up to 91 times past their edge tolerance between `fit_from`'s 17 samples; the rim test's bound copied from the code; a quirk saying `build()` widens the edge) accepted into one item, [#2202]; CR [#2200] (README omits [#2196]'s slack) accepted as [#2203]; finding 5 (spec E3-06 rows name M2's constructors) and the reviewer's E1-06 wording suggestion filed as backlog [#2201], Core spec text (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-17 [#2205] (user): accept
- 2026-11-17 headless: CR [#2204] accepted on [#2205]: new item [#2206] in M1 (spec E3-06 step 4 at 65 samples, CR [#2204]'s text, the user's `accept` its approval); [#2202] runs After it and is unblocked (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-17 [#2208] (user): accept
- 2026-11-17 headless: CR [#2207] accepted on [#2208]: new item [#2209] in M1 (find and fix at its source the uv spade refuses on triplet face 5 under [#2202]'s 65-sample fit), After [#2206]; [#2202] runs After it and is unblocked (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-17 headless: review M1 round 2 (1 blocking, 3 backlog): CR [#2210] (`rumi-step` README and `pcurve::fit` rustdoc state the 17-point check; stale doc, not Core) accepted as [#2214]; backlog [#2212] (`refine.rs` insert unsnapped) and [#2213] (rim test asserts its comment's `straight > tol`) small and named, pulled in; [#2211] (the 65-sample check's test-time cost) stays backlog (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-17 headless: backlog [#2212] into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-17 headless: backlog [#2213] into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-18 headless: review M1 round 3 (0 blocking, 1 backlog); backlog [#2215] into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-18 [#2216] (user): continue
- 2026-11-18 headless: applied [#2216]'s `continue`: new item [#2221] in M1 (`pcurve::gap` starts off a pole-row guess); M1 ticks only after the fetched scoreboard reads 32 of 32 again (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-18 [#2223] (user): continue
- 2026-11-18 headless: applied [#2223]'s `continue`: new item [#2224] in M1 (pin the `invert` site that still refuses `nist_ftc_06` and start it off the pole row); M1 ticks only at 32 of 32 on the fetched scoreboard; another refusal escalates again (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-18 headless: [#2224] done at `797ac2e`; fetched scoreboard `read matched 32 of 32` (kill row AG / R5 cleared).
- 2026-11-18 headless: review M1 round 5 (1 blocking, 2 backlog): CR [#2225] (`gap`'s first-sample fallback still plain `grid_guess`) accepted as [#2228]; [#2226] (`invert_point`, `crossing`) stays backlog, reachability unknown; [#2227] ([#2224]'s row placeholders) fixed in this commit (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-18 headless: review M1 round 6, 0 blocking, nothing pulled in; M1 ticked. Demo requested (O5 is the user's approval; M1 exercised ADR-0042, `proposed`) (row: milestone acceptance within the plan).
- 2026-11-18 [#2231] (user): go
- 2026-11-18 headless: applied [#2231]'s `go`: M1 accepted, with ADR-0042 part 1's skeleton verdict (go); the ADR stays `proposed` until row AI, as [#2231] states. Next run starts M2 (row: milestone acceptance within the plan).
- 2026-11-18 headless: CR [#2232] accepted: [#2180]'s acceptance tests call `Surface::{cone, torus}`, `Analytic::{Cone, Torus}` and the closed-form `invert`, so [#2180] runs After [#2181] and [#2182], which add them; no stub item, as CR [#2191] in M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-18 headless: [#2181] sent back once to drop the cone and torus closed-form `invert` it had written ahead of [#2182]. Their arms return a new `rumi_nurbs::Error::NotImplemented` until [#2182], and `inversion.rs:86` passes `analytic_invert`'s `Result` through. This is one line outside [#2181]'s Files, kept instead of a CR because [#2182] owns the file (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-18 headless: CR [#2236] accepted (stale doc `crates/rumi-nurbs/README.md:26`, from [#2182]'s worker): new item [#2237] in M2, After [#2182]; [#2185] runs After it (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-18 headless: [#2186] done at `c90f5c2` (fetched scoreboard `read matched 32 of 32; over MESH_CHORD: 8 of 32`, re-run by the orchestrator); [#2187] done at `65669c1`, the spike bullet naming [#2189]'s `keep` (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-18 headless: review M2 round 1 (2 blocking, 2 backlog): CR [#2252] (`rumi_nurbs::Error::NotImplemented` dead after [#2182]) accepted as [#2256]; CR [#2253] (specs E1-06 and E3-06 describe the apex cone and invert as before M2; Core) is the user's question; backlog [#2254] (`geometry.rs` rustdoc) and [#2255] (acceptance files' "Skipped until" comments) small and named, pulled in (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-18 headless: backlog [#2254] into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-18 headless: backlog [#2255] into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-19 [#2258] (user): accept
- 2026-11-19 CR [#2253] (user, [#2258]): accept
- 2026-11-19 headless: CR [#2253] accepted on [#2258]: new item [#2259] in M2 (specs E1-06 and E3-06 as built, the CR's proposed text) (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-19 headless: review M2 round 2 (0 blocking, 1 backlog): all four carried CRs resolved; backlog [#2260] (`geometry.rs` rustdoc) small and named, pulled in (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-19 headless: backlog [#2260] into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-19 headless: review M2 round 3, 0 blocking, nothing pulled in; M2 ticked. Demo requested (O5's oracle is the user's approval) (row: milestone acceptance within the plan).
- 2026-11-19 [#2262] (user): go
- 2026-11-19 headless: applied [#2262]'s `go`: M2 accepted. M2 is the plan's last milestone; the next run goes to Plan end (row: milestone acceptance within the plan).
- 2026-11-19 headless: Plan end: main merged by `catchup.sh` (`clean`), full `scripts/check.sh` green; `CLAUDE.md` commands re-verified (`scripts/setup.sh`, `check.sh`, `push.sh`, `docs-only.sh`, `workflow.env`, the Gmsh venv `PATH`, `tools/oracle-onshape/mass.py`, `docs/agent-guide.md` present; `rumi tools` lists the tools); Status done, roadmap row AG done (row: milestone acceptance within the plan).
- 2026-11-19 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#1003]: https://github.com/ELEOptics/rumi/issues/1003
[#1648]: https://github.com/ELEOptics/rumi/issues/1648
[#1733]: https://github.com/ELEOptics/rumi/issues/1733
[#1734]: https://github.com/ELEOptics/rumi/issues/1734
[#1745]: https://github.com/ELEOptics/rumi/issues/1745
[#1772]: https://github.com/ELEOptics/rumi/issues/1772
[#1790]: https://github.com/ELEOptics/rumi/issues/1790
[#1933]: https://github.com/ELEOptics/rumi/issues/1933
[#2064]: https://github.com/ELEOptics/rumi/issues/2064
[#2071]: https://github.com/ELEOptics/rumi/issues/2071
[#2080]: https://github.com/ELEOptics/rumi/issues/2080
[#2081]: https://github.com/ELEOptics/rumi/issues/2081
[#2171]: https://github.com/ELEOptics/rumi/issues/2171
[#2172]: https://github.com/ELEOptics/rumi/issues/2172
[#2173]: https://github.com/ELEOptics/rumi/issues/2173
[#2174]: https://github.com/ELEOptics/rumi/issues/2174
[#2175]: https://github.com/ELEOptics/rumi/issues/2175
[#2176]: https://github.com/ELEOptics/rumi/issues/2176
[#2177]: https://github.com/ELEOptics/rumi/issues/2177
[#2178]: https://github.com/ELEOptics/rumi/issues/2178
[#2179]: https://github.com/ELEOptics/rumi/issues/2179
[#2180]: https://github.com/ELEOptics/rumi/issues/2180
[#2181]: https://github.com/ELEOptics/rumi/issues/2181
[#2182]: https://github.com/ELEOptics/rumi/issues/2182
[#2183]: https://github.com/ELEOptics/rumi/issues/2183
[#2184]: https://github.com/ELEOptics/rumi/issues/2184
[#2185]: https://github.com/ELEOptics/rumi/issues/2185
[#2186]: https://github.com/ELEOptics/rumi/issues/2186
[#2187]: https://github.com/ELEOptics/rumi/issues/2187
[#2188]: https://github.com/ELEOptics/rumi/issues/2188
[#2189]: https://github.com/ELEOptics/rumi/issues/2189
[#2190]: https://github.com/ELEOptics/rumi/issues/2190
[#2191]: https://github.com/ELEOptics/rumi/issues/2191
[#2192]: https://github.com/ELEOptics/rumi/issues/2192
[#2193]: https://github.com/ELEOptics/rumi/issues/2193
[#2194]: https://github.com/ELEOptics/rumi/issues/2194
[#2195]: https://github.com/ELEOptics/rumi/issues/2195
[#2196]: https://github.com/ELEOptics/rumi/issues/2196
[#2197]: https://github.com/ELEOptics/rumi/issues/2197
[#2198]: https://github.com/ELEOptics/rumi/issues/2198
[#2199]: https://github.com/ELEOptics/rumi/issues/2199
[#2200]: https://github.com/ELEOptics/rumi/issues/2200
[#2201]: https://github.com/ELEOptics/rumi/issues/2201
[#2202]: https://github.com/ELEOptics/rumi/issues/2202
[#2203]: https://github.com/ELEOptics/rumi/issues/2203
[#2204]: https://github.com/ELEOptics/rumi/issues/2204
[#2205]: https://github.com/ELEOptics/rumi/issues/2205
[#2206]: https://github.com/ELEOptics/rumi/issues/2206
[#2207]: https://github.com/ELEOptics/rumi/issues/2207
[#2208]: https://github.com/ELEOptics/rumi/issues/2208
[#2209]: https://github.com/ELEOptics/rumi/issues/2209
[#2210]: https://github.com/ELEOptics/rumi/issues/2210
[#2211]: https://github.com/ELEOptics/rumi/issues/2211
[#2212]: https://github.com/ELEOptics/rumi/issues/2212
[#2213]: https://github.com/ELEOptics/rumi/issues/2213
[#2214]: https://github.com/ELEOptics/rumi/issues/2214
[#2215]: https://github.com/ELEOptics/rumi/issues/2215
[#2216]: https://github.com/ELEOptics/rumi/issues/2216
[#2221]: https://github.com/ELEOptics/rumi/issues/2221
[#2223]: https://github.com/ELEOptics/rumi/issues/2223
[#2224]: https://github.com/ELEOptics/rumi/issues/2224
[#2225]: https://github.com/ELEOptics/rumi/issues/2225
[#2226]: https://github.com/ELEOptics/rumi/issues/2226
[#2227]: https://github.com/ELEOptics/rumi/issues/2227
[#2228]: https://github.com/ELEOptics/rumi/issues/2228
[#2231]: https://github.com/ELEOptics/rumi/issues/2231
[#2232]: https://github.com/ELEOptics/rumi/issues/2232
[#2236]: https://github.com/ELEOptics/rumi/issues/2236
[#2237]: https://github.com/ELEOptics/rumi/issues/2237
[#2252]: https://github.com/ELEOptics/rumi/issues/2252
[#2253]: https://github.com/ELEOptics/rumi/issues/2253
[#2254]: https://github.com/ELEOptics/rumi/issues/2254
[#2255]: https://github.com/ELEOptics/rumi/issues/2255
[#2256]: https://github.com/ELEOptics/rumi/issues/2256
[#2258]: https://github.com/ELEOptics/rumi/issues/2258
[#2259]: https://github.com/ELEOptics/rumi/issues/2259
[#2260]: https://github.com/ELEOptics/rumi/issues/2260
[#2262]: https://github.com/ELEOptics/rumi/issues/2262
[#8]: https://github.com/ELEOptics/rumi/issues/8
[#800]: https://github.com/ELEOptics/rumi/issues/800
[#886]: https://github.com/ELEOptics/rumi/issues/886
