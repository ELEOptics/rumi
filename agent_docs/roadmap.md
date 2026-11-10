# Roadmap: rumi v1

Status: active
Goal: the geometry, meshing and thermal-structural half of STOP (structural-thermal-optical performance)
analysis, driven by agents: STEP + materials + loads in; temperature and displacement fields on tagged faces
out, every result reproducible. phos-core (`ELEOptics/phos-core`, formerly aurora) builds the optical half on top (ADR-0014);
phos wraps phos-core and rumi in a GUI (ADR-0017). Architecture and data flow: `README.md`.
ADRs: 0001–0040 (0001, 0002, 0003 and 0008 superseded in part by 0015, 0013, 0028 and 0014). 0006, 0007, 0009–0021 and 0023–0034 and 0037–0040
accepted (0037: the import uncertainty ceiling, at Z's M1; 0038, 0039 and 0040: a Steiner point on a protected tag as the last resort, pre-flips of same-tag diagonals, coplanar patches as one facet, at W's M2 on [#1323]; 0033: rational B-splines read, at Y; 0034: corpus tiers, at X's M1 on [#1505]; 0029 and 0030: B-spline mass properties match OCCT and Onshape to 1e-2, accepted at Q's M3 on [#1019] and [#1042];
0031: the per-face CDT's orientation and in-circle decisions are spade's, ADR-0007's one exception, and 0032: an untagged face
meshes under `brep:<face index>`, both accepted at T's M2 on [#1135]; 0003, superseded in part: port the ON_Brep data model, go at O's M1 [#801], its `rumi-step`-on-`ruststep` clause replaced by 0028's own Part 21 reader; 0026: a `BrepChecker` taken by `BrepBuilder::new`, debug builds
check after `build()` and every mutator; 0027: per-entity tolerances, widened by `build()` to the gaps it finds; 0016: in-house solvers on faer, CalculiX as the external oracle; 0017: aurora renamed phos-core; 0018: field export;
0019: mount idealizations; 0020: materials by value; 0021: the validate check list grows; 0023: the triplet's optical faces are
phos-core's interface indices `opt:0`–`opt:5`; 0024: quadratic tets as mid-edge arrays beside the corner arrays, accepted at
K's M1; 0025: every run fragments at an import boolean tolerance, `heal.json` the per-file override, accepted at M's M1 after
its no-go [#685] and CR [#686]); 0022 accepted at M1's verdict of row I (CAD healing v1: the scripted triplet fixture now, healing as a later row);
0004 and 0005 `proposed` until the rows that exercise them give a verdict (0004's oracle half at P's M1).

The one living roadmap of this repo: the only agent_docs artifact edited and appended as work lands. The
planner scopes the next plan from it; the orchestrator ticks the plan's row at plan end. A goal that needs
several plans is a group of rows under its own `### <goal>` heading in Plans. Done rows stay one line.

Migrated 2026-10-04 from `agent_docs/roadmaps/rumi.md` (issue [#1]). Outcome ids R1–R7 are that file's
row ids, so "R3" in plan [#25], issues and ADRs still names the same goal; plan rows now take letters.

## Outcomes

What the roadmap delivers, each with the oracle its acceptance test will cite (`<kind> <source>`, kinds in
workflow.md TDD > Oracles). Agents propose the oracles; the user approves the column in one batch.

| ID | Outcome | Oracle | Plan |
| -- | -- | -- | -- |
| R1 | Walking skeleton: STEP → Gmsh → Tet4 steady thermal → linear static with thermal strain → fields on `gmsh:<id>` tags, each step a `rumi-jobs` run | `closed-form` linear T profile on the bar; free expansion u = αΔT·x | A ([#4]) |
| R2 | Trustworthy solvers: thermal and structural converge at Tet4's rate; source and body force match closed forms; solver sourcing decided | `property` MMS observed order (L2 ≥ 1.8, H1 ≥ 0.9; Brenner and Scott ch. 4–5); `closed-form` rod with generation, gravity column; `user` ADR-0016 at the M1 demo | B ([#25]); K (bending) |
| R3 | Fields on the sample lens assembly's `opt:` faces, in a form phos-core reads (E7 exit criterion) | `fixture` the scripted triplet (`fixtures/step/triplet.py`, ADR-0022; the user pre-authorized a synthetic fixture for R3 on 2026-10-11, so the oracle changed with the pick: review 2026-10-11 finding 9) with its face-tag expectations, `closed-form` each optical face's meshed area against its spherical cap; the Onshape STEP (E1-07, `Cooke Triplet Barrel Demo.step`) is "CAD healing"'s fixture; `user` phos-core reads the exported fields | C, D, E, G, H, I, J; M (CAD healing) |
| R4 | Harness: exact predicates pass adversarial suites; mesh checkers run in the local gate | `reference` arbitrary-precision evaluation, named `rug` at approval; `rug` is LGPL-3.0+, so OQ-11 asks the user for the reference (default `num-rational`); answered `num-rational` on [#1221] (V, 2026-10-28); `property` mesh checker invariants (Euler, conformity, orientation) | F (checkers, gate); R (toolchain pin); S (immutable-test gate); V (predicates, E2-06) |
| R5 | In-house STEP → `rumi-brep` round trip matches OCCT on the fixtures and 90% of the corpus (E3 exit); ADR-0003 and ADR-0004 verdicts | `reference` OCCT through Gmsh's `occ` kernel (`rumi_mesh_gmsh::step_import`, ADR-0004) (face and edge count, bbox, area, volume); `fixture` Onshape tessellations (E3-11); N's NURBS evaluator oracle is proposed by its planner and approved by the user with the E1-05 spec (approved on [#741]: `reference` truck-geometry 0.5, `closed-form` the circle and cylinder); O's B-rep checker oracle likewise, with the E1-06 spec | N (NURBS core); O (B-rep core); P (STEP reader); Q (B-rep queries); U (B-rep healing); X (Corpus: E1-08, the 90%); Z (Reader coverage 2); AA (Reader coverage 3) |
| R6 | In-house tet mesh of the sample assembly: min dihedral > 15°, every optical face tagged, all checkers pass (E4 exit); ADR-0005 verdict | `property` mesh checkers and quality thresholds; `reference` Gmsh on the same geometry | T (Surface mesher); U (B-rep healing); V (Delaunay core); W (Boundary recovery); Volume mesher |
| R7 | A fresh agent completes a thermal-structural run from `docs/agent-guide.md` alone (E8 exit) | `user` the human watches a fresh-agent run | L |

## Plans

In order. A row becomes a plan (`agent_docs/plans/<n>-<slug>.md`) only when it is next.

Row letters and the Plan column: `agent_docs/agents/workflow.md`, Artifacts (Roadmap). Scope cites the
backlog ids in Shared tables, which keep their E-numbers. Two groups: v1 delivers the goal on the Gmsh path; v2 brings the
kernel and mesher in-house (review finding 1, user). After B, C and "Harness" are independent (disjoint
crates). C was split into C, "Lens loads" and "Lens assembly" when plan [#60] was scoped ([#61], user 2026-10-05). D is
"Lens loads" (`/roadmap next`, 2026-10-06); its first milestone takes the verified face-map bug plan [#60] left ([#104]) and
its neighbours, and "Lens assembly" opens with the rest of that hardening, which only the Onshape STEP exercises. Plan [#133] split D: mounts, nodal stress averaging and E2-03 moved to "Lens mounts and materials", before "Lens assembly" ([#134], user 2026-10-06). E is
"Lens mounts and materials" (`/roadmap next`, 2026-10-06); its first milestone takes the verified bugs plan [#133] left. F is
"Harness", moved ahead of "Lens assembly" by the user on [#251] (2026-10-06): E1-07 had not landed when E ended (the
"Lens assembly / R3" kill criterion), and Harness needs nothing from the human. "Lens assembly" follows F; if the STEP
lands during F, the user runs `/roadmap` to move it ahead. G is "Lens assembly" (`/roadmap next`, 2026-10-09, the user on
[#335]); the E1-07 STEP landed that day (commit 0409431), but it does not mesh or bond, so the run moved to "Lens assembly
run" (the user on [#337]); G keeps the fail-open gate bugs plan [#252] left and the face-map hardening. H is "CAD healing spike" (the user,
2026-10-11): the re-export did not mesh or bond either, and real exports will look like it, so the user replaced the
`wait` on [#380] with a spike and a prototype ahead of "Lens assembly run". I is "Triplet fixture" (`/roadmap next`,
2026-10-11): H's ADR-0022 picked the scripted fixture, so "CAD healing prototype" is renamed to what it builds, and the
healing row "CAD healing" is added last in v1 (ADR-0022: healing on the Gmsh path is not v1). J is "Lens assembly run"
(`/roadmap next`, 2026-10-11): no clean re-export of E1-07 landed, so the run is on the triplet. K is "Bending accuracy"
(`/roadmap next`, 2026-10-12): the order as written; J done on PR [#461], no re-export landed, so "CAD healing" stays last. L is
"Agents" (`/roadmap next`, 2026-10-12): the order as written; K done on PR [#496]; no re-export landed and Lens 2 is undecided, so
"CAD healing" stays last. M is "CAD healing" (`/roadmap next`, 2026-10-13): the order as written, the last v1 row; L done on
PR [#586]; no re-export landed and Lens 2 is undecided, so M's exit criterion stays Lens 1 and Lens 3, on the Cooke STEP as
exported; after M, v1 is complete and v2's first row needs the human (E1-05). N is "NURBS core" (`/roadmap next`, 2026-10-15):
v1 complete (M done on PR [#665]), so v2 starts; "B-rep core" as written was two plans (the NURBS move with its phos-core
half, then the ON_Brep port), so it was split: N takes E1-05 and E3-01 with the verified bugs plan [#659] left, and "B-rep
core" keeps E1-06 and E3-02–E3-04 after N. O is "B-rep core" (`/roadmap next`, 2026-10-15): the order as written; N done on
PR [#737]; it also lands E2-05's debug-build auto-run hook, which F left for the first mutating consumer, and gives ADR-0003
its M1 verdict; its first milestone takes what plan [#729] left in `rumi-nurbs` and the E1-05 spec. P is "STEP reader" (`/roadmap next`,
2026-10-16): the order as written; O done on PR [#786]; "STEP reader and OCCT oracle" was two plans, so it was split into P and
"B-rep queries", with healing and the tessellation goldens moved to "Surface mesher" (Change log, 2026-10-16). Q is "B-rep
queries" (`/roadmap next`, 2026-10-18): the order as written; P done on PR [#850]; its first milestone takes the verified bugs
plan [#834] left ([#866], [#920]) and the Core corrections its plan lists ([#910], [#883], [#858]). R is "Toolchain pin"
(`/roadmap next`, 2026-10-24, headless on MacMini2 while Q runs on another Mac): neither mesher row is independent of Q (both
consume E3-05's queries), and the one verified bug in the backlog, [#1027] (rustc 1.99.1's new clippy lint turns the gate red
on any machine that updates), touches nothing plan [#965] lists, so it is its own row, beside Q. S is "Immutable-test gate"
(`/roadmap next`, 2026-10-24, headless on MacMini2 while Q waits on the user at its plan end): the backlog's one verified bug,
[#1063], is in `scripts/`, which plan [#965] does not list, so it is its own row, beside Q (Change log). T is "Surface mesher"
(`/roadmap next`, 2026-10-24, headless on MacMini2): the order as written; Q done on PR [#980], R on [#1040], S on [#1069], no plan
open; its first milestone takes the one bug plan [#965] left ([#1058]), and its E3-11 goldens come through the Onshape API, as Q's
masses did (PR [#980]). U is "B-rep healing" (`/roadmap next`, 2026-10-27, headless on MacMini1): the order as written; T done on
PR [#1096], no plan open; its first milestone takes the one verified bug plan [#1077] left ([#1154], `closest_point` on a Cooke edge). V is "Delaunay core"
(`/roadmap next`, 2026-10-27, headless on MacMini2 while U runs on another Mac): "Volume mesher" as written is not independent of plan
[#1208] (its corpus, tolerance constants and query consumers meet U's files) and is several plans, so its point-set half (E2-06's `insphere`, E4-06) is
its own row, beside U; "Volume mesher" keeps E4-07–E4-12 and E1-08, after V. W is "Boundary recovery" (`/roadmap next`, 2026-10-29,
headless on MacMini2 while U runs on another Mac): V done on PR [#1237]; "Volume mesher" as written is still several plans and still
not independent of plan [#1208] (its corpus and its tolerance constants meet U's M2 and M3 files), so its next plan, E4-07 on V's
core and T's surface meshes, is its own row beside U, as V was; "Volume mesher" keeps E4-08–E4-12 and E1-08, after W. X is "Corpus"
(`/roadmap next`, 2026-10-29, headless on MacMini1 while W runs on another Mac): U done on PR [#1217]; "Volume mesher" as written
refines W's recovered meshes in W's crate, so nothing of it as written is independent of plan [#1310], but its E1-08 corpus, with
E0-05's policy ADR and E3-08's corpus half, is R5's remaining exit and shares no file with W, so it is its own row beside W, as V
and W were split out before it; "Volume mesher" keeps E4-08–E4-12, after W and X. Y is "Reader coverage" (`/roadmap next`, 2026-10-29, headless on MacMini1 while W runs on another Mac): X's kill row fired at its premise check and the user's `coverage` on [#1363] put the two entity classes ahead of X. Z is "Reader coverage 2" (`/roadmap next`, 2026-11-02, headless on MacMini1 while W runs on another Mac): X done on PR [#1465] with 1 of 32 models matched, and the user's `accept` on [#1531] names reader coverage picked from the counts as the next row, beside W as Y and X were; "Volume mesher" keeps E4-08–E4-12, after W and X. AA is "Reader coverage 3" (`/roadmap next`, 2026-11-06, headless on MacMini1 while W runs on another Mac): Z done on PR [#1589] with 15 of 32 matched (47%), R5's exit not met; Z's narrowed kill signal did not fire (every class it mapped reads), and the user's `accept` on [#1531] names more reader rows from the counts, so the classes Z's re-run counted are a new row beside W, as Y, X and Z were; the bar is asked again only if AA ends below 90% (its exit); "Volume mesher" keeps E4-08–E4-12, after W and X. AB is "Delaunay refinement" (`/roadmap next`, 2026-11-06, headless on MacMini2 while AA runs on another Mac): W done on PR [#1323]; "Volume mesher" as written is still several plans (E4-08–E4-12), and E4-11's scoreboard reads the corpus through `rumi-step`, which plan [#1752] rewrites, so its first plan, E4-08 on W's recovered meshes, is its own row beside AA, as V and W were split out beside U; "Volume mesher" keeps E4-09–E4-12, after AB.

### rumi v1

| Row | Plan | Scope | Exit criterion | Status |
| -- | -- | -- | -- | -- |
| A | [#4] | Walking skeleton (R1): STEP → Gmsh → Tet4 thermal → static with thermal strain → fields on tags, each step a `rumi-jobs` run. | - | done 2026-09-26 |
| B | [#25] | Trustworthy solvers (R2): MMS order, closed-form rod and gravity column; ADR-0016 decided (in-house solvers on faer, CalculiX the oracle). | - | done |
| C | [#60] | Multi-material fields on named faces (toward R3): solid and face names through Gmsh, bonded parts, field export (ADR-0018) on the two-slab fixture. | - | done |
| D | [#133] | Lens loads (toward R3): the face-map bugs plan [#60] left, convection BC and sphere, element stress recovery. | - | done 2026-10-06 |
| E | [#186] | Lens mounts and materials (toward R3): the bugs plan [#133] left, mount idealizations (ADR-0019), materials by value (ADR-0020), nodal averaging. | - | done 2026-10-06 |
| F | [#252] | Harness (R4 on the Gmsh path): predicate lint, tolerance and assertion diff (ADR-0011), the `Validate` trait and mesh checkers on the Gmsh meshes. | - | done |
| G | [#336] | Lens assembly (R3): the fail-open gate bugs plan [#252] left, the face-map hardening, and the E1-07 Cooke STEP's first read. | - | done |
| H | [#381] | CAD healing spike (R3, E4-14): probes of the Cooke STEP's three defects through Gmsh's `occ` kernel; ADR-0022 picked the scripted fixture. | - | done 2026-10-11 |
| I | [#422] | Triplet fixture (R3): `fixtures/step/triplet.py` and its STEP, a barrel and three lenses that bond through `fragment`; ADR-0022 accepted. | - | done |
| J | [#453] | Lens assembly run (R3): the thermal-structural run on `triplet.step`; phos-core reads the export (ADR-0018, ADR-0023's `opt:` faces). | - | done |
| K | [#472] | Bending accuracy (toward R2): Tet10 (ADR-0024), cantilever and constrained bar, CalculiX cross-check as a pinned subprocess (E6-06). | - | done |
| L | [#572] | Agents (R7): `rmcp` MCP servers per discipline, `rumi-cli`, `docs/agent-guide.md`; a fresh agent completes a run from the guide alone. | - | done |
| M | [#659] | CAD healing (R3): the Cooke healed by the barrel cut and `fragment` at an import boolean tolerance (ADR-0025); Lens 2 stays dropped ([#696]). | - | done |

### rumi v2: in-house kernel and mesher

After v1. Replaces the Gmsh and OCCT subprocess path with rumi's own; ADR-0003, ADR-0004 and ADR-0005 get their verdicts here.

| Row | Plan | Scope | Exit criterion | Status |
| -- | -- | -- | -- | -- |
| N | [#729] | NURBS core (toward R5): `rumi-nurbs` per spec E1-05 (curves, surfaces, inversion), the bugs plan [#659] left; oracle truck-geometry 0.5. | - | done |
| O | [#774] | B-rep core (toward R5): `rumi-brep` as the ON_Brep port per spec E1-06 (ADR-0003 accepted), `BrepChecker` (ADR-0026), per-entity tolerances (ADR-0027). | - | done |
| P | [#834] | STEP reader (toward R5): `rumi-step`'s own Part 21 reader per spec E3-06 (ADR-0028), `step_import` as the OCCT oracle (ADR-0004's oracle half). | - | done |
| Q | [#965] | B-rep queries (toward R5): spec E3-05's queries and mass properties against OCCT and Onshape (ADR-0029, ADR-0030); the bugs plan [#834] left. | - | done 2026-10-24 |
| R | [#1036] | Toolchain pin (R4): rustc pinned by `rust-toolchain.toml`, so the gate runs the same release on every machine ([#1027]). | - | done 2026-10-24 |
| S | [#1066] | Immutable-test gate (R4): `scripts/check-immutable.sh` flags a deleted or moved test, not only a removed assertion line ([#1063]). | - | done 2026-10-24 |
| T | [#1077] | Surface mesher (toward R6): `rumi-mesh-surf`'s per-face CDT per spec E4-05 (ADR-0031, ADR-0032), Onshape tessellation goldens (E3-11). | - | done 2026-10-26 |
| U | [#1208] | B-rep healing (toward R5 and R6): spec E3-10's sew and widen with a report, `read_healed`; the bug plan [#1077] left ([#1154]). | - | done 2026-10-29 |
| V | [#1220] | Delaunay core (toward R6, R4): `rumi-predicates`' `insphere` on `num-rational` (OQ-11), `rumi-mesh-tet`'s point-set tetrahedralization (spec E4-06). | - | done 2026-10-29 |
| W | [#1310] | Boundary recovery (toward R6): spec E4-07's `rumi_mesh_tet::recover` on T's surface meshes; Steiner policy ADR-0038, pre-flips ADR-0039, coplanar patches ADR-0040. | - | done 2026-11-06 |
| Y | [#1366] | Reader coverage (toward R5): the fillet torus and rational B-splines read by `rumi-step` and `rumi-nurbs` (ADR-0033), E3-06 amended, two scripted fixtures. | - | done 2026-10-30 |
| X | [#1449] | Corpus (toward R5): ADR-0034's two tiers (8 NIST files committed, 33 fetched by `tools/corpus/fetch.py`); the scoreboard: 1 of 32 matched, R5's exit not met. | - | done 2026-11-02 |
| Z | [#1569] | Reader coverage 2 (toward R5): the E3-06 amendment and ADR-0037; apex cone, ellipse, seamless cylinder and torus faces read; the scoreboard: 15 of 32 (47%), R5's exit not met. | - | done 2026-11-05 |
| AA | [#1752] | Reader coverage 3 (toward R5: the E3 exit's 90%; `/roadmap next` 2026-11-06, headless on MacMini1: picked as the Plans preamble and the Change log say; a new row beside W, open on another Mac, plan [#1310]). After Z: the scoreboard (`crates/rumi-step/tests/corpus.rs` under `RUMI_CORPUS`), the committed tier `Matched` in full, ADR-0037's uncertainty ceiling. Independent of W (no file in `rumi-mesh-tet`; not spec E4-07, `11-quirks.md`, `rumi-core::tolerance`, the workspace `Cargo.toml` or `rumi-mesh-surf/tests/fixtures.rs`, which plan [#1310] lists; its learning goes in `crates/rumi-step/README.md` and spec E3-06; a tolerance constant the row cannot do without is a CR that waits for W). A row that extends the reader by the classes Z's re-run counted (Facts, "Row Z's scoreboard run"), in count order: `LoopNotClosed` 11 (CTC 2 ap242-e2, CTC 4 ap203 and rd, CTC 5 ap203, FTC 6 ap242-e2, FTC 7 ap242-e2, FTC 8 ap242-e2 and rc, FTC 10 ap242-e2, FTC 11 ap242-e2, STC 8), `PcurveFit` 4 (CTC 4 ap242-e1, CTC 5 ap242-e1, STC 7, STC 10), `OuterBound` 1 (CTC 2 ap203). First, the baseline: Z's re-run scored the fetched tier against records made 2026-10-31, before the oracle fixes of PR [#1589] ([#1687], [#1702]) re-recorded the committed copies (CTC 5 rd's `counts` mismatch is that stale record: the files are byte-identical), so the plan's first item is the documented three commands (`tools/corpus/README.md`: fetch, `record_oracle` on `fixtures/fetched/nist`, the scoreboard) and the re-scored totals in Facts before anything is built (review 2026-11-06 findings 6 and 8). Then the count by case, as Z's was: the planner reads each refused file with `rumi_step::read` and names the case per class, since `LoopNotClosed` is a symptom, not a form (a loop whose chain does not close in parameter space: a seam synthesised across a hole, [#1733]; a pcurve a period off, [#1748]'s check; a gap against `KNOT_ROUND_OFF` or the import tolerance at `topology.rs`'s two sites); the loosened-ceiling scratch read (Z's, at 6e-3 and 2e-2 mm) sees behind a `PcurveFit` refusal only, so it is run on the 4 `PcurveFit` files, and the bound on the rate for the 11 `LoopNotClosed` files is unknown until each case's fix lands (finding 5); the count stands in Facts before the plan's third item; the refusals that wait on the one-refusal rule ([#875], [#884], [#955], [#988]) enter the plan only if the count reaches them, as Z's rule was. E3-06 amendment [SPEC] (Core; one amendment for the row, the user approves it on its issue, ADR-0012): the seam rules the count names (a synthesised seam placed clear of the holes' `u` ranges, [#1733]), the implicit apex rim ([#1745]) only if a counted file carries one, [#1747]'s list, and one sentence naming [#883]'s unowned errors (`UnsupportedSchema`, `Units`, the zero-length `BadParameter`) as staying refused, no item (finding 3); the tube cut and torus seam rules ([#1734], [#1648]) stay as written, since no corpus face reaches them (finding 1). Fixtures: none of the refused files is in the committed tier (its 8 files all match, and the 5 MB limit of `agent_docs/testing/README.md` keeps the 0.8 to 3.2 MB refused files out), so each case gets one scripted fixture in the gate (`fixtures/step/<stem>.py`, Gmsh's `occ` kernel, the timestamp pinned, its `.oracle.json` and `.mass.json` from `step_import`, read by `fixtures.rs` at the named constants), and the dated fetched-tier run in Facts measures the rate (`scripts/check.sh` sets no `RUMI_CORPUS`; finding 9); the row re-records a fetched record it finds wrong, as PR [#1589] did twice on CTC 5 rd (oracle bugs on real files are expected). Absorbs [#1733] (`split_holes` and the synthesised seam, which the row rewrites) and [#1747] (the amendment); [#1745] only if the count reaches an oblique rim. Leaves [#1734], [#1648], [#1658], [#1619], [#1621], [#883] (no counted file reaches them; the nits wait for an item editing their site with behaviour, as [#954], [#933] and [#1357] do), [#1735] (`rumi-brep`'s `FACE_GAP_SAMPLES`: gate time), [#1749] (`rumi-validate/tests/brep.rs`, an additive stricter test), [#1746] (`rumi-core::tolerance`, W's file) and W's M2 backlog [#1719]–[#1723] (`rumi-mesh-tet`, W's) in Deferred (findings 1 to 3). Sized as Z before CR \[#1678\]: one fixture and one mapping per case the count names, about ten items (the four-times budget: Z ran about 25 items against 10 after the CR, so a refusal found behind a mapped case is a CR, not a free item) | The re-scored baseline and the count by case are in Facts; the E3-06 amendment is approved; each case in the count reads on its scripted fixture into a `rumi-brep` that passes `rumi-validate`'s checks and matches `step_import`'s face and edge counts, bbox, area and volume within the named constants in the local gate; the scoreboard re-run on the 33 fetched files, against re-recorded records, stands in Facts with the date, machine and Gmsh version: at 90% of the models OCCT reads, R5's E3 exit is met; below it, the next pick escalates R5's bar to the user before any further coverage row (three coverage rows so far: Y from [#1363], Z and AA from [#1531]; the bar is the user's: Kill criteria, AA / R5) | done 2026-11-09 |
| AB |  | Delaunay refinement (toward R6; `/roadmap next` 2026-11-06, headless on MacMini2: split from "Volume mesher" beside AA, open on another Mac, plan [#1752]; the weighing is the Change log's). After W: its input is `Recovered` (`rumi_mesh_tet::recover`'s Tet4 mesh with one region, its `boundary` per tag and its `patches`; spec E4-07 recovers by flips, so the mesh is conforming, not constrained Delaunay, and its 6.1c bars Bowyer-Watson `insert` through a recovered facet: review 2026-11-06 finding 3), its output a `VolumeMesh` with the same boundary, the tags kept; no B-rep in the API (`rumi-step` and `rumi-mesh-surf` stay dev-dependencies for the fixtures). The boundary is frozen (finding 10): only interior points are inserted, a circumcentre whose cavity would reach a boundary facet is rejected and its tet goes into the exception, so no facet or segment split, no Steiner report, and two bonded solids refined one at a time keep their shared faces (boundary density is T's `Params`); E4-09 (slivers), E4-10, E4-11 and E4-12 stay on "Volume mesher" (3D Delaunay bounds radius-edge, never dihedral, `04-meshing.md`, so R6's 15° is that row's). Its first item is a baseline in Facts, as AA's is: on `recover`'s output of `bar.step`, each `triplet.step` solid and each Cooke solid, `check_delaunay` with the recovered facets exempt, the minimum dihedral between boundary facets and the shortest feature per solid (Cooke solid 2's 0.1 mm rim drives the point count, not an angle: finding 12), and Gmsh's node count on the same solid at the same maximum edge length (`mesh_step`, R6's `reference`), which fixes the point cap at 4 times it (finding 6). E4-08 \[SPEC\]: `agent_docs/specs/E4-08-delaunay-refinement.md` from the template (Shewchuk 1998; Cheng, Dey and Shewchuk 2012 ch. 8; `07-references.md`): insert the circumcentre of each tet above the radius-edge bound (the spec's value, above 2, where the termination proof holds: finding 4) or, when the caller gives a maximum edge length, with an edge longer than it (no graded field: radius-edge refinement grades from the boundary by itself, finding 1); a Delaunay-restoring step if the baseline shows `recover`'s output is not constrained Delaunay, else none (the exit's Delaunay clause follows the baseline); the exception computed from the input alone (the boundary facet pairs meeting below 90° and the tets touching them: finding 5), empty on the bar; termination documented; the spec names `Triangulation::insert` (its cavity checked against the boundary) and `acute_vertices` as its primitives, so AB writes only the circumcentre and encroachment logic (finding 9); the bound is a dimensionless quality target kept in the crate as `DEFAULT_FACE_BUDGET` is, not a tolerance, and the maximum length a caller argument with no default, so no new `rumi-core::tolerance` constant (`tolerance.rs` is on plan [#1752]'s Files, [#1766]; `MESH_ANGLE` is the precedent AB does not follow: finding 7) and no ADR (ADR-0041 is [#1754]; W's ADRs collided with X's, CR [#1567]; ADR-0005's verdict stays with "Volume mesher", R6's exit); the user approves the spec on its issue (ADR-0012). Every topological decision goes through `rumi-predicates` (`orient3d`, `insphere`; no new predicate). E4-02's Delaunay check enters `rumi-validate` from V's `check_delaunay` test helper as a constrained check (every face not on a boundary facet locally Delaunay), after the baseline says what it may assert. Existing issues for its planner: [#1722] (`cavity.rs`'s expansion absorbing a recovered facet is AB's insertion hazard) and [#1280] (with the user's label, if `insert` is rewritten); [#1294] stays (`tolerance.rs`); W's other review backlog ([#1719]–[#1721], [#1723], [#1340], [#1341]) is in files AB does not edit (finding 2). | Spec E4-08 approved; the baseline in Facts; `rumi_mesh_tet::refine` on `recover`'s output of `bar.step`, each `triplet.step` solid and each Cooke solid terminates under the cap (4 times Gmsh's node count on the solid at the same maximum edge length) and returns a `VolumeMesh` that passes `rumi-validate`'s checks (the constrained Delaunay check, E4-02, where the baseline or the spec's restoring step makes it hold), whose boundary equals the input's as node triples per tag, with no tet above the spec's radius-edge bound outside the input-derived exception (empty on the bar) and, with a maximum edge length given, no tet edge longer than it, in the local gate; no new `rumi-core::tolerance` constant and no ADR (independence of plan [#1752]) | next |
| Volume mesher |  | R6: E4-09–E4-12; after AB, whose refined meshes its sliver pass reads, and X, whose corpus E4-11's scoreboard runs on (E4-08 and E4-02's Delaunay check moved to AB on 2026-11-06; E1-08 moved to X on 2026-10-29; E4-07 moved to W on 2026-10-29; E2-06's `insphere` and E4-06 to V on 2026-10-27, Change log; E4-02's Delaunay checker, from F with E2-06 (review 2026-10-06: v1 calls neither), enters `rumi-validate` on AB from V's test helper); its Gmsh comparison (R6's `reference`) reads `mesh_step`'s meshes by quality and volume, never tet sets ([#1290]); cross-solid conformity at the assembly's interfaces (W recovers one solid at a time and reports its Steiner points with coordinates and tag; the Gmsh path gets it from `fragment`, Facts; review 2026-10-29 finding 10); Gmsh stays as fallback | E4 exit criterion; ADR-0005 verdict | later |

Not on a row: E4-13 (axisymmetric mesher, waits for Hex elements), E5-06 (transient, v1.1).

## Decision rights

Who decides what. The default below; change a row only with the user. Anything not listed goes one level up.

| Decision | Owner |
| -- | -- |
| How to implement an item inside its Files | worker |
| Split, CR triage, commit order, wave dispatch | orchestrator |
| Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan | director |
| Merge a plan PR that `director/merge.sh` accepts | director |
| Security triggers, superseding an ADR, deviating from this roadmap, changing an oracle or acceptance test, adding a dependency, disputes after two rounds | user |

## Design references

No UI outcome: the UI is phos's (ADR-0017; E9 moved there). A UI row added later names its reference here.

| Outcome | Reference | Baseline |
| -- | -- | -- |
| none |  |  |

## Kill criteria

Per row, the signal that makes the agent stop and ask the user whether to pivot. Measurable where possible.

| Row | Signal | Ask |
| -- | -- | -- |
| AA / R5 | After one CR on a case's mapping, a model still refuses or mismatches on an entity of that case, legal in Part 42 (the mapping is the wrong model, not a bug; a refusal on another case is the count's, not a signal), or the re-run after the first case's fix (M1's end, since the count cannot see behind a `LoopNotClosed` refusal: review 2026-11-06 finding 5) shows the cases in hand cannot reach 29 of 32 (the 90%) (the row is AA since 2026-11-06; Z's signal, the class still refusing after one CR on its mapping, did not fire: every class Z mapped reads, and the re-run's rate, 47%, is the exit fact the 2026-11-06 pick weighed, review 2026-11-02 finding 5) | lower R5's bar to the measured rate (the outcome's exit is yours), another coverage row from the new counts, or continue? |
| AB / R6 | After one CR on the encroachment rule or the restoring step, `refine` on a `triplet.step` or Cooke solid stops at the cap (4 times Gmsh's node count, fixed by the baseline, not the spec: review 2026-11-06 finding 6), or ends with a tet above the spec's bound outside the input-derived exception, or that exception holds more than 5% of the solid's tets (the baseline's shortest feature, Cooke solid 2's 0.1 mm rim, is where this is expected: finding 12) | raise the cap, split the boundary after all (the per-point report and the interface problem back on the table), keep Gmsh (E4-04) for R6's sample assembly, or continue? |
| all rows / R3 | paired rumi + phos-core (or phos) PRs needed on more than one row (OQ-9) | reopen OQ-9 (merge the repos), or continue? |

## Shared tables

### Facts for later rows

phos-core's NURBS code (`phos_tools`, formerly `aurora_tools`: `geometry/nurbs` and `geometry/b_spline`; it also
uses phos-core's `bvh`, `error` and `sample`) moves into `rumi-nurbs` (OQ-1). `ELEOptics/ro-nurbs` (public)
wraps openNURBS, a possible oracle for the ON_Brep port (ADR-0003). phos-core is private (OQ-3).

ADR-0028 (row P, 2026-10-16) decided E1-03: rumi's own Part 21 reader in `rumi-step`, no `ruststep` (its AP242 gap was the
reason, ADR-0016's flag; [#903]). From PR [#850]: Onshape's AP242 assembly chain (SR → SRR → ABSR, placements reached through
several SDRs) was missing from the E3-06 spec (CR [#881]) and took M4 four review rounds (CRs [#947], [#958]), so a row that reads
other CAD exports budgets for more chain variants; rational B-splines and the torus are `Unsupported` until a fixture needs
them, and the closed-in-both-directions seam hint is wrong ([#955]); both read since row Y (PR [#1379], 2026-10-30): the torus in its fillet form (closed in `u` only; a whole torus, and a seamless partial-turn concave face whose samples straddle the tube cut, [#1404], stay typed `Unsupported`) and the `RATIONAL_B_SPLINE_*` complex instances (ADR-0033); [#955] stays in Deferred. OCCT writes a concave fillet's loop reversed, so `rumi-step` repairs one reversed loop per shell under a tight rule and `StepSolid::reversed_loops` counts them ([#1396]): a row reading other exports expects more. That plan ran 66 items against 16 planned, mostly review
and CR fixes: rows of its shape budget about four times their planned item count.

Row X's scoreboard run (plan [#1449], [#1464], 2026-10-31 on MacMini1 and re-run 2026-11-02 on MacMini1 with the same totals; Gmsh 4.15.2, the pinned venv; `python3 tools/corpus/fetch.py` then `record_oracle`, then `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test -p rumi-step --test corpus -- --nocapture`): of the 33 NIST files OCCT refused 1 (`nist_ftc_08_asme1_ap242-e1-tg`, Gmsh SIGSEGV), outside the denominator; of the 32 it reads, 1 matched (`nist_ftc_09_asme1_rd`, 3%), 3 read but mismatched on `free_curves` (CTC 3 ap242-e2, FTC 9 ap242-e1, STC 9 ap242-e3) and 28 `rumi-step` refused. Refused by variant and entity: `PcurveFit` 8 (CTC 1 ap203, ap242-e1, rd; CTC 2 rc; FTC 7 ap242-e2; FTC 11 ap242-e2; STC 7; STC 10), `Unsupported` TOROIDAL_SURFACE 7, CYLINDRICAL_SURFACE 6, ELLIPSE 4, `BadParameter` CONICAL_SURFACE 3. Per originating system: every file's `FILE_NAME` system is empty, so one `(unknown)` row: 1 matched, 3 mismatched, 28 refused, 1 OCCT-refused. No `Units`, validation-SDR or unreached-solid refusal remains (M2 held). The premise check's counts (2026-10-30, `rumi_step::read` before M1) were 4 read and 29 refused (12 `Unsupported`); after M2, 4 read (1 matched, 3 mismatched) and 28 refused, plus the 1 OCCT-refused. R5's E3 exit (90% of the models OCCT reads) is not met: 1 of 32. The user accepted on [#1531] (CR [#1530]); the next row is reader coverage picked from these counts (`PcurveFit`, torus, cylinder, ellipse, apex cone, and the `free_curves` mismatch). Run under `RUMI_CORPUS`, two tests fail on the fetched directory: `committed_tier_scores` asserts no mismatch (the 3 `free_curves` mismatches fail it) and `scoreboard_is_the_committed_tier` asserts the committed tier's file list; the scoreboard print is the measurement.

Row Z's scoreboard run (plan [#1569], [#1586], 2026-11-05 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test -p rumi-step --test corpus -- --nocapture`, head a6d3fb1): of the 33 files OCCT refused 1 (`nist_ftc_08_asme1_ap242-e1-tg`, outside the denominator); of the 32 it reads, 15 matched (47%), 1 mismatched (CTC 5 rd, `counts`) and 16 `rumi-step` refused, row X's 1 matched, 3 mismatched and 28 refused before. No file panics. Each first refusal by class: `LoopNotClosed` 11 (CTC 2 ap242-e2, CTC 4 ap203 and rd, CTC 5 ap203, FTC 6 ap242-e2, FTC 7 ap242-e2, FTC 8 ap242-e2 and rc, FTC 10 ap242-e2, FTC 11 ap242-e2, STC 8), `PcurveFit` 4 (CTC 4 ap242-e1, CTC 5 ap242-e1, STC 7, STC 10), `OuterBound` 1 (CTC 2 ap203). X's 3 `free_curves` mismatches (CTC 3 ap242-e2, FTC 9 ap242-e1, STC 9) now match; the one mismatch, CTC 5 rd, is new to the read. R5's E3 exit (90% of the models OCCT reads) is not met: 15 of 32, 47%. Per originating system: one `(unknown)` row, as every `FILE_NAME` system is empty. The run still fails two tests on the fetched directory, as X's did: `committed_tier_scores` asserts no mismatch (CTC 5 rd) and `scoreboard_is_the_committed_tier` asserts the committed tier's file list; the scoreboard print is the measurement.

Row AA's scoreboard run after case A (plan [#1752], [#1757], 2026-11-06 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`, head 3f5e20b plus the unskipped `octant_matches_the_oracle`): of the 33 files OCCT refused 1 (`nist_ftc_08_asme1_ap242-e1-tg`, outside the denominator); of the 32 it reads, 22 matched (69%), 0 mismatched and 10 `rumi-step` refused, row Z's 15 matched and 1 mismatched before. First refusals: `PcurveFit` 4 (CTC 4 ap242-e1, CTC 5 ap242-e1, STC 7, STC 10), `LoopNotClosed` 3 (FTC 7 ap242-e2, FTC 10 ap242-e2, FTC 11 ap242-e2), `OuterBound` 1 (CTC 2 ap203), `Nurbs` 1 (CTC 2 ap242-e2), `Brep` `ToleranceAboveCeiling` 1 (FTC 6 ap242-e2). R5's 90% (29 of 32) is not met. Kill check, AA / R5: the cases still in hand (B and C for `LoopNotClosed`, D for `OuterBound`) reach at most 4 of the 10, so 26 of 32 (81%); the other 6 (`PcurveFit` 4, `Nurbs`, `ToleranceAboveCeiling`) have no case in the plan, so the cases in hand cannot reach 29 of 32: the kill criterion's escalation to the user. The run still fails `scoreboard_is_the_committed_tier` on the fetched directory, as before; the scoreboard print is the measurement.

Row AA's final scoreboard run (plan [#1752], [#1768], [#1888], 2026-11-09 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`, head 9098f88, after [#1883] and [#1885]): the run on all 33 files, with no symlink subset and no panic ([#1876]; the earlier record's panic on FTC 6 ap242-e2 was [#1879]'s defect on the healed route, fixed by [#1883]). Of the 33 files OCCT refused 1 (`nist_ftc_08_asme1_ap242-e1-tg`, outside the denominator); of the 32 it reads, 24 matched (75%), 0 mismatched and 8 `rumi-step` refused, row AA's 22 matched and 10 refused after case A. First refusals: `PcurveFit` 5 (CTC 4 ap242-e1, CTC 5 ap242-e1, FTC 11 ap242-e2, STC 7, STC 10), `Unsupported` B_SPLINE_SURFACE_WITH_KNOTS 1 (CTC 2 ap203), `Nurbs` 1 (CTC 2 ap242-e2), `Brep` `ToleranceAboveCeiling` 1 (FTC 6 ap242-e2, `read`'s refusal at the ceiling). Healed column (ADR-0041, `read` refuses and `read_healed` matches; not counted toward R5): 6, the five `PcurveFit` files and FTC 6 ap242-e2. R5's 90% (29 of 32) is not met: 24 of 32, 75%. Print lines of the 24 matched files, `widened <n>, largest <to>, declared <u> (<to/u>)`: CTC 1 ap203 4, 6.55e-3 mm, 5.08e-2 mm (0.13×); CTC 1 ap242-e1 14, 3.37e-3, 1e-2 (0.34×); CTC 1 rd 4, 6.55e-3, 5.08e-2 (0.13×); CTC 2 rc 78, 3.86e-2, 1.192e-1 (0.32×); CTC 3 ap203, CTC 3 ap242-e2, CTC 3 rc, CTC 4 ap203, CTC 4 rd, FTC 6 rd, FTC 8 ap242-e2, FTC 8 rc, FTC 9 ap242-e1, FTC 9 rd, FTC 11 rb, STC 6, STC 8 and STC 9: none widened; CTC 5 ap203 18, 9.09e-3, 5.08e-2 (0.18×); CTC 5 rd 6, 1.82e-2, 9.32e-2 (0.20×); FTC 7 ap242-e2 50, 3.46e-2, 1.27e-1 (0.27×); FTC 7 rd 40, 5.92e-3, 1.0e-2 (0.59×); FTC 10 ap242-e2 5, 2.18e-3, 5e-3 (0.44×); FTC 10 rb 4, 2.18e-3, 1e-2 (0.22×); no file passes 0.59× its declared value. Kill check, AA / R5: the cases in hand are all built and the rate is 24 of 32, 5 short of 29; the eight refusals have no case in the plan (six of them are the healed column's, ADR-0041), so the kill criterion's escalation to the user fires. The run still fails `scoreboard_is_the_committed_tier` on the fetched directory, as before; the scoreboard print is the measurement.

Row Z's count by case (plan [#1569]'s Ground truth, 2026-11-03, MacMini1; `rumi_step::read` at `IMPORT_BOOLEAN` on the 33 fetched files, the X scoreboard reproduced with the same totals, then each first refusal's entity inspected in its file): `PcurveFit` 8: in 7 the edge curve itself lies off its face's surface (max distance 5.4e-3 mm CTC 1 ap203 and rd, 3.4e-3 CTC 1 ap242-e1, 1.9e-2 CTC 2 rc, 3.0e-3 FTC 7 ap242-e2, 1.1e-3 STC 10; FTC 11 ap242-e2's `LINE` lies on its plane and its vertices 2.5e-3 to 3.7e-3 off it), each above the 1e-3 mm edge tolerance and within the file's declared `UNCERTAINTY_MEASURE_WITH_UNIT` (5e-3 to 1.2e-1 mm); STC 7 carries FTC 7's edge on a B-spline face, gap 2.9e-3 (the off-surface distance not measured), so the fit is not what fails; `TOROIDAL_SURFACE` 7: 6 a seamless partial-turn concave fillet whose `v` reaches the tube cut at ±π ([#1404]: CTC 5 rd, FTC 6 ap242-e2, FTC 8 rc, FTC 10 ap242-e2 and rb, STC 8), 1 a seamless full turn bounded by two closed circles whose vertices differ in angle (FTC 11 rb); `CYLINDRICAL_SURFACE` 6: 4 two closed circles whose vertices differ in angle by 90° or 180° (CTC 3 ap203 and rc, CTC 4 ap203, FTC 8 ap242-e2), 2 a full-turn band of 12 edges with no seam beside one closed circle ([#932]: CTC 5 ap203 and ap242-e1); `ELLIPSE` 4: every one an edge curve between a plane and a cylinder or B-spline face, none a free curve or a lone trim (CTC 2 ap203, closed; FTC 6 rd, FTC 7 rd, STC 6, arcs); `CONICAL_SURFACE` at its apex 3: radius 0 at the placement, a drill-point face whose two generator edges meet at the apex vertex (CTC 2 ap242-e2, CTC 4 ap242-e1 and rd); the same class has a second form, a positive-radius cone whose face is closed by a `VERTEX_LOOP` at the apex (in CTC 1 ap203 and rd, CTC 2 ap203, CTC 4 ap203, CTC 5 ap203 and ap242-e1, FTC 6 rd, STC 6, STC 10), and STC 7's radius −2.9e-11 at a height is a third; read at 6e-3 and 2e-2 mm, the `PcurveFit` files refuse next on these (`VERTEX_LOOP` CTC 1 ap203 and rd, radius 0 CTC 1 ap242-e1, STC 7's negative radius) and on torus and cylinder. Census by `grep -c` per file: `TOROIDAL_SURFACE` in 20 files, `ELLIPSE` in 10, `CONICAL_SURFACE` in 24 (radius 0 in 5: CTC 1 ap242-e1, CTC 2 ap242-e2, CTC 4 ap242-e1 and rd, FTC 6 ap242-e2; an apex `VERTEX_LOOP` in 9; X's review census of 22 and 25 counted differently); no file carries a `PCURVE`. The 3 `free_curves` mismatches match OCCT on counts, bbox, area and volume (a scratch `score_model` with the free-curve check after the mass check): rumi counts 1, 58 and 118 `GEOMETRIC_CURVE_SET`s, each reached from a `GEOMETRICALLY_BOUNDED_WIREFRAME_SHAPE_REPRESENTATION`, as spec E3-06 counts them, and the record says 0 because Gmsh drops free curves (as on the Cooke): the difference is the record's, not the reader's. phos-core and phos (`origin/main`, 2026-11-03) call neither `cone_patch` nor `ruled_patch`.

Row X's premise check (plan [#1359]'s Ground truth, 2026-10-29, MacMini1, `grep -c` per file; [#1363]): NIST's MBE PMI STEP files (`NIST-PMI-STEP-Files.zip`, 13,976,599 bytes, sha256 `8fa78429…1911`, terms "can be used without any restrictions") unzip to 33 files, 56.7 MB, 11 parts (CTC 1–5, FTC 6–11, each geometry-only, AP203 for CTC and AP242 with PMI) plus 5 STC AP242 files; 22 of 33 files and 8 of 11 parts carry `TOROIDAL_SURFACE` or `RATIONAL_B_SPLINE_*` (CTC 1, CTC 3 and FTC 9 are clean), and every `FILE_NAME` has an empty `originating_system`, so per-system totals cannot come from the header on that tier. ABC and Onshape public documents were not sampled.

`gh` colours its JSON output under `GH_FORCE_TTY`, and `CLICOLOR_FORCE` overrides `NO_COLOR`, so a `scripts/` row
that parses `gh` output sets both `CLICOLOR_FORCE=0` and `NO_COLOR=1`, as `scripts/check-immutable.sh`'s label check
does (plan [#422]: three review rounds, [#450], [#451]).

`fixtures/step/triplet.step` is a different assembly from the Cooke, not a clean copy of it: its rims (r 12.43, 6.526, 9.81) and z ranges
are the Cooke's bounding boxes, which belong to the untrimmed BSpline optical surfaces; the Cooke's rims are r 9.500,
5.000, 7.500, and its Lens 2 is biconcave where the triplet's is convex (`12-cad-healing.md`, "Lens 2 at the
micrometre scale"; 2026-10-14). Its tests are self-consistent and stand. A row that compares triplet and Cooke
results, or reads the triplet as the Cooke, rebuilds it first (new expected values: an ADR and `tests-changed-approved`).

Since plan [#659] (PR [#665]) `mesh.py` merges coincident nodes on every run, so a failed `fragment` bond can pass the
coincident-node checks ([#711]: with `fragment` stubbed out, `two_slab.step` still gives two volumes sharing 14 triangles
and no coincident node). A row that relies on bonding on the Gmsh path checks for shared interior triangles (as `cooke.rs`
and `triplet.rs` do), or has `mesh.py` report the merged-node count, not only that the checkers pass.

truck-geometry 0.5's `uuder`/`vvder` are wrong at degree 3 in the differentiated direction, rational or not (`11-quirks.md`,
[#766]; CR [#760]): a row that uses truck as a reference compares second partials against a central difference of its first
partials, with the step justified by a measured derivative bound (`NURBS_FD_STEP` 1e-6, CR [#763], [#771]). phos-core keeps
its own NURBS copy until its plan switches the call sites (the user's, PR [#737]); the two copies drift from phos-core
`e7b5cc4`, the SHA `rumi-nurbs/README.md` records, so a row that changes `rumi-nurbs`'s public API checks that plan's state
first (Risks: API churn).

`BrepBuilder::build()` widens entity tolerances to the gaps it finds (ADR-0027), so a fixture broken on purpose is built and
then mutated: `Brep::move_vertex` is the only mutator so far, and `flip_trim`, `remove_face` and `set_trim_curve` from E1-06
wait for a consumer (plan [#774], CR [#803]). A row that adds a mutator ends it with `debug_check` (ADR-0026: debug builds run
`rumi_validate::BrepChecks` after `build()` and every mutator, release builds do not).

A tool that calls a live service refuses every unknown argument from its first item, `--help` included: in plan [#1077]'s M4 the
reviewer ran `tess.py --help`, which created seven Onshape scratch documents, and the refusals took five review rounds ([#1193],
[#1201], [#1205], [#1207]; PR [#1096]). `rumi-mesh-surf` (plan [#1077]) meshes every fixture watertight from `rumi-brep`
entities with spade's CDT (ADR-0031) and `brep:<i>` tags on untagged faces (ADR-0032); the Cooke needed its edge-to-face
tolerance widened to `IMPORT_COOKE` 2 µm (CRs [#1153], [#1156]: real exports carry micrometre gaps), and `closest_point` misses
on one of its edges ([#1154], row U). Rows of T's shape ran four times their planned items again (19 planned, 67 items, 37 CRs).

Gmsh 4.15.2's `gmsh.algorithm.tetrahedralize` returns a strict subset of a point set's Delaunay tets (hull tets missing, no
Steiner point: 200 points, 1048 against 1131; 10^4, 65357 against 66410; [#1290], PR [#1237]), so it is no reference for tet
sets or counts; a row that compares with Gmsh reads `mesh_step`'s meshes by quality, volume and recovered faces. `rumi-mesh-tet`
ran 5.4e7 tets/min on 10^5 uniform random points with random insertion order and no spatial sort (ADR-0005's first evidence,
release, MacMini2), fifty times the 1e6 `04-meshing.md` calls enough, so throughput is no constraint on the fixtures.
Rows of V's shape ran 40 items against 15 planned, the four-times budget a fourth time.

### Open questions

Each blocks specific backlog items, not the roadmap.

| ID | Question | Default until answered | Blocks | Discussion |
| -- | -- | -- | -- | -- |
| OQ-1 | `phos-core` NURBS scope: curves only or surfaces? rational? derivative order? knot insertion? crate name/path? | **Answered 2026-09-26:** phos-core's NURBS code moves into rumi's `rumi-nurbs`; phos-core re-exports it (ADR-0014). Scope questions remain for E1-05; default: curves+surfaces, rational, 2nd derivatives, no knot insertion | E3-01 | If surfaces or second derivatives are missing, E3-01 grows by ~1 session; knot insertion is needed for trim splitting in healing (E3-10) and can be added in `rumi-brep` if phos-core lacks it. |
| OQ-2 | phos-core optical surface types and metrics | **Moved to phos-core** (ADR-0014) | E7-01 |  |
| OQ-3 | Is the downstream optics repo public? | **Answered 2026-09-26:** private and proprietary (ADR-0013); it calls rumi (ADR-0014) | E7-01 |  |
| OQ-4 | One monorepo or per-family repos? | **Answered 2026-09-26:** one private repo `ELEOptics/rumi` for the rumi crates | E0-01 |  |
| OQ-5 | Codename | **Answered 2026-09-26:** rumi, crate prefix `rumi-` (ADR-0015) | E0-01 |  |
| OQ-6 | Team: human lead + agents only? | Yes. Waves run one item at a time (`Parallel waves: off`, CLAUDE.md) | Sizing of every work item |  |
| OQ-7 | Coupling model | One-way: thermal → structural → optical (standard STOP); the optical step is phos-core's. Iteration is a later feature | E7-03 | One-way. Two-way iteration (deformation changes thermal paths) is rare in lens assemblies and deferred. |
| OQ-8 | Sample assembly | 3-element refractive lens, aluminum barrel, two spacers, one retaining ring. Human builds in Onshape, exports STEP to `fixtures/step/`. **Landed 2026-10-09** (commit 0409431): `Cooke Triplet Barrel Demo.step`, solids `Barrel`, `Lens 1`–`Lens 3`, `Image Plane`; no spacers or retaining ring | E1-07 | Built by human in Onshape; AP242 STEP with named faces if possible (face names become tags). |
| OQ-9 | Fold rumi into phos-core, or keep separate repos? | **Answered 2026-09-26:** separate repos; phos-core and phos depend on rumi only (ADR-0014, ADR-0017). Revisit if paired PRs become routine (kill criterion) | E3-01 |  |
| OQ-10 | Materials: rumi needs thermo-mechanical properties (E, ν, ρ, α, k, cp) for metals and glasses; phos-core has a glass database with optical properties (n, dn/dT) | **Answered 2026-10-06 (user on [#187], ADR-0020):** by value. Every solver API takes properties by value per region; phos-core owns glass records and passes them by value; `rumi-materials` holds cited non-optical records looked up by name within a validity range, never a cross-repo key. (Adopted 2026-09-26 until then: one material name keyed both repos) | E2-03 | The name key is a brittle cross-repo interface: catalog spellings differ (N-BK7 / NBK7), vendor equivalents (Schott vs Ohara), renames and catalog versions, and temperature-range mismatches, all failing silently. Alternatives to weigh at the review: solver APIs take material properties by value so the name is only a convenience lookup; a stable material id (catalog + name + catalog version) with an explicit mapping table; phos-core supplying the full record. The E2-03 planner raises this with the human before scoping |
| OQ-11 | Exact reference for `rumi-predicates` (E2-06, R4's oracle): `rug` was named at approval, but it is LGPL-3.0+ (crates.io, 2026-10-06), which `deny.toml` denies by omission and the clean room forbids linking (ADR-0002) | **Answered 2026-10-28 (user on [#1221], with V's spec E4-06):** `num-rational` 0.4 (MIT OR Apache-2.0) in `[workspace.dependencies]`, `rug` dropped (PR [#1237]). The default until then: `num-rational` (MIT/Apache-2.0): `BigRational::from_float` is exact for every finite `f64`, and a cofactor determinant in `BigRational` needs no scaling code; a new dev-dependency, so the user approves it with the answer | E2-06 | Alternatives: `rug` behind the subprocess boundary (a Python `gmpy2` or `fractions` oracle under `tools/`); or trust `robust`'s own tests and drop the reference. Changing R4's oracle is the user's (Decision rights); V's planner raises it before scoping E2-06 (E2-06 on V since 2026-10-27) |
| OQ-12 | `scripts/check-immutable.sh`'s hand-written awk lexer (its `fn` regex and `islit`) has one gap per review round: [#358] (comments inside a multi-line `let`), [#363] (a raw string ending in a quote), [#365] (a nested `fn` ends the `-W` hunk), [#350] (adjacent functions merged, fails closed), [#448] (`vec![x; n]`, named constructors other than `new`/`from`, struct literals; plan [#422]'s M3 review). Patch each, or match "a `let` read by an `assert_eq!`" structurally with ast-grep (MIT, tree-sitter Rust; review 2026-10-11 finding 11)? A new tool dependency is the user's | Patch only what fails open on a form the tree has ([#349], row I, done); the five lexer gaps wait, none has a form in `crates/` that an assertion reads today | [#358], [#363], [#365], [#350], [#448] | ast-grep adds a binary to every clone and the gate; the awk has 18 commits and 135 lines. The next plan that lists `scripts/check-immutable.sh` beyond [#349] raises it before scoping |

### Backlog

Work-item candidates per row. Ids are stable: ADRs, specs and knowledge docs cite them. The planner turns
the next row's items into work-item issues; an item tagged `[SPEC]` gets a spec work item first (ADR-0012).
Estimates are agent-sessions (one focused worker session ≈ half a day).

Legend: `[SPEC]` spec required; `[ADR]` ADR required; `[ORACLE]` needs oracle harness;
`[HUMAN]` needs human action (Onshape, decisions); `G` gate at end of epic.
Adjust estimates as we learn.

#### E0 — Foundation (G0)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E0-01 | Scaffold workspace: `Cargo.toml`, crates as each plan needs them, `scripts/check.sh` (the gate; replaces the `just` recipes). Partly done at adoption: workspace manifest and `check.sh` exist, no crates yet (`check.sh` skips cargo until one does) |  | OQ-4, OQ-5 | 1 |
| E0-02 | Gate additions to `scripts/check.sh` (the license scan and bare-`#[ignore]` check are in it since plan [#4]): predicate lint (grep for raw float compare near `orient`/`insphere`), tolerance and assertion diff (ADR-0011) |  | E0-01 | 1 |
| E0-03 | ~~`CLAUDE.md`, `CONVENTIONS.md`, ADR log seeded with 0001–0012, spec template, WI template~~ Done at workflow adoption (2026-09-26) |  | E0-01 | 1 |
| E0-04 | ~~Knowledge base import: move `docs/knowledge/*` from this bundle, verify links, add index~~ Done at workflow adoption (2026-09-26) |  | E0-01 | 0.5 |
| E0-05 | Fixture policy: what lives in repo (\<5 MB), what is fetched (ABC subset script, checksummed). Cut from plan [#453] (no fetched fixture); its first consumer is E1-08's corpus ("Volume mesher"); P's E1-03 runs on the in-repo fixtures only. On row X since 2026-10-29 | [ADR] | E0-01 | 0.5 |

#### E1 — Research and specs (G1: human confirms solver sourcing and kernel port scope)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E1-01 | Deep research: open-source FEM/mesh/CAD options per `agent_docs/knowledge/09-research-backlog.md`; output `agent_docs/knowledge/10-solver-options.md` + a solver-sourcing ADR confirming in-house | [ADR] | E0 | 2 |
| E1-02 | License audit of the "read, port" rows of `agent_docs/knowledge/06-licenses.md` (openNURBS, truck, foxtrot, MFEM, Shewchuk, fenris) against upstream, plus the corrections ADR-0016 lists; linked deps are gated by `cargo deny`. Its ruststep, foxtrot and truck rows are corrected in P's E1-03 from `10-solver-options.md`; the full audit waits for a row that ports from MFEM or fenris |  | E0 | 0.5 |
| E1-03 | Evaluate `ruststep`: parse the fixtures (six AP214, one AP242; it ships AP201 and AP203 only); what `espr` generates from its AP214 EXPRESS; failure taxonomy; decide depend, fork or an own Part 21 reader for the `rumi-brep` subset. On row P since 2026-10-16, in-repo fixtures only | [ADR] | E0-05 | 1 |
| E1-04 | Evaluate `faer` sparse direct (LU/Cholesky) and CG+preconditioner on 100k-DOF synthetic systems; timings |  | E0 | 1 |
| E1-05 | Survey phos-core's NURBS code (`phos_tools::geometry::{nurbs,b_spline}`, `tools/src/geometry/` in its checkout) against OQ-1; write the move spec: what moves into `rumi-nurbs`, what stays (its `bvh`, `sample` coupling), how phos-core re-exports. On row N since 2026-10-15 | [SPEC] [HUMAN] | OQ-1 | 1 |
| E1-06 | ON_Brep port spec: entity set (Vertex, Edge, Trim, Loop, Face, Surface, Curve2d/3d), tolerance fields, orientation rules, what is out of scope (booleans, fillets). On row O since 2026-10-15 | [SPEC] | E0 | 2 |
| E1-07 | Sample assembly: human builds in Onshape, exports STEP (AP242) + parts (done 2026-10-09, commit 0409431, [#132]); agent writes `<stem>.faces.json` and `fixtures/README.md` with face-tag expectations (row G) | [HUMAN] | OQ-8 | 0.5 |
| E1-08 | Corpus: done on row X (ADR-0034: 8 NIST files committed in `fixtures/step/nist/`, 33 fetched by `tools/corpus/fetch.py` from `fixtures/corpus.toml`, checksummed; the ABC `corpus.yml` nightly is dropped, [#1561]'s roadmap half). On row X since 2026-10-29 (from "Volume mesher") |  | E0-05 | 1 |
| E1-09 | ~~Evaluate `robust`~~ Settled by plan [#4]: `rumi-predicates` wraps `robust` (adaptive precision, exact fallback) |  |  | 0 |

#### E2 — Core crates (G2)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E2-01 | `rumi-core`: units (Length, Temperature, Force, Angle, Stress), `Frame`, `Transform`, ids, error enum with `NotImplemented` | [SPEC] | E0 | 1 |
| E2-02 | `rumi-core::tolerance`: `DistTol`, `AngTol`, `ParamTol` newtypes; single registry module; doc comment per constant with unit and justification | [ADR] | E2-01 | 0.5 |
| E2-03 | `rumi-materials`: schema (E, ν, ρ, α, k, cp, validity range, citation; dn/dT is phos-core's, OQ-10); seed set of non-optical materials; lookup by name+temperature. No glass records, no TOML loader and no "every phos-core catalog glass resolves" test (ADR-0020) |  | E2-01 | 1 |
| E2-04 | `rumi-jobs`: run dir layout, manifest schema (`schemars`), content-hash cache, provenance DAG, `submit/status/result/cancel` | [SPEC] | E2-01 | 2 |
| E2-05 | `rumi-validate` skeleton: `Validate` trait, report type (done, row F), debug-build auto-run hook (on row O since 2026-10-15: the first mutating consumer) |  | E2-01 | 0.5 |
| E2-06 | `rumi-predicates`: wrap the remaining `robust` predicates (incircle, insphere); property tests vs an exact reference (OQ-11; `rug` until the user answers it, LGPL-3.0+). On "Volume mesher" since 2026-10-06; `insphere` and its perturbed `insphere_sos` on V since 2026-10-27, `incircle` with E4-13 (review 2026-10-27 findings 2 and 7) | [ORACLE] | E2-01, OQ-11 | 0.5 |

#### E3 — Kernel (G3: STEP → rumi-brep round trip matches OCCT on fixtures + 90% of corpus)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E3-01 | Move NURBS into `rumi-nurbs` per the E1-05 spec; tests against the oracle that spec approves (not `rug`: LGPL-3.0+). phos-core's side (re-export, switch the call sites) is an phos-core plan. On row N since 2026-10-15 | [HUMAN] | E1-05 | 2 |
| E3-02 | `rumi-brep` topology: port ON_Brep entities per E1-06; arena storage; Euler-Poincaré check in `rumi-validate`. On row O since 2026-10-15 | [SPEC] | E1-06, E2 | 3 |
| E3-03 | `rumi-brep` trims and pcurves: 2D curves in surface parameter space, loop orientation, trim ↔ edge sense; checker: loops close, senses opposite on shared edges. On row O since 2026-10-15 | [SPEC] | E3-02 | 2 |
| E3-04 | `rumi-brep` tolerance model: per-entity tolerances (Jackson 1995); ADR on global vs local. On row O since 2026-10-15 | [ADR] | E3-02 | 1 |
| E3-05 | `rumi-brep` queries: bbox, point-on-face, closest point (Newton on surface), face normal, edge tangent, mass properties by divergence theorem. On row Q since 2026-10-18 ("B-rep queries" since 2026-10-16) | [SPEC] | E3-03 | 2 |
| E3-06 | `rumi-step` reader: AP203/214/242 subset → `rumi-brep`; entity coverage table; unsupported → typed error; the analytic surface types O left (plan [#774] Non-goals). On row P since 2026-10-16; the torus and rational B-splines on row Y since 2026-10-29; the ellipse, apex cone, seamless cylinder forms, torus cases, pcurve fits and the free-curve rule on row Z since 2026-11-02 | [SPEC] | E1-03, E3-03 | 3 |
| E3-07 | `step_import` client in `rumi-mesh-gmsh` (Gmsh's `occ` kernel, ADR-0004; done on row P, 2026-10-16); `heal` and `tessellate` wait for their consumers; timeouts; version pin | [ORACLE] | E0 | 1.5 |
| E3-08 | Oracle tests: for each fixture and corpus model, compare `rumi-step` vs OCCT on face count, edge count, bbox, area, volume (tolerances in registry). Counts (per solid, free curves excluded) and bbox on row P since 2026-10-16; area and volume on row Q since 2026-10-18 (they need E3-05's mass properties, and `step_import` to record them); the corpus half (the scoreboard, R5's 90%) on row X since 2026-10-29 | [ORACLE] | E3-06, E3-07 | 1 |
| E3-09 | Face tagging. v1 on the Gmsh path (done, plan [#60]): solid names from `getEntityName` after fragmenting; face names from a human-editable map `<stem>.faces.json`, a point per face, since STEP face labels never reach Gmsh (spike [#62]: `Geometry.OCCImportLabels` gives no `$PhysicalNames`); both written to `names.json`. v2 from STEP names and colours plus a geometric fallback, after E3-06 |  | E4-04 (v1), E3-06 (v2) | 1 |
| E3-10 | Minimal healing: sew faces within tolerance, fix trim gaps, report what changed. On "Surface mesher" since 2026-10-16 (its consumer; E4-14 names it v2's healing); on "B-rep healing" since 2026-10-24 (split from T, plan [#1077]) | [SPEC] | E3-04 | 2 |
| E3-11 | Manual Onshape oracle procedure: human exports tessellation at fixed chord/angle tolerance for fixtures; stored as golden reference with ADR-guarded hashes. Since 2026-10-16: the mass properties (`props.toml`) on row Q (2026-10-18), through E3-05; the tessellation goldens on "Surface mesher" | [HUMAN] | E1-07 | 0.5 |

#### E4 — Meshing (G4: tet mesh of sample assembly with min dihedral > 15°, all optical faces tagged, passes all checkers)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E4-01 | `rumi-mesh` types: `SurfaceMesh`, `VolumeMesh`, tags, sizing field trait, IO (legacy VTK, MSH 4.1; XML or OBJ only when a consumer needs one, via `vtkio`) | [SPEC] | E2 | 1.5 |
| E4-02 | `rumi-validate` mesh checkers: conformity, orientation, manifoldness, watertightness, Euler, Delaunay property (a `rumi-mesh-tet` test helper on V since 2026-10-27, promoted to `rumi-validate` on AB since 2026-11-06; the rest done, row F), quality histograms |  | E4-01 | 1.5 |
| E4-03 | `inspect_mesh` tool: text report (worst 10 elements, histograms, components) ; quality fields (dihedral, aspect) as VTK cell data that `tools/render/render.py` draws. On "Agents" since 2026-10-06 (E8-02's `inspect`) |  | E4-02 | 1.5 |
| E4-04 | `rumi-mesh-gmsh` subprocess fallback behind `Mesher`; temporary; documented GPL isolation |  | E4-01 | 1 |
| E4-05 | `rumi-mesh-surf` v1: per-face parametric-space CDT (Ruppert via `spade` (`ConstrainedDelaunayTriangulation::refine`)), curvature sizing, trim boundaries sampled to chord tolerance, edge matching across faces → watertight | [SPEC] [ORACLE] | E3-05, E4-02 | 3 |
| E4-06 | 3D Delaunay core: Bowyer-Watson with `rumi-predicates`, point location, symbolic perturbation for degeneracies; property tests on adversarial generators. On V since 2026-10-27 (`rumi-mesh-tet`, ADR-0005) | [SPEC] | E2-06, E4-02 | 3 |
| E4-07 | Boundary recovery (Si 2015): constrained facets/segments, Steiner insertion policy, recovery report. On W since 2026-10-29 (`rumi-mesh-tet`, on T's surface meshes) | [SPEC] | E4-06 | 3 |
| E4-08 | Delaunay refinement with sizing field (Shewchuk 1998 / CDS ch. 8); termination guarantees documented. On AB since 2026-11-06 (`rumi-mesh-tet`, on W's recovered meshes) | [SPEC] | E4-07 | 2 |
| E4-09 | Sliver handling: quality measure, perturbation/exudation pass, fallback to local remesh; report | [SPEC] | E4-08 | 2 |
| E4-10 | Tet10 promotion: mid-edge nodes projected to surface for boundary edges |  | E4-08 | 1 |
| E4-11 | Corpus scoreboard: per-model pass/fail, min dihedral, max aspect, count, time; JSON in the run dir; regression check in the local gate |  | E4-06, E1-08 | 1 |
| E4-12 | Auto-minimizer: shrink failing point sets / STEP entity sets to smallest repro; store in `fixtures/repro/` |  | E4-06 | 1.5 |
| E4-13 | `rumi-mesh-axi`: 2D CDT of cross-section + revolve/sweep → Hex8/Wedge6 (deferred until Hex elements exist) | [SPEC] | E5-01 | 2 |
| E4-14 | Healing before `fragment` on the Gmsh path: interference, gaps and unmeshable rims in real exports (E1-07); spike (row H, done: `12-cad-healing.md`, ADR-0022), then the prototype in `rumi-mesh-gmsh` (row M, "CAD healing", next 2026-10-13: ADR-0022 picked the scripted triplet fixture, row I, for v1). E3-10 is v2's in-house healing | [ADR] | E1-07, E4-04 | 3 |

#### E5 — FEM core and thermal (G5: all analytic thermal benchmarks pass; MMS convergence order verified)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E5-01 | `rumi-fem`: element trait, Tet4/Tet10 shape functions and derivatives, Gauss quadrature tables, Jacobian checks | [SPEC] | E4-01 | 2 |
| E5-02 | `rumi-fem` assembly: DOF numbering, sparse COO→CSR, Dirichlet by elimination or penalty (ADR), Neumann/Robin integration on tagged faces | [ADR] | E5-01 | 2 |
| E5-03 | `rumi-fem` solve: `faer` sparse Cholesky/LU; CG+Jacobi/IC fallback; solver report (residual, time, nnz) |  | E1-04, E5-02 | 1 |
| E5-04 | `rumi-thermal` steady conduction: BC set per §2.3; typed load/BC model; result type with units | [SPEC] | E5-03 | 2 |
| E5-05 | Thermal verification suite: 1D rod linear, rod with generation, sphere with convection; MMS order test; tolerances in registry |  | E5-04 | 1.5 |
| E5-06 | Thermal transient (implicit Euler), time-step control, checkpointing to run dir (v1.1) | [SPEC] | E5-04 | 2 |

#### E6 — Structural (G6: patch tests, cantilever, free/constrained thermal expansion pass; MMS order verified)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E6-01 | `rumi-structural` linear elastic static: B-matrix, isotropic constitutive, body loads (gravity), traction on tagged faces, point loads via nearest node with warning | [SPEC] | E5-03 | 2.5 |
| E6-02 | Thermal strain load from `rumi-thermal` result on same mesh; reference temperature per material |  | E6-01, E5-04 | 1 |
| E6-03 | Mount idealizations: fixed, pinned, prescribed displacement, kinematic (3-2-1) via local frames and MPC/penalty (ADR) | [ADR] | E6-01 | 2 |
| E6-04 | Stress recovery: element stress, von Mises, principal; nodal averaging with flag |  | E6-01 | 1 |
| E6-05 | Structural verification suite: patch tests, cantilever, free plate ΔT, constrained bar ΔT; MMS |  | E6-02 | 1.5 |
| E6-06 | Cross-check vs open-source solver chosen in E1-01, run as subprocess on the same mesh; stored references | [ORACLE] | E6-05 | 1.5 |

#### E7 — Fields for phos-core (was: STOP coupling and optics; most items moved to phos-core, ADR-0014)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E7-01, E7-02, E7-04–E7-08 | Moved to phos-core (ADR-0014, ADR-0017); ids stay reserved |  |  |  |
| E7-03 | Field export (done, plan [#60], ADR-0018): temperature and displacement fields on tagged faces and elements, with frames, units and provenance, in a form phos-core reads (interpolation to an aperture grid is phos-core's) |  |  | 1.5 |

#### E8 — MCP servers, CLI, agent guide (G8: a fresh agent completes a thermal-structural run from `docs/agent-guide.md` alone)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E8-01 | MCP scaffolding on `rmcp` (pin it; its `#[tool]` macros and schemars schemas, no macro of our own), one job-backed long-call helper | [SPEC] | E2-04 | 1.5 |
| E8-02 | `rumi-mcp-geom`, `rumi-mcp-mesh`: import, tag, mesh, inspect |  | E8-01, E4 | 1 |
| E8-03 | `rumi-mcp-thermal`, `rumi-mcp-structural` |  | E8-01, E5, E6 | 1 |
| E8-04 | Moved to phos-core (ADR-0014, ADR-0017); id stays reserved |  |  |  |
| E8-05 | `rumi-cli` mirroring every tool; scripted end-to-end session in the local gate |  | E8-03 | 1 |
| E8-06 | `docs/agent-guide.md`: sequencing, failure modes, what to check after each step; contract tests |  | E8-05 | 1 |

#### E9 — UI spec (G9)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E9-01 | Moved to phos, the GUI over phos-core and rumi (ADR-0017); id stays reserved |  |  |  |

### Risks

| Risk | Signal | Response |
| -- | -- | -- |
| Surface mesher watertightness across faces | E4-05 oracle diffs on shared edges | Snap to shared edge samples first; edge-first meshing |
| rumi API churn breaks phos-core | phos-core follow-ups pile up after rumi changes | Public API is core (CLAUDE.md); additive changes; merge the repos if paired PRs become routine (OQ-9) |
| Agent test gaming | the gate's `#[ignore]` or tolerance diff fires | Reject PR; add to `agent_docs/knowledge/05-ai-failure-modes.md` |
| GPL contamination | `cargo-deny` or container scan finds GPL source | Purge, document, rewrite from paper |

The `ruststep`, sliver and material-key risks are kill criteria above.

## Deferred

The only record of a deferral (never an issue comment: workflow.md, Closing issues). One row per open issue that no row
cites and no open plan absorbs: the condition it waits for, or "outranked by <row or issue>", and the date it was first
deferred (from the Change log; the comments the 2026-10-18 pick left on the issues seeded the conditions). `/roadmap next`
rewrites it on every pick. A CR on an open plan is that plan's (its orchestrator triages it) and is not listed.

| Issue | Waits for | Since |
| -- | -- | -- |
| [#1565] | a rejected CR of plan [#1310] (W's kill criterion; the user chose study [#1598] on [#1566]), kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1699] | a rejected CR of plan [#1310], kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1689] | a rejected CR of plan [#1569], kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1665] | a rejected CR of plan [#1569], kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1615] | a rejected CR (study [#1598]'s download permissions; the user on [#1616]), kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1734] | a seamless torus face past about 1.2π in `v` in a counted file (the corpus faces are concave fillets of at most π/2), or the next CR on spec E3-06:101's circular-mean rule (Core; the fix cuts at the largest gap between the sorted sample angles) | 2026-11-06 |
| [#1648] | a torus band past 180° of the tube in a counted file (the corpus's two-circle torus faces span 39.9° to 163.5°), or the next item editing `topology.rs`'s torus `seam_curve` with behaviour | 2026-11-06 |
| [#1658] | nit: the next item editing `EDGE_CURVE`'s ends and geometry in `topology.rs` with behaviour (a refactor alone is not strictly smaller) | 2026-11-06 |
| [#1619] | nit: the next item editing the all-samples-at-a-pole refusal in `topology.rs` with a new test (no fixture reaches it today) | 2026-11-06 |
| [#1621] | nit: the next plan editing `topology.rs`'s older tests with the user's `tests-changed-approved` label (guarding an existing `.replace` chain is an ADR-0011 change) | 2026-11-06 |
| [#883] | AA's E3-06 amendment names `UnsupportedSchema`, `Units` and the zero-length `BadParameter` as staying refused (no counted file refuses on them; `LoopNotClosed` is AA's count); the issue closes on that sentence with no item | 2026-11-06 |
| [#1735] | gate time becomes the constraint (`cargo test -p rumi-step --test corpus` 35.3 s at 64 against 28.5 s at 8, within E3-05's budget), or the next item editing `rumi-brep`'s `builder.rs` gap sampling with behaviour; the committed tier passes at 8, so nothing fails by it | 2026-11-06 |
| [#1749] | nit: the next item editing `crates/rumi-validate/tests/brep.rs` (a second, stricter test is additive; tightening the committed assertion is an ADR-0011 change with the label); the fixture's only violation is the period gap today, so the test still pins [#1737] | 2026-11-06 |
| [#1746] | plan [#1310] merged (2026-11-06); now the next CR on spec E3-06 and `ORACLE_BBOX_TESS`'s justification (Core; the value is unchanged, 2.9 times the headroom instead of 3.5), both on plan [#1752]'s Files (its E3-06 amendment [#1747] and `tolerance.rs` [#1766]): AA's orchestrator's CR, else the next plan listing them | 2026-11-06 |
| [#1719] | the next item editing `crates/rumi-mesh-tet/src/recover.rs` with a mesh that shows the cost (W's M2 review backlog; plan [#1310] merged without it; AB reads `Recovered` and does not edit the file: review 2026-11-06 finding 2) | 2026-11-06 |
| [#1720] | the next item editing `recover.rs`'s Steiner placement on a tilted patch (W's M2 review backlog; plan [#1310] merged without it; AB does not edit the file: review 2026-11-06 finding 2) | 2026-11-06 |
| [#1721] | a fixture with a zero-area seed triangle on a bent face, or the next item editing `crates/rumi-mesh-tet/src/patch.rs`'s seed rule (W's M2 review backlog; plan [#1310] merged without it; AB does not edit the file: review 2026-11-06 finding 2) | 2026-11-06 |
| [#1722] | the next item editing `crates/rumi-mesh-tet/src/cavity.rs`'s expansion with a mesh that shows it absorbing a recovered facet (W's M2 review backlog; plan [#1310] merged without it; AB's interior insertion is that hazard, so its planner takes it as an Existing issue) | 2026-11-06 |
| [#1723] | the next item editing `recover.rs`'s planarize with an exactly flat face it moves a node off (W's M2 review backlog; plan [#1310] merged without it; AB has no quality pass and does not edit the file: review 2026-11-06 finding 2; the sliver pass is "Volume mesher"'s) | 2026-11-06 |
| [#1520] | the next item editing `topology.rs`'s product loop (`:259`), or a spec E3-06 amendment that names the rule (refuse an item under two products, or build it under both); no corpus file does it today | 2026-11-02 |
| [#1501] | nit: the next item editing `fixtures.rs`'s tolerance routing, or a fixture whose name misroutes `has_bspline` (none today) | 2026-11-02 |
| [#1493] | nit: the next item editing `corpus.rs`'s scoreboard writer with behaviour | 2026-11-02 |
| [#1353] | the next item editing `read_healed`'s `LINE` pre-pass (its `CIRCLE` arcs and synthesised seams stay on the unhealed vertex points), or a row reading other exports through `read_healed` (the corpus calls `read` only: review 2026-11-02 finding 8) | 2026-10-29 |
| [#1481] | the next plan listing `tools/oracle-gmsh/step_import.py` and `crates/rumi-mesh-gmsh/src/record.rs` (the oracle protocol `agent_docs/oracles/gmsh.md` is Core); the one OCCT refusal today is a Gmsh SIGSEGV in `importShapes`, so X's count stands | 2026-11-02 |
| [#1503] | nit: an ADR-0011 test merge with the user's `tests-changed-approved` label, when the Gmsh test time matters (one more `step_import` per run today) | 2026-11-02 |
| [#1561] | the next plan listing `.github/workflows/ci.yml` (Core: its comment names the dropped ABC nightly); the roadmap's E1-08 half is done in the 2026-11-02 pick | 2026-11-02 |
| [#1562] | the next plan listing `tools/corpus/fetch.py` (Z runs it and does not edit it), or a fetch that fails on size or a missing path (none seen on the 33 files) | 2026-11-02 |
| [#1340] | the next item editing `crates/rumi-mesh-tet/src/recover.rs` with a mesh that shows the cost (W's M1 review backlog for [#1319]; plan [#1310] merged without it; AB does not edit the file: review 2026-11-06 finding 2) | 2026-10-29 |
| [#1341] | nit: the next item editing `crates/rumi-mesh-tet/src/recover.rs` with behaviour (W's M1 review backlog for [#1319]; plan [#1310] merged without it; AB does not edit the file: review 2026-11-06 finding 2) | 2026-10-29 |
| [#1242] | the next plan listing spec E3-10 (Core: its Outputs and Algorithm disagree on when a vertex moves; plan [#1208], which raised it for its M3, closed with the spec as written) | 2026-10-29 |
| [#1355] | as \[#1242\]: spec E3-10's Test plan still promises the Cooke's `Widened` edge and exact curve equality; the same Core edit | 2026-10-29 |
| [#1354] | nit: the next item editing the heal centroid rule in `rumi-step`'s `read_healed` or `rumi-brep`'s `heal` with behaviour (one rule, two copies today) | 2026-10-29 |
| [#1356] | the next item editing `read_healed`, or a fixture whose widening survives the `LINE` pre-pass (`HealReport::widened` may always be empty on the STEP path; the corpus calls `read` only, so Z's count cannot supply one: review 2026-11-02 finding 8) | 2026-10-29 |
| [#1357] | nit: the next item editing `topology.rs`'s read pass with a new test (strengthening the [#1351] test is an ADR-0011 change with the label) | 2026-10-29 |
| [#1294] | the next plan listing `rumi-core::tolerance` with `crates/rumi-mesh-tet/src/lib.rs` (the 1e9 mm coordinate bound is a new Core constant; W merged without it, and AB lists neither: `tolerance.rs` is on plan [#1752]'s Files, [#1766]); a NaN ends in a panic, not a wrong mesh | 2026-10-29 |
| [#1280] | nit: the next plan listing `crates/rumi-mesh-tet/src/triangulation.rs` with the user's `tests-changed-approved` label (its fix edits a committed assertion, ADR-0011); W merged without rewriting `insert`; AB's planner asks for the label if AB's point insertion rewrites it | 2026-10-29 |
| [#1254] | a row that needs `tetrahedralize` faster and measures it (5.4e7 tets/min today, `04-meshing.md` calls 1e6 enough); the contract line it changes is spec E4-06's, Core | 2026-10-29 |
| [#1240] | the next plan listing `crates/rumi-step/tests/queries.rs` with the user's `tests-changed-approved` label (its fix changes O1's test logic, ADR-0011; plan [#1208]'s M1 review left it a plain issue) | 2026-10-29 |
| [#1241] | as \[#1240\]: the same test and label | 2026-10-29 |
| [#1244] | nit: the next item editing `crates/rumi-brep/src/query.rs` with behaviour and the label (its unit test's expected values are re-derived, ADR-0011; plan [#1208]'s M1 review left it a plain issue) | 2026-10-29 |
| [#1281] | a rejected CR, kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-10-29 |
| [#1203] | the next plan listing `tools/oracle-onshape/tess.py` with the user's `tests-changed-approved` label (`--out` required drops the `parse_args([]) is None` assertion, ADR-0011); a bare run exits 1 today, which fails closed | 2026-10-27 |
| [#1196] | the next plan listing spec E4-05 (Core: the bound per solid, an ADR-0011 change to O3 and O4 with the label, or the spec records per fixture, the user's); the worst error seen is 1e-3, so nothing passes only by the looser bound | 2026-10-27 |
| [#1195] | the next item editing `crates/rumi-mesh-surf/tests/onshape.rs`: a new test that the golden part names equal the STEP product names with no duplicate (a new test needs no label); today's goldens are unique | 2026-10-27 |
| [#1187] | nit: the next `crates/rumi-mesh-surf/src/face.rs` change with behaviour (a no-test refactor, which `check-tests-touched.sh` refuses alone); plan [#1208] does not list the file (its Non-goals) | 2026-10-27 |
| [#1182] | gate time becomes the constraint (the reviewer recommends leaving the test; removing one is an ADR-0011 change with the label) | 2026-10-27 |
| [#1178] | the next plan listing spec E4-05 or `face.rs`'s CDT insertion: implement step 4's uv scaling, or strike it from the spec (Core, the user's); the fixtures meet the chord without it and quality is R6's | 2026-10-27 |
| [#1177] | nit: the next `crates/rumi-mesh-surf/src/edges.rs` change with behaviour (visibility only; plan [#1077] took it out of M3 for that reason) | 2026-10-27 |
| [#1133] | `AngTol` gains an unchecked constructor, or the check is dropped as unreachable (no test can build the input: `AngTol::new` refuses it and the field is private) | 2026-10-27 |
| [#1127] | nit: the next `face.rs` change with behaviour (plan [#1077] took it out of M2 for that reason); plan [#1208] does not list the file (its Non-goals) | 2026-10-27 |
| [#1122] | a fixture with a void shell, or the next plan listing spec E4-05 (its Outputs line and the `rumi-validate` README say the same, Core); plan [#1208] does not list the spec (its Non-goals) | 2026-10-27 |
| [#1102] | nit: the next item editing `crates/rumi-validate/src/brep/tolerance.rs`'s `PcurveOnEdge` with behaviour (no measured slowdown: 19.13 s against 19.09 s); plan [#1208] does not list the file (its Non-goals) | 2026-10-27 |
| [#1078] | the next plan listing `scripts/setup.sh` (Core), or the user's CR: a render venv with pyvista pinned, or a pyvista-free half of the render tests; `scripts/tests/render.test.sh` skips with exit 77 until then | 2026-10-27 |
| [#1075] | cure's managed lines: the fix is in the cure repo's `director/catchup.sh`, or the writers agree with its order (`main`'s link block is by number since the 8f538bd catch-up); the user's, as [#287] and [#79] | 2026-10-24 |
| [#1016] | a rejected CR, kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-10-24 |
| [#1060] | the next item editing `crates/rumi-step/tests/fixtures.rs` (a test speed-up within E3-05's 30 s budget today) | 2026-10-24 |
| [#1003] | the next plan listing `rumi-brep`'s query unit tests with the user's `tests-changed-approved` label (its fix edits an existing test fixture, ADR-0011; plan [#1208] leaves it, its Existing issues): checked Breps in an integration test (`rumi-validate` depends on `rumi-brep`, so the unit tests cannot run `BrepChecks`), or spec E3-05 says why they are unchecked; `whole_sphere`'s seam pcurve with it | 2026-10-24 |
| [#1006] | its fix edits an acceptance test (ADR-0011): the next plan listing `crates/rumi-step/tests/queries.rs` with the user's `tests-changed-approved` label | 2026-10-24 |
| [#1007] | a fixture with a degenerate curve end (plan [#1208] does not rewrite `edge_tangent`, its Existing issues); exact zero or a constant is a spec E3-05 question | 2026-10-24 |
| [#988] | the next item editing `FreeCurveSet::curves`, or a fixture with a mixed `GEOMETRIC_CURVE_SET`; count all or `Unsupported` is an E3-06 amendment; or AA's count by case reaches it (Z's did not) (a model's first refusal is the scoreboard's; review 2026-10-29 finding 2) | 2026-10-24 |
| [#987] | a row that needs `bbox` well under a second on the Cooke (the CDT mesher classifies without it, plan [#1077] Non-goals; the volume mesher's sizing or point location, if it reads `bbox` per face) | 2026-10-24 |
| [#955] | a fixture closed in both directions (Y reads the fillet torus only, closed in `u`, and a torus face never reaches `closed_seam_trims`: review 2026-10-29 finding 6), or the next item editing `closed_seam_trims`; or AA's count by case reaches it (Z's did not) | 2026-10-18 |
| [#954] | nit: the next item editing `synthesise_seam` or `synthesise_closed_seam` | 2026-10-18 |
| [#933] | nit: the next item editing one of its four sites (`geometry.rs:429`, `topology.rs:720`, `:1131`, `pcurve.rs:39`) | 2026-10-18 |
| [#886] | the next item editing `pcurve.rs:35` or `topology.rs`'s inversion error mapping | 2026-10-18 |
| [#885] | the next item editing `topology.rs`'s `face()` (surface sharing) or `pcurve.rs`'s `GUESS_GRID`; the spec deviation is amended or kept with [#910]'s E3-06 amendment (in Q) | 2026-10-18 |
| [#884] | a fixture with many placed occurrences (the fixtures have at most 4, so the cost does not show), or the next item editing `topology.rs`'s `place`; or AA's count by case reaches it (Z's did not) (a model's first refusal is the scoreboard's; review 2026-10-29 finding 2) | 2026-10-18 |
| [#875] | a row reading other CAD exports (Facts for later rows, from PR [#850]), or the next item editing `topology.rs`'s `placements`; or AA's count by case reaches it (Z's did not) (a model's first refusal is the scoreboard's; review 2026-10-29 finding 2) | 2026-10-18 |
| [#867] | the item that exposes `step_import` through MCP (no tool calls it today); [#740] is the same kind map | 2026-10-18 |
| [#859] | a third driver in `rumi-mesh-gmsh` (not strictly smaller today) | 2026-10-18 |
| [#800] | a row that changes `rumi-nurbs` evaluation (its budget test; not a correctness hole) | 2026-10-16 |
| [#740] | the next plan listing spec E8-01 or editing `tools.rs`'s kind map; [#867] waits on the same map | 2026-10-15 |
| [#711] | the next row that relies on `fragment` bonding on the Gmsh path, or edits `mesh.py`'s node merge (Facts for later rows) | 2026-10-15 |
| [#696] | the user's Lens 2 decision (a `fragment` order ADR with `tests-changed-approved`, the rim rebuild, or the optical trim or tied contact) | 2026-10-15 |
| [#695] | a rejected CR, kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-10-15 |
| [#684] | the next item editing the heal cut in `rumi-mesh-gmsh` (a new test, not an edit, ADR-0011) | 2026-10-15 |
| [#652] | `CLAUDE.md` is Core; trimming it is the user's | 2026-10-13 |
| [#648] | its fix edits an existing test (ADR-0011): the next plan listing `rumi-validate/tests/tolerances.rs` with the user's `tests-changed-approved` label | 2026-10-13 |
| [#646] | the next item editing `rumi-mcp`'s `inspect` tool or `open_mesh` | 2026-10-13 |
| [#645] | the next item editing `rumi-validate/src/inspect.rs`, a public API | 2026-10-13 |
| [#630] | the next item editing `rumi-mcp/tests/stdio.rs` | 2026-10-13 |
| [#623] | a row that runs many jobs per server | 2026-10-13 |
| [#567] | the next item editing `rumi-ccx`; no row lists it | 2026-10-12 |
| [#565] | the next item editing `rumi-ccx`; no row lists it | 2026-10-12 |
| [#563] | the next item with a test that changes `steady_run_with`, `fixed_selection` or `constraints` | 2026-10-12 |
| [#542] | the next item editing `rumi-ccx`; no row lists it | 2026-10-12 |
| [#540] | a rejected CR, kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-10-12 |
| [#530] | the next item with a test that changes `nodal_stress` | 2026-10-12 |
| [#511] | the next item with a test that touches `msh.rs` | 2026-10-12 |
| [#466] | its fix edits an existing test (ADR-0011): the next plan listing `rumi-structural/tests/triplet_run.rs` with the user's `tests-changed-approved` label | 2026-10-12 |
| [#94] | a consumer outside rumi reads `VolumeMesh` | 2026-10-12 |
| [#448] | OQ-12: raised by S at scoping; the default (the lexer gaps wait, no form in `crates/`) stands unless the user picks ast-grep | 2026-10-11 |
| [#443] | a one-time `cargo clean` per clone, the operator's | 2026-10-11 |
| [#365] | OQ-12: raised by S at scoping; the default stands unless the user picks ast-grep | 2026-10-09 |
| [#364] | OQ-12: raised by S at scoping; deliberate local tampering (a gate run on a machine the agents do not control) | 2026-10-09 |
| [#363] | OQ-12: raised by S at scoping; the default stands unless the user picks ast-grep | 2026-10-09 |
| [#362] | the next plan listing `scripts/lint-predicates.sh` (no such form in the tree today) | 2026-10-09 |
| [#358] | OQ-12: raised by S at scoping; the default stands unless the user picks ast-grep | 2026-10-09 |
| [#350] | OQ-12: raised by S at scoping; fails closed | 2026-10-09 |
| [#324] | OQ-12: the actor check needs a design (cut by plan [#336] and by row I; review 2026-10-24 finding 2) | 2026-10-09 |
| [#302] | the next plan listing `rumi-validate`'s coincident-node check, or a mesh on which it is the slowest test | 2026-10-09 |
| [#287] | cure's managed lines | 2026-10-09 |
| [#226] | the next item with a test that changes `resolve`'s signature | 2026-10-06 |
| [#87] | CI turned back on | 2026-10-06 |
| [#81] | CI turned back on | 2026-10-06 |
| [#79] | cure's managed lines | 2026-10-06 |
| [#44] | the human's ADR-0011 verdict | 2026-10-05 |

## Change log

One bullet per entry (bare lines render as one paragraph). Newest first.

- 2026-11-10 [#1908] (user): coverage-keep. AC = Reader coverage 4 next, beside AB, for the two reader-side refusals (CTC 2 ap203's degree 1 x 3 band, [#1843]; CTC 2 ap242-e2's `rumi-nurbs` refusal, counted first); R5's bar stays at 90% (29 of 32). The reader reaches at most 26 of 32 (81%) under ADR-0041, so R5 stays unmet at AC's end and the bar question returns then. Applied by the pick above (headless on MacMini1).

- 2026-11-10 (`/roadmap next`, headless on MacMini1): waiting on [#1908], R5's bar after AA, the question row AA's exit reserved for this pick (AA done on PR [#1769] at 24 of 32, 75%; the user's `continue` on [#1877] read as another coverage row, and this pick asks the bar first, as the row says). New since [#1877]: FTC 6 ap242-e2 is `read`'s `ToleranceAboveCeiling` and matches healed ([#1874] closed by [#1883]), so 6 of the 8 refusals are ADR-0041's (the five `PcurveFit` and FTC 6, the healed column) and 2 are the reader's (CTC 2 ap203, [#1843]; CTC 2 ap242-e2, a `rumi-nurbs` refusal, uncounted): a coverage row reaches at most 26 of 32 (81%), the healed column counted 30 of 32 (94%) with no row. Options, recommended first: `coverage` (AC = Reader coverage 4 beside AB, the bar re-set to 81%), `coverage-keep` (the row, the bar at 90%, asked again at its end), `count-healed` (ADR-0041 superseded in part, R5 met now), `lower` (75%), `wait`. Weighed: AB (plan [#1772]) is open on MacMini2; "Volume mesher" is not independent of it; a reader row is (plan [#1772] lists `rumi-mesh-tet`, `rumi-validate`'s Delaunay check, spec E4-08, ADR-0038 and `07-references.md`; a reader row lists `rumi-step`, `rumi-nurbs`, `fixtures/step/` and spec E3-06, no tolerance constant). Backlog since the last pick: AA's review backlog [#1790], [#1795], [#1804], [#1805], [#1806], [#1843], [#1891] (none fails open; a reader row absorbs [#1843] and takes the others as candidates) and AB's [#1829], [#1830], [#1900], [#1901] (plan [#1772]'s files). No row picked; the Deferred table is rewritten by the pick that applies the answer.

- 2026-11-09 (plan [#1752] done, headless on MacMini1): row AA done on PR [#1769]. O1–O5 green in the full gate: cases A–D read, `StepSolid::declared` and `widened` are built, and `read_healed` follows ADR-0041 `healed-apart`. The final scoreboard is 24 of 32 (75%) with 6 more in the healed column (Facts), so R5's 90% is not met. The user answered the AA / R5 kill escalation `continue` on [#1877]. The next pick escalates R5's bar, as row AA says.

- 2026-11-06 (`/roadmap next`, headless on MacMini2): AB = Delaunay refinement next, split from "Volume mesher" beside AA, which is open on another Mac (plan [#1752] on MacMini1, PR [#1769], blocked on [#1770], the ADR-0041 decision). Since the last pick (2026-11-06, on MacMini1): W done on PR [#1323] (the bullet below); ADR-0038, 0039 and 0040 accepted at W's M2; no paired phos-core PR (OQ-9); no kill criterion fired (W's fired during W and the user chose study [#1598] on [#1566], settled by ADR-0040; AA has no CR yet). From PR [#1323]'s learning: `recover` changes its surface (pre-flips, `PLANAR_SNAP`), so `Recovered.mesh.boundary`, not the input surface, is the boundary AB keeps, a triangle inside a patch not guaranteed (ADR-0040); seven Steiner CRs on the Cooke before its solid 2 converged say its 0.1 mm rim is where AB's cap is tested (its kill row); `opt:` faces can carry Steiner points (ADR-0038), which AB avoids by freezing the boundary (review finding 10). Weighed: "Volume mesher" as written is still several plans (E4-08–E4-12), and E4-11's scoreboard reads the corpus through `rumi-step`, which plan [#1752] rewrites, so its first plan, E4-08 on W's recovered meshes, is its own row: it shares no file with plan [#1752] when its bound lives in the crate (no `rumi-core::tolerance` constant: `tolerance.rs` is on [#1766]) and it adds no ADR (ADR-0041 is [#1754]; W's ADRs collided with X's, CR [#1567]), as V and W were split beside U; the backlog holds no verified bug that fails open (unchanged since the morning pick: every issue opened since is AA's work item or its decision); [#1567], W's accepted CR, is closed as fixed elsewhere (commit 0a340b7 on PR [#1323], item [#1751]). Runner-up: a `rumi-mesh-tet` hardening row of [#1719]–[#1723], [#1340] and [#1341] (no verified bug in it; AB takes [#1722] and leaves the rest to the next item in their files). Deferred: 107 issues (the table; [#1746]'s condition moved to AA's CR; [#1565], [#1699], [#1689], [#1665] and [#1615], rejected CRs of closed plans, added). Trim: W's Scope and Exit cut, its kill criterion deleted; the Change log's oldest bullets deleted to ten.

- 2026-11-06: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted: no graded sizing field; the radius-edge bound and an optional uniform maximum edge length
  - 2: accepted: AB keeps [#1722] and [#1280]; the other six back to their "next item editing" conditions
  - 3: accepted: a baseline item first (`check_delaunay` with recovered facets exempt, in Facts); the Delaunay clause and E4-02's promotion follow it
  - 4: accepted: the spec's bound, above 2
  - 5: accepted: the exception computed from the input alone, empty on the bar
  - 6: accepted: the cap is 4 times Gmsh's node count on the solid, fixed in the row
  - 7: accepted: the bound is an in-crate quality target as `DEFAULT_FACE_BUDGET` is; the maximum length a caller argument with no default
  - 8: accepted through 10: no boundary split, so no last-resort order
  - 9: accepted: the spec names `Triangulation::insert` and `acute_vertices` as its primitives
  - 10: accepted: the boundary is frozen; rejected circumcentres go into the exception; interfaces stay conforming
  - 11: accepted: the link block restored with the 18 missing definitions; the trim cuts bullets only
  - 12: accepted: the baseline measures the minimum dihedral and the shortest feature per solid; the kill row names the cap

- 2026-11-06 (plan [#1310] done, headless on MacMini2): row W done on PR [#1323]: O1–O3 green in the full gate (spec E4-07 approved; `rumi_mesh_tet::recover` recovers `bar.step` with no Steiner point and each `triplet.step` and Cooke solid under the policy, checked by a replay of the reported Steiner points per coplanar patch). Scope changes by CR, each the user's: a Steiner point on a protected tag is the last resort, not refused (ADR-0038, CR [#1443]), so "none on an `opt:` face" became "each reported with its tag, the count on `opt:` tags printed"; `recover` pre-flips same-tag surface diagonals on protected tags (ADR-0039, CRs [#1482], [#1537]); after seven Steiner-policy CRs and study [#1598] (kill criterion W / R6 raised, the user chose a study over a pivot on [#1566]), coplanar patches are recovered as one facet (segments only, cavity facet recovery; ADR-0040, CR [#1685]); `PLANAR_SNAP` joined `rumi-core::tolerance` (CR [#1390]). Left for later rows, from W's M2 review: [#1719]–[#1723] (`rumi-mesh-tet`). Approved spec E4-07, `agent_docs/adr/`, `rumi-core::tolerance` and tests (`tests-changed-approved`) changed, so `merge.sh` may leave the merge to the user.

- 2026-11-06 (`/roadmap next`, headless on MacMini1): AA = Reader coverage 3 next, a new row from Z's re-run counts, beside W, which is open on another Mac (plan [#1310] on MacMini2, PR [#1323], M2 done 2026-11-05; its two ADRs renumber on CR [#1567]). Since the last pick (2026-11-02, on MacMini1): Z done on PR [#1589] (the bullet below); ADR-0037 (import uncertainty ceiling) accepted at Z's M1; no paired phos-core PR (OQ-9); no kill criterion fired: Z's narrowed signal (a class still refusing after one CR on its mapping) did not, since every class Z mapped reads and CTC 5 rd's `counts` mismatch is the fetched tier's stale 2026-10-31 record against the committed copy re-recorded on 2026-11-05 (the files are byte-identical), and the re-run's 47% is the exit fact this pick weighs, not a signal (review 2026-11-02 finding 5). From PR [#1589]'s learning: four committed-tier files refused behind the mapped classes (CR [#1678], M3 from 7 items to about 25), so a refusal found behind a mapped case is a CR; OCCT's records were wrong twice on CTC 5 rd (CR [#1697], CR [#1704]) and re-recording fixed both, so AA re-records the fetched tier first and expects oracle bugs; [#1740]'s implicit apex refuses an oblique rim ([#1745]). Weighed: "Volume mesher" is not independent of plan [#1310] (it refines W's recovered meshes in W's crate); the backlog holds no verified bug that fails open ([#1733] and [#1745] are typed refusals; [#1734] and [#1648] need a torus face no corpus file carries; [#1749]'s test still pins its bug), so features and backlog compete on value, and the coverage row, which rewrites `split_holes` and the synthesised seam, absorbs [#1733] and [#1747]; lowering R5's bar is the user's and is not asked again here: [#1531]'s `accept` ("R5 waits on more reader rows; the counts say which first") stands, and AA's exit names where it is asked (below 90% after this row). Runner-up: a hardening row of [#1735] and [#1749] (no verified bug in it, so it loses to the coverage row and both wait in Deferred). Deferred: 102 issues (the table; [#932] and [#1404] closed by PR [#1589], dropped; [#1735], [#1746], [#1749], [#1734], [#1648], [#1658], [#1619], [#1621], [#883] and W's M2 backlog [#1719]–[#1723] added; [#875], [#884], [#955] and [#988] now wait on AA's count). Trim: Z's Scope and Exit cut, its kill criterion deleted; the Change log's oldest bullets deleted to ten.

- 2026-11-06: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted: [#1734] and [#1648] to Deferred (no corpus face reaches them); [#1745] conditional on the count
  - 2: accepted: [#1658], [#1619] and [#1621] to Deferred, as [#954], [#933] and [#1357] wait
  - 3: accepted: [#883] to Deferred; the amendment names its three errors as staying refused, no item
  - 4: accepted in part: the cell's parenthetical cut to one line pointing at the preamble and this log; the preamble stays (review 2026-11-02 finding 2)
  - 5: accepted: the loosened-ceiling read is for the 4 `PcurveFit` files only; the kill row's second clause fires on the re-run after the first case's fix
  - 6: accepted: the plan's first item re-records the fetched tier (`tools/corpus/README.md`'s three commands) and writes the baseline to Facts
  - 7: accepted: three coverage rows, Y from [#1363], Z and AA from [#1531]
  - 8: accepted: the CTC 5 rd mismatch is the stale fetched record, dropped from the class list
  - 9: accepted: one scripted fixture per case in the gate; the committed-file branch dropped; sized one fixture and one mapping per case

- 2026-11-05 (plan [#1569] done, headless on MacMini1): row Z done on PR [#1589]: O1–O5 green (the E3-06 amendment and ADR-0037 approved at M1; the apex cone, ellipse edges, seamless periodic faces and partial-turn torus read; off-surface edges widen within the file's declared uncertainty; the committed tier `Matched` in full). The 33-file scoreboard (Facts) matched 15 of 32 (47%), up from X's 1; R5's 90% is not met. Left as backlog: [#1733], [#1734], [#1735], [#1745]–[#1747], [#1749].

- 2026-11-02 (`/roadmap next`, headless on MacMini1): Z = Reader coverage 2 next, a new row from X's counts, beside W, which is open on another Mac (plan [#1310] on MacMini2, PR [#1323], M2 parked: its kill row W / R6 fired again on CR [#1565], and the user answered `reject` on [#1566], a study on generated scenarios of how `rumi-mesh-gmsh` meshes the Cooke's volume plus the literature, which its orchestrator applies to the plan; its two ADRs renumber to 0035 and 0036 on [#1567]). Since the last pick (2026-10-30, on MacMini1): X done on PR [#1465] (the bullet below); ADR-0034 (corpus tiers) accepted; the kill row X / R5 fired at the scoreboard (1 of 32 models OCCT reads) and the user's `accept` on [#1531] kept R5's bar and named reader coverage from the counts as the next row; no paired phos-core PR (OQ-9). From PR [#1465]'s learning: two reader bugs showed only on real exports (a validation-property SDR read as a product chain, periodic loops not closing across the seam), so a row widening the reader expects more of the kind; NIST strips the originating system, so a per-CAD verdict needs another source; the two committed-tier tests fail under `RUMI_CORPUS` (the print is the measurement). Weighed under the independence rule: Z lists `rumi-step` and `rumi-nurbs` sources and tests, `fixtures/step/` and spec E3-06; plan [#1310] lists `rumi-mesh-tet`, spec E4-07, its ADRs, `07-references.md`, `11-quirks.md` and `rumi-core/src/tolerance.rs`: no file or Core path in common (Z writes no quirk and adds no constant while W is open). Runner-up: none ("Volume mesher" waits on W; every other row is done). Backlog, the issues plan [#1449] left, sorted: no verified bug; [#1524] and [#1527] are hardening in the file Z's spike rewrites and [#1514] and [#1435] ride its one spec amendment, so Z absorbs the four (churn beats age); [#1520], [#1501], [#1493], [#1481], [#1503], [#1561] and [#1562] deferred; [#1561]'s roadmap half applied to E1-08's cell. Trimmed as Next mode step 5: the done rows' Scope to one sentence and Exit to `-`, their kill criteria deleted (A–V, X, Y; `git log -p` keeps them), the Change log to 10 bullets. Deferred: 90 issues.

- 2026-11-02: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted in part: [#1520], [#1501] and [#1493] back in Deferred; [#1514] stays, since it rides the one spec amendment and refuses no model
  - 2: rejected: the Change log is trimmed to 10 bullets, so a row's parenthetical and the Plans preamble are the lasting record of its pick, as every row since D carries
  - 3: accepted: no scripted ellipse; FTC 6 rd and FTC 7 rd in the committed tier are its test; the apex cone stays scripted
  - 4: accepted: the count opens with a per-file `grep -c` census of the six classes, which bounds the reachable rate
  - 5: accepted: the signal is narrowed to the class; the re-run's rate is an exit fact the next pick weighs
  - 6: accepted: the `PCURVE` option dropped, none of the 33 files carries one
  - 7: accepted: a class only a fetched file carries is shown by the dated scoreboard run, not the gate
  - 8: accepted: [#1353] and [#1356] wait on `read_healed` items again
  - 9: accepted: the 3 `free_curves` mismatches enter Z only if a scratch run shows them matching on R5's fields with the difference on the reader side
  - 10: accepted: an `ellipse_arc_3d` on `unit_arc` with two radii, not `MakeOneArc`
  - 11: accepted: the apex cone is an additive function; the planner checks phos-core's use of `cone_patch` first
  - 12: accepted: E1-08's cell rewritten
  - 13: accepted: the header reads 0001–0034

- 2026-11-02 (plan [#1449] done, headless on MacMini1): row X done on PR [#1465]: O1–O6 green (the premise check is in Facts; ADR-0034 accepted at M1 on the user's go on [#1505], a committed tier of 8 NIST geometry-only files in `fixtures/step/nist/` with `step_import` records, scored by `corpus::committed_tier_scores` in the default `cargo test`; `fixtures/corpus.toml` and `tools/corpus/fetch.py` fetch and verify the 33 NIST files into gitignored `fixtures/fetched/nist/`, `record_oracle` records each; the scoreboard's totals stand in Facts). The kill row X / R5 fired: 1 matched of the 32 models OCCT reads (3%), below 90%; the user accepted on [#1531] (CR [#1530]): totals as measured, R5's E3 exit not met, the next row is reader coverage picked from the counts (`PcurveFit` 8, `Unsupported` torus 7, cylinder 6, ellipse 4, `BadParameter` apex cone 3, and 3 `free_curves` mismatches). Scope changes: M2 read inch and degree units and both chains, amending spec E3-06 (approved on [#1506]); a validation-property SDR is skipped and a periodic seam loop closes (CRs [#1509], [#1515], [#1517]). Left for later rows, filed from reviews: [#1493], [#1501], [#1503], [#1514] (spec E3-06, Core), [#1520], [#1524], [#1527], [#1561] (`ci.yml`, Core), [#1562]. `agent_docs/adr/`, approved spec E3-06, `agent_docs/oracles/`, `rumi-core::tolerance` and `scripts/` changed, so `merge.sh` may leave the merge to the user.

- 2026-10-30 (`/roadmap next`, headless on MacMini1): X = Corpus next, back from `later` by the user's `coverage` on [#1363] ("X stays `next` after it, and this draft is re-planned then"), Y done on PR [#1379] (the bullet below); beside W, which is open on another Mac (plan [#1310] on MacMini2, PR [#1323] open, M2 running: its latest CRs [#1440], [#1442], [#1443] are its orchestrator's, and W's kill signal is its plan's to raise, not this run's). Since the last pick (2026-10-29, on MacMini1): Y done; no new ADR beyond Y's 0033; no kill signal beyond X's, already answered; no paired phos-core PR (OQ-9). From PR [#1379]'s learning: real exports carry reversed face loops (`StepSolid::reversed_loops`, [#1396]), a seamless partial-turn concave torus face is still refused ([#1404]), spec E3-06 has a tense nit ([#1435]): the first two go to X's row text and Facts, the last two to Deferred. Independence from W: X lists `rumi-step` tests, `fixtures/step/`, `agent_docs/testing/README.md`, a new ADR and a fetch script; plan [#1310] lists `rumi-mesh-tet`, spec E4-07, `07-references.md`, `11-quirks.md` and `rumi-core/src/tolerance.rs`; no file or Core path in common. No row added or moved, so no review (Next mode step 4). Runner-up: none ("Volume mesher" waits on W and X; every other row is done). Deferred: 85 issues.

[#1]: https://github.com/ELEOptics/rumi/issues/1
[#1003]: https://github.com/ELEOptics/rumi/issues/1003
[#1006]: https://github.com/ELEOptics/rumi/issues/1006
[#1007]: https://github.com/ELEOptics/rumi/issues/1007
[#1016]: https://github.com/ELEOptics/rumi/issues/1016
[#1019]: https://github.com/ELEOptics/rumi/issues/1019
[#1027]: https://github.com/ELEOptics/rumi/issues/1027
[#1036]: https://github.com/ELEOptics/rumi/issues/1036
[#104]: https://github.com/ELEOptics/rumi/issues/104
[#1040]: https://github.com/ELEOptics/rumi/issues/1040
[#1042]: https://github.com/ELEOptics/rumi/issues/1042
[#1058]: https://github.com/ELEOptics/rumi/issues/1058
[#1060]: https://github.com/ELEOptics/rumi/issues/1060
[#1063]: https://github.com/ELEOptics/rumi/issues/1063
[#1066]: https://github.com/ELEOptics/rumi/issues/1066
[#1069]: https://github.com/ELEOptics/rumi/issues/1069
[#1075]: https://github.com/ELEOptics/rumi/issues/1075
[#1077]: https://github.com/ELEOptics/rumi/issues/1077
[#1078]: https://github.com/ELEOptics/rumi/issues/1078
[#1096]: https://github.com/ELEOptics/rumi/pull/1096
[#1102]: https://github.com/ELEOptics/rumi/issues/1102
[#1122]: https://github.com/ELEOptics/rumi/issues/1122
[#1127]: https://github.com/ELEOptics/rumi/issues/1127
[#1133]: https://github.com/ELEOptics/rumi/issues/1133
[#1135]: https://github.com/ELEOptics/rumi/issues/1135
[#1153]: https://github.com/ELEOptics/rumi/issues/1153
[#1154]: https://github.com/ELEOptics/rumi/issues/1154
[#1156]: https://github.com/ELEOptics/rumi/issues/1156
[#1177]: https://github.com/ELEOptics/rumi/issues/1177
[#1178]: https://github.com/ELEOptics/rumi/issues/1178
[#1182]: https://github.com/ELEOptics/rumi/issues/1182
[#1187]: https://github.com/ELEOptics/rumi/issues/1187
[#1193]: https://github.com/ELEOptics/rumi/issues/1193
[#1195]: https://github.com/ELEOptics/rumi/issues/1195
[#1196]: https://github.com/ELEOptics/rumi/issues/1196
[#1201]: https://github.com/ELEOptics/rumi/issues/1201
[#1203]: https://github.com/ELEOptics/rumi/issues/1203
[#1205]: https://github.com/ELEOptics/rumi/issues/1205
[#1207]: https://github.com/ELEOptics/rumi/issues/1207
[#1208]: https://github.com/ELEOptics/rumi/issues/1208
[#1217]: https://github.com/ELEOptics/rumi/pull/1217
[#1220]: https://github.com/ELEOptics/rumi/issues/1220
[#1221]: https://github.com/ELEOptics/rumi/issues/1221
[#1237]: https://github.com/ELEOptics/rumi/pull/1237
[#1240]: https://github.com/ELEOptics/rumi/issues/1240
[#1241]: https://github.com/ELEOptics/rumi/issues/1241
[#1242]: https://github.com/ELEOptics/rumi/issues/1242
[#1244]: https://github.com/ELEOptics/rumi/issues/1244
[#1254]: https://github.com/ELEOptics/rumi/issues/1254
[#1280]: https://github.com/ELEOptics/rumi/issues/1280
[#1281]: https://github.com/ELEOptics/rumi/issues/1281
[#1290]: https://github.com/ELEOptics/rumi/issues/1290
[#1294]: https://github.com/ELEOptics/rumi/issues/1294
[#1310]: https://github.com/ELEOptics/rumi/issues/1310
[#1319]: https://github.com/ELEOptics/rumi/issues/1319
[#132]: https://github.com/ELEOptics/rumi/issues/132
[#1323]: https://github.com/ELEOptics/rumi/pull/1323
[#133]: https://github.com/ELEOptics/rumi/issues/133
[#134]: https://github.com/ELEOptics/rumi/issues/134
[#1340]: https://github.com/ELEOptics/rumi/issues/1340
[#1341]: https://github.com/ELEOptics/rumi/issues/1341
[#1351]: https://github.com/ELEOptics/rumi/issues/1351
[#1353]: https://github.com/ELEOptics/rumi/issues/1353
[#1354]: https://github.com/ELEOptics/rumi/issues/1354
[#1355]: https://github.com/ELEOptics/rumi/issues/1355
[#1356]: https://github.com/ELEOptics/rumi/issues/1356
[#1357]: https://github.com/ELEOptics/rumi/issues/1357
[#1359]: https://github.com/ELEOptics/rumi/issues/1359
[#1363]: https://github.com/ELEOptics/rumi/issues/1363
[#1366]: https://github.com/ELEOptics/rumi/issues/1366
[#1379]: https://github.com/ELEOptics/rumi/pull/1379
[#1390]: https://github.com/ELEOptics/rumi/issues/1390
[#1396]: https://github.com/ELEOptics/rumi/issues/1396
[#1404]: https://github.com/ELEOptics/rumi/issues/1404
[#1435]: https://github.com/ELEOptics/rumi/issues/1435
[#1440]: https://github.com/ELEOptics/rumi/issues/1440
[#1442]: https://github.com/ELEOptics/rumi/issues/1442
[#1443]: https://github.com/ELEOptics/rumi/issues/1443
[#1449]: https://github.com/ELEOptics/rumi/issues/1449
[#1464]: https://github.com/ELEOptics/rumi/issues/1464
[#1465]: https://github.com/ELEOptics/rumi/pull/1465
[#1481]: https://github.com/ELEOptics/rumi/issues/1481
[#1482]: https://github.com/ELEOptics/rumi/issues/1482
[#1493]: https://github.com/ELEOptics/rumi/issues/1493
[#1501]: https://github.com/ELEOptics/rumi/issues/1501
[#1503]: https://github.com/ELEOptics/rumi/issues/1503
[#1505]: https://github.com/ELEOptics/rumi/issues/1505
[#1506]: https://github.com/ELEOptics/rumi/issues/1506
[#1509]: https://github.com/ELEOptics/rumi/issues/1509
[#1514]: https://github.com/ELEOptics/rumi/issues/1514
[#1515]: https://github.com/ELEOptics/rumi/issues/1515
[#1517]: https://github.com/ELEOptics/rumi/issues/1517
[#1520]: https://github.com/ELEOptics/rumi/issues/1520
[#1524]: https://github.com/ELEOptics/rumi/issues/1524
[#1527]: https://github.com/ELEOptics/rumi/issues/1527
[#1530]: https://github.com/ELEOptics/rumi/issues/1530
[#1531]: https://github.com/ELEOptics/rumi/issues/1531
[#1537]: https://github.com/ELEOptics/rumi/issues/1537
[#1561]: https://github.com/ELEOptics/rumi/issues/1561
[#1562]: https://github.com/ELEOptics/rumi/issues/1562
[#1565]: https://github.com/ELEOptics/rumi/issues/1565
[#1566]: https://github.com/ELEOptics/rumi/issues/1566
[#1567]: https://github.com/ELEOptics/rumi/issues/1567
[#1569]: https://github.com/ELEOptics/rumi/issues/1569
[#1586]: https://github.com/ELEOptics/rumi/issues/1586
[#1589]: https://github.com/ELEOptics/rumi/issues/1589
[#1598]: https://github.com/ELEOptics/rumi/issues/1598
[#1615]: https://github.com/ELEOptics/rumi/issues/1615
[#1616]: https://github.com/ELEOptics/rumi/issues/1616
[#1619]: https://github.com/ELEOptics/rumi/issues/1619
[#1621]: https://github.com/ELEOptics/rumi/issues/1621
[#1648]: https://github.com/ELEOptics/rumi/issues/1648
[#1658]: https://github.com/ELEOptics/rumi/issues/1658
[#1665]: https://github.com/ELEOptics/rumi/issues/1665
[#1678]: https://github.com/ELEOptics/rumi/issues/1678
[#1685]: https://github.com/ELEOptics/rumi/issues/1685
[#1687]: https://github.com/ELEOptics/rumi/issues/1687
[#1689]: https://github.com/ELEOptics/rumi/issues/1689
[#1697]: https://github.com/ELEOptics/rumi/issues/1697
[#1699]: https://github.com/ELEOptics/rumi/issues/1699
[#1702]: https://github.com/ELEOptics/rumi/issues/1702
[#1704]: https://github.com/ELEOptics/rumi/issues/1704
[#1719]: https://github.com/ELEOptics/rumi/issues/1719
[#1720]: https://github.com/ELEOptics/rumi/issues/1720
[#1721]: https://github.com/ELEOptics/rumi/issues/1721
[#1722]: https://github.com/ELEOptics/rumi/issues/1722
[#1723]: https://github.com/ELEOptics/rumi/issues/1723
[#1733]: https://github.com/ELEOptics/rumi/issues/1733
[#1734]: https://github.com/ELEOptics/rumi/issues/1734
[#1735]: https://github.com/ELEOptics/rumi/issues/1735
[#1737]: https://github.com/ELEOptics/rumi/issues/1737
[#1740]: https://github.com/ELEOptics/rumi/issues/1740
[#1745]: https://github.com/ELEOptics/rumi/issues/1745
[#1746]: https://github.com/ELEOptics/rumi/issues/1746
[#1747]: https://github.com/ELEOptics/rumi/issues/1747
[#1748]: https://github.com/ELEOptics/rumi/issues/1748
[#1749]: https://github.com/ELEOptics/rumi/issues/1749
[#1751]: https://github.com/ELEOptics/rumi/issues/1751
[#1752]: https://github.com/ELEOptics/rumi/issues/1752
[#1754]: https://github.com/ELEOptics/rumi/issues/1754
[#1757]: https://github.com/ELEOptics/rumi/issues/1757
[#1766]: https://github.com/ELEOptics/rumi/issues/1766
[#1768]: https://github.com/ELEOptics/rumi/issues/1768
[#1769]: https://github.com/ELEOptics/rumi/pull/1769
[#1770]: https://github.com/ELEOptics/rumi/issues/1770
[#1772]: https://github.com/ELEOptics/rumi/issues/1772
[#1790]: https://github.com/ELEOptics/rumi/issues/1790
[#1795]: https://github.com/ELEOptics/rumi/issues/1795
[#1804]: https://github.com/ELEOptics/rumi/issues/1804
[#1805]: https://github.com/ELEOptics/rumi/issues/1805
[#1806]: https://github.com/ELEOptics/rumi/issues/1806
[#1829]: https://github.com/ELEOptics/rumi/issues/1829
[#1830]: https://github.com/ELEOptics/rumi/issues/1830
[#1843]: https://github.com/ELEOptics/rumi/issues/1843
[#186]: https://github.com/ELEOptics/rumi/issues/186
[#187]: https://github.com/ELEOptics/rumi/issues/187
[#1874]: https://github.com/ELEOptics/rumi/issues/1874
[#1876]: https://github.com/ELEOptics/rumi/issues/1876
[#1877]: https://github.com/ELEOptics/rumi/issues/1877
[#1879]: https://github.com/ELEOptics/rumi/issues/1879
[#1883]: https://github.com/ELEOptics/rumi/issues/1883
[#1885]: https://github.com/ELEOptics/rumi/issues/1885
[#1888]: https://github.com/ELEOptics/rumi/issues/1888
[#1891]: https://github.com/ELEOptics/rumi/issues/1891
[#1900]: https://github.com/ELEOptics/rumi/issues/1900
[#1901]: https://github.com/ELEOptics/rumi/issues/1901
[#1908]: https://github.com/ELEOptics/rumi/issues/1908
[#226]: https://github.com/ELEOptics/rumi/issues/226
[#25]: https://github.com/ELEOptics/rumi/issues/25
[#251]: https://github.com/ELEOptics/rumi/issues/251
[#252]: https://github.com/ELEOptics/rumi/issues/252
[#287]: https://github.com/ELEOptics/rumi/issues/287
[#302]: https://github.com/ELEOptics/rumi/issues/302
[#324]: https://github.com/ELEOptics/rumi/issues/324
[#335]: https://github.com/ELEOptics/rumi/issues/335
[#336]: https://github.com/ELEOptics/rumi/issues/336
[#337]: https://github.com/ELEOptics/rumi/issues/337
[#349]: https://github.com/ELEOptics/rumi/issues/349
[#350]: https://github.com/ELEOptics/rumi/issues/350
[#358]: https://github.com/ELEOptics/rumi/issues/358
[#362]: https://github.com/ELEOptics/rumi/issues/362
[#363]: https://github.com/ELEOptics/rumi/issues/363
[#364]: https://github.com/ELEOptics/rumi/issues/364
[#365]: https://github.com/ELEOptics/rumi/issues/365
[#380]: https://github.com/ELEOptics/rumi/issues/380
[#381]: https://github.com/ELEOptics/rumi/issues/381
[#4]: https://github.com/ELEOptics/rumi/issues/4
[#422]: https://github.com/ELEOptics/rumi/issues/422
[#44]: https://github.com/ELEOptics/rumi/issues/44
[#443]: https://github.com/ELEOptics/rumi/issues/443
[#448]: https://github.com/ELEOptics/rumi/issues/448
[#450]: https://github.com/ELEOptics/rumi/issues/450
[#451]: https://github.com/ELEOptics/rumi/issues/451
[#453]: https://github.com/ELEOptics/rumi/issues/453
[#461]: https://github.com/ELEOptics/rumi/pull/461
[#466]: https://github.com/ELEOptics/rumi/issues/466
[#472]: https://github.com/ELEOptics/rumi/issues/472
[#496]: https://github.com/ELEOptics/rumi/pull/496
[#511]: https://github.com/ELEOptics/rumi/issues/511
[#530]: https://github.com/ELEOptics/rumi/issues/530
[#540]: https://github.com/ELEOptics/rumi/issues/540
[#542]: https://github.com/ELEOptics/rumi/issues/542
[#563]: https://github.com/ELEOptics/rumi/issues/563
[#565]: https://github.com/ELEOptics/rumi/issues/565
[#567]: https://github.com/ELEOptics/rumi/issues/567
[#572]: https://github.com/ELEOptics/rumi/issues/572
[#586]: https://github.com/ELEOptics/rumi/issues/586
[#60]: https://github.com/ELEOptics/rumi/issues/60
[#61]: https://github.com/ELEOptics/rumi/issues/61
[#62]: https://github.com/ELEOptics/rumi/issues/62
[#623]: https://github.com/ELEOptics/rumi/issues/623
[#630]: https://github.com/ELEOptics/rumi/issues/630
[#645]: https://github.com/ELEOptics/rumi/issues/645
[#646]: https://github.com/ELEOptics/rumi/issues/646
[#648]: https://github.com/ELEOptics/rumi/issues/648
[#652]: https://github.com/ELEOptics/rumi/issues/652
[#659]: https://github.com/ELEOptics/rumi/issues/659
[#665]: https://github.com/ELEOptics/rumi/pull/665
[#684]: https://github.com/ELEOptics/rumi/issues/684
[#685]: https://github.com/ELEOptics/rumi/issues/685
[#686]: https://github.com/ELEOptics/rumi/issues/686
[#695]: https://github.com/ELEOptics/rumi/issues/695
[#696]: https://github.com/ELEOptics/rumi/issues/696
[#711]: https://github.com/ELEOptics/rumi/issues/711
[#729]: https://github.com/ELEOptics/rumi/issues/729
[#737]: https://github.com/ELEOptics/rumi/pull/737
[#740]: https://github.com/ELEOptics/rumi/issues/740
[#741]: https://github.com/ELEOptics/rumi/issues/741
[#760]: https://github.com/ELEOptics/rumi/issues/760
[#763]: https://github.com/ELEOptics/rumi/issues/763
[#766]: https://github.com/ELEOptics/rumi/issues/766
[#771]: https://github.com/ELEOptics/rumi/issues/771
[#774]: https://github.com/ELEOptics/rumi/issues/774
[#786]: https://github.com/ELEOptics/rumi/issues/786
[#79]: https://github.com/ELEOptics/rumi/issues/79
[#800]: https://github.com/ELEOptics/rumi/issues/800
[#801]: https://github.com/ELEOptics/rumi/issues/801
[#803]: https://github.com/ELEOptics/rumi/issues/803
[#81]: https://github.com/ELEOptics/rumi/issues/81
[#834]: https://github.com/ELEOptics/rumi/issues/834
[#850]: https://github.com/ELEOptics/rumi/pull/850
[#858]: https://github.com/ELEOptics/rumi/issues/858
[#859]: https://github.com/ELEOptics/rumi/issues/859
[#866]: https://github.com/ELEOptics/rumi/issues/866
[#867]: https://github.com/ELEOptics/rumi/issues/867
[#87]: https://github.com/ELEOptics/rumi/issues/87
[#875]: https://github.com/ELEOptics/rumi/issues/875
[#881]: https://github.com/ELEOptics/rumi/issues/881
[#883]: https://github.com/ELEOptics/rumi/issues/883
[#884]: https://github.com/ELEOptics/rumi/issues/884
[#885]: https://github.com/ELEOptics/rumi/issues/885
[#886]: https://github.com/ELEOptics/rumi/issues/886
[#903]: https://github.com/ELEOptics/rumi/issues/903
[#910]: https://github.com/ELEOptics/rumi/issues/910
[#920]: https://github.com/ELEOptics/rumi/issues/920
[#932]: https://github.com/ELEOptics/rumi/issues/932
[#933]: https://github.com/ELEOptics/rumi/issues/933
[#94]: https://github.com/ELEOptics/rumi/issues/94
[#947]: https://github.com/ELEOptics/rumi/issues/947
[#954]: https://github.com/ELEOptics/rumi/issues/954
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#958]: https://github.com/ELEOptics/rumi/issues/958
[#965]: https://github.com/ELEOptics/rumi/issues/965
[#980]: https://github.com/ELEOptics/rumi/issues/980
[#987]: https://github.com/ELEOptics/rumi/issues/987
[#988]: https://github.com/ELEOptics/rumi/issues/988
