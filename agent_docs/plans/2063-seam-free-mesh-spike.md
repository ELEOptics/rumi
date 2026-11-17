# Plan [#2063]: Seam-free mesh spike

Status: done 2026-11-16
Branch: `plan/2063-seam-free-mesh-spike` PR: draft, opened at publish (the orchestrator writes its number) Depends on: none Roadmap: `agent_docs/roadmap.md`, row AF

## Problem

ADR-0042's parts 1 and 2 (analytic surfaces in their own parameters, trims with no fitted curve) wait on its question 3:
can `rumi-mesh-surf` cut a full-turn face on its sampled boundary, so the B-rep carries no seam edge, and do face and
edge counts still match OCCT's? AD's Verdict (caveat 6) left the seamless cylinder and torus rules "falling away in the
probe and still needed in the code" until this is run. The user chose `question3` on AD's Verdict (2026-11-13): this
spike first, then go or drop for parts 1 and 2 (the "Analytic surfaces" row).

## Ground truth (2026-11-14, `fff63b8`, Isaacs-MacBook-Pro)

What dropping the seam hits today, in the order a file meets it:

| Where | Today | So the copy's patch must |
| -- | -- | -- |
| `rumi-step` `periodic_surface` (`topology.rs:2590`, the refusal at `:2605`, CR [#918]) | refuses a seamless whole turn, `Unsupported`, because with no seam the cut angle `u0` has no anchor (`:2625`) | pass it, with a stated anchor: the first rim vertex's angle |
| `rumi-step` `finish_face` (`topology.rs:1285`) | with no declared outer bound, picks the outer loop by signed `(u, v)` area; two full-turn rims both have about 0, so `OuterBound`. `boss.step`'s faces and the sphere arrive as one bound | split a bound, once its seam trims are gone, into one loop per run that closes by a whole period, and take loop 0 as the outer (`LoopKind` is read only at `face.rs:65`, to seed holes) |
| `rumi-validate` `LoopClosure` (`brep/trims.rs:41`); `rumi-brep` `build()` (`builder.rs:476`, CR [#1728]) | a loop of one closed circle ends a whole period from its start: refused, and never widened (a gap of half a period or more is skipped), so `builder.rs` needs no patch | accept a gap of ±P within the trim's `ParamTol` at exactly one junction of a loop whose total travel in that direction is ±P (ADR-0042 part 2's integer test); a loop that winds twice or is open still fails |
| `rumi-mesh-surf` `face::triangulate` (`face.rs:27`) | each loop must be a closed polygon in the unwrapped `(u, v)` plane; a seam works only because its two trims share one edge's samples (`node_of`, `face.rs:185`) | cut the face itself |
| `rumi_brep::mass` (`mass.rs:591`, `:815`) | Gauss-Green: on a face whose rims are circles the whole area comes from the seam trims; without them `face_sums` fails "not positive" | gain the cut's term (O3; the user, round 1) |
| `rumi-validate` `EulerPoincare`, `TrimSense`, `Referential`; `BrepBuilder` | need no seam: a seamless cylinder solid has V 2 − E 2 + F 3 − R 1 = 2; the sphere as two pole loops has V 2 − E 0 + F 1 − R 1 = 2, its edgeless trims are `Singular` (`brep/topology.rs:221`) and their vertices equal (`trims.rs:147`) | nothing |
| `rumi-step` `plan_split` (`topology.rs:871`, `:1909`) | splits a rim where a synthesised seam ends on it: the Cooke's 25 edges without seams are its 22 `EDGE_CURVE`s plus 3 such halves | stay as it is in `read_seam_free`, so the count rule applies as written; the split edges are printed per solid |

The three files:

| File | Full-turn analytic faces | Seam today | Meshes today (`mesh_fixture`) | OCCT record |
| -- | -- | -- | -- | -- |
| `sphere.step` | 1 sphere, a `VERTEX_LOOP`, no `EDGE_CURVE` | synthesised (`whole_sphere`, `topology.rs:1342`: a meridian and 2 pole trims) | yes: 6422 nodes, 12840 triangles | 1 face, 3 edges, 2 degenerate |
| `boss.step` | 1 cylinder (entity 423), 2 tori (entities 168 and 485), each with one bound: rim, seam, rim, seam | in the file (3 `SEAM_CURVE`) | **no**: `face 1: insert: TooSmall` (torus entity 168); no `rumi-mesh-surf` test meshes it | 10 faces, 19 edges, 0 degenerate |
| the Cooke | 8 cylinders, 1 cone (AD's Verdict names them) | synthesised (`synthesise_seam`, `topology.rs:2094`; fitted rims through `closed_seam_trims`, `:2292`) | yes at `IMPORT_COOKE`: 5 solids, 4078 nodes, 8140 triangles | 26 faces, 34 edges, 0 degenerate |

The count rule's arithmetic before any run: `sphere.step` 0 + 1 = 3 − 2; `boss.step` 16 + 3 = 19; the Cooke 25 + 9 = 34
(today's reader matches all three with its seams counted, so the rule holds if each full-turn face loses exactly one
edge). With the Cooke's 3 rim splits dropped as well it would read 22 + 9 = 31 against 34: the splits exist to match
OCCT's count, and the Verdict says so.

Other facts: the knot range of a periodic direction is the angle in radians (`geometry.rs:1142`); `face.rs` inserts
raw `(u, v)`, without spec E4-05 step 4's scaling ([#1178]); `TrimKind::Seam` is read only by `build()` and the
validator; rumi's counts are `summary.rs:37-65` (faces; distinct edges of trims that have one); `rumi-mesh-surf`'s
tests already read STEP through `rumi_step::read` (a dev-dependency); AD's harness
(`agent_docs/plans/1994-import-redesign-spike/run.sh`) pins a `BASE` 107 commits old and copies `*.rs` only into
`rumi-step`.

## Outcomes

A spike as AD was (`workflow.md`, Work items): no production code, no test or `rumi-core::tolerance` constant changed.
Each probe runs through `<folder>/run.sh <name>`, which exports the pinned `BASE` with `git archive` into a scratch
directory under `$TMPDIR`, applies the folder's patches there, and runs the probe in `--release`. A re-run compares the
printed tables at the recorded head.

"Full-turn face": a face on a cylinder, cone, sphere or torus whose bounds go once round a closed direction. A closed
B-spline band keeps its seam (ADR-0042 leaves B-spline faces alone).

**Count rule, fixed before the run:** on each named file, per solid, rumi's faces equal OCCT's, and rumi's edges plus
one per closed direction of each full-turn face equal OCCT's edges less its degenerate ones. A mismatch is a finding,
never reconciled by the probe. The reader's rim splits (`plan_split`) stay as they are in `read_seam_free` and are
printed per solid, so the rule is read as the row wrote it.

**Area bound, fixed before the run:** `|seam-free − reference| <= MESH_OCCT_REL * max(1, |reference|)`, the bound the
mesher's own test uses against OCCT (`crates/rumi-mesh-surf/tests/fixtures.rs:169`). No new constant.

**Per-face references, fixed before the run:**

| File | Face | Reference |
| -- | -- | -- |
| `sphere.step` | the sphere | today's mesher at `BASE`, and closed form 400π mm² (`sphere.py`: R = 10) |
| `boss.step` | cylinder (entity 423) | closed form 2π · 5 · 8 = 80π mm² (`boss.py`: R = 5 between the fillets at z = 6 and z = 14) |
| `boss.step` | convex torus (4, 1) | Pappus: 2π (4 + 2/π)(π/2) = 4π² + 2π mm² |
| `boss.step` | concave torus (6, 1) | Pappus: 2π (6 − 2/π)(π/2) = 6π² − 2π mm² |
| the Cooke | its 9 full-turn faces | today's mesher at `BASE` (the same build, the seam kept) |

Oracle: OCCT through the pinned Gmsh 4.15.2 (`.oracle.json`, `.mass.json`), `rumi-validate`'s checks and closed forms;
never the patched code.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `sphere.step` and `boss.step` mesh seam-free in the copy: each solid passes `Check::SURFACE`, each full-turn face's area is within the bound of its reference (node and triangle counts beside today's where today meshes), each solid's mesh area and volume are within the bound of OCCT's, and the count rule holds | given the copy at `BASE` with the folder's patches, when the orchestrator runs `run.sh q3 sphere boss`, then it prints the per-face, per-solid and count tables on the item's issue, row for row | `property` `rumi-validate` `Check::SURFACE`; `reference` OCCT via Gmsh 4.15.2 (`.oracle.json` counts, `.mass.json` area and volume); `closed-form` `sphere.py`, `boss.py`; `reference` today's mesher at `BASE` (sphere) | manual re-run, M1 acceptance (spike) |
| O2 | The Cooke's 9 full-turn faces likewise at `IMPORT_COOKE`, all 5 solids passing `Check::SURFACE`, the count rule per solid | given O1's setup, when the orchestrator runs `run.sh q3 cooke`, then the same three tables | `property` `Check::SURFACE`; `reference` OCCT (`.oracle.json`, `.mass.json`); `reference` today's mesher at `BASE` per face | manual re-run, M2 acceptance |
| O3 | `rumi_brep::mass` works on the seam-free B-rep in the copy: each solid of the three files has its area, volume and centroid beside today's and OCCT's, each within the bound `crates/rumi-step/tests/fixtures.rs` and `coverage.rs` hold that solid to today (`MASS_OCCT_REL`, or `MASS_OCCT_BSPLINE_REL` where `has_bspline` or `boss_matches_the_oracle` route it) | given O2's setup, when the orchestrator runs `run.sh mass`, then it prints one row per solid on the item's issue | `reference` OCCT via Gmsh 4.15.2 (`.mass.json`) | manual re-run, M2 acceptance |
| O4 | ADR-0042's Verdict has a question 3 section (date, machine, `BASE`, Gmsh version, commands; O1's to O3's tables; `triplet`'s residual today from the gate's table; every function the patches change and the case logic they carry; what stays unrun), and the user has answered one escalation: go or drop for parts 1 and 2, naming the Cooke faces it changes (the 9 full-turn faces and 9 planes, none of the 8 B-splines) | given the PR, when the user reads the Verdict and the escalation, then each number cites an issue comment's table, and `git diff --stat` against the base shows only the plan file and folder, ADR-0042 and the roadmap (its row's status, by the planner at publish and the orchestrator at the plan's end) | `user` the verdict | M2 review and the escalation |

## Non-goals

- Building parts 1 and 2, or any edit under `crates/` in the tree: the "Analytic surfaces" row, on the user's go.
- The 33 fetched NIST files (the user, round 1: three files): next plan, "Analytic surfaces" meets them with real code
  and the scoreboard.
- Fixing today's `TooSmall` failure on `boss.step` in the tree: [#2064], filed at publish and named in the Verdict.
- `rumi_brep::query` (`closest_point`, the box) on a seam-free face: not run; the Verdict lists it with `mass.rs`'s
  finding as what parts 1 and 2 still owe.
- A closed B-spline band without its seam, a torus closed in both directions (no fixture has one), and a hole across the
  cut ([#1733]'s case): outside the row's three files.
- Spec E4-05 step 4's `(u, v)` scaling ([#1178]): the cut runs in raw `(u, v)`; the Verdict says whether it mattered.
- Accepting or dropping ADR-0042, editing Facts, changing any test, tolerance or record.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#1648], [#1733], [#1734] | related | seam synthesis defects in `topology.rs` (torus arc, a hole across the seam, `set_tube_cut`): moot only if parts 1 and 2 are built without seams |
| [#1973] | related | `closed_seam_trims` finds seams by position: code the spike does not edit in the tree |
| [#1003] | related | `whole_sphere`'s seam pcurve in `rumi-brep`'s query unit tests |
| [#1353] | related | `read_healed` leaves synthesised seams on unhealed points |
| [#1178] | related | no `(u, v)` scaling before the CDT: the cut runs in raw radians against mm |
| [#2064] | related | `rumi-mesh-surf`: `boss.step` fails `face 1: insert: TooSmall` today |

No issue is absorbed or superseded: the spike changes no code in the tree (the user, round 1).

## Constraints and assumptions

- `BASE` is `fff63b8` (main, 2026-11-14, the row's pin commit), written in `run.sh` by [#2065]. Row AE (MacMini1) and
  plan [#1772] (AB, MacMini2) change `crates/` meanwhile; the pin keeps the numbers still. Independent of both: this plan
  edits only its file and folder, ADR-0042 and the roadmap row.
- The row is pinned to this Mac and this Mac is not on the `Director:` line, so `/orchestrate` runs here by hand. The
  Gmsh venv is in place here; every record the spike reads is committed (`fixtures/step/`), so no fetched tier.
- The reader emits faces in file order with or without the seam, so a face has the same index in both columns. [#2066]
  checks it by surface type and box; a mismatch stops.
- Both columns come from one build: the patched reader keeps today's path, and a `pub` entry in the scratch copy
  (`read_seam_free`, beside `read`) reads without the seam. The probe is one test function, so nothing is shared
  between threads.
- Today's failure on `boss.step` may be the torus's own (a coordinate under spade's smallest value) and not the
  seam's: [#2065] prints the refusal and [#2067] the coordinate spade refused. If the seam-free path meets it too, clearing it in the copy is part of the
  cut's one CR, and the Verdict says what was done.
- Timebox: one worker session per item; the row stops at 16 items (Kill criteria, AF / R5).

## Decisions

- ADR-0042 (`proposed`): its Verdict gains a question 3 section, edited not superseded. ADR-0002 (clean room: OCCT only
  as a binary), ADR-0011 (no test changes), ADR-0031 (the per-face CDT is spade's).
- Core changes: ADR-0042's file (Core: `agent_docs/adr/`), approved with this plan. No other.

## Milestones

`<folder>` is `agent_docs/plans/2063-seam-free-mesh-spike/`. `run.sh <name> [args]` is AD's, re-pinned: it exports `BASE`
into `$TMPDIR/rumi-af-scratch`, copies the folder's `*.rs` into the scratch `crates/rumi-mesh-surf/tests/`, applies the
patches `<name>.deps` lists in order, and runs `<name>.cmd` with the repo's Gmsh venv on `PATH` and a persistent
`CARGO_TARGET_DIR`. Acceptance tests are manual re-runs, as AD's were (a spike is the TDD exemption). A probe's
one-line `.cmd` and `.deps` files and its row in the folder's README ride with the item that adds it, as in AD's
plan: an item's two files are its patch and `af_probe.rs`.

### M1: `sphere.step` and `boss.step` seam-free ✅ done 2026-11-14 GitHub: `P2063 M1: Sphere and boss`

Demo: `run.sh q3 sphere boss` prints O1's tables at `BASE`. Proves: O1

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2065] | Harness and baseline: `run.sh` at the new `BASE`; `run.sh baseline` runs, unpatched, the tests that hold today's counts (`analytic_fixtures_match_the_oracle`, `cooke_matches_the_oracle`, `boss_matches_the_oracle`: pass or fail, they print no table) and, with `--nocapture`, the two that print one (`mass_properties_match_the_oracle` with `triplet`'s rows, `every_fixture_meshes_watertight_within_chord`), then `mesh_fixture` on `boss.step`, whose `TooSmall` refusal it prints. The coordinate behind that refusal is [#2067]'s to print, where the scratch `face.rs` is patched | AD's `run.sh` copied and re-pinned because its `git archive` export, `.deps` and `.cmd` conventions and header already do what this row asks, and its `BASE` is 107 commits old; considered calling AD's script with a `BASE` override, which leaves its `*.rs` destination (`rumi-step`) and scratch names wrong for a `rumi-mesh-surf` probe. `run.sh baseline` prints the header (date, machine, `BASE`, Gmsh), `3 count tests: ok`, the two tables, then `boss: solid 0 (boss): mesh-surf face: face 1: insert: TooSmall` | `<folder>/run.sh`, `<folder>/README.md` | none (spike); stop: a baseline test fails at `BASE`, or `boss.step` meshes (the Ground truth is then wrong) |  |
| [#2066] | The seam-free B-rep and its counts: the scratch reader gains `read_seam_free`, which gives a full-turn analytic face no seam edge: `synthesise_seam` and `whole_sphere`'s meridian skipped, a file's `SEAM_CURVE` trims left out, each bound then split into one loop per run that closes by a whole period (the sphere: its two pole trims), loop 0 the outer; `periodic_surface`'s refusal passed with `u0` anchored at the first rim vertex's angle; `plan_split` untouched. The scratch `LoopClosure` accepts a gap of ±P within `ParamTol` at exactly one junction of a loop whose total travel is ±P. `run.sh counts <file>...` prints per solid, in both columns: read ok or its error (`read` runs `BrepChecks`), faces, edges, split edges, full-turn faces and closed directions, OCCT's faces and edges less degenerate, `holds` or `breaks`; and per face its index, surface type and box | a second `pub` entry in one patch because the probe needs both columns from one build with face indices that line up, and one process cannot flip an environment variable safely (edition 2024's `set_var` is `unsafe` and libtest is threaded); considered two runs (unpatched, patched) joined by hand, which pairs faces by eye. The one-junction whole-period test in `LoopClosure` because it is ADR-0042 part 2's rule and the validator is where a seamless loop stops; considered skipping `LoopClosure` in the copy, which also passes a loop that is open or winds twice. `run.sh counts sphere boss` prints `sphere / solid 0: read ok; faces 1 = 1; edges 0 (0 split) + 1 = 3 - 2; holds` | `<folder>/seam.patch`, `<folder>/af_probe.rs` (+ `counts.cmd`, `counts.deps`, the README's row) | O1 re-run (counts); stop: the count rule breaks on a named file (kill signal), or a face's index differs between the columns | [#2065] |
| [#2067] | The cut: in the scratch `face::triangulate`, a face whose loops each close by a whole period is cut by a straight `(u, v)` segment from one rim's vertex sample to the nearest sample of the other rim (pole to pole on the sphere). Its interior points come from `edges.rs`'s own bisection (`accepts`, `edges.rs:191`) on the lifted segment, with nodes from `add_node`; the segment and its copy one period away go through `node_of` (`face.rs:185`) as a seam's two trims do today, so both copies and each rim's end at `u + P` land on the same nodes. `run.sh q3 <file>...` prints per full-turn face: area seam-free, its reference, the difference over the bound, nodes and triangles in both columns; per solid: `Check::SURFACE`, mesh area and volume against `.mass.json`. On a `TooSmall` refusal it prints the `(u, v)` spade refused | a cut that ends on existing rim samples and reuses the edge bisection and `node_of`, because every neighbour's edge samples stay as `EdgeCache` made them (watertight by shared node ids) and the crate then has one sampler; considered an iso-`u` cut (the other rim's samples are not at that `u`, so it adds a node on a shared edge), a hand-written sampler for the cut (a second chord test beside `accepts`), and meshing in 3D (the crate has no such path, and ADR-0031 keeps the CDT). `run.sh q3 sphere boss` prints `boss / face 6 cylinder: area 251.3 ref 251.327 (closed form) diff/bound 0.02; nodes 412 (today: failed)` | `<folder>/cut.patch`, `<folder>/af_probe.rs` (+ `q3.cmd`, `q3.deps`, the README's row) | O1 re-run; stop: after one CR on the cut, a full-turn face fails to mesh or its solid fails `Check::SURFACE` (kill signal) | [#2066] |

| [#2083] | Review M1 fixes in `af_probe.rs` (CR [#2077], backlog [#2078], [#2079]): a failed read reported as its error with no second, unchecked read; the per-face `diff/bound` on `MESH_OCCT_REL` as "Area bound" fixes it, the per-solid row keeping its Cooke widening; an unmatched boss torus printing `no closed form` | the reviewer's own sketches because each is the smallest change that meets its finding; considered folding the per-face bound into the per-solid `rel` with a flag, which keeps two meanings on one closure. `run.sh counts sphere boss` and `run.sh q3 sphere boss` print [#2066]'s and [#2067]'s rows unchanged | `<folder>/af_probe.rs` | O1 re-run; stop: a row differs from [#2066]'s or [#2067]'s | [#2067] |
| [#2085] | `run.sh q3`'s header and the README name the per-solid and per-face bounds apart (CR [#2084]), and the README names `no closed form` | the reviewer's own sketch because it is the smallest change that makes the header and README match the two bounds; considered dropping the header line, which leaves a pasted table without its bound. `run.sh q3 sphere boss` prints `sphere: solid bound 5e-3, face bound 5e-3 * max(1, |reference|), Params::default()` | `<folder>/af_probe.rs`, `<folder>/README.md` | O1 re-run; stop: a row other than the headers differs from [#2083]'s | [#2083] |
| [#2086] | `run.sh q3`'s header says both bounds scale by the reference: `{name}: solid bound {rel:e}, face bound {:e}, each * max(1, \|reference\|)` (Review M1 round 3, backlog) | the reviewer's wording because it is the one-line change that makes a pasted table unambiguous; considered writing the formula out twice, a longer line for the same fact. `run.sh q3 sphere boss` prints `sphere: solid bound 5e-3, face bound 5e-3, each * max(1, \|reference\|), Params::default()` | `<folder>/af_probe.rs` | O1 re-run; stop: a row other than the headers differs from [#2085]'s | [#2085] |

### M2: The Cooke, mass and the Verdict ✅ done 2026-11-16 GitHub: `P2063 M2: Cooke, mass and Verdict`

Demo: `run.sh q3 cooke` and `run.sh mass` print O2's and O3's tables; ADR-0042's question 3 section and the escalation.
Proves: O2, O3, O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2068] | The Cooke at `IMPORT_COOKE`: the two patches reach its cone and its fitted rims (the `closed_seam_trims` path with `band = false`, `synthesised_off_analytic`), its B-spline bands keep their seams; `run.sh counts cooke` and `run.sh q3 cooke` print the 9 faces and 5 solids | the same two patches extended because the Cooke is the row's named part and its rims are fitted, not circles, which `sphere.step` and `boss.step` never exercise; considered a third patch for the Cooke alone, which lets the three files run on different code. `run.sh q3 cooke` prints 9 face rows and 5 solid rows in M1's format | `<folder>/seam.patch`, `<folder>/cut.patch` | O2 re-run; stop: the kill signals of M1's items, on the Cooke | [#2067] |
| [#2069] | Mass on the seam-free B-rep: in the scratch `mass.rs`, a face whose loops close by a whole period gains the cut's term (the two seam trims' integrals, `F(u0 + P, v) − F(u0, v)` along the cut, with no edge behind them). `run.sh mass` prints per solid of the three files: area, volume and centroid seam-free, today's, OCCT's, the residual as `fixtures.rs` computes it, and the bound that solid has today | the cut's term in `face_sums` because Gauss-Green needs a closed contour and that term is exactly what the seam trims contribute today; considered a `(u, v)` quadrature over each full-turn face, which is a second integrator beside `face_sums` and proves nothing about the one parts 1 and 2 would keep. `run.sh mass` prints `boss / solid 0: area rumi 1234.5 today 1234.5 OCCT 1234.5, residual 3e-11 (bound 1e-2), within` (user: round 1) | `<folder>/mass.patch`, `<folder>/af_probe.rs` (+ `mass.cmd`, `mass.deps`, the README's row) | O3 re-run; stop: after one CR, a solid's residual over its bound goes in the Verdict as a finding (not a kill signal) | [#2068] |
| [#2070] | ADR-0042's question 3 section and the escalation: the header, the commands, O1's to O3's tables, `triplet`'s residual from `run.sh baseline`, every function the patches change (from the patches' own diff), the case logic they carry (the poles, the cut, `u0`'s anchor, the rim splits kept to match OCCT's count and what the count is without them), what stays unrun (`query.rs`, the NIST tier, a hole across the cut, [#1178]), [#2064]; links to the plan folder as reference-style GitHub URLs; one escalation, go or drop for parts 1 and 2, naming the Cooke's 9 full-turn faces and 9 planes | forced (row AF's exit: the numbers in ADR-0042's Verdict and one escalation naming the Cooke faces) | `agent_docs/adr/0042-import-topology-analytic-surfaces-measured-gaps.md` | full `scripts/check.sh` green (the site build); stop: the user's answer | [#2068], [#2069] |
| [#2132] | Review M2 fixes in `af_probe.rs` (CR [#2127], backlog [#2131]): `MassVolume` gains `centroid` and `MassFull` / `MassVolumeFull` go; `mass_print` matches OCCT records one to one from a free list, as `fixtures.rs` does, and prints `no today result` instead of falling back | the reviewer's own sketches because each is the smallest change that meets its finding; considered keeping nearest-match with a duplicate check, which still judges a solid against a record another solid owns. `run.sh mass sphere boss cooke` prints [#2069]'s residuals unchanged | `<folder>/af_probe.rs` | O3 re-run; stop: a residual differs from [#2069]'s | [#2069] |
| [#2130] | `mass.patch` fails a face unless its two turning loops turn opposite ways in one shared closed direction (Review M2 round 1, backlog); the README's paragraph names the rule | the reviewer's own check because it is the one condition the cut's two segments need to close the contour; considered checking the travels sum to 0, the same fact less directly. `run.sh mass sphere boss cooke` prints [#2069]'s residuals unchanged | `<folder>/mass.patch`, `<folder>/README.md` | O3 re-run; stop: a residual differs from [#2069]'s, or a face of the three files now fails | [#2069] |
| [#2133] | Review M2 fixes in ADR-0042's Question 3 section (CR [#2125], CR [#2126], backlog [#2128], [#2129]): Cooke solid 3's mass rise put down to `seam.patch`'s degree-1 iso-v rim in place of today's cubic fit (re-checked in a scratch run), "Reading per part" and caveat 6 pointed at Question 3, the barrel's triplet residual corrected, each run linked by its comment, the plan links re-pointed | the reviewer's wording where it gave one because each is the smallest edit that makes the section true; considered moving the section after "Reading per part", which reorders an ADR whose earlier links readers already use | `agent_docs/adr/0042-import-topology-analytic-surfaces-measured-gaps.md` | full `scripts/check.sh` green; stop: the scratch diagnostic does not show the rim pcurve change | [#2132], [#2130] |
| [#2137] | `mass.patch`'s opposite-turn check counts a closed direction only when both loops travel over half a period in it (Review M2 round 2, backlog); the README's paragraph says so | the reviewer's own condition because it is the turning test applied to the pair; considered requiring each loop to turn in exactly one direction, which refuses a torus loop that also drifts in v. `run.sh mass sphere boss cooke` prints [#2069]'s residuals unchanged | `<folder>/mass.patch`, `<folder>/README.md` | O3 re-run; stop: a residual differs from [#2069]'s, or a face of the three files now fails | [#2130] |
| [#2139] | `af_probe.rs`'s OCCT record list renamed `unmatched`, as `fixtures.rs` names it, so it no longer shadows the seam-free column (Review M2 round 2, backlog) | the reviewer's name because `fixtures.rs` uses it for the same list; considered renaming the column, which touches `q3_print` and `counts_print`. `run.sh mass sphere boss cooke` prints [#2069]'s residuals unchanged | `<folder>/af_probe.rs` | O3 re-run; stop: a residual differs from [#2069]'s | [#2132] |
| [#2140] | Review M2 round 2 fixes in ADR-0042's Question 3 section (CR [#2136], backlog [#2138]): case logic item 7, "What stays unrun" and the reading row name the same-way refusal; the mass table links its re-run at the new head and the diagnostic its [#2133] comment; the plan links re-pointed | the reviewer's wording because each is the smallest edit that makes the section match the head it names; considered folding the refusal into "What stays unrun" alone, which drops case logic the probe carries | `agent_docs/adr/0042-import-topology-analytic-surfaces-measured-gaps.md` | full `scripts/check.sh` green | [#2137], [#2139] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| `boss.step`'s `TooSmall` is not the seam's and hits the cut too | O1 has no boss rows | [#2065] prints the refusal and [#2067] the coordinate spade refused; clearing it in the copy is within the cut's one CR; the Verdict says what was done |
| The sphere's poles need case logic of their own once the meridian is gone (AD's caveat 2) | "no seam edge" holds only with pole rules | the Verdict lists the case logic the patches carry, as AD's caveat 7 did |
| The cut in raw `(u, v)` ([#1178]) gives slivers on a long thin band | more nodes than today, or a refusal | the table prints nodes and triangles beside today's; a refusal is the cut's one CR |
| The count rule holds on the Cooke only because the rim splits stay (25 = 22 `EDGE_CURVE`s + 3 halves) | "counts match" overstates what a seam-free reader gives | [#2066] prints the split edges per solid; the Verdict states both counts (34 with the splits, 31 without) |
| A patch stops applying when AE lands | a re-run fails | `run.sh` pins `BASE`; re-runs use it |

## Change log

- 2026-11-14 draft from row AF; the row pinned to Isaacs-MacBook-Pro (`fff63b8`). Ground truth: today's mesher
  refuses `boss.step` (`face 1: insert: TooSmall`), so boss has no "today" column.
- 2026-11-14 round 1 (user): issues "All related"; boss's faces against "Closed form + OCCT" (the `TooSmall` failure
  filed as a plain issue and named in the Verdict); downstream "Patch mass.rs too" (O3 and its item, +1); corpus
  "Three files".

* 2026-11-14 critique (plan critic, claude-opus-5-5; the author ran on claude-fable-5-2), 10 findings. Applied: a
  bound is split into whole-period loops once its seam trims are gone, loop 0 the outer, since `boss.step`'s faces
  and the sphere arrive as one bound (1); `plan_split` stays in `read_seam_free` and the split edges are printed, so the
  Cooke's count does not break by construction (2); the switch is a second `pub` entry, not an environment variable
  (3); `u0`'s anchor is stated and listed as case logic (4); `LoopClosure`'s test is one junction of ±P with total
  travel ±P, and `builder.rs` needs no patch (5); the pole loops' passage through the validator is in Ground truth (6);
  the cut reuses `edges.rs`'s bisection and `node_of` (7, in part); the baseline reports pass or fail for the count
  tests and the `counts` column is "read ok or error" (8); O4 names who edits the roadmap (9, in part). Rejected: an
  iso-`u` cut (7), because the critic's own note has the cut end at the other rim's nearest sample, which is not at
  that `u`; moving every README row into the last item (9), because a probe without its README row is the stale doc
  AD's plan filed two CRs for. Finding 10 confirmed the Approach cells of items 1, 4, 5 and 6. No cell is contested.
* 2026-11-14 approval (user): "Approve": 4 outcomes, 6 items in 2 milestones, the acceptance tests and oracles as one
  batch; plan issue [#2063], items [#2065] to [#2070], [#2064] filed for `boss.step`'s `TooSmall`.
* 2026-11-14 [#2066] (worker, verified by the orchestrator): two Ground truth facts are wrong. (1) `plan_split` splits
  no Cooke rim: the probe prints 0 split edges for all 5 Cooke solids in both columns (the counter prints 1 on
  `band_skew.step`), so the Cooke's 25 edges are not "22 `EDGE_CURVE`s plus 3 halves"; the count rule holds on Cooke
  solids 0, 1, 2 and 4 and breaks on solid 3 (Lens 2, instance 298) alike in both columns, the `healed` +1
  `cooke_matches_the_oracle` already allows. The Verdict states the counts as measured, not the 31-without-splits
  arithmetic. (2) `read` runs no `BrepChecks` in `--release` (`build()` checks under `debug_assertions` only); the
  probe runs them itself, and later items must too. Also noted for [#2067] and [#2068]: `periodic_trims`' analytic path
  starts every full-circle rim pcurve at `u0`, so a face whose two rims' vertices sit at different angles may get a
  misplaced pcurve without its seam.
* 2026-11-14 Review M1 round 1 (code-reviewer): 1 blocking, 6 backlog. Finding 1 filed as CR [#2077], accepted by
  the orchestrator (keeps every invariant); findings 2 and 7 pulled into M1 as [#2078] and [#2079]
  (the orchestrator's call: small, named, in a file M1 changed); all three fixed by
  the new item [#2083]. Findings 3, 4 and 6 filed as [#2080], [#2081], [#2082] for [#2068], which extends `seam.patch`
  and meets the Cooke first; [#2081] also goes in the Verdict. Finding 5: the Risks row "25 = 22 `EDGE_CURVE`s + 3
  halves" and "34 with the splits, 31 without", and [#2070]'s "what the count is without them", are superseded by the
  [#2066] entry above: [#2070] states the counts as measured.
* 2026-11-14 Review M1 round 2 (code-reviewer): 1 blocking, 0 backlog; CR [#2077] resolved. The finding (one bound printed and documented, two used on the Cooke since [#2078]) filed as CR [#2084], accepted by the orchestrator (keeps every invariant), fixed by the new item [#2085].
* 2026-11-14 Review M1 round 3 (code-reviewer): 0 blocking, 1 backlog; CRs [#2077] and [#2084] resolved. The backlog finding (the header's `* max(1, |reference|)` reads as the face bound's alone) pulled into M1 as [#2086] by the orchestrator (small, named, in a file M1 changed); M1 is ticked only after a round that says `0 blocking` with nothing pulled in.
* 2026-11-14 Review M1 round 4 (code-reviewer): 0 blocking, nothing pulled in; CRs [#2077] and [#2084] resolved. M1 ticked; the demo is the user's (O1's acceptance is a manual re-run). Breaker counts: round 1 3 (1 + 2 pulled in), round 2 1 (1 + 0), round 3 1 (0 + 1), round 4 0.
* 2026-11-16 Review M2 round 1 (code-reviewer, claude-opus-5-5): 3 blocking, filed as CRs [#2125], [#2126], [#2127], all accepted by the orchestrator (each keeps every invariant and stays in its item's Files); 4 backlog, all small and named, pulled into M2: [#2128] and [#2129] into [#2133] with the two ADR CRs, [#2131] into [#2132] with CR [#2127], and [#2130] as an item of its own.
* 2026-11-16 Review M2 round 2 (code-reviewer, claude-opus-5-5): CRs [#2125], [#2126], [#2127] resolved; 1 blocking, filed as CR [#2136] and accepted by the orchestrator; 3 backlog, all small and named, pulled into M2: [#2137] and [#2139] as items, [#2138] into [#2140] with CR [#2136].
* 2026-11-16 Review M2 round 3 (code-reviewer, claude-opus-5-5): 0 blocking, nothing pulled in; CRs [#2125], [#2126], [#2127] and [#2136] resolved. M2 ticked; the demo and the go or drop for ADR-0042 parts 1 and 2 go to the user.
* 2026-11-16 (user): `go` for ADR-0042 parts 1 and 2 (the "Analytic surfaces" row), asked at M2's demo with Cooke solid 3's worse mass residual (1.961e-4 to 3.562e-4, under its bound; the rim pcurve, [#2125]) and `triplet` unrun seam-free named. It accepts M2. M1's demo: the user's "Start M2" the same day. ADR-0042 stays `proposed`, as after AD: the answer is recorded here and in its Question 3 section.
* 2026-11-16 plan end: `CLAUDE.md`'s commands re-verified (every named script and tool path exists; `rumi tools` lists the tools; `rumi-mcp-mesh`, `-thermal`, `-structural` are `rumi-mcp`'s bins; the full gate ran green on each push). Branch caught up with main (`catchup.sh`: clean, `workflow.md` only). Status done; roadmap row AF done.

[#1003]: https://github.com/ELEOptics/rumi/issues/1003
[#1178]: https://github.com/ELEOptics/rumi/issues/1178
[#1353]: https://github.com/ELEOptics/rumi/issues/1353
[#1648]: https://github.com/ELEOptics/rumi/issues/1648
[#1728]: https://github.com/ELEOptics/rumi/issues/1728
[#1733]: https://github.com/ELEOptics/rumi/issues/1733
[#1734]: https://github.com/ELEOptics/rumi/issues/1734
[#1772]: https://github.com/ELEOptics/rumi/issues/1772
[#1973]: https://github.com/ELEOptics/rumi/issues/1973
[#2063]: https://github.com/ELEOptics/rumi/issues/2063
[#2064]: https://github.com/ELEOptics/rumi/issues/2064
[#2065]: https://github.com/ELEOptics/rumi/issues/2065
[#2066]: https://github.com/ELEOptics/rumi/issues/2066
[#2067]: https://github.com/ELEOptics/rumi/issues/2067
[#2068]: https://github.com/ELEOptics/rumi/issues/2068
[#2069]: https://github.com/ELEOptics/rumi/issues/2069
[#2070]: https://github.com/ELEOptics/rumi/issues/2070
[#2077]: https://github.com/ELEOptics/rumi/issues/2077
[#2078]: https://github.com/ELEOptics/rumi/issues/2078
[#2079]: https://github.com/ELEOptics/rumi/issues/2079
[#2080]: https://github.com/ELEOptics/rumi/issues/2080
[#2081]: https://github.com/ELEOptics/rumi/issues/2081
[#2082]: https://github.com/ELEOptics/rumi/issues/2082
[#2083]: https://github.com/ELEOptics/rumi/issues/2083
[#2084]: https://github.com/ELEOptics/rumi/issues/2084
[#2085]: https://github.com/ELEOptics/rumi/issues/2085
[#2086]: https://github.com/ELEOptics/rumi/issues/2086
[#2125]: https://github.com/ELEOptics/rumi/issues/2125
[#2126]: https://github.com/ELEOptics/rumi/issues/2126
[#2127]: https://github.com/ELEOptics/rumi/issues/2127
[#2128]: https://github.com/ELEOptics/rumi/issues/2128
[#2129]: https://github.com/ELEOptics/rumi/issues/2129
[#2130]: https://github.com/ELEOptics/rumi/issues/2130
[#2131]: https://github.com/ELEOptics/rumi/issues/2131
[#2132]: https://github.com/ELEOptics/rumi/issues/2132
[#2133]: https://github.com/ELEOptics/rumi/issues/2133
[#2136]: https://github.com/ELEOptics/rumi/issues/2136
[#2137]: https://github.com/ELEOptics/rumi/issues/2137
[#2138]: https://github.com/ELEOptics/rumi/issues/2138
[#2139]: https://github.com/ELEOptics/rumi/issues/2139
[#2140]: https://github.com/ELEOptics/rumi/issues/2140
[#918]: https://github.com/ELEOptics/rumi/issues/918
