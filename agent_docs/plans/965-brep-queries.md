# Plan [#965]: B-rep queries

Status: done 2026-10-24
Branch: `plan/965-brep-queries` PR: [#980] Depends on: plan [#834] Roadmap: `agent_docs/roadmap.md`, row Q

## Problem

`rumi-step` reads every fixture into `rumi-brep` (plan [#834]), but nothing can ask a `Brep` a question: there is no
box, point-on-face, closest point, normal, tangent or mass-properties query. The surface mesher (E4-05) and R5's area
and volume comparison need them. The one query that exists, the box inside `rumi_step::summary::summarize`, misses a
quadric's extreme when the frame is rotated ([#920]), samples 37k points per curved face ([#921]) and makes its caller
parse the file twice ([#887]). Plan [#834] also left a fail-open bug on the v1 mesh path: `mesh.py` reads the user's
Gmsh option files ([#866]).

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `mesh_step` ignores the user's Gmsh option files | given a `HOME` holding `.gmshrc` and `.gmsh-options` with `Geometry.OCCScaling = 2;`, when `mesh_step` meshes `bar.step`, then the mesh's node extents are 10 x 10 x 100 mm at the origin within `ORACLE_BBOX` | `closed-form` `fixtures/step/bar.geo` | `crates/rumi-mesh-gmsh/tests/mesh_step_isolation.rs::user_option_files_do_not_change_the_mesh` |
| O2 | The summary's box is exact on a rotated-frame quadric, from one parse | given `sphere.step` with the line `#26 = DIRECTION('',(1.,0.,-0.));` (the sphere frame's X axis; `#14` has the same text) rotated 0.3 rad about Z in memory, when it is read and `model.summary()` runs, then the box is ±10 mm on every axis within `ORACLE_BBOX`; the seven fixtures still match their records (the existing `fixtures.rs` tests), each summarised from its one `StepModel` | `closed-form` a sphere of radius 10 about the origin (`fixtures/step/sphere.py`) | `crates/rumi-step/tests/fixtures.rs::rotated_sphere_box_is_exact` |
| O3 | `rumi-brep` answers the E3-05 queries on real parts | given `sphere.step`, `bar.step` and `triplet.step` read by `rumi-step`, when the queries run, then: the closest point to (20, 5, 3) on the sphere is its radial projection and the outward normal there is radial; a point at the centre of a bar face is on that face, and the same point 1 mm off it is not; a triplet seat circle's edge tangent is the circle's closed-form tangent; `bbox` is ±10 on the sphere and 0..10, 0..10, 0..100 on the bar. The E3-05 spec is approved | `closed-form` the fixtures' generating scripts (`bar.geo`, `sphere.py`, `triplet.py`); `user` the E3-05 spec (ADR-0012) | `crates/rumi-step/tests/queries.rs::queries_match_the_fixture_geometry` |
| O4 | Area, volume and centroid of every fixture solid match OCCT | given each `fixtures/step/*.step` and its recorded `<stem>.mass.json` (per volume: `area`, `volume`, `centroid`), when `rumi-brep`'s mass properties run on each `rumi-step` solid, then each solid matches one oracle volume one to one within the new `rumi-core::tolerance` constants; bar and sphere also match their closed forms | `reference` OCCT through Gmsh's `occ` kernel (`occ.getMass`, `occ.getCenterOfMass`, recorded by `step_import`, ADR-0004) | `crates/rumi-step/tests/fixtures.rs::mass_properties_match_the_oracle` |
| O5 | The same match against Onshape | as O4, against `fixtures/step/<stem>.props.json` (keyed by STEP product name) | `fixture` Onshape mass properties the user posts on the plan issue (`agent_docs/oracles/onshape-manual.md` step 4, E3-11) | `crates/rumi-step/tests/fixtures.rs::mass_properties_match_onshape` |

## Non-goals

- A consumer switching to `rumi-brep`: the Gmsh path stays v1's (row Q).
- `tessellate`, the tessellation goldens and E3-10 healing: "Surface mesher" (roadmap, 2026-10-16).
- [#883]'s error half (`UnsupportedSchema`, the zero-length-edge `BadParameter`, `Units { id }`): the row takes its
  fields only; the issue stays open for the next `rumi-step` hardening plan.
- The `rumi-step` reader hardening issues ([#875], [#882], [#884], [#885], [#886], [#902], [#932], [#955]) and the nits
  [#933], [#954]: Q edits `topology.rs` only where `read` returns the `StepModel`, not the lines they name; next plan
  that rewrites those paths, or a row reading other CAD exports (roadmap, 2026-10-18).
- Rational B-splines and the torus: `Unsupported` until a fixture needs them (Facts for later rows).
- Curvature, ray-face intersection, face-face distance: no consumer before the surface mesher; its plan adds them.
- A pinned test of [#921]'s cost: the demo measures it (`cargo test -p rumi-step --test fixtures analytic`, before and
  after), no timing assertion (flaky in debug).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#866] | absorb | M1, reused as its item |
| [#910] | absorb | M1, reused as the Core text item |
| [#858] | absorb | M1, in [#910]'s item (the same Core approval) |
| [#912] | absorb | M1, in [#910]'s item: the docs say what `entity()` does (a wrong-kind reference is `Unsupported`, a missing one `Dangling`) |
| [#920] | absorb | M1, reused as the box item |
| [#915] | absorb | M1: the knot accessor item and [#920]'s knot grid; the spec's `orient3d` wording in [#910]'s |
| [#921] | absorb | M1, in [#920]'s item (per-span grid, per-loop uv box) |
| [#922] | absorb | M1, in [#920]'s item (polygons shifted by whole periods, 16 samples per pcurve span) |
| [#887] | absorb | M1, reused as the `StepModel::summary` item |
| [#883] | related | its fields half is delivered ([#887]'s item adds `free_curves` and `summary`; [#910]'s strikes `file_uncertainty` and `length_unit`); its error half stays open |
| [#859] | related | a shared driver spawn "when a third driver arrives"; Q adds none |
| [#867] | related | waits for `step_import` as an MCP tool |
| [#875], [#882], [#884], [#885], [#886], [#902], [#932], [#955] | related | Non-goals |
| [#933], [#954] | related | Non-goals |
| [#800] | related | `rumi-nurbs` budget test; Q's accessor does not touch it |

## Constraints and assumptions

- Clean room (ADR-0002): mass properties from papers (Sommariva and Vianello, Gauss–Green cubature) and Piegl and
  Tiller; Gauss–Legendre nodes tabulated from Abramowitz and Stegun 25.4; no OCCT, Gmsh or Onshape source.
- Every inside/outside decision goes through `rumi-predicates` (ADR-0007): `rumi-brep` gains a path dependency on
  `rumi-predicates` (downward: it depends on `rumi-core` and `robust` only; no `[workspace.dependencies]` change).
- `rumi-brep` holds only NURBS: an analytic frame is gone after `read`, so the box's extremes are refined by Newton on
  the NURBS (`∂x/∂u = ∂x/∂v = 0`), not computed from the STEP frame.
- No crate outside rumi uses `rumi_step::summary` or `StepVolume` (`grep` of phos-core and phos, 2026-10-18), so
  replacing `summarize(model, free_curves)` with `StepModel::summary(&self)` breaks no consumer.
- `mesh.py` is hashed into the mesh run id: [#866] re-ids every mesh run; no test pins one (checked 2026-10-18).
- `scripts/check-immutable.sh:125-126` flags every modified non-`.md` file under `fixtures/`, so the masses go in a new
  sibling `<stem>.mass.json` (added, not modified) and no `.oracle.json` changes. The row says "a new field of
  `oracle.json`": the user decides at approval (`label` keeps the row's form and needs `tests-changed-approved`).
- Onshape: the user imports the seven STEP files and posts, on the plan issue, per part (by product name) volume
  (mm³), surface area (mm²) and centre of mass (mm) to 6 significant digits; asked at plan approval, needed by M3's
  transcription item. If they are not there when it is reached, the orchestrator escalates then.
- Size: P ran 66 items against 16 planned (PR [#850]); expect review and CR items on top of these 17.

## Decisions

Relies on ADR-0002, ADR-0004 (oracle), ADR-0007, ADR-0009, ADR-0011, ADR-0012 (specs), ADR-0026, ADR-0027, ADR-0028.
Writes no ADR: E3-05's algorithm choices (Newton extremes, Gauss–Green quadrature) are the spec's, approved by the user
(ADR-0012).

Core changes approved with this plan:

- `agent_docs/specs/E3-06-step-reader.md` (approved spec): the `Unsupported` row ([#910]) and `Dangling` row ([#912]);
  `StepModel` keeps `free_curves` and `summary`, `file_uncertainty` and `length_unit` struck ([#883]: no consumer; the
  length scale is applied at read); the box definition: knot grid, periods, uv prefilter, `orient3d` on lifted points,
  Newton extremes, computed by `rumi_brep::query::bbox` ([#915], [#920], [#921], [#922]).
- `agent_docs/adr/0016-solver-sourcing.md:24`: one correcting line naming Gmsh's `occ` kernel as the CAD oracle
  (ADR-0004, [#837]), superseding nothing ([#858]). An edit to an accepted ADR: the user's.
- `agent_docs/oracles/gmsh.md`: `mesh.py` initialises without option files; `step_import` also writes `mass.json`.
- `agent_docs/oracles/onshape-manual.md` step 4: `fixtures/step/<stem>.props.json`,
  `{"<product name>": {"volume_mm3": v, "area_mm2": a, "centroid_mm": [x, y, z]}}`, transcribed by an agent from the
  user's comment, read with the `serde_json` dev-dependency `rumi-step` has, instead of `fixtures/<name>.props.toml`
  (a `toml` dependency for one file kind).
- New `rumi-core::tolerance` constants: the OCCT and the Onshape mass-property comparisons (and the box's Newton stop
  if `INVERT_POINT` does not serve). Their provisional values and reasons are in the E3-05 spec, approved on its
  escalation; the mass item replaces each reason with its measured residual and updates the spec (ADR-0012).
- Public API: additive `rumi_nurbs::{Curve2D, Curve3D, Surface}::spans`, `rumi_brep::query`, `rumi_brep::mass`;
  changed `rumi_step::StepModel` (`free_curves`, `summary`; `summarize` and `free_curve_sets` leave the public API),
  `rumi_mesh_gmsh::step_import` (also returns the masses).
- `crates/rumi-brep/Cargo.toml` and `Cargo.lock` (dependency manifests: `merge.sh` refuses them, so the user merges).
- The new spec `agent_docs/specs/E3-05-brep-queries.md`, approved at its own escalation.

## Milestones

### M1: Hardening: option isolation and an exact box ✅ done 2026-10-18 GitHub: `P965 M1: Hardening: option isolation and an exact box`

Demo: `cargo test -p rumi-mesh-gmsh --test mesh_step_isolation` and `cargo test -p rumi-step --test fixtures` green;
the rotated sphere's box printed as ±10; `cargo test -p rumi-step --test fixtures analytic` time before and after
(about 4.6 s before, [#921]). Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#967] | O1 and O2 acceptance tests, skipped (`#[ignore = "#<this>: ..."]`); O2 calls today's `summarize(&model, free_curve_sets(&file))` so it compiles | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-mesh-gmsh/tests/mesh_step_isolation.rs` (new, one test per binary: it sets `HOME`), `crates/rumi-step/tests/fixtures.rs` | the two O tests | none |
| [#866] reuse | `mesh.py` calls `gmsh.initialize(["gmsh"], readConfigFiles=False)`; unskips O1 (the hook needs a test touched with a `src` change) | the one-line fix `step_import.py` already has ([#863]) because the option files are read at initialise; considered resetting each option after `initialize` (an open list, fails open on the next option) | `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/tests/mesh_step_isolation.rs`, `agent_docs/oracles/gmsh.md` | O1: red (20 x 20 x 200), then green | [#967] |
| [#910] reuse | Core text (approved with this plan): E3-06's `Unsupported` row's three cases ([#910]) and `Dangling` row (a wrong-kind reference is `Unsupported`, as `topology.rs:240-247` does, [#912]); `StepModel { solids, free_curves: Vec<FreeCurveSet> }` with `summary(&self)`, `file_uncertainty` and `length_unit` struck ([#883]); "Bounding box": (a) edges at their knots and 16 samples per span, (b) faces on the knot grid at 16 per span, pcurve polygons at 16 per span shifted by whole periods into the domain, a per-loop uv box before the winding test, signs by `orient3d` on lifted points; then each axis's min and max refined by Newton from the best sample (edge: `dx/dt = 0`; face: `∂x/∂u = ∂x/∂v = 0`, kept when inside the loops), computed by `rumi_brep::query::bbox`; ADR-0016:24 ([#858]); the `Error::Unsupported` and `Dangling` docs; `onshape-manual.md` step 4's file and schema | one item because the user approves all of it at once with this plan and the code after it rests on it; considered one item per issue (five commits, same approval, the spec edited three times) | `agent_docs/specs/E3-06-step-reader.md`, `agent_docs/adr/0016-solver-sourcing.md`, `agent_docs/oracles/onshape-manual.md`, `crates/rumi-step/src/lib.rs` (doc only) | none (Core text, doc comments) | [#967] |
| [#968] | `spans()` on `Curve2D`, `Curve3D` and `Surface`: the distinct knots as `Param` ([#915]) | an accessor because the knots are private (`lib.rs:207-221`) and the box, the inside test and the quadrature all sample per span; considered exposing the full knot vectors (multiplicities no caller needs, a wider API to keep) | `crates/rumi-nurbs/src/lib.rs`, `crates/rumi-nurbs/README.md` | `tests::spans_are_the_distinct_knots` (`closed-form` a 4-span circle's quadrant knots) | none |
| [#920] reuse | `rumi_brep::query::bbox(&Brep, SolidId) -> Result<(Point3, Point3), rumi_core::Error>` as amended ([#921], [#922]); `summary.rs` calls it and maps its error to `BadParameter` with the solid's instance | in `rumi-brep` now because the algorithm uses nothing STEP-specific and E3-05 names `bbox` a `rumi-brep` query, so M2 does not move it; considered fixing it in `summary.rs` (a move and an error rework in M2, the same code reviewed twice) | `crates/rumi-brep/src/query.rs` (new), `crates/rumi-step/src/summary.rs`, `crates/rumi-brep/{Cargo.toml,src/lib.rs,README.md}`, `Cargo.lock`, `crates/rumi-step/README.md` | `query::tests::rotated_sphere_box_reaches_the_axes`, `::pcurve_beyond_the_period_is_sampled` (`closed-form`); `summary::tests::whole_sphere_box_reaches_the_equator` stays | [#910], [#968] |
| [#887] reuse | `read` collects `FreeCurveSet { id, curves }`; `StepModel::summary(&self)`; `summarize` and `free_curve_sets` leave the public API; `fixtures.rs` and the O2 test call `model.summary()` | the spec's own shape because E3-06 names it; considered keeping `summarize` with an `Option` (two ways to ask one thing) | `crates/rumi-step/src/topology.rs` (the `StepModel` it returns), `crates/rumi-step/src/summary.rs`, `crates/rumi-step/tests/fixtures.rs` (call sites only), `crates/rumi-step/README.md` | `topology::tests::cooke_free_curve_sets_are_in_the_model` (`fixture` the file: 40 sets, 279 `TRIMMED_CURVE`s, spec E3-06 "Free curves") | [#920] |
| [#982] | CR [#981]: E3-06's box paragraph after the tolerance tiers keeps only its risk note (step 2 is needed for the sphere's equator and the Cooke lenses' apex; planar solids need step 1), citing the numbered list; the `circle_arc_3d` quadrant-knot and `orient2d` claims go | the paragraph trimmed, not rewritten, because the numbered list is the definition the user approved on [#966]; considered deleting it (loses the risk note) | `agent_docs/specs/E3-06-step-reader.md` | none (spec text) | none |
| [#990] | CR [#983]: E3-06's signature block reads `StepModel::summary(&self) -> Result<Summary, Error>`, as `summary.rs:37` and the README ship | the one line fixed because [#887] made it a `Result` for the box's error, as [#920]'s cell asks; considered dropping the `Result` (loses the solid's instance on a box failure) | `agent_docs/specs/E3-06-step-reader.md` | none (spec text) | none |
| [#984] | Review M1 finding 4: E3-06 "Bounding box" step 2 says each loop is tested at every whole period its uv box reaches, as `query.rs` does | reworded to the code because eb1ce91 ruled out shifting polygons (a loop across the seam); considered shifting polygons in the code (the failure eb1ce91 avoided) | `agent_docs/specs/E3-06-step-reader.md` | none (spec text) | none |
| [#985] | Review M1 finding 3: `subdivide`'s doc names `SAMPLES_PER_SPAN`, not a `parts` parameter | the comment fixed, not the code, because the constant is the spec's 16 per span; considered a `parts` parameter (a knob no caller needs) | `crates/rumi-brep/src/query.rs` (doc only) | none (doc comment) | none |
| [#969] | Unskip O2 | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-step/tests/fixtures.rs` | O2 | all above |

### M2: E3-05 queries ✅ done 2026-10-18 GitHub: `P965 M2: E3-05 queries`

Demo: the E3-05 spec approved on its issue; `cargo test -p rumi-step --test queries -- --nocapture` green, printing
each query's value next to its closed form. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#970] | E3-05 [SPEC] \[HUMAN\]: `agent_docs/specs/E3-05-brep-queries.md` from `TEMPLATE.md`: `bbox` (as built in M1), `point_on_face` (invert, distance within the face's tolerance, winding inside the loops by `rumi-predicates`), `closest_point` (Newton by `Surface::invert` from the nearest grid sample; outside the loops, the nearest point on the face's edges by 1D Newton), `face_normal` (`S_u × S_v` normalised, flipped by `Face.reversed`; a pole is an error), `edge_tangent`, `mass_properties` (area `∫∫ \|S_u × S_v\|`, volume `1/3 ∮ x·n`, first moments `1/2 ∮ x² n_x` and so on, each trimmed-face integral turned into a pcurve boundary integral by Gauss–Green, Gauss–Legendre per pcurve span and along `u`; the order rule: n points exact to degree 2n-1 on polynomial integrands, a stated provisional n for rational patches), provisional tolerance values tied to the oracles' precision (OCCT GProp, Onshape's 6 digits), signatures with `rumi-core` newtypes and errors. Ends in one escalation: approve the spec | forced (ADR-0012; roadmap row Q: the user approves it on the issue) | `agent_docs/specs/E3-05-brep-queries.md` | none (spec) | M1 done ([#969]) |
| [#971] | O3 acceptance test, skipped | forced (`workflow.md`, TDD) | `crates/rumi-step/tests/queries.rs` (new) | O3 | [#970] |
| [#972] | `query::point_on_face` | beside `bbox` because it reuses its winding test and loop polygons; considered a 3D distance to the face's tessellation (no tessellation in Q) | `crates/rumi-brep/src/query.rs`, `crates/rumi-brep/README.md` | `query::tests::point_on_face_inside_outside_and_on_the_boundary` (`closed-form`) | [#971] |
| [#973] | `query::{closest_point, face_normal, edge_tangent}` | Newton by the existing `Surface::invert` because it is the inversion `pcurve::fit` already trusts; considered a dense-grid nearest sample (not exact, `INVERT_POINT` unreachable) | `crates/rumi-brep/src/query.rs`, `crates/rumi-brep/README.md` | `query::tests::closest_point_on_a_sphere_is_radial`, `::closest_point_outside_the_trim_is_on_an_edge`, `::normal_is_outward_on_a_reversed_face` (`closed-form`) | [#972] |
| [#974] | Unskip O3 | forced (`workflow.md`, TDD) | `crates/rumi-step/tests/queries.rs` | O3 | all above |
| [#997] | CR [#994] (review M2 finding 1): `face_normal` is `Failed` at a pole, when `min(\|S_u\|, \|S_v\|) <= INVERT_COSINE * max(\|S_u\|, \|S_v\|)` too | a relative tangent-length test because the sine test passes on a round-off tangent at the sphere's pole; considered an absolute length floor (an inline epsilon, a unit-dependent cut) | `crates/rumi-brep/src/query.rs`, `crates/rumi-brep/README.md`, `agent_docs/specs/E3-05-brep-queries.md` (line 62) | `query::tests::face_normal_at_a_pole_is_failed` (`closed-form`) | none |
| [#998] | CR [#995] (review M2 finding 2): `point_on_face`'s tolerance is the largest edge tolerance, `BREP_DEFAULT` only with no edge | `reduce` then `unwrap_or` because the docs and spec already say this; considered rewording the docs to the code (a floor no caller asked for) | `crates/rumi-brep/src/query.rs` | `query::tests::point_on_face_uses_the_edge_tolerance_below_the_default` (`closed-form`) | none |
| [#999] | Review M2 finding 4: the spec's `edge_tangent_of_a_circle_is_closed_form` | test only, because the spec's Test plan names it; considered leaving O3's triplet check as the only cover (no closed form per `t`) | `crates/rumi-brep/src/query.rs` (tests) | `query::tests::edge_tangent_of_a_circle_is_closed_form` (`closed-form`) | none |
| [#1000] | Review M2 finding 5: `closest_point`'s `uv` wrapped by whole periods into the surface domain | wrapped on return because O3 composes `closest_point` with `face_normal`; considered widening `face_normal`'s domain check (the spec says outside is `Failed`) | `crates/rumi-brep/src/query.rs` | `query::tests::closest_point_uv_is_in_the_domain_after_a_period_shift` (`closed-form`) | none |
| [#1001] | Review M2 finding 7: the edge Newton keeps its sample when it ends farther | the spec's "then keep the sample"; considered adding the `INVERT_COSINE` stop too (not needed for the fallback) | `crates/rumi-brep/src/query.rs` | `query::tests::edge_newton_never_ends_farther_than_its_sample` (`closed-form`) | none |
| [#1002] | Review M2 finding 8: query errors say `"brep <query>"` | `what` passed down because the spec names the query; considered mapping at the call sites (two `map_err` per query) | `crates/rumi-brep/src/query.rs` | `query::tests::query_errors_name_their_query` | none |
| [#1009] | CR [#996] (review M2 finding 3): E3-05's budget for `point_on_face` and `closest_point` records the measured debug cost on the Cooke (about 250 ms and 310 ms) and points to [#987] for a faster sweep | the budget reworded to the measurement because the user chose it on [#1008] and the sweep is the spec's Algorithm; considered a coarser start grid or a prepared-face API now (spec and API changes the user deferred to [#987]) | `agent_docs/specs/E3-05-brep-queries.md` (the budget bullet) | none (spec text) | none |
| [#1014] | CR [#1010] (review M2 round 2 finding 1): `edge_newton_never_ends_farther_than_its_sample` fails with the guard disabled | the target jitter narrowed to the reviewer's `* 0.002` and `* 0.005` because at the wider jitter Newton never overshoots; considered a hand-built curve (no known overshoot by hand) | `crates/rumi-brep/src/query.rs` (the test) | `query::tests::edge_newton_never_ends_farther_than_its_sample` (`property`) | none |
| [#1015] | CR [#1011] (review M2 round 2 finding 2): `ClosestPoint.uv` on an edge is the trim's `(u, v)` at `t` moved by whole periods into the domain, in the rustdoc and spec E3-05:55-56 | the docs to the code because O3 composes `closest_point` with `face_normal`, whose domain the spec fixes; considered returning the raw pcurve value (undoes [#1000]) | `crates/rumi-brep/src/query.rs`, `agent_docs/specs/E3-05-brep-queries.md` (lines 55-56) | `query::tests::closest_point_edge_uv_is_the_pcurve_point_moved_by_whole_periods` (`closed-form`) | none |

### M3: Mass properties against OCCT and Onshape ✅ done 2026-10-24 GitHub: `P965 M3: Mass properties against OCCT and Onshape`

Demo: `cargo test -p rumi-step --test fixtures mass -- --nocapture` green, a table per fixture solid of rumi, OCCT and
Onshape area, volume and centroid; the Cooke's B-spline lenses are the rows to watch (kill criterion Q / R5).
Proves: O4, O5

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#975] | O4 and O5 acceptance tests, skipped | forced (`workflow.md`, TDD) | `crates/rumi-step/tests/fixtures.rs` | O4, O5 | M2 done ([#974]) |
| [#976] | `step_import.py` also writes `mass.json`: per volume tag, `area` (sum of `occ.getMass(2, f)` over its faces), `volume` (`occ.getMass(3, tag)`), `centroid` (`occ.getCenterOfMass(3, tag)`); `step_import` returns them; recorded as `fixtures/step/<stem>.mass.json` for the seven | a sibling file because a modified `.oracle.json` trips `check-immutable.sh:125-126` and the records stay untouched; from Gmsh's `occ` kernel because it is R5's oracle (ADR-0004) and already pinned; considered Gmsh's tessellation (a second approximation, not OCCT's GProp) | `crates/rumi-mesh-gmsh/src/step_import.py`, `crates/rumi-mesh-gmsh/src/step_import.rs`, `crates/rumi-mesh-gmsh/README.md`, `agent_docs/oracles/gmsh.md`, `fixtures/step/*.mass.json`, `fixtures/README.md` | `tests/step_import.rs::bar_mass_properties_match_its_geometry` (`closed-form` 4200 mm², 10000 mm³, (5, 5, 50)), `::recorded_masses_reproduce` (`metamorphic`) | [#975], [#977] |
| [#1029] | E3-05 and `agent_docs/adr/0029-mass-occt-bspline-tolerance.md` record CR [#1018]: `MASS_OCCT_BSPLINE_REL` `1e-2` (twice [#977]'s worst residual, 5.0e-3), its class a solid with a B-spline face or a fitted pcurve (`triplet`), and the loop-orientation erratum (clockwise in `(u, v)` on a reversed face, as `CONVENTIONS.md`) | the spec before the code that rests on it (ADR-0012), and an ADR for O4's routing change (ADR-0011); considered folding it into [#977] (a Core change inside a code item) | `agent_docs/specs/E3-05-brep-queries.md`, `agent_docs/adr/0029-mass-occt-bspline-tolerance.md` (new) | none (docs; `check.sh --fast`) | none |
| [#1031] | `zensical.toml`'s nav lists ADR-0029 after ADR-0028 (CR [#1030], a stale doc from [#1029]) | the site nav lists every ADR, as ADR-0018 to ADR-0028; considered leaving ADR-0029 reachable only by URL (the site hides it) | `zensical.toml`, `dev_docs/adr/0029-mass-occt-bspline-tolerance.md` (new symlink, CR [#1032]) | none (docs; the full gate's site build) | none |
| [#977] | `rumi_brep::mass::properties(&Brep, SolidId) -> MassProperties { area, volume, centroid }` by Gauss–Green over each face's pcurves, tabulated Gauss–Legendre nodes for the spec's orders; the new tolerance constants with their measured residuals; the spec's provisional values replaced | Gauss–Green because it integrates on the exact surface over the trimmed domain with no tessellation (Sommariva and Vianello); considered triangulating the uv domain (boundary error from the polygon) and the `gauss-quad` crate (a new dependency, the user's, for a table of a few orders) | `crates/rumi-brep/src/mass.rs` (new), `crates/rumi-core/src/{tolerance.rs,lib.rs}`, `crates/rumi-brep/{src/lib.rs,README.md}`, `agent_docs/specs/E3-05-brep-queries.md` | `mass::tests::legendre_nodes_match_the_table` (`paper` Abramowitz and Stegun 25.4), `::box_and_cylinder_match_closed_form` (`closed-form`) | [#975], [#1029] |
| [#1026] | `tools/oracle-onshape/mass.py`: keys from the environment or the gitignored repo-root `.env`; imports the seven STEPs into a scratch Onshape document (`translations`, `flattenAssemblies=true`), reads each part's `massproperties`, keys it by STEP product name in mm, and prints the comment for this plan issue, refusing when `bar` or `sphere` misses its closed form; the orchestrator runs it on the director's clone and posts the comment, answering [#1020] `posted` | an agent reads the API because Onshape's display gives 6 digits and 19 solids by hand cost the user's time (CR [#1025]); considered the user's manual comment (the plan's original route) and the user running the script (the same Core change, the user still in each run) | `tools/oracle-onshape/{mass.py,README.md}` (new), `agent_docs/oracles/onshape-manual.md`, `CLAUDE.md` (Commands) | `tools/oracle-onshape/test_mass.py` (`closed-form` `bar` on a canned response; `.env` precedence and the ignore refusal) | none |
| [#1035] | CR [#1034]: `mass.py` imports each STEP into a Part Studio (today Onshape stores it as a `BLOB` only and the script refuses at the first fixture); the worker proves it live with seven fixtures printed, posting nothing | the tool repaired to what CR [#1025] accepted because the live run is its only end-to-end proof; considered the user's manual comment (the route CR [#1025] replaced) | `tools/oracle-onshape/{mass.py,test_mass.py,README.md}` | `tools/oracle-onshape/test_mass.py` (the translation request's fields, offline); the live run | none |
| [#978] | `fixtures/step/<stem>.props.json` for the seven, transcribed from the user's Onshape comment on the plan issue (`onshape-manual.md` step 4 schema; the product name is the key, the nearest centroid where a fixture's product names repeat) | an agent transcribes because then only the orchestrator commits on the branch; considered the user committing the files (races `scripts/push.sh` and the director's dirty-tree skip) | `fixtures/step/*.props.json`, `fixtures/README.md` | O5 (its oracle; the comment linked in `fixtures/README.md`) | [#975], [#1026], [#1035] |
| [#1048] | CR [#1041]: ADR-0030 and E3-05 "Tolerances" record O5's routing: `triplet` and the Cooke against Onshape at `MASS_OCCT_BSPLINE_REL` (worst measured 1.7e-3), the analytic fixtures at `MASS_ONSHAPE_REL` `1e-10` (measured 1.2e-15); the site nav and `dev_docs` symlink list ADR-0030 | an ADR for O5's assertion change (ADR-0011) and the spec before the code that rests on it (ADR-0012), as [#1029] did for O4; considered extending ADR-0029 (an accepted ADR rewritten after its decision) | `agent_docs/adr/0030-mass-onshape-bspline-routing.md` (new), `agent_docs/specs/E3-05-brep-queries.md`, `zensical.toml`, `dev_docs/adr/0030-mass-onshape-bspline-routing.md` (new symlink) | none (docs; `check.sh --fast`, the full gate's site build) | none |
| [#979] | Unskip O4 and O5 | forced (`workflow.md`, TDD) | `crates/rumi-step/tests/fixtures.rs` (`triplet` routed to `MASS_OCCT_BSPLINE_REL` in O4, ADR-0029, and `triplet` and the Cooke in O5, ADR-0030; the PR needs `tests-changed-approved`), `crates/rumi-core/src/tolerance.rs` (`MASS_ONSHAPE_REL` measured, ADR-0030) | O4, O5 | all above |
| [#1051] | CR [#1049] (review M3 finding 1): E3-05:136-137 and `loop_shift`'s comment say a loop is shifted by the whole periods that bring its `(u, v)` box middle into the domain, not "as `bbox` does"; a test pins it | the docs to the code because the box-middle rule is the sounder one (a first point on `u1` would fail the clamp), as CR [#1011] corrected E3-05:55-56; considered the code to the docs (a regression) | `agent_docs/specs/E3-05-brep-queries.md` (lines 136-137), `crates/rumi-brep/src/mass.rs` | `mass::tests::a_loop_starting_on_the_domain_end_is_shifted_by_its_box_middle` (`closed-form`) | none |
| [#1052] | CR [#1050] (review M3 finding 2): `.gitignore` lists the repo-root `.env` | one line because `CLAUDE.md` and the tool's README already say it is ignored; considered rewording the docs to a per-clone `info/exclude` (a secret one step from a commit) | `.gitignore` | none (`git check-ignore -v .env` names `.gitignore`) | none |
| [#1053] | Review M3 finding 4: `rumi_mesh_gmsh::StepMass` re-exported | the `pub use` beside `StepVolume` because its public field has that type; considered making the field private (a breaking change) | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/tests/step_import.rs` | `tests/step_import.rs::step_mass_is_nameable_from_the_crate_root` | none |
| [#1054] | Review M3 finding 6: each `props.json` matches its fixture's solids one to one, duplicates failing | a new test, because editing O5 needs an ADR (ADR-0011) and the check needs no mass computation; considered the assertion inside O5 | `crates/rumi-step/tests/fixtures.rs` | `fixtures.rs::onshape_records_match_the_solids_one_to_one` (`fixture`) | none |
| [#1055] | Review M3 finding 7: a bad `mass.json` names `mass.json` in `step_import`'s error | the error to the file it read because the message is the user's only clue; considered a doc note (the message still misleads) | `crates/rumi-mesh-gmsh/src/{step_import.rs,lib.rs}` | `step_import::tests::a_bad_mass_json_names_mass_json` | none |
| [#1056] | Review M3 finding 9: O4's miss message prints the nearest free volume | the printout to its variable's name because a miss is read from it; considered renaming the variable `first` (a less useful message) | `crates/rumi-step/tests/fixtures.rs` | none (a failure printout; O4 green) | [#1054] |
| [#1064] | Review M3 round 2 finding 1: `one_to_one` rejects a product key repeated on both sides | equal sorted neighbours rejected because its doc and O5's map need each key once; considered rewording the doc to a multiset (O5 would still pair two solids with one record) | `crates/rumi-step/tests/fixtures.rs` | `fixtures.rs::onshape_records_match_the_solids_one_to_one` (the `["a", "a"]` case) | none |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The Cooke's B-spline lenses miss OCCT's area or volume beyond the constant | O4 fails; kill criterion Q / R5 | the mass item measures bar, sphere and triplet first; one quadrature refinement by CR, then the kill criterion's ask (analytic fixtures only, widen the constant, or continue) |
| Newton box extremes converge outside the face or to a saddle | a box short of the true extreme | keep the best inside sample when Newton leaves the loops; the B-spline tier's `ORACLE_BBOX_TESS` still bounds it; the rotated sphere test |
| The Onshape comment has not been posted when M3's transcription item is reached | M3 waits on the user | asked at plan approval; the orchestrator escalates once at that item; M3's other items run first |
| Onshape's displayed digits limit the comparison | O5's constant is loose | 6 significant digits asked; the constant's reason cites the digits recorded |
| Review and CR load (P: 66 items against 16) | the plan runs long | milestones kept small; split by milestone, not row, if it outgrows the cap |
| `rumi-nurbs` API churn with phos-core's copy (Facts for later rows) | a later merge conflict | `spans` is additive; no existing signature changes |
| `Cargo.toml` and `Cargo.lock` change | `merge.sh` refuses the PR (security trigger) | expected: the user merges, as for E and L |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-18 headless: scoped row Q as written: M1 the verified bugs plan [#834] left ([#866], [#920] with [#915], [#921],
  [#922], [#887]) and the Core corrections ([#910], [#912], [#858], [#883]'s fields); M2 the E3-05 spec and the
  geometric queries; M3 mass properties against OCCT and Onshape (row: Choose, add or reorder rows (`/roadmap next`),
  milestone acceptance within the plan).
- 2026-10-18 headless: issue buckets as the Existing issues table; the `rumi-step` hardening issues deferred "to the
  next plan listing the file each names" stay related: Q lists `topology.rs` only for the `StepModel` it returns (row:
  Choose, add or reorder rows).
- 2026-10-18 plan critic (fable), applied: the masses in a sibling `<stem>.mass.json`, since a modified `.oracle.json`
  turns the gate red until the user labels the PR (finding 1; the user decides at approval); [#866]'s item unskips O1 so
  its commit touches a test (2); the spec sets provisional constants and the mass item measures them (3, 13);
  `Curve2D::spans` (4); the box built in `rumi_brep::query` in M1, not moved in M2 (5, 20); the Onshape numbers asked at
  plan approval, posted as a comment and transcribed by an item (6, 19); O3's box against closed forms, not the summary
  (7); `.props.json` keyed by product name (8); [#912] settled as the code does it (9); [#921]'s cost a demo measure
  (10); READMEs in Files (12); the `Cargo.toml` merge risk (14); [#910]'s cell given its own alternative (21);
  tabulated Gauss–Legendre nodes (22); O2 targets `#26 =` (24). Findings 11, 15–18 and 23 confirm the draft;
  18's same-commit rule is moot with the sibling file.
- 2026-10-18 headless: no Approach cell contested: every critic alternative is applied or ruled out by its cell's reason.
- 2026-10-18 [#966] (user): accept
- 2026-10-18 headless: read [#966]'s `accept` as its recommended `approve` (the Core changes, OCCT's masses in a sibling
  `<stem>.mass.json`, 17 items), not `label` or `split`; published: milestones P965 M1-M3, work items [#967]-[#979],
  [#866], [#910], [#920] and [#887] reused; row Q active (row: Choose, add or reorder rows).
- 2026-10-18 headless: accepted CR [#981] (stale doc `E3-06-step-reader.md:312`, from [#920]'s worker) as item [#982]:
  it completes the box text approved with this plan on [#966] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-18 headless: review M1 round 1 (1 blocking): accepted CR [#983] (E3-06:46's `summary` signature) as item [#990]: it
  completes the E3-06 text the user approved on [#966] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-18 headless: backlog [#984], [#985] and [#986] into M1 (row: milestone acceptance within the plan); [#987], [#988] and
  [#989] stay plain backlog issues (a spec question, a spec choice, and a helper deferred to [#972]).
- 2026-10-18 headless: [#986] (review M1 round 1 finding 7, a nit refactor) closed not done: `check-tests-touched.sh`
  refuses a source change with no test and the refactor has no behaviour to test, as [#678] in plan [#659]; the row is
  removed (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-18 headless: review M1 round 2: 0 blocking, nothing pulled in; backlog [#991] (this plan's [#990] cell cited
  `summary.rs:347`, fixed to `:37` in this commit) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-18 headless: M1 accepted: O1 and O2 have machine oracles (`closed-form` `bar.geo`, `closed-form` `sphere.py`)
  and are green in the full gate; no `proposed` ADR exercised; `fixtures analytic` 4.69 s at 3a9df3d, 0.19 s now ([#921])
  (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-18 [#992] (user): approve
- 2026-10-18 [#993] (user): retry
- 2026-10-18 headless: review M2 round 1 (3 blocking): accepted CR [#994] (a pole's noise normal) as item [#997], with spec
  E3-05:62's pole test, as it delivers the "a pole is Failed" the user approved on [#992]; accepted CR [#995] as item [#998],
  the code to its docs (row: Split, CR triage, commit order, wave dispatch). CR [#996] (the 50 ms budget) changes approved
  E3-05 text either way: escalated to the user.
- 2026-10-18 headless: backlog [#999], [#1000], [#1001] and [#1002] into M2 (row: milestone acceptance within the plan);
  [#1003]-[#1007] stay plain backlog issues (a test-harness question, a spec choice, a no-test refactor, an acceptance
  test change, an unmeasured threshold).
- 2026-10-18 [#1008] (user): accept
- 2026-10-18 headless: CR [#996] accepted through [#1008] as item [#1009] (E3-05's budget records the measured cost; the
  faster sweep goes with [#987]).
- 2026-10-18 headless: [#1009]'s cell had the two timings swapped: `point_on_face` is about 250 ms and
  `closest_point` about 310 ms, as CR [#996] measured (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-18 headless: review M2 round 2 (2 blocking): accepted CR [#1010] ([#1001]'s test passes without its guard) as item
  [#1014], and CR [#1011] (the on-edge `uv` docs) as item [#1015], with spec E3-05:55-56 stating the `uv` that [#1000]
  returns so that O3 can compose the queries the user approved on [#992], as [#994] did (row: Split, CR triage, commit order,
  wave dispatch). [#1012] and [#1013] stay plain backlog issues (no-test refactors, as [#986]).
- 2026-10-18 headless: rejected CR [#1016] ([#1014]'s worker: the classifier denied disabling the guard for the red run);
  [#1014] re-scoped to the jitter only, its red evidence the reviewer's mutation run on [#1010], since asking for the denied
  edit would work around the classifier (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-18 headless: review M2 round 3: 0 blocking, nothing pulled in; M2 ticked. O3's oracle includes `user` (the E3-05
  spec), so the demo goes to the user as a go/no-go escalation (row: milestone acceptance within the plan).
- 2026-10-18 [#1017] (user): go
- 2026-10-18 headless: [#976]'s first worker exposed `area` and `volume` as bare `f64` (ADR-0009), since `Area` and
  `Volume` do not exist yet; its change discarded, [#976] now runs `After` [#977], and [#977]'s Files gain
  `crates/rumi-core/src/lib.rs` for the two units, as approved spec E3-05:167-170 directs (row: Split, CR triage, commit
  order, wave dispatch).
- 2026-10-18 [#1019] (user): accept
- 2026-10-24 [#1025] (user, in chat): accept; item [#1026] in M3, run before [#978] (an agent reads Onshape's mass
  properties through the API with the user's keys from the gitignored repo-root `.env`; `onshape-manual.md` and
  `CLAUDE.md` Commands change with it), answering [#1020] once its comment is on this issue (row: Split, CR triage,
  commit order, wave dispatch).
- 2026-10-24 [#1020] (user): superseded by CR [#1025], whose item [#1026] posts the Onshape comment on [#965]
- 2026-10-24 headless: CR [#1018] accepted through [#1019] as item [#1029] (E3-05 and ADR-0029 record the 1e-2 and the orientation erratum); [#977] runs `After` it and [#979] routes `triplet` to `MASS_OCCT_BSPLINE_REL`, which changes O4, so PR [#980] needs the user's `tests-changed-approved` label (ADR-0011) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: accepted CR [#1030] (stale doc `zensical.toml:20`, from [#1029]'s worker: no nav entry for ADR-0029) as item [#1031], a non-Core doc (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: accepted CR [#1032] ([#1031]'s worker: the site's `docs_dir` is `dev_docs/`, so the nav entry needs ADR-0029's symlink there); [#1031] re-scoped to add it, no new item (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: accepted CR [#1034] (the orchestrator's live `mass.py` run for [#978]: the translation is `DONE` but the scratch
  document holds only a `BLOB`, "no new Part Studio after the import") as item [#1035], `After` of [#978]: it repairs the tool CR [#1025]
  accepted, and the oracle and the acceptance tests are unchanged (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: CR [#1041] ([#979]'s worker: O4 passes; O5 misses the provisional `MASS_ONSHAPE_REL` 1e-5 on `triplet`, up to
  7.6e-5, and the Cooke, up to 1.7e-3, while the analytic fixtures match Onshape to 1.2e-15) changes an acceptance test and
  touches kill criterion Q / R5: escalated to the user as [#1042]; [#979] parked.
- 2026-10-24 [#1042] (user): accept
- 2026-10-24 headless: CR [#1041] accepted through [#1042] as item [#1048] (ADR-0030 and E3-05 record O5's Onshape routing and
  `MASS_ONSHAPE_REL`'s measured `1e-10`); [#979] runs `After` it and also sets the constant in `tolerance.rs`; the same
  `tests-changed-approved` label on PR [#980] covers O5 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: review M3 round 1 (2 blocking): accepted CR [#1049] (E3-05:136-137 states a first-point shift; the code
  shifts the box middle) as item [#1051], the spec text to the code as CR [#1011] did, and CR [#1050] (`.env` not in `.gitignore`,
  not Core) as item [#1052] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: backlog [#1053], [#1054], [#1055] and [#1056] into M3 (row: milestone acceptance within the plan);
  [#1057]-[#1060] stay plain backlog issues (a Core `scripts/` change, a fail-closed hardening, a no-test refactor, a test
  speed-up within budget).
- 2026-10-24 headless: review M3 round 2: 0 blocking; backlog [#1064] into M3 (row: milestone acceptance within the plan).
- 2026-10-24 headless: review M3 round 3: 0 blocking, nothing pulled in; M3 ticked.
- 2026-10-24 headless: M3 accepted: O4 (`reference` OCCT `mass.json`) and O5 (`fixture` Onshape `props.json`) have machine
  oracles and are green in the full gate; ADR-0029 and ADR-0030 were decided by the user ([#1019], [#1042]), none `proposed`
  (row: milestone acceptance within the plan).
- 2026-10-24 [#1065] (user): merge
- 2026-10-24 headless: catch-up of `main` as [#1065] decided: CLAUDE.md and .gitignore set to main's first (ab8ab85), so the
  merge (8f538bd) conflicted only on the roadmap, resolved by `catchup.sh`'s rule; the Onshape bullet back with "mode 600"
  (553b71c). Review M3 round 4: 0 blocking; backlog [#1075] (cure's `catchup.sh` link sort) and [#1076] (main's `[#1066]`
  link) stay plain issues (row: milestone acceptance within the plan).
- 2026-10-24 headless: `CLAUDE.md` commands re-verified after the catch-up: `scripts/setup.sh`, `check.sh`, `push.sh`, the
  oracle READMEs, `docs/agent-guide.md` exist; `rumi tools` lists the tools; the bins `rumi`, `rumi-mcp-mesh`,
  `rumi-mcp-thermal`, `rumi-mcp-structural` build; the full gate is run by `scripts/push.sh`. Status done; roadmap row Q done.
- 2026-10-24 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#1000]: https://github.com/ELEOptics/rumi/issues/1000
[#1001]: https://github.com/ELEOptics/rumi/issues/1001
[#1002]: https://github.com/ELEOptics/rumi/issues/1002
[#1003]: https://github.com/ELEOptics/rumi/issues/1003
[#1007]: https://github.com/ELEOptics/rumi/issues/1007
[#1008]: https://github.com/ELEOptics/rumi/issues/1008
[#1009]: https://github.com/ELEOptics/rumi/issues/1009
[#1010]: https://github.com/ELEOptics/rumi/issues/1010
[#1011]: https://github.com/ELEOptics/rumi/issues/1011
[#1012]: https://github.com/ELEOptics/rumi/issues/1012
[#1013]: https://github.com/ELEOptics/rumi/issues/1013
[#1014]: https://github.com/ELEOptics/rumi/issues/1014
[#1015]: https://github.com/ELEOptics/rumi/issues/1015
[#1016]: https://github.com/ELEOptics/rumi/issues/1016
[#1017]: https://github.com/ELEOptics/rumi/issues/1017
[#1018]: https://github.com/ELEOptics/rumi/issues/1018
[#1019]: https://github.com/ELEOptics/rumi/issues/1019
[#1020]: https://github.com/ELEOptics/rumi/issues/1020
[#1025]: https://github.com/ELEOptics/rumi/issues/1025
[#1026]: https://github.com/ELEOptics/rumi/issues/1026
[#1029]: https://github.com/ELEOptics/rumi/issues/1029
[#1030]: https://github.com/ELEOptics/rumi/issues/1030
[#1031]: https://github.com/ELEOptics/rumi/issues/1031
[#1032]: https://github.com/ELEOptics/rumi/issues/1032
[#1034]: https://github.com/ELEOptics/rumi/issues/1034
[#1035]: https://github.com/ELEOptics/rumi/issues/1035
[#1041]: https://github.com/ELEOptics/rumi/issues/1041
[#1042]: https://github.com/ELEOptics/rumi/issues/1042
[#1048]: https://github.com/ELEOptics/rumi/issues/1048
[#1049]: https://github.com/ELEOptics/rumi/issues/1049
[#1050]: https://github.com/ELEOptics/rumi/issues/1050
[#1051]: https://github.com/ELEOptics/rumi/issues/1051
[#1052]: https://github.com/ELEOptics/rumi/issues/1052
[#1053]: https://github.com/ELEOptics/rumi/issues/1053
[#1054]: https://github.com/ELEOptics/rumi/issues/1054
[#1055]: https://github.com/ELEOptics/rumi/issues/1055
[#1056]: https://github.com/ELEOptics/rumi/issues/1056
[#1057]: https://github.com/ELEOptics/rumi/issues/1057
[#1058]: https://github.com/ELEOptics/rumi/issues/1058
[#1059]: https://github.com/ELEOptics/rumi/issues/1059
[#1060]: https://github.com/ELEOptics/rumi/issues/1060
[#1064]: https://github.com/ELEOptics/rumi/issues/1064
[#1065]: https://github.com/ELEOptics/rumi/issues/1065
[#1075]: https://github.com/ELEOptics/rumi/issues/1075
[#1076]: https://github.com/ELEOptics/rumi/issues/1076
[#659]: https://github.com/ELEOptics/rumi/issues/659
[#678]: https://github.com/ELEOptics/rumi/issues/678
[#800]: https://github.com/ELEOptics/rumi/issues/800
[#834]: https://github.com/ELEOptics/rumi/issues/834
[#837]: https://github.com/ELEOptics/rumi/issues/837
[#850]: https://github.com/ELEOptics/rumi/issues/850
[#858]: https://github.com/ELEOptics/rumi/issues/858
[#859]: https://github.com/ELEOptics/rumi/issues/859
[#863]: https://github.com/ELEOptics/rumi/issues/863
[#866]: https://github.com/ELEOptics/rumi/issues/866
[#867]: https://github.com/ELEOptics/rumi/issues/867
[#875]: https://github.com/ELEOptics/rumi/issues/875
[#882]: https://github.com/ELEOptics/rumi/issues/882
[#883]: https://github.com/ELEOptics/rumi/issues/883
[#884]: https://github.com/ELEOptics/rumi/issues/884
[#885]: https://github.com/ELEOptics/rumi/issues/885
[#886]: https://github.com/ELEOptics/rumi/issues/886
[#887]: https://github.com/ELEOptics/rumi/issues/887
[#902]: https://github.com/ELEOptics/rumi/issues/902
[#910]: https://github.com/ELEOptics/rumi/issues/910
[#912]: https://github.com/ELEOptics/rumi/issues/912
[#915]: https://github.com/ELEOptics/rumi/issues/915
[#920]: https://github.com/ELEOptics/rumi/issues/920
[#921]: https://github.com/ELEOptics/rumi/issues/921
[#922]: https://github.com/ELEOptics/rumi/issues/922
[#932]: https://github.com/ELEOptics/rumi/issues/932
[#933]: https://github.com/ELEOptics/rumi/issues/933
[#954]: https://github.com/ELEOptics/rumi/issues/954
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#965]: https://github.com/ELEOptics/rumi/issues/965
[#966]: https://github.com/ELEOptics/rumi/issues/966
[#967]: https://github.com/ELEOptics/rumi/issues/967
[#968]: https://github.com/ELEOptics/rumi/issues/968
[#969]: https://github.com/ELEOptics/rumi/issues/969
[#970]: https://github.com/ELEOptics/rumi/issues/970
[#971]: https://github.com/ELEOptics/rumi/issues/971
[#972]: https://github.com/ELEOptics/rumi/issues/972
[#973]: https://github.com/ELEOptics/rumi/issues/973
[#974]: https://github.com/ELEOptics/rumi/issues/974
[#975]: https://github.com/ELEOptics/rumi/issues/975
[#976]: https://github.com/ELEOptics/rumi/issues/976
[#977]: https://github.com/ELEOptics/rumi/issues/977
[#978]: https://github.com/ELEOptics/rumi/issues/978
[#979]: https://github.com/ELEOptics/rumi/issues/979
[#980]: https://github.com/ELEOptics/rumi/issues/980
[#981]: https://github.com/ELEOptics/rumi/issues/981
[#982]: https://github.com/ELEOptics/rumi/issues/982
[#983]: https://github.com/ELEOptics/rumi/issues/983
[#984]: https://github.com/ELEOptics/rumi/issues/984
[#985]: https://github.com/ELEOptics/rumi/issues/985
[#986]: https://github.com/ELEOptics/rumi/issues/986
[#987]: https://github.com/ELEOptics/rumi/issues/987
[#988]: https://github.com/ELEOptics/rumi/issues/988
[#989]: https://github.com/ELEOptics/rumi/issues/989
[#990]: https://github.com/ELEOptics/rumi/issues/990
[#991]: https://github.com/ELEOptics/rumi/issues/991
[#992]: https://github.com/ELEOptics/rumi/issues/992
[#993]: https://github.com/ELEOptics/rumi/issues/993
[#994]: https://github.com/ELEOptics/rumi/issues/994
[#995]: https://github.com/ELEOptics/rumi/issues/995
[#996]: https://github.com/ELEOptics/rumi/issues/996
[#997]: https://github.com/ELEOptics/rumi/issues/997
[#998]: https://github.com/ELEOptics/rumi/issues/998
[#999]: https://github.com/ELEOptics/rumi/issues/999
