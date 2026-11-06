# Plan [#1752]: Reader coverage 3

Status: draft
Branch: `plan/1752-reader-coverage-3` PR: none yet Depends on: plan [#1569] (done) Roadmap: `agent_docs/roadmap.md`, row AA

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

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

Draft: O4 waits on the ceiling answer.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The E3-06 amendment is approved by the user | given the amended spec, when the user answers on its issue, then the spec's Status reads approved with the date | `user` the spec issue | (spec issue) |
| O2 | A sphere pole patch reads (case A) | given `fixtures/step/octant.step` (Gmsh `occ` sphere octant), when `rumi_step::read` at `IMPORT_BOOLEAN`, then its counts, bbox, area and volume match `step_import`'s records within `MASS_OCCT_REL` and `ORACLE_BBOX`, and `validate()` passes | `reference` OCCT through `step_import`, recorded | `rumi-step/tests/fixtures.rs::octant_matches_the_oracle` |
| O3 | A cylinder face split at `u = 0` (B), a closure gap within the declared uncertainty (C) and a B-spline band of two inner bounds (D) read | the same, on one scripted fixture per case | `reference` OCCT, recorded | `fixtures.rs::<case>_matches_the_oracle` |
| O4 | (pending the ceiling answer) |  |  |  |
| O5 | The scoreboard is re-run on the 33 fetched files and stands in Facts | given `RUMI_CORPUS` on the 33 files, re-recorded, when the corpus test runs, then Facts carries the date, machine, Gmsh version, the matched count and every remaining first refusal, and says whether R5's 90% is met | `measurement` the scoreboard print | (Facts) |

## Non-goals

- [#1734], [#1648] (the tube cut and torus seam rules): no corpus face reaches them.
- [#1658], [#1619], [#1621], [#883]'s code: no counted file reaches them; [#883] gets the amendment's one sentence.
- [#1735] (`FACE_GAP_SAMPLES`, gate time), [#1749] (an additive stricter test), [#1746] (`rumi-core::tolerance`, W's file),
  W's M2 backlog [#1719]–[#1723] (`rumi-mesh-tet`).
- Moving a fetched file into the committed tier (`agent_docs/testing/README.md`'s 5 MB limit; ADR-0011).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#1747] | absorb | the E3-06 amendment |
| [#883] | absorb | the amendment's one sentence (no item; the row) |
| [#1733] | related (proposed) | no counted case places a hole across a synthesised seam; absorbed only if case D's band synthesises one |
| [#1745] | related | no counted file carries an oblique cone rim |
| [#875], [#884], [#955], [#988] | related | the count does not reach them |
| [#1734], [#1648], [#1658], [#1619], [#1621], [#1735], [#1749], [#1746], [#1719]–[#1723] | related | Non-goals |

## Constraints and assumptions

- Independent of W (plan [#1310]): no file in `rumi-mesh-tet`, spec E4-07, `11-quirks.md`, `rumi-core::tolerance`, the
  workspace `Cargo.toml` or `rumi-mesh-surf/tests/fixtures.rs`. The row's learning goes in `crates/rumi-step/README.md` and
  spec E3-06.
- Fixtures: one scripted fixture per case in `fixtures/step/<stem>.py` (Gmsh `occ`, timestamp pinned), its `.oracle.json`
  and `.mass.json` from `step_import`, read by `rumi-step/tests/fixtures.rs`.
- Rows of this shape ran four times their planned items: a refusal found behind a mapped case is a CR, not a free item.

## Decisions

- ADR-0037 (the import ceiling): its change, if any, is the user's (escalated).
- Spec E3-06 amendment [SPEC] (Core; the user approves it on its issue, ADR-0012).

## Milestones

Sketched; finished after the ceiling answer.

- M1 (walking skeleton): the E3-06 amendment; case A on `octant.step`; the scoreboard re-run after it (the kill
  criterion's check, AA / R5).
- M2: cases B, C and D, one fixture and one mapping each.
- M3 (only with a ceiling change): the ADR and its constant (after W merges), case E, the final scoreboard in Facts.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| Gmsh cannot write case B (vertices at `u = 0` mid-loop) or D (a B-spline band) | no scripted fixture | the item's stop condition is a CR naming the alternative (an inline fragment cut from the NIST file) |
| A refusal waits behind a mapped case | the rate stays lower | a CR, budgeted (four-times rule) |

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

[#1310]: https://github.com/ELEOptics/rumi/issues/1310
[#1569]: https://github.com/ELEOptics/rumi/issues/1569
[#1619]: https://github.com/ELEOptics/rumi/issues/1619
[#1621]: https://github.com/ELEOptics/rumi/issues/1621
[#1648]: https://github.com/ELEOptics/rumi/issues/1648
[#1658]: https://github.com/ELEOptics/rumi/issues/1658
[#1719]: https://github.com/ELEOptics/rumi/issues/1719
[#1723]: https://github.com/ELEOptics/rumi/issues/1723
[#1733]: https://github.com/ELEOptics/rumi/issues/1733
[#1734]: https://github.com/ELEOptics/rumi/issues/1734
[#1735]: https://github.com/ELEOptics/rumi/issues/1735
[#1745]: https://github.com/ELEOptics/rumi/issues/1745
[#1746]: https://github.com/ELEOptics/rumi/issues/1746
[#1747]: https://github.com/ELEOptics/rumi/issues/1747
[#1749]: https://github.com/ELEOptics/rumi/issues/1749
[#1752]: https://github.com/ELEOptics/rumi/issues/1752
[#1753]: https://github.com/ELEOptics/rumi/issues/1753
[#875]: https://github.com/ELEOptics/rumi/issues/875
[#883]: https://github.com/ELEOptics/rumi/issues/883
[#884]: https://github.com/ELEOptics/rumi/issues/884
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#988]: https://github.com/ELEOptics/rumi/issues/988
