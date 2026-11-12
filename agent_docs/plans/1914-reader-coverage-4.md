# Plan [#1914]: Reader coverage 4

Status: done 2026-11-12
Branch: `plan/1914-reader-coverage-4` PR: [#1924] Depends on: plan [#1752] (done) Roadmap: `agent_docs/roadmap.md`, row AC

## Problem

R5's E3 exit (90% of the models OCCT reads, read by `rumi-step` and matched on counts, bbox, area and volume) stands at
24 of 32 (75%) after row AA (roadmap Facts, "Row AA's final scoreboard run", head 9098f88). Of the 8 refusals, 6 are
ADR-0041's healed column and stay refused by `read`. The other 2 are refused by the reader itself, CTC 2 ap203 and CTC 2
ap242-e2. Row AC maps the cases behind those two, so the reader reaches its bound under ADR-0041, 26 of 32 (81%), and
the bar goes back to the user with that number measured (the user's `coverage-keep` on [#1908]).

## Ground truth

### The count (the row's first step, run at planning)

2026-11-10, MacMini1, head bfcd262, release build, Gmsh 4.15.2 (the pinned venv). A scratch binary outside the tree
called `rumi_step::read` at `IMPORT_BOOLEAN` with `BrepChecks`. A scratch copy of the tree (`rsync` to `/tmp`, never
committed) was instrumented and patched. Fetched files in `fixtures/fetched/nist`.

**CTC 2 ap242-e2** (case F: a collapsed `u` row):

- `{e:?}`: `Nurbs(Inversion("singular Jacobian at (0, 0), a pole or an apex"))`. The inner variant is
  `rumi_nurbs::Error::Inversion`, raised by `Surface::invert` (`crates/rumi-nurbs/src/inversion.rs:143`).
- Call site: `pcurve::invert_samples` (`crates/rumi-step/src/pcurve.rs:156-159`), face [#2891], edge [#8326], sample
  `k = 1` of 8 (the cubic `interpolate` loop, `pcurve.rs:481-486`), guess `(0, 0)`.
- Entity: [#1712], a bicubic `B_SPLINE_SURFACE_WITH_KNOTS` (8 x 5 control points). Its first `u` row is five copies of
  [#15958], so the surface collapses along `u = 0`. Edge [#8326] (a cubic `B_SPLINE_CURVE_WITH_KNOTS`) ends at [#15958].
  `Face::new` (`pcurve.rs:69-78`) looks for collapsed rows at the two `v` ends only, so `face.poles` is empty. The pole
  sample is inverted to `(0, 0)` and seeds the next Newton step at the collapsed row, where `S_v = 0`. Four faces of
  the file have this form (blend corners; collapsed points at (±80.84, 351.65, -330) and (±49.76, 410.84, -330)).
  Spec E3-06 already names "a B-spline with a collapsed control row" as a pole ("Poles, seams, the whole sphere").
  The code checks only one of the two directions.
- Behind it: with collapsed `u` rows detected too (scratch patch: `Face::new` also samples the two `u` ends; a sample
  at a `u` pole takes the pole's `u` and its neighbour's `v`), the file reads, and the scratch corpus run on it alone
  scores **`Matched`**: widened 88, largest 3.84e-3 mm, declared 1e-2 mm (0.38×). The scratch patch inserted **no**
  `Singular` trim: `widen_loop_closure` (`crates/rumi-brep/src/builder.rs:421-428`) widens a trim's `ParamTol` over any
  uv gap whose two surface points coincide, which they always do on a collapsed row, so the missing trim is hidden
  (the plan [#1752] lesson of [#1840]). Case F's mapping therefore inserts it and tests it by its count. `rumi-nurbs`
  represents the surface, and no public API changes (Kill criteria, AC / R5: the `rumi-nurbs` clause does not fire).

**CTC 2 ap203** (case G: a band whose rims' vertices are off the closed direction's end):

- `{e:?}`: `Unsupported { entity: "B_SPLINE_SURFACE_WITH_KNOTS", id: 506 }`, from `closed_seam_trims`
  (`crates/rumi-step/src/topology.rs:2172-2308`). It has three refusals: rim a does not start at an end of the closed
  direction (`:2266`), rim b does not start where rim a ended (`:2272`), and the closed end's iso-curve is not the
  straight chord between the rims' vertices (`:2292`).
- Six band faces refuse, each with two `FACE_BOUND`s of one closed edge (the vertex `(u, v)` is inverted on the
  surface by a scratch grid search):

| Face | Surface | Form | Closed | Rim vertices `(u, v)` | Checks that fire |
| -- | -- | -- | -- | -- | -- |
| [#1167] | [#506] | degree 1 x 3 | v | (0.685, 0.526), (1.0, 0.5) | start, rim b, seam (239.9 mm) |
| [#1169] | [#507] | degree 1 x 3 | v | (0.663, 0.512), (1.0, 0.5) | start, rim b, seam (240.5 mm) |
| [#1473] | [#414] | rational 3 x 2 | u | (1.0, 1.0), (0, 0) | seam (2.63 mm) |
| [#1474] | [#415] | rational 3 x 2 | u | (0.970, 1.0), (0.970, 0) | start, seam (20.2 mm) |
| [#1475] | [#416] | rational 3 x 2 | u | (0.953, 0), (0.953, 1.0) | seam (2.73 mm) |
| [#1476] | [#417] | rational 3 x 2 | u | (0, 1.0), (0, 0) | seam (2.63 mm) |

So the form is general, not degree 1 x 3 only. The rims' vertices sit at the closed direction's end ([#414], [#417]),
inside it on one iso-line ([#415], [#416]), or on two different iso-lines ([#506], [#507]: `v` 0.526 against 0.5; rim a
also lies inside the surface, `u` 0.685). On the rational bands the iso-curve is curved, while the reader builds
the seam as a straight chord (`synthesise_closed_seam`, `topology.rs:2141-2144`).

- Behind it: with the three checks bypassed (scratch), the read refuses `Brep(ToleranceAboveCeiling)` on edge [#420],
  needed 240 mm. That is the bypass's wrong seam, not a second case. Nothing behind case G can be seen until G is
  mapped. A refusal found then is a CR (the row).
- What OCCT does with the skew form (measured, so the rule is not a guess): a scratch `band_skew.step`, `band.py`
  with the band 14 mm tall (rows at `z` = -2 and 12, so both rims lie inside the surface in the ruled direction) and
  the rims' vertices at 0.6 and 1.2 rad round the closed direction, neither at its end. `step_import` (OCCT 7.8.1)
  records **3 faces and 4 edges**, against `band.step`'s 3 and 3. Volume 777.48 mm³. Four edges are the two rims,
  one seam and one split: the seam runs along one vertex's iso-line and splits the other rim where it crosses it.
  That is spec E3-06's existing rule for two closed circles at differing angles on a periodic face (`plan_split`,
  `topology.rs:1887-1889`). A fitted skew seam between the two vertices, with no split, would count 3 and mismatch.
  On `main` the scratch file refuses `Brep(ToleranceAboveCeiling)`, edge 2 needing 5.65 mm (the chord seam). Two
  vertices on one iso-line ([#414]–[#417]) need no split.
- [#1733] (Deferred: "AC's planner's check"): checked on the scratch copy. The test
  `seamless_cylinder_with_a_closed_hole_reads_with_a_synthesised_seam`, with its hole mirrored to +X (across the
  seam at `u = 0`), still refuses `OuterBound { face: 120 }`. It stays open. Its other condition ("the next item
  editing `split_holes` or the synthesised seam") is the periodic seam, which no item of this plan edits.

The bound stays 26 of 32 (81%): F and G add at most these two files.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The E3-06 amendment (cases F and G, and [#1795]'s sentence) is approved by the user | given the amended spec on its issue, when the user answers, then the spec reads approved with the date (ADR-0012) | `user` the spec issue | (issue) |
| O2 | A B-spline face with a collapsed `u` row reads (case F) | given `fixtures/step/pole_row.step` (scripted), when `rumi_step::read` at `IMPORT_BOOLEAN`, then `validate()` passes and its face and edge counts, bbox, area and volume match `step_import`'s records within `MASS_OCCT_BSPLINE_REL` and the bbox constants, as `fixtures.rs::matches_the_records` compares | `reference` OCCT through `step_import`, recorded | `crates/rumi-step/tests/fixtures.rs::pole_row_matches_the_oracle` |
| O3 | A closed-direction band whose rims' vertices sit off the knot range's end, on different iso-lines, reads (case G) | the same, on `fixtures/step/band_skew.step` (OCCT: 3 faces, 4 edges) | `reference` OCCT through `step_import`, recorded | `crates/rumi-step/tests/fixtures.rs::band_skew_matches_the_oracle` |
| O4 | The count and the re-run scoreboard stand in Facts | given the count in Facts (written with the plan's publish commit) and `RUMI_CORPUS` on the 33 fetched files, when `export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"; RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture` runs, then roadmap Facts has the date, machine, Gmsh version, the matched count against R5's 29 of 32, the healed column beside it (not counted), every remaining first refusal, each matched file's line `<stem>: widened 1914, largest <to> mm, declared <u> mm (<x>×)`, and CTC 2 ap203 and CTC 2 ap242-e2 each `Matched` or their next refusal named with its CR | `measurement` the scoreboard print | (Facts) |

`read` keeps ADR-0041's ceiling throughout. No item loosens a `read` ceiling or a `closure_limit()` use. The existing
`gap.rs` and `corpus.rs::off_surface_edges_widen_within_the_uncertainty` tests guard this unchanged.

## Non-goals

- The six healed-column files (five `PcurveFit`, FTC 6 ap242-e2's `ToleranceAboveCeiling`): ADR-0041 keeps them out of
  `read`. Not this row's.
- Moving R5's bar: the user's. The next `/roadmap next` asks it again at the row's end (the row's exit).
- The quadric caller of `closed_seam_trims` (`topology.rs:1196-1199`, the Cooke's rims): it keeps its three checks
  and its line or arc seam. No corpus file refuses there.
- An exact seam curve from the control net: the seam is the iso-curve fitted within the import tolerance (exact
  already when the other direction is degree 1). Next plan, if a model needs it.
- AA's and AB's review backlog in Deferred ([#1733], [#1745], [#1790], [#1804], [#1805], [#1806], [#1891], [#1746],
  [#1900], [#1901]): on the conditions written there. [#1733]'s check was run (Ground truth). [#1806]'s condition is
  met: both new fixtures are over 1 mm³.
- A surface collapsed in both directions, or a band closed in both: no corpus file has the form.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#1843] | absorb | case G; reused as M2's seam item |
| [#955] | absorb | the second rim's hint carries the first rim's `v`: M2's rim item hints each rim at its own vertex |
| [#954] | absorb | one seam-edge helper: Deferred makes it "the next item editing `synthesise_closed_seam`", M2's seam item |
| [#1619] | absorb | the all-samples-at-a-pole refusal: M1's pole item rewrites that anchor for `u` poles and adds its test |
| [#1795] | absorb | its one sentence goes into the E3-06 amendment (M1, spec item) |
| [#1733] | related | the check was run at planning: it still refuses (Ground truth). Not this plan's seam |
| [#886] | related | evaluation errors read as inversion errors; not needed for F or G |

## Constraints and assumptions

- No new `rumi-core::tolerance` constant (the row; `tolerance.rs` is on neither plan's Files). A constant the row
  cannot do without is a CR. The seam fit uses the import tolerance `self.tol`. Its sample and span counts are
  crate constants, as `MAX_SPANS` is.
- No ADR. No `rumi-nurbs` public API change (Kill criteria, AC / R5).
- Immutable tests stay unchanged (ADR-0011). Named guards: `topology.rs::tests::closed_seam_hint_carries_the_rim_v`
  (the hints still go through `closed_seam_trims`' `fit`, so `SEAM_HINTS` is still filled),
  `cooke_ruled_annulus_reads_with_a_synthesised_seam`, `closed_bspline_annulus_reads_with_a_synthesised_seam`,
  `a_sphere_octant_maps_its_pole_as_a_singular_trim`, and `fixtures.rs::{band,cooke,octant,apex}_matches_the_oracle`.
- Independent of plan [#1772] (AB): no file in `rumi-mesh-tet`, `rumi-validate`'s Delaunay check, spec E4-08 or
  `07-references.md`.
- Every fixture's records come from `step_import` (\`cargo run --release -p rumi-mesh-gmsh --example record_oracle --
  <dir>`, as AA's did). A fixture written as STEP text pins `FILE_NAME`, as `band.py` and `gap.py` do.
- A refusal found behind case F or G is a CR, not a free item (Z's and AA's rule).

## Decisions

- Relies on ADR-0004 (the OCCT oracle), ADR-0011 (immutable tests), ADR-0012 (the spec approved on its issue),
  ADR-0037 and ADR-0041 (the ceiling `read` keeps).
- Writes no ADR.
- Core changes, approved with the plan: spec E3-06 amended (`agent_docs/specs/E3-06-step-reader.md`, an approved spec),
  by M1's spec item. No other core path.

## Milestones

### M1: the spec amended, and a collapsed `u` row reads ✅ done 2026-11-10 GitHub: `P1914 M1: Spec and collapsed row`

Demo: `cargo test --release -p rumi-step --test fixtures pole_row_matches_the_oracle` passes; `cargo test -p rumi-step --lib a_collapsed_row_maps_its_pole_as_a_singular_trim` passes; the spec issue shows the user's approval. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1915] | E3-06 amendment [SPEC]. Case F: in "Poles, seams, the whole sphere", a collapsed row is looked for at all four ends of the domain, and where two trims meet at a B-spline's collapsed row with different coordinates along it a `Singular` trim joins them; in "Pcurves" step 2, a sample at a `u` pole takes the pole's `u` and its neighbour's `v`. Case G: the band rule extends "two closed circles at differing angles" to a closed B-spline band. The seam runs along the closed direction's iso-line through rim a's vertex; rim b is split where it crosses that line when its vertex is off it (OCCT's 4 edges on `band_skew`, Ground truth); the rims' pcurves start at their vertices, unwrapped across the knot range's end; the seam's 3D curve is the iso-curve, fitted within the import tolerance; the refusal stays where the fit or the crossing fails, naming the surface. [#1795]'s sentence ("a rational quadratic edge on a plane is its exact rational quadratic image; any other trim is fitted") | one amendment for the row because the row asks for one and ADR-0012 puts each through the user; considered a separate case G amendment after M1, ruled out because OCCT's count was measured at planning (Ground truth), so the rule rests on no unmeasured fact | `agent_docs/specs/E3-06-step-reader.md` | (the user's approval on the issue) |  |
| [#1916] | M1 acceptance test, skipped: `pole_row.py` writes `pole_row.step` as STEP text (modelled on NIST CTC 2 ap242-e2 face [#2891]: a square pyramid, at least 1 mm³, whose four sides are degree 1 x 2 `B_SPLINE_SURFACE_WITH_KNOTS` with a collinear middle control column, so they stay flat and are not classed as planes, their `u = 0` row collapsed onto the apex; one apex edge a cubic `B_SPLINE_CURVE_WITH_KNOTS`; the base a plane; `FILE_NAME` pinned), records from `step_import`, and `pole_row_matches_the_oracle` `#[ignore = "#1919: case F not mapped"]` | STEP text because OCCT writes a pyramid side as a `PLANE`, not as a collapsed B-spline; considered a Gmsh `occ` script, ruled out because it does not write the form (the row, finding 7). Degree 1 x 2 and the cubic edge because `fit_from` classes a degree 1 x 1 surface as a plane and fits degree-1 edges in the two-sample branch (`pcurve.rs:459`, `:475-480`), not the 8-sample loop where face [#2891] fails. Stop: the read on `main` must refuse `Nurbs` from the 8-sample loop as CTC 2 ap242-e2 does, else CR with face [#2891]'s bicubic patch | `fixtures/step/pole_row.py` (and its `.step`, `.oracle.json`, `.mass.json`), `fixtures/README.md`, `crates/rumi-step/tests/fixtures.rs` | `fixtures.rs::pole_row_matches_the_oracle` (ignored) |  |
| [#1917] | Case F, pcurves: `Face::new` looks for collapsed rows at the two `u` ends as well as the two `v` ends, behind a `pub(crate)` pole query `topology.rs` can call; `invert_samples` and `gap` skip a sample at either kind of pole (it takes the pole's coordinate and its neighbour's other one); the all-samples-at-a-pole refusal covers both kinds, with its test (absorbs [#1619]); the quirk that `widen_loop_closure` hides a missing `Singular` trim goes in the quirks file | in `pcurve.rs` because the pole guard is already there and the scratch patch read CTC 2 ap242-e2 with it (Ground truth); considered a fallback in `rumi_nurbs::Surface::invert` at a singular Jacobian, ruled out because it changes the behaviour of a `rumi-nurbs` function phos-core consumes, and the row keeps such changes out (Kill criteria, AC / R5) | `crates/rumi-step/src/pcurve.rs`, `agent_docs/knowledge/11-quirks.md` | `pcurve.rs::tests::a_collapsed_u_row_is_a_pole`, `pcurve.rs::tests::an_edge_wholly_at_a_pole_is_refused_naming_it` | [#1915], [#1916] |
| [#1918] | Case F, topology: `insert_pole_trims` generalised from `&Quadric` to any face with a pole (the quadric's, or `pcurve`'s query on a B-spline), so a B-spline's collapsed row gets its `Singular` trim; the README's pole rule updated | one generalised function because `insert_pole_trims` already does this for quadrics; considered a B-spline copy, ruled out because it duplicates the loop walk and its tests | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `topology.rs::tests::a_collapsed_row_maps_its_pole_as_a_singular_trim` (on `pole_row.step`, counting `TrimKind::Singular` as `a_sphere_octant_maps_its_pole_as_a_singular_trim` does) | [#1917] |
| [#1919] | Unskip M1's acceptance test | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-step/tests/fixtures.rs` | `fixtures.rs::pole_row_matches_the_oracle` | [#1918] |
| [#1931] | Drop `insert_pole_trims`' early return for an empty `PoleRows::Surface` (CR [#1930], review M1 round 1) | delete it because the loop already returns `out` unchanged when no point is on a row; considered keeping it as a fast path, ruled out because no commit gave a reason and it costs a branch for two evaluations per trim | `crates/rumi-step/src/topology.rs` | (existing: `a_collapsed_row_maps_its_pole_as_a_singular_trim`, `pole_row_matches_the_oracle`) |  |
| [#1932] | The all-at-a-pole refusal names the pole: axis and value (review M1 round 1, backlog pulled in) | in the message `invert_samples` already formats because the amended spec says "refused naming the pole"; considered amending the spec to "naming the edge", ruled out because the code change is one line and needs no approval | `crates/rumi-step/src/pcurve.rs` | `pcurve.rs::tests::an_edge_wholly_at_a_pole_is_refused_naming_the_pole` |  |
| [#1934] | The pole-naming test checks the analytic pole value, 0 on both cones (review M1 round 2, backlog pulled in) | an added literal assertion because the expected value came from `Face::new`, the code under test; considered replacing the computed check, ruled out because an added assertion keeps the existing one (ADR-0011) | `crates/rumi-step/src/pcurve.rs` | `pcurve.rs::tests::an_edge_wholly_at_a_pole_is_refused_naming_the_pole` (an assertion added) |  |
| [#1935] | `insert_pole_trims` evaluates the pcurve ends only after `rows.at` finds a pole (review M1 round 2, backlog pulled in) | a reorder because the evaluations are needed only at a pole; considered restoring the early return, ruled out because CR [#1930] removed it and the reorder covers quadric faces too | `crates/rumi-step/src/topology.rs` | `topology.rs::tests::insert_pole_trims_leaves_a_loop_with_no_pole_unchanged` (added; the pre-commit hook asks for one), and the existing `a_collapsed_row_maps_its_pole_as_a_singular_trim`, `pole_row_matches_the_oracle` |  |

### M2: a band with its vertices anywhere reads, and the scoreboard ✅ done 2026-11-12 GitHub: `P1914 M2: Band seam and scoreboard`

Demo: `cargo test --release -p rumi-step --test fixtures band_skew_matches_the_oracle` passes, and roadmap Facts holds the dated 33-file run with CTC 2 ap203 and ap242-e2 `Matched` (or their next refusal and its CR). Proves: O3, O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1920] | M2 acceptance test, skipped: a new `band_skew.py`, a copy of `band.py` with the skew lines (Ground truth's scratch: rows at `z` = -2 and 12, the rims' vertices at 0.6 and 1.2 rad), writes `band_skew.step`, records from `step_import` (3 faces, 4 edges), and `band_skew_matches_the_oracle` `#[ignore = "#1923: case G not mapped"]`; `band.py` untouched (CR [#1941]) | a new script because editing `band.py`, an existing fixture, trips `check-immutable` and needs an ADR and the human's label (CR [#1941]); considered `band.py --skew`, ruled out by that CR, accepting the ~130 duplicated lines. Stop: the read on the plan branch must refuse (`Unsupported` from `closed_seam_trims`, or `ToleranceAboveCeiling`), else CR | `fixtures/step/band_skew.py` (and `band_skew.step`, `.oracle.json`, `.mass.json`), `fixtures/README.md`, `crates/rumi-step/tests/fixtures.rs` | `fixtures.rs::band_skew_matches_the_oracle` (ignored) |  |
| [#1921] | Case G, rims: `closed_seam_trims` hints each rim at its own vertex's parameter, unwrapped across the closed direction's end, still through its `fit` closure so `SEAM_HINTS` records it (absorbs [#955]) | through `fit` because `closed_seam_hint_carries_the_rim_v` reads `SEAM_HINTS` (ADR-0011); considered inverting the vertices outside `fit`, ruled out because that test would change | `crates/rumi-step/src/topology.rs` | `topology.rs::tests::each_rim_is_hinted_at_its_own_vertex` (added; the existing hint test unchanged) | [#1915], [#1920] |
| [#1843] reuse | Case G, seam: on the B-spline band path only, the seam's vertices are found before its edge is made (in the pre-pass, as `plan_split` does for circles, so the cap face sharing rim b uses its halves too); the seam runs on the closed direction's iso-line through rim a's vertex, and rim b is split there when its vertex is off it, as one edge on a sub-domain of its curve; the seam's 3D curve is the iso-curve interpolated through the surface and doubled until within the import tolerance, with `pcurve::interpolate` generalised over dimension, not a second solver; one seam-edge helper for both synthesisers (absorbs [#954]); the refusal where the fit or the crossing fails names the surface; the quadric caller keeps its three checks; the README's seam rule updated | the split form because OCCT counts 4 edges on `band_skew` (Ground truth) and the spec already splits circles this way; considered a fitted seam between the two vertices with no split, ruled out because it counts 3 edges and mismatches OCCT | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/pcurve.rs`, `crates/rumi-step/README.md` | `topology.rs::tests::a_skew_band_splits_its_second_rim_at_the_seam`, `topology.rs::tests::a_band_whose_seam_cannot_be_fitted_is_unsupported_naming_its_surface` | [#1921] |
| [#1922] | The scoreboard: O4's command on the 33 fetched files; a record found wrong is re-recorded first (`fixtures/fetched/nist/<stem>.oracle.json`, not committed, as Z and AA did), and named in Facts | forced (the row's exit: one corpus run, at the row's end, with Facts' `--release` command) | `agent_docs/roadmap.md` | (Facts) | [#1919], [#1843] |
| [#1949] | `BAND_SPLIT: DistTol = 1e-5 mm` in `rumi-core::tolerance`, and spec E3-06's "on one iso-line" read as within it (CR [#1947], accepted on [#1948]) | a distance because the user accepted option (a), and CTC 2 ap203's offsets were measured in mm (no split at 3.3e-6, OCCT's split at 8.6e-5); considered a parametric tolerance on `u` (option b), ruled out by that answer; the reader's use of it stays in [#1946], so this item is the Core change alone | `crates/rumi-core/src/tolerance.rs`, `agent_docs/specs/E3-06-step-reader.md` | `tolerance.rs::tests::band_split_lies_between_the_measured_rim_offsets` |  |
| [#1946] | CTC 2 ap203's one-edge count difference behind case G (CR [#1945], found by [#1922]): find the edge by comparing per-face edge counts on the six bands, map it so the counts match OCCT's (487 faces, 1201 edges; re-scoped by CR [#1952]), test the cause on a fixture-free form | bisect by face then edge class because faces match (487) and the record re-records byte-identically, so the reader's band split or seam is the first suspect; considered taking it as Gmsh's convention, ruled out until the per-face counts show it (that outcome is a CR: a spec E3-06 counting rule) | `crates/rumi-step/src/topology.rs`, `agent_docs/roadmap.md` | `topology.rs::tests::<the cause>` (named when found) | [#1949] |
| [#1963] | A closed B-spline edge cut a few micrometres from its closing point keeps its sliver (CR [#1962], found by [#1957]): `clipped_bspline_curve`'s `locate` decides a tie at the closing point by the side the point lies on | in `geometry.rs` because the halves of rim b come from `Geometry::curve`, whose clamped projection ties at the closing point and gives the whole curve twice (#1474's 2.001×); considered building the halves in `topology.rs`, ruled out because `cut` is private to `geometry.rs` and it would duplicate `project_onto` | `crates/rumi-step/src/geometry.rs` | `geometry.rs::tests::a_closed_bspline_split_near_its_closing_point_keeps_the_sliver` |  |
| [#1957] | CTC 2 ap203's band face `#1474` reads at 2.001× OCCT's area (CR [#1955], accepted on [#1956]): find why its domain is covered twice and map it, on a fixture-free closed rational band whose rim vertices share one `u` inside the domain | band face first because its five siblings match within about 1e-4, so a narrower seam or rim-trim defect is the suspect (the CR's reading, accepted by the user); considered firing AC / R5, ruled out by that answer. Stop: a cause in spec E3-06's case G rule itself is a CR (the kill criterion) | `crates/rumi-step/src/topology.rs` | `topology.rs::tests::<the cause>` (named when found; its band's rim b a closed B-spline, CR [#1962]) | [#1946], [#1963] |
| [#1958] | CTC 2 ap203's reversed plane `#1129` with two plain `FACE_BOUND`s and no outer bound reads at 0.17× OCCT's area (CR [#1955], accepted on [#1956]): find which loop the reader takes as outer, or how it orients them on a reversed face, and map it on a fixture-free face of that form | its own item because the cause is not case G's and touches the outer-bound choice, not the seam; considered folding it into [#1957], ruled out because the two causes are unrelated | `crates/rumi-step/src/topology.rs` | `topology.rs::tests::<the cause>` (named when found) | [#1957] |
| [#1954] | CTC 2 ap203's area mismatch once its counts match (CR [#1952], accepted on [#1953]); after CR [#1955] (accepted on [#1956]) found its two causes, mapped by [#1957] and [#1958], it is the corpus re-run alone: re-run O4's command and update Facts' row AC paragraph (CRs [#1945], [#1952], [#1955] resolved); a mismatch still left is a CR | re-scoped because the causes became their own items (CR [#1955]); considered keeping the fixes in it, ruled out because each needs its own test | `agent_docs/roadmap.md` | (Facts) | [#1957], [#1958] |
| [#1969] | `crossing`'s on-line check compares two surface points, not the rim's 3D vertex with the iso-line's point (review M2 round 1, backlog pulled in) | surface points because the edge's distance off its surface is within the import tolerance and must not count against `BAND_SPLIT`; considered testing the 3D vertex at the import tolerance, ruled out because `BAND_SPLIT` is the spec's on-line threshold (CR [#1947]) | `crates/rumi-step/src/pcurve.rs` | `pcurve.rs::tests::a_rim_off_its_band_with_its_vertex_on_the_line_is_not_split` |  |
| [#1970] | `plan_band_split`'s doc says the pre-pass refuses a band whose crossing is not found; the iso-curve fit's refusal gets its own test (review M2 round 1, backlog pulled in) | a doc fix and an added test because the existing test is refused by the crossing, not the fit; considered renaming it, ruled out because tests are immutable (ADR-0011) | `crates/rumi-step/src/topology.rs` | `topology.rs::tests::a_band_whose_iso_curve_cannot_be_fitted_is_unsupported_naming_its_surface` |  |
| [#1971] | `closed_seam_trims` refuses when rim b's last part does not end at rim a's start on the interior path (review M2 round 1, backlog pulled in) | a `near(a2, au, av)` guard because `widen_loop_closure` would hide a gap of a period (the M1 quirk) and give a wrong mass; considered clamping `a2` again, ruled out because the interior path removed the clamp on purpose | `crates/rumi-step/src/topology.rs` | `topology.rs::tests::a_band_whose_rims_do_not_meet_on_the_seam_is_refused` |  |
| [#1972] | The fixtures README and `band_skew.py`'s docstring say band_skew reads (review M2 round 1, backlog pulled in) | docs only, `band_skew.step` byte-identical, because the file is new on this branch, so `check-immutable` sees no modified fixture; considered leaving the quoted docstring, ruled out because it names the solid `band` | `fixtures/README.md`, `fixtures/step/band_skew.py` | (none, docs: `band_skew_matches_the_oracle` unchanged) |  |
| [#1979] | `crossing`'s doc comment states the on-line check as built: the start's projection onto the surface within `tolerance` of the line (CR [#1978], review M2 round 2) | a doc sentence because #1969 changed the check and left the contract; considered rewording the inline comment only, ruled out because the function's doc is its contract | `crates/rumi-step/src/pcurve.rs` | (none, docs: `a_rim_off_its_band_with_its_vertex_on_the_line_is_not_split` unchanged) |  |
| [#1980] | #1971's rim guard is tested on the quadric closed-seam path (review M2 round 2, backlog pulled in) | an added test because the guard runs on both paths and only the band path is covered; considered scoping the guard to the band path, ruled out because the same gap is the same defect there | `crates/rumi-step/src/topology.rs` | `topology.rs::tests::a_cylinder_whose_rims_do_not_meet_on_the_seam_is_refused` |  |
| [#1981] | The iso-curve fit test asserts each of its fixture edits matched once (review M2 round 2, backlog pulled in) | added assertions because a silent no-op replace would pass through the crossing refusal; considered matching the error message, ruled out because both refusals format the same `Unsupported` | `crates/rumi-step/src/topology.rs` | `topology.rs::tests::a_band_whose_iso_curve_cannot_be_fitted_is_unsupported_naming_its_surface` (assertions added) |  |
| [#1982] | `closed_seam_trims`' doc lists the rim-meet refusal (review M2 round 2, backlog pulled in) | docs only because #1971 added a refusal the doc does not list; considered nothing smaller | `crates/rumi-step/src/topology.rs` | (none, docs) |  |
| [#1984] | #1980's quadric rim-guard test builds its fixture with `edited` (review M2 round 3, backlog pulled in) | the existing helper because it asserts each edit changed the text, the check #1981 added to the sibling test; considered a per-pattern count as #1981 did, ruled out because `edited` already does it nine lines above | `crates/rumi-step/src/topology.rs` | `topology.rs::tests::a_cylinder_whose_rims_do_not_meet_on_the_seam_is_refused` (its edits checked; new on this branch) |  |
| [#2004] | Roadmap Facts' row AC scoreboard paragraph links its six issues (review M2 round 5, backlog pulled in) | add the six link definitions because the paragraph's text is right and only the definitions are missing; considered unlinking the numbers, ruled out because every other issue in Facts is linked | `agent_docs/roadmap.md` | (none, docs: every `[#n]` used in the roadmap is defined) |  |
| [#2005] | The roadmap defines `[#1914]` once (review M2 round 6, backlog pulled in) | delete the second definition because the catch-up merge kept both sides' identical lines; considered deleting main's copy, ruled out because it moves a line on main's side for no reason | `agent_docs/roadmap.md` | (none, docs: `[#1914]:` defined once) |  |
| [#1923] | Unskip M2's acceptance test | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-step/tests/fixtures.rs` | `fixtures.rs::band_skew_matches_the_oracle` | [#1843], [#1922] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The flat degree 1 x 2 sides do not reproduce case F's singular Jacobian | no red test for M1 | M1's fixture item checks the refusal on `main` first. Its stop is a CR with face [#2891]'s bicubic patch |
| `band_skew`'s 4th edge is not the rim split (Ground truth infers it from the count) | O3's counts or masses disagree | the seam item's test compares the edges' ends with OCCT's; else CR |
| A refusal waits behind case G on CTC 2 ap203 (unseen at planning) | the file stays refused | a CR (the row). The Kill criteria, AC / R5, fire after one CR on the case's mapping |
| The fitted seam needs a new tolerance | a Core change | the row: CR. The fit uses `self.tol` |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-11-10 headless: the count run at planning, before any item (Ground truth; the row's "first, the count"), and written to roadmap Facts with the plan's publish (row: Choose, add or reorder rows).
- 2026-11-10 headless: case G's rule departs from the row's wording ("its seam on any isoparametric line, or the refusal kept"): [#506] and [#507]'s vertices lie on two iso-lines, and OCCT's 4 edges on the scratch `band_skew` show the seam on one and a split of the other rim. The row's rule is kept for [#414]–[#417], and the split is spec E3-06's existing rule for circles (row: Choose, add or reorder rows).
- 2026-11-10 headless: plan critic (Fable) applied: case F split into pcurve and topology items, with a `Singular` count test (the scratch read hid the missing trim); OCCT's count on the skew band measured at planning, which changed case G from a fitted skew seam to the split form; the rim item kept apart from the seam item, with the hint test unchanged; the quadric caller keeps its checks; [#954] and [#1619] absorbed (their Deferred conditions name these items); [#1733]'s check run; READMEs moved into the items that change the behaviour; O4 carries the exact command and line form; the pyramid sides made degree 1 x 2 with a cubic edge so the 8-sample loop runs. Rejected: none (row: Choose, add or reorder rows).
- 2026-11-10 headless: one fixture per case, as the row sizes it; ten items against the row's "about six", each added for a test the critic found missing (row: Choose, add or reorder rows).
- 2026-11-10 [#1928] (user): approve
- 2026-11-10 headless: CR [#1930] (review M1 round 1, the unneeded early return in `insert_pole_trims`) accepted, keeps every invariant; fixed by [#1931] (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-10 headless: backlog [#1932] into M1 (row: milestone acceptance within the plan). [#1933] (pole-membership tolerance) stays backlog: it needs the spec's lines 51 and 220 settled first.
- 2026-11-10 headless: backlog [#1934] and [#1935] into M1, from review M1 round 2 (0 blocking) (row: milestone acceptance within the plan).
- 2026-11-10 headless: review M1 round 3: 0 blocking, nothing pulled in; CR [#1930] resolved; its one backlog finding (row [#1935]'s Tests cell) fixed here.
- 2026-11-10 headless: M1 demo escalated, not accepted: O1's oracle is `user` (row: milestone acceptance within the plan).
- 2026-11-10 [#1936] (user): go
- 2026-11-10 [#1942] (user): accept
- 2026-11-10 headless: CR [#1941] accepted on [#1942]: [#1920] re-scoped to a new `band_skew.py`, `band.py` untouched, its stop reading the `Unsupported` refusal from `closed_seam_trims` too (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-11 headless: [#1922]'s scoreboard: 25 of 32 matched, CTC 2 ap242-e2 `Matched`, CTC 2 ap203 `Mismatched("counts")` (1200 edges against 1201; the record re-records byte-identically). CR [#1945] filed and accepted, keeps every invariant, its fix in `topology.rs`, on the plan's Files; fixed by [#1946]. It is case G's first CR on the mapping: a mismatch left on a case G entity after it fires AC / R5 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-11 [#1948] (user): accept
- 2026-11-11 headless: CR [#1947] accepted on [#1948] (a new Core tolerance and an approved-spec sentence: the user's); core item [#1949] created, [#1946] runs after it with `BAND_SPLIT` as `crossing`'s threshold (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-11 [#1953] (user): accept
- 2026-11-11 headless: CR [#1952] accepted on [#1953] (plan scope and the kill criterion: the user's): [#1946] re-scoped to the count fix, its stop "counts match"; new item [#1954] finds the area mismatch, runs after it, and does the Facts update (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-11 [#1956] (user): accept
- 2026-11-11 headless: CR [#1955] accepted on [#1956] (the kill criterion and plan scope: the user's): `#1474`'s 2× area taken as a narrower band defect, not AC / R5 fired; new items [#1957] (band face `#1474`) and [#1958] (reversed plane `#1129`); [#1954] re-scoped to the corpus re-run and Facts, after both (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-11 headless: CR [#1962] (from [#1957]: a closed B-spline edge cut near its closing point clips to the whole curve twice, so #1474's rim b is covered twice) accepted, keeps every invariant, no Core path; fix item [#1963] in `geometry.rs`, [#1957] runs after it (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-11 headless: [#1958] resolved by [#1963] (41f0dc6), no change of its own: at HEAD `#1129`'s outer loop is the 10-edge one, as `finish_face` picks it, and both two-loop planes read within 6.5e-5 of OCCT's 50023.80. At 41f0dc6~1 the read fails on loop closure behind the closed B-spline hole's split, so the 0.17× came from that split, not from the outer-bound choice. [#1954]'s corpus re-run is its check (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-11 headless: [#1957] resolved by [#1963] (41f0dc6), no change of its own: at HEAD a scratch read of CTC 2 ap203 gives area 2481838.30 mm² against OCCT's 2481829.95 (3.4e-6 relative) and volume within 6.8e-5, so band face `#1474`'s doubling (about 10494 mm², 0.4%) is gone; its rim b was the closed B-spline whose clamped projection tied at the closing point. No red-first test (the defect does not reproduce at HEAD); `geometry.rs::tests::a_closed_bspline_split_near_its_closing_point_keeps_the_sliver` guards the cause and [#1954]'s corpus re-run is its check (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-11 headless: review M2 round 1: 0 blocking, 7 backlog. Backlog [#1969], [#1970], [#1971] and [#1972] into M2, each one file or two and named (row: milestone acceptance within the plan). [#1973] (seam trims found by position), [#1974] (an inline epsilon: an assertion change or a Core constant) and [#1975] (pre-pass cost) stay backlog.
- 2026-11-11 headless: review M2 round 2: 1 blocking, 3 backlog. CR [#1978] (`crossing`'s stale doc) accepted, keeps every invariant, fixed by [#1979] (row: Split, CR triage, commit order, wave dispatch). Backlog [#1980], [#1981] and [#1982] into M2, each one file and named (row: milestone acceptance within the plan).
- 2026-11-11 headless: review M2 round 3: 0 blocking, 1 backlog; CR [#1978] resolved by [#1979]. Backlog [#1984] into M2, one file and named (row: milestone acceptance within the plan).
- 2026-11-12 [#1985] (user): retry and re-examine the 30min timeout. I would prefer if there was a way to test if work was still being done and not have a numeric timeout.
- 2026-11-12 headless: review M2 round 4: 0 blocking, 0 backlog, nothing pulled in; every carried CR resolved. #1984 labelled `done` (316198a, pushed with 254be69).
- 2026-11-12 headless: M2 accepted, its oracles (O3 `reference`, O4 `measurement`) all machine (row: milestone acceptance within the plan).
- 2026-11-12 headless: catch-up merge of `main` (d69c865): the roadmap conflict resolved as main's row AC with `[#1914]` and `active`, main's row AD kept, and row AC's count paragraph moved from inside the Plans table into Facts. Review M2 round 5 on the merge: 0 blocking, 1 backlog; backlog [#2004] into M2, one file and named (row: milestone acceptance within the plan). M2's tick stands; the plan is not marked done until [#2004] lands and a round says 0 blocking with nothing pulled in.
- 2026-11-12 headless: review M2 round 6: 0 blocking, 1 backlog. Backlog [#2005] (a duplicate `[#1914]` definition the catch-up merge kept) into M2, one file and named (row: milestone acceptance within the plan).
- 2026-11-12 headless: review M2 round 7: 0 blocking, nothing pulled in; [#2004] and [#2005] done (dbcb175, 6d0f1b3).
- 2026-11-12 headless: `CLAUDE.md`'s commands re-verified: `scripts/check.sh` green in full at the start of this run and on each `scripts/push.sh`, `scripts/check.sh --fast` green, `rumi tools` lists the tools, and `scripts/setup.sh`, the Gmsh venv, `tools/oracle-onshape/mass.py`, `docs/agent-guide.md` and the three `rumi-mcp-*` binaries exist.
- 2026-11-12 headless: plan done; roadmap row AC marked done (26 of 32 matched, R5 not met; the bar waits for AD's verdict).
- 2026-11-12 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#1167]: https://github.com/ELEOptics/rumi/issues/1167
[#1169]: https://github.com/ELEOptics/rumi/issues/1169
[#1473]: https://github.com/ELEOptics/rumi/issues/1473
[#1474]: https://github.com/ELEOptics/rumi/issues/1474
[#1475]: https://github.com/ELEOptics/rumi/issues/1475
[#1476]: https://github.com/ELEOptics/rumi/issues/1476
[#15958]: https://github.com/ELEOptics/rumi/issues/15958
[#1619]: https://github.com/ELEOptics/rumi/issues/1619
[#1712]: https://github.com/ELEOptics/rumi/issues/1712
[#1733]: https://github.com/ELEOptics/rumi/issues/1733
[#1745]: https://github.com/ELEOptics/rumi/issues/1745
[#1746]: https://github.com/ELEOptics/rumi/issues/1746
[#1752]: https://github.com/ELEOptics/rumi/issues/1752
[#1772]: https://github.com/ELEOptics/rumi/issues/1772
[#1790]: https://github.com/ELEOptics/rumi/issues/1790
[#1795]: https://github.com/ELEOptics/rumi/issues/1795
[#1804]: https://github.com/ELEOptics/rumi/issues/1804
[#1805]: https://github.com/ELEOptics/rumi/issues/1805
[#1806]: https://github.com/ELEOptics/rumi/issues/1806
[#1840]: https://github.com/ELEOptics/rumi/issues/1840
[#1843]: https://github.com/ELEOptics/rumi/issues/1843
[#1891]: https://github.com/ELEOptics/rumi/issues/1891
[#1900]: https://github.com/ELEOptics/rumi/issues/1900
[#1901]: https://github.com/ELEOptics/rumi/issues/1901
[#1908]: https://github.com/ELEOptics/rumi/issues/1908
[#1914]: https://github.com/ELEOptics/rumi/issues/1914
[#1915]: https://github.com/ELEOptics/rumi/issues/1915
[#1916]: https://github.com/ELEOptics/rumi/issues/1916
[#1917]: https://github.com/ELEOptics/rumi/issues/1917
[#1918]: https://github.com/ELEOptics/rumi/issues/1918
[#1919]: https://github.com/ELEOptics/rumi/issues/1919
[#1920]: https://github.com/ELEOptics/rumi/issues/1920
[#1921]: https://github.com/ELEOptics/rumi/issues/1921
[#1922]: https://github.com/ELEOptics/rumi/issues/1922
[#1923]: https://github.com/ELEOptics/rumi/issues/1923
[#1928]: https://github.com/ELEOptics/rumi/issues/1928
[#1930]: https://github.com/ELEOptics/rumi/issues/1930
[#1931]: https://github.com/ELEOptics/rumi/issues/1931
[#1932]: https://github.com/ELEOptics/rumi/issues/1932
[#1933]: https://github.com/ELEOptics/rumi/issues/1933
[#1934]: https://github.com/ELEOptics/rumi/issues/1934
[#1935]: https://github.com/ELEOptics/rumi/issues/1935
[#1936]: https://github.com/ELEOptics/rumi/issues/1936
[#1941]: https://github.com/ELEOptics/rumi/issues/1941
[#1942]: https://github.com/ELEOptics/rumi/issues/1942
[#1945]: https://github.com/ELEOptics/rumi/issues/1945
[#1946]: https://github.com/ELEOptics/rumi/issues/1946
[#1954]: https://github.com/ELEOptics/rumi/issues/1954
[#1952]: https://github.com/ELEOptics/rumi/issues/1952
[#1947]: https://github.com/ELEOptics/rumi/issues/1947
[#1948]: https://github.com/ELEOptics/rumi/issues/1948
[#1949]: https://github.com/ELEOptics/rumi/issues/1949
[#1953]: https://github.com/ELEOptics/rumi/issues/1953
[#1956]: https://github.com/ELEOptics/rumi/issues/1956
[#2891]: https://github.com/ELEOptics/rumi/issues/2891
[#414]: https://github.com/ELEOptics/rumi/issues/414
[#415]: https://github.com/ELEOptics/rumi/issues/415
[#416]: https://github.com/ELEOptics/rumi/issues/416
[#417]: https://github.com/ELEOptics/rumi/issues/417
[#420]: https://github.com/ELEOptics/rumi/issues/420
[#506]: https://github.com/ELEOptics/rumi/issues/506
[#507]: https://github.com/ELEOptics/rumi/issues/507
[#8326]: https://github.com/ELEOptics/rumi/issues/8326
[#886]: https://github.com/ELEOptics/rumi/issues/886
[#954]: https://github.com/ELEOptics/rumi/issues/954
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#1955]: https://github.com/ELEOptics/rumi/issues/1955
[#1957]: https://github.com/ELEOptics/rumi/issues/1957
[#1958]: https://github.com/ELEOptics/rumi/issues/1958
[#1962]: https://github.com/ELEOptics/rumi/issues/1962
[#1963]: https://github.com/ELEOptics/rumi/issues/1963
[#1969]: https://github.com/ELEOptics/rumi/issues/1969
[#1970]: https://github.com/ELEOptics/rumi/issues/1970
[#1971]: https://github.com/ELEOptics/rumi/issues/1971
[#1972]: https://github.com/ELEOptics/rumi/issues/1972
[#1973]: https://github.com/ELEOptics/rumi/issues/1973
[#1974]: https://github.com/ELEOptics/rumi/issues/1974
[#1975]: https://github.com/ELEOptics/rumi/issues/1975
[#1978]: https://github.com/ELEOptics/rumi/issues/1978
[#1979]: https://github.com/ELEOptics/rumi/issues/1979
[#1980]: https://github.com/ELEOptics/rumi/issues/1980
[#1981]: https://github.com/ELEOptics/rumi/issues/1981
[#1982]: https://github.com/ELEOptics/rumi/issues/1982
[#1984]: https://github.com/ELEOptics/rumi/issues/1984
[#1985]: https://github.com/ELEOptics/rumi/issues/1985
[#2004]: https://github.com/ELEOptics/rumi/issues/2004
[#2005]: https://github.com/ELEOptics/rumi/issues/2005
[#1924]: https://github.com/ELEOptics/rumi/pull/1924
