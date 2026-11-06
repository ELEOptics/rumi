# ADR-0041: The import reports what it widened, and the ceiling is a bounded multiple of the declared uncertainty

Status: proposed
Date: 2026-11-06

Plan: [#1752] (Reader coverage 3), milestone M1, issue [#1754]; the user's answer on [#1753]. Supersedes ADR-0037 in part
(its ceiling `max(tolerance, u)` and "the value stays unreported"), if the user decides `bounded` or `unbounded`.
A spike ADR: it is accepted on its numbers; M3 builds it.

## Context

ADR-0037 reads an edge up to the file's declared uncertainty `u` off its surface and refuses one beyond it
(`PcurveFit`, or `ToleranceAboveCeiling`). Four of the 16 refused NIST files are refused only by that bound, and the
user asked whether a looser ceiling costs accuracy, for a notice when a file reads past its own accuracy, and for an
import report of each edge's distance from its surface, ranked, as the rule.

Measured 2026-11-06 on MacMini1 at head 8125af2: a scratch copy of the tree outside the repo, `topology.rs`'s ceiling
`max(tolerance, k x u)` with `k` from the environment (`none` = 1e6 x `u`), `rumi_step::read` at `IMPORT_BOOLEAN`, the 32
fetched NIST files with an OCCT record, scored as `tests/corpus.rs` scores them (counts, bbox, area, volume, centroid).
`max_edge_tol` is the largest edge tolerance of the read `Brep`, which is `Widened.to` of its first entry.

**The penalty.** The ceiling is consulted only for an edge beyond the caller's tolerance. At every `k` tried (1, 2, 4,
16, none) the 16 files that read at `k` = 1 give the same outcome, the same count of widened edges and the same
`max_edge_tol`, to the last digit. A looser ceiling costs nothing on a file that already reads.

**Case E, the files refused `PcurveFit` at `k` = 1.**

| File | Declared `u` (mm) | Largest edge gap (mm) | Gap / `u` | k = 1 | k = 2 | k = 4 | k = 16 | none |
| -- | -- | -- | -- | -- | -- | -- | -- | -- |
| STC 7 ap242-e3 | 5.0e-3 | 5.19e-3 | 1.04 | `PcurveFit` | Matched | Matched | Matched | Matched |
| CTC 5 ap242-e1 | 1.66e-2 | 2.07e-2 | 1.25 | `PcurveFit` | Matched | Matched | Matched | Matched |
| STC 10 ap242-e2 | 5.0e-3 | 5.9e-3 | 1.18 | `PcurveFit` | `LoopNotClosed` (case A) | same | same | same |
| CTC 4 ap242-e1 | 5.0e-3 | 5.0e-2 | 10.0 | `PcurveFit` | `PcurveFit` | `PcurveFit` | `LoopNotClosed` (case A) | same |
| FTC 11 ap242-e2 | 5.0e-3 | 8.2e-3 | 1.64 | `LoopNotClosed` | same | same | same | same |

The gaps of STC 10, CTC 4 and FTC 11 are the plan's (Ground truth, case E): their files refuse earlier or later on
another case, so no read shows their `max_edge_tol`. FTC 11 refuses `LoopNotClosed` at every `k`: its closure gap (case C)
is compared with the edge tolerance in `topology.rs`, not with the ceiling, so the ceiling does not reach it.
Matched means the same as in the scoreboard: 16 files at `k` = 1, 18 at `k` = 2 and above (STC 7 and CTC 5 ap242-e1).
Nothing mismatched at any `k`.

**What the report shows on the files that read** (`k` = 2; every file that reads at `k` = 1 is identical, above):

| File | Declared `u` (mm) | Widened edges | Largest `to` (mm) | `to` / `u` |
| -- | -- | -- | -- | -- |
| CTC 1 ap203, rd | 5.08e-2 | 4 | 6.55e-3 | 0.13 |
| CTC 1 ap242-e1 | 1.0e-2 | 14 | 3.37e-3 | 0.34 |
| CTC 2 rc | 1.19e-1 | 78 | 3.86e-2 | 0.32 |
| CTC 5 ap242-e1 | 1.66e-2 | 16 | 2.07e-2 | 1.25 |
| CTC 5 rd | 9.32e-2 | 6 | 1.82e-2 | 0.20 |
| FTC 7 rd | 1.0e-2 | 40 | 5.92e-3 | 0.59 |
| FTC 10 rb | 1.0e-2 | 4 | 2.18e-3 | 0.22 |
| STC 7 ap242-e3 | 5.0e-3 | 40 | 5.19e-3 | 1.04 |
| the other 10 that read | 1e-6 to 1.0e-2 | 0 | none | none |

Only the two `k` > 1 files have an entry past `u` (1.25 and 1.04): they are the notice. A file declaring 1e-6 to 2.5e-5
mm shows none, because an edge within the caller's tolerance is not measured, so it is not listed (`BrepBuilder::widened()`).

**What a bound protects** (both are existing tests):

| Case | Result by `k` |
| -- | -- |
| `gap.step` (a 10 um corner gap, declared 1e-7 mm; `tests/gap.rs`) | refuses `ToleranceAboveCeiling` at every bounded `k` (the ceiling stays 1e-3 mm: `k` x 1e-7 is under the caller's tolerance); reads, widened to 1.0e-2 mm, with no ceiling |
| CTC 1 rd edited to declare 1e-3 mm (`tests/corpus.rs:753`; its edge gap is 5.42e-3 mm on the first refusal, 6.55e-3 mm at most) | refuses `PcurveFit` at `k` = 1, 2, 4, 5 and 6; reads at `k` = 7, 16 and none |

So the existing assertion holds only for `k` under 5.4; and with no ceiling `read` accepts `gap.step`, which ADR-0022
and ADR-0027 route to `read_healed`.

## Decision

Proposed: `bounded`. `rumi_step::read` builds with the ceiling `max(tolerance, k x u)`, `k` a dimensionless constant in
`rumi-core::tolerance`, 2 (under 5.4, and reading STC 7 and CTC 5 ap242-e1 at 1.04 and 1.25 with room; CTC 4 ap242-e1
at 10 stays refused). The report is the rule: every `StepSolid` carries `declared: Option<DistTol>` and
`widened: Vec<Widened>`, largest `to` first; an entry past `declared` is the notice that the file reads past its own
accuracy. The tolerance a file needs is `widened[0].to`, from one read: there is no per-file search. `read_healed` keeps
its `HealReport`.

## Options

| Choice (type this) | Option | Trade-off |
| -- | -- | -- |
| `bounded` (recommended) | The report as the rule, and a ceiling of `max(tolerance, k x u)`, `k` = 2 | Reads STC 7 and CTC 5 ap242-e1 (18 of 32 before cases A, B, C and D); keeps `gap.rs` and `corpus.rs:753` and the route of a dirty file to healing; still refuses CTC 4 ap242-e1 (10 x), and a wrong mapping that puts an edge far off its surface. A file whose edges need more than twice its declared value is refused |
| `report` | The report as the rule on today's ceiling `u` (`k` = 1) | The smallest change, nothing in `rumi-core::tolerance`; STC 7 (1.04 x) and CTC 5 ap242-e1 (1.25 x) stay refused: no file is gained |
| `unbounded` | The report as the rule, and no ceiling | Every file reads whatever its gaps; `gap.step` reads (breaks `tests/gap.rs`, an immutable test: needs `tests-changed-approved`), `corpus.rs:753` reads (breaks), `read_healed` has no dirty file to receive, and a wrong mapping reads silently with a wide edge that only an OCCT comparison shows, which a user's file does not have |

## Consequences

- With `bounded`: two files read that refuse, no file that reads changes, the report is the notice the user asked for,
  and `k` is a constant with a unit and a justification in `rumi-core::tolerance` (W's file: the item waits for plan
  [#1310] to merge).
- A multiple of a declared value is a heuristic; its evidence is the table above, five files near 1.0 to 1.25 and one
  at 10. Revisit if a file at 2 to 5 x appears whose edges are right.
- phos-core's calls (Onshape exports declare 1e-7 mm) are unchanged: `k` x 1e-7 is under the caller's tolerance.
- `StepSolid` gains two public fields, additive because it is `#[non_exhaustive]` (no struct literal outside
  `rumi-step`): the follow-up in phos-core and phos is a field to read, not a change.

[#1310]: https://github.com/ELEOptics/rumi/issues/1310
[#1752]: https://github.com/ELEOptics/rumi/issues/1752
[#1753]: https://github.com/ELEOptics/rumi/issues/1753
[#1754]: https://github.com/ELEOptics/rumi/issues/1754
