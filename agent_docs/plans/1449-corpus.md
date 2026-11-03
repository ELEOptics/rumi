# Plan [#1449]: Corpus

Status: done 2026-11-02
Branch: `plan/1449-corpus` PR: see plan issue [#1449] Depends on: none Roadmap: `agent_docs/roadmap.md`, row X

## Problem

R5's E3 exit asks the in-house STEP reader to match OCCT "on the fixtures and 90% of the corpus", and there is
no corpus: only the fixtures in `fixtures/step/`. Row X builds one (E0-05's policy ADR, E1-08's fetch, E3-08's
corpus half) and measures `rumi_step::read` on it against `rumi_mesh_gmsh::step_import`. Plan [#1359] stopped at
its premise check (torus and rational B-splines, [#1363]); row Y (PR [#1379]) read both. This re-plan's premise
check fired the kill row again (29 of 33 NIST files refused, Ground truth), and the user answered `merge` on
[#1450]: the committed tier and the scoreboard, plus the reader fixes for the two largest refusal classes, inch and
degree units (8 + 1 files) and the solids the reader finds no product for (7 files).

## Ground truth

- **No corpus yet.** `fixtures/` is 2.4 MB (`du -sk`: 2416 KiB), so the committed tier has about 2.5 MB under
  E0-05's 5 MB. `agent_docs/testing/README.md` ("Corpus policy", lines 46-57) still names `fixtures/corpus.toml`,
  a nightly `corpus.yml` and a 20-model PR smoke run; CI is off (`CLAUDE.md`), so those lines are stale.

- **The oracle exists.** `rumi_mesh_gmsh::step_import(step, runs_root)` (`crates/rumi-mesh-gmsh/src/step_import.rs:170`)
  writes a `rumi-jobs` run whose `summary.json` and `mass.json` are the fixtures' `<stem>.oracle.json` and
  `<stem>.mass.json`, copied in by hand: there is no recorder, and the `rumi` CLI does not expose `step_import`.
  An OCCT refusal is `Error::GmshFailed`.

- **The comparison exists.** `crates/rumi-step/tests/fixtures.rs` reads `<stem>.oracle.json` from a hard-coded
  `fixtures/step` (`fn fixtures`, line 42), matches solids greedily on face and edge counts and bbox at
  `ORACLE_BBOX` (`planar_fixtures_match_the_oracle`), and area and volume at `MASS_OCCT_REL` or
  `MASS_OCCT_BSPLINE_REL` (`mass_of`, `has_bspline`, `mass_within`, lines 240-298). `rumi-step` has no dependency on
  `rumi-mesh-gmsh`: it reads the records as JSON.

- **NIST MBE PMI test cases.** `NIST-PMI-STEP-Files.zip` (https://www.nist.gov/document/nist-pmi-step-files),
  re-downloaded 2026-10-30: 13,976,599 bytes, sha256 `8fa78429e6d8d9b0d7681d223b6aa9ec98c3772185c55b1a0e3679b21c181911`
  (as plan [#1359] recorded), 33 STEP files: 11 parts geometry-only (`AP203 geometry only/`, 4.43 MB, 7.6 KB to
  1.15 MB), 5 AP203 with PMI (9.0 MB), 17 AP242 (40.8 MB). Terms "can be used without any restrictions"; every
  `FILE_NAME` has an empty `originating_system` (the README removes the CAD names). Geometry-only without CTC 2 rc
  (1.15 MB), CTC 4 rd (0.79 MB) and FTC 8 rc (0.45 MB): 8 files, 2,034,597 bytes, which with today's fixtures is
  4.5 MB.

- **Premise check with the reader, measured by the planner** (2026-10-30, MacMini1, `main` at d6799f2, a
  throwaway binary outside the tree calling `rumi_step::read(bytes, IMPORT_BOOLEAN, BrepChecks)` once per file,
  release build). `rumi_step::read` returns a model for 4 of 33 files; 3 of them hold a solid
  (`nist_ctc_03_asme1_ap242-e2` 120 faces, `nist_ftc_09_asme1_ap242-e1` 158, `nist_stc_09_asme1_ap242-e3` 125,
  no reversed loops), the 4th (`nist_ftc_08_asme1_ap242-e1-tg`, a tessellated copy) holds none. 29 are refused:

  | Refusal (`Error` variant: what it names) | Files | Which | Cause, from the file |
  | -- | -- | -- | -- |
  | `Units`: "length unit is not SI_UNIT" | 8 | CTC 3 (rc, AP203), CTC 5 (rd, AP203, AP242), FTC 6 rd, FTC 9 rd, FTC 8 AP242-e2 | `(CONVERSION_BASED_UNIT('INCH',#m) LENGTH_UNIT() NAMED_UNIT(#d))`, `#m = LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#mm)` (CTC 3 rc `#5565`); [#882] |
  | `Unsupported`: `ADVANCED_BREP_SHAPE_REPRESENTATION`, or `PRESENTATION_LAYER_ASSIGNMENT`, with a solid's id | 7 | FTC 7 (rd, AP242), FTC 10 (rb, AP242), FTC 11 rb, CTC 4 AP242, STC 6 | diagnosed below; the name is [#902]'s |
  | `PcurveFit` (64 spans, gap 1.1e-3 to 5.4e-3 mm) | 5 | CTC 1 (rd, AP203, AP242), FTC 11 AP242, STC 10 | not diagnosed |
  | `TOROIDAL_SURFACE` `Unsupported` | 3 | FTC 8 rc, FTC 6 AP242, STC 8 | not diagnosed: a whole torus or [#1404]'s partial-turn concave face |
  | `BadParameter` `CONICAL_SURFACE` "radius is not a positive number" | 2 | CTC 4 rd, CTC 2 AP242 | `CONICAL_SURFACE('Cone', #37, 0., …)`: a cone given at its apex, radius 0 (legal in Part 42) |
  | `Nurbs(Analytic)` | 2 | CTC 2 rc ("half angle 59"), STC 7 (radius -1.1e-12 at a height) | CTC 2 rc's plane angle unit is `DEGREE` ([#882]'s angle half); STC 7's apex cone again |
  | `Unsupported` `ELLIPSE`, `CYLINDRICAL_SURFACE` | 2 | CTC 2 AP203, CTC 4 AP203 | not diagnosed |

  By part: 2 of 11 parts (CTC 3, FTC 9) and 1 of 5 STC models (STC 9) read to a solid in at least one form.
  Not measured: whether OCCT (`step_import`) reads these 33 files, the scoreboard's denominator.

- **The seven unreached solids, diagnosed by the planner** (2026-10-30, the files' instances). Two chains the
  reader does not follow:

  | Chain | Files | Example |
  | -- | -- | -- |
  | `SHAPE_REPRESENTATION_RELATIONSHIP` naming the ABSR as `rep_1` and the SDR's `SHAPE_REPRESENTATION` as `rep_2` | 6: FTC 7 (rd, AP242), FTC 10 (rb, AP242), FTC 11 rb, CTC 4 AP242 | FTC 11 rb: `#199=ADVANCED_BREP_SHAPE_REPRESENTATION('ABSR',(#189),#36)`, `#200=SHAPE_REPRESENTATION_RELATIONSHIP('SRR','None',#199,#41)`, `#43=SHAPE_DEFINITION_REPRESENTATION(#42,#41)` |
  | A `MANIFOLD_SOLID_BREP` listed directly in the SDR's plain `SHAPE_REPRESENTATION`, no ABSR | 1: STC 6 | `#5079=SHAPE_REPRESENTATION('',(#5078,#4078,…),#5)`, `#4078=MANIFOLD_SOLID_BREP('Body',#4077)`, `#5081=SHAPE_DEFINITION_REPRESENTATION(#12,#5079)` |

  `joined_representations` (`crates/rumi-step/src/topology.rs:285-307`) keeps an SRR only when `rep_2` is the
  ABSR; the SDR loop (`:148-163`) takes a `SHAPE_REPRESENTATION` only through that map. The unreached-solid check
  (`:246-273`) then names the first instance listing the solid ([#902]). Part 43 gives a
  `REPRESENTATION_RELATIONSHIP` no direction for this use: either order joins the two.

- **Units.** `length_scale` (`crates/rumi-step/src/geometry.rs:780-805`) takes the first `LENGTH_UNIT` complex in
  file order and requires an `SI_UNIT` part. A conversion-based unit and the SI unit its measure names are both
  `LENGTH_UNIT` complexes, so "first in file order" picks either, by the writer's numbering: binding the unit
  through the solid's `GLOBAL_UNIT_ASSIGNED_CONTEXT` (spec E3-06, "Units and placements", line 113) is what makes
  the inch read right, not a refinement. It already goes wrong silently: STC 9, one of the three
  files that read to a solid today, binds `#16=(CONVERSION_BASED_UNIT('INCH',#15)…)`, `#15` 25.4 of `#12`, but
  `#12=(LENGTH_UNIT()…SI_UNIT(.MILLI.,.METRE.))` comes first, so it reads at 1/25.4 (plan critic, 2026-10-30).
  FTC 9 AP242 binds `CONVERSION_BASED_UNIT('MILLIMETRE',#15)`, factor 1.0 of mm; FTC 7 rd binds an inch given as
  2.54 of a `.CENTI.` metre (`#34`) in context `#42`, beside an unused mm context `#73`, and FTC 10 rb and FTC 11 rb
  carry two mm contexts: an "every context agrees" check over the whole file would refuse FTC 7 rd, so the check
  runs over the contexts of the solid-holding representations only, which `read_with` knows only after the
  representations are found (`Geometry::new` runs at `topology.rs:136`). No angle unit is read; `semi_angle`
  (`:544`) is taken as radians. 21 of the 33 files declare `CONVERSION_BASED_UNIT('DEGREE', …)` as their plane angle
  unit, CTC 3 AP242 among the three that read today (FTC 9 AP242 and STC 9 use `SI_UNIT($,.RADIAN.)`).
  Spec E3-06 (approved, Core) says a `CONVERSION_BASED_UNIT` and degrees are `Units` (lines 115-117), so both
  fixes amend it first. The only `Units` test, `units_is_reported` (`topology.rs:3637`, micrometres), stands.

- **Tests that touch the changed paths.** `unreached_brep_with_voids_is_unsupported` (`topology.rs:2986`) puts a
  `BREP_WITH_VOIDS` in a plain `SHAPE_REPRESENTATION` no SDR names and asserts only the id (901): it stands under
  both fixes (no SDR reaches it, and the solid's own id is kept).

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The premise check is recorded | given the 33 NIST files, when read, then roadmap Facts holds the refusal counts by `Error` variant and entity (this plan's Ground truth, measured 2026-10-30) | `measurement` the NIST zip by sha256 above | the Facts paragraph (M3's last item) |
| O2 | E0-05's ADR is accepted with the source and the tiers | given the ADR drafted `proposed`, when the user decides, then it is `accepted` with its source, tiers, manifest and fetch tool | `user` | ADR status line |
| O3 | The committed tier is scored against OCCT in `scripts/check.sh` | given `fixtures/step/nist/` with `step_import` records, when `cargo test -p rumi-step --test corpus`, then every model OCCT reads is matched (face and edge counts, bbox, area, volume at E3-08's constants) or refused with a typed `Error`, none reads and mismatches, and one scoreboard JSON counts OCCT-refused, matched, and refused by variant and entity, also per originating system | `reference` OCCT through `step_import` (recorded) | `crates/rumi-step/tests/corpus.rs::committed_tier_scores` |
| O4 | Inch and degree units and the two unreached-solid chains read | given the scored tier, when the scoreboard runs, then no model is refused with `Error::Units` for a conversion-based length or angle unit, nor `Unsupported` for a solid under an ABSR-first SRR or an SDR's plain `SHAPE_REPRESENTATION`; unit tests read an inch copy of `bar` at 25.4 times its bbox, a degree cone at its radian angle, both chains as `two_slab` reads, and refuse mixed length units across solids with `Units` | `reference` OCCT through `step_import` (recorded); `metamorphic` the unit rewrite (spec E3-06, Tests) | `crates/rumi-step/tests/corpus.rs::no_unit_or_chain_refusals` |
| O5 | The fetched tier downloads, verifies and records | given `fixtures/corpus.toml`, when `python3 tools/corpus/fetch.py` runs, then the archive's sha256 matches, its STEP files land in the gitignored `fixtures/fetched/`, each with its `step_import` record; a wrong checksum or an unknown argument is refused | `fixture` the manifest's checksum (a local test archive in the script test) | `scripts/tests/corpus-fetch.test.sh` |
| O6 | The scoreboard's totals stand in Facts and R5's verdict is asked | given the fetched tier, when `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test -p rumi-step --test corpus`, then Facts holds its totals with date, machine and Gmsh version; at 90% of the models OCCT reads R5's E3 exit is met, below it the kill row X / R5 has asked | `reference` OCCT through `step_import` | the Facts paragraph and the escalation |

## Non-goals

- Reader coverage for the other refusals (pcurve fit 5, torus 3, cone at its apex 3, ellipse and cylinder 2): the
  next row, picked from the scoreboard's counts (`merge` named units and the unreached solids only).
- E1-08's 200 ABC models, or Onshape public documents: the ADR records them as considered; a later row if the
  user wants a second source after the NIST verdict.
- Per-solid unit scales (a file whose solids use different length units reads each at its own): refused with a
  typed `Units` instead; no file in the corpus has one ([#882]'s first half closes as a typed refusal).
- A `rumi` CLI tool for `step_import`: the recorder is an example binary (a test measurement is no tool result,
  ADR-0010).
- E4-11, the mesher's scoreboard: stays on "Volume mesher".
- A nightly or CI corpus run: CI is off (`CLAUDE.md`); the fetched tier runs by hand under `RUMI_CORPUS`.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#882] | absorb (reuse) | M2's units item: the unit bound through the solids' contexts, conversion-based length and angle units, the angle unit checked |
| [#902] | absorb (reuse) | M2's chain item: the unreached solid named by its own entity and id, and the `MAPPED_ITEM` arm named with its own id, carried with the two chains it is reported for |
| [#1404] | related | possibly the 3 torus refusals; the next coverage row's |
| [#875], [#884], [#932], [#955], [#988], [#1353] | related | Deferred; the count reaches none of them by name |

## Constraints and assumptions

- No new dependency: the fetch is Python's standard library (`urllib.request`, `hashlib`, `zipfile`, `tomllib`), as
  `tools/oracle-onshape/mass.py` is; the recorder uses `rumi-mesh-gmsh`'s existing dependencies.
- `rumi-step` gains no dependency (`Cargo.lock` unchanged): the scoreboard reads records with `serde_json`, already
  a dev-dependency of its tests.
- A tool that calls a live service refuses every unknown argument (roadmap Facts).
- The committed tier stays under E0-05's 5 MB for all of `fixtures/` (assumption: 8 geometry-only files, 4.5 MB in
  all; the ADR fixes the list).
- Assumption: the 8 files score in the debug `cargo test` of `scripts/check.sh` well within a minute
  (`cargo test -p rumi-step --test fixtures`, debug, 10 fixtures with the 501 KB Cooke: 4.25 s, plan critic,
  MacMini1, 2026-10-30); the scoreboard item measures it (Risks).
- O3's "matched or refused with a typed `Error`" reads the row's "the committed tier reads and matches OCCT" as no
  silent mismatch and every refusal typed: `merge` left pcurve fit out, so CTC 1 rd stays refused.

## Decisions

- E0-05 [ADR], new (next free number, `agent_docs/adr/`): the corpus source and tiers, the user's (row X). Drafted
  `proposed` with NIST as the source: the committed tier the 8 geometry-only files in `fixtures/step/nist/`, the
  fetched tier the whole zip (33 files) by one sha256 into gitignored `fixtures/fetched/`, manifest
  `fixtures/corpus.toml`, stdlib fetch `tools/corpus/fetch.py`; ABC and Onshape public documents as considered.
  Decided by the user before the tier is committed (M1).
- E3-06 amendment [SPEC] (approved spec, Core, ADR-0012): "Units and placements" reads a
  `CONVERSION_BASED_UNIT` through its measure to an SI unit (length and plane angle, one level), binds the units
  through the context of each solid-holding representation and refuses disagreeing contexts with `Units`, and
  converts every plane angle the reader reads (the cone's `semi_angle`); the coverage table adds the ABSR-first
  SRR and a `MANIFOLD_SOLID_BREP` in an SDR's `SHAPE_REPRESENTATION`, and names an unreached solid by its own
  entity and id ([#902]); "Out of scope" loses "degree units, other length units". The user approves it on its issue.
- Core changes, approved with the plan: the new ADR (`agent_docs/adr/`); the E3-06 amendment
  (`agent_docs/specs/`); `scripts/tests/corpus-fetch.test.sh` (new, `scripts/`); `agent_docs/oracles/gmsh.md`
  §step_import (the re-record protocol, lines 73-76, becomes the recorder's command).
- Public API (phos-core consumes `rumi-step`'s): additive only. `rumi_mesh_gmsh::record_oracle` is new; no
  signature changes.
- No test changes an assertion (ADR-0011): `units_is_reported` and `unreached_brep_with_voids_is_unsupported` stand.

## Milestones

### M1: The committed tier, scored ✅ done 2026-10-31 GitHub: `P1449 M1: Committed tier`

Demo: `cargo test -p rumi-step --test corpus -- --nocapture` prints one line per NIST file (OCCT refused, matched,
or refused by variant and entity) and the totals, and writes `corpus-scoreboard.json` under
`CARGO_TARGET_TMPDIR`; `scripts/check.sh` runs it green. Proves: O2, O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1452] | M1 acceptance tests, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-step/tests/corpus.rs` | `corpus::committed_tier_scores` |  |
| [#1453] | E0-05 ADR, `proposed`, decided by the user | forced (row X: E0-05's decision is the user's; `workflow.md`, Docs: an ADR is linked under `dev_docs/adr/` with a nav line). Stop: the user's decision, escalated | `agent_docs/adr/<next>-corpus-tiers.md`, `zensical.toml` (and the `dev_docs/adr/` symlink) | `zensical build --strict` (full gate) |  |
| [#1454] | Recorder: `record_oracle(step, out_dir)` writes `<stem>.oracle.json` and `<stem>.mass.json` from a `step_import` run, or `<stem>.occt-refused.json` with the error, and an example runs it over a directory: `cargo run -p rumi-mesh-gmsh --example record_oracle -- fixtures/step/nist` prints `<stem>: recorded` or `<stem>: occt refused: <error>` per file | a library function plus a 10-line example because the function is what the test calls (an example is TDD-exempt and untested); considered a `rumi` CLI tool, ruled out because a recorded oracle is a test fixture, not a tool result (ADR-0010) and the CLI's request JSON adds a schema for one path | `crates/rumi-mesh-gmsh/src/record.rs` (and its `mod` line), `crates/rumi-mesh-gmsh/examples/record_oracle.rs`, `agent_docs/oracles/gmsh.md` (§step_import: re-record with the example) | `record::records_bar_as_committed` (bar's record equals `fixtures/step/bar.oracle.json`'s counts and bbox) |  |
| [#1455] | Committed tier: the ADR's 8 NIST geometry-only files in `fixtures/step/nist/`, recorded by the recorder, each row in `fixtures/README.md` (source, zip sha256, terms, NIST's acknowledgement) and NIST in `06-licenses.md` (Allowed use: "data, redistributed in `fixtures/`, unrestricted"); the recorder's line in `crates/rumi-mesh-gmsh/README.md` | forced (the accepted ADR names the files; `fixtures/README.md`: every fixture records its source) | `fixtures/step/nist/*`, `fixtures/README.md`, `agent_docs/knowledge/06-licenses.md`, `crates/rumi-mesh-gmsh/README.md` | `corpus::nist_records_cover_every_file` | [#1453], [#1454] |
| [#1456] | Scoreboard: `corpus.rs` scores every `.stp`/`.step` in `RUMI_CORPUS` (default `fixtures/step/nist`) against its record: OCCT refused (apart, outside the denominator), matched, mismatched (the field), or refused by `Error` variant and entity; per `FILE_NAME` originating system; `serde_json` summary to `CARGO_TARGET_TMPDIR/corpus-scoreboard.json` and a printed table | `fixtures.rs`'s record types and comparison helpers (`Record`, `Volume`, `Bbox`, the mass record, `mass_within`, `has_bspline`, lines 16-60 and 235-298) moved to `tests/common/mod.rs`, made generic over the directory, because one record schema and one tolerance routing (`MASS_OCCT_BSPLINE_REL`) cannot then split between the two tests (row X, finding 9); `check-immutable.sh` passes a move (no assertion line removed); considered own copies in `corpus.rs`, ruled out as about 100 duplicated lines. Stop: the tier takes over 5 minutes in the debug gate (CR: a smaller tier) | `crates/rumi-step/tests/common/mod.rs`, `crates/rumi-step/tests/fixtures.rs` (`mod common;` and `use` lines only), `crates/rumi-step/tests/corpus.rs`, `crates/rumi-step/README.md` | `corpus::scores_a_tier_of_fixtures` (a temp tier of `bar` and `gap`: `bar` matched, `gap` refused by `Error::Brep`, as `tests/gap.rs` asserts) | [#1455] |
| [#1457] | Unskip M1 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-step/tests/corpus.rs` | `corpus::committed_tier_scores` | all above |
| [#1475] | CR [#1473]: only `committed_tier_scores` writes `corpus-scoreboard.json`; `scores_a_tier_of_fixtures` drops its write | the smaller of the review's two fixes because the temp tier's JSON is read by nothing; considered a second file name | `crates/rumi-step/tests/corpus.rs` | `corpus::scoreboard_is_the_committed_tier` | [#1457] |
| [#1476] | CR [#1474]: area and volume routed per solid through `common`'s `has_bspline` and `mass_within`, as `fixtures.rs` does; `triplet` and `boss` join the temp tier, matched | forced (E3-08's routing, ADR-0029, ADR-0030; the plan moved the helpers so the two tests share one routing) | `crates/rumi-step/tests/corpus.rs`, `crates/rumi-step/tests/common/mod.rs` | `corpus::scores_a_tier_of_fixtures` | [#1475] |
| [#1477] | Review finding 7: mass paired by the matched volume's index; `OcctRefused` and `Mismatched` covered | forced (`mass.json` is in `.oracle.json`'s order) | `crates/rumi-step/tests/corpus.rs` | `corpus::scores_occt_refused_and_mismatched` | [#1476] |
| [#1478] | Review finding 6: `originating_system` reads `FILE_NAME`'s 6th parameter by position, skipping comments and `''` | positional because Part 21 fixes `FILE_NAME`'s order; considered a regex on the 6th quoted string, which a `$` shifts | `crates/rumi-step/tests/corpus.rs` | `corpus::originating_system_is_the_sixth_parameter` | [#1477] |
| [#1479] | Review finding 4: `record_oracle` removes the other outcome's stale files; `.*.record-run/` gitignored | forced (the scorer reads `.occt-refused.json` first) | `crates/rumi-mesh-gmsh/src/record.rs`, `.gitignore` | `record::recording_removes_a_stale_refusal` |  |
| [#1492] | CR [#1488]: `MASS_OCCT_BSPLINE_REL`'s comment names `boss` and `rational` with their measured residuals; the value stays | forced (the CR's fix: comment only, stop if a residual exceeds half the value) | `crates/rumi-core/src/tolerance.rs` (the doc comment) | doc only (rustdoc gate) |  |
| [#1494] | Review M1 round 2, finding 2: a mass mismatch names the first failing field, `area`, `volume` or `centroid` | forced (the plan's "mismatched (the field)"; `mass_within` checks the centroid too) | `crates/rumi-step/tests/corpus.rs` | `corpus::mismatch_names_the_centroid` |  |
| [#1495] | Review M1 round 2, finding 4: `scores_a_tier_of_fixtures`' comment names `bar`, `gap`, `triplet` and `boss` | forced (the comment describes the tier [#1476] widened) | `crates/rumi-step/tests/corpus.rs` (the doc comment) | doc only | [#1494] |
| [#1496] | Review M1 round 2, finding 5: `record_oracle` ignores only `NotFound` when it removes a stale record | forced (a stale `.occt-refused.json` is read first by the scorer) | `crates/rumi-mesh-gmsh/src/record.rs` | `record::a_stale_record_that_cannot_be_removed_is_an_error` |  |
| [#1498] | CR [#1474], review M1 round 2: the mass tolerance class comes from the solid (a B-spline face or a fitted pcurve), not the stem; `triplet` as `lens` and `boss` as `part` score matched | forced (E3-08's routing, ADR-0029, ADR-0030; the user's `accept` on [#1497]); `has_bspline` kept for `fixtures.rs` because its callers are outside the item | `crates/rumi-step/tests/corpus.rs`, `crates/rumi-step/tests/common/mod.rs` | `corpus::tolerance_follows_the_solid_not_the_name` | [#1494] |
| [#1499] | Review M1 round 3, findings 1, 2, 6: `bspline_class` reads the solid's pcurves only (no file-wide `B_SPLINE_SURFACE` scan); both sides of the class tested; `Outcome::Matched`'s doc names the centroid | pcurves only because `pcurve::fit_from` cubic-fits every trim but a (1,1) surface's straight edges, so the scan is redundant and routes analytic siblings loose; considered passing the precomputed per-file bool, which keeps the per-file routing | `crates/rumi-step/tests/common/mod.rs`, `crates/rumi-step/tests/corpus.rs` | `corpus::bspline_class_follows_each_solid` |  |
| [#1500] | Review M1 round 3, findings 3, 4: `record_oracle` removes its run directory on every path; the stale-record test asserts the io error, not any `Err` | forced (the header says the run is removed; Gmsh tests fail, never skip) | `crates/rumi-mesh-gmsh/src/record.rs` | `record::a_failed_record_removes_its_run_dir` |  |
| [#1504] | CR [#1502], review M1 round 4: `bspline_class`'s doc and `bspline_class_follows_each_solid`'s doc name fitted pcurves on analytic faces (`triplet`, `boss`) beside B-spline faces (`rational`) | forced (the CR's fix: doc comments only) | `crates/rumi-step/tests/common/mod.rs`, `crates/rumi-step/tests/corpus.rs` (doc comments) | doc only |  |

### M2: Inch, degree and the two chains read ✅ done 2026-10-31 GitHub: `P1449 M2: Units and chains`

Demo: the M1 scoreboard on the committed tier shows no `Units` refusal and no unreached-solid `Unsupported`
(FTC 11 rb, CTC 3 rc, CTC 5 rd, FTC 6 rd, FTC 9 rd, FTC 7 rd, FTC 10 rb move to matched or to another refusal);
`cargo test -p rumi-step` runs the hand-written unit and chain tests. Proves: O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1458] | M2 acceptance tests, skipped | forced (`workflow.md`, TDD) | `crates/rumi-step/tests/corpus.rs` | `corpus::no_unit_or_chain_refusals` | M1 |
| [#1459] | E3-06 amendment \[SPEC\]: "Units and placements", the coverage table and "Out of scope", as Decisions says; the user approves it on its issue | forced (approved specs are Core; ADR-0012). Stop: the user's approval | `agent_docs/specs/E3-06-step-reader.md` | the spec's Tests section names the new tests | M1 |
| [#882] reuse | Units: the length and plane angle units come from the `GLOBAL_UNIT_ASSIGNED_CONTEXT` of each solid-holding representation (each ABSR built, and each SDR `SHAPE_REPRESENTATION` that lists a solid), bound in `read_with` once those are found, and handed to `Geometry`; a `CONVERSION_BASED_UNIT` scales by its measure times its SI unit, through the existing prefix path (25.4 mm, 2.54 cm, 1.0 mm; one level, else `Units`); solid-holding contexts that disagree are `Units`, an unused context is ignored; `semi_angle` is converted to radians | the file-wide scale kept, checked equal across the solids' contexts, because no corpus file mixes units and a per-solid scale would thread a context through every `Geometry` call; considered the per-solid scale (Non-goals) | `crates/rumi-step/src/geometry.rs`, `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `geometry::tests::{inch_bar_is_scaled, centimetre_inch_beside_unused_mm_context_reads, factor_one_millimetre_reads, degree_cone_reads_in_radians, mixed_length_units_are_refused}` | [#902] |
| [#902] reuse | Chains: `joined_representations` joins an SRR in either order; an SDR's plain `SHAPE_REPRESENTATION` that lists a `MANIFOLD_SOLID_BREP` yields it (with that representation's placements); (the `build` closure at `:189` takes the representation, not only an ABSR); an unreached solid is `Unsupported` with its own entity and id, and an ABSR's `MAPPED_ITEM` with `MAPPED_ITEM` and its own id (`:212`, [#902]'s second half) | both chains and the name in one item because all three are the unreached-solid path of `topology.rs` (`:148-163`, `:189-212`, `:246-273`, `:285-307`) and the name is what the two chains are reported under; considered three items, ruled out as three sequential edits of the same 30 lines | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `topology::tests::{reversed_srr_reads_as_two_slab, solid_in_shape_representation_reads, unreached_solid_names_itself}` | [#1459] |
| [#1460] | Unskip M2 acceptance tests | forced (`workflow.md`, TDD) | `crates/rumi-step/tests/corpus.rs` | `corpus::no_unit_or_chain_refusals` | all above |
| [#1516] | CR [#1515], found by [#1511]: FTC 9 rd's face behind brep trim 273 (its pcurve ends at u = 2π, and the next trim starts at u ≈ 0) reads with its loop closed, the periodic parameter unwrapped across the seam; a periodic loop the reader cannot close is `LoopNotClosed`, never a debug-checker panic | forced (the CR's fix; the seam is the reader's, and the 1e-3 tolerance stays). Stop: a surface class the reader does not unwrap at all is a CR | `crates/rumi-step/src/pcurve.rs`, `crates/rumi-step/src/topology.rs` | `<module>::tests::periodic_seam_loop_closes` | [#1460] |
| [#1511] | CR [#1509], review M2 round 1: `sdr_absrs` takes an SDR only when its `definition` is a `PRODUCT_DEFINITION_SHAPE` (a validation-property SDR on a `SHAPE_ASPECT` is skipped); CTC 5 rd and FTC 9 rd read their product chain | forced (the CR's fix; the definition's type is what separates a product's shape from a validation property). Stop: a reader bug the skip uncovers (FTC 9 rd's loop closure) is a CR, never a looser tolerance | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/tests/corpus.rs` (a new test) | `topology::tests::validation_sdr_is_skipped`, `corpus::no_validation_sdr_refusals` | [#1516] |
| [#1512] | CR [#1510], review M2 round 1: a solid listed by an SR and by an SRR-joined ABSR is built once (dedupe on the solid item per occurrence, `placed` merged) | forced (the CR's fix: the duplicate is in the item, not the representation) | `crates/rumi-step/src/topology.rs` | `topology::tests::solid_in_sr_and_absr_is_built_once` | [#1511] |
| [#1513] | Review M2 round 1, finding 4: `si_scale` calls `Geometry::units_err`; its `units` closure is deleted | forced (one constructor of the same error) | `crates/rumi-step/src/geometry.rs` | refactor: the existing `geometry::tests` stay green | [#1512] |
| [#1521] | CR [#1517], review M2 round 2: a fitted periodic loop (`periodic_trims`' `Run::Other` branch) closes from whichever trim its `EDGE_LOOP` starts on, the seam included (the chain anchored at a rim trim, or the pcurves shifted by whole periods); a gap still over the tolerance is `LoopNotClosed`, never a debug-checker panic | forced (the CR's fix: [#1516]'s Behaviour, its second half). Stop: never a looser tolerance | `crates/rumi-step/src/topology.rs` | `topology::tests::{periodic_seam_first_loop_closes, unclosable_periodic_loop_is_loop_not_closed}` | [#1513] |
| [#1522] | CR [#1518], review M2 round 2: `crates/rumi-step/README.md` says an SDR yields a solid only when its definition is a `PRODUCT_DEFINITION_SHAPE` (a validation-property SDR is skipped), and a solid listed by an SR and its SRR-joined ABSR is built once, placements merged | forced (the CR's fix; the README describes [#1511] and [#1512]) | `crates/rumi-step/README.md` | doc only (the gate's site build) | [#1521] |
| [#1519] | Review M2 round 2, finding 3: `context_units` builds its `Error::Units` with `Geometry::units_err` | forced (one constructor of the same error, as [#1513]) | `crates/rumi-step/src/geometry.rs` | refactor: a pinning test of `context_units`' refusal detail (the pre-commit hook needs a test) | [#1522] |
| [#1525] | CR [#1523], stale doc found by [#1521]: `Error::LoopNotClosed`'s `gap` doc names both meanings, the circle paths' full turn and the fitted path's measured gap in mm | forced (the CR's fix; the doc describes [#1521]) | `crates/rumi-step/src/lib.rs` (doc comments only) | doc only (rustdoc `-D warnings`) | [#1519] |
| [#1526] | Review M2 round 3, finding 1: `LoopNotClosed`'s `gap` doc says a sphere's `u` is scaled by the sphere's radius (an upper bound), not the radius at the start | the doc follows the code because the checker refuses any real uv gap, so only the reported number differs; considered `r cos(lat)` in `periodic_trims`, ruled out as a code change and a test for a number no decision reads | `crates/rumi-step/src/lib.rs` (doc comments only) | doc only (rustdoc `-D warnings`) | [#1525] |

### M3: The fetched tier and R5's verdict ✅ done 2026-11-02 GitHub: `P1449 M3: Fetched tier`

Demo: `python3 tools/corpus/fetch.py` prints `nist: 13976599 bytes, sha256 ok, 33 files, 33 sha256 ok`;
`cargo run -p rumi-mesh-gmsh --example record_oracle -- fixtures/fetched/nist` prints `<stem>: recorded` (or
`occt refused: <error>`) per file; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test -p rumi-step --test corpus -- --nocapture`
prints the totals that roadmap Facts now holds. Proves: O1, O5, O6

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1461] | M3 acceptance test, skipped (`exit 77`, `skip: #<issue>: why`) | forced (`workflow.md`, TDD; `scripts/test-scripts.sh`'s skip form) | `scripts/tests/corpus-fetch.test.sh` | `corpus-fetch.test.sh` | M2 |
| [#1462] | Fetch: `fixtures/corpus.toml` (url, size, sha256, licence, and one path and sha256 per STEP file, 33 rows: row X's "one checksum per model") and `tools/corpus/fetch.py` (stdlib; refuses every unknown argument; downloads to a temp file, checks size and sha256 before unzipping, extracts the STEP files into `fixtures/fetched/nist/` and checks each file's sha256; it does not record (the recorder example does, second command), so its test needs no Rust build or Gmsh; `--manifest` and `--dest` for the test); `fixtures/fetched/` gitignored | stdlib because the ADR names no package and a verified fetch is 60 lines of `urllib` and `hashlib`; considered `pooch` (BSD-3), ruled out as a new dependency for one archive | `tools/corpus/fetch.py`, `tools/corpus/test_fetch.py`, `fixtures/corpus.toml`, `.gitignore` | `test_fetch` (a local `file://` zip: sha256 ok, wrong archive or file sha refused, unknown argument refused) | M2 |
| [#1463] | Docs: `agent_docs/testing/README.md`'s corpus lines (46-57) rewritten to the ADR's tiers, `RUMI_CORPUS` and the fetch command, the nightly and CI smoke lines dropped | forced (row X: the fetch item rewrites them; CI is off) | `agent_docs/testing/README.md`, `tools/corpus/README.md` | doc only (the gate's site build) | [#1462] |
| [#1464] | Run and verdict: fetch, record, score the 33 files, write the totals (OCCT refused; matched; refused by variant and entity; per originating system) and the premise check's counts to roadmap Facts with date, machine and Gmsh version; unskip M3. Below 90% of the models OCCT reads, stop: the orchestrator escalates kill row X / R5 | forced (row X's exit and kill row; no fake numbers) | `agent_docs/roadmap.md` (Facts), `scripts/tests/corpus-fetch.test.sh` | `corpus-fetch.test.sh` | all above |
| [#1529] | CR [#1528], stale doc found by [#1464]: the corpus docs give `RUMI_CORPUS=$PWD/fixtures/fetched/nist`, run from the repo root | forced (the CR's fix: `cargo test` runs the test from `crates/rumi-step`, so a relative path fails) | `tools/corpus/README.md`, `agent_docs/testing/README.md` | doc only (the gate's site build) | [#1463] |
| [#1557] | CR [#1555], review M3 round 1: M3's Demo and O6 give `RUMI_CORPUS=$PWD/fixtures/fetched/nist`, run from the repo root | forced (the CR's fix, as [#1529] made the READMEs say) | `agent_docs/plans/1449-corpus.md` (the Demo line and O6's row) | doc only (the gate's site build) | [#1529] |
| [#1558] | CR [#1556], review M3 round 1: testing README layer 6 names the NIST tiers (ADR-0034), the printed and written scoreboard, run by hand; no ABC, no CI artifact | forced (the CR's fix; "Corpus policy" in the same file already says so) | `agent_docs/testing/README.md` (layer 6) | doc only (the gate's site build) | [#1557] |
| [#1559] | Review M3 round 1, finding 4: the corpus docs say the two committed-tier tests fail under `RUMI_CORPUS` and the printed scoreboard is the measurement | a doc sentence because skipping the tests under `RUMI_CORPUS` is a `rumi-step` test change outside M3's Files; considered that skip, left to a later row | `tools/corpus/README.md`, `agent_docs/testing/README.md` | doc only (the gate's site build) | [#1558] |
| [#1560] | Review M3 round 1, finding 3: `fetch.py` exits with one line naming Python 3.11+ (`tomllib`) on an older interpreter; `tools/corpus/README.md` states it | a guard plus a README line because `scripts/setup.sh`'s Needs line is Core; considered dropping `tomllib` for a hand parser, ruled out as more code than the guard | `tools/corpus/fetch.py`, `tools/corpus/README.md` | `test_fetch.PythonGuard.test_old_python_exits_with_one_line` (`sys.version_info` patched) | [#1559] |
| [#1568] | CR [#1556], review M3 round 2: testing README layer 6 says the committed tier runs in the default `cargo test`, the fetched tier by hand (see Corpus policy) | forced (the user's `accept` on [#1564]; `committed_tier_scores` is a plain `#[test]`, as Corpus policy, ADR-0034 and O3 say) | `agent_docs/testing/README.md` (layer 6) | doc only (the gate's site build) | [#1558] |

35 items.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| OCCT refuses some NIST files too | the denominator shrinks | the recorder writes `occt-refused` first; the scoreboard lists them apart |
| The tier is slow in the debug gate (`rumi-validate` after every mutation) | `scripts/check.sh` slows for every plan | the scoreboard item measures it and stops past 5 minutes (CR: a smaller committed tier) |
| A file that reads today is mis-scaled (STC 9, inch read at 1/25.4) or holds a degree cone (CTC 3 AP242) | its totals move after M2 | STC 9 and CTC 3 AP242 are fetched-tier files: M3's totals, not the M2 demo, show the wrong read made right; the amendment states it |
| The scoreboard reads and matches under 90% after M2 (expected: about 13 of 33 refusals remain by the premise table) | R5's exit not met | the kill row asks at M3's last item; the counts pick the next coverage row |
| A mismatched (read but not matching) model fails the committed tier's gate | M1 or M2 red on a real reader bug | the item stops and reports it as a CR with the file and field; never loosen a tolerance |

## Change log

- 2026-10-30 headless (MacMini1): re-planned from plan [#1359] (closed) under a new plan issue, as row X says.
  The premise check with `rumi_step::read` on the 33 NIST files reads 4 and refuses 29 (12 `Unsupported`): the
  kill row X / R5 fires again before any item, so the plan is published as a draft and the user is asked
  (deviating from the roadmap is the user's, Decision rights).
- 2026-10-30 [#1450] (user): merge
- 2026-10-30 headless: scope under `merge`: the units and solid-with-no-product fixes are [#882] and [#902], each
  reused as the M2 item that delivers it; the cone at its apex, pcurve fit, torus and ellipse stay out (the answer
  names two classes) (row: Choose, add or reorder rows).
- 2026-10-30 headless: the committed tier is 8 of the 11 geometry-only files (2.03 MB, `fixtures/` to 4.5 MB), the
  ADR's to confirm (row: Choose, add or reorder rows).
- 2026-10-30 headless: plan critic (Fable) applied: STC 9's silent inch mis-read and FTC 7 rd's unused mm context
  (units bound in `read_with` over solid-holding contexts, `topology.rs` added, units After chains); `fixtures.rs`'s
  helpers moved to `tests/common/mod.rs` (a move passes `check-immutable.sh`); the fetch neither builds nor records
  (the recorder is the second command); one sha256 per file in the manifest; O3's reading of "reads and matches";
  `agent_docs/oracles/gmsh.md` added as Core; [#902]'s `MAPPED_ITEM` half; the licence row's cell. Rejected: an
  example-only recorder (the example is untested; the library function is what the test calls) (row: Choose, add or
  reorder rows).
- 2026-10-30 headless: approved, with the outcomes' oracles as the Outcomes table gives them; no Approach cell
  contested after the critic's findings were applied (row: Choose, add or reorder rows).
- 2026-10-30 [#1466] (user): accept
- 2026-10-30 headless: CRs [#1473] and [#1474] (review M1 round 1, blocking) accepted: test code only, every invariant kept; fix items [#1475], [#1476] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 headless: backlog [#1477], [#1478], [#1479] into M1; [#1480] (ADR-0034 status, at M1's verdict) and [#1481] (oracle script) stay plain issues (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 [#1489] (user): accept
- 2026-10-30 headless: CR [#1488] accepted on [#1489]: fix item [#1492] in M1, comment only (row: user, on [#1489]).
- 2026-10-30 headless: review M1 round 2: 1 blocking (carried [#1474] still open, escalated to the user as a dispute); backlog [#1494], [#1495], [#1496] into M1; [#1493] (scoreboard write) stays a plain issue (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-31 [#1497] (user): accept
- 2026-10-31 headless: dispute [#1497] applied: CR [#1474] stays `cr:accepted`; new fix item [#1498] in M1; M1 is reviewed again after it lands (row: user, on [#1497]).
- 2026-10-31 headless: review M1 round 3: 0 blocking, carried [#1473], [#1474], [#1488] resolved; backlog [#1499] (findings 1, 2, 6) and [#1500] (findings 3, 4) into M1; [#1501] (`fixtures.rs` routing) stays a plain issue (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-31 headless: review M1 round 4: 1 blocking, CR [#1502] (doc comments name the wrong reason for `triplet` and `boss`) accepted: test doc only, every invariant kept; fix item [#1504]; [#1503] (duplicate Gmsh test setup) stays a plain issue (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-31 headless: review M1 round 5: 0 blocking, nothing pulled in; CRs [#1473], [#1474], [#1488], [#1502] resolved (fixed by [#1475], [#1476] and [#1498], [#1492], [#1504]).
- 2026-10-31 headless: M1 demo escalated, not accepted: O2's oracle is `user` and M1 exercised ADR-0034 (`proposed`) (row: milestone acceptance within the plan).
- 2026-10-31 [#1505] (user): go
- 2026-10-31 headless: M1 accepted under `go` on [#1505]: ADR-0034 `accepted` with a Verdict section (Decision as built: points 1, 3, 4 land in M3); closes [#1480] (row: milestone acceptance within the plan).
- 2026-10-31 [#1506] (user): approve
- 2026-10-31 [#1508] (user): accept
- 2026-10-31 headless: CR [#1507] accepted on [#1508]: no new item, [#1460] re-dispatched to remove the `#[ignore]` with an exact-guard Edit (row: user, on [#1508]).
- 2026-10-31 headless: review M2 round 1: 2 blocking, CRs [#1509] (validation-property SDR read as a product chain) and [#1510] (a solid built twice) accepted: reader fix and new tests in `topology.rs`, every invariant kept; fix items [#1511], [#1512]; backlog [#1513] (finding 4) into M2; [#1514] (unit-context fallback vs the spec, Core) stays a plain issue (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-31 headless: [#1511] returned `cr`: with the validation SDR skipped, FTC 9 rd panics in the debug checker at a periodic seam (brep trim 273, `rumi-brep/src/lib.rs:308`). CR [#1515] accepted (reader fix, every invariant kept), fix item [#1516] added to M2, [#1511] now `After` [#1516] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-31 headless: [#1516], [#1511], [#1512], [#1513] done. Review M2 round 2: 2 blocking. CRs [#1517] (a fitted periodic loop starting on its seam still panics; no `LoopNotClosed` path) and [#1518] (README stale after [#1511], [#1512]) accepted: every invariant kept, the README is not Core; fix items [#1521], [#1522] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-31 headless: backlog [#1519] into M2 (row: Split, CR triage, commit order, wave dispatch); [#1520] (a solid under two products, fix undecided) stays a plain issue. Breaker: rounds 1 and 2 both count 3 (2 blocking + 1 pulled in), one round without a fall.
- 2026-10-31 headless: [#1521] done; its stale doc (`LoopNotClosed`'s `gap`) filed as CR [#1523], accepted (not Core), fix item [#1525]; `snap_into`'s whole-period clamp filed as plain issue [#1524] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-31 headless: [#1522], [#1519], [#1525] done. Review M2 round 3: 0 blocking, 2 backlog; backlog [#1526] into M2 (row: Split, CR triage, commit order, wave dispatch); [#1527] (the retry's error hides the first `LoopNotClosed`; its test waits on [#1524]) stays a plain issue. Breaker counts: 3, 3, 1 (0 blocking + 1 pulled in).
- 2026-10-31 headless: [#1526] done. Review M2 round 4: 0 blocking, nothing pulled in.
- 2026-10-31 headless: M2 accepted: O4's oracle is a machine one (`reference` OCCT through `step_import`, `metamorphic` the unit rewrite), `corpus::no_unit_or_chain_refusals` unskipped and green, committed tier 1 matched / 7 refused with no `Units` and no unreached-solid `Unsupported` (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-31 headless: [#1462], [#1463] done. [#1464] returned `cr`: the fetched tier scores 1 matched of 32 models OCCT reads (3%), below 90%; CR [#1530] filed, [#1464] parked, kill row X / R5 escalated on [#1531] (row: Kill criteria X / R5, the user's). Its stale doc (relative `RUMI_CORPUS`) filed as CR [#1528], accepted (not Core), fix item [#1529] (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-02 [#1531] (user): accept
- 2026-11-02 headless: CR [#1530] accepted on [#1531]: no new item, [#1464] unblocked and re-dispatched to finish as written (totals to Facts as measured; R5's E3 exit not met) (row: user, on [#1531]).
- 2026-11-02 headless: [#1529], [#1464] done (totals in roadmap Facts, `corpus-fetch.test.sh` unskipped). Review M3 round 1: 2 blocking, CRs [#1555] (the plan's Demo and O6 give a relative `RUMI_CORPUS`) and [#1556] (testing README layer 6 still ABC and CI) accepted: stale docs, not Core; fix items [#1557], [#1558]; backlog [#1559] (finding 4) and [#1560] (finding 3) into M3; [#1561] (`ci.yml`, Core) and [#1562] (`fetch.py` hardening) stay plain issues (row: Split, CR triage, commit order, wave dispatch). Breaker counts: 4 (2 blocking + 2 pulled in).
- 2026-11-02 headless: [#1557], [#1558], [#1559], [#1560] done. Review M3 round 2: 1 blocking, carried CR [#1556] still open after its fix (layer 6 says both tiers run by hand; the committed tier runs in the default `cargo test`): a dispute, escalated to the user; carried [#1528], [#1530], [#1555] resolved; nothing pulled in. Breaker counts: 4, 1.
- 2026-11-02 [#1564] (user): accept
- 2026-11-02 headless: dispute on CR [#1556] (still open after its fix) accepted on [#1564]: new fix item [#1568] in M3 (row: user, on [#1564]).
- 2026-11-02 headless: [#1568] done. Review M3 round 3: 0 blocking, nothing pulled in; carried CRs [#1528], [#1530], [#1555], [#1556] resolved. Breaker counts: 4, 1, 0.
- 2026-11-02 headless: M3 accepted: O1, O5 and O6 have machine oracles (`measurement` the NIST zip by sha256, `fixture` the manifest's checksum, `reference` OCCT through `step_import`), `corpus-fetch.test.sh` unskipped and green (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-11-02 headless: plan end: caught up with `origin/main` (`catchup.sh`: clean), full `scripts/check.sh` green on the merge; `CLAUDE.md` commands re-verified (`scripts/setup.sh`, `scripts/check.sh` and `--fast`, the gate scripts it names, the Gmsh venv `PATH`, `tools/oracle-onshape/mass.py`, `rumi tools`, the three `rumi-mcp-*` binaries, `docs/agent-guide.md` all present and running).
- 2026-11-02 headless: Status done; roadmap row X marked `done 2026-11-02` with a Change log line.
- 2026-11-02 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#1353]: https://github.com/ELEOptics/rumi/issues/1353
[#1359]: https://github.com/ELEOptics/rumi/issues/1359
[#1363]: https://github.com/ELEOptics/rumi/issues/1363
[#1379]: https://github.com/ELEOptics/rumi/pull/1379
[#1404]: https://github.com/ELEOptics/rumi/issues/1404
[#1449]: https://github.com/ELEOptics/rumi/issues/1449
[#1450]: https://github.com/ELEOptics/rumi/issues/1450
[#1452]: https://github.com/ELEOptics/rumi/issues/1452
[#1453]: https://github.com/ELEOptics/rumi/issues/1453
[#1454]: https://github.com/ELEOptics/rumi/issues/1454
[#1455]: https://github.com/ELEOptics/rumi/issues/1455
[#1456]: https://github.com/ELEOptics/rumi/issues/1456
[#1457]: https://github.com/ELEOptics/rumi/issues/1457
[#1458]: https://github.com/ELEOptics/rumi/issues/1458
[#1459]: https://github.com/ELEOptics/rumi/issues/1459
[#1460]: https://github.com/ELEOptics/rumi/issues/1460
[#1461]: https://github.com/ELEOptics/rumi/issues/1461
[#1462]: https://github.com/ELEOptics/rumi/issues/1462
[#1463]: https://github.com/ELEOptics/rumi/issues/1463
[#1464]: https://github.com/ELEOptics/rumi/issues/1464
[#1466]: https://github.com/ELEOptics/rumi/issues/1466
[#1473]: https://github.com/ELEOptics/rumi/issues/1473
[#1474]: https://github.com/ELEOptics/rumi/issues/1474
[#1475]: https://github.com/ELEOptics/rumi/issues/1475
[#1476]: https://github.com/ELEOptics/rumi/issues/1476
[#1477]: https://github.com/ELEOptics/rumi/issues/1477
[#1478]: https://github.com/ELEOptics/rumi/issues/1478
[#1479]: https://github.com/ELEOptics/rumi/issues/1479
[#1480]: https://github.com/ELEOptics/rumi/issues/1480
[#1481]: https://github.com/ELEOptics/rumi/issues/1481
[#1488]: https://github.com/ELEOptics/rumi/issues/1488
[#1489]: https://github.com/ELEOptics/rumi/issues/1489
[#1492]: https://github.com/ELEOptics/rumi/issues/1492
[#1493]: https://github.com/ELEOptics/rumi/issues/1493
[#1494]: https://github.com/ELEOptics/rumi/issues/1494
[#1495]: https://github.com/ELEOptics/rumi/issues/1495
[#1496]: https://github.com/ELEOptics/rumi/issues/1496
[#1497]: https://github.com/ELEOptics/rumi/issues/1497
[#1498]: https://github.com/ELEOptics/rumi/issues/1498
[#1499]: https://github.com/ELEOptics/rumi/issues/1499
[#1500]: https://github.com/ELEOptics/rumi/issues/1500
[#1501]: https://github.com/ELEOptics/rumi/issues/1501
[#1502]: https://github.com/ELEOptics/rumi/issues/1502
[#1503]: https://github.com/ELEOptics/rumi/issues/1503
[#1504]: https://github.com/ELEOptics/rumi/issues/1504
[#1505]: https://github.com/ELEOptics/rumi/issues/1505
[#1506]: https://github.com/ELEOptics/rumi/issues/1506
[#1507]: https://github.com/ELEOptics/rumi/issues/1507
[#1508]: https://github.com/ELEOptics/rumi/issues/1508
[#1509]: https://github.com/ELEOptics/rumi/issues/1509
[#1510]: https://github.com/ELEOptics/rumi/issues/1510
[#1511]: https://github.com/ELEOptics/rumi/issues/1511
[#1512]: https://github.com/ELEOptics/rumi/issues/1512
[#1513]: https://github.com/ELEOptics/rumi/issues/1513
[#1514]: https://github.com/ELEOptics/rumi/issues/1514
[#1515]: https://github.com/ELEOptics/rumi/issues/1515
[#1516]: https://github.com/ELEOptics/rumi/issues/1516
[#1517]: https://github.com/ELEOptics/rumi/issues/1517
[#1518]: https://github.com/ELEOptics/rumi/issues/1518
[#1519]: https://github.com/ELEOptics/rumi/issues/1519
[#1520]: https://github.com/ELEOptics/rumi/issues/1520
[#1521]: https://github.com/ELEOptics/rumi/issues/1521
[#1522]: https://github.com/ELEOptics/rumi/issues/1522
[#1523]: https://github.com/ELEOptics/rumi/issues/1523
[#1524]: https://github.com/ELEOptics/rumi/issues/1524
[#1525]: https://github.com/ELEOptics/rumi/issues/1525
[#1526]: https://github.com/ELEOptics/rumi/issues/1526
[#1527]: https://github.com/ELEOptics/rumi/issues/1527
[#1528]: https://github.com/ELEOptics/rumi/issues/1528
[#1529]: https://github.com/ELEOptics/rumi/issues/1529
[#1530]: https://github.com/ELEOptics/rumi/issues/1530
[#1531]: https://github.com/ELEOptics/rumi/issues/1531
[#1555]: https://github.com/ELEOptics/rumi/issues/1555
[#1556]: https://github.com/ELEOptics/rumi/issues/1556
[#1557]: https://github.com/ELEOptics/rumi/issues/1557
[#1558]: https://github.com/ELEOptics/rumi/issues/1558
[#1559]: https://github.com/ELEOptics/rumi/issues/1559
[#1560]: https://github.com/ELEOptics/rumi/issues/1560
[#1561]: https://github.com/ELEOptics/rumi/issues/1561
[#1562]: https://github.com/ELEOptics/rumi/issues/1562
[#1564]: https://github.com/ELEOptics/rumi/issues/1564
[#1568]: https://github.com/ELEOptics/rumi/issues/1568
[#875]: https://github.com/ELEOptics/rumi/issues/875
[#882]: https://github.com/ELEOptics/rumi/issues/882
[#884]: https://github.com/ELEOptics/rumi/issues/884
[#902]: https://github.com/ELEOptics/rumi/issues/902
[#932]: https://github.com/ELEOptics/rumi/issues/932
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#988]: https://github.com/ELEOptics/rumi/issues/988
