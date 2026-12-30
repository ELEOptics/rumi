# ADR-0045: `read` measures gaps instead of refusing on them

Status: accepted 2026-11-13 (the user, `/roadmap` interactive: part 3 under its own ADR)
Date: 2026-11-14

Plan: [#2051] (Gaps measured), row AE, milestone M1, issue [#2053]; baseline on [#2052].
Supersedes ADR-0037 and ADR-0041 in part: their `read` ceiling `max(tolerance, u)`, which refuses an edge or a vertex
farther from its surface than the file's declared uncertainty. Their report (`StepSolid::widened`), `read_healed` and
`BrepBuilder`'s ceiling stand. Part 3 of ADR-0042's Verdict; AD's spike tested its premise.

## Context

Six NIST files that OCCT reads are refused by `rumi_step::read` only because an edge or a vertex sits farther from its
surface than the declared uncertainty, so R5's E3 exit (29 of the 32 files OCCT reads) stood at 26. ADR-0042's Verdict
(question 1) measured that with the gap refusals turned into report entries 30 of 32 match. The user chose to count
those files toward R5, on one condition from their pre-mortem, "wrong mesh, no warning": a dirty file with no OCCT record
must not mesh wrong in silence.

Baseline at the row's base (`1f0fabe`, scratch export, `read` with the ceiling at `f64::MAX`, Gmsh 4.15.2, 2026-11-14,
issue [#2052]): 32 of 32 files `Matched` by `read` alone, the six healed-column files (`ctc_04_ap242-e1`,
`ctc_05_ap242-e1`, `ftc_06_ap242-e2`, `ftc_11_ap242-e2`, `stc_07`, `stc_10`) among them. The largest widening is
0.25 mm (`ftc_06_ap242-e2`, 25 times its declared 1e-2 mm). No committed mesher fixture is over `MESH_CHORD`
(1e-2 mm): `gap.step` is 9.99999999999979e-3 mm, just under. AD's flipped `ORIENTED_EDGE` copy closes 201.06 mm apart
(4 pi x 16 mm, two turns of its r 16 mm cylinder) while its 3D points coincide; with the loop limit lifted the debug
build panics in `build()`'s checker and the release build reads with `widened` empty.

## Decision

1. **`read` refuses on no gap size.** An edge or a vertex keeps the identity the file gave it, whatever its distance from
   the surface. The tolerance argument is the threshold above which an entity is flagged: every edge or vertex past it
   is listed in `StepSolid::widened`. `read_with` builds both routes with `with_ceiling(f64::MAX)`, as `read_healed` does.
2. **A fitted loop's closure widens an edge.** Where a fitted periodic loop fails to close, the reader records the
   closure distance on the edge where it fails (a new `BrepBuilder::widen_edge`, kept by `build()` and listed by
   `widened()`) instead of `LoopNotClosed`. AD's flipped `ORIENTED_EDGE` is refused instead (Amendment 2026-11-15). This lands after the read-path
   change, in plan [#2051] M2; until then the fitted-loop refusal stands, because a loop that no longer refuses reaches
   `build()`'s debug checker, which panics.
3. **The mesher is the gate.** `rumi-mesh-surf` refuses a face whose largest edge or vertex tolerance exceeds
   `Params.chord`: `Error::Failed { what: "mesh-surf gap", detail }`, the detail naming the face, the entity
   (`edge <i>` or `vertex <i>`), its tolerance and the chord it would need (that tolerance), or `read_healed`. The gate
   fires at `mesh`'s entry, before any sample. No new `rumi-core::tolerance` constant: it reads the caller's chord.
4. **`read_healed` stays for sewing.** It joins edges the file does not share and moves vertices (spec E3-10); `read` and
   `read_healed` no longer differ by a ceiling.
5. **`BrepBuilder`'s ceiling stays** for programmatic callers (ADR-0027); only the read route drops it.

What still refuses, because it is not a gap size: `PcurveFit` past 64 spans (a fit that does not converge, spec E3-06
step 5), the circle-cursor `LoopNotClosed` (a whole turn), `closed_seam_trims`'s `Unsupported`, and every unsupported
entity.

### Existing tests this ADR changes (ADR-0011)

Found failing at the baseline with the ceiling gone, and changed in the read-path item of [#2051] M1 (the user's one
`tests-changed-approved` label on the PR covers them):

| Test | File | Change |
| -- | -- | -- |
| `an_off_surface_arc_widens_within_the_ceiling_and_refuses_above_it` | `rumi-step` lib (`topology.rs`) | reads past the old ceiling, the edge widened |
| `bspline_cap_with_a_vertex_moved_is_refused_by_read_and_healed_by_read_healed` | `rumi-step` lib | `read` reads it, the vertex reported |
| `read_healed_has_no_edge_ceiling` | `rumi-step` lib | `read` has none either; the test keeps what `read_healed` does |
| `the_solids_context_uncertainty_wins_over_another_contexts` | `rumi-step` lib | asserts the flag threshold, not a refusal |
| `the_declared_uncertainty_sets_the_import_ceiling` | `rumi-step` lib | asserts the flag threshold, not a ceiling |
| `scores_a_tier_of_fixtures` | `rumi-step` `tests/corpus.rs` | `gap.step` is `Matched`, not `Refused` |
| `off_surface_edges_widen_within_the_uncertainty` | `rumi-step` `tests/corpus.rs` | reads the edited file and reports the edge past 1e-3 mm |
| `gap_fixture_is_refused_and_occt_reads_it` | `rumi-step` `tests/gap.rs` | replaced by `gap_fixture_reads_with_its_gap_reported` |
| `gap_refusal_needs_the_moved_distance` | `rumi-step` `tests/gap.rs` | replaced by `gap_widening_covers_the_moved_distance` |
| `read_refuses_an_edge_past_the_declared_value` | `rumi-step` `tests/report.rs` | `read` returns the solid and reports the edge |

Changed later in [#2051] M2, when the fitted-loop refusal becomes a widening: `unclosable_periodic_loop_is_loop_not_closed`
(`topology.rs`) expects `Error::Genus` (Amendment 2026-11-16 below). The four `rumi-ccx` failures at the baseline came from a missing
`ccx` in the scratch `PATH`, not from the ceiling.

### Amendment 2026-11-15: a same-sense edge use is refused (CR [#2106], the user on [#2111])

With decision 2 in place, AD's flipped `ORIENTED_EDGE` copy no longer stops at `LoopNotClosed` and reaches `build()`'s
debug checker, which panics: `edge 3 is used twice with the same sense` (ADR-0026). The flip makes edge `#80` used the same
way by two loops, which `edge_use_repair` cannot repair (one such edge says nothing about which loop is wrong), and a
widening cannot cover it, because the trim-sense check reads no tolerance. The user chose option (c) on [#2111]:

- **`read` and `read_healed` refuse an edge use the repair leaves.** Where a shell holds an edge used the same way twice
  and `edge_use_repair` reverses no loop, the reader returns a typed `Error` naming the edge (after the faces, Amendment 2026-11-16),
  as spec E3-06 ("Edge-use repair": "Anything else stays a typed error") already says. No invalid B-rep leaves either
  route, and the debug and release builds agree.
- **AD's flipped copy is refused, not flagged.** O3 of plan [#2051] reads: `read` (and `read_healed`) refuse the copy with
  that error, with no panic in the debug build. Decision 2's widening stands for a fitted loop whose edge uses are
  consistent (`unclosable_periodic_loop_is_loop_not_closed` below).
- Changed by the same rule in [#2051] M2: `a_flipped_oriented_edge_is_flagged_by_its_loop_closure`
  (`rumi-step` `tests/gap.rs`) and `a_flipped_oriented_edge_is_refused_by_the_gap_gate` (`rumi-mesh-surf` `tests/gap.rs`),
  this plan's own O3 tests, still skipped, now expect the typed refusal.

The AE / R5 kill criterion does not fire: the flipped copy neither reads unflagged nor meshes; it is refused.

### Amendment 2026-11-16: the refusal comes after the faces; the unclosable loop expects `Genus` (CR [#2114], the user on [#2115])

Two changes to the amendment above and to the line on `unclosable_periodic_loop_is_loop_not_closed`:

1. **The edge-use refusal comes after the faces are built and before `add_shell`/`build()`**, not "before any face is
   built". A face's own typed error (`Unsupported`, `LoopNotClosed`) still comes first, so five existing tests stay
   unchanged: `a_band_whose_rims_do_not_meet_on_the_seam_is_refused`, `a_cylinder_whose_rims_do_not_meet_on_the_seam_is_refused`,
   `edge_use_repair_leaves_an_ambiguous_shell_refused`, `loop_not_closed_is_reported` and `loop_not_closed_gap_is_the_full_turn`.
   No invalid B-rep leaves either route, no checker panics, and the debug and release builds agree.
2. **`unclosable_periodic_loop_is_loop_not_closed` (`topology.rs`) expects `Error::Genus`.** Its fixture is not a closed
   shell (V=4, E=3, F=3, detached seam), so with the widening the face is built, the edge widened, no panic, and the read
   stops at `Genus`. This replaces "reads, the edge widened" above and is the one existing test this amendment changes
   (ADR-0011). A closed-shell fixture with a periodic loop that cannot close is [#2093]'s to supply: the unclosable-loop
   fixture cannot return a solid.

## Consequences

- R5's E3 exit is met by `read` alone: 32 of 32 at the baseline, 29 needed. The scoreboard's healed column retires.
- A dirty file reads and is flagged; it does not mesh wrong in silence, because `mesh` refuses it under a chord smaller
  than its largest gap. At `Params::default()` (chord 1e-2 mm) `gap.step`, at 9.99999999999979e-3 mm, is decided by
  round-off; no test asserts it.
- A wrong mapping can now read with a wide edge instead of being refused. The report and the chord gate are the guard,
  and a matched file whose widening grows is visible in the scoreboard's largest-widening column.
- Specs E3-06, E4-05, E1-06 and E3-10 are amended (ADR-0012) before the code.
- Revisit if a corpus file that matches today starts to mismatch after the ceiling lifts (the AE / R5 kill criterion),
  or if a consumer needs `read` to refuse above a size: the builder's ceiling already allows it.

[#2051]: https://github.com/ELEOptics/rumi/issues/2051
[#2052]: https://github.com/ELEOptics/rumi/issues/2052
[#2053]: https://github.com/ELEOptics/rumi/issues/2053
[#2106]: https://github.com/ELEOptics/rumi/issues/2106
[#2111]: https://github.com/ELEOptics/rumi/issues/2111
[#2114]: https://github.com/ELEOptics/rumi/issues/2114
[#2115]: https://github.com/ELEOptics/rumi/issues/2115
[#2093]: https://github.com/ELEOptics/rumi/issues/2093
