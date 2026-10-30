# Plan [#1449]: Corpus

Status: draft
Branch: `plan/1449-corpus` PR: none yet Depends on: none Roadmap: `agent_docs/roadmap.md`, row X

## Problem

R5's E3 exit asks the in-house STEP reader to match OCCT "on the fixtures and 90% of the corpus", and there is
no corpus: only the fixtures in `fixtures/step/`. Row X builds one (E0-05's policy ADR, E1-08's fetch, E3-08's
corpus half) and measures `rumi_step::read` on it against `rumi_mesh_gmsh::step_import`. Plan [#1359] stopped at
its premise check (torus and rational B-splines, [#1363]); row Y (PR [#1379]) read both, and the row asks this
re-plan to repeat the premise check with the reader itself, by `Error` variant and entity, before anything is built.

## Ground truth

- **No corpus yet.** `fixtures/` is 2.4 MB (`du -sh`), so the committed tier has about 2.6 MB under E0-05's
  5 MB. `agent_docs/testing/README.md` ("Corpus policy") still names `fixtures/corpus.toml`, a nightly
  `corpus.yml` and a 20-model PR smoke run; CI is off (`CLAUDE.md`), so those lines are stale.

- **The oracle exists.** `rumi_mesh_gmsh::step_import` writes a `rumi-jobs` run whose `summary.json` and
  `mass.json` are the fixtures' `<stem>.oracle.json` and `<stem>.mass.json`, copied in by hand: there is no
  recorder, and the `rumi` CLI does not expose `step_import` (plan [#1359], Ground truth).

- **The comparison exists.** `crates/rumi-step/tests/fixtures.rs` reads `<stem>.oracle.json` from a hard-coded
  `fixtures/step` (`fn fixtures`, line 42) and compares counts, bbox, area and volume at E3-08's tolerances;
  `crates/rumi-step/tests/coverage.rs` (row Y) repeats the same record types.

- **NIST MBE PMI test cases.** Re-downloaded 2026-10-30: `NIST-PMI-STEP-Files.zip`, 13,976,599 bytes, sha256
  `8fa78429e6d8d9b0d7681d223b6aa9ec98c3772185c55b1a0e3679b21c181911` (as plan [#1359] recorded), 33 STEP files.
  Terms "can be used without any restrictions"; every `FILE_NAME` has an empty `originating_system`.

- **Premise check with the reader, measured by the planner** (2026-10-30, MacMini1, `main` at d6799f2, a
  throwaway binary outside the tree calling `rumi_step::read(bytes, IMPORT_BOOLEAN, BrepChecks)` once per file,
  release build). `rumi_step::read` returns a model for 4 of 33 files; 3 of them hold a solid
  (`nist_ctc_03_asme1_ap242-e2` 120 faces, `nist_ftc_09_asme1_ap242-e1` 158, `nist_stc_09_asme1_ap242-e3` 125,
  no reversed loops), the 4th (`nist_ftc_08_asme1_ap242-e1-tg`, a tessellated copy) holds none. 29 are refused:

  | Refusal (`Error` variant: what it names) | Files | Which | Likely cause, from the file |
  | -- | -- | -- | -- |
  | `Units`: "length unit is not SI_UNIT" | 8 | CTC 3 (rc, AP203), CTC 5 (rd, AP203, AP242), FTC 6 rd, FTC 9 rd, FTC 8 AP242-e2 | `CONVERSION_BASED_UNIT('INCH', …)`; [#882] |
  | `Unsupported`: `ADVANCED_BREP_SHAPE_REPRESENTATION`, or `PRESENTATION_LAYER_ASSIGNMENT`, with a solid's id | 7 | FTC 7 (rd, AP242), FTC 10 (rb, AP242), FTC 11 rb, CTC 4 AP242, STC 6 | the named id is a `MANIFOLD_SOLID_BREP` (FTC 11 rb `#189`, STC 6 `#4078`): a solid the reader finds no product for, reported under its holder's name ([#902]) |
  | `PcurveFit` (64 spans, gap 1.1e-3 to 5.4e-3 mm) | 5 | CTC 1 (rd, AP203, AP242), FTC 11 AP242, STC 10 | not diagnosed |
  | `TOROIDAL_SURFACE` `Unsupported` | 3 | FTC 8 rc, FTC 6 AP242, STC 8 | not diagnosed: a whole torus or [#1404]'s partial-turn concave face |
  | `BadParameter` `CONICAL_SURFACE` "radius is not a positive number" | 2 | CTC 4 rd, CTC 2 AP242 | `CONICAL_SURFACE('Cone', #37, 0., …)`: a cone given at its apex, radius 0 (legal in Part 42) |
  | `Nurbs(Analytic)` | 2 | CTC 2 rc ("half angle 59"), STC 7 (radius -1.1e-12 at a height) | CTC 2 rc's plane angle unit is `DEGREE` ([#882]'s angle half); STC 7's apex cone again |
  | `Unsupported` `ELLIPSE`, `CYLINDRICAL_SURFACE` | 2 | CTC 2 AP203, CTC 4 AP203 | not diagnosed |

  By part: 2 of 11 parts (CTC 3, FTC 9) and 1 of 5 STC models (STC 9) read to a solid in at least one form. The row's kill test is "over 10%
  of the candidate models carrying an `Unsupported` entity class": 12 of 33 (36%) are `Unsupported`, 29 of 33
  (88%) are refused, so the premise half of kill row X / R5 fires again, on causes other than the two Y read.
  Not measured: whether OCCT (`step_import`) reads these 33 files, the scoreboard's denominator.

## Outcomes

Proposed, as the row writes them; written only after the escalation's answer (Change log).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The premise check is recorded | given the 33 NIST files, when read, then Facts holds the counts by `Error` variant and entity | `measurement` the NIST zip by sha256 above | Facts line |
| O2 | E0-05's ADR is accepted with the source and the tiers | given the ADR, when the user decides, then it is `accepted` | `user` | ADR status |
| O3 | The committed tier reads and matches OCCT in `scripts/check.sh` | given `fixtures/step/` with the tier, when `cargo test -p rumi-step`, then each model matches its record or is counted refused | `reference` OCCT through `step_import` (recorded) | `crates/rumi-step/tests/fixtures.rs` |
| O4 | The fetched tier downloads, verifies and records | given the manifest, when the fetch script runs, then each model's checksum matches and its records sit beside it | `fixture` the manifest's checksums | script test |
| O5 | The scoreboard's totals stand in Facts | given the corpus, when the scoreboard runs, then one summary JSON counts refused by OCCT, matched, refused by variant | `reference` OCCT through `step_import` | scoreboard test |

## Non-goals

- Reader coverage for the refusals above: a row picked from the counts (roadmap row X: "a row that measures").
- E4-11, the mesher's scoreboard: stays on "Volume mesher".

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#882] | related | the inch and degree units the count reaches (9 files); a coverage row's, not a measuring row's |
| [#902] | related | the holder's name on a solid's id (7 files); same |
| [#1404] | related | possibly the 3 torus refusals; same |
| [#875], [#884], [#932], [#955], [#988], [#1353] | related | Deferred; the count reaches none of them by name |

## Constraints and assumptions

- No new dependency: the fetch is Python's standard library (`urllib.request`, `hashlib`), as
  `tools/oracle-onshape/mass.py` is.
- `rumi-step` gains no dependency (`Cargo.lock` unchanged).
- A tool that calls a live service refuses every unknown argument (roadmap Facts).

## Decisions

- E0-05 \[ADR\]: the corpus source and tiers, the user's (row X). Drafted `proposed`, decided before the fetch.
- Core: a new ADR (`agent_docs/adr/`).
- Waiting on the kill row X / R5 (escalation, Change log) before milestones are written.

## Milestones

Not written: the premise check fired again before the plan was scoped. If the answer is `scoreboard`, the
sketch is: M1 the committed tier (NIST geometry-only files under the 2.6 MB headroom) recorded by `step_import`
and counted by `fixtures.rs` made generic over the directory, refusals as counts, not failures; M2 E0-05's ADR
and the manifest with the stdlib fetch script; M3 the scoreboard and its Facts, the kill row's scoreboard half.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| OCCT refuses some NIST files too | the denominator shrinks; the 88% overstates the gap | M1 records `step_import` on each file first |
| The fetched tier's share differs from NIST's | the 90% is judged on the wrong source | a premise check on the fetched source in the ADR's item |

## Change log

- 2026-10-30 headless (MacMini1): re-planned from plan [#1359] (closed) under a new plan issue, as row X says.
  The premise check with `rumi_step::read` on the 33 NIST files reads 4 and refuses 29 (12 `Unsupported`): the
  kill row X / R5 fires again before any item, so the plan is published as a draft and the user is asked
  (deviating from the roadmap is the user's, Decision rights).
- 2026-10-30 [#1450] (user): merge

[#1353]: https://github.com/ELEOptics/rumi/issues/1353
[#1359]: https://github.com/ELEOptics/rumi/issues/1359
[#1363]: https://github.com/ELEOptics/rumi/issues/1363
[#1379]: https://github.com/ELEOptics/rumi/pull/1379
[#1404]: https://github.com/ELEOptics/rumi/issues/1404
[#1449]: https://github.com/ELEOptics/rumi/issues/1449
[#1450]: https://github.com/ELEOptics/rumi/issues/1450
[#875]: https://github.com/ELEOptics/rumi/issues/875
[#882]: https://github.com/ELEOptics/rumi/issues/882
[#884]: https://github.com/ELEOptics/rumi/issues/884
[#902]: https://github.com/ELEOptics/rumi/issues/902
[#932]: https://github.com/ELEOptics/rumi/issues/932
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#988]: https://github.com/ELEOptics/rumi/issues/988
