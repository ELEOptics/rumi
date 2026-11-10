# Plan [#1752]: Reader coverage 3

Status: done 2026-11-09
Branch: `plan/1752-reader-coverage-3` PR: pending Depends on: plan [#1569] (done) Roadmap: `agent_docs/roadmap.md`, row AA

## Problem

R5's E3 exit (90% of the models OCCT reads, read by `rumi-step` and matched on counts, bbox, area and volume) stands at
16 of 32 (50%) on the re-scored baseline. 16 NIST models are refused: 11 `LoopNotClosed`, 4 `PcurveFit`, 1 `OuterBound`.
Row AA extends the reader by the cases behind those classes, in count order, so the rate is measured again on a reader
that covers what the corpus holds.

## Ground truth

### Baseline (the row's first item, run at planning)

2026-11-06, MacMini1, head c03baa9, Gmsh 4.15.2 (the pinned venv): `python3 tools/corpus/fetch.py` (the 33 files were
already fetched), `cargo run --release -p rumi-mesh-gmsh --example record_oracle -- fixtures/fetched/nist` (all 33
re-recorded, 14 min; FTC 8 ap242-e1-tg still a Gmsh SIGSEGV, outside the denominator), then
`RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`:

|  | Z's run (2026-11-05, records of 2026-10-31) | AA's baseline (re-recorded) |
| -- | -- | -- |
| Matched | 15 | 16 (50%) |
| Mismatched | 1 (CTC 5 rd, `counts`) | 0 |
| Refused | 16 | 16: `LoopNotClosed` 11, `PcurveFit` 4, `OuterBound` 1 (the same files as Z's) |
| OCCT refused | 1 | 1 |

CTC 5 rd now matches: its mismatch was the stale record, as the row said. Only `scoreboard_is_the_committed_tier` fails
under `RUMI_CORPUS` now (it asserts the committed tier's file list); `committed_tier_scores` passes.

### Count by case

Each refused file read with `rumi_step::read` at `IMPORT_BOOLEAN` (a scratch binary outside the tree), each refused face
inspected in its file (surface, loop, each vertex's `(u, v)` on the surface's placement):

| Case | What the face is | Files (first refusal) | Behind another refusal |
| -- | -- | -- | -- |
| A: sphere pole patch | a three-edge `SPHERICAL_SURFACE` patch, one vertex at a pole (`v = ±90°`), two edges from it and a partial-turn arc opposite (a vertex blend's corner); on the circle-cursor path the gap is the arc's turn (CTC 4 ap203: 7.854 = 5 × π/2 mm), on the fitted path (an oblique axis or a B-spline edge) a measured gap | CTC 2 ap242-e2, CTC 4 ap203, CTC 4 rd, CTC 5 ap203, FTC 6 ap242-e2, FTC 8 ap242-e2, FTC 8 rc, STC 8 (8) | STC 10 (face 7107), CTC 4 ap242-e1 (face 14683) |
| B: cylinder fillet split at `u = 0` | a partial-turn `CYLINDRICAL_SURFACE` face of 6 edges (2 lines, 2 circles, 2 B-splines) whose vertices sit at `u = 0` mid-loop and run to `±22.5°` (FTC 7) or `±42.1°` (FTC 10): the loop straddles the knot range's end; gap 1.0 and 0.52 mm | FTC 7 ap242-e2, FTC 10 ap242-e2 (2) |  |
| C: closure gap within the declared uncertainty | a 4-edge partial cylinder whose fitted loop misses closing by 3.1e-3 mm, above the 1e-3 mm edge tolerance and within the file's 5e-3 mm: `topology.rs`'s fitted closure compares with `self.tol`, not ADR-0037's ceiling | FTC 11 ap242-e2 (1) |  |
| D: B-spline band of two inner bounds | a `B_SPLINE_SURFACE_WITH_KNOTS` (degree 1 × 3) closed in one direction, bounded by two `FACE_BOUND`s of one closed B-spline each, neither a `FACE_OUTER_BOUND` | CTC 2 ap203 (1) |  |
| E: edge beyond the declared uncertainty | the edge curve lies off its surface farther than the file's own `UNCERTAINTY_MEASURE_WITH_UNIT`: ratios 10.02 (CTC 4 ap242-e1, 0.050 / 0.005 mm), 1.25 (CTC 5 ap242-e1, 0.0206 / 0.0166), 1.18 (STC 10, 5.9e-3 / 5e-3), 1.03 (STC 7, 5.16e-3 / 5e-3) | the 4 `PcurveFit` files | FTC 11 ap242-e2 (1.64: 8.2e-3 / 5e-3, read at 6e-3) |

![Edge-to-surface gap over each file's declared uncertainty](1752-reader-coverage-3/ceiling-gaps.svg)

Loosened scratch reads (the read tolerance itself, as Z's were): at 6e-3 mm STC 7 reads; at 2e-2 FTC 11 ap242-e2 reads; at
6e-2 CTC 5 ap242-e1 reads, and CTC 4 ap242-e1 refuses next on case A; STC 10 refuses on case A at every tolerance tried.

Case A reproduces in the gate: Gmsh's `occ` `addSphere(0, 0, 0, 5, angle1=0, angle2=π/2, angle3=π/2)` writes the octant's
sphere face as a 3-edge loop with a pole vertex, and `rumi_step::read` refuses it `LoopNotClosed`, gap 7.853981633974483 mm,
CTC 4 ap203's exact value (checked 2026-11-06, scratch, outside the tree).

What the cases reach: 16 matched now; A, B and D add at most 11 (27 of 32, 84%), if no refusal waits behind them. C's file
and every case E file need an edge read beyond ADR-0037's ceiling. 29 of 32 (the 90%) is reachable only by reading at
least two files past their declared uncertainty: a ceiling change, the user's (Decision rights: superseding an ADR), and a
tolerance constant in `rumi-core::tolerance`, W's file (the row: a CR that waits for W). Asked on the plan issue before the
plan is finished.

None of the refused files reaches [#875], [#884], [#955] or \[#988\]: no nested assembly, placed-occurrence, closed-both-ways
seam or mixed curve set refusal appears.

### The import rule (the user's answer on [#1753])

The user chose `ceiling`, first measuring whether a looser ceiling costs accuracy, with a notice when a file reads past
its own declared accuracy, a tolerance tailored per file, and an import report of every edge's distance from its
surface, ranked, which the user prefers as the rule; they asked for a critique. What the code says:

- `build()` measures each edge's need (its face gap, its vertex-end gaps, its pcurve gap, `FACE_GAP_SAMPLES` per span)
  and lists a `Widened { entity, id, from, to }` only for one past the caller's tolerance (`crates/rumi-brep/src/builder.rs`,
  `widenings`); `BrepBuilder::widened()` returns that list before `build()`, and `read_healed` already keeps it in its
  `HealReport` while plain `read` drops it (`topology.rs`, "Plain `read` drops the report"). An edge within the caller's
  tolerance is not measured: it reports as within it. The declared value is read at `topology.rs`'s ceiling site and
  dropped ("the value is not reported"). So the report is the `widened` list `read` already computes, and the notice
  is any entry past the declared value.
- The tolerance a file needs is its largest edge gap, which one read measures: a per-file search (read, refuse, retry
  looser) finds nothing the report does not already give.
- The ceiling is consulted only for an edge beyond the caller's tolerance, so a file that reads today reads the same
  under a looser one (the spike checks it on every file that reads).
- No ceiling at all breaks two things. `read` refusing past its ceiling is what sends a dirty file to `read_healed`
  (ADR-0022, ADR-0027): `crates/rumi-step/tests/gap.rs` asserts `read` refuses `gap.step`'s 10 um gap (declared
  1e-7 mm), an existing test (ADR-0011); `crates/rumi-step/tests/corpus.rs::off_surface_edges_widen_within_the_uncertainty`
  asserts CTC 1 rd refuses `PcurveFit` with its declared value edited to 1e-3 mm below its 5.4e-3 mm gap, so any `k` of
  5.4 or more breaks it too. And the refusal is the reader's alarm for a wrong mapping (a pcurve a period
  off, the wrong surface): unbounded, such a face reads with a wide edge, which only an oracle comparison would see, and
  a user's file has none.

So the plan's proposal, for ADR-0041 to decide: keep a bound, `max(tolerance, k × declared)`, `k` a constant in
`rumi-core::tolerance`, under 5.4 (proposed: 2), and make the report the rule (every solid carries its declared value
and its widened edges, largest first; an entry past the declared value is the notice). ADR-0041 is drafted from the measured spike and the user decides it on its
issue before the code that rests on it.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The E3-06 amendment and ADR-0041 are decided by the user | given the amended spec and ADR-0041 `proposed`, when the user answers on their issues, then the spec reads approved and the ADR accepted on the spike's numbers (a spike ADR: M3 builds it, M1 does not exercise it), each with the date | `user` the spec and ADR issues | (issues) |
| O2 | A sphere pole patch reads (case A) | given `fixtures/step/octant.step` (Gmsh `occ` sphere octant), when `rumi_step::read` at `IMPORT_BOOLEAN`, then its face and edge counts, bbox, area and volume match `step_import`'s records within `MASS_OCCT_REL` and `ORACLE_BBOX`, and `validate()` passes | `reference` OCCT through `step_import`, recorded | `rumi-step/tests/fixtures.rs::octant_matches_the_oracle` |
| O3 | A cylinder face split at `u = 0` (B), a closure gap within the declared uncertainty (C) and a B-spline band of two inner bounds (D) read | the same, on `seam_fillet.step`, `closure_gap.step` and `band.step` | `reference` OCCT, recorded | `fixtures.rs::{seam_fillet,closure_gap,band}_matches_the_oracle` |
| O4 | Every solid read carries its declared uncertainty (`StepSolid::declared: Option<DistTol>`) and what `build()` widened (`StepSolid::widened: Vec<rumi_brep::Widened>`, largest `to` first); an entry past `declared` is the notice; `read` refuses an edge past the declared value, and `read_healed` reads it (ADR-0041, `healed-apart`) | given `fixtures/step/beyond.step` (a 10 mm cube declaring 5e-3 mm, one top B-spline edge's curve offset 1.5 × 5e-3 mm normal to its planar face, scripted), when `read_healed` at `IMPORT_BOOLEAN`, then it reads, `widened[0]` is that edge with `to` 7.5e-3 mm (within `ORACLE_BBOX`), past `declared`, and `bar.step`'s `widened` through `read` is empty; when `read` on `beyond.step`, then it refuses `PcurveFit` | `closed-form` the scripted offset; `reference` OCCT for the cube's mass | `rumi-step/tests/report.rs::{the_report_ranks_the_offset_edge_first,read_refuses_an_edge_past_the_declared_value}` |
| O5 | The scoreboard is re-run on the 33 fetched files and stands in Facts | given `RUMI_CORPUS` on the 33 files, re-recorded, when the corpus test runs, then roadmap Facts carries the date, machine, Gmsh version, the matched count, every remaining first refusal and each matched file's print line `<stem>: widened <n>, largest <to> mm, declared <u> mm (<to/max(u, IMPORT_BOOLEAN)>×)` (`declared none` when no solid declares one, CR [#1890]; `none widened` when empty), and says whether R5's 90% is met | `measurement` the scoreboard print | (Facts) |

O4 was written for the rule the plan proposed (`bounded`, `k` = 2). ADR-0041 decided `healed-apart` ([#1771]), and CR
[#1864] (the user's `accept` on [#1865]) rewrote O4 to it: no `k`, `read` keeps ADR-0037's ceiling, `read_healed` has
none, and the scoreboard shows healed files beside R5's rate, not in it.

## Non-goals

- No ceiling at all ("no tolerance"): `gap.rs`'s refusal (ADR-0011) and the healing route (ADR-0022) rest on it; offered
  to the user as an option of ADR-0041, not planned.
- A per-file retry search for the tolerance a file needs: `widened[0].to` is that tolerance, from one read.
- Measuring the gap of an edge within the caller's tolerance: `build()` does not, and the notice needs only the widened ones.
- Showing the report in phos's GUI: phos's repo, a follow-up there when it consumes the new field (ADR-0017).
- [#1734], [#1648] (the tube cut and torus seam rules): no corpus face reaches them.
- [#1658], [#1619], [#1621], [#883]'s code: no counted file reaches them; [#883] gets the amendment's one sentence.
- [#1735] (`FACE_GAP_SAMPLES`, gate time), [#1749] (an additive stricter test), [#1746] (`rumi-core::tolerance`, W's file),
  W's M2 backlog [#1719]–[#1723] (`rumi-mesh-tet`).
- Moving a fetched file into the committed tier (`agent_docs/testing/README.md`'s 5 MB limit; ADR-0011).
- CTC 4 ap242-e1 (10× its declared value) through `read`: refused, as ADR-0041 keeps `read`'s ceiling; it counts as healed if `read_healed` reads and matches it.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#1747] | absorb | the E3-06 amendment (item 2, reuse) |
| [#1798] | absorb | O4, Constraints and Decisions rewritten to `healed-apart` by CR [#1864] |
| [#883] | absorb | the amendment's one sentence (no item; the row) |
| [#1733] | related | the row absorbs it through "the seam rules the count names"; the count names none (no counted face places a hole across a synthesised seam), so it stays open; absorbed by CR only if case D's band synthesises one |
| [#1745] | related | no counted file carries an oblique cone rim |
| [#875], [#884], [#955], [#988] | related | the count does not reach them |
| [#1734], [#1648], [#1658], [#1619], [#1621], [#1735], [#1749], [#1746], [#1719]–[#1723] | related | Non-goals |

## Constraints and assumptions

- Independent of W (plan [#1310]) through M2: no file in `rumi-mesh-tet`, spec E4-07, `11-quirks.md`,
  `rumi-core::tolerance`, the workspace `Cargo.toml` or `rumi-mesh-surf/tests/fixtures.rs`. M3 adds no constant
  (ADR-0041: there is no `k`), so it no longer waits for plan [#1310].
  The row's learning goes in `crates/rumi-step/README.md` and spec E3-06.
- ADR numbers: W's branch holds 0038 to 0040 (`plan/1310-boundary-recovery`), so this plan's ADR is 0041.
- Fixtures: one script per case in `fixtures/step/<stem>.py` (Gmsh `occ`, or the STEP text written directly as `gap.py`
  does, the timestamp pinned), its `.oracle.json` and `.mass.json` from `record_oracle`, listed in `fixtures/README.md`.
- `StepSolid` is `#[non_exhaustive]`: a new field is additive for phos-core, which calls `read` with `IMPORT_BOOLEAN`
  on Onshape files declaring 1e-7 mm (no flag, no change).
- The rate under `healed-apart`: 16 matched, at most 7 more from A, B and D through `read`; STC 7, CTC 5 ap242-e1,
  FTC 11 ap242-e2, STC 10 and CTC 4 ap242-e1 can only count as healed, beside the rate (ADR-0041's Consequences).
- Rows of this shape ran four times their planned items: a refusal found behind a mapped case is a CR, not a free item.

## Decisions

- ADR-0037 (the import ceiling): superseded in part by ADR-0041 (item 1; the user decides it, Decision rights).
- ADR-0041 (item 1), accepted as `healed-apart` on [#1771]: the report on every solid; `read` keeps ADR-0037's ceiling
  `max(tolerance, u)`; `read_healed` builds with no edge ceiling ([#1866]); the scoreboard's healed column stands beside
  R5's rate, not in it; no constant in `rumi-core::tolerance`. Proposed was `bounded` (`k` = 2); CR [#1864] rewrote O4
  and M3 to the decision.
- Spec E3-06 amendment [SPEC] (item 2, [#1747]): cases A to D, [#1747]'s list, [#883]'s sentence, the report in
  "Outputs" and the ceiling in "Inputs" as ADR-0041 decides; the user approves it on its issue (ADR-0012).
- Core changes approved with this plan: `agent_docs/adr/0041-*.md` (new), `agent_docs/specs/E3-06-step-reader.md`
  (the amendment), `rumi-step`'s public `StepSolid` (two additive
  fields, `declared` and `widened`, consumed by phos-core: `#[non_exhaustive]`, no follow-up needed there). No
  `rumi-brep` API change: `BrepBuilder::widened()` is public already.

## Milestones

### M1: a sphere pole patch reads, and the import rule is decided ✅ done 2026-11-06 GitHub: `P1752 M1: Sphere pole patch and the import rule`

Demo: `cargo test -p rumi-step --test fixtures octant` passes; ADR-0041 and the amendment are decided on their issues;
the scoreboard re-run's Facts line shows the rate after case A (the kill check, AA / R5). Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1754] | ADR-0041 `proposed` from a measured spike: read the 5 case E files at `k` × declared for `k` in 1, 2, 4, 16 and with no ceiling, and every file that reads today at `k` = 2; the summary against the OCCT records per file, each file's largest edge gap, `gap.step`'s result, and CTC 1 rd edited to 1e-3 mm (`corpus.rs:753`); the options `bounded`, `report-only`, `unbounded` | a spike (scratch binary outside the tree, numbers in the ADR's Context) because the user asked for the penalty first and `workflow.md` makes a spike's output an ADR; considered a separate spike item before the ADR, which writes the same numbers twice | `agent_docs/adr/0041-import-report-and-ceiling.md`, its `dev_docs/adr/` link and `zensical.toml` nav line (`workflow.md`, Docs, Site root) | none (spike: `workflow.md`, the TDD exemption); stop: the user's decision on its issue |  |
| [#1747] reuse | E3-06 amendment \[SPEC\]: case A (pole vertex → singular trim), B (a loop straddling the knot range's end), C (the fitted closure against the ceiling), D (a band of two inner bounds), [#1747]'s list, [#883]'s sentence; in "Outputs", `StepSolid::declared` and `StepSolid::widened` by name, and in "Inputs" the ceiling, as ADR-0041 decides | one amendment because the row asks for one per row; considered two (cases now, rule later), a roadmap deviation that is the user's | `agent_docs/specs/E3-06-step-reader.md` | none (spec); stop: approval on its issue (ADR-0012) | [#1754] |
| [#1755] | O2 acceptance test skipped, and the octant fixture | forced (`workflow.md`, TDD: the first item writes them skipped); Gmsh `occ` `addSphere(0,0,0,5, 0, π/2, π/2)` because it reproduces CTC 4 ap203's exact gap (Ground truth); considered a NIST fragment, larger and unscripted | `fixtures/step/octant.py` (+ `.step`, `.oracle.json`, `.mass.json`), `fixtures/README.md`, `crates/rumi-step/tests/fixtures.rs` | `fixtures.rs::octant_matches_the_oracle` (`#[ignore = "#<this>: case A unmapped"]`) | [#1747] |
| [#1756] | Case A: a sphere patch with a vertex at a pole maps the pole as a singular trim | in `topology.rs`'s sphere path because the full-sphere pole rule (spec "Poles, seams, the whole sphere") already emits a `Singular` trim; considered a separate pole pass after the loop is built, which `insert_pole_trims` (`topology.rs`) already is: the item extends it to a partial-turn patch | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `topology.rs::a_sphere_octant_maps_its_pole_as_a_singular_trim` | [#1755] |
| ~~[#1776]~~ closed, wrong: the fault is not in `mass.rs` ([#1777]) | CR [#1775]: the area of a sphere patch trimmed at a pole matches the closed form (the octant reads 98.17537453 mm², OCCT and 25π × 1.25 give 98.17477042) | in `rumi-brep`'s mass integral because volume and centroid already match to 1e-12, so the trims are right and only the area is off; the face at fault found first by per-face closed forms; considered loosening `MASS_OCCT_REL` for the fixture (an existing tolerance, ADR-0011) | `crates/rumi-brep/src/mass.rs` | `mass.rs::a_sphere_patch_trimmed_at_a_pole_has_the_closed_form_area`; stop: a CR if the fault is in `topology.rs`'s trims | [#1756] |
| [#1778] | CR [#1777]: a `CIRCLE` edge on a `PLANE` face gets an exact pcurve, so each octant quarter-disc reads 25π/4 mm² (today 19.6351554528, a cubic fit of the arc) | in `plane_trims` (or `pcurve::fit` for a circle on a plane) because the file gives the arc exactly and a rational quadratic arc is exact; per-face areas showed the sphere patch exact and the three planes +2.01e-4 each; considered a tighter fit tolerance, still a fit where an exact circle exists, and loosening `MASS_OCCT_REL` (ADR-0011) | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/pcurve.rs` | `topology.rs::a_circle_edge_on_a_plane_gets_an_exact_pcurve` | [#1756] |
| [#1757] | Unskip O2; the scoreboard re-run after case A in roadmap Facts | forced (`workflow.md`, TDD: the last item unskips them; AA / R5's kill check at M1's end) | `crates/rumi-step/tests/fixtures.rs`, `agent_docs/roadmap.md` | `fixtures.rs::octant_matches_the_oracle` | [#1756], [#1778] |
| [#1799] | CR [#1793] (review M1 round 1, finding 1): the README's `pcurve::fit` entry names the exact conic on a plane | the doc comment's wording (`pcurve.rs:448`) because it states `fit`'s order already; considered a new paragraph, which repeats it | `crates/rumi-step/README.md` | none (doc) | [#1778] |
| [#1800] | CR [#1794] (review M1 round 1, finding 2): spec E3-06's amendment line records the approval on [#1773] | line 6's form (`decision: approve`; ADR-0012) because it is the spec's convention; considered leaving it to the Change log, which O1 does not read | `agent_docs/specs/E3-06-step-reader.md` (line 7, one link) | none (spec status line) | [#1747] |
| [#1796] | Backlog (review M1 round 1, finding 4): two test comments call the planar circle pcurves fitted | comments only because the routing still holds (degree 2 > 1); considered rechecking the boss at `MASS_OCCT_REL`, a separate question | `crates/rumi-step/tests/coverage.rs`, `crates/rumi-step/tests/common/mod.rs` | none (comments) | [#1778] |
| [#1797] | Backlog (review M1 round 1, finding 5): `conic_on_plane` gets a direct unit test (reversed, ellipse, full circle) | a unit test in `pcurve.rs`'s tests module because a wrong conic falls back silently to the fit; considered asserting the path in the octant test, which covers one quarter arc | `crates/rumi-step/src/pcurve.rs` (tests) | `pcurve.rs::a_conic_on_a_plane_is_its_exact_image`; stop: a CR if it fails | [#1778] |

### M2: the other three loop cases read ✅ done 2026-11-08 GitHub: `P1752 M2: Seam fillet, closure gap, band`

Demo: `cargo test -p rumi-step --test fixtures -- seam_fillet closure_gap band` passes. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1758] | O3 acceptance tests for B and D skipped, and their fixtures | forced (TDD, first item); CR [#1803]: both are Part 21 text written directly, as `gap.py` does (`seam_fillet` copies FTC 7 ap242-e2's fillet face \[#2953\]; `band` tilts its caps so neither bound is an iso-curve), because `occ.fillet` always puts `u = 0` at an arc's end, `addBSplineSurface` writes one bound with a seam, and the fused quarter-round cylinders CR [#1803] first named read today with no red; `step_import` records both as it records the others; considered NIST fragments (the risk's fallback; a CR if OCCT refuses the hand-written band) | `fixtures/step/seam_fillet.py`, `fixtures/step/band.py` (+ outputs), `fixtures/README.md`, `fixtures.rs` | `fixtures.rs::{seam_fillet,band}_matches_the_oracle` (ignored) | [#1757] |
| [#1759] | O3 acceptance test for C skipped, and its fixture | forced (TDD); the STEP text written directly, as `gap.py` does, because OCCT never writes a 3.1e-3 mm closure gap; its edges lie off the surface within the declared value, as FTC 11 ap242-e2's do, so they widen and `widen_loop_closure`'s reach (`builder.rs`, the sum of the two edges' tolerances) covers the gap; considered on-surface edges, which keep 1e-3 mm each and leave the loop to `validate()`'s refusal; considered cutting FTC 11 ap242-e2's face (2 MB file, harder to read) | `fixtures/step/closure_gap.py` (+ outputs), `fixtures/README.md`, `fixtures.rs` | `fixtures.rs::closure_gap_matches_the_oracle` (ignored) | [#1757] |
| ~~[#1760]~~ | Merged into [#1761] by CR [#1807] (no code): on `seam_fillet.step` the chains are continuous and the gap is case C's. Was: Case B: a periodic loop whose vertices straddle the knot range's end unwraps by one period | in `periodic_trims` because the fitted path already unwraps pcurves; considered rotating the surface's frame, which changes face geometry the oracle compares | `crates/rumi-step/src/topology.rs` | `topology.rs::a_loop_across_u0_unwraps_by_one_period` | [#1758] |
| ~~[#1809]~~ | Backed out by [#1846] (CR [#1841]; its test `a_loop_gap_within_the_ceiling_widens_the_trims` deleted there). Was: CR \[#1808\]: `widen_loop_closure`'s reach covers a loop gap up to the builder's ceiling (`seam_fillet.step` face \[#173\]: B-spline edges overshoot their vertices by 0.0395 mm, declared 0.127 mm), the half-period guard kept | in `widen_loop_closure` because it already widens a trim's `ParamTol` for a loop gap and only its reach (the summed edge tolerances) is short; considered widening the two edges' tolerances to the gap in `rumi-step`, which needs a new builder API (Core) | `crates/rumi-brep/src/builder.rs` | `builder.rs::a_loop_gap_within_the_ceiling_widens_the_trims`; stop: a CR if the gap is a wrong pcurve, not an overshoot |  |
| [#1811] | CR \[#1810\]: after [#1809], `seam_fillet.step` face \[#173\]'s trim 5 still keeps u `ParamTol` 0.4333 against a 0.6588 rad gap (0.0395 mm on r = 0.06 mm); find why `widen_loop_closure` leaves it and fix it there | in `widen_loop_closure` because [#1809]'s reach already names the ceiling and the brep check still quotes CR [#1808]'s message unchanged, so the widening never fires on this face; considered widening in `rumi-step` ([#1761]'s file), which a CR takes if the ceiling it passes is the cause | `crates/rumi-brep/src/builder.rs` | `builder.rs::a_small_radius_loop_gap_within_the_ceiling_widens_the_trims`; stop: a CR if the cause is the ceiling `rumi-step` passes, or a public API change | [#1809] |
| [#1761] | Case C: the fitted closure compares with the builder's ceiling, not the edge tolerance | forced (ADR-0037: the ceiling is the declared value; `topology.rs` compares with `self.tol`) | `crates/rumi-step/src/topology.rs` | `topology.rs::a_closure_gap_within_the_declared_uncertainty_reads`; stop: a CR if `validate()` refuses the loop on the reach (a `rumi-brep` change) | [#1759], [#1809], [#1811] |
| ~~[#1762]~~ | Merged into [#1815] by CR [#1814] (no code): the outer choice reads one outer loop, but each bound winds a whole period and `LoopClosure` refuses it. Was: Case D: a closed-one-way band bounded by two `FACE_BOUND`s takes one as outer by its winding in the closed direction | in the outer-bound choice because the spec's rule names the candidates; considered synthesising a seam ([#1733]'s path), which the count does not need | `crates/rumi-step/src/topology.rs` | `topology.rs::a_band_of_two_inner_bounds_picks_one_outer` | [#1758], [#1761] |
| [#1815] | CR \[#1814\]: case D, a band closed in v bounded by two whole-period `FACE_BOUND`s, reads through a synthesised seam; `synthesise_closed_seam` and `closed_seam_trims` take either closed direction and rims off the iso-curves | in the seam synthesis because it already makes the Cooke annulus's closed-in-u band one loop, and only its direction and its iso-curve rims are hard-wired; considered a period-aware `LoopClosure` in `rumi-validate`, which reverses CR [#1728]'s guard outside the plan's Files | `crates/rumi-step/src/topology.rs` | `topology.rs::a_band_of_two_inner_bounds_picks_one_outer`; stop: a CR if the seam needs `rumi-brep` or `rumi-validate`, or a rule spec E3-06 does not state | [#1758], [#1761] |
| [#1817] | CR [#1816] (stale doc): `rumi-step`'s README says the synthesised seam of a closed B-spline face is in either closed direction (u checked first), as [#1815] built | forced (CR [#1816]: the README describes the reader; [#1815]'s worker named the line) | `crates/rumi-step/README.md` | none (docs; the gate's docs build) | [#1815] |
| [#1837] | CR [#1818] (stale doc, Core spec; user `accept` on [#1819]): spec E3-06's closed B-spline face rule reads closed in u or in v (u checked first), the seam along the other direction at the ends of the closed one, as [#1815] built | the CR's sentence in the existing bullet because the rule is unchanged and only its direction was hard-wired; considered a new bullet for v, which repeats the rule | `agent_docs/specs/E3-06-step-reader.md` | none (spec; the gate's docs build) | [#1815] |
| [#1839] | CR \[#1838\]: `seam_fillet.step` reads with OCCT's volume and centroid (today volume 1.15e-3 against 6.40e-4 mm³, area within 0.7%), the wrong face located first by per-face mass | in `topology.rs` because face \[#173\]'s loop across u = 0 is the case the plan maps and its trims are the ones [#1809]/[#1811] widened; per-face mass first, as CR [#1777] found its fault; considered fixing in `rumi-brep`'s mass integral, which matches closed forms elsewhere (a CR if the fault is there). CR \[#1840\]: `Geometry::curve` clips a B-spline edge to its vertices by knot insertion, because edges \[#156\] and \[#145\] get their whole curves past vertex \[#108\] and one clip fixes the edge, the pcurves and the mass together; considered carrying a sub-domain through `topology.rs`'s five call sites, which leaves the pcurve and edge spans apart | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `geometry.rs::a_bspline_edge_between_interior_vertices_is_the_sub_curve`, `topology.rs::a_loop_across_u0_with_bspline_edges_bounds_the_oracle_volume`; stop: a CR if the fault is in `rumi-brep` or needs a public API | [#1815] |
| [#1853] | CR [#1852] (from [#1846]'s stop): [#1811]'s seam test reaches its 4e-3 mm loop gap through 3e-3 mm edge tolerances, not the ceiling; CR [#1854]: the ceiling stays at 3e-3 mm to admit them, below the gap | the test's setup only because the wrap it asserts is correct and only the reach came from the ceiling [#1846] backs out; considered keeping the ceiling, which CR [#1841] rejects | `crates/rumi-brep/src/builder.rs` (tests) | `builder.rs::a_loop_gap_over_the_seam_of_a_closed_direction_widens_the_trims` (setup) | [#1839] |
| [#1846] | CR \[#1841\] (review M2 round 1, finding 1): `widen_loop_closure` reaches the two edges' summed tolerances again; [#1809]'s ceiling backed out, [#1811]'s wrap kept | a back-out because, after [#1839]'s clip, nothing needs the ceiling (fixtures, crates and corpus unchanged without it) and the specs and README state the sum; considered keeping it, which hides gaps up to 500× the sum on default-ceiling callers | `crates/rumi-brep/src/builder.rs` | `builder.rs::a_loop_gap_beyond_the_edges_tolerances_is_left_for_the_checker`; stop: a CR if anything but the two ceiling-only tests needs it | [#1839], [#1853] |
| [#1844] | Backlog (review M2 round 1, finding 4): a B-spline edge across a closed curve's closing point is its piece (or `Unsupported`), not the whole curve | in `clipped_bspline_curve` because `tb <= ta` is the one silent fallback left of CR [#1840]'s defect; considered leaving it to the builder's widening, which is how [#1840]'s defect hid | `crates/rumi-step/src/geometry.rs` | `geometry.rs::a_bspline_edge_across_the_closing_point_of_a_closed_curve_is_its_piece` | [#1839] |
| [#1850] | CR [#1842] (review M2 round 1, finding 2; Core spec, user `accept` on [#1849]): spec E3-06's `B_SPLINE_CURVE_WITH_KNOTS` and `EDGE_CURVE` rows describe the B-spline edge clip to its vertices, as [#1839] and [#1844] built | the CR's sentences in the existing rows plus an `Amended:` line, as [#1837] did, because the rows are where the reader's curve rule is stated; considered a new section, which splits one row's rule in two | `agent_docs/specs/E3-06-step-reader.md` | none (spec; the gate's docs build) | [#1844] |
| [#1856] | CR [#1855] (review M2 round 2, finding 1): on a closed curve, an end vertex projected onto the start reads as the end (and a start projected onto the end as the start), so an edge ending just off the closing point is its piece and the closing branch never cuts an empty piece | before the branch in `clipped_bspline_curve` because `locate`'s projection tie picks `lo` and only the role knows which end is meant; considered changing `project_onto`'s tie rule, which every other caller shares | `crates/rumi-step/src/geometry.rs` | `geometry.rs::a_bspline_edge_ending_just_off_the_closing_point_of_a_closed_curve_is_its_piece` | [#1844] |
| [#1857] | Backlog (review M2 round 2, finding 2): `rumi-step`'s README names [#1844]'s closing-point piece and backwards-edge refusal | one clause on the existing line because the line already states the clip; considered a new paragraph, which repeats it | `crates/rumi-step/README.md` | none (docs) | [#1844] |
| [#1858] | Backlog (review M2 round 2, finding 3): row [#1809] struck as backed out by [#1846] | the plan file is the orchestrator's, fixed in the commit that files it, as [#1845] was | `agent_docs/plans/1752-reader-coverage-3.md` | none (plan) | |
| [#1860] | Backlog (review M2 round 3, finding 1): a test reaches [#1856]'s start-vertex guard (a start vertex projecting onto `hi` of a closed curve reads as the start), and the existing test's mirror comment no longer claims it | a new test in `geometry.rs` because the guard is [#1856]'s and only its test is missing; considered rewording the comment alone, which leaves the branch untested | `crates/rumi-step/src/geometry.rs` (tests) | `geometry.rs::a_bspline_edge_starting_just_off_the_closing_point_of_a_closed_curve_is_its_piece`; stop: a CR to remove the guard if no closed curve reaches it | [#1856] |
| [#1763] | Unskip O3; CR \[#1838\]: the plan's helper compares the box by spec E3-06's two tiers | forced (TDD, last item); the two tiers as `cooke_matches_the_oracle` applies them because rumi's box equals the tessellation box on the B-spline fixtures; a separate helper so no assertion on `main` is removed; considered editing `matches_the_records` in place, which `check-immutable`'s merge-base diff aligns against `apex_matches_the_oracle`'s identical lines | `crates/rumi-step/tests/fixtures.rs` | the three O3 tests | [#1761], [#1815], [#1839] |

### M3: the import report and the healed-apart route ✅ done 2026-11-09 GitHub: `P1752 M3: Import report and ceiling`

Demo: `cargo test -p rumi-step --test report` passes; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture` prints, per matched file, `nist_ftc_07_asme1_rd: widened 40, largest 5.92e-3 mm, declared 1.0e-2 mm (0.59×)`, and STC 7 (which `read` refuses `PcurveFit`) in the healed column (CR [#1882]); Facts
holds the final rate. Proves: O4, O5

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1764] | O4 acceptance tests skipped, and the offset-edge fixture | forced (TDD, first item); a scripted cube with one B-spline top edge offset, as `gap.py` writes text, because the offset is the closed-form gap; considered a NIST file, whose gaps no one knows exactly | `fixtures/step/beyond.py` (+ outputs), `fixtures/README.md`, `crates/rumi-step/tests/report.rs` (new) | `report.rs::{the_report_ranks_the_offset_edge_first,an_edge_beyond_k_times_declared_refuses}` (ignored) | [#1754], [#1747] |
| [#1765] | The report: `read` keeps `BrepBuilder::widened()` per solid as `read_healed` does, sorted largest `to` first, in `StepSolid::widened`, beside `StepSolid::declared` | reuse of `widened()` because `read_healed` already fills its `HealReport` from it; considered returning the list from `build()`, which saves `widened()`'s second pass but changes `rumi-brep`'s public API (Core, phos-core); considered sorting `Edge::tolerance`, which cannot tell a widened edge from one at the caller's tolerance | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md`, `crates/rumi-step/src/summary.rs` (tests; CR [#1863]) | `topology.rs::read_reports_widened_edges_largest_first_with_the_declared_value` | [#1764] |
| ~~[#1766]~~ | Superseded by CR [#1864] (no code): ADR-0041 decided `healed-apart`, no `k`. Was: the ceiling `max(tolerance, k × declared)`, `k` a `rumi-core::tolerance` constant | | `crates/rumi-core/src/tolerance.rs`, `crates/rumi-step/src/topology.rs` | `topology.rs::the_ceiling_is_k_times_the_declared_uncertainty` | [#1765], plan [#1310] merged |
| [#1866] | CR [#1864]: `read_healed` builds with no edge ceiling (ADR-0041; spec E3-06's Inputs); `read`'s ceiling unchanged | in `read_with`, the ceiling chosen from `heal` (`Some`: none), because ADR-0041 keeps `read` and its tests as they are; considered a separate ceiling argument on `read_with`, which only these two callers would set | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `topology.rs::read_healed_has_no_edge_ceiling`; stop: a CR if `heal.rs` or `rumi-mesh-surf`'s `read_healed` tests break | [#1765] |
| [#1871] | CR [#1867] (stale doc from [#1866]; Core spec, user `accept` on [#1868]): spec E3-10's "`read_healed` against `read`" paragraph states `healed-apart`, no edge ceiling, as [#1866] built | the CR's sentences in the existing paragraph plus an `Amended:` line, as [#1837] and [#1850] did, because that paragraph is where `read_healed`'s ceiling is stated; considered a note pointing at ADR-0041, which leaves the wrong sentence in place | `agent_docs/specs/E3-10-brep-healing.md` | none (spec; the gate's docs build) | [#1866] |
| [#1767] | Unskip O4, rewritten to `healed-apart` by CR [#1864] (`beyond.step` through `read_healed`; `read_refuses_an_edge_past_the_declared_value`); the corpus print shows each file's largest edge gap over its declared value, and ADR-0041's healed column beside R5's rate | forced (TDD, last item); the print line `<stem>: widened <n>, largest <to> mm, declared <u> mm (<to/u>×)` (O5) in the scoreboard because it is the user's report on real files; considered a JSON report file, which no consumer reads yet | `crates/rumi-step/tests/report.rs`, `crates/rumi-step/tests/corpus.rs` | the two O4 tests | [#1866] |
| [#1768] | The final scoreboard on the 33 fetched files, re-recorded, in roadmap Facts, and whether R5's 90% is met | forced (the row's exit; O5) | `agent_docs/roadmap.md` | none (measurement); stop: below 90%, the escalation the row names | [#1763], [#1767] |
| [#1876] | CR [#1875]: the scoreboard scores a solid whose mass fails as `Mismatched("mass")` instead of panicking, so FTC 6 ap242-e2 ([#1874]) no longer hides the other 32 lines | `score_model` matches on `rumi_brep::mass::properties`, because the scoreboard scores every file; considered `common::mass_of` returning `Result`, which changes its other callers | `crates/rumi-step/tests/corpus.rs` | `corpus.rs::a_solid_whose_mass_fails_scores_mismatched` | [#1768] |
| [#1883] | CR [#1879] (review M3 round 1, finding 1): `read_healed` keeps `periodic_trims`' far-end retry at `read`'s bounded limit, so a rim that closes only from the far end maps as `read` maps it | the retry compared with `max(tol, declared)` and only the final `LoopNotClosed` check on the unbounded `closure_limit()`, because the retry picks a mapping and is not a ceiling (ADR-0041 drops only the refusal); considered a finite ceiling for `read_healed`, which ADR-0041 rejects | `crates/rumi-step/src/topology.rs` | `topology.rs::read_healed_retries_a_rim_from_the_far_end_as_read_does`; stop: a CR if no committed or scripted loop reaches the retry |  |
| [#1884] | Backlog (review M3 round 1, findings 5 and 6): the healed route reuses the sorted `widened` list instead of a second `widened()` pass, and the comment at `topology.rs:853` says only the heal pass is skipped | reuse because it is the same list and `HealReport.widened`'s order is read nowhere; considered computing it inside `heal`, a `rumi-brep` API change (Core) | `crates/rumi-step/src/topology.rs` | none (no behaviour change; `heal.rs` and `report.rs` stay green) | [#1883] |
| [#1885] | Backlog (review M3 round 1, finding 7): the scoreboard prints a declared value below `IMPORT_BOOLEAN` as declared, the ratio against `max(declared, IMPORT_BOOLEAN)` | the value and the denominator kept apart because O5 reports the file's own value; considered dropping the floor, which divides by 1e-7 | `crates/rumi-step/tests/corpus.rs` | `corpus.rs::the_print_line_names_the_declared_value_below_the_floor` |  |
| [#1886] | Backlog (review M3 round 1, finding 8): `report.rs`'s O4 tests check the report is non-empty and match the edge's ends within `ORACLE_BBOX` | an assert and the existing constant because the exact `f64` match passes only while `beyond.py` keeps the ends on the vertices; considered leaving it | `crates/rumi-step/tests/report.rs` | the two O4 tests (no expected value changes; this plan's own file) |  |
| [#1887] | CR [#1881] (review M3 round 1, finding 3): `fixtures/README.md` says `read` refuses both `beyond` files and `read_healed` reads both | the CR's sentence in place because the line is the fixture's description; considered a pointer to ADR-0041, which leaves the wrong sentence | `fixtures/README.md` | none (doc) |  |
| [#1888] | CR [#1880] (review M3 round 1, finding 2): roadmap Facts re-records row AA's final scoreboard on all 33 files after [#1883] (FTC 6 ap242-e2 is `read`'s `ToleranceAboveCeiling`, no panic) | the paragraph re-recorded in place because Facts holds one final run; considered a correction paragraph, which leaves two | `agent_docs/roadmap.md` | none (measurement) | [#1883], [#1885] |
| [#1889] | CR [#1882] (review M3 round 1, finding 4): M3's heading and Demo state `healed-apart` | the plan file is the orchestrator's, fixed in the commit that files it, as [#1858] was | `agent_docs/plans/1752-reader-coverage-3.md` | none (plan) |  |
| [#1892] | Backlog (review M3 round 2, finding 3): the far-end test checks both routes return as many solids and names the pair on failure; the widened-list test's tautological equality reworded or dropped | an added assert and a message because a count mismatch is the one way the metamorphic test passes vacuously; considered leaving it | `crates/rumi-step/src/topology.rs` (tests) | the two tests, hardened (this plan's own, not on `main`) | [#1884] |
| [#1893] | CR [#1890] (review M3 round 2, finding 1): O5 states the print line as [#1885] built it | the plan file is the orchestrator's, fixed in the commit that files it, as [#1889] was | `agent_docs/plans/1752-reader-coverage-3.md` | none (plan) |  |
| [#1894] | Backlog (review M3 round 3, finding 1): the far-end test asserts the fixture has solids | one assert because an empty list is the last way the metamorphic test passes vacuously; considered leaving it | `crates/rumi-step/src/topology.rs` (tests) | `topology.rs::read_healed_retries_a_rim_from_the_far_end_as_read_does` (hardened) | [#1892] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| Gmsh cannot write case B (vertices at `u = 0` mid-loop) or D (a B-spline band) | no scripted fixture | the item's stop condition is a CR naming the alternative (the STEP text written directly, or a NIST fragment) |
| A refusal waits behind a mapped case | the rate stays lower | a CR, budgeted (four-times rule) |
| W has not merged when item 14 is next | M3 waits | items 12, 13 and M1–M2 run first; item 14 waits on plan [#1310] alone |
| ADR-0041 decides another option | O4's test and items 13–15 change | a CR rewrites them to the decision (item 1's stop) |

## Change log

- 2026-11-06 headless: baseline re-scored and count by case taken at planning, not as the plan's first two items, so the
  plan is scoped on measured cases (row: Choose, add or reorder rows).
- 2026-11-06 headless: the count shows the 90% needs a read past ADR-0037's ceiling; escalated before the plan is finished.
- 2026-11-06 [#1753] (user): ceiling but first determine if there is a penalty in accuracy when reading with that
  tolerance. Additionally, we should build in a notification that the file was read using a tolerance greater than that
  file's specified accuracy so the user is aware. It would also be optimal if we could tailor that tolerance per file.
  Read at the specified tolerance first, if it fails, find the tolerance that it takes to read, then tell the user (or
  caller). If there's no penalty for increasing the tolerance for all files, this doesn't matter and we should just use
  the looser tolerance, or no tolerance at all. I think we should have an import report that says where all the edges
  landed from their surface, ranked by distance. So that way a user can determine if that's acceptable. I think I prefer
  this final option as the rule, but what is your critique?
- 2026-11-06 headless: [#1753]'s answer planned as M3 behind ADR-0041, drafted `proposed` from a measured spike (the
  penalty first, as asked) with the critique in Ground truth ("The import rule"): the report as the rule, a bounded
  ceiling recommended over none (`gap.rs`, the healing route), no per-file search (one read measures the gap); the
  user decides ADR-0041 on its issue (row: Choose, add or reorder rows; the ADR itself: superseding an ADR, user).
- 2026-11-06 headless: critic (Fable) applied: the report reuses `BrepBuilder::widened()` (an edge's tolerance is not its
  measured gap below the caller's tolerance), the flag is "widened past declared" (so 1e-7 mm files show none),
  `corpus.rs:753` bounds `k` under 5.4, case C's fixture widens its edges, ADR-0041 is a spike ADR accepted on its
  numbers, the ADR's site link and nav line, the names in the amendment (row: Choose, add or reorder rows).
- 2026-11-06 headless: plan approved, no contested Approach cell (row: Choose, add or reorder rows).
- 2026-11-06 headless: [#1733] stays related, not absorbed: the row absorbs it through "the seam rules the count names",
  and the count names no synthesised seam across a hole (row: Choose, add or reorder rows).
- 2026-11-06 [#1770] (user): unbounded but we don't want to break the tests/gap and corpus. I think we can do this by
  using the file specified tolerance, and if the read file has a curve above its surface that's greater than this value,
  it gets flagged as 'healed' and the report documents which curves, and by how much. What is your critique of this plan?
- 2026-11-06 [#1771] (user): healed-apart
- 2026-11-06 headless: ADR-0041 accepted as `healed-apart` on [#1771]'s answer, before the amendment ([#1747]) reads it (row: superseding an ADR, user: decided on [#1771]); O4 and M3's items wait for the CR the plan provides.
- 2026-11-06 [#1773] (user): approve
- 2026-11-06 headless: CR [#1775] accepted (row: Split, CR triage, commit order, wave dispatch): unskipping O2 ([#1757]) fails on area alone, 6.2e-6 relative over `MASS_OCCT_REL`; fix item [#1776] in M1, [#1757] runs after it. A CR on case A's mapping: a mismatch on the octant after [#1776] is AA / R5's kill signal.
- 2026-11-06 headless: CR [#1777] accepted (row: Split, CR triage, commit order, wave dispatch): [#1776]'s worker measured per-face areas; the pole-trimmed sphere patch is exact and each planar quarter-disc is +2.01e-4 mm² from a cubic fitted pcurve of its circle arc, so [#1776] (a `mass.rs` fix) is closed as wrong and fix item [#1778] (`rumi-step`) takes its place before [#1757]. Not case A's mapping, so not AA / R5's kill signal.
- 2026-11-06 [#1792] (user): continue
- 2026-11-06 headless: review M1 round 1, 2 blocking: CRs [#1793] (README) and [#1794] (the spec's approval line) accepted, items [#1799] and [#1800]; [#1794] is a Core spec's status line, decided here because it records the user's own approval on [#1773] and changes no rule (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-06 headless: backlog [#1796] into M1 (row: milestone acceptance within the plan).
- 2026-11-06 headless: backlog [#1797] into M1 (row: milestone acceptance within the plan). Findings 3 and 6 stay plain issues: [#1795] (a Core spec's text, the next amendment) and [#1798] (ADR-0041's rewrite CR, before M3).
- 2026-11-06 headless: review M1 round 2: 0 blocking, nothing pulled in; CRs [#1775], [#1777], [#1793], [#1794] resolved.
- 2026-11-06 headless: M1 demo escalated, not accepted: O1's oracle is `user` (row: milestone acceptance within the plan).
- 2026-11-06 [#1802] (user): go
- 2026-11-06 headless: M1 accepted on [#1802]'s `go`; ADR-0041 was already accepted on [#1771] (row: milestone acceptance within the plan).
- 2026-11-06 headless: CR [#1803] accepted (row: Split, CR triage, commit order, wave dispatch): Gmsh writes neither of [#1758]'s fixtures as planned; `seam_fillet` becomes fused quarter-round cylinders and `band` direct STEP text (the Risks row's fallback), in the same Files; [#1758] re-dispatched.
- 2026-11-06 headless: [#1758] sent back once: its Gmsh fixtures read today (no red); `seam_fillet` became direct STEP text too, each fixture reproducing its NIST file's refusal class (row: Split, CR triage, commit order, wave dispatch). Workers' notes filed as [#1804], [#1805], [#1806].
- 2026-11-06 headless: CR [#1807] accepted (row: Split, CR triage, commit order, wave dispatch): [#1760] (case B) merged into [#1761] and closed. On `seam_fillet.step` face \[#173\], both pcurve chains are continuous from trim to trim and the first u (6.03) already lies in the knot range. The 0.0395 mm `LoopNotClosed` gap is the B-spline edges overshooting their vertices (0.658 rad on r = 0.06 mm) within the declared 0.127 mm, which is case C's rule. No acceptance test changes. [#1763] unskips `seam_fillet_matches_the_oracle` after [#1761]. If FTC 7 or FTC 10 ap242-e2 still refuse at [#1768], AA's kill check reads that refusal.
- 2026-11-06 headless: CR [#1808] accepted (row: Split, CR triage, commit order, wave dispatch): with [#1761]'s closure fix in place, `seam_fillet.step` fails the builder's loop-closure check. `widen_loop_closure`'s reach (the summed edge tolerances) is below the 0.0395 mm overshoot. Fix item [#1809] (`rumi-brep`, a private function, no API change) runs first, and [#1761] is re-dispatched after it. The worker's note on `closure_gap`'s bbox is filed on [#1763].
- 2026-11-06 headless: CR [#1810] accepted as [#1811] in M2, a `rumi-brep` builder item (no Core, no public API; [#1761]'s stop condition names it); [#1761] runs after it (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-07 headless: CR [#1814] accepted (row: Split, CR triage, commit order, wave dispatch): on `band.step` the winding choice picks one outer loop, but each bound is one closed edge winding a whole period, which `LoopClosure` refuses (CR [#1728]'s guard). [#1762] merged into [#1815] and closed; [#1815] synthesises a seam in either closed direction, the option [#1762]'s stop condition named. [#1733] (a hole across the seam) stays related. [#1763] runs after [#1815].
- 2026-11-07 headless: [#1815]'s worker named two stale docs. CR [#1816] (`crates/rumi-step/README.md:71`, not Core) accepted as [#1817] in M2 (row: Split, CR triage, commit order, wave dispatch). CR [#1818] (spec E3-06's closed B-spline face rule names u only; an approved spec, Core) escalated to the user.
- 2026-11-08 [#1819] (user): accept
- 2026-11-08 headless: CR [#1818] accepted on [#1819]'s `accept` as [#1837] in M2, a spec amendment sentence the user approved (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-08 headless: CR [#1838] accepted (row: Split, CR triage, commit order, wave dispatch). [#1763]'s unskip found two faults. (1) The plan's own helper `matches_the_records` compares with the loose box only, where spec E3-06 sets two tiers. The fix is in [#1763]'s Files and in this plan's own test code: no assertion on `main` changes, and the `check-immutable` hit on `apex_matches_the_oracle`'s lines is a diff-alignment artifact, so a separate helper avoids it. (2) `seam_fillet` reads with 1.8× OCCT's volume, a reader defect on case B's face. Fix item [#1839] in M2, and [#1763] runs after it. If [#1839] finds the fault in case B's mapping, AA / R5's kill check reads it.
- 2026-11-08 headless: CR [#1840] accepted (row: Split, CR triage, commit order, wave dispatch). [#1839]'s worker found the wrong face. It is \[#173\] (and planar #184): `Geometry::curve` gives B-spline edges #156 and #145 their whole curves, which run past vertex #108. The 0.0395 mm "overshoot" that [#1809]/[#1811] widened over is this defect. [#1839]'s Files gain `crates/rumi-step/src/geometry.rs` (crate-internal, no Core, no public API). Whether the widening is still needed after the clip goes to M2's review. This is a mapping defect in the reader's B-spline edges, not case B's rule, so it is not AA / R5's kill signal.
- 2026-11-08 headless: `seam_fillet_matches_the_oracle` compares mass at `MASS_OCCT_BSPLINE_REL` (ADR-0030: a fitted-pcurve solid; 3.2e-6 off OCCT after [#1839]), as the other two O3 tests do. It is this plan's own test, never green and not on `main` (row: Split, CR triage, commit order, wave dispatch). After the clip, [#1809]/[#1811]'s widening no longer fires on `seam_fillet.step`, which is a question for M2's review.
- 2026-11-08 headless: review M2 round 1, 2 blocking. CR [#1841] accepted as [#1846]: back out [#1809]'s ceiling, keep [#1811]'s wrap (row: Split, CR triage, commit order, wave dispatch). CR [#1842] (spec E3-06's rows for the B-spline clip; an approved spec, Core) escalated to the user. Backlog [#1843] (CTC 2 ap203 now `Unsupported` behind case D) stays a plain issue, read before [#1768].
- 2026-11-08 headless: backlog [#1844] into M2 (row: milestone acceptance within the plan).
- 2026-11-08 headless: backlog [#1845] into M2 (row: milestone acceptance within the plan): the plan file's STEP entity ids (`#108`, `#145`, `#156`, `#173`, `#2953`) are escaped, not linked, fixed in this commit (the plan file is the orchestrator's).
- 2026-11-08 [#1849] (user): accept
- 2026-11-08 headless: CR [#1842] accepted on [#1849]'s `accept` as [#1850] in M2, after [#1844] so the spec states the finished clip (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-08 headless: CR [#1852] accepted as [#1853] in M2, [#1846] after it: the seam test is this plan's own ([#1811], not on `main`), so its setup changes without ADR-0011's label; its assertion is unchanged (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-08 headless: CR [#1854] accepted, [#1853] re-scoped: `build` checks entity tolerances against the ceiling, so the seam test keeps a 3e-3 mm ceiling, below its 4e-3 mm gap (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-08 headless: review M2 round 2, 1 blocking. CR [#1855] accepted as [#1856] (row: Split, CR triage, commit order, wave dispatch): [#1844]'s closing-point branch panics on a vertex more than `COINCIDENT` off the closing point.
- 2026-11-08 headless: backlog [#1857] into M2 (row: milestone acceptance within the plan).
- 2026-11-08 headless: backlog [#1858] into M2 (row: milestone acceptance within the plan): row [#1809] struck, fixed in this commit.
- 2026-11-08 headless: review M2 round 3, 0 blocking. Backlog [#1860] into M2 (row: milestone acceptance within the plan): [#1856]'s test misses its start-vertex guard; M2 is reviewed again after it lands.
- 2026-11-08 headless: review M2 round 4, 0 blocking, nothing pulled in. M2 accepted: O3's oracle is `reference` OCCT, a machine oracle, and its three tests pass on the pushed head (row: milestone acceptance within the plan).
- 2026-11-08 headless: CR [#1863] accepted, [#1765] re-scoped (row: Split, CR triage, commit order, wave dispatch): its Files gain `crates/rumi-step/src/summary.rs`, whose test `StepSolid` literal needs the two new fields. Test-only, no assertion changes, not Core.
- 2026-11-09 [#1865] (user): accept
- 2026-11-09 headless: CR [#1864] accepted on [#1865]'s `accept` (row: changing an oracle or acceptance test, user: decided on [#1865]). O4, Non-goals, Constraints and Decisions rewritten to ADR-0041's `healed-apart`; [#1798] absorbed; [#1766] closed as superseded; [#1767] re-scoped to the two O4 test rewrites and the healed column. Fix item [#1866] added before [#1767] (row: Split, CR triage, commit order, wave dispatch): ADR-0041 and spec E3-06:43 give `read_healed` no edge ceiling, but `topology.rs:293` still gives it `read`'s, so O4's rewritten first test cannot pass without it. Spec E3-10:76 still says `read_healed` builds with ceiling `import` (an approved spec, Core): [#1866] reports it as a stale doc.
- 2026-11-09 [#1868] (user): accept
- 2026-11-09 headless: CR [#1867] accepted on [#1868]'s `accept` as [#1871] in M3, after [#1866] so the spec states the built ceiling (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-09 headless: [#1768]'s run gives 24 of 32 (75%), so R5's 90% is not met. FTC 6 ap242-e2 now reads, but its face 17 fails brep mass ([#1874], backlog) and the panic stops the scoreboard. CR [#1875] (scoreboard, test code only, keeps every invariant) accepted as [#1876] in M3 (row: Split, CR triage, commit order, wave dispatch). The AA / R5 kill criterion goes to the user.
- 2026-11-09 [#1877] (user): continue
- 2026-11-09 headless: review M3 round 1, 4 blocking (row: Split, CR triage, commit order, wave dispatch). CR [#1879] accepted as [#1883]: [#1866]'s unbounded ceiling also unbounds `closure_limit()`, so `periodic_trims`' far-end retry never runs on `read_healed` and loops reverse (the cause of [#1874]'s mass failure). CR [#1880] accepted as [#1888]: Facts misrecords FTC 6 ap242-e2, re-recorded after [#1883]. CR [#1881] accepted as [#1887] (fixtures README, not Core). CR [#1882] accepted as [#1889]: M3's heading and Demo, fixed in this commit.
- 2026-11-09 headless: backlog [#1884], [#1885] and [#1886] into M3 (row: milestone acceptance within the plan): each is one file this milestone changed, its fix stated in the finding.
- 2026-11-09 headless: review M3 round 2, 1 blocking; every carried CR resolved (row: Split, CR triage, commit order, wave dispatch). CR [#1890] accepted as [#1893]: O5's print-line text follows [#1885]'s `declared none` and floored ratio. O5's oracle (the measurement) is unchanged. Fixed in this commit.
- 2026-11-09 headless: backlog [#1892] into M3 (row: milestone acceptance within the plan): two of this milestone's tests in `topology.rs`, the fix stated. [#1891] (`solid()`'s tuple) stays a plain issue: optional, and not smaller.
- 2026-11-09 headless: review M3 round 3, 0 blocking; backlog [#1894] into M3 (row: milestone acceptance within the plan): one assert in a test this milestone added. M3 is reviewed again after it lands.
- 2026-11-09 headless: review M3 round 4, 0 blocking, nothing pulled in. M3 accepted (row: milestone acceptance within the plan). O4's oracles are `closed-form` and `reference` OCCT, and its two tests pass on the pushed head. O5's is the `measurement` in Facts (24 of 32, healed 6). No `user` oracle.
- 2026-11-09 headless: catch-up merge of `origin/main` (d89f886): `zensical.toml`'s nav conflict resolved (ADR-0038–0040 beside 0041), the roadmap by rule; review M3 round 5 on the resolution, 0 blocking.
- 2026-11-09 headless: `CLAUDE.md` commands re-verified: full `scripts/check.sh` green on d89f886 (pushed through `scripts/push.sh`, the Gmsh venv on `PATH`), `rumi tools` lists the tools, `rumi-mcp-mesh`, `rumi-mcp-thermal` and `rumi-mcp-structural` are `rumi-mcp`'s bins, `scripts/setup.sh`, `tools/oracle-gmsh/README.md`, `tools/oracle-onshape/mass.py` and `docs/agent-guide.md` exist.
- 2026-11-09 headless: plan done; roadmap row AA done. R5's 90% is not met (24 of 32, healed 6; [#1877] answered `continue`), which the next `/roadmap` pick escalates as the row says.
- 2026-11-09 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#1310]: https://github.com/ELEOptics/rumi/issues/1310
[#1569]: https://github.com/ELEOptics/rumi/issues/1569
[#1619]: https://github.com/ELEOptics/rumi/issues/1619
[#1621]: https://github.com/ELEOptics/rumi/issues/1621
[#1648]: https://github.com/ELEOptics/rumi/issues/1648
[#1658]: https://github.com/ELEOptics/rumi/issues/1658
[#1719]: https://github.com/ELEOptics/rumi/issues/1719
[#1723]: https://github.com/ELEOptics/rumi/issues/1723
[#1728]: https://github.com/ELEOptics/rumi/issues/1728
[#1733]: https://github.com/ELEOptics/rumi/issues/1733
[#1734]: https://github.com/ELEOptics/rumi/issues/1734
[#1735]: https://github.com/ELEOptics/rumi/issues/1735
[#1745]: https://github.com/ELEOptics/rumi/issues/1745
[#1746]: https://github.com/ELEOptics/rumi/issues/1746
[#1747]: https://github.com/ELEOptics/rumi/issues/1747
[#1749]: https://github.com/ELEOptics/rumi/issues/1749
[#1752]: https://github.com/ELEOptics/rumi/issues/1752
[#1753]: https://github.com/ELEOptics/rumi/issues/1753
[#1754]: https://github.com/ELEOptics/rumi/issues/1754
[#1755]: https://github.com/ELEOptics/rumi/issues/1755
[#1756]: https://github.com/ELEOptics/rumi/issues/1756
[#1757]: https://github.com/ELEOptics/rumi/issues/1757
[#1758]: https://github.com/ELEOptics/rumi/issues/1758
[#1759]: https://github.com/ELEOptics/rumi/issues/1759
[#1760]: https://github.com/ELEOptics/rumi/issues/1760
[#1761]: https://github.com/ELEOptics/rumi/issues/1761
[#1762]: https://github.com/ELEOptics/rumi/issues/1762
[#1763]: https://github.com/ELEOptics/rumi/issues/1763
[#1764]: https://github.com/ELEOptics/rumi/issues/1764
[#1765]: https://github.com/ELEOptics/rumi/issues/1765
[#1766]: https://github.com/ELEOptics/rumi/issues/1766
[#1767]: https://github.com/ELEOptics/rumi/issues/1767
[#1768]: https://github.com/ELEOptics/rumi/issues/1768
[#1770]: https://github.com/ELEOptics/rumi/issues/1770
[#1771]: https://github.com/ELEOptics/rumi/issues/1771
[#1773]: https://github.com/ELEOptics/rumi/issues/1773
[#1775]: https://github.com/ELEOptics/rumi/issues/1775
[#1776]: https://github.com/ELEOptics/rumi/issues/1776
[#1777]: https://github.com/ELEOptics/rumi/issues/1777
[#1778]: https://github.com/ELEOptics/rumi/issues/1778
[#1792]: https://github.com/ELEOptics/rumi/issues/1792
[#1793]: https://github.com/ELEOptics/rumi/issues/1793
[#1794]: https://github.com/ELEOptics/rumi/issues/1794
[#1795]: https://github.com/ELEOptics/rumi/issues/1795
[#1796]: https://github.com/ELEOptics/rumi/issues/1796
[#1797]: https://github.com/ELEOptics/rumi/issues/1797
[#1798]: https://github.com/ELEOptics/rumi/issues/1798
[#1799]: https://github.com/ELEOptics/rumi/issues/1799
[#1800]: https://github.com/ELEOptics/rumi/issues/1800
[#1802]: https://github.com/ELEOptics/rumi/issues/1802
[#1803]: https://github.com/ELEOptics/rumi/issues/1803
[#1804]: https://github.com/ELEOptics/rumi/issues/1804
[#1805]: https://github.com/ELEOptics/rumi/issues/1805
[#1806]: https://github.com/ELEOptics/rumi/issues/1806
[#1807]: https://github.com/ELEOptics/rumi/issues/1807
[#1808]: https://github.com/ELEOptics/rumi/issues/1808
[#1809]: https://github.com/ELEOptics/rumi/issues/1809
[#1810]: https://github.com/ELEOptics/rumi/issues/1810
[#1811]: https://github.com/ELEOptics/rumi/issues/1811
[#1814]: https://github.com/ELEOptics/rumi/issues/1814
[#1815]: https://github.com/ELEOptics/rumi/issues/1815
[#1816]: https://github.com/ELEOptics/rumi/issues/1816
[#1817]: https://github.com/ELEOptics/rumi/issues/1817
[#1818]: https://github.com/ELEOptics/rumi/issues/1818
[#1819]: https://github.com/ELEOptics/rumi/issues/1819
[#1837]: https://github.com/ELEOptics/rumi/issues/1837
[#1838]: https://github.com/ELEOptics/rumi/issues/1838
[#1839]: https://github.com/ELEOptics/rumi/issues/1839
[#1840]: https://github.com/ELEOptics/rumi/issues/1840
[#1841]: https://github.com/ELEOptics/rumi/issues/1841
[#1842]: https://github.com/ELEOptics/rumi/issues/1842
[#1843]: https://github.com/ELEOptics/rumi/issues/1843
[#1844]: https://github.com/ELEOptics/rumi/issues/1844
[#1845]: https://github.com/ELEOptics/rumi/issues/1845
[#1846]: https://github.com/ELEOptics/rumi/issues/1846
[#1849]: https://github.com/ELEOptics/rumi/issues/1849
[#875]: https://github.com/ELEOptics/rumi/issues/875
[#883]: https://github.com/ELEOptics/rumi/issues/883
[#884]: https://github.com/ELEOptics/rumi/issues/884
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#988]: https://github.com/ELEOptics/rumi/issues/988
[#1850]: https://github.com/ELEOptics/rumi/issues/1850
[#1852]: https://github.com/ELEOptics/rumi/issues/1852
[#1853]: https://github.com/ELEOptics/rumi/issues/1853
[#1854]: https://github.com/ELEOptics/rumi/issues/1854
[#1855]: https://github.com/ELEOptics/rumi/issues/1855
[#1856]: https://github.com/ELEOptics/rumi/issues/1856
[#1857]: https://github.com/ELEOptics/rumi/issues/1857
[#1858]: https://github.com/ELEOptics/rumi/issues/1858
[#1860]: https://github.com/ELEOptics/rumi/issues/1860
[#1863]: https://github.com/ELEOptics/rumi/issues/1863
[#1865]: https://github.com/ELEOptics/rumi/issues/1865
[#1864]: https://github.com/ELEOptics/rumi/issues/1864
[#1866]: https://github.com/ELEOptics/rumi/issues/1866
[#1868]: https://github.com/ELEOptics/rumi/issues/1868
[#1867]: https://github.com/ELEOptics/rumi/issues/1867
[#1871]: https://github.com/ELEOptics/rumi/issues/1871
[#1874]: https://github.com/ELEOptics/rumi/issues/1874
[#1875]: https://github.com/ELEOptics/rumi/issues/1875
[#1876]: https://github.com/ELEOptics/rumi/issues/1876
[#1877]: https://github.com/ELEOptics/rumi/issues/1877
[#1879]: https://github.com/ELEOptics/rumi/issues/1879
[#1880]: https://github.com/ELEOptics/rumi/issues/1880
[#1881]: https://github.com/ELEOptics/rumi/issues/1881
[#1882]: https://github.com/ELEOptics/rumi/issues/1882
[#1883]: https://github.com/ELEOptics/rumi/issues/1883
[#1884]: https://github.com/ELEOptics/rumi/issues/1884
[#1885]: https://github.com/ELEOptics/rumi/issues/1885
[#1886]: https://github.com/ELEOptics/rumi/issues/1886
[#1887]: https://github.com/ELEOptics/rumi/issues/1887
[#1888]: https://github.com/ELEOptics/rumi/issues/1888
[#1889]: https://github.com/ELEOptics/rumi/issues/1889
[#1890]: https://github.com/ELEOptics/rumi/issues/1890
[#1891]: https://github.com/ELEOptics/rumi/issues/1891
[#1892]: https://github.com/ELEOptics/rumi/issues/1892
[#1893]: https://github.com/ELEOptics/rumi/issues/1893
[#1894]: https://github.com/ELEOptics/rumi/issues/1894
