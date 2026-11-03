# Plan [#1569]: Reader coverage 2

Status: draft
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

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The E3-06 amendment (and ADR-0037 if the answer needs one) is approved by the user | given the amended spec, when the user answers on its issue, then Status approved | `user` the spec issue | (spec issue) |
| O2 | A cone at its apex reads in both forms | given `fixtures/step/apex.step` (Gmsh `occ` `addCone` with one radius 0), when `rumi_step::read`, then it matches `step_import`'s counts, bbox, area and volume within `MASS_OCCT_REL` | `reference` OCCT through `step_import`, recorded | `rumi-step/tests/fixtures.rs::apex_matches_the_oracle` |
| O3 | Ellipse edges, the seamless cylinders and the seamless tori read | given each committed NIST file of the class, when read, then it is matched by `score_model` (counts, bbox, area, volume) | `reference` OCCT, the committed tier's records | `rumi-step/tests/corpus.rs::committed_tier_matches` |
| O4 | An edge off its surface by more than the import tolerance reads by the answered rule | pending the escalation | pending | pending |
| O5 | The scoreboard is re-run on the 33 fetched files and stands in Facts | dated run, machine, Gmsh version | `measurement` the scoreboard print | (Facts) |

## Non-goals

- Free-curve counting on the record side: the 3 mismatches are the record's ([#1481]'s oracle protocol, Core, Deferred).
- [#1520], [#1501], [#1493], [#1503], [#1561]'s `ci.yml` half, [#1562]: as the row leaves them.
- A new scripted fixture other than `apex.step` (the row: every other class on its committed NIST file).

## Existing issues

| Issue | Bucket | Where or why |
| -- | -- | -- |
| [#1404] | absorb | M3: the six concave tori |
| [#932] | absorb | M2: CTC 5's seamless band |
| [#1514] | absorb | M1: the spec amendment's Binding bullet |
| [#1435] | absorb | M1: the spec amendment's tense |
| [#1524] | absorb | M3, if the pcurve rule touches `snap_into` |
| [#1527] | absorb | M3, after [#1524] |
| [#1481] | related | the free-curve record side; Deferred |
| [#955], [#988], [#875], [#884], [#1353], [#1356] | related | the count does not reach them |
| [#885], [#886], [#1003], [#1102], [#1240] | related | pcurve and inversion hardening the rate does not need |

## Constraints and assumptions

- No new `rumi-core::tolerance` constant without a CR (row Z), unless the answer to the escalation names one.
- `cone_patch`'s contract stays: the apex cone is an additive `rumi-nurbs` function (phos-core and phos call neither
  `cone_patch` nor `ruled_patch`, checked 2026-11-03).
- ADR numbers: W's two renumber to 0035 and 0036 on [#1567]; Z's, if any, is 0037.

## Decisions

Waiting on the user (kill criterion Z / R5, escalation on this plan issue): how an edge off its surface by more than
the import tolerance is read. The milestones below assume the recommended answer and are re-cut when it lands.

## Milestones

### M1: Spec and the cone at its apex GitHub: `P1569 M1: Spec and the cone at its apex`

Demo: `cargo test -p rumi-step --test fixtures apex` green; the amended spec approved. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| # | O2 acceptance test, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-step/tests/fixtures.rs` | `apex_matches_the_oracle` |  |
| # | E3-06 amendment [SPEC] (+ ADR-0037 if the answer needs one) | forced (ADR-0012: `[SPEC]` first; the spec is Core) | `agent_docs/specs/E3-06-step-reader.md` | (user approval) |  |
| # | `apex.py` fixture with its `step_import` records | scripted as Y's, because no committed file carries radius 0 at the placement; considered a hand-written Part 21 file (no OCCT oracle) | `fixtures/step/apex.py`, `fixtures/step/apex.step` (+ records) | `records_read_and_are_consistent` | spec |
| # | `rumi-nurbs` cone at its apex | additive function, the apex a pole as the sphere's, because `cone_patch` refuses radius 0 and its contract is public; considered relaxing `cone_patch` (public API churn) | `crates/rumi-nurbs/src/analytic.rs` | closed-form apex and rim points | spec |
| # | `rumi-step` reads both apex forms | in `geometry.rs` and the pole path of `topology.rs` | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/src/topology.rs` | inline Part 21 fragments | the two above |
| # | Unskip O2 | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-step/tests/fixtures.rs` |  | all above |

### M2: Ellipse and the seamless cylinders GitHub: `P1569 M2: Ellipse and seamless cylinders`

Demo: CTC 3 rc reads and matches. Proves: O3 (part)

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| # | `ellipse_arc_3d` | `unit_arc`'s net mapped through two radii (affine invariance), as the row gives | `crates/rumi-nurbs/src/analytic.rs` | closed-form ellipse points | M1 |
| # | `ELLIPSE` edge curve | trims on the `CIRCLE` path's angle over scaled coordinates | `crates/rumi-step/src/geometry.rs` | inline fragment | above |
| # | two circles at differing angles | the seam at one circle's vertex, the other circle split there | `crates/rumi-step/src/topology.rs` | inline fragment | M1 |
| [#932] reuse | seamless full-turn band | per the amended spec | `crates/rumi-step/src/topology.rs` | inline fragment | above |

### M3: The seamless tori and edges off their surface GitHub: `P1569 M3: Tori and off-surface edges`

Proves: O3, O4. Items re-cut after the escalation's answer: [#1404] reuse (the tube cut opposite the samples' circular
mean), the full-turn torus of two circles, the off-surface edge rule, [#1524] and [#1527] if the rule touches them.

### M4: Scoreboard GitHub: `P1569 M4: Scoreboard`

Proves: O3 (`committed_tier_matches` unskipped), O5 (the re-run in Facts; the 90% verdict or the measured rate).

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| Behind each mapped class sits another first refusal | the rate rises less than the count | the re-run reports the new first refusals; a class outside the row's six is the next row's |
| OCCT does not write `addCone(r=0)` as radius 0 at the placement | M1's fixture misses its form | the planner reads the written entities before committing the fixture (row Z) |

## Change log

- 2026-11-03 headless: the count by case written to roadmap Facts before the plan's second item (row: Choose, add or reorder rows).
- 2026-11-03 headless: the pcurve spike the row planned is answered by the count (7 of 8 edges off their surface; STC 7 the same edge as FTC 7): kill criterion Z / R5 fires before any item, escalated on this plan issue.
- 2026-11-03 headless: [#1404] and [#932] absorbed, since the count reaches them (row: Choose, add or reorder rows).
- 2026-11-03 [#1570] (user): uncertainty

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
[#1562]: https://github.com/ELEOptics/rumi/issues/1562
[#1567]: https://github.com/ELEOptics/rumi/issues/1567
[#1569]: https://github.com/ELEOptics/rumi/issues/1569
[#1570]: https://github.com/ELEOptics/rumi/issues/1570
[#875]: https://github.com/ELEOptics/rumi/issues/875
[#884]: https://github.com/ELEOptics/rumi/issues/884
[#885]: https://github.com/ELEOptics/rumi/issues/885
[#886]: https://github.com/ELEOptics/rumi/issues/886
[#932]: https://github.com/ELEOptics/rumi/issues/932
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#988]: https://github.com/ELEOptics/rumi/issues/988
