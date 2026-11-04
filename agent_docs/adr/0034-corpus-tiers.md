# ADR-0034: Corpus source and tiers: NIST MBE PMI, a committed tier and a fetched tier

Status: accepted
Date: 2026-10-30

Plan: #1449 (Corpus), milestone M1; E0-05's fixture policy and the corpus half of E1-08. The user approved the draft
on #1466, so the committed tier could land; accepted at M1's demo (#1505, see Verdict).

## Context

R5's E3 exit asks `rumi-step` to match OCCT "on the fixtures and 90% of the corpus", and there is no corpus: only the
10 hand-made and Onshape fixtures in `fixtures/step/` (`fixtures/` is about 2.4 MB). E0-05 caps what lives in the repo
at 5 MB and sends the rest to a checksummed fetch. The candidate source is the NIST MBE PMI test cases,
`NIST-PMI-STEP-Files.zip` (https://www.nist.gov/document/nist-pmi-step-files): 13,976,599 bytes, sha256
`8fa78429e6d8d9b0d7681d223b6aa9ec98c3772185c55b1a0e3679b21c181911` (re-downloaded 2026-10-30), 33 STEP files (11
geometry-only AP203 parts, 5 AP203 with PMI, 17 AP242). NIST publishes them for use "without any restrictions", and
every `FILE_NAME` has an empty `originating_system`, so no CAD vendor's name or terms travel with them. CI is off
(`CLAUDE.md`), so the corpus runs by hand.

## Decision

1. **Source.** The NIST MBE PMI archive above, pinned by url, size and sha256. The licence line is recorded in
   `fixtures/corpus.toml` with the date it was read.
2. **Committed tier.** Eight geometry-only files go in `fixtures/step/nist/`, 2,034,597 bytes, which with today's
   fixtures stays under 5 MB (about 4.5 MB). The 3 geometry-only files left out are CTC 2 rc (1.15 MB), CTC 4 rd
   (0.79 MB) and FTC 8 rc (0.45 MB); they are in the fetched tier. Each committed file has its `<stem>.oracle.json`
   and `<stem>.mass.json` from `rumi_mesh_gmsh::step_import`, as the existing fixtures do, so the default
   `cargo test` scores them with no network.
3. **Fetched tier.** The whole archive (33 files) is downloaded into the gitignored `fixtures/fetched/` by
   `tools/corpus/fetch.py`, which uses only Python's standard library (`urllib.request`, `hashlib`, `zipfile`,
   `tomllib`), as `tools/oracle-onshape/mass.py` does. It refuses a checksum mismatch and every unknown argument. The
   scoreboard runs on it by hand under `RUMI_CORPUS`.
4. **Manifest.** `fixtures/corpus.toml` holds the source (url, size, sha256, terms) and one sha256 per file of both
   tiers, so a changed file is caught whichever tier it is in.
5. **Considered, not adopted.** The ABC dataset (E1-08's 200 models) and Onshape public documents: a second source
   is a later row if the user wants one after the NIST verdict. ABC's licence and Onshape's terms are not verified
   by this ADR.

## Consequences

- The corpus is real and checksummed with no new dependency and no licence question; the committed tier gives the
  default test run a regression set offline.
- NIST models are mechanical test parts, not optical housings, so they say little about free-form surfaces. 29 of 33
  files are refused by the reader today (planner's premise check), so the first scoreboard is mostly a coverage map.
- A fetch needs the network once per clone; `fixtures/fetched/` is never committed, so a clone without it scores
  the committed tier only.
- `agent_docs/testing/README.md` "Corpus policy" (nightly `corpus.yml`, a 20-model PR smoke run) is stale: CI is
  off. It is rewritten by M3's docs item (#1463), after the fetch lands.
- Revisit if the archive's url or terms change, if the NIST models prove unrepresentative of the STOP use, or when
  a second source is wanted.

## Verdict

M1 of plan #1449 built the committed tier as decided: the 8 geometry-only NIST files in `fixtures/step/nist/`
(2,034,597 bytes), each with its `<stem>.oracle.json` and `<stem>.mass.json` written by
`rumi_mesh_gmsh::record_oracle` from an OCCT `step_import` run, and scored offline by
`crates/rumi-step/tests/corpus.rs` (`committed_tier_scores`) in the default `cargo test`. OCCT reads all 8; rumi
refuses all 8 with a typed `Error` (4 `Units`, 3 `Unsupported` `ADVANCED_BREP_SHAPE_REPRESENTATION`, 1 `PcurveFit`),
none reads and mismatches. Every `FILE_NAME` has an empty originating system, as the Context says. Go (user, #1505).

Decision as built: points 2 and 5 unchanged. Points 1, 3 and 4 (`fixtures/corpus.toml` with the licence line,
`tools/corpus/fetch.py` and the fetched tier) are built by M3 of the same plan (#1462); until then the source and
terms are recorded in `fixtures/README.md` and `agent_docs/knowledge/06-licenses.md`.

## Amendment: score_model's box tiers (CR #1645)

`score_model` (`crates/rumi-step/tests/corpus.rs`) changed two things in how the corpus compares bounding boxes,
and this amendment is the ADR-0011 note for the changed test tolerance:

- The analytic tier compares each coordinate within `max(ORACLE_BBOX, ORACLE_BBOX_REL x extent)`, not within
  `ORACLE_BBOX` alone, because Gmsh's pad grows with the box (CR #1636 on #1637, #1638).
- A solid with a `TOROIDAL_SURFACE` face is scored in the tessellation tier, beside `B_SPLINE_SURFACE_WITH_KNOTS`,
  because OCCT's `bbox` for a torus is a loose bound (CR #1631 on #1632, #1633).

Spec E3-06 ("Summary and the oracle comparison") and the doc of `ORACLE_BBOX_TESS` say the same. The decision of
points 1 to 5 is otherwise unchanged.
