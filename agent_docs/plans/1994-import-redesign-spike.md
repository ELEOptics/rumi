# Plan [#1994]: Import redesign spike

Status: done 2026-11-13
Branch: `plan/1994-import-redesign-spike` PR: [#2003] Depends on: none Roadmap: `agent_docs/roadmap.md`, row AD

## Problem

Four reader rows (Y, Z, AA, AC) added case rules one at a time and each ran about four times its planned items. ADR-0042
(`proposed`) argues the refusals are parameter-space artefacts (seams, poles, period wraps from turning analytic surfaces
into NURBS) and gap gates, and proposes three parts. Nothing is built on it until a spike measures it. The user chose the
`spike` option and its questions 1 and 2 (roadmap row AD, 2026-11-11). This plan answers them with scratch code outside the
tree and ends in a Verdict section in ADR-0042 and one escalation for the user's verdict per part and R5's bar.

## Outcomes

A spike (`workflow.md`, Work items): no production code, no test or `rumi-core::tolerance` constant changed. Each probe runs
through `agent_docs/plans/1994-import-redesign-spike/run.sh <question>`, which exports a pinned base sha with `git archive` into a
scratch directory under `$TMPDIR`, applies the folder's patches there, and runs the probe in `--release` against
`fixtures/fetched/nist` (the 33 files) and the Cooke. A re-run compares the printed tables at the recorded head.

Oracle: OCCT through the pinned Gmsh 4.15.2 (`record_oracle`'s `.oracle.json` and `.mass.json`), never rumi code.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | Question 1 (part 3) answered: for each file `read` refuses and `read_healed` matches, its widened edges, largest gap, loop closure and the vertices healing moved (a file where healing moved a vertex is named healed, not ungated); the count that would read with no gate; each file's largest gap over `MESH_CHORD`; the count of today's matched files whose largest widened gap exceeds `MESH_CHORD` (AA's Facts: three) | given the fetched tier recorded on this Mac, when the orchestrator runs `run.sh q1` at the recorded head, then it prints the table on the item's issue comment, row for row | `reference` OCCT via Gmsh 4.15.2 (the match); `measurement` the gaps | manual re-run, M1 acceptance (spike) |
| O2 | Question 2 (parts 1 and 2) answered: on every analytic face of the 33 files and the Cooke, the unwrapped loops' turn counts, closure residuals and failures (face, reason); each all-analytic solid's area by Green's theorem against `.mass.json`, beside the current reader's residual; per analytic case rule of rows Y to AA (torus fillet, apex cone, seamless cylinder and torus, cases A and B), the faces it fires on and whether it falls away | given O1's setup, when the orchestrator runs `run.sh q2`, then the three tables match the issue comments | `reference` `step_import` area (`.mass.json`); `closed-form` the integer turn count | manual re-run, M2 acceptance |
| O3 | Two seeded defects a STEP file can carry (a face given its neighbour's surface; a flipped `ORIENTED_EDGE` or `FACE_BOUND` orientation, 3D gap zero), each recorded as flagged or not by the gap over the chord, by question 2's checks, and by the OCCT comparison | given `seed.py`'s two edited copies of a committed-tier file, when the orchestrator runs `run.sh seeded`, then it prints the 2 × 3 flagged table on the issue | `fixture` the seeded copies, the edit named by `seed.py` | manual re-run, M2 acceptance |
| O5 | Parts 1 and 2's premise checked beyond NIST: on the user's STEP exports from other CAD systems in `fixtures/fetched/thorlabs/` (gitignored), ADR-0042's census (faces by surface type, edges by curve type, per originating system from `FILE_NAME`) and question 2's loop check (turns, closure, failures) | given that folder, when the orchestrator runs `run.sh census fixtures/fetched/thorlabs`, then it prints the census and loop table per originating system on the issue, files named only by the label the user gives | `measurement` the census by entity reference; `closed-form` the integer turn count | manual re-run, M2 acceptance |
| O4 | ADR-0042 has a Verdict section with both questions' numbers (date, machine, head, Gmsh version, commands) and the user has answered one escalation: part 3 go or drop; parts 1 and 2 go, drop, or the question 3 row first; R5's bar `count-healed`, `lower` or `wait`. It states the matched files over `MESH_CHORD` and, per part, which of the Cooke's 26 faces it changes | given the PR, when the user reads ADR-0042 and the escalation, then each claim cites an issue comment's table, and `git diff --stat` against the base shows only the plan file and folder, ADR-0042 and the roadmap | `user` the verdict | M2 review and the escalation |

## Non-goals

- ADR-0042's question 3 (the mesher cutting a full-turn face on its sampled boundary) and `triplet`'s mass residual with
  exact trims: prototype edits to `rumi-mesh-surf`, `rumi-brep`, `rumi-nurbs`; a follow-up row if parts 1 and 2 are go (the user, 2026-11-11).
- A pcurve one period off: an argument in the Verdict, not a run (no file carries a pcurve; part 2 recomputes the period).
- A per-point comparison with Gmsh's parametrization (roadmap review 2026-11-11 finding 9, rejected).
- Accepting or dropping ADR-0042, editing Facts (the orchestrator adds one pointer line when it ticks the row), any code in `crates/`.
- A new baseline scoreboard run (finding 1): `git diff --stat` on the reader's paths says whether the newest one stands.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#1933] | related | pole membership in `topology.rs` vs `pcurve.rs`: moot only if parts 1 and 2 are built (follow-up row) |
| [#1973], [#1975] | related | AC's `closed_seam_trims` / `plan_band_split` backlog: code this spike does not edit |
| [#1658] | related | `EDGE_CURVE` helper: code this spike does not edit |

No issue is absorbed or superseded: the spike changes no code.

## Constraints and assumptions

- `Quadric` and `coords` are `pub(crate)` (`crates/rumi-step/src/geometry.rs:1029`, `:1109`) and `widening_of` lives in
  `tests/corpus.rs:71`, so a probe compiles inside a scratch copy of `rumi-step` (patches applied by `run.sh`), never as an
  example in the tree. The `.rs` and `.patch` files under `agent_docs/plans/` are outside `SRC_RE` (`scripts/workflow.env`).
- The user's other-system exports (O5) are in `fixtures/fetched/thorlabs/` on Isaacs-MacBook-Pro (gitignored, as the
  fetched tier is; four SolidWorks exports) and stay out of every commit and comment: only counts and the user's labels
  are published.
- The fetched tier is not on this Mac: item 1 rsyncs `mini1:~/code/ELEOptics/rumi/fixtures/fetched/nist/` (ssh host
  `mini1`; 33 `.stp`, 65 records, checked 2026-11-12), MacMini1's `fixtures/fetched/nist` (the `.stp` files and the
  `.oracle.json` and `.mass.json` records AA's final scoreboard read, re-records included) into the gitignored
  `fixtures/fetched/nist` here, and checks each `.stp`'s sha256 against `fixtures/corpus.toml` (the user, round 1).
  Neither path calls Onshape: `record_oracle` is Gmsh (`crates/rumi-mesh-gmsh/examples/record_oracle.rs`).
- A refused solid has no reader residual; its probe area is held to the scoreboard's own match bound (`rel` in
  `tests/corpus.rs:280`).
- The row is pinned to this Mac and this Mac is not on the `Director:` line, so `/orchestrate` runs here by hand.
- Timebox: one worker session per item; the row stops at 24 items (Kill criteria, AD / R5).

## Decisions

- ADR-0042 (`proposed`): gains a Verdict section, edited not superseded. ADR-0041 (`read_healed`, no ceiling), ADR-0002 (clean room: OCCT only as a binary), ADR-0034 (corpus tiers).
- Core changes: ADR-0042's file (Core: `agent_docs/adr/`), approved with this plan. No other.

## Milestones

`<folder>` is `agent_docs/plans/1994-import-redesign-spike/`. `run.sh <name> [args]` is generic: it exports the pinned
`BASE` sha (written in `run.sh` by item 1, not `HEAD`) with `git archive` into `$TMPDIR`, copies the folder's `*.rs`
into the scratch `crates/rumi-step/src/`, applies the patches `<name>.deps` lists in order from the working tree, and
runs `<name>.cmd` with an absolute `RUMI_CORPUS`, the real repo's Gmsh venv on `PATH` and a persistent
`CARGO_TARGET_DIR`. Seeded and scratch STEP copies live under `$TMPDIR`, never `fixtures/`.

### M1: Question 1 ✅ done 2026-11-12 GitHub: `P1994 M1: Question 1`

Demo: `run.sh q1` prints O1's table at `BASE`. Proves: O1

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1995] | Harness and fetched tier: `run.sh`; `rsync mini1:~/code/ELEOptics/rumi/fixtures/fetched/nist/` here; each `.stp`'s sha256 against `fixtures/corpus.toml`; the reader paths' `git diff --stat` against the newest final scoreboard; the unpatched scoreboard (`run.sh baseline`, the printing test only, since `scoreboard_is_the_committed_tier` fails on the fetched directory) reproduces Facts' matched and healed counts and print lines | `git archive` of a pinned `BASE` into `$TMPDIR` because `Quadric` is `pub(crate)`, the row keeps sources in the plan folder and workers never commit, so `HEAD` moves under the patches; considered `git worktree add --detach`, which registers a tree in the repo the director reads. Copying the tier because it keeps the records AA's scoreboard read (user); considered `fetch.py` and `record_oracle` afresh, which can differ from re-recorded files | `<folder>/run.sh`, `<folder>/README.md` | none (spike); stop: a sha256 mismatch, or the baseline differs from Facts |  |
| [#1996] | Question 1's print: per healed-column file, `widening_of` on the healed model, the vertex widenings, `HealReport`'s moved vertices, and each loop's closure gap (`Widened` carries only edges and vertices, so the patch prints the gap where the scratch `topology.rs` computes it); the same print on the Cooke, its widened edges mapped to faces (the escalation's part 3 faces); the print also runs on a bare file through `read_healed`, with no record (item 6 uses it) | patches to the scratch `tests/corpus.rs` and `topology.rs` because the scoreboard already computes the healed column and the closure gap is a private local (findings 7, 8); considered a new probe binary, which re-implements the match | `<folder>/q1.patch`, `<folder>/q1.cmd` | O1 re-run | [#1995] |
| [#2008] | The README lists `q1` with `run.sh q1 <file>` and `RUMI_Q1_COOKE_ONLY=1` (CR [#2007], stale doc) | edit the line in place because the table already names each probe; considered deleting the line, which loses the "arrives with its item" hint | `<folder>/README.md` | none (doc); `scripts/check.sh --fast` | [#1996] |
| [#2018] | `run.sh` applies patches with plain `git apply` (no `patch -p1` fallback, no `2>/dev/null`); `q1 <file>` accepts a path relative to the caller (CR [#2017], backlog [#2011]) | drop the fallback because `BASE` is pinned, so a fuzzy hunk means a stale patch; considered `patch --fuzz=0`, which still hides git's reason. Resolve the path in `q1.cmd` because `run.sh` stays generic; considered resolving every argument in `run.sh` | `<folder>/run.sh`, `<folder>/q1.cmd`, `<folder>/README.md` | none (spike); a relative `q1 <file>` run and a broken patch copy stop | |
| [#2019] | `q1.patch`: faces and moved vertices keyed by solid (CR [#2016]); no-gate count split by moved vertices ([#2012]); edge-only chord count ([#2013]); closure limit printed, label `fitted periodic loops` ([#2014]); `RUMI_Q1_COOKE_ONLY=1` only ([#2015]) | one item because all five are print changes in one patch and need one 9-minute re-run; considered five items | `<folder>/q1.patch` | O1 re-run | [#2018] |
| [#2023] | `run.sh` applies with `GIT_CEILING_DIRECTORIES` ([#2020]); `q1.patch` prints closure limit `none` for no loops or no ceiling ([#2021]) and drops `largest_edge` ([#2022]) | one item because the three are one line each in two files and need one re-run; considered three items | `<folder>/run.sh`, `<folder>/q1.patch` | O1 re-run | |

### M2: Question 2, the seeded defects and the Verdict ✅ done 2026-11-13 GitHub: `P1994 M2: Question 2 and Verdict`

Demo: `run.sh q2`, `run.sh seeded` and `run.sh census <dir>` print O2's, O3's and O5's tables; ADR-0042's Verdict
(O5's census per originating system included) and the escalation. Proves: O2, O3, O5, O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1997] | Question 2's loops: per analytic face, `coords` unwrapped around each loop, turns, closure residual, failures; per file, the count of all-analytic solids. The probe redoes what `topology` does before a refusal: the `SURFACE_CURVE` / `SEAM_CURVE` unwrap, vertex points and `EDGE_CURVE` `same_sense`, `ORIENTED_EDGE` against the bound's sense, `VERTEX_LOOP` bounds | a plain `ad_probe.rs` copied into the scratch `src/` with a one-line `pub mod` patch, walking loops through `Geometry::curve` and `quadric`, because a refused file still has faces to measure and a plain file keeps rustfmt and a readable diff; considered hooking `topology::read`, which stops at the first refusal | `<folder>/ad_probe.rs`, `<folder>/q2.patch` (+ `q2.cmd`) | O2 re-run | [#1995] |
| [#1998] | Question 2's areas: per face, the line integral of the surface's closed-form 1-form over its unwrapped loops (plane `u dv`; cylinder `r u dv`; cone, sphere and torus the antiderivative in `v` of their area element, times `du`), oriented by `FACE_BOUND`'s flag and the face's `same_sense`; a full-turn loop closes on the period, a pole face on its known pole row; a face whose loop fails is omitted and counted, and its solid is `not measured`; summed per all-analytic solid against `.mass.json`, beside the reader's residual (a refused solid: the scoreboard's `rel`) | Green's theorem on all-analytic solids because the row names it and `.mass.json` is the approved oracle (finding 5); considered per-face OCCT areas from a scratch Gmsh script (`occ.getMass(2, tag)`), which measures mixed solids too but adds an oracle and a face-tag mapping (user) | `<folder>/ad_probe.rs`, `<folder>/README.md` (`q2`'s switches, from #1997) | O2 re-run; stop: an all-analytic solid's residual worse than the reader's (kill signal) | [#1997] |
| [#1999] | The case-rule count: the six analytic case rules' faces, joined with items 3 and 4; each rule `falls away`, `stays` or `not measured (mixed solids only)`; the kill check counts measured rules (fewer than half fall away), and fewer than 3 measurable rules is itself the kill criterion's "cannot be answered" | a counter at each rule's entry in the scratch `topology.rs` because the rule names its face there; considered matching faces by shape after the fact, which guesses which rule fired | `<folder>/cases.patch` (+ `cases.cmd`) | O2 re-run; stop: the kill check | [#1998] |
| [#2027] | `ad_probe.rs` extrapolates a face's area only from the levels whose turn counts equal the finest level's, and prints the faces whose turn count depends on the level (CR [#2025], review of [#1999]) | keep the agreeing levels because a level with another turn count measures another loop; considered the sign flip, which keeps its quadrature error | `<folder>/ad_probe.rs` | O2 re-run | [#1998] |
| [#2028] | `cases.patch` de-duplicates per (rule, face), fires case B on the unwrapped `u` straddling 0, and prints each verdict at `IMPORT_COOKE` and at the declared uncertainty with three area readings (CR [#2026], review of [#1999]) | the unwrapped straddle because it is the situation the spec names; considered fixing the smallest-arc test, which fails on faces spanning π or more | `<folder>/cases.patch` | O2 re-run | [#2027] |
| [#2000] | The seeded defects: two copies under `$TMPDIR`, each run through item 2's bare-file print, item 3's loops and item 4's area against the original's `.mass.json`, and `record_oracle` against the original's record; cells `flagged`, `not` or `refused(<error>)` | `seed.py` edits the smallest committed-tier file with a cylinder beside a plane because the row asks for all three detectors on a defect with a named source; considered hand-edited STEP copies, which leave no source | `<folder>/seed.py`, `<folder>/seeded.cmd` | O3 re-run; stop: a defect flagged by neither the gap nor question 2's checks (kill signal) | [#1996], [#1998], [#2027] |
| [#2001] | Other systems' exports: the census, first reproducing ADR-0042's table on the committed tier and the Cooke (1278 / 1248 / 30; 26 / 18 / 8), then with item 3's loop check on the user's folder, per originating system | `run.sh census <dir>` reusing `ad_probe`'s loop walk and `corpus.rs`'s `originating_system`, because the census needs no reader and both exist; considered OCCT records and areas for these files too, which adds `record_oracle` runs the premise does not need | `<folder>/ad_probe.rs`, `<folder>/census.patch` (+ `census.cmd`), `<folder>/README.md` (the `cases` and `census` rows, CR [#2024]) | O5 re-run; stop: the calibration differs from ADR-0042's table | [#1997] |
| [#2002] | ADR-0042's Verdict (links to the plan folder as reference-style GitHub URLs: the ADR is built from `dev_docs/adr/`) and the escalation | forced (row AD exit: one escalation, per part, with R5's bar) | `agent_docs/adr/0042-import-topology-analytic-surfaces-measured-gaps.md` | full `scripts/check.sh` green (the site build); stop: the user's answer | [#1999], [#2000], [#2001] |
| [#2041] | `ad_probe.rs` reads the Cooke's reader area at `IMPORT_COOKE`; `files()` takes any-case extensions; the census panic names no path ([#2037], [#2040]) | one item because both are small edits to one file; considered two items | `<folder>/ad_probe.rs` | O2 re-run | [#2002] |
| [#2042] | `census.patch` builds the total from the per-system rows; `cases.patch` runs the reader once per file and drops dead lines ([#2038], [#2039]) | reuse the per-system rows and one reader run because neither depends on what is recomputed; considered caching inside `probe` | `<folder>/cases.patch`, `<folder>/census.patch` | O2, O5 re-run | [#2041] |
| [#2043] | `seed.py` prints widening and loop-closure gap as two columns; the Verdict says part 3's loop-closure distance flags the flipped copy, words the surface copy's record-free flag and the round-off counts as measured (CR [#2032], [#2033] to [#2036]) | correct the Verdict where the measurement contradicts it because ADR-0042:61 puts loop-closure distance in part 3's report; considered keeping widening as "the gap" | `<folder>/seed.py`, `agent_docs/adr/0042-import-topology-analytic-surfaces-measured-gaps.md` | O3 re-run; full `scripts/check.sh` | [#2042] |
| [#2047] | `census.patch`'s file-read panic prints no path (CR [#2044]) | the same message as `ad_probe.rs` because both guard the same private folder; considered a counter of unreadable files | `<folder>/census.patch` | O5 re-run | |
| [#2048] | `seed.py`'s non-closure regex is #2035's pattern; ADR-0042:202-203 states the round-off count as lines 196 and 218 do ([#2045], [#2046]) | #2035's pattern because it rejects both closure messages; considered `re.I` with a fixed lookahead | `<folder>/seed.py`, `agent_docs/adr/0042-import-topology-analytic-surfaces-measured-gaps.md` | O3 re-run; full `scripts/check.sh` | [#2047] |
| [#2049] | `cases.patch`'s file-read panic prints no path (review M2 round 3) | the same message as the other two reads; considered leaving it, since `cases` never lists the private folder by default | `<folder>/cases.patch` | O2 re-run | |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A patch no longer applies when AC merges into `main` | a re-run fails | `run.sh` pins `BASE`; re-runs use it |
| The other systems' exports are mostly B-spline faces | parts 1 and 2 reach few real parts (ADR-0042's revisit clause) | O5 measures it; the Verdict states it per originating system |
| A question needs a prototype edit the row leaves out | kill signal | escalate (Kill criteria, AD / R5) |

## Change log

- 2026-11-12 draft from row AD.
- 2026-11-12 round 1 (user): issues all related; 7 items in 2 milestones; a refused solid's probe area is held to the
  scoreboard's match bound; fetch: "Can we fetch the files from Mini1 so we avoid API calls to Onshape?" (item 1 copies
  MacMini1's tier; neither path calls Onshape, `record_oracle` is Gmsh).
- 2026-11-12 round 2 (user): copy over "SSH is already setup as mini1"; pre-mortem "Too narrow a corpus".
- 2026-11-12 round 3 (user): "+1 item: your exports": O5 and M2 item 7, a census and loop check on the user's
  other-system exports (8 items; a deviation from row AD's scope, decided by the user).
- 2026-11-12 critique (plan critic, claude-fable-5-1), 13 findings, all applied except the alternative of finding 4's
  table row for item 4: loop closure printed from the scratch `topology.rs` (1); a rule on mixed solids only is
  `not measured` and the kill check counts measured rules (2); item 4 names its 1-forms, poles and orientation (3); the
  seeded copies run on bare files against the original's records, under `$TMPDIR` (4); `run.sh` pins `BASE`, filters the
  printing test, passes absolute paths and a persistent target dir, and is generic (5, 11); the Cooke's widened edges
  mapped to faces (6); kill stops on items 4, 5 and 6 (7); the exports folder asked at approval (8); the baseline must
  reproduce Facts (9); the Verdict links by GitHub URL and its test is the full gate (10); item 3 lists what the probe
  redoes and is a plain `.rs` (12); the census calibrates on ADR-0042's table (13). Contested, for the approval: item 4,
  per-face OCCT areas from a scratch Gmsh script instead of Green's theorem on all-analytic solids only.
- 2026-11-12 approval (user): item 4 stays Green's theorem on all-analytic solids; the plan approved, 8 items in 2
  milestones; issues [#1995] to [#2002].
- 2026-11-12 (user): the exports are four STEP files, moved from `CAD Files/` to `fixtures/fetched/thorlabs/`
  ("They should be moved into the fixtures directory"); the planner chose the gitignored tier, so nothing is committed.
- 2026-11-12 orchestrator: stale doc from [#1996] (the README names only `baseline`) filed as CR [#2007], accepted (a
  doc outside Core), item [#2008] in M1.
- 2026-11-12 orchestrator: review M1 round 1 (code-reviewer, claude-opus-5-5): 2 blocking, filed as CRs [#2016] and
  [#2017], both accepted (plan-folder scratch code, no invariant); 5 backlog, filed as [#2011] to [#2015], all small and
  in files M1 changed, so pulled into M1. Items [#2018] (`run.sh`, CR [#2017], [#2011]) and [#2019] (`q1.patch`, CR
  [#2016], [#2012] to [#2015]).
- 2026-11-12 interactive: backlog [#2011] to [#2015] into M1 (row: milestone work within the plan).
- 2026-11-12 orchestrator: review M1 round 2: 0 blocking, CRs [#2007], [#2016], [#2017] resolved; 3 backlog, filed as
  [#2020] to [#2022], small and in files M1 changed, so pulled into M1 as item [#2023]. Breaker counts: round 1 7 (2 + 5
  pulled in), round 2 3 (0 + 3).
- 2026-11-12 orchestrator: review M1 round 3: 0 blocking, nothing pulled in; CRs [#2007], [#2016], [#2017] resolved. M1
  ticked; the demo is the user's (O1's acceptance is a manual re-run).
- 2026-11-12 M1 demo (user): "Go, start M2".
- 2026-11-12 orchestrator: [#1998] also lists `q2`'s switches in the README (`run.sh q2 <file>`, `RUMI_Q2_FACES`), which
  [#1997]'s worker noted outside its Files; folded in, not a separate item.
- 2026-11-12 [#1998] kill check (user): "I don't think the kill signal applies here, and the errors here are small". It fired
  formally on 6 of 21 all-analytic solids: five at round-off (1e-15 to 1e-12), and `ftc_06_rd`, Green 2.4e-9 against
  the reader's 3.2e-10, both under the 1e-2 bar. Not a kill; M2 continues. The Verdict states the six.
- 2026-11-13 orchestrator: stale doc from [#1999] (the README has no `cases` row) filed as CR [#2024], accepted, folded
  into [#2001], which edits the same table.
- 2026-11-13 review of [#1999] in a separate reviewer session (user-run): holds with caveats; no kill under any reading
  with a round-off floor. Probe defects filed as CRs [#2025] (a hemisphere's area from a level with the wrong turn
  count; item [#2027]) and [#2026] (de-duplication per route, case B's arc, the closure limit; item [#2028]), both
  accepted (plan-folder scratch code). [#2000] runs after [#2027]. The caveats for the Verdict are on [#2002].
- 2026-11-13 ADR-0042 verdict (user), on the Verdict ([#2002], 8992567): "go3, question3, count-healed". Part 3: go,
  built in a follow-up row (its test changes need ADR-0011 and `tests-changed-approved`). Parts 1 and 2: question 3
  as a prototype row first. R5's bar: count the healed column once part 3 makes it the read (30 of 32 measured).
  ADR-0042 stays `proposed`; the follow-up rows are `/roadmap`'s.
- 2026-11-13 orchestrator: review M2 round 1 (code-reviewer, claude-opus-5-5): 1 blocking, CR [#2032] (accepted): the
  Verdict said the gap measure flags neither seeded defect, but part 3's loop-closure distance (201 mm) flags the
  flipped copy; the "not" on [#2000] was the orchestrator's hand edit. The user is told, since they decided on that
  text. 8 backlog, [#2033] to [#2040], all small and in M2's files, pulled into M2 as [#2041], [#2042], [#2043].
  Breaker count: round 1, 9 (1 + 8).
- 2026-11-13 (user), told of CR [#2032]'s correction (part 3's loop-closure distance flags the flipped copy): "Verdict
  stands". go3, question3, count-healed hold.
- 2026-11-13 orchestrator: [#2043]'s README line for `seeded` ("2 x 3") was stale after the two gap columns; fixed in
  [#2043]'s commit, README added to its Files (one line, a doc outside Core).
- 2026-11-13 orchestrator: review M2 round 2: 1 blocking, CR [#2044] (accepted: `census.patch` still printed a private
  file's path; #2041's done comment overstated its fix and is corrected); CRs [#2024], [#2025], [#2026], [#2032]
  resolved; 2 backlog, [#2045] and [#2046], pulled into M2. Items [#2047], [#2048]. Breaker counts: round 1, 9;
  round 2, 3.
- 2026-11-13 orchestrator: review M2 round 3: 0 blocking, CRs [#2024], [#2025], [#2026], [#2032], [#2044] resolved; 1 backlog
  (the last path in a panic, `cases.patch`), pulled into M2 as [#2049]. Breaker counts: 9, 3, 1.
- 2026-11-13 orchestrator: review M2 round 4: 0 findings, nothing pulled in; all CRs resolved. M2 ticked; the demo is the user's
  (O4's oracle is `user`).
- 2026-11-13 M2 demo (user): "Go, finish the plan".
- 2026-11-13 orchestrator: plan end. `catchup.sh` merged `origin/main` (row AC's reader-coverage changes, 60 commits) as
  `roadmap` (the roadmap resolved by rule). The spike's numbers stay pinned at `BASE` e1450ff, before AC's reader
  changes. `CLAUDE.md` commands re-verified: every path and script it names exists, `rumi` and the three `rumi-mcp-*`
  binaries are the workspace's, the Gmsh venv is in place, and `scripts/check.sh` (full and `--fast`) and
  `cargo test --workspace` ran on every push. 20 work items (6 planned, cap 24). Status done; roadmap row AD done.

[#1658]: https://github.com/ELEOptics/rumi/issues/1658
[#1933]: https://github.com/ELEOptics/rumi/issues/1933
[#1973]: https://github.com/ELEOptics/rumi/issues/1973
[#1975]: https://github.com/ELEOptics/rumi/issues/1975
[#1994]: https://github.com/ELEOptics/rumi/issues/1994
[#1995]: https://github.com/ELEOptics/rumi/issues/1995
[#1996]: https://github.com/ELEOptics/rumi/issues/1996
[#1997]: https://github.com/ELEOptics/rumi/issues/1997
[#1998]: https://github.com/ELEOptics/rumi/issues/1998
[#1999]: https://github.com/ELEOptics/rumi/issues/1999
[#2000]: https://github.com/ELEOptics/rumi/issues/2000
[#2001]: https://github.com/ELEOptics/rumi/issues/2001
[#2002]: https://github.com/ELEOptics/rumi/issues/2002
[#2003]: https://github.com/ELEOptics/rumi/issues/2003
[#2007]: https://github.com/ELEOptics/rumi/issues/2007
[#2008]: https://github.com/ELEOptics/rumi/issues/2008
[#2011]: https://github.com/ELEOptics/rumi/issues/2011
[#2012]: https://github.com/ELEOptics/rumi/issues/2012
[#2013]: https://github.com/ELEOptics/rumi/issues/2013
[#2014]: https://github.com/ELEOptics/rumi/issues/2014
[#2015]: https://github.com/ELEOptics/rumi/issues/2015
[#2016]: https://github.com/ELEOptics/rumi/issues/2016
[#2017]: https://github.com/ELEOptics/rumi/issues/2017
[#2018]: https://github.com/ELEOptics/rumi/issues/2018
[#2019]: https://github.com/ELEOptics/rumi/issues/2019
[#2020]: https://github.com/ELEOptics/rumi/issues/2020
[#2021]: https://github.com/ELEOptics/rumi/issues/2021
[#2022]: https://github.com/ELEOptics/rumi/issues/2022
[#2023]: https://github.com/ELEOptics/rumi/issues/2023
[#2024]: https://github.com/ELEOptics/rumi/issues/2024
[#2025]: https://github.com/ELEOptics/rumi/issues/2025
[#2026]: https://github.com/ELEOptics/rumi/issues/2026
[#2027]: https://github.com/ELEOptics/rumi/issues/2027
[#2028]: https://github.com/ELEOptics/rumi/issues/2028
[#2032]: https://github.com/ELEOptics/rumi/issues/2032
[#2033]: https://github.com/ELEOptics/rumi/issues/2033
[#2034]: https://github.com/ELEOptics/rumi/issues/2034
[#2035]: https://github.com/ELEOptics/rumi/issues/2035
[#2036]: https://github.com/ELEOptics/rumi/issues/2036
[#2037]: https://github.com/ELEOptics/rumi/issues/2037
[#2038]: https://github.com/ELEOptics/rumi/issues/2038
[#2039]: https://github.com/ELEOptics/rumi/issues/2039
[#2040]: https://github.com/ELEOptics/rumi/issues/2040
[#2041]: https://github.com/ELEOptics/rumi/issues/2041
[#2042]: https://github.com/ELEOptics/rumi/issues/2042
[#2043]: https://github.com/ELEOptics/rumi/issues/2043
[#2044]: https://github.com/ELEOptics/rumi/issues/2044
[#2045]: https://github.com/ELEOptics/rumi/issues/2045
[#2046]: https://github.com/ELEOptics/rumi/issues/2046
[#2047]: https://github.com/ELEOptics/rumi/issues/2047
[#2048]: https://github.com/ELEOptics/rumi/issues/2048
[#2049]: https://github.com/ELEOptics/rumi/issues/2049
