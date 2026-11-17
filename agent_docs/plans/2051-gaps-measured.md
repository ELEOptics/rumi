# Plan [#2051]: Gaps measured

Status: done 2026-11-17
Branch: `plan/2051-gaps-measured` PR: [#2062] Depends on: none Roadmap: `agent_docs/roadmap.md`, row AE

## Problem

Six NIST files that OCCT reads are refused by `rumi_step::read` only because an edge or a vertex sits farther from its
surface than the file's declared uncertainty (ADR-0037, ADR-0041's `read` ceiling), so R5's E3 exit (29 of the 32 files
OCCT reads) stands at 26. Row AD's spike (plan [#1994], ADR-0042's Verdict, question 1) measured that with the gap
refusals turned into report entries 30 of 32 match; the user chose part 3 (`go3`) and to count those files toward R5
(`count-healed`), with one condition from their pre-mortem: "wrong mesh, no warning". A dirty file with no OCCT record
must not mesh wrong in silence, so the gap the reader no longer refuses has to stop the mesher when it is larger than
the chord the caller asked for.

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `rumi_step::read` returns a B-rep for a file with a geometric gap and reports the gap, refusing on no gap size | given `gap.step` (one vertex moved 0.01 mm); when `read` runs at `IMPORT_BOOLEAN`; then it returns one solid of 6 faces and 12 edges whose largest vertex or edge tolerance, and the first entry of its `widened`, is at least `MOVED_MM - IMPORT_BOOLEAN`, and whose volume is within `MASS_OCCT_REL` of the OCCT record | `fixture` `fixtures/step/gap.py` (the moved distance); `reference` OCCT `gap.oracle.json`, `gap.mass.json` | `crates/rumi-step/tests/gap.rs::gap_fixture_reads_with_its_gap_reported` |
| O2 | `rumi-mesh-surf` refuses a face whose largest edge or vertex tolerance exceeds the caller's chord, and names what it would need | given `gap.step` read by `read`; when `mesh` runs at `chord` 0.1 mm and at 0.001 mm (ten times above and below the 0.01 mm gap); then at 0.1 mm it returns a mesh that passes `rumi-validate`, and at 0.001 mm it returns `Error::Failed { what: "mesh-surf gap", .. }` whose detail names the face, the entity (`edge <i>` or `vertex <i>`), its tolerance and the chord it would need (that tolerance), or `read_healed` | `fixture` `fixtures/step/gap.py` (0.01 mm, the factor of ten from the roadmap exit); `property` `rumi-validate` watertightness | `crates/rumi-mesh-surf/tests/gap.rs::a_face_over_the_chord_is_refused_and_meshes_under_a_wider_one` |
| O3 | AD's flipped `ORIENTED_EDGE` defect is refused with a typed error (CR [#2106], the user on [#2111]: option (c), ADR-0045's amendment) | given `flip.step` (`nist_ftc_11_asme1_rb` with `#81`'s orientation `.F.` turned `.T.`, as AD's `seed.py`); when `read` runs at `IMPORT_BOOLEAN` in the debug build of the gate; then it returns a typed `Error` naming edge `#80`, used twice the same way, with no panic, so no mesh is made | `fixture` AD's seeded table (plan [#1994], [#2000]: the flip uses `#80` the same way in two loops); `property` ISO 10303-42, a closed shell uses each edge once each way | `crates/rumi-step/tests/gap.rs::a_flipped_oriented_edge_is_flagged_by_its_loop_closure` (rewritten to expect the refusal) |
| O4 | The corpus rate counts every file `read` matches, with the gap report beside it, and meets R5's bar | given the 33 fetched NIST files (`python3 tools/corpus/fetch.py`, OCCT records by `record_oracle`); when Facts' command `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture` runs at the plan's last head; then the print reads at least 29 of 32 `Matched` by `read` alone, the six healed-column files of ADR-0042's Verdict (`ctc_04_ap242-e1`, `ctc_05_ap242-e1`, `ftc_06_ap242-e2`, `ftc_11_ap242-e2`, `stc_07`, `stc_10`) among them with their `widened`, each matched file's largest widening and the count over `MESH_CHORD` beside the rate, no healed column; the numbers stand in the roadmap's Facts with the date, machine, head and Gmsh version | `reference` OCCT through Gmsh's `occ` kernel (`rumi_mesh_gmsh::step_import`, ADR-0004), R5's oracle | the scoreboard print (a measurement: the fetched tier is not committed, so the gate cannot run it) |
| O5 | The decision and the specs say what the code does | given ADR-0045 and the amended specs E3-06, E4-05, E1-06 and E3-10; when the user reads them; then ADR-0045 is `accepted` and supersedes ADR-0037's and ADR-0041's `read` ceiling in part, lists every existing test it changes, and the user has approved the amendments on their issue (ADR-0012) | `user` the approval on the spec issue | the spec issue's approval comment |

Default chord: `gap.step`'s widening is 1.0e-2 mm (ADR-0041's table) and `MESH_CHORD` is 1e-2 mm, so at `Params::default()`
the outcome is decided by round-off (the roadmap review, 2026-11-13 finding 10). No test asserts it; the chord-gate item
records the observed outcome on its issue. `healed_gap_fixture_meshes_watertight` (`crates/rumi-mesh-surf/tests/heal.rs`)
reads through `read_healed`, which moves the vertex, and stays unchanged and green.

## Non-goals

- AD's surface-swap defect (a plane given its neighbour's cylinder): refused `Unsupported` by both readers until ADR-0042's parts 1 and 2; "Analytic surfaces"'s (review 2026-11-13 finding 6).
- Showing the gap report in `rumi-cli` or an MCP tool: no tool reaches `rumi_step::read` today (`rumi-step` is a dev-dependency only); the row that exposes the in-house import.
- Sewing edges the file does not share: `read_healed` keeps it (spec E3-10), unchanged.
- Removing `BrepBuilder`'s ceiling: programmatic callers keep it (ADR-0027); only the read route drops it.
- A new report type or a `loop` kind in `Widened`: the report is `rumi-brep`'s own (review 2026-11-13 finding 9).
- A new `rumi-core::tolerance` constant: none needed (the gate reads `Params.chord`); `rumi-core::tolerance` is on AB's Files, so a need is a CR.
- ADR-0042's parts 1 and 2, and question 3: rows AF and "Analytic surfaces".
- The deferred issues waiting on the six files ([#875], [#884], [#955], [#988]): their conditions are re-read at this row's end by `/roadmap`, not here.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#1891] | absorb | M1 read-path item: `solid()` loses the `(ceiling, bounded)` tuple and takes `bounded` alone, as the read route has no edge ceiling left to pass |
| [#1356] | supersede | its premise is that `tol` is the builder's ceiling, so a gap above it refuses and the report stays empty; after M1 neither route has a ceiling, and O1's test shows `gap.step`'s `widened` non-empty on `read` |
| [#1804] | related | no reproducer is committed and its two inputs (a B-spline edge running past its vertex, an open `v`-closed outer bound) are not this row's fixtures; O3's test runs the edge-use refusal in the gate's debug build (CR [#2106]), which covers neither input |
| [#875], [#884], [#955], [#988] | related | Deferred, waiting on this row's six files; `/roadmap` re-reads them after the row |
| [#1353], [#1354], [#1355] | related | `read_healed`'s pre-pass and spec E3-10's test plan, which this row leaves alone |
| [#1749] | related | `rumi-validate`'s period-off `LoopClosure` test; this row changes no checker |

## Constraints and assumptions

- Row base: `main` at `de67675`. The reader changed after AD's `BASE` e1450ff and AC's final run at 4b8ec8c, so AD's
  counts (30 of 32, 29 with nothing moved) are re-measured at the base before any test edit (M1's first item).
- Under `read`, nothing moves: `ftc_11_ap242-e2`, which `read_healed` matches only by moving 20 vertices (up to
  3.75e-3 mm), may not match. 29 of 32 then has no margin (Risks).
- The read route today: `read_with` sets the ceiling to `max(tolerance, u)` for `read` and to `f64::MAX` for
  `read_healed` (`crates/rumi-step/src/topology.rs:293-298`); `PcurveFit` refuses an edge whose surface gap passes the
  ceiling (`crates/rumi-step/src/pcurve.rs:698`); `LoopNotClosed` refuses a fitted periodic loop whose closure passes
  `max(tol, ceiling)` (`topology.rs:2667-2673`, `:2819-2824`); `build()` refuses `ToleranceAboveCeiling`
  (`crates/rumi-brep/src/builder.rs:768-779`). M1 lifts the first and the last; the loop refusal stays until M2 turns
  it into an edge widening, because a loop that no longer refuses reaches `build()`'s debug checker
  (`crates/rumi-brep/src/lib.rs:307-312`), which panics.
- What still refuses, and is not a gap size: `PcurveFit` past 64 spans (a fit that does not converge, spec E3-06 step 5),
  the circle-cursor `LoopNotClosed` (a whole turn, `topology.rs:2858-2868`), `closed_seam_trims`'s `Unsupported`, and
  every unsupported entity. ADR-0045 says so.
- `widen_loop_closure` (`builder.rs:428-491`) widens only a trim's `ParamTol`, only within the two edges' tolerances, and
  records no `Widened` entry; it skips a gap of half a period or more (CR [#1728]). AD's flipped copy closes 201 mm apart
  in `topology.rs`'s unwrapped closure, which is two turns of its r 16 mm cylinder (4π × 16 mm = 201.06 mm), while its
  3D points coincide; that is the working hypothesis for why it widened nothing. M1's first item checks it.
- More existing tests than the row's two assert a gap refusal on the read route: besides `gap.rs`'s two and
  `corpus.rs`'s `off_surface_edges_widen_within_the_uncertainty`, `corpus.rs`'s `scores_a_tier_of_fixtures` asserts
  `gap.step` is `Refused` (`:466-469`), and `topology.rs`'s unit tests assert the ceiling
  (`the_declared_uncertainty_sets_the_import_ceiling` `:3839`, `an_off_surface_arc_widens_within_the_ceiling_and_refuses_above_it`
  `:5682`), `unclosable_periodic_loop_is_loop_not_closed` (`:4091-4114`, M2) a fitted-loop refusal, and
  `report.rs:103` a `PcurveFit`. M1's first item lists every test that fails with the ceiling gone; ADR-0045
  names them all and the user's one `tests-changed-approved` label on the PR covers them (ADR-0011).
- `scripts/check-immutable.sh` fails the gate (`--fast` included) on a changed assertion until the PR carries the label,
  so the read-path item cannot commit green before the user labels the PR: the orchestrator asks for the label, citing
  ADR-0045's list, when that item is ready.
- The scoreboard runs `--release` because of [#1804]'s debug panic; O3's fixture is refused in the debug gate (CR [#2106]).
- No dependency is added. Independent of AB (plan [#1772]: `rumi-mesh-tet`, `rumi-validate`'s Delaunay check,
  `rumi-core::tolerance`) and of AF (a spike, no production file): no shared source file. Both touch
  `agent_docs/roadmap.md`, whose conflicts `catchup.sh` resolves by rule.

## Decisions

- Relies on: ADR-0011 (immutable tests), ADR-0012 (spec before code), ADR-0027 (per-entity tolerances, widened by
  `build()`), ADR-0041 (the report, `StepSolid::widened`), ADR-0042 part 3 (with its Verdict, question 1 and the
  seeded defects), ADR-0004 (OCCT as R5's oracle).
- Writes ADR-0045 (M1): `read` takes vertex and edge identity from the file and refuses on no gap size; the tolerance
  argument is the threshold above which an entity is flagged; a fitted loop that does not close widens the edge where
  it fails to close, recorded in `widened`; `rumi-mesh-surf` refuses a face whose largest edge or vertex tolerance exceeds
  `Params.chord`; `read_healed` stays for sewing and `BrepBuilder`'s ceiling for programmatic callers; the list of
  existing tests it changes. Supersedes ADR-0037 and ADR-0041 in part (their `read` ceiling). Superseding them is the
  user's decision, made on 2026-11-13 (`/roadmap`, interactive: "part 3 under its own ADR-0045"), so the ADR is
  written `accepted` citing it; AD's spike tested its premise (ADR-0042, Verdict, question 1).
- Core changes approved with this plan: `agent_docs/adr/0045-*.md` (new) with its `dev_docs/adr/` symlink and
  `zensical.toml` nav line; spec amendments E3-06 (the gap rule: from refusal to report), E4-05 (the chord gate's
  error), E1-06 (a caller-recorded edge widening) and E3-10 (`read` and `read_healed` no longer differ by a
  ceiling), approved by the user on their issue (ADR-0012);
  `crates/rumi-brep/src/builder.rs`'s new `widen_edge` (no phos consumer: phos-core at `3c62fc4` names no rumi geometry crate);
  the existing tests ADR-0045 lists (ADR-0011, the user's label).

## Milestones

### M1: `gap.step` reads with its gap reported, and the mesher refuses it under its gap ✅ done 2026-11-14 GitHub: `P2051 M1: Gaps reported and gated`

Demo: `cargo test -p rumi-step --test gap -- --nocapture` and `cargo test -p rumi-mesh-surf --test gap -- --nocapture`:
`read` returns the cube with `widened[0]` about 1.0e-2 mm; `mesh` at 0.1 mm passes `rumi-validate`, at 0.001 mm prints
`mesh-surf gap: face <f>: vertex <v> tolerance 1.0e-2 mm exceeds the chord 1.0e-3 mm; mesh at a chord of at least 1.0e-2 mm, or read with read_healed`. The spec issue carries the user's approval comment (O5). Proves: O1, O2, O5.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2052] | Baseline at the row's base (measurement, no production code): on a scratch export of the base (as `agent_docs/plans/1994-import-redesign-spike/run.sh` exports one) with `read_with`'s ceiling set to `f64::MAX` for `read`, run Facts' `--release` scoreboard on the 33 fetched files (matched by `read` with no ceiling, the six healed-column files named one by one, each matched file's largest widening, the count over `MESH_CHORD`); run `cargo test --workspace` there and list every existing test that fails; print, for each committed fixture that `fixtures.rs`, `onshape.rs` and `rumi-mesh-tet`'s `tests/surface` mesh at `Params::default()`, its largest edge or vertex tolerance against `MESH_CHORD` (the tests the chord gate would refuse); read AD's flipped copy (`seed.py make`) in a debug and a release build there and find why nothing widened and whether the debug checker panics (the two-turn hypothesis, Constraints). Post the four on the issue; put the count in the roadmap's Facts. Stop: under 29 of 32, or a file `Matched` today that mismatches → the AE / R5 kill escalation; a healed-column file that does not match → the user's escalation (the exit names all six) | a scratch patch of one line because the question is what part 3 changes at today's head, not at AD's `BASE`; considered re-running AD's `run.sh q1`, which pins `BASE` e1450ff and measures `read_healed` (it moves vertices), so it neither re-measures the base nor counts what `read` will read | `agent_docs/roadmap.md` (Facts) | the scoreboard print, the failing-test list and the flip trace, on the issue | none |
| [#2053] | ADR-0045 `accepted`, from the baseline's numbers and failing-test list | forced (the roadmap's row AE: part 3 under its own ADR-0045, the user 2026-11-13; ADR-0011: a changed assertion needs an ADR); `dev_docs/adr/` symlink and `zensical.toml` nav line (`workflow.md`, Docs: Site root) | `agent_docs/adr/0045-read-measures-gaps.md`, `dev_docs/adr/0045-read-measures-gaps.md` (symlink), `zensical.toml` | `scripts/check.sh` (the site build, `--strict`) | [#2052] |
| [#2054] | [SPEC] Amend E3-06 (the gap rule: `read` refuses on no gap size, the tolerance is the flag threshold, a fitted loop's closure widens the edge where it fails to close; the `PcurveFit`, `LoopNotClosed` and `Brep(ToleranceAboveCeiling)` rows say what still refuses), E4-05 (the `mesh-surf gap` error: a face whose largest edge or vertex tolerance exceeds `chord`, its detail), E1-06 (a caller-recorded widening: `build()` keeps it, `widened()` lists it, and the trims' `ParamTol` derive from it) and E3-10 (`read` and `read_healed` differ by sewing and vertex moves only, no longer by a ceiling: `:20-21`, `:34`, `:80`, `:133`); the user approves on the issue | one issue for four amendments because they state one rule and ADR-0012 asks one approval of it; considered one spec item per spec, four approvals of one decision | `agent_docs/specs/E3-06-step-reader.md`, `agent_docs/specs/E4-05-surface-mesher.md`, `agent_docs/specs/E1-06-onbrep-port.md`, `agent_docs/specs/E3-10-brep-healing.md` (docs only) | the user's approval on the issue | [#2053] |
| [#2055] | O1 and O2 acceptance tests, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-step/tests/gap.rs`, `crates/rumi-mesh-surf/tests/gap.rs` (new, `// oracle:` line) | `gap_fixture_reads_with_its_gap_reported`, `a_face_over_the_chord_is_refused_and_meshes_under_a_wider_one`, `#[ignore = "#<this issue>: ..."]` | [#2054] |
| [#1891] reuse | `read`'s edge and builder ceilings lift: `read_with` builds both routes `with_ceiling(DistTol::new(Length::new(f64::MAX)))`, as `read_healed` does today (`topology.rs:294-296`; `BrepBuilder::ceiling()` defaults to `IMPORT_BOOLEAN`, so passing none would tighten it), so `PcurveFit`'s surface-gap test and `ToleranceAboveCeiling` stop firing (`Trim.ceiling` follows `b.ceiling()`, `pcurve.rs` unedited); `solid()` takes `bounded` alone, no `(ceiling, bounded)` tuple; `closure_limit()` reads `bounded`, not `b.ceiling()`, so the fitted-loop `LoopNotClosed` and `unclosable_periodic_loop_is_loop_not_closed` (`topology.rs:4091-4114`) stand until M2; the M1 tests ADR-0045 lists change as it says (`gap.rs`'s two refusal tests replaced by O1's and `gap_widening_covers_the_moved_distance`, `off_surface_edges_widen_within_the_uncertainty` reads the edited file and reports the edge past 1e-3 mm, `scores_a_tier_of_fixtures` expects `gap.step` `Matched`, `report.rs:101-105`, the topology ceiling unit tests); unskip O1; `Error`'s docs (`crates/rumi-step/src/lib.rs`, `PcurveFit` and `Brep`: "needs healing"), `fixtures/README.md`'s `gap.step` row and `crates/rumi-step/README.md` say `read` reads it | the ceiling lifted at `read_with` because `PcurveFit` and `ToleranceAboveCeiling` both compare against the one ceiling it sets (Constraints), and the loop limit held at `bounded` because a loop that no longer refuses reaches `build()`'s debug checker, which panics until M2's widening (critic finding 1); considered lifting all three at once, which leaves the debug gate red from this commit to M2's | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/lib.rs` (docs); docs `crates/rumi-step/README.md`, `fixtures/README.md`; tests `crates/rumi-step/tests/gap.rs`, `tests/corpus.rs`, `tests/report.rs` | O1 unskipped; ADR-0045's M1 tests | [#2054], [#2055] |
| [#2056] | Chord gate: before triangulating, `mesh` refuses a face whose largest edge or vertex tolerance exceeds `params.chord`, `Failed { what: "mesh-surf gap", detail }` naming the face, the entity, its tolerance, the chord it would need and `read_healed`; unskip O2; record `gap.step`'s outcome at `Params::default()` on the issue; `crates/rumi-mesh-surf/README.md` gains the error | at `mesh`'s entry because the gate is per face and must fire before any sample, so no partial mesh exists; considered checking inside `face::triangulate` at the pull-back test (`face.rs:168-180`), which reads edge tolerances only and fires after sampling | `crates/rumi-mesh-surf/src/lib.rs`, `crates/rumi-mesh-surf/README.md` | O2 unskipped; `cargo test -p rumi-mesh-surf -p rumi-mesh-tet` green (stop: an existing test refused by the gate → CR) | [#2054], [#1891] |
| [#2090] | CR [#2087]: the `mesh-surf gap` refusal names the largest tolerance over the chord across all faces, and its advised chord is never printed below that tolerance | the largest across the solid because advice from the first face sends the caller to a chord a later face refuses (CR [#2087]'s `ftc_06` trace); printed without rounding down because `{:.1e}` advises a chord the gate refuses again; considered keeping the first entity and only fixing the rounding, which still loops through faces | `crates/rumi-mesh-surf/src/lib.rs`; test `crates/rumi-mesh-surf/tests/gap.rs` (new test) | `meshing_at_the_advised_chord_passes_the_gap_gate` | none |
| [#2091] | Review M1 finding 4 (pulled in): the gate checks the vertices of every trim, edgeless ones included | each trim's `vertices` because a singular trim has no edge to reach its apex through; considered walking the solid's vertex list, which would also check vertices the faces do not use | `crates/rumi-mesh-surf/src/lib.rs` (and its tests or `tests/gap.rs`) | `a_widened_apex_vertex_is_refused` | [#2090] |
| [#2094] | CR [#2089]: the docs and comments that still say `read` refuses gaps or that `bounded` is a ceiling say what the code does | comments only, one item, because all seven lines describe one change ([#1891]); considered folding them into [#2093], which would mix a behaviour fix with docs in other crates | `crates/rumi-step/tests/gap.rs`, `crates/rumi-step/tests/report.rs`, `crates/rumi-step/src/topology.rs` (docs), `crates/rumi-mesh-tet/tests/surface/mod.rs`, `fixtures/step/gap.py` (docstring) | none (comments); `gap.py` regenerates the same bytes | none |
| [#2097] | CR [#2096]: the two comments CR [#2089] missed (`topology.rs:6643-6645`, `tests/heal.rs:172`) say `bounded` is the loop-closure limit and `IMPORT_COOKE` is `read`'s tolerance | comments only, its own item, because [#2094] is committed and pushed; considered amending [#2094], which rewrites a pushed commit | `crates/rumi-step/src/topology.rs` (a test comment), `crates/rumi-step/tests/heal.rs` (a comment) | none (comments) | none |
| [#2098] | Review M1 round 2 findings 2-5 (pulled in): a unit test pins the largest-across-faces rule, the advice rounds up to two digits, `tests/gap.rs`'s `oracle:` line names `beyond.py`, and edged trims also check `edge.vertices` | one item for four findings because all four are in the gap gate's two files and each is a few lines, which keeps the row well under its 24-item kill; considered four items, four commits to the same function | `crates/rumi-mesh-surf/src/lib.rs`, `crates/rumi-mesh-surf/tests/gap.rs` (`oracle:` line) | `the_refusal_names_the_largest_tolerance_across_faces`, `the_advised_chord_rounds_up_to_two_digits` (unit) | none |
| [#2100] | Review M1 round 3 finding 1 (pulled in): the gap gate's advice keeps an exact two-digit tolerance as itself | `{tol:.1e}` first, kept when it parses to at least `tol`, `ceil` only when it does not, because `ceil` on `tol / m` lifts 55 of 900 exact two-digit values by float error; considered an epsilon before `ceil`, an inline tolerance the repo forbids | `crates/rumi-mesh-surf/src/lib.rs` | `an_exact_two_digit_tolerance_is_advised_as_itself` (unit) | none |

### M2: the flipped `ORIENTED_EDGE` is refused, and a fitted loop's closure widens ✅ done 2026-11-17 GitHub: `P2051 M2: Loop closure widens`

Demo: `cargo test -p rumi-step --test gap a_flipped -- --nocapture` and `cargo test -p rumi-mesh-surf --test gap a_flipped -- --nocapture`
print `read`'s typed refusal of the flipped copy, naming edge `#80` used twice the same way, with no panic (CR [#2106], [#2111]);
`cargo test -p rumi-step unclosable_periodic_loop` reads the unclosable loop with its edge widened. Proves: O3.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2057] | O3 acceptance test, skipped: it reads the committed `fixtures/step/nist/nist_ftc_11_asme1_rb.stp` and applies AD's `seed.py` edit in the test (`#81=ORIENTED_EDGE('',*,*,#80,.F.);` to `.T.`), asserting the old text occurs once before the replace | the scripted edit in the test because the repo already makes faulted copies that way (`topology.rs:6670-6672`, a guarded `text.replace`, [#1621]) and it is AD's own edit, with no second copy of a NIST file to keep; considered `fixtures/step/flip.py` writing a committed `flip.step`, a generator, a 6-face copy and a SHA row for one string edit | `crates/rumi-step/tests/gap.rs`, `crates/rumi-mesh-surf/tests/gap.rs` (CR [#2105]: the refusal half) | `a_flipped_oriented_edge_is_flagged_by_its_loop_closure`, `a_flipped_oriented_edge_is_refused_by_the_gap_gate` (CR [#2105]), `#[ignore = "#<this issue>: ..."]` | [#2056] |
| [#2058] | Recorded widening in the builder: `BrepBuilder::widen_edge(edge, to)` raises an edge's tolerance, `build()` keeps it (above the floor, under the builder's ceiling, else `ToleranceAboveCeiling`), the trims' `ParamTol` derive from it as from any edge tolerance, and `widened()` lists it beside the geometric widenings; `crates/rumi-brep/README.md` names it | an edge because `ParamTol` derives from the edge tolerance (`builder.rs:847-871`), so the checker's `LoopClosure` (`rumi-validate`'s `brep/trims.rs:41-66`) is covered with no `ParamTol` plumbing, and the chord gate reads edges; considered a vertex tolerance, which drives `ParamTol` only on singular trims and which `widened()`, recomputing from geometry, would not list (critic findings 2 and 10) | `crates/rumi-brep/src/builder.rs`, `crates/rumi-brep/README.md` | `a_recorded_widening_is_listed_and_covers_the_loop` (unit, a hand-built loop closing 1 mm apart); stop: the checker still refuses → CR (this row changes no checker) | [#2054], [#2057] |
| [#2118] | CR [#2114]: ADR-0045's second amendment: the same-sense edge-use refusal comes after the faces are built and before `build()`, and `unclosable_periodic_loop_is_loop_not_closed` expects `Genus` (face built, edge widened, no panic) | after the faces because a face's own typed error (`Unsupported`, `LoopNotClosed`) must come first, or five existing tests the ADR does not list change; `Genus` because that test's fixture is not a closed shell (V=4, E=3, F=3); considered keeping the ADR as written, which changes those five tests and needs a closed-shell fixture for the unclosable test, the user's `accept` on [#2115] chose this | `agent_docs/adr/0045-read-measures-gaps.md` | `scripts/check.sh` (the site build, `--strict`) | none |
| [#2059] | Loop-closure widening in the reader, and the edge-use refusal (re-scoped by CR [#2106], the user on [#2111]: option (c)): where a fitted periodic loop's closure in `periodic_trims` exceeds `closure_limit()`, the reader records the closure distance on the edge where the loop fails to close (`widen_edge`) instead of `LoopNotClosed`; where `edge_use_repair` finds an edge used the same way twice and reverses no loop, the reader returns a typed `Error` naming that edge after the faces are built and before `build()` (CR [#2114]), instead of leaving the shell to `build()` (spec E3-06, "Edge-use repair": "Anything else stays a typed error"); `unclosable_periodic_loop_is_loop_not_closed` changes as ADR-0045 lists it (the edge widened, no panic, `Genus`: CR [#2114]); `crates/rumi-step/README.md:103` stops naming `LoopNotClosed` as the main remaining failure; O3's two tests rewritten to expect the refusal (ADR-0045's amendment) and unskipped | the refusal in `edge_use_repair` because it already finds the same-sense edge before any face is built, and the debug checker's panic is the only refusal today, so release reads an invalid B-rep; an existing `Error` variant naming the `EDGE_CURVE` (`BadParameter`) unless none fits, because a new variant is a public API change; considered option (a), a debug-only typed error or a checker skip, which the user rejected on [#2111]. The widening at the refusal it replaces because that is where the closure is measured, in the unwrapped parameters where the two-turn gap shows (Constraints) | `crates/rumi-step/src/topology.rs`; docs `crates/rumi-step/README.md`; tests `crates/rumi-step/tests/gap.rs`, `crates/rumi-mesh-surf/tests/gap.rs` (CR [#2105]) | O3's two tests, rewritten, unskipped and green in the debug build; `cargo test -p rumi-step -p rumi-brep` green, the debug build included; stop: a committed fixture or existing test that reads today is refused by the edge-use error → CR | [#2058], [#2118] |
| [#2143] | CR [#2123]: `periodic_trims` measures every gap in a fitted periodic loop (each trim's end to the next trim's start, the last back to the first included) and widens the edge at the largest one over `closure_limit()` | every gap because `chain` hints each pcurve from the previous end, so the last-to-first gap [#2059] measures is 0 by construction and a mid-loop discontinuity reaches the debug checker unwidened (CR [#2123]'s variant 3); the edge of the trim whose end fails to meet the next because its `ParamTol` is the one the checker reads at that joint; considered (b), [#2093] on the open-shell fixture with no `widened` entry, and (c), a supplied STEP, which the user's `accept` on [#2124] passed over | `crates/rumi-step/src/topology.rs` | `a_mid_loop_discontinuity_widens_its_edge` (unit, debug build); stop: the derived trim `ParamTol` does not cover the gap → CR (`rumi-brep`'s derivation is outside Files) | [#2059] |
| [#2093] | CR [#2088], moved by CR [#2095]: `read_healed`'s fitted-loop closure limit is unbounded again (spec E3-10:80) through the loop-closure widening; re-scoped by CR [#2106] ([#2111]) and CR [#2114] ([#2115]): a closed-shell fixture with a periodic loop that cannot close, built in the test, read by `read_healed` returns one solid with its edge widened and no debug-checker panic, and the flipped copy is refused by `read_healed` with [#2059]'s edge-use error | after [#2059] because, without a widening, an unbounded limit trades `LoopNotClosed` for the debug checker's loop-closure panic (CR [#2095]'s trace); the unclosable-loop fixture because the flipped copy now stops at the edge-use refusal before any loop closes; considered a release-only test, which ships a loop open by two turns with no warning | `crates/rumi-step/src/topology.rs` | `read_healed_keeps_an_unbounded_loop_closure` (unit, debug build) | [#2059], [#2143] |
| [#2151] | CRs [#2146] and [#2149] (review M2 round 1 findings 1 and 4): `Error::LoopNotClosed`'s docs name only the circle-cursor path, and `BadParameter`'s add the same-sense edge use; `solid()` drops its second sort of `widened()` | one item for two CRs because both are a few lines in `rumi-step` and change no behaviour; the sort goes because `widened()` sorts with the same comparator since [#2058]; considered two items, two commits for a doc edit and one line | `crates/rumi-step/src/lib.rs` (docs), `crates/rumi-step/src/topology.rs` | `solid_lists_widenings_largest_first` (unit; passes before and after: the sort was a no-op) | none |
| [#2158] | CR [#2147] (review M2 round 1 finding 2), \[SPEC\]: E3-06's fitted-closure paragraph says every joint of a fitted periodic loop is measured and the largest gap's edge widens, its example the mid-loop or unclosable loop, not the flipped copy; "Edge-use repair" and the `BadParameter` row add the same-sense edge-use refusal, after the faces and before `build()`; the user approves on the issue | one item because the four lines state M2's one rule and ADR-0012 asks one approval; considered folding it into [#2159], which mixes an approved spec with the roadmap | `agent_docs/specs/E3-06-step-reader.md` (docs only) | the user's approval on the issue | none |
| [#2159] | CR [#2148] (review M2 round 1 finding 3): row AE's exit says the flipped `ORIENTED_EDGE` is refused with a typed error naming edge `#80`, no panic in the debug gate, citing [#2111] | its own item because the roadmap and the spec have different approvals; considered leaving it to `/roadmap` at the row's end, which leaves the exit contradicting the tests until then | `agent_docs/roadmap.md` (row AE's exit) | none (docs; the M2 tests assert the refusal) | none |
| [#2164] | Review M2 round 2 finding 3 (backlog, pulled in): `Error::LoopNotClosed`'s doc names the periodic faces its branch handles (cylinder, cone, sphere or torus), not only cylinders and spheres | pulled in because it is one doc line in a file M2 already changed; considered leaving it backlog, which leaves the doc short of the branch at `topology.rs:2878-2883` | `crates/rumi-step/src/lib.rs` (docs) | none (a doc line; rustdoc `-D warnings` in the gate) | none |
| [#2166] | CR [#2161] (review M2 round 2 finding 1), [SPEC], with backlog [#2163] (finding 4) pulled in: E3-06's Degenerate cases line names the circle-cursor loop a whole turn short as the `LoopNotClosed` case and says a fitted loop's unmet joint widens as step 4 does; `read`'s list of what still refuses adds the same-sense edge use (`BadParameter`) | one item because both are lines of one approved spec the user approves in one comment; considered a second spec item for [#2163], which asks the user twice for one amendment | `agent_docs/specs/E3-06-step-reader.md` (docs only) | the user's approval comment on [#2166] | none |

### M3: the corpus rate is `read`'s, with the gap report beside it ✅ done 2026-11-17 GitHub: `P2051 M3: Scoreboard`

Demo: Facts' `--release` command on the 33 fetched files prints the rate (at least 29 of 32 matched by `read`), each
matched file's largest widening and `over MESH_CHORD: <k> of 2051` beside it, and no healed column. Proves: O4.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2060] | Scoreboard columns: the healed column and its `read_healed` pass retire (`read` reads those files); the print gives each matched file's largest widening (edge or vertex) and the count over `MESH_CHORD` beside the rate; the JSON gains the largest widening | in `scoreboard()` and `score_tier` because they already print `Widening::line` and score each file once; considered a separate report test, a second pass over the fetched tier | `crates/rumi-step/tests/corpus.rs` | `the_print_line_names_the_count_over_the_chord` (new, on hand-built entries) | [#2059] |
| [#2061] | End-of-row run: Facts' command at the plan's head on the 33 fetched files; the numbers, the date, machine, head and Gmsh version in the roadmap's Facts; stop: under 29 of 32 → the AE / R5 kill escalation | forced (the roadmap's row AE exit: the scoreboard re-run at the row's end stands in Facts) | `agent_docs/roadmap.md` (Facts) | the scoreboard print on the issue | [#2060] |
| [#2170] | CR [#2168] (review M3 round 1 finding 1), with backlog [#2169] (finding 2) pulled in: `corpus.rs`'s `Entry.widening` and `widening_of` comments say edges and vertices, and row AE's Facts row says its widened count includes vertices | one item for both because they describe the same count change ([#2060]) in two files; comments and a docs line only, because the count is right and only its description is stale; considered leaving the Facts row as is, which reads FTC 11's 24 to 44 as a growth | `crates/rumi-step/tests/corpus.rs`, `agent_docs/roadmap.md` | none (comments and docs; `corpus` stays green) | |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| `ftc_11_ap242-e2` does not match under `read` (it matched only with 20 vertices moved) | 29 of 32 with no margin; one more loss fails R5's bar | the baseline item measures it at the base; under 29 is the AE / R5 kill escalation before any code |
| Lifting the ceiling changes a file matched today | a wrong mapping now reads with a wide edge | the baseline item compares every matched file; a mismatch is the kill escalation (AE / R5) |
| The flipped copy's 201 mm is not where the hypothesis puts it | M2's item widens the wrong thing | the baseline item traces it before ADR-0045 and the spec fix the rule; a different cause is a CR on M2's item |
| The chord gate refuses an existing `rumi-mesh-surf` or `rumi-mesh-tet` test at the default chord | gate red | M1's gate item runs both crates' tests; a refusal is a CR, never a widened chord |
| The user's `tests-changed-approved` label comes late | M1's read-path item cannot commit green | the orchestrator asks for it when ADR-0045 lands, before the item is dispatched |
| The row passes 24 items (four times its six) | the AE / R5 kill | planned at 11 |

## Change log

- 2026-11-14 headless: plan drafted from row AE, its row notes, ADR-0041, ADR-0042's Verdict and the code at `de67675` (row: Choose, add or reorder rows).
- 2026-11-14 headless: critic (fable) applied: finding 1, M1 keeps the fitted-loop limit at `bounded` and M2 replaces the refusal, so the debug gate stays green between them; finding 2 and 10, the loop closure widens an edge through a new recorded `widen_edge`, which drives `ParamTol` and is listed by `widened()`, not a vertex; finding 3, the ceiling is lifted with `with_ceiling(f64::MAX)`, not left unset; finding 4, the baseline also measures the chord gate on the committed fixtures the mesher tests read; finding 5, O4 names the six files and a healed-column miss is the user's escalation; finding 6, O5's demo names the approval comment; finding 7, the read-path item lists its tests, `lib.rs`'s docs and `fixtures/README.md`; finding 8, E3-10 joins the spec item; finding 9, the builder change is its own item with `crates/rumi-brep/README.md`; finding 11, the flipped copy is made by a guarded replace in the test, not a committed `flip.py` (row: Choose, add or reorder rows).
- 2026-11-14 headless: the row's exit names "the two immutable tests"; the code has at least seven assertions on the read route's gap refusals (Constraints). ADR-0045 lists every one the baseline finds, and the user's one `tests-changed-approved` label on the PR approves them; the count is the user's to see on the ADR, not a scope change (row: Choose, add or reorder rows).
- 2026-11-14 headless: [#1804] bucketed related, not absorbed as the row notes suggest: no reproducer is committed and its inputs are not this row's fixtures (row: Choose, add or reorder rows).
- 2026-11-14 headless: approved as revised, 11 items in 3 milestones, the acceptance tests and oracles O1 to O5 as tabled; no contested Approach cell (every critic alternative was applied or ruled out by its cell's reason) (row: Choose, add or reorder rows).
- 2026-11-14 [#2076] (user): approve
- 2026-11-14 headless: review M1 round 1 (3 blocking): CRs [#2087], [#2088] and [#2089] accepted, because each keeps every invariant and the plan's scope. [#2088] is fixed in code, so spec E3-10 stays as approved. Items [#2090], [#2093] and [#2094] added (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-14 headless: backlog [#2091] into M1 (row: milestone acceptance within the plan); [#2092] stays backlog, its fix named for M2's [#2059].
- 2026-11-14 headless: CR [#2095] ([#2093]'s worker) accepted, option (b): [#2093] moves to M2 after [#2059], because an unbounded limit with no widening panics the debug checker; [#2094] no longer waits on it (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-14 headless: review M1 round 2 (2 blocking): CR [#2096] accepted, with item [#2097] (row: Split, CR triage, commit order, wave dispatch). Carried CR [#2088] is marked `open`, because its fix [#2093] is in M2 by CR [#2095]. That is a dispute the user owns, escalated as `CR #2088: still open after its fix`.
- 2026-11-14 headless: backlog [#2098] (round 2, findings 2-5) into M1 (row: milestone acceptance within the plan).
- 2026-11-14 [#2099] (user): reject
- 2026-11-14 headless: [#2099]'s `reject` applied to CR [#2088] as a dispute answer: relabelled `cr:rejected`, so review rounds carry it as rejected; [#2093] stays in M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-14 headless: review M1 round 3 (0 blocking); backlog [#2100] (finding 1) into M1 (row: milestone acceptance within the plan).
- 2026-11-14 headless: review M1 round 4: 0 blocking, nothing pulled in; carried CRs [#2087], [#2089], [#2095] and [#2096] resolved, [#2088] holds as rejected ([#2099]). M1 ticked; its demo is escalated, because O5's oracle is `user` (row: milestone acceptance within the plan).
- 2026-11-15 [#2101] (user): go
- 2026-11-15 headless: CR [#2105] ([#2057]'s worker) accepted. O3's `mesh-surf gap` assertion moves to `crates/rumi-mesh-surf/tests/gap.rs`, because `rumi-step` has no `rumi-mesh-surf` dependency and adding one would create a dev-dependency cycle against the layering. [#2057] and [#2059] gain that file, and no item is added (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-15 [#2107] (user): accept
- 2026-11-15 [#2111] (user): reject
- 2026-11-15 headless: CR [#2106] decided through [#2111], the later of its two escalations ([#2111] was opened after [#2107]'s `accept` was logged and restated (a) as a checker skip): `reject`, its recommended choice, option (c). CR [#2106] labelled `cr:rejected`; ADR-0045 amended (a same-sense edge use the repair leaves is refused with a typed error, the two O3 tests listed); O3, M2's demo, [#2059] and [#2093] re-scoped; no item added; [#2059] unblocked (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-16 [#2115] (user): accept
- 2026-11-16 headless: CR [#2114] accepted through [#2115]: item [#2118] amends ADR-0045 (the edge-use refusal after the faces, before `build()`; `unclosable_periodic_loop_is_loop_not_closed` expects `Genus`), [#2059] runs after it, and [#2093]'s test takes a closed-shell fixture; the worker's stale-doc note (`crates/rumi-step/README.md:103`) joins [#2059]'s Files, because that item changes what the line describes (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-16 [#2124] (user): accept
- 2026-11-16 headless: CR [#2123] accepted through [#2124]: item [#2143] widens a fitted periodic loop's largest gap, mid-loop included; [#2093] runs after it with CR [#2123]'s variant 3 as its closed-shell fixture (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-16 headless: review M2 round 1 (4 blocking): CRs [#2146] and [#2149] accepted, because each keeps every invariant and the plan's scope, with item [#2151]; CRs [#2147] (spec E3-06, Core) and [#2148] (row AE's exit, deviating from the roadmap) escalated to the user; finding 5 stays backlog [#2150], its gain unclear (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-17 [#2152] (user): accept
- 2026-11-17 [#2153] (user): accept
- 2026-11-17 headless: CRs [#2147] and [#2148] accepted through [#2152] and [#2153]: items [#2158] (spec E3-06, the user approves on the issue) and [#2159] (row AE's exit) in M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-17 [#2160] (user): approve
- 2026-11-17 headless: review M2 round 2 (1 blocking): CR [#2161] (spec E3-06's Degenerate cases line, an approved spec: Core) is escalated to the user. Finding 3 is backlog [#2164], pulled into M2; findings 2 and 4 stay backlog [#2162] (a roadmap decision condition) and [#2163] (spec E3-06, which can join [#2161]'s amendment) (row: Split, CR triage, commit order, wave dispatch; milestone acceptance within the plan).
- 2026-11-17 [#2165] (user): accept
- 2026-11-17 headless: CR [#2161] accepted through [#2165]: item [#2166] (spec E3-06, the user approves on the issue); backlog [#2163] into M2 with it, because it amends the same spec lines the user approves at once (row: Split, CR triage, commit order, wave dispatch; milestone acceptance within the plan).
- 2026-11-17 [#2167] (user): approve
- 2026-11-17 headless: review M2 round 3: 0 blocking, nothing pulled in; every carried CR resolved, and [#2106] (rejected) holds. M2 accepted: O3's oracles are `fixture` and `property`, both machine, and M2 exercised no `proposed` ADR (row: milestone acceptance within the plan).
- 2026-11-17 headless: review M3 round 1 (1 blocking): CR [#2168] accepted, because it keeps every invariant and the plan's scope (test comments, not Core); backlog [#2169] (finding 2, row AE's Facts line, a file M3 already changed) pulled in with it as item [#2170] (row: Split, CR triage, commit order, wave dispatch; milestone acceptance within the plan).
- 2026-11-17 headless: review M3 round 2: 0 blocking, nothing pulled in; carried CR [#2168] resolved by [#2170]. M3 accepted: O4's oracle is `reference` (OCCT through Gmsh), a machine oracle, and M3 exercised no `proposed` ADR (row: milestone acceptance within the plan).
- 2026-11-17 headless: plan end. Caught up with `main` (`catchup.sh`: `roadmap`, resolved by rule). `CLAUDE.md` commands re-verified: every script and path it names exists (`scripts/setup.sh`, `check.sh` with `--fast`/`--full`, `push.sh`, `docs-only.sh`, `workflow.env`'s `DOCS_RE`, `tools/oracle-gmsh/.venv/bin/gmsh`, `tools/oracle-onshape/mass.py`, `docs/agent-guide.md`), `rumi tools` lists the tools, and `rumi-mcp` builds the `rumi-mcp-mesh`, `-thermal` and `-structural` binaries. Status done; roadmap row AE marked `done 2026-11-17`.
- 2026-11-17 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#1353]: https://github.com/ELEOptics/rumi/issues/1353
[#1354]: https://github.com/ELEOptics/rumi/issues/1354
[#1355]: https://github.com/ELEOptics/rumi/issues/1355
[#1356]: https://github.com/ELEOptics/rumi/issues/1356
[#1621]: https://github.com/ELEOptics/rumi/issues/1621
[#1728]: https://github.com/ELEOptics/rumi/issues/1728
[#1749]: https://github.com/ELEOptics/rumi/issues/1749
[#1772]: https://github.com/ELEOptics/rumi/issues/1772
[#1804]: https://github.com/ELEOptics/rumi/issues/1804
[#1891]: https://github.com/ELEOptics/rumi/issues/1891
[#1994]: https://github.com/ELEOptics/rumi/issues/1994
[#2000]: https://github.com/ELEOptics/rumi/issues/2000
[#2051]: https://github.com/ELEOptics/rumi/issues/2051
[#2052]: https://github.com/ELEOptics/rumi/issues/2052
[#2053]: https://github.com/ELEOptics/rumi/issues/2053
[#2054]: https://github.com/ELEOptics/rumi/issues/2054
[#2055]: https://github.com/ELEOptics/rumi/issues/2055
[#2056]: https://github.com/ELEOptics/rumi/issues/2056
[#2057]: https://github.com/ELEOptics/rumi/issues/2057
[#2058]: https://github.com/ELEOptics/rumi/issues/2058
[#2059]: https://github.com/ELEOptics/rumi/issues/2059
[#2060]: https://github.com/ELEOptics/rumi/issues/2060
[#2061]: https://github.com/ELEOptics/rumi/issues/2061
[#2062]: https://github.com/ELEOptics/rumi/issues/2062
[#2076]: https://github.com/ELEOptics/rumi/issues/2076
[#2087]: https://github.com/ELEOptics/rumi/issues/2087
[#2088]: https://github.com/ELEOptics/rumi/issues/2088
[#2089]: https://github.com/ELEOptics/rumi/issues/2089
[#2090]: https://github.com/ELEOptics/rumi/issues/2090
[#2091]: https://github.com/ELEOptics/rumi/issues/2091
[#2092]: https://github.com/ELEOptics/rumi/issues/2092
[#2093]: https://github.com/ELEOptics/rumi/issues/2093
[#2094]: https://github.com/ELEOptics/rumi/issues/2094
[#2095]: https://github.com/ELEOptics/rumi/issues/2095
[#2096]: https://github.com/ELEOptics/rumi/issues/2096
[#2097]: https://github.com/ELEOptics/rumi/issues/2097
[#2098]: https://github.com/ELEOptics/rumi/issues/2098
[#2099]: https://github.com/ELEOptics/rumi/issues/2099
[#2100]: https://github.com/ELEOptics/rumi/issues/2100
[#2101]: https://github.com/ELEOptics/rumi/issues/2101
[#2105]: https://github.com/ELEOptics/rumi/issues/2105
[#2106]: https://github.com/ELEOptics/rumi/issues/2106
[#2107]: https://github.com/ELEOptics/rumi/issues/2107
[#2111]: https://github.com/ELEOptics/rumi/issues/2111
[#2114]: https://github.com/ELEOptics/rumi/issues/2114
[#2115]: https://github.com/ELEOptics/rumi/issues/2115
[#2118]: https://github.com/ELEOptics/rumi/issues/2118
[#2123]: https://github.com/ELEOptics/rumi/issues/2123
[#2124]: https://github.com/ELEOptics/rumi/issues/2124
[#2143]: https://github.com/ELEOptics/rumi/issues/2143
[#2146]: https://github.com/ELEOptics/rumi/issues/2146
[#2147]: https://github.com/ELEOptics/rumi/issues/2147
[#2148]: https://github.com/ELEOptics/rumi/issues/2148
[#2149]: https://github.com/ELEOptics/rumi/issues/2149
[#2150]: https://github.com/ELEOptics/rumi/issues/2150
[#2151]: https://github.com/ELEOptics/rumi/issues/2151
[#2152]: https://github.com/ELEOptics/rumi/issues/2152
[#2153]: https://github.com/ELEOptics/rumi/issues/2153
[#2158]: https://github.com/ELEOptics/rumi/issues/2158
[#2159]: https://github.com/ELEOptics/rumi/issues/2159
[#2160]: https://github.com/ELEOptics/rumi/issues/2160
[#2161]: https://github.com/ELEOptics/rumi/issues/2161
[#2162]: https://github.com/ELEOptics/rumi/issues/2162
[#2163]: https://github.com/ELEOptics/rumi/issues/2163
[#2164]: https://github.com/ELEOptics/rumi/issues/2164
[#2165]: https://github.com/ELEOptics/rumi/issues/2165
[#2166]: https://github.com/ELEOptics/rumi/issues/2166
[#2167]: https://github.com/ELEOptics/rumi/issues/2167
[#875]: https://github.com/ELEOptics/rumi/issues/875
[#884]: https://github.com/ELEOptics/rumi/issues/884
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#988]: https://github.com/ELEOptics/rumi/issues/988
[#2168]: https://github.com/ELEOptics/rumi/issues/2168
[#2169]: https://github.com/ELEOptics/rumi/issues/2169
[#2170]: https://github.com/ELEOptics/rumi/issues/2170
