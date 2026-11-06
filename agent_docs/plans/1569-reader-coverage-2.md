# Plan [#1569]: Reader coverage 2

Status: done 2026-11-05
Branch: `plan/1569-reader-coverage-2` PR: none yet Depends on: plan [#1449] (done) Roadmap: `agent_docs/roadmap.md`, row Z

## Problem

R5's E3 exit (90% of the models OCCT reads, read by `rumi-step` and matched on counts, bbox, area and volume) stands
at 1 of 32 after row X's scoreboard. 28 NIST models are refused on six entity classes, and 3 read but disagree only on
the free-curve count. Row Z extends the reader by those classes, in count order, so the rate is measured again on a
reader that covers what the corpus holds.

## Ground truth

The count by case is in the roadmap's Facts ("Row Z's count by case", 2026-11-03, MacMini1). In short:

| Class | First refusals | Case(s) | Files |
| -- | -- | -- | -- |
| `PcurveFit` | 8 | the edge curve lies off its face's surface by 1.1e-3 to 1.9e-2 mm, above the 1e-3 mm edge tolerance and within the file's declared uncertainty; no fit can converge (figure below) | CTC 1 ×3, CTC 2 rc, FTC 7 ap242-e2, FTC 11 ap242-e2, STC 7, STC 10 |
| `TOROIDAL_SURFACE` | 7 | 6 seamless partial-turn concave fillets whose `v` reaches the tube cut ([#1404]); 1 seamless full turn of two closed circles at differing angles | CTC 5 rd, FTC 6 e2, FTC 8 rc, FTC 10 ×2, STC 8; FTC 11 rb |
| `CYLINDRICAL_SURFACE` | 6 | 4 two closed circles whose vertices differ in angle (90° or 180°); 2 a seamless full-turn band of 12 edges beside a closed circle ([#932]) | CTC 3 ap203 and rc, CTC 4 ap203, FTC 8 e2; CTC 5 ap203 and e1 |
| `ELLIPSE` | 4 | an edge curve between a plane and a cylinder or B-spline face (one closed, three arcs) | CTC 2 ap203, FTC 6 rd, FTC 7 rd, STC 6 |
| `CONICAL_SURFACE` at its apex | 3 | radius 0 at the placement, two generator edges meeting at the apex vertex; a second form, a positive-radius cone closed by a `VERTEX_LOOP` at its apex, sits behind other first refusals in 9 files; STC 7's radius −2.9e-11 at a height is a third | CTC 2 e2, CTC 4 e1 and rd |
| `free_curves` mismatch | 3 | matches OCCT on R5's fields; rumi counts the GBWSR-reached sets per spec E3-06, the record says 0 because Gmsh drops them: the record's difference, not the reader's | CTC 3 e2, FTC 9 e1, STC 9 |

![Measured distance of each refused pcurve edge from its surface against the 1e-3 mm import tolerance and the file's declared uncertainty](1569-reader-coverage-2/pcurve-gaps.svg)

Read at 6e-3 and 2e-2 mm instead of 1e-3, the `PcurveFit` files refuse next on the apex cone (`VERTEX_LOOP`, radius 0,
STC 7's negative radius), the torus and the cylinder: the classes below, so the first-refusal count understates them.

Gmsh's `occ` `addCone(0,0,0, 0,0,10, 0, 5)` writes `CONICAL_SURFACE('',#32,0.,0.4636…)`: radius 0 at the placement,
the apex a `VERTEX_POINT` at the end of a `SEAM_CURVE` `LINE` to the rim (checked 2026-11-03, Gmsh in
`tools/oracle-gmsh/.venv`). `addCone(…, 5, 0)` writes radius 5 at the base instead, so the fixture takes the apex at the
placement. No Gmsh cone writes the `VERTEX_LOOP` form: it is tested on the committed NIST files that carry it
(CTC 1 rd and FTC 6 rd, 2 `VERTEX_LOOP`s each).

Committed tier (`fixtures/step/nist/`, 8 files) by class, `grep -c` 2026-11-03: CTC 1 rd (`PcurveFit` first; 10
`ELLIPSE`, 2 `VERTEX_LOOP`; declared uncertainty 0.0508 mm), CTC 3 rc (cylinders only), CTC 5 rd (7 tori), FTC 6 rd
(6 tori, 4 ellipses, 2 `VERTEX_LOOP`), FTC 7 rd (24 tori, 70 ellipses), FTC 9 rd (cones only), FTC 10 rb (39 tori),
FTC 11 rb (2 tori). So CTC 3 rc is the one file M2 alone can match; every other file needs M3. A file carries more than
one representation context (FTC 7 rd, FTC 10 rb and FTC 11 rb declare two uncertainties each, 1e-6 and a coarser one):
the uncertainty is read from the context the solid's units come from (the same lookup as [#1514]).

`committed_tier_scores` accepts a refusal; no test today asserts that a committed file matches. The plan adds them.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The E3-06 amendment and ADR-0037 are approved by the user | given the amended spec and ADR-0037, when the user answers on the spec issue, then the spec's Status reads approved with the date | `user` the spec issue | (spec issue) |
| O2 | A cone with radius 0 at its placement reads | given `fixtures/step/apex.step` (Gmsh `occ` `addCone` with radius 0 at the base point), when `rumi_step::read` at `IMPORT_BOOLEAN`, then its face and edge counts, bbox, area and volume match `step_import`'s records within `MASS_OCCT_REL` and `ORACLE_BBOX`, and its `validate()` passes | `reference` OCCT through `step_import`, recorded | `rumi-step/tests/fixtures.rs::apex_matches_the_oracle` |
| O3 | Ellipse edges, the seamless cylinders, the seamless tori and the `VERTEX_LOOP` apex read | given `fixtures/step/nist/nist_ctc_03_asme1_rc.stp` (M2), then every file of the committed tier (M3), when scored by `score_model`, then each is `Matched` (counts, bbox, area, volume) and every solid's `validate()` passes (the row's exit) | `reference` OCCT, the committed tier's records | `rumi-step/tests/corpus.rs::cylinder_file_matches`, `corpus.rs::committed_tier_matches` |
| O4 | An edge off its surface by more than the import tolerance and within the file's declared uncertainty reads, its tolerance widened to the gap ([#1570], `uncertainty`) | given `nist_ctc_01_asme1_rd.stp` (gap 5.4e-3 mm, declared 0.0508 mm), when read at `IMPORT_BOOLEAN`, then it is `Matched` and no edge's `DistTol` exceeds 0.0508 mm; given the same edge in an inline fragment that declares 1e-3 mm, then `PcurveFit` (the ceiling travels in `Trim`, so the refusal is the pcurve's, not the builder's `ToleranceAboveCeiling`) | `reference` OCCT, CTC 1 rd's records; `metamorphic` the declared uncertainty edited below the gap | `corpus.rs::off_surface_edges_widen_within_the_uncertainty` |
| O5 | The scoreboard is re-run on the 33 fetched files and stands in Facts | given `RUMI_CORPUS` on the 33 files of `tools/corpus/fetch.py`, when `cargo test -p rumi-step --test corpus` runs, then roadmap Facts carries the date, machine, Gmsh version, the matched count and every new first refusal, and says whether R5's 90% is met | `measurement` the scoreboard print | (Facts) |

## Non-goals

- Free-curve counting on the record side: the 3 mismatches are the record's ([#1481]'s oracle protocol, Core, Deferred).
- [#1520], [#1501], [#1493], [#1503], [#1561]'s `ci.yml` half, \[#1562\]: as the row leaves them.
- A new scripted fixture other than `apex.step` (the row: every other class on its committed NIST file).
- Moving a fetched file into the committed tier (edits `scoreboard_is_the_committed_tier`'s list, ADR-0011; row Z).
- A first refusal on a class outside the row's six that the re-run finds: the next row's (kill criterion Z / R5, finding 5).
- Using the declared uncertainty for anything but the builder's ceiling (vertex and edge tolerances still start at the
  caller's and widen only where the geometry needs it, ADR-0027).

## Existing issues

| Issue | Bucket | Where or why |
| -- | -- | -- |
| [#1404] | absorb | M3 reuse: the six concave partial-turn tori |
| [#932] | absorb | M2 reuse: CTC 5's seamless band |
| [#1514] | absorb | M1: the spec amendment's Binding bullet; the code follows in M3's uncertainty item if the amendment says code |
| [#1435] | absorb | M1: the spec amendment's tense |
| [#1604] | absorb | M1: rides [#1614], CR [#1606]'s spec edit |
| [#1524] | absorb | M3 reuse: the off-surface rule rewrites `pcurve.rs` |
| [#1527] | absorb | M3 reuse, after [#1524] |
| [#1481] | related | the free-curve record side; Deferred |
| [#955], [#988], [#875], [#884], [#1353], [#1356] | related | the count does not reach them |
| [#885], [#886], [#1003], [#1102], [#1240] | related | pcurve and inversion hardening the rate does not need |
| [#1567] | related | W's ADR renumbering; Z takes 0037 after it |

## Constraints and assumptions

- No new `rumi-core::tolerance` constant (row Z; [#1570]'s answer names none): the ceiling is the wider of the caller's
  tolerance and the file's declared uncertainty, both values the read already has. STC 7's radius −2.9e-11 mm reads as
  0 against `COINCIDENT` (1e-6 mm), an existing constant.
- `cone_patch`'s contract stays: the apex cone is an additive `rumi-nurbs` function (phos-core and phos call neither
  `cone_patch` nor `ruled_patch`, checked 2026-11-03).
- ADR numbers: W's two renumber to 0035 and 0036 on [#1567]; Z's is 0037.
- `committed_tier_scores` fails on any `Mismatched`: a code item after which a committed file reads and mismatches stops at that item as a CR, never a red gate carried to the next item.
- On Onshape's 1e-7 mm uncertainty the ceiling stays the caller's, so the Cooke and Onshape tests read as today
  (`cooke_matches_the_oracle`, `mass_properties_match_onshape` unchanged).

## Decisions

- [#1570] (user, `uncertainty`): the import ceiling becomes the wider of the caller's tolerance and the file's declared
  `UNCERTAINTY_MEASURE_WITH_UNIT` (in mm, the solid's context); a pcurve whose edge lies off its surface by more than
  the edge tolerance and within that ceiling widens the edge's tolerance to the measured gap (ADR-0027's widening).
  Written as ADR-0037 (accepted on [#1570], since the gaps are measured: the figure above) in M1's spec item.
- Relies on ADR-0011 (tests immutable: only new tests), ADR-0012 (`[SPEC]` first), ADR-0027 (widening within a
  ceiling), ADR-0034 (corpus tiers).
- Core changes, approved with this plan: `agent_docs/specs/E3-06-step-reader.md` (the amendment) and
  `agent_docs/adr/0037-import-uncertainty-ceiling.md` (new, with its `dev_docs/adr/` link and `zensical.toml` nav line). `rumi_step::read`'s signature is unchanged; its result
  changes for files that declare an uncertainty coarser than the caller's tolerance (phos-core calls `read` with
  `IMPORT_BOOLEAN` on Onshape exports: no change there).

## Milestones

### M1: Spec and the cone at its apex ✅ done 2026-11-04 GitHub: `P1569 M1: Spec and the cone at its apex`

Demo: `cargo test -p rumi-step --test fixtures -- apex` green; the amended spec approved on its issue. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1572] | O2 acceptance test, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-step/tests/fixtures.rs` | `apex_matches_the_oracle` |  |
| [#1573] | E3-06 amendment [SPEC] and ADR-0037 | one amendment for the row (ADR-0012, row Z): `ELLIPSE` from Out of scope to `ellipse_arc_3d`; the apex cone (radius 0 at the placement, the `VERTEX_LOOP` apex, `\|r\| <= COINCIDENT` as 0); two closed circles at differing angles on a seamless periodic face (cylinder and torus `u`); the seamless band ([#932]); the partial-turn torus ([#1404]); "Inputs": the ceiling is `max(tolerance, declared uncertainty)`; "Pcurves" step 4: a fit measured against the edge points' projections onto the surface, the edge widened to the largest edge-to-projection distance within the ceiling, else `PcurveFit`; Free curves: the 3 PMI files count as written (the record's difference); [#1514]'s Binding bullet; [#1435]'s tense, because the spec is Core and every code item rests on it; considered one amendment per milestone (three user approvals for one row) | `agent_docs/specs/E3-06-step-reader.md`, `agent_docs/adr/0037-import-uncertainty-ceiling.md` (+ its `dev_docs/adr/` symlink and `zensical.toml` nav line, as ADR-0034) | (user approval; the docs site builds `--strict` in the gate) |  |
| [#1574] | `apex.py` fixture with its `step_import` records | scripted as Y's (`addCone(0,0,0, 0,0,10, 0, 5)`, the timestamp pinned), because no committed file carries radius 0 at the placement and Gmsh writes exactly that form (checked 2026-11-03); considered a hand-written Part 21 file (no OCCT oracle) | `fixtures/step/apex.py`, `fixtures/step/apex.step` (+ `.oracle.json`, `.mass.json`) | `fixtures.rs::apex_fixture_is_a_cone_to_its_apex` (the file carries `CONICAL_SURFACE` radius 0; its records parse) | spec |
| [#1575] | `rumi-nurbs` cone at its apex | `apex_cone_patch` beside `cone_patch`, calling the private `ruled_patch` relaxed to accept radius 0 on exactly one row (a degenerate ruled patch is an exact NURBS cone), because `cone_patch`'s public contract stays and the construction is reused; considered relaxing `cone_patch` itself (public API churn) and a `revolved_arc_patch` build as `sphere_patch` (a second construction for a ruled surface) | `crates/rumi-nurbs/src/analytic.rs`, `crates/rumi-nurbs/src/lib.rs` and `crates/rumi-nurbs/README.md` (CR [#1593]) | `apex_cone_matches_closed_form` (apex and rim points, the half angle) | spec |
| [#1576] | `rumi-step` reads the apex cone | `cone()` and `Shape::Cone` dispatch on "the face's height range reaches the apex row `h = -r / tan(half)`" (radius 0 at the placement, `\|r\| <= COINCIDENT`, or a positive radius whose `VERTEX_LOOP` face reaches the apex) to `apex_cone_patch` reframed at the apex; the apex vertex and the `VERTEX_LOOP` through the sphere's pole path in `topology.rs`, because the pole case already handles a singular trim and `cone_patch` refuses a non-positive radius at either row (`analytic.rs`, `ruled_patch`); considered a cone-only trim path (a second pole path) | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/src/topology.rs` | inline Part 21 fragments: radius 0 with a seam to the apex; a positive placement radius closed by a `VERTEX_LOOP` at the apex; radius −2.9e-11 | the two above |
| [#1592] | `fixtures/README.md`: the `apex.step` section (CR [#1591]) | in the form of the other scripted fixtures' sections, because the README lists every fixture's stem, regenerate command and SHA-256; considered leaving it to a later README sweep (a stale list meanwhile) | `fixtures/README.md` | (doc: the SHA-256 matches the file) | [#1574] |
| [#1595] | `crates/rumi-step/README.md`: the apex cone (CR [#1594]) | in the README's Covered paragraph beside the sphere's pole path, because the crate README lists every surface form read; considered leaving it to the scoreboard item's README edit (a stale README for two milestones) | `crates/rumi-step/README.md` | (doc) | [#1576] |
| [#1599] | O2's mass at `MASS_OCCT_BSPLINE_REL` (CR [#1596]) | the mass assertion moves to ADR-0029's fitted-pcurve tier, because the base disk's circle pcurve is fitted (the class ADR-0029 names) and the user accepted it on [#1597]; considered a production fix to exact circle pcurves (outside row Z, ADR-0029's Revisit) | `crates/rumi-step/tests/fixtures.rs` | `apex_matches_the_oracle` passes `--ignored` | [#1576] |
| [#1607] | The two-generator apex cone reads (CR [#1600]) | an apex sample takes its neighbour's `u` on the fitted path, or a generator through the apex is a `Run::Vertical` on the analytic path, the worker picks the smaller, because the corpus form (CTC 2 e2, CTC 4 rd, CTC 1 e1) refuses with a gap equal to the generator's length; considered leaving it to M3 (the class is M1's) | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/pcurve.rs` (if the fix is in the fit), `crates/rumi-step/README.md` | inline fragment of CTC 2 e2's face `#2513` | [#1576] |
| [#1608] | A frustum on a radius-0 cone builds (CR [#1601]) | `ruled_patch` refuses only on more than one zero row, or `cone_surface`'s `(lo, hi)` branch builds a plain ruled patch, the smaller, because the branch can never succeed today (CTC 4 e1 face `#16450`); considered refusing (the spec says radius 0 reads) | `crates/rumi-nurbs/src/analytic.rs`, `crates/rumi-nurbs/README.md`, `crates/rumi-step/src/geometry.rs` | a radius-0 cone face from height 5 to 10 | [#1607] |
| [#1602] | Apex `VERTEX_LOOP` test asserts its replaces applied (review finding 4) | an `assert!` before each `.replace`, as the −2.9e-11 test's `assert_ne!`, because a drifted fixture passes vacuously; considered leaving it (P3) | `crates/rumi-step/src/topology.rs` | the test itself | [#1607] |
| [#1603] | One helper for the apex frame shift (review finding 5) | a private `frame_along_axis(frame, h)` used by `cone_surface` and `Quadric::at_apex`, because the block is written twice; considered leaving the copies | `crates/rumi-step/src/geometry.rs` | (refactor: the apex tests) | [#1608] |
| [#1605] | Apex comments: femtometres, radius (review finding 7) | comments only, because renaming a test is ADR-0011's; considered renaming the tests | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/geometry.rs` | (comments) | [#1602], [#1603] |
| [#1614] | E3-06's apex-cone text as the code reads it (CR [#1606]) | a spec edit: "a rim bound and a `VERTEX_LOOP` at the apex" for "lone bound", Gmsh's form "one seam generator used twice", and [#1604]'s approval issue and `Units` clause in the same edit, because the user accepted the CR on [#1611] and the spec is the record of what reads; considered a code change to read the lone `VERTEX_LOOP` (no corpus file holds it) | `agent_docs/specs/E3-06-step-reader.md` | (text; the docs site `--strict`) |  |
| [#1618] | Pole detector samples the spec's five points (review finding 2, round 2) | `[0.0, 0.25, 0.5, 0.75, 1.0]` of the row as spec E3-06 "Pole" says, because the three-point test takes a row meeting only at its ends and middle for a pole; considered leaving it (no corpus face shows it) | `crates/rumi-step/src/pcurve.rs` | inline: a B-spline row meeting at lo, mid and hi but not at the quarters is no pole |  |
| [#1620] | `Vec<Uv>` for the pole samples (review finding 4, round 2) | `out: Vec<Uv>` with the NaN `u` filled in place, because the `Option` only ever holds `Some`; considered leaving it | `crates/rumi-step/src/pcurve.rs` | (refactor: the apex tests) | [#1618] |
| [#1623] | E3-06's pole-sample rule and two-generator apex cone (CR [#1617]) | a spec edit: one sentence in "Pcurves" step 2 (a pole sample takes the pole's `v` and its neighbouring sample's `u`, previous else next) and one clause in "The apex cone" (the two-generator partial turn reads through the pole rule), because the user accepted the CR on [#1622] and the spec is the record of what reads; considered citing only the README at `pcurve.rs:136` (the rejection branch) | `agent_docs/specs/E3-06-step-reader.md` | (text; the docs site `--strict`) |  |
| [#1624] | `pcurve.rs` cites "Pcurves" step 2 for the pole-sample rule (review M1 round 3, finding 1) | comments only, because since [#1623] the full rule is in step 2 and "The apex cone" only points there; considered leaving the citation (incomplete, not wrong) | `crates/rumi-step/src/pcurve.rs` | (comments: the pole tests) |  |
| [#1626] | `quadric`'s rustdoc names the cone's radius-0 exception (CR [#1601], review M1 round 3) | a rustdoc edit in the reviewer's words, because [#1608] fixed the build but left the doc saying every non-positive radius refuses, and the user accepted the dispute on [#1625]; considered folding it into a later geometry item (a wrong doc meanwhile) | `crates/rumi-step/src/geometry.rs` | (rustdoc; the apex tests) |  |
| [#1627] | The plan's STEP face ids as code, not issue links (review M1 round 4, finding 1) | the ids as code spans and the two link definitions dropped, because the markdown hook links a bare `#n` and these are STEP entity ids; considered `face 2513` without the `#` (the spec's own spelling keeps it) | `agent_docs/plans/1569-reader-coverage-2.md` | (text: the two STEP face ids are code spans, not links) |  |
| [#1577] | Unskip O2 | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-step/tests/fixtures.rs` |  | all above |

### M2: Ellipse and the seamless periodic faces ✅ done 2026-11-04 GitHub: `P1569 M2: Ellipse and seamless periodic faces`

Demo: `cargo test -p rumi-step --test corpus -- cylinder_file_matches` green (CTC 3 rc matched). Proves: O3 (part)

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1578] | O3 (M2 part) acceptance test, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-step/tests/corpus.rs` | `cylinder_file_matches` (CTC 3 rc `Matched`) | M1 |
| [#1579] | `ellipse_arc_3d` | `unit_arc`'s net mapped through the two radii, the weights the circle's (NURBS are affine invariant; the row), because it reuses `circle_arc_3d`'s construction; considered a degree-2 fit (not exact) | `crates/rumi-nurbs/src/analytic.rs`, `crates/rumi-nurbs/src/lib.rs` and `crates/rumi-nurbs/README.md` (CR [#1630]) | `ellipse_arc_matches_closed_form` (points at eccentric angles, both radii) | M1 |
| [#1580] | `ELLIPSE` edge curve | trims classified on the `CIRCLE` path's angle over coordinates scaled by the two radii (STEP's eccentric angle), because the circle path already does the angle and the seam; considered a separate ellipse trim path | `crates/rumi-step/src/geometry.rs` | inline fragment: a closed ellipse and an arc on a plane bounded by a cylinder | above |
| [#1635] | README names `ELLIPSE` (CR [#1634]) | the entity list gains `ELLIPSE` beside `CIRCLE`, because [#1580] made the reader take it (stale doc); considered folding it into [#1580] (already committed) | `crates/rumi-step/README.md` | none (a doc edit) | [#1580] |
| [#1633] | `score_model` scores free curves and torus boxes as spec E3-06 says (CR [#1631]) | free curves against the file's `GEOMETRIC_CURVE_SET` count and a `TOROIDAL_SURFACE` file at the tessellation box beside `B_SPLINE_SURFACE`, because the spec already says both and the user accepted the scorer change on [#1632] (ADR-0011); considered dropping CTC 3 rc and FTC 11 rb from the claim (O3's M2 demo lost) | `crates/rumi-step/tests/corpus.rs` | new scorer tests: a curve set against a record of 0, a torus at OCCT's loose box | [#1578] |
| [#1638] | Analytic bbox check scales with the box (CR [#1636]) | `max(ORACLE_BBOX, ORACLE_BBOX_REL × extent)` with a new relative `ORACLE_BBOX_REL` (about 1e-8) in `rumi-core::tolerance`, because Gmsh's pad is relative (4.62e-6 mm per side on CTC 3 rc's 485 mm box) and the user chose CR [#1636]'s option (c) on [#1637]; considered widening `ORACLE_BBOX` (loosens every check) or the tessellation box at `ORACLE_BBOX_TESS` (10^4 looser) | `crates/rumi-core/src/tolerance.rs`, `crates/rumi-step/tests/corpus.rs` | a padded 485 mm box passes, the same pad on a unit box fails | [#1633] |
| [#1581] | Two closed circles at differing angles on a seamless periodic face | the seam synthesised at one circle's vertex and the other circle split at the seam's far end, for any face periodic in `u` (cylinder and torus), because CTC 3 rc and FTC 11 rb are the same case on two surfaces; considered a cylinder-only rule (a second item for the torus) | `crates/rumi-step/src/topology.rs` | inline fragments: a cylinder band and a torus band with circle vertices 90° and 180° apart. Stop condition, first: count CTC 3 rc's seamless faces and check 390 `EDGE_CURVE` + the synthesised seams (+ splits) = the record's 410 edges (`score_model` matches `edges - degenerate_edges`); if a split edge does not fit the count, the seam runs between the two circles' existing vertices (a slanted seam) instead, and the spec item's wording is a CR | M1, [#1633], [#1638] |
| [#932] reuse | Seamless full-turn band of several arcs | per the amended spec, the seam at the first arc's start vertex, because the arcs already share vertices with the closed circle beside them; considered refusing (the issue's state today) | `crates/rumi-step/src/topology.rs` | inline fragment: a 12-arc band beside a closed circle | above |
| [#1642] | `full_turn` reads each arc's sweep from the arc (CR [#1641]) | the circle's sense and the trim's direction, or an interior sample as `classify` does, because an exact half-turn arc's sign is unknown from its endpoints (CTC 3 rc's strip on cylinder `#125` read as a full turn after [#932]); considered special-casing ±π in `wrap` (the sign stays unknown) | `crates/rumi-step/src/topology.rs` | a two-half-arc strip on a cylinder reads | [#932] |
| [#1640] | README: seamless two-circle faces (CR [#1639]) | the three lines say the torus and the split second circle, because [#1581] made the reader take them (stale doc); considered folding it into [#1581] (already committed) | `crates/rumi-step/README.md` | none (a doc edit) | [#1581] |
| [#1582] | Unskip O3 (M2 part) | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-step/tests/corpus.rs` |  | all above |
| [#1649] | `synthesise_seam`'s split branch through `expand_splits` (CR [#1646], review M2 round 1) | a one-trim `Bound` through `expand_splits`, then `rotate_left(1)`, in the reviewer's sketch, because the branch writes the halves' order and sense out again; considered leaving the copy | `crates/rumi-step/src/topology.rs` | (refactor: the split and band tests) | [#1582] |
| [#1647] | `band_beside_circle` only on bands; a closed trim's sweep ±2π (review M2 round 1, finding 5) | `Ok(None)` for a bound that uses an edge twice or a lone closed edge not a `CIRCLE` about the axis, and a closed trim's sweep from the curve's sense, because the guard refuses a partial wall with a hole that read before [#932]; considered leaving it (no corpus face has the form) | `crates/rumi-step/src/topology.rs` | a seamed bound is no full turn; a wall with a hole is not refused | [#1649] |
| [#1650] | README: the seamless band and `ELLIPSE` in Covered (CR [#1644], review M2 round 1) | one sentence for the band and `ELLIPSE` on the Covered line, because [#932] made the reader take the band and [#1640] named only the two circles (stale doc); considered folding it into the band-split item (that waits on the user) | `crates/rumi-step/README.md` | none (a doc edit) | [#1647] |
| [#1653] | The seamless band splits its closed circle at the seam (CR [#1643], review M2 round 1) | spec E3-06's band rule amended, then `plan_split` records the split for band faces (`band_beside_circle`, then `seam_point(first.p, circle.p)`) and the loop is built as the two-circle path does, because all 10 corpus band faces have the circle at another angle and the user accepted the fix on [#1651]; considered keeping the refusal (no corpus band reads) | `agent_docs/specs/E3-06-step-reader.md`, `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | inline fragment: a 12-arc band beside a closed circle 7° off reads, the circle split at the seam | [#1650] |
| [#1654] | Spec E3-06, ADR-0034 and `ORACLE_BBOX_TESS` name `score_model`'s box tiers (CR [#1645], review M2 round 1) | the spec's tier bullets and tolerance list, `ORACLE_BBOX_TESS`'s doc, and an ADR-0034 amendment as the ADR-0011 note citing [#1632] and [#1637], because ADR-0034 already decides the tiers; considered a new ADR (one decision over two files) | `agent_docs/specs/E3-06-step-reader.md`, `agent_docs/adr/0034-corpus-tiers.md`, `crates/rumi-core/src/tolerance.rs` | none (docs and a comment) | [#1653] |
| [#1655] | `plan_split` and `synthesise_seam` rustdoc name the band split (review M2 round 2, finding 1) | one clause in each doc, "or, beside a seamless band, its closed circle at the first arc's start angle", because [#1653] added that branch; considered leaving it (private rustdoc, incomplete not false) | `crates/rumi-step/src/topology.rs` | none (a doc comment) | [#1654] |
| [#1656] | `about_axis` scales the torus height test by `v_scale` (review M2 round 2, finding 2) | `(q.coords(p)[1] - h0).abs() * q.v_scale() > tol`, because the torus's `v` is the tube angle in radians and `seam_point` already scales it; considered a torus-only branch (the cylinder's `v_scale` is 1) | `crates/rumi-step/src/topology.rs` | a circle off the axis on a fat torus, within tolerance in radians but not in mm, is not about the axis | [#1655] |
| [#1657] | `band_guard` test's oracle line cites plan item [#1647] (review M2 round 2, finding 3) | the `// oracle:` line names plan #1569 item [#1647], because the spec's band bullet does not say "about the axis"; considered adding it to the spec (Core, the user's) | `crates/rumi-step/src/topology.rs` | none (a comment; no assertion) | [#1656] |

### M3: Tori, off-surface edges and the scoreboard ✅ done 2026-11-05 GitHub: `P1569 M3: Tori, off-surface edges and scoreboard`

Demo: `cargo test -p rumi-step --test corpus -- committed_tier_matches off_surface` green; the re-run in roadmap Facts.
Proves: O3, O4, O5

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1583] | O3 and O4 acceptance tests, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-step/tests/corpus.rs` | `committed_tier_matches`, `off_surface_edges_widen_within_the_uncertainty` | M2 |
| [#1584] | The declared uncertainty sets the ceiling | `read` takes `UNCERTAINTY_MEASURE_WITH_UNIT` from the solid's `GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT` (the context its units come from), converted by the context's length unit, and builds with `with_ceiling(max(tolerance, uncertainty))` in `read_with`, so `read` and `read_healed` both take it (`read_healed`'s ceiling is `max(import, uncertainty)`, said in the spec item); a context with no uncertainty, or the `first_units` fallback of [#1514], gives no uncertainty (the ceiling stays the caller's); the value stays unreported (spec "Inputs": no consumer), because ADR-0027 makes the ceiling a builder setting and [#1570] chose the file's value (user); considered a per-call ceiling argument (public API change phos-core consumes) | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/src/topology.rs` | inline fragments: an inch context declaring 0.002 in gives a 0.0508 mm ceiling; 1e-7 mm leaves `IMPORT_BOOLEAN`; two contexts, the solid's wins; no uncertainty leaves the caller's | above |
| [#1660] | README: the import ceiling takes the declared uncertainty (CR [#1659]) | the `read` and `read_healed` lines say the builder's ceiling is the larger of the caller's tolerance and the solid's declared uncertainty, because [#1584] made the reader take it (stale doc); considered folding it into the scoreboard item's README edit (a stale README meanwhile) | `crates/rumi-step/README.md` | none (a doc edit) | [#1584] |
| [#1662] | rustdoc: the import ceiling takes the declared uncertainty (CR [#1661]) | the `read` and `read_healed` doc comments say the builder's ceiling is the larger of the caller's tolerance and the solid's declared uncertainty, in [#1660]'s README wording, because [#1584] made the reader take it (stale doc); considered folding it into [#1585]'s `topology.rs` edit (unrelated change in one commit) | `crates/rumi-step/src/topology.rs` | none (a doc edit) | [#1660] |
| [#1664] | `build()` widens an edge to cover the `PcurveOnEdge` checker's gap (CR [#1663]) | an edge that widens for its edge-to-face gap widens to the larger of that gap and `\|S(pcurve(s)) − edge(s)\|` at the checker's samples (`s = k/8`, mapped as `PcurveOnEdge` maps them), an edge within its tolerance is left as is (CR [#1665]: widening every edge refused 4 fixtures whose pcurves are off their on-surface edges, and fixing them edits immutable tests), because [#1585]'s off-surface edges widened to the edge-to-face gap fell 5.9e-14 mm under the checker's (different samples, and the inversion's smaller distance); considered a rounding margin (a new `rumi-core::tolerance` constant, which row Z rules out) and a relative slack in the checker (loosens a validation check) | `crates/rumi-brep/src/builder.rs`, `crates/rumi-brep/README.md` | inline fragments: an off-surface edge widens to its larger pcurve-to-edge distance and passes `PcurveOnEdge`; an on-surface edge with an off-edge pcurve is not widened by it | M2 |
| [#1667] | CTC 1 rd's two missing edges (CR [#1666]) | diagnose on [#1585]'s patch in a scratch tree which faces' edge use differs from OCCT's (370 `EDGE_CURVE`s, OCCT 388, rumi 386), then fix that face form's seam rule, because O4 needs CTC 1 rd `Matched` and [#1585] alone reads it 2 edges short; considered landing the fix inside [#1585] (two behaviours, Files unknown) | `crates/rumi-step/src/topology.rs` | inline fragment of the found form, its OCCT edge count | [#1664] |
| [#1669] | README: the apex cone's rim splits at the reference direction (CR [#1668]) | the apex-cone clause names the seam on the cone's reference direction and the rim split, in the form of the band sentence beside it, because [#1667] made the reader split the rim (stale doc); considered folding it into [#1586]'s README edit (a stale README meanwhile) | `crates/rumi-step/README.md` | none (a doc edit) | [#1667] |
| [#1671] | CTC 1 rd's centroid: the face read wrongly once off-surface edges fit (CR [#1670]) | diagnose on [#1585]'s patch in a scratch tree which face carries the 0.106% volume and 0.129 mm centroid-y error (per-face area, signed volume and first moment against an independent value), then fix that face form's rule, because O4 needs CTC 1 rd `Matched` and [#1585] reads it with OCCT's counts but off on the centroid; considered landing the fix inside [#1585] (two behaviours, cause unknown) and a looser `MASS_OCCT_REL` (an immutable test) | `crates/rumi-step/src/topology.rs` | inline fragment of the found form, its area or volume against the closed form | [#1669] |
| [#1585] | Off-surface edges widen within the ceiling | `fit_from` measures the fit against the samples' projections `S(invert(p_k))` at `trim.tolerance`, and refuses `PcurveFit` only when the largest edge-to-projection distance `\|p_k − S(invert(p_k))\|` exceeds the ceiling, carried as a new `ceiling` field of `Trim` (`pcurve.rs`; no phos-core or phos use of `rumi_step::pcurve`, checked 2026-11-03); the edge's `DistTol` is widened by `BrepBuilder::build()`'s existing edge-to-face widening (`rumi-brep/src/builder.rs`, ADR-0027), because the fit must be measured against points the surface can reach, and the builder already widens per edge; considered accepting the fit against the edge at the ceiling (the fit converges to the projection, so the check would pass on the gap, not on the fit) | `crates/rumi-step/src/pcurve.rs`, `crates/rumi-step/src/topology.rs` | inline fragment: a cylinder arc 5e-3 mm off, declared 1e-2 reads with the edge's `DistTol` widened to 5e-3; declared 1e-3 refuses `PcurveFit` | above, [#1664], [#1667], [#1671] |
| [#1673] | README: `pcurve::fit` accepts an off-surface edge within the ceiling (CR [#1672]) | the `pcurve::fit` entry states [#1585]'s rule (the pcurve within the edge tolerance of the projection `S(invert(p))`, the edge within `Trim::ceiling` of it, the builder widening the edge to the gap) in `fit`'s doc-comment wording, because [#1585] replaced the rule the README states (stale doc); considered folding it into [#1586]'s README edit (a stale README meanwhile) | `crates/rumi-step/README.md` | none (a doc edit) | [#1585] |
| [#1524] reuse | `snap_into` keeps a sample unwrapped by a whole period | per the issue, in the file the rule above rewrites | `crates/rumi-step/src/pcurve.rs` | the issue's test | above |
| [#1527] reuse, closed not reproducible | `periodic_trims`' retry reports the first chain's `LoopNotClosed` | per the issue; closed 2026-11-04: no fixture makes the far-end retry's fit fail once [#1524] is in (21 tried: cylinder, cone frustum, torus, apex cone; the retry hint only shifts `u` by whole periods) | `crates/rumi-step/src/topology.rs` | the issue's test | [#1524] |
| [#1404] reuse | Seamless partial-turn concave torus | the tube cut placed opposite the samples' circular mean in `v`, because the six faces' `v` reaches ±π; considered a fixed cut at 0 (the faces' range crosses it) | `crates/rumi-step/src/topology.rs` | the issue's inline fragment | M2's periodic item |
| [#1675] | `build()` widens an edge with the `PcurveOnEdge` checker's own gap (CR [#1674]) | the gap `\|S(pcurve(s)) − edge(s)\|` at the checker's samples becomes one public function in `rumi-brep`, which `build()`'s widening and `rumi-validate`'s `PcurveOnEdge` both call, because [#1586]'s 33-file run panicked on a widened edge 1 ulp under the checker's gap (the two expressions round apart); considered a rounding margin (a new `rumi-core::tolerance` constant, ruled out by [#1664]'s row) and a `--release` scoreboard (hides the defect) | `crates/rumi-brep/src/builder.rs`, `crates/rumi-validate/src/brep/tolerance.rs`, `crates/rumi-brep/README.md` | inline fragment: an off-surface edge whose old widened gap rounds 1 ulp under the checker's | [#1585] |
| [#1677] | Mass integrates a loop within its widened trim's tolerance (CR [#1676]) | diagnose on the 33-file run which face's loop leaves its surface's `v` domain by 2.44e-3 over a 2.26e-3 slack, then let the widened edge's trims take the widened tolerance in `build()` (or fix `mass.rs`'s slack where the cause is), because after [#1675] the scoreboard run panics in `mass::properties` and O5 needs every fetched file scored; considered a new slack constant (a tolerance outside `rumi-core::tolerance`) | `crates/rumi-brep/src/builder.rs`, `crates/rumi-brep/src/mass.rs`, `crates/rumi-brep/README.md` | inline fragment: a widened off-surface edge whose pcurve overshoots by more than the old trim tolerance integrates, area against the closed form | [#1675] |
| [#1687] | Gmsh STEP oracle: an edge with no 3D curve counts as degenerate (CR [#1686], re-scoped by CR [#1697]) | `step_import.py` adds to `degenerate` each edge whose `getType(1, e)` is `"Unknown"`, and the committed records are re-recorded by `record_oracle` (CTC 5 rd 20 to 21 degenerate), because CR [#1697] found CTC 5 rd's 511th OCCT edge to be OCCT's inserted wire-closing edge (no 3D curve, 0.018 mm, inside the file's 0.0932 mm declared uncertainty) and rumi's tolerance reading the more physical one (user, [#1698]); considered a scoring rule in `corpus.rs` (an immutable test) and leaving CTC 5 rd mismatched (O3 red) | `crates/rumi-mesh-gmsh/src/step_import.py`, `agent_docs/oracles/gmsh.md`, `crates/rumi-mesh-gmsh/README.md`, `fixtures/step/**/*.oracle.json` (re-recorded) | `rumi-mesh-gmsh` `tests/step_import.rs`: red on CTC 5 rd's `degenerate_edges` before the re-record | [#1677] |
| [#1702] | CTC 5 rd's tessellation box: re-record with a finer Gmsh tessellation (CR [#1701], re-scoped by CR [#1704]) | `step_import.py` sets a Gmsh tessellation setting with a chord deflection under 1e-3 mm before it reads the `Geometry.OCCBoundsUseStl` box (the option's name and effect checked in the pinned Gmsh's venv first), and the committed records are re-recorded by `record_oracle`, so CTC 5 rd's `tessellation_bbox` y max moves from 279.27385 mm to within `ORACLE_BBOX_TESS` of rumi's exact 279.4, because CR [#1704] found rumi's bound exact and the record's box 0.126 mm low, the sag of Gmsh's polyline on the r = 11 in cylinder faces `#3124` and `#6152` (user, [#1705]: `retess`); Gmsh with no such setting, or a `rumi-step` test turning red on a re-recorded record, comes back as a CR; considered `bracket` scoring in `corpus.rs` (an immutable test) and a wider `ORACLE_BBOX_TESS` (Core) | `crates/rumi-mesh-gmsh/src/step_import.py`, `agent_docs/oracles/gmsh.md`, `crates/rumi-mesh-gmsh/README.md`, `fixtures/step/**/*.oracle.json` (re-recorded) | `rumi-mesh-gmsh` `tests/step_import.rs`: red on CTC 5 rd's `tessellation_bbox` before the re-record | [#1687] |
| [#1680] | CTC 5 rd's tori: the form refusing `LoopNotClosed` (CR [#1678]), and the torus face behind it (CR [#1684]) | diagnose which torus face of CTC 5 rd refuses `LoopNotClosed` on the 33-file run and its form (bounds, seams, rims), then read that form in `topology.rs`, because O3 needs every committed file `Matched` and [#1678]'s accept extends M3 by one item per committed refusal (user, [#1679]); considered dropping the file from `committed_tier_matches`'s claim and a new row (both rejected on [#1679]) | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md`, and `crates/rumi-brep/src/builder.rs` and `crates/rumi-brep/README.md` (CR [#1684]) | inline fragment of the found form, its OCCT edge count or area against the closed form; with CR [#1684], the found form is cone `#4932` placed off its apex, and a fragment of torus face 78's form passes the debug loop-closure check | [#1677], [#1687], [#1702] |
| [#1681] | FTC 7 rd's cone form (CR [#1678]) | diagnose which cone face of FTC 7 rd refuses `Unsupported CONICAL_SURFACE` on the 33-file run and its form (bounds, seams, rims), then read that form in `topology.rs`, because O3 needs every committed file `Matched` and [#1678]'s accept extends M3 by one item per committed refusal (user, [#1679]); considered dropping the file from `committed_tier_matches`'s claim and a new row (both rejected on [#1679]) | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | inline fragment of the found form, its OCCT edge count or area against the closed form | [#1680] |
| [#1682] | FTC 10 rb's cylinder form (CR [#1678]) | diagnose which cylinder face of FTC 10 rb refuses `Unsupported CYLINDRICAL_SURFACE` on the 33-file run and its form (bounds, seams, rims), then read that form in `topology.rs`, because O3 needs every committed file `Matched` and [#1678]'s accept extends M3 by one item per committed refusal (user, [#1679]); considered dropping the file from `committed_tier_matches`'s claim and a new row (both rejected on [#1679]) | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | inline fragment of the found form, its OCCT edge count or area against the closed form | [#1681] |
| [#1683] | FTC 6 rd's sphere form (a seventh class) (CR [#1678]) | diagnose which sphere face of FTC 6 rd refuses `Unsupported SPHERICAL_SURFACE` on the 33-file run and its form (bounds, seams, rims), then read that form in `topology.rs`, because O3 needs every committed file `Matched` and [#1678]'s accept extends M3 by one item per committed refusal (user, [#1679]); considered dropping the file from `committed_tier_matches`'s claim and a new row (both rejected on [#1679]) | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | inline fragment of the found form, its OCCT edge count or area against the closed form | [#1682] |
| [#1717] | The 33-file run reads the file behind trim 270's 0.1455 mm pcurve gap without a panic (CR [#1716]) | diagnose on the 33-file run which file and face build a trim whose pcurve is 0.1455 mm off its edge at tolerance 1e-3, then fix the cause where it is (a wrong parameter branch or period unwrap gets the right one; a gap beyond the ceiling refuses as `PcurveFit`; a gap within it widens as [#1664]), because [#1586]'s run panics in `build()` and O5 needs every fetched file scored; considered a looser checker slack (a tolerance outside `rumi-core::tolerance`) and a `--release` scoreboard (hides the defect) | `crates/rumi-step/src/pcurve.rs`, `crates/rumi-step/src/topology.rs`, `crates/rumi-brep/src/builder.rs` (only if the widening is the cause), `crates/rumi-step/README.md` | inline fragment: the found face form, today a trim off its edge over the edge's tolerance, after on its edge or a named refusal | [#1683] |
| [#1586] | Scoreboard re-run in Facts | `RUMI_CORPUS=<33 fetched> cargo test -p rumi-step --test corpus -- --nocapture`, its print summarised in roadmap Facts (date, machine, Gmsh version, matched of 32, each first refusal by class) and the learning in `crates/rumi-step/README.md`, because R5's verdict is a measurement (row Z); considered a `RUMI_CORPUS` CI job (`ci.yml` is Core and `workflow_dispatch` only, [#1561]) | `agent_docs/roadmap.md`, `crates/rumi-step/README.md` | (the dated run) | all above but the unskip |
| [#1587] | Unskip O3 and O4 | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-step/tests/corpus.rs` |  | all above |
| [#1737] | `build()` keeps a period-off loop gap for the checker (CR [#1728]) | `widen_loop_closure` skips a closed direction whose gap is at least half a period, as `snap_into`'s [#1524] rule, because a whole-period gap maps to the same 3D point and passes the reach test; considered bounding the widening by the local surface speed (a derivative and an extra rule at the edge of reach) | `crates/rumi-brep/src/builder.rs`, `crates/rumi-brep/README.md` | inline fragment: a cylinder side loop with its seam-up pcurve a period off keeps `ParamTol` u and reports `LoopClosure` | [#1587] |
| [#1738] | README: the seamless partial-turn torus (CR [#1731]) | one clause on the Covered line in `set_tube_cut`'s wording, because [#1404] made the reader take the form (stale doc); considered the "learned" section alone (the Covered line is the list) | `crates/rumi-step/README.md` | none (a doc edit) | [#1587] |
| [#1739] | `apex_rim_split` reads its rim through `closed_edge` (CR [#1732]) | the reviewer's sketch, because [#1682] moved `band_beside_circle` onto `closed_edge` and left this sibling reading the same edge twice; considered leaving it (two forms of one read) | `crates/rumi-step/src/topology.rs` | inline characterisation test: a rim of two vertices (boss.step `#57`) gives no split on a cone or a sphere, green before and after (the test-touched hook) | [#1587] |
| [#1736] | `context_uncertainty` reads only a `LENGTH_MEASURE` (review M3 r1 #8) | match `P::Typed(n, v) if n == "LENGTH_MEASURE"`, because its doc promises it; considered refusing a non-length uncertainty (legal STEP) | `crates/rumi-step/src/geometry.rs` | inline fragment: an angle uncertainty listed before a 0.01 mm length one gives 0.01 mm | [#1587] |
| [#1740] | An implicit cone apex needs a rim about the axis (review M3 r1 #9) | require `closed_edge` and `about_axis` before adding the apex, as `cap_pole` does, because only a rim about the axis closes at the apex; considered leaving it (a wrong read is worse than a refusal) | `crates/rumi-step/src/topology.rs` | inline fragment: a cone face bounded by one closed circle off the axis gets no apex | [#1739] |
| [#1743] | Spec E1-06: `build()`'s M3 widenings and `PCURVE_EDGE_SAMPLES` (CR [#1729]) | amend the Tolerances bullet, Algorithm steps (3)-(5), edge propagation and the `PcurveOnEdge` row with the loop-closure `ParamTol` raise ([#1684], [#1737]), the pcurve-to-edge widening ([#1664], [#1675]) and the constant's new name and home, in `builder.rs`'s doc-comment wording, because the spec is Core and M3 changed the builder it describes; considered one amendment with [#1744] (two specs, two CRs) | `agent_docs/specs/E1-06-onbrep-port.md` | none (a doc edit) | [#1740] |
| [#1744] | Spec E3-06 and `ORACLE_BBOX_TESS`: the tessellation gaps after the [#1702] re-record (CR [#1730]) | measure the default-to-tessellation box gaps from the committed records at HEAD, then restate E3-06's sentence and the constant's justification comment with them (value unchanged), because a tolerance's justification must state what was measured; considered citing CR [#1730]'s numbers unmeasured | `agent_docs/specs/E3-06-step-reader.md`, `crates/rumi-core/src/tolerance.rs` (comment) | none (a doc edit) | [#1743] |
| [#1748] | `LoopClosure` reports a pcurve a whole period off (review M3 r2 #4) | a `rumi-validate` test builds the period-off side loop and asserts a `Check::LoopClosure` violation, because [#1737]'s builder test uses `NoChecker` and never shows the checker report the gap its Test cell promised; considered a `rumi-validate` dev-dependency in `rumi-brep` (a dependency pointing up) | `crates/rumi-validate/tests/brep.rs` | `loop_closure_reports_a_pcurve_a_period_off` (a characterisation test, green at once) | [#1744] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| Behind each mapped class sits another first refusal | the rate rises less than the count; a committed file may refuse on a seventh class and keep `committed_tier_matches` red | the re-run names the new first refusals; a committed file refused outside the six classes stops the unskip item: a CR (drop that file from `committed_tier_matches`'s claim or a new row), the kill row's "refusal on another class is the count's" |
| A file's widened edges push a vertex past the ceiling on the next check | the file refuses on `ToleranceExceeded`, not `PcurveFit` | ADR-0027 already widens vertices; the off-surface item's stop condition: a widened file that refuses on another tolerance check is a CR |
| The coarse ceiling hides a real defect in a file that declares 0.1 mm | a dirty file reads | the widened edges are visible on the read `Brep`'s edge tolerances (ADR-0027) and O4 bounds them by the declared value; the declared value is the file's own claim ([#1570]) |

## Change log

- 2026-11-03 headless: the count by case written to roadmap Facts before the plan's second item (row: Choose, add or reorder rows).
- 2026-11-03 headless: the pcurve spike the row planned is answered by the count (7 of 8 edges off their surface; STC 7 the same edge as FTC 7): kill criterion Z / R5 fires before any item, escalated on this plan issue.
- 2026-11-03 headless: [#1404] and [#932] absorbed, since the count reaches them (row: Choose, add or reorder rows).
- 2026-11-03 [#1570] (user): uncertainty
- 2026-11-03 headless: M3 re-cut on the answer: ADR-0037 in M1's spec item, the ceiling item and the off-surface item in M3; M4 folded into M3's scoreboard item (row: Choose, add or reorder rows).
- 2026-11-03 headless: the fixture risk closed: Gmsh `addCone` with radius 0 at the base writes `CONICAL_SURFACE` radius 0 at the placement; the `VERTEX_LOOP` form is tested on CTC 1 rd and FTC 6 rd, not scripted (row: Choose, add or reorder rows).
- 2026-11-03 headless: critic (Fable) applied: the off-surface rule measures the fit against projections and leaves widening to `build()`, the ceiling in `Trim`; the apex dispatch on the height range reaching the apex; `apex_cone_patch` through `ruled_patch`; CTC 3 rc's edge count as the two-circles item's first stop condition; mismatch-at-an-item a CR; `read_healed` and the no-uncertainty case named; `validate()` in the acceptance tests; ADR-0037's docs wiring; the README out of the ceiling item; cargo demo syntax (row: Choose, add or reorder rows).
- 2026-11-03 headless: critic rejected: `records_read_and_are_consistent` lists its stems, so `apex` is untouched by it (checked); no merge of [#932] with the two-circles item unless the edge count forces a slanted seam (row: Choose, add or reorder rows).
- 2026-11-03 headless: approved, 3 milestones and 20 items, over the 15-item guideline because the row's six classes, three reuse issues and the forced TDD items each need their own; no contested Approach cell (row: Choose, add or reorder rows).
- 2026-11-03 headless: the two-circles item covers the cylinder and the torus `u` (CTC 3 rc and FTC 11 rb), one item instead of two (row: Choose, add or reorder rows).
- 2026-11-03 [#1590] (user): approve
- 2026-11-03 headless: stale-doc CR [#1591] (`fixtures/README.md` omits `apex`, from [#1574]) accepted as [#1592] in M1, since the README is not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-03 headless: CR [#1593] ([#1575]'s Files miss the `lib.rs` re-export and the README's constructor list) accepted as a re-scope of [#1575], not a new item, since the re-export cannot land before the function (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-03 headless: stale-doc CR [#1594] (`crates/rumi-step/README.md` omits the apex cone, from [#1576]) accepted as [#1595] in M1, since the crate README is not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-03 [#1597] (user): accept
- 2026-11-03 headless: CR [#1596] accepted on [#1597] as [#1599] in M1, before [#1577] (row: changing an oracle or acceptance test, user).
- 2026-11-03 headless: review M1 round 1, 3 blocking: CR [#1600] (the two-generator apex cone) accepted as [#1607] and CR [#1601] (a frustum on a radius-0 cone) accepted as [#1608], within M1's class (row: Split, CR triage, commit order, wave dispatch); CR [#1606] (the spec's apex text) is Core, the user's.
- 2026-11-03 headless: backlog [#1602], [#1603], [#1605] into M1 (row: milestone acceptance within the plan); [#1604] (spec text, Core) stays a plain issue, proposed to ride CR [#1606].
- 2026-11-03 [#1611] (user): accept
- 2026-11-03 headless: CR [#1606] accepted on [#1611] as [#1614] in M1, absorbing backlog [#1604] (row: not listed, one level up: user; an approved spec is Core).
- 2026-11-03 headless: review M1 round 2, 1 blocking: CR [#1617] (spec "Pcurves" step 2 omits [#1607]'s pole-sample rule) is Core, the user's; backlog [#1618], [#1620] into M1 (row: milestone acceptance within the plan); [#1619] and [#1621] (an ADR-0011 test change) stay plain issues.
- 2026-11-03 [#1622] (user): accept
- 2026-11-03 headless: CR [#1617] accepted on [#1622] as [#1623] in M1 (row: not listed, one level up: user; an approved spec is Core).
- 2026-11-03 headless: review M1 round 3, 1 blocking: CR [#1601] still open after its fix (`quadric` rustdoc, `geometry.rs:754`), a dispute, the user's; backlog [#1624] into M1 (row: milestone acceptance within the plan).
- 2026-11-03 [#1625] (user): accept
- 2026-11-04 headless: dispute [#1625] applied to CR [#1601] (still open after its fix) as [#1626] in M1 (row: not listed, one level up: user; answered on [#1625]).
- 2026-11-04 headless: review M1 round 4, 0 blocking; backlog [#1627] into M1 (row: milestone acceptance within the plan).
- 2026-11-04 headless: review M1 round 5: 0 blocking, nothing pulled in; CRs [#1591], [#1593], [#1594], [#1596], [#1600], [#1601], [#1606], [#1617] resolved (the last fixed by [#1608] and [#1626]).
- 2026-11-04 headless: M1 demo escalated, not accepted: O1's oracle is `user` (row: milestone acceptance within the plan).
- 2026-11-04 [#1628] (user): go
- 2026-11-04 headless: M1 accepted on [#1628] (row: milestone acceptance within the plan).
- 2026-11-04 headless: CR [#1630] ([#1579]'s Files miss the `lib.rs` re-export and the README's constructor list) accepted as a re-scope of [#1579], as CR [#1593] (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 [#1632] (user): accept
- 2026-11-04 headless: CR [#1631] accepted on [#1632] as [#1633] in M2, before [#1581] (row: changing an oracle or acceptance test, user).
- 2026-11-04 headless: stale-doc CR [#1634] (`rumi-step` README misses `ELLIPSE`, noticed on [#1580]) accepted as [#1635] in M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 [#1637] (user): accept
- 2026-11-04 headless: CR [#1636] accepted on [#1637] as [#1638] in M2, before [#1581] (row: changing an oracle or acceptance test, user).
- 2026-11-04 headless: stale-doc CR [#1639] (`rumi-step` README misses the torus and split circles, noticed on [#1581]) accepted as [#1640] in M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 headless: CR [#1641] ([#932]'s `full_turn` refuses CTC 3 rc's half-turn strip, found by [#1582]'s unskip) accepted as [#1642] in M2, before [#1582] (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 headless: review M2 round 1, 4 blocking: CR [#1644] (README band) accepted as [#1650] and CR [#1646] (split branch duplicates `expand_splits`) accepted as [#1649] (row: Split, CR triage, commit order, wave dispatch); CR [#1643] (the band needs the circle split; spec E3-06) and CR [#1645] (spec, `ORACLE_BBOX_TESS` doc and the ADR-0011 note) are Core, the user's; backlog [#1647] into M2 (row: milestone acceptance within the plan); [#1648] stays a plain issue.
- 2026-11-04 headless: [#1649], [#1647] and [#1650] done; CR [#1643] escalated as [#1651] and CR [#1645] as [#1652] (row: not listed, one level up: user; an approved spec and an ADR are Core); M2 stays unticked until both are decided and review round 2 runs.
- 2026-11-04 [#1651] (user): accept
- 2026-11-04 [#1652] (user): accept
- 2026-11-04 headless: CR [#1643] accepted on [#1651] as [#1653] and CR [#1645] accepted on [#1652] as [#1654] in M2 (row: not listed, one level up: user; answered on [#1651] and [#1652]).
- 2026-11-04 headless: review M2 round 2, 0 blocking, CRs [#1643] and [#1645] resolved; backlog [#1655], [#1656], [#1657] into M2 (row: milestone acceptance within the plan); [#1658] stays a plain issue.
- 2026-11-04 headless: [#1655], [#1656], [#1657] done; review M2 round 3: 0 blocking, nothing pulled in; CRs [#1630], [#1631], [#1634], [#1636], [#1639], [#1641], [#1643], [#1644], [#1645], [#1646] resolved.
- 2026-11-04 headless: M2 accepted: O3 (M2 part) has a machine oracle (`reference` OCCT), `cylinder_file_matches` green (row: milestone acceptance within the plan).
- 2026-11-04 headless: CR [#1659] (stale `rumi-step` README ceiling lines, noticed on [#1584]) accepted as [#1660] in M3, not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 headless: stale-doc CR [#1661] (`read` and `read_healed` rustdoc ceiling, noticed verifying [#1660]) accepted as [#1662] in M3, not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 headless: CR [#1663] ([#1585]'s widened edge refused by `PcurveOnEdge` by 5.9e-14 mm on a committed NIST file) accepted as [#1664] in M3, [#1585] `After` it: `rumi-brep`'s builder is not Core, no tolerance constant or test changes (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 headless: CR [#1665] ([#1664] widening every edge to its pcurve-to-edge distance refused 4 existing fixtures) rejected as written; [#1664] re-scoped to widen by that distance only an edge already widened for its face gap, since the other options edit immutable tests (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 headless: CR [#1666] ([#1585]'s change reads CTC 1 rd for the first time, 386 edges to OCCT's 388) accepted as [#1667] in M3, [#1585] `After` it: a reader defect within O4, no invariant, oracle or Core file (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 headless: stale-doc CR [#1668] (the README's apex-cone seam, noticed verifying [#1667]) accepted as [#1669] in M3, not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 headless: CR [#1670] ([#1585]'s change reads CTC 1 rd with OCCT's counts, centroid y 0.129 mm off, volume 0.106% short) accepted as [#1671] in M3, [#1585] `After` it: a reader defect within O4, no invariant, oracle or Core file (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 headless: stale-doc CR [#1672] (the README's `pcurve::fit` acceptance, noticed verifying [#1585]) accepted as [#1673] in M3, not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 headless: [#1527] closed as not reproducible, not done: its worker found no fixture whose far-end retry fit fails after [#1524] (21 tried, cylinder, cone frustum, torus and apex cone), so its test cannot be written red; the `if let Ok` hardening is not landed untested (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 headless: CR [#1674] ([#1586]'s 33-file run panics: a widened edge 1 ulp under `PcurveOnEdge`) accepted as [#1675] in M3, [#1586] `After` it: `rumi-brep`'s builder and `rumi-validate`'s checker are not Core, no tolerance constant or test changes (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 headless: [#1675] landed with its own behaviour (the shared gap, red to green) and its stop condition's "scoreboard prints with no panic" clause dropped: the run then panicked on a separate mass-domain check, filed as CR [#1676] (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-04 headless: CR [#1676] (after [#1675], the 33-file run panics in `mass::properties` on a loop 2.44e-3 outside its surface's `v` domain) accepted as [#1677] in M3, [#1586] `After` it: `rumi-brep` is not Core, no tolerance constant or test changes (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-05 [#1679] (user): accept
- 2026-11-05 CR [#1678] (four committed-tier files refuse behind the mapped classes) accepted on [#1679] (user): M3 gains [#1680] (CTC 5 rd `LoopNotClosed`), [#1681] (FTC 7 rd cone), [#1682] (FTC 10 rb cylinder) and [#1683] (FTC 6 rd sphere, a seventh class), chained in that order, and [#1586] runs `After` them; a further refusal behind one of them is a new CR.
- 2026-11-05 headless: CR [#1684] ([#1680]'s cone fix reads CTC 5 rd's face `#4932`, then the debug build's loop-closure check panics on torus face 78) accepted as a re-scope of [#1680], not a new item: its Files gain `rumi-brep`'s `builder.rs` and README and its Behaviour gains face 78's closure, since the cone fix alone turns the debug corpus tests red, so the two land in one commit; no invariant, oracle, tolerance constant or Core file (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-05 headless: CR [#1686] ([#1680]'s patch reads CTC 5 rd past the cone and face 78, then `committed_tier_scores` fails on `Mismatched("counts")`) accepted as [#1687] in M3, [#1680] `After` it, as CR [#1666]: a reader defect within O3, no invariant, oracle, test or Core file; the expected-mismatch list it floated is not taken (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-05 [#1690] (user): reject determine which method of resolving the loop gap is more physically accurate. Should we follow the process in OCCT or is the current rumi method better?
- 2026-11-05 [#1698] (user): accept
- 2026-11-05 headless: CR [#1697] accepted on [#1698] (option 1, the recommended one) as a re-scope of [#1687], not a new item, as CR [#1684] was: [#1687] now fixes the Gmsh STEP oracle's degenerate-edge rule and re-records CTC 5 rd's record, `topology.rs` unchanged; `blocked` removed (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-05 headless: CR [#1701] (with [#1687] in, [#1680]'s patch reads CTC 5 rd with OCCT's counts, then `committed_tier_scores` fails on `Mismatched("bbox")`, y 279.4 against the tessellation box's 279.27385) accepted as [#1702] in M3, a diagnosis first as CR [#1686] was, and [#1680] now runs `After` it: no invariant, oracle, test or Core file; an oracle or tolerance cause comes back as a CR (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-05 [#1705] (user): retess
- 2026-11-05 headless: CR [#1704] (CTC 5 rd's Gmsh tessellation box sags 0.126 mm under rumi's exact y bound) accepted on [#1705] (`retess`, the recommended option; the escalation offered named options, not accept or reject, so the choice is read as accepting the CR with that fix) as a re-scope of [#1702], not a new item, as CR [#1697] re-scoped [#1687]: [#1702] now re-records the committed records' `tessellation_bbox` with a finer Gmsh tessellation, `topology.rs` unchanged; `blocked` removed (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-05 headless: [#1702] lands at `Mesh.StlAngularDeflection` 0.02 rad, 3.5e-3 mm under CTC 5 rd's exact 279.4 mm (a third of `ORACLE_BBOX_TESS`), not the row's "under 1e-3 mm": 0.01 rad gives 9e-4 mm but about 108 s on CTC 5 rd against 10 s in every `tests/step_import.rs` run, and the acceptance is `ORACLE_BBOX_TESS`; one number in `step_import.py` and a re-record if the user wants 0.01 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-05 headless: CR [#1716] ([#1586]'s 33-file run panics in `build()`: trim 270's pcurve 0.1455 mm from edge 207 at tolerance 1e-3) accepted as [#1717] in M3, a diagnosis first as CRs [#1674] and [#1676] were, and [#1586] now runs `After` it: no invariant, oracle, test or Core file; a cause outside its Files comes back as a CR (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-05 headless: [#1587] done (0515ea8); review M3 round 1: 5 blocking, filed as CRs [#1728]-[#1732]. CRs [#1728] (a period-off loop gap passes `LoopClosure`), [#1731] (stale README torus line) and [#1732] (`apex_rim_split` refactor) accepted as [#1737], [#1738] and [#1739]: no invariant, test or Core file (row: Split, CR triage, commit order, wave dispatch). CRs [#1729] (spec E1-06) and [#1730] (spec E3-06 and `ORACLE_BBOX_TESS`'s comment) edit Core files, so they go to the user.
- 2026-11-05 headless: backlog [#1736] (review M3 r1 #8) and [#1740] (#9) into M3 (row: milestone acceptance within the plan); [#1733] (#6, fix unclear), [#1734] (#7, rewrites the rule spec E3-06 states, Core) and [#1735] (#10, fix unclear) stay plain issues.
- 2026-11-05 [#1741] (user): accept
- 2026-11-05 [#1742] (user): accept
- 2026-11-05 headless: CRs [#1729] (spec E1-06) and [#1730] (spec E3-06 and `ORACLE_BBOX_TESS`'s comment) accepted on [#1741] and [#1742] (user) as [#1743] and [#1744] in M3; review M3 runs again once they land (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-05 headless: [#1743] (5e8b17b) and [#1744] (8a114b0) done; review M3 round 2: 0 blocking, 4 backlog. Backlog [#1748] (#4, one test file) into M3 (row: milestone acceptance within the plan); [#1745] (#1, changes [#1740]'s rule), [#1746] (#2, Core) and [#1747] (#3, Core) stay plain issues. M3 is reviewed again once [#1748] lands.
- 2026-11-05 headless: [#1748] done (6e06e42); review M3 round 3: 0 blocking, nothing pulled in; its backlog finding filed as [#1749] (a stricter assertion edits a committed test).
- 2026-11-05 headless: M3 accepted: O3 and O4 `reference` and O5 `measurement`, all machine oracles (row: milestone acceptance within the plan).
- 2026-11-05 headless: plan end: `origin/main` merged clean (`catchup.sh`); `CLAUDE.md`'s commands re-verified (the scripts and docs it names exist, `check.sh --fast` runs, `rumi tools` lists the tools, `rumi-mcp` builds its servers; the full gate is green with the Gmsh venv on `PATH`); Status done; roadmap row Z done.
- 2026-11-05 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#1003]: https://github.com/ELEOptics/rumi/issues/1003
[#1102]: https://github.com/ELEOptics/rumi/issues/1102
[#1240]: https://github.com/ELEOptics/rumi/issues/1240
[#1353]: https://github.com/ELEOptics/rumi/issues/1353
[#1356]: https://github.com/ELEOptics/rumi/issues/1356
[#1404]: https://github.com/ELEOptics/rumi/issues/1404
[#1435]: https://github.com/ELEOptics/rumi/issues/1435
[#1449]: https://github.com/ELEOptics/rumi/issues/1449
[#1481]: https://github.com/ELEOptics/rumi/issues/1481
[#1493]: https://github.com/ELEOptics/rumi/issues/1493
[#1501]: https://github.com/ELEOptics/rumi/issues/1501
[#1503]: https://github.com/ELEOptics/rumi/issues/1503
[#1514]: https://github.com/ELEOptics/rumi/issues/1514
[#1520]: https://github.com/ELEOptics/rumi/issues/1520
[#1524]: https://github.com/ELEOptics/rumi/issues/1524
[#1527]: https://github.com/ELEOptics/rumi/issues/1527
[#1561]: https://github.com/ELEOptics/rumi/issues/1561
[#1567]: https://github.com/ELEOptics/rumi/issues/1567
[#1569]: https://github.com/ELEOptics/rumi/issues/1569
[#1570]: https://github.com/ELEOptics/rumi/issues/1570
[#1572]: https://github.com/ELEOptics/rumi/issues/1572
[#1573]: https://github.com/ELEOptics/rumi/issues/1573
[#1574]: https://github.com/ELEOptics/rumi/issues/1574
[#1575]: https://github.com/ELEOptics/rumi/issues/1575
[#1576]: https://github.com/ELEOptics/rumi/issues/1576
[#1577]: https://github.com/ELEOptics/rumi/issues/1577
[#1578]: https://github.com/ELEOptics/rumi/issues/1578
[#1579]: https://github.com/ELEOptics/rumi/issues/1579
[#1580]: https://github.com/ELEOptics/rumi/issues/1580
[#1581]: https://github.com/ELEOptics/rumi/issues/1581
[#1582]: https://github.com/ELEOptics/rumi/issues/1582
[#1583]: https://github.com/ELEOptics/rumi/issues/1583
[#1584]: https://github.com/ELEOptics/rumi/issues/1584
[#1585]: https://github.com/ELEOptics/rumi/issues/1585
[#1586]: https://github.com/ELEOptics/rumi/issues/1586
[#1587]: https://github.com/ELEOptics/rumi/issues/1587
[#1590]: https://github.com/ELEOptics/rumi/issues/1590
[#1591]: https://github.com/ELEOptics/rumi/issues/1591
[#1592]: https://github.com/ELEOptics/rumi/issues/1592
[#1593]: https://github.com/ELEOptics/rumi/issues/1593
[#1594]: https://github.com/ELEOptics/rumi/issues/1594
[#1595]: https://github.com/ELEOptics/rumi/issues/1595
[#1596]: https://github.com/ELEOptics/rumi/issues/1596
[#1597]: https://github.com/ELEOptics/rumi/issues/1597
[#1599]: https://github.com/ELEOptics/rumi/issues/1599
[#1600]: https://github.com/ELEOptics/rumi/issues/1600
[#1601]: https://github.com/ELEOptics/rumi/issues/1601
[#1602]: https://github.com/ELEOptics/rumi/issues/1602
[#1603]: https://github.com/ELEOptics/rumi/issues/1603
[#1604]: https://github.com/ELEOptics/rumi/issues/1604
[#1605]: https://github.com/ELEOptics/rumi/issues/1605
[#1606]: https://github.com/ELEOptics/rumi/issues/1606
[#1607]: https://github.com/ELEOptics/rumi/issues/1607
[#1608]: https://github.com/ELEOptics/rumi/issues/1608
[#1611]: https://github.com/ELEOptics/rumi/issues/1611
[#1614]: https://github.com/ELEOptics/rumi/issues/1614
[#1617]: https://github.com/ELEOptics/rumi/issues/1617
[#1618]: https://github.com/ELEOptics/rumi/issues/1618
[#1619]: https://github.com/ELEOptics/rumi/issues/1619
[#1620]: https://github.com/ELEOptics/rumi/issues/1620
[#1621]: https://github.com/ELEOptics/rumi/issues/1621
[#1622]: https://github.com/ELEOptics/rumi/issues/1622
[#1623]: https://github.com/ELEOptics/rumi/issues/1623
[#1624]: https://github.com/ELEOptics/rumi/issues/1624
[#1625]: https://github.com/ELEOptics/rumi/issues/1625
[#1626]: https://github.com/ELEOptics/rumi/issues/1626
[#1627]: https://github.com/ELEOptics/rumi/issues/1627
[#1628]: https://github.com/ELEOptics/rumi/issues/1628
[#1630]: https://github.com/ELEOptics/rumi/issues/1630
[#1631]: https://github.com/ELEOptics/rumi/issues/1631
[#1632]: https://github.com/ELEOptics/rumi/issues/1632
[#1633]: https://github.com/ELEOptics/rumi/issues/1633
[#1634]: https://github.com/ELEOptics/rumi/issues/1634
[#1635]: https://github.com/ELEOptics/rumi/issues/1635
[#1636]: https://github.com/ELEOptics/rumi/issues/1636
[#1637]: https://github.com/ELEOptics/rumi/issues/1637
[#1638]: https://github.com/ELEOptics/rumi/issues/1638
[#1639]: https://github.com/ELEOptics/rumi/issues/1639
[#1640]: https://github.com/ELEOptics/rumi/issues/1640
[#1641]: https://github.com/ELEOptics/rumi/issues/1641
[#1642]: https://github.com/ELEOptics/rumi/issues/1642
[#1643]: https://github.com/ELEOptics/rumi/issues/1643
[#1644]: https://github.com/ELEOptics/rumi/issues/1644
[#1645]: https://github.com/ELEOptics/rumi/issues/1645
[#1646]: https://github.com/ELEOptics/rumi/issues/1646
[#1647]: https://github.com/ELEOptics/rumi/issues/1647
[#1648]: https://github.com/ELEOptics/rumi/issues/1648
[#1649]: https://github.com/ELEOptics/rumi/issues/1649
[#1650]: https://github.com/ELEOptics/rumi/issues/1650
[#1651]: https://github.com/ELEOptics/rumi/issues/1651
[#1652]: https://github.com/ELEOptics/rumi/issues/1652
[#1653]: https://github.com/ELEOptics/rumi/issues/1653
[#1654]: https://github.com/ELEOptics/rumi/issues/1654
[#1655]: https://github.com/ELEOptics/rumi/issues/1655
[#1656]: https://github.com/ELEOptics/rumi/issues/1656
[#1657]: https://github.com/ELEOptics/rumi/issues/1657
[#1659]: https://github.com/ELEOptics/rumi/issues/1659
[#1660]: https://github.com/ELEOptics/rumi/issues/1660
[#1661]: https://github.com/ELEOptics/rumi/issues/1661
[#1662]: https://github.com/ELEOptics/rumi/issues/1662
[#1663]: https://github.com/ELEOptics/rumi/issues/1663
[#1664]: https://github.com/ELEOptics/rumi/issues/1664
[#1665]: https://github.com/ELEOptics/rumi/issues/1665
[#1666]: https://github.com/ELEOptics/rumi/issues/1666
[#1667]: https://github.com/ELEOptics/rumi/issues/1667
[#1668]: https://github.com/ELEOptics/rumi/issues/1668
[#1669]: https://github.com/ELEOptics/rumi/issues/1669
[#1670]: https://github.com/ELEOptics/rumi/issues/1670
[#1671]: https://github.com/ELEOptics/rumi/issues/1671
[#1672]: https://github.com/ELEOptics/rumi/issues/1672
[#1673]: https://github.com/ELEOptics/rumi/issues/1673
[#1674]: https://github.com/ELEOptics/rumi/issues/1674
[#1675]: https://github.com/ELEOptics/rumi/issues/1675
[#1676]: https://github.com/ELEOptics/rumi/issues/1676
[#1677]: https://github.com/ELEOptics/rumi/issues/1677
[#1678]: https://github.com/ELEOptics/rumi/issues/1678
[#1679]: https://github.com/ELEOptics/rumi/issues/1679
[#1680]: https://github.com/ELEOptics/rumi/issues/1680
[#1681]: https://github.com/ELEOptics/rumi/issues/1681
[#1682]: https://github.com/ELEOptics/rumi/issues/1682
[#1683]: https://github.com/ELEOptics/rumi/issues/1683
[#1684]: https://github.com/ELEOptics/rumi/issues/1684
[#1658]: https://github.com/ELEOptics/rumi/issues/1658
[#875]: https://github.com/ELEOptics/rumi/issues/875
[#884]: https://github.com/ELEOptics/rumi/issues/884
[#885]: https://github.com/ELEOptics/rumi/issues/885
[#886]: https://github.com/ELEOptics/rumi/issues/886
[#932]: https://github.com/ELEOptics/rumi/issues/932
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#988]: https://github.com/ELEOptics/rumi/issues/988
[#1686]: https://github.com/ELEOptics/rumi/issues/1686
[#1687]: https://github.com/ELEOptics/rumi/issues/1687
[#1689]: https://github.com/ELEOptics/rumi/issues/1689
[#1690]: https://github.com/ELEOptics/rumi/issues/1690
[#1698]: https://github.com/ELEOptics/rumi/issues/1698
[#1697]: https://github.com/ELEOptics/rumi/issues/1697
[#1701]: https://github.com/ELEOptics/rumi/issues/1701
[#1702]: https://github.com/ELEOptics/rumi/issues/1702
[#1705]: https://github.com/ELEOptics/rumi/issues/1705
[#1704]: https://github.com/ELEOptics/rumi/issues/1704
[#1716]: https://github.com/ELEOptics/rumi/issues/1716
[#1717]: https://github.com/ELEOptics/rumi/issues/1717
[#1728]: https://github.com/ELEOptics/rumi/issues/1728
[#1729]: https://github.com/ELEOptics/rumi/issues/1729
[#1730]: https://github.com/ELEOptics/rumi/issues/1730
[#1731]: https://github.com/ELEOptics/rumi/issues/1731
[#1732]: https://github.com/ELEOptics/rumi/issues/1732
[#1733]: https://github.com/ELEOptics/rumi/issues/1733
[#1734]: https://github.com/ELEOptics/rumi/issues/1734
[#1735]: https://github.com/ELEOptics/rumi/issues/1735
[#1736]: https://github.com/ELEOptics/rumi/issues/1736
[#1737]: https://github.com/ELEOptics/rumi/issues/1737
[#1738]: https://github.com/ELEOptics/rumi/issues/1738
[#1739]: https://github.com/ELEOptics/rumi/issues/1739
[#1740]: https://github.com/ELEOptics/rumi/issues/1740
[#1741]: https://github.com/ELEOptics/rumi/issues/1741
[#1742]: https://github.com/ELEOptics/rumi/issues/1742
[#1743]: https://github.com/ELEOptics/rumi/issues/1743
[#1744]: https://github.com/ELEOptics/rumi/issues/1744
[#1745]: https://github.com/ELEOptics/rumi/issues/1745
[#1746]: https://github.com/ELEOptics/rumi/issues/1746
[#1747]: https://github.com/ELEOptics/rumi/issues/1747
[#1748]: https://github.com/ELEOptics/rumi/issues/1748
[#1749]: https://github.com/ELEOptics/rumi/issues/1749
