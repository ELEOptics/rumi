# ADR-0041: The import reports what it widened; `read` keeps the declared ceiling, `read_healed` has none

Status: accepted 2026-11-06 (the user on \[#1771\]: `healed-apart`)
Date: 2026-11-06

Plan: [#1752] (Reader coverage 3), milestone M1, issue [#1754]; the user's answers on [#1753], [#1770] and [#1771].
Supersedes ADR-0037 in part: `read_healed`'s ceiling `max(import, u)` and "the value stays unreported". `read`'s
ceiling `max(tolerance, u)` stands. A spike ADR: it is accepted on its numbers; M3 builds it.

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

`healed-apart` (the user, [#1771], on the critique of their [#1770] rule; `bounded` was proposed):

- `rumi_step::read` keeps ADR-0037's ceiling `max(tolerance, u)`: a file whose edges lie farther than its declared
  uncertainty off their surfaces is refused, as `tests/gap.rs` and `tests/corpus.rs:753` assert.
- `rumi_step::read_healed` builds with no edge ceiling: a file read past its declared value is a healed read by
  construction. Its `HealReport` keeps every edge `build()` widened (`Widened { entity, id, from, to }`): which
  curves, and by how much.
- The report is the rule, on both routes: every `StepSolid` carries `declared: Option<DistTol>` and
  `widened: Vec<Widened>`, largest `to` first; an entry past `declared` is the notice that the file reads past its own
  accuracy. The tolerance a file needs is `widened[0].to`, from one read: there is no per-file search.
- The scoreboard (`tests/corpus.rs`) scores `read`, and adds a healed column: a file `read` refuses and `read_healed`
  reads and matches. Healed files do not count toward R5's 90%; they are shown beside it. Its print gives each file's
  largest `to` over `u`, so an entry far past `u` (a wrong mapping that now reads) stands out.
- No constant in `rumi-core::tolerance`: there is no `k`.

## Options

Asked on [#1754]'s escalation [#1770] (`bounded`, `report`, `unbounded`); the user's answer there, `unbounded` without
breaking `gap.rs` and `corpus.rs:753`, was split into `healed` and `healed-apart` and asked again on [#1771].

| Choice (type this) | Option | Trade-off |
| -- | -- | -- |
| `healed` | `read` keeps the declared ceiling; `read_healed` has none; the report on every solid; healed files count toward R5's 90% | No test changed, no constant; up to 5 more files through healing; a wrong mapping reads but tops the report |
| `healed-apart` (decided) | The same, but healed files do not count toward the 90% (shown beside it) | R5's rate stays a clean-read rate; the 90% then needs other gains or a later row |
| `bounded` (proposed) | The report as the rule, and a ceiling of `max(tolerance, k x u)`, `k` = 2 | Reads STC 7 and CTC 5 ap242-e1 (18 of 32 before cases A, B, C and D); keeps `gap.rs` and `corpus.rs:753` and the route of a dirty file to healing; still refuses CTC 4 ap242-e1 (10 x), and a wrong mapping that puts an edge far off its surface. A file whose edges need more than twice its declared value is refused |
| `report` | The report as the rule on today's ceiling `u` (`k` = 1) | The smallest change, nothing in `rumi-core::tolerance`; STC 7 (1.04 x) and CTC 5 ap242-e1 (1.25 x) stay refused: no file is gained |
| `unbounded` | The report as the rule, and no ceiling | Every file reads whatever its gaps; `gap.step` reads (breaks `tests/gap.rs`, an immutable test: needs `tests-changed-approved`), `corpus.rs:753` reads (breaks), `read_healed` has no dirty file to receive, and a wrong mapping reads silently with a wide edge that only an OCCT comparison shows, which a user's file does not have |

## Consequences

- `read` is unchanged: no file that reads or refuses today changes, and no existing test changes (ADR-0011). The case E
  files (STC 7, CTC 5 ap242-e1, STC 10, CTC 4 ap242-e1, FTC 11 ap242-e2) become readable through `read_healed` once
  the loop cases they also wait on (A, C) are mapped, and count as healed, not toward the 90%.
- No ceiling on `read_healed` costs one safeguard: a wrong mapping (a pcurve a period off, the wrong surface) reads with
  one wide edge instead of refusing. The report is the remedy, and only a reader of it sees the edge.
- Not measured by the spike: `read_healed` with no ceiling against `tests/heal.rs` and `rumi-mesh-surf`'s `read_healed`
  tests. M3's first item checks them, and stops at a CR if one breaks.
- Plan [#1752]'s O4 and M3 items, written for `bounded`, are rewritten to this decision by a CR, as the plan provides;
  M3 no longer waits for plan [#1310] (no constant in `rumi-core::tolerance`).
- phos-core's calls (`read` on Onshape exports declaring 1e-7 mm) are unchanged.
- `StepSolid` gains two public fields, additive because it is `#[non_exhaustive]` (no struct literal outside
  `rumi-step`): the follow-up in phos-core and phos is a field to read, not a change.

[#1310]: https://github.com/ELEOptics/rumi/issues/1310
[#1752]: https://github.com/ELEOptics/rumi/issues/1752
[#1753]: https://github.com/ELEOptics/rumi/issues/1753
[#1754]: https://github.com/ELEOptics/rumi/issues/1754
[#1770]: https://github.com/ELEOptics/rumi/issues/1770
[#1771]: https://github.com/ELEOptics/rumi/issues/1771
