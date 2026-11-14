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
0004 and 0005 `proposed` until the rows that exercise them give a verdict (0004's oracle half at P's M1). 0041 accepted
at AA's M1 on [#1771] (`healed-apart`); 0042 `proposed` (the import redesign: analytic surfaces in their own parameters,
gaps measured and not gated) with row AD's Verdict (plan [#1994]; the user's `go3, question3, count-healed`, 2026-11-13):
its part 3 is built by row AE under its own ADR, 0045, which supersedes 0037's and 0041's `read` ceiling; its parts 1 and 2
wait for row AF's question 3 and are built, on its go, by "Analytic surfaces".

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
| R5 | In-house STEP → `rumi-brep` round trip matches OCCT on the fixtures and 90% of the corpus (E3 exit: 29 of the 32 models OCCT reads); since 2026-11-13 the rate counts every file `read` matches with no gap ceiling (the user's `count-healed` on AD's Verdict: ADR-0041's healed column folds into the read on row AE); ADR-0003 and ADR-0004 verdicts | `reference` OCCT through Gmsh's `occ` kernel (`rumi_mesh_gmsh::step_import`, ADR-0004) (face and edge count, bbox, area, volume); `fixture` Onshape tessellations (E3-11); N's NURBS evaluator oracle is proposed by its planner and approved by the user with the E1-05 spec (approved on [#741]: `reference` truck-geometry 0.5, `closed-form` the circle and cylinder); O's B-rep checker oracle likewise, with the E1-06 spec | N (NURBS core); O (B-rep core); P (STEP reader); Q (B-rep queries); U (B-rep healing); X (Corpus: E1-08, the 90%); Z (Reader coverage 2); AA (Reader coverage 3); AC (Reader coverage 4); AD (Import redesign spike); AE (Gaps measured); AF (Seam-free mesh spike); Analytic surfaces |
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
and W were split out before it; "Volume mesher" keeps E4-08–E4-12, after W and X. Y is "Reader coverage" (`/roadmap next`, 2026-10-29, headless on MacMini1 while W runs on another Mac): X's kill row fired at its premise check and the user's `coverage` on [#1363] put the two entity classes ahead of X. Z is "Reader coverage 2" (`/roadmap next`, 2026-11-02, headless on MacMini1 while W runs on another Mac): X done on PR [#1465] with 1 of 32 models matched, and the user's `accept` on [#1531] names reader coverage picked from the counts as the next row, beside W as Y and X were; "Volume mesher" keeps E4-08–E4-12, after W and X. AA is "Reader coverage 3" (`/roadmap next`, 2026-11-06, headless on MacMini1 while W runs on another Mac): Z done on PR [#1589] with 15 of 32 matched (47%), R5's exit not met; Z's narrowed kill signal did not fire (every class it mapped reads), and the user's `accept` on [#1531] names more reader rows from the counts, so the classes Z's re-run counted are a new row beside W, as Y, X and Z were; the bar is asked again only if AA ends below 90% (its exit); "Volume mesher" keeps E4-08–E4-12, after W and X. AB is "Delaunay refinement" (`/roadmap next`, 2026-11-06, headless on MacMini2 while AA runs on another Mac): W done on PR [#1323]; "Volume mesher" as written is still several plans (E4-08–E4-12), and E4-11's scoreboard reads the corpus through `rumi-step`, which plan [#1752] rewrites, so its first plan, E4-08 on W's recovered meshes, is its own row beside AA, as V and W were split out beside U; "Volume mesher" keeps E4-09–E4-12, after AB. AC is "Reader coverage 4" (`/roadmap next`, 2026-11-10, headless on MacMini1 while AB runs on another Mac): AA done on PR [#1769] at 24 of 32 (75%), R5's exit not met; row AA's exit sent the bar to the user before any further coverage row ([#1908]), and the user's `coverage-keep` names the row with the bar kept at 90%, so the two reader-side refusals are a new row beside AB, as Y, Z and AA were beside W; "Volume mesher" keeps E4-09–E4-12, after AB. AD is "Import redesign spike" (`/roadmap`, 2026-11-11, the user, interactive): four coverage rows extended the reader case by case and the rate is bounded at 26 of 32 under ADR-0041, so ADR-0042 (`proposed`) asks whether the import should change shape instead, and the user chose its `spike` option; the row is a spike for it, as H was for ADR-0022, and touches no production file, so it stands beside AB and AC; R5's bar waits for its verdict (the user's `wait`, 2026-11-11), so the pick at AC's end opens no bar escalation. AE is "Gaps measured" and AF "Seam-free mesh spike" (`/roadmap`, 2026-11-13, the user, interactive): AD done on PR [#2003] with the user's verdict on ADR-0042's Verdict, `go3, question3, count-healed`; AE builds part 3 under its own ADR-0045 (30 of 32 read with no ceiling at AD's base, the bar of 29 met by `read` alone), and AF answers question 3 as a spike with patches, as AD did; both are `next`, unpinned and independent of AB (plan [#1772], MacMini2, blocked on [#2031]) and of each other (AF edits no production file), so two Macs can take them; "Analytic surfaces" (parts 1 and 2) follows AF as `later`, on its go.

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
| AA | [#1752] | Reader coverage 3 (toward R5): cases A–D read; ADR-0041 (`read` keeps the declared ceiling, `read_healed` has none); scoreboard 24 of 32 (75%), R5 not met. | - | done 2026-11-09 |
| AB |  | Delaunay refinement (toward R6; `/roadmap next` 2026-11-06, headless on MacMini2: split from "Volume mesher" beside AA, open on another Mac, plan [#1752]; the weighing is the Change log's). After W: its input is `Recovered` (`rumi_mesh_tet::recover`'s Tet4 mesh with one region, its `boundary` per tag and its `patches`; spec E4-07 recovers by flips, so the mesh is conforming, not constrained Delaunay, and its 6.1c bars Bowyer-Watson `insert` through a recovered facet: review 2026-11-06 finding 3), its output a `VolumeMesh` with the same boundary, the tags kept; no B-rep in the API (`rumi-step` and `rumi-mesh-surf` stay dev-dependencies for the fixtures). The boundary is frozen (finding 10): only interior points are inserted, a circumcentre whose cavity would reach a boundary facet is rejected and its tet goes into the exception, so no facet or segment split, no Steiner report, and two bonded solids refined one at a time keep their shared faces (boundary density is T's `Params`); E4-09 (slivers), E4-10, E4-11 and E4-12 stay on "Volume mesher" (3D Delaunay bounds radius-edge, never dihedral, `04-meshing.md`, so R6's 15° is that row's). Its first item is a baseline in Facts, as AA's is: on `recover`'s output of `bar.step`, each `triplet.step` solid and each Cooke solid, `check_delaunay` with the recovered facets exempt, the minimum dihedral between boundary facets and the shortest feature per solid (Cooke solid 2's 0.1 mm rim drives the point count, not an angle: finding 12), and Gmsh's node count on the same solid at the same maximum edge length (`mesh_step`, R6's `reference`), which fixes the point cap at 4 times it (finding 6). E4-08 \[SPEC\]: `agent_docs/specs/E4-08-delaunay-refinement.md` from the template (Shewchuk 1998; Cheng, Dey and Shewchuk 2012 ch. 8; `07-references.md`): insert the circumcentre of each tet above the radius-edge bound (the spec's value, above 2, where the termination proof holds: finding 4) or, when the caller gives a maximum edge length, with an edge longer than it (no graded field: radius-edge refinement grades from the boundary by itself, finding 1); a Delaunay-restoring step if the baseline shows `recover`'s output is not constrained Delaunay, else none (the exit's Delaunay clause follows the baseline); the exception computed from the input alone (the boundary facet pairs meeting below 90° and the tets touching them: finding 5), empty on the bar; termination documented; the spec names `Triangulation::insert` (its cavity checked against the boundary) and `acute_vertices` as its primitives, so AB writes only the circumcentre and encroachment logic (finding 9); the bound is a dimensionless quality target kept in the crate as `DEFAULT_FACE_BUDGET` is, not a tolerance, and the maximum length a caller argument with no default, so no new `rumi-core::tolerance` constant (`tolerance.rs` is on plan [#1752]'s Files, [#1766]; `MESH_ANGLE` is the precedent AB does not follow: finding 7) and no ADR (ADR-0041 is [#1754]; W's ADRs collided with X's, CR [#1567]; ADR-0005's verdict stays with "Volume mesher", R6's exit); the user approves the spec on its issue (ADR-0012). Every topological decision goes through `rumi-predicates` (`orient3d`, `insphere`; no new predicate). E4-02's Delaunay check enters `rumi-validate` from V's `check_delaunay` test helper as a constrained check (every face not on a boundary facet locally Delaunay), after the baseline says what it may assert. Existing issues for its planner: [#1722] (`cavity.rs`'s expansion absorbing a recovered facet is AB's insertion hazard) and [#1280] (with the user's label, if `insert` is rewritten); [#1294] stays (`tolerance.rs`); W's other review backlog ([#1719]–[#1721], [#1723], [#1340], [#1341]) is in files AB does not edit (finding 2). | Spec E4-08 approved; the baseline in Facts; `rumi_mesh_tet::refine` on `recover`'s output of `bar.step`, each `triplet.step` solid and each Cooke solid terminates under the cap (4 times Gmsh's node count on the solid at the same maximum edge length) and returns a `VolumeMesh` that passes `rumi-validate`'s checks (the constrained Delaunay check, E4-02, where the baseline or the spec's restoring step makes it hold), whose boundary equals the input's as node triples per tag, with no tet above the spec's radius-edge bound outside the input-derived exception (empty on the bar) and, with a maximum edge length given, no tet edge longer than it, in the local gate; no new `rumi-core::tolerance` constant and no ADR (independence of plan [#1752]) | next |
| AC | [#1914] | Reader coverage 4 (toward R5: the E3 exit's 90%; `/roadmap next` 2026-11-10, headless on MacMini1: picked as the Plans preamble and the Change log say, the user's `coverage-keep` on [#1908]; a new row beside AB, open on another Mac, plan [#1772]). After AA: its final scoreboard, 24 of 32 (Facts, "Row AA's final scoreboard run", head 9098f88), is this row's baseline (the reader, `rumi-nurbs`, `rumi-brep`, the fixtures and the tools changed only inside two `topology.rs` tests since: `git diff --stat 9098f88` on those paths, review 2026-11-10 finding 1), so the corpus runs once, at the row's end, with Facts' `--release` command (the README's debug run checks the B-rep after every mutator and panics where `read` would refuse, [#1804]: finding 6). The 8 refusals: 6 are ADR-0041's (the five `PcurveFit` files and FTC 6 ap242-e2's `ToleranceAboveCeiling`: `read` keeps the file's declared ceiling and `read_healed` matches all 6, the healed column; not this row's, and no item loosens a `read` ceiling or a `closure_limit()` use, PR [#1769]'s learning) and 2 are the reader's, this row's two cases: CTC 2 ap203, `Unsupported` `B_SPLINE_SURFACE_WITH_KNOTS` from `closed_seam_trims` on a degree 1 x 3 band whose rim is not at an end or whose seam is not straight ([#1843]; `band.step`'s degree 1 x 2 reads), and CTC 2 ap242-e2, `Nurbs` (`Error::Nurbs` is `#[from]`, so any `?` on a `rumi_nurbs::Error` in any reader file raises it, and the scoreboard drops the inner error: finding 5), whose entity is not yet counted. Independent of AB (no file in `rumi-mesh-tet`, not `rumi-validate`'s Delaunay check, spec E4-08 or `07-references.md`, which plan [#1772] lists; its learning goes in `crates/rumi-step/README.md` and spec E3-06; `rumi-core::tolerance` is on neither plan's Files, so a constant this row cannot do without is a CR). First, the count: the planner reads CTC 2 ap242-e2 with `rumi_step::read` in release, prints the error's `{e:?}` and names the inner `rumi_nurbs::Error` variant, the call site and the Part 42 entity behind it, and reads CTC 2 ap203 on a scratch copy with [#1843]'s check bypassed to see what refuses next; the count stands in Facts before the plan's second item; a refusal found behind either case is a CR, not a free item (Z's and AA's rule), and the bound on the rate is 26 of 32 (81%) whatever the count finds. E3-06 amendment [SPEC] (Core; one amendment for the row, the user approves it on its issue, ADR-0012): the band rule the count names (a degree 1 x n band read with its rim at any row and its seam on any isoparametric line, or the refusal kept with its reason), the `Nurbs` case's rule, and [#1795]'s one-sentence correction with no item (a rational quadratic edge on a plane is its exact rational quadratic image; any other trim is fitted). Fixtures: one scripted fixture per case in the gate (`fixtures/step/<stem>.py`, through Gmsh's `occ` kernel with the timestamp pinned, or written as STEP text as `band.py` and `gap.py` are when OCCT does not write the form (finding 7); its `.oracle.json` and `.mass.json` from `step_import`, read by `fixtures.rs` at the named constants); the dated fetched-tier run in Facts measures the rate (`scripts/check.sh` sets no `RUMI_CORPUS`); the row re-records a fetched record it finds wrong, as Z and AA did. Absorbs [#1843]. Leaves AA's review backlog ([#1733], [#1745], [#1790], [#1804], [#1805], [#1806], [#1891]), [#1746] and AB's ([#1900], [#1901]) in Deferred on the conditions written there (findings 2 and 3): an item of this row that reaches one takes it. Sized as Y: two cases, one fixture and one mapping each, the count, the amendment and the end-of-row run, about six items (the four-times budget: Y ran 66 against 16, so a refusal behind a case is a CR, not a free item) | The count is in Facts; the E3-06 amendment is approved; CTC 2 ap203's band and CTC 2 ap242-e2's entity each read on a scripted fixture into a `rumi-brep` that passes `rumi-validate`'s checks and matches `step_import`'s face and edge counts, bbox, area and volume within the named constants in the local gate; `read` keeps ADR-0041's ceiling (the healed column is printed beside the rate, not counted); the scoreboard re-run on the 33 fetched files with Facts' `--release` command stands in Facts with the date, machine and Gmsh version, and in it CTC 2 ap203 and CTC 2 ap242-e2 are each `Matched`, or the next refusal of each is named in Facts with its CR (finding 4). R5's bar stays 90% (29 of 32; the user's `coverage-keep` on [#1908]) and the reader reaches at most 26 of 32 under ADR-0041, so R5's bar is the user's again at the row's end; since 2026-11-11 it waits for row AD's verdict (the user's `wait`), so the pick at AC's end opens no bar escalation, and AD's exit asks it with `count-healed`, `lower` or `wait`, a coverage option only if the count named a new reader-side case (finding 8; four coverage rows: Y from [#1363], Z and AA from [#1531], AC from [#1908]; the bar is the user's: Kill criteria, AC / R5) | done 2026-11-12 |
| AD | [#1994] | Import redesign spike (toward R5; `/roadmap` 2026-11-11, the user, interactive: a spike row for ADR-0042, `proposed`, as H was for ADR-0022; the user chose the ADR's `spike` option and, of its three questions, 1 and 2). A spike (workflow.md, Plans): timeboxed, no production code, and no test or `rumi-core::tolerance` constant changed; scratch code runs outside the repo, as ADR-0041's spike did, and its sources are kept in the plan's folder (`agent_docs/plans/<n>-<slug>/`), as H's probes are. Independent of AB (plan [#1772]) and AC (plan [#1914]): it edits only its own plan folder and ADR-0042 (its numbers go in the ADR's Verdict, not in Facts, which AC's plan writes: review 2026-11-11 finding 4). No baseline run (finding 1): `git diff --stat <head>` on the reader's paths against the newest final scoreboard in Facts (AA's 24 of 32, or AC's if AC has merged) says whether that scoreboard still stands, as AC's row did. Question 1 (ADR-0042 part 3, gaps measured and not gated) uses what exists (findings 7 and 8): `read_healed` has no ceiling (ADR-0041) and the scoreboard already prints the healed column and each matched file's widened edges, so the item is one scratch print, for the files `read` refuses and `read_healed` matches, of `widening_of` on the healed model and of the `HealReport`'s moved vertices (a file in which healing moved a vertex is healed, not merely ungated, and is named), with loop closure added only if `widened` lacks it; from that and Facts, the count that would read with no gate, each file's largest gap over `MESH_CHORD`, and the number of files matched today whose largest widened gap already exceeds `MESH_CHORD` (three in AA's Facts: CTC 2 rc 3.86e-2 mm, FTC 7 ap242-e2 3.46e-2, CTC 5 rd 1.82e-2; finding 11), which a gate at the mesher's default chord would refuse. Then two defects seeded on purpose in a committed-tier file, each one a STEP file can carry (finding 6): a face given a neighbouring surface, and a flipped `ORIENTED_EDGE` or `FACE_BOUND` orientation, whose 3D gap is zero; each is recorded as flagged or not by the gap over the chord, by question 2's checks, and by the comparison with OCCT. A pcurve one period off is an argument in the ADR, not a run: no file carries a pcurve, and part 2 recomputes the period. Question 2 (parts 1 and 2, analytic surfaces): on every face of the 33 fetched files and the Cooke (finding 3) that lies on a plane, cylinder, cone, sphere or torus, the `(u, v)` of each edge's samples in closed form from the reader's own `Quadric::coords` (no new surface type), unwrapped around each loop, each loop's turn count and closure residual, and each failure with its face and reason. A loop closed in 3D unwraps to a whole number of turns by construction, so the external check is area (finding 5): for each solid whose faces are all analytic, each face's area from its unwrapped loops (Green's theorem with the surface's closed-form area element), summed and compared with the area `step_import` recorded (`<stem>.mass.json`), the residual printed beside the current reader's on the same solid. For each analytic case rule of rows Y to AA (the torus fillet, the apex cone, the seamless cylinder and torus, cases A and B), the faces it fires on today; the rule falls away only where those faces' loops close and their solid's area residual is no worse than the reader's. Not this row's (the user, 2026-11-11): ADR-0042's question 3 (the mesher cutting a full-turn face on its sampled boundary) and `triplet`'s mass residual with exact trims, which need prototype edits to `rumi-mesh-surf`, `rumi-brep` and `rumi-nurbs`; they are a follow-up row if parts 1 and 2 are go. R5's bar: the user's `wait` (2026-11-11) stands until this row's verdict; the bar is asked once, with ADR-0042's verdict, at this row's end. Sized at about six items (question 1's print, the two seeded defects, question 2's loops, its areas, the case-rule count, the ADR's Verdict with the escalation) | ADR-0042 gains a Verdict section holding both questions' numbers with the date, machine, head, Gmsh version and commands (it is `proposed`, so it is edited, not superseded), the scratch sources that produced them are in the plan's folder, and the orchestrator adds one Facts line pointing to the Verdict when it ticks the row; the user is asked for a verdict per part on one escalation (part 3: go or drop; parts 1 and 2: go, drop, or the follow-up row for question 3 first), which states how many of today's matched files exceed `MESH_CHORD` and, per part, which of the Cooke's 26 faces it changes (8 are B-splines, the optical faces among them, which parts 1 and 2 leave alone: finding 12), with R5's bar (`count-healed`, `lower` or `wait`) in the same question; `git diff --stat` against the row's base shows only the plan's folder, ADR-0042 and the roadmap | done 2026-11-13 on Isaacs-MacBook-Pro |
| AE |  | Gaps measured (toward R5: the E3 exit's 90%; `/roadmap` 2026-11-13, the user, interactive: ADR-0042 part 3, the user's `go3` on AD's Verdict). After AD: the Verdict's question 1 counts 30 of 32 files matched with no ceiling (29 with nothing moved) against 24, at `BASE` e1450ff; the reader changed after that and after AC's final run at 4b8ec8c (`git log 4b8ec8c..HEAD -- crates/rumi-step/src`), so the first item re-runs that count at the row's base (`read_healed` with no ceiling on the 33 fetched files, Facts' `--release` command) and puts it in Facts before any test edit. ADR-0045 \[ADR\] (Core, `proposed`, accepted with the plan: AD's spike tested its premise): `read` takes vertex and edge identity from the file and refuses on no gap size; it supersedes ADR-0037's and ADR-0041's `read` ceiling in part; `read_healed` stays for sewing edges the file does not share (spec E3-10) and `BrepBuilder`'s ceiling for programmatic callers. The report is `rumi-brep`'s own, no new type (review 2026-11-13 finding 9): the `Vertex` and `Edge` tolerances `build()` widens to the gaps it finds (ADR-0027) and the `Widened` entries of the `HealReport` (ADR-0041); `PcurveFit`, `LoopNotClosed` and the builder's `ToleranceAboveCeiling` on the read route become widenings there, and the tolerance argument is the threshold above which an entity is flagged. The one measurement missing is loop closure where the widening misses it: AD's flipped `ORIENTED_EDGE` read with 0 widened against a 201 mm closure, so that item first finds why `widen_loop_closure` left it. Of AD's two seeded defects only that one reads; the plane given its neighbour's cylinder is refused `Unsupported` by both readers and stays a refusal until parts 1 and 2 (finding 6). The two immutable tests change under ADR-0045 with the user's `tests-changed-approved` label (ADR-0011): `crates/rumi-step/tests/gap.rs` (`gap_fixture_is_refused_and_occt_reads_it`, `gap_refusal_needs_the_moved_distance`) and `corpus.rs`'s `off_surface_edges_widen_within_the_uncertainty`. E3-06 amendment \[SPEC\] (Core; the user approves it on its issue, ADR-0012): the gap rule, from refusal to report. The alarm (the user's pre-mortem, 2026-11-13: a dirty file with no OCCT record must not mesh wrong in silence): `rumi-mesh-surf`, which depends on `rumi-brep` and on `rumi-step` only in dev, refuses a face whose largest edge or vertex tolerance exceeds the caller's `Params.chord`; the `Error::Failed` detail names the entity, its gap and the chord it would need, or `read_healed` (finding 11: at the default chord the gate refuses 7 of the 30 files part 3 matches, 3 of them matched today). Its test passes an explicit chord ten times above and ten times below the fixture's gap: `gap.step`'s 0.01 mm equals `MESH_CHORD`, so the default would decide by round-off (finding 10); the plan states `gap.step`'s outcome at the default chord, and `healed_gap_fixture_meshes_watertight` (`crates/rumi-mesh-surf/tests/heal.rs`) is unchanged. The scoreboard prints each file's largest widening and the count over `MESH_CHORD` beside the rate, and the healed column retires (`read` reads those six). No tool reaches `rumi_step::read` today (`rumi-step` is a dev-dependency only, of `rumi-mesh-surf` and `rumi-mesh-tet`: finding 8), so showing the report in `rumi-cli` or an MCP tool belongs to the row that exposes the in-house import. Independent of AB (plan [#1772]): no file in `rumi-mesh-tet` or `rumi-validate`'s Delaunay check; `rumi-core::tolerance` is on AB's Files, so a constant AE needs is a CR; independent of AF (a spike, no production file). Existing issues for its planner: [#1356] (`HealReport::widened` on the STEP path), [#1804] (loop closure panics in debug instead of an error: it becomes a widening), [#1891] (`solid()`'s ceiling plumbing); the Deferred rows that waited on AC's count ([#875], [#884], [#955], [#988]) wait on this row's six files. Sized about six items (the baseline count; ADR-0045 with the amendment; the read path with the loop-closure widening; the two tests with the label and the scoreboard columns; the chord gate; the flipped-bound gate test and the end-of-row run), the four-times budget 24 | ADR-0045 accepted and spec E3-06 amended and approved; `rumi_step::read` returns a `rumi-brep` for `gap.step` and for each of the six healed-column files with the gap in its entity tolerances and `Widened` entries, refusing on no gap size, the two immutable tests changed under the user's label; `rumi-mesh-surf` refuses a face whose largest edge or vertex tolerance exceeds the caller's chord, its error naming the entity, the gap and the chord it would need, on a scripted fixture at explicit chords ten times above and below the gap, in the local gate; AD's flipped `ORIENTED_EDGE` defect (from the plan folder's `seed.py`, as a scripted fixture) is flagged by its loop-closure widening in the local gate; the scoreboard re-run on the 33 fetched files with Facts' `--release` command at the row's end stands in Facts with the date, machine and Gmsh version and reads at least 29 of 32 `Matched` by `read` alone (R5's bar, the user's `count-healed`), the count over `MESH_CHORD` printed beside it | next |
| AF |  | Seam-free mesh spike (ADR-0042's question 3; `/roadmap` 2026-11-13, the user, interactive: the user's `question3` on AD's Verdict, so parts 1 and 2 wait for it; it raises no outcome's rate, since AE meets R5's bar: review 2026-11-13 finding 1, the row kept on the user's verdict). A spike as AD was (workflow.md, Plans): no production code, no test or `rumi-core::tolerance` constant changed; the prototype edits to `rumi-mesh-surf`, `rumi-brep` and `rumi-nurbs` are patches applied by the plan folder's `run.sh` to a `git archive` copy of a pinned base, as AD's `q1.patch` and `cases.patch` are, and their numbers go in ADR-0042's Verdict (a question 3 section). Question 3: in the copy, `rumi-mesh-surf` cuts a full-turn analytic face on its sampled boundary with no seam edge in the B-rep (the reader's synthesised seam dropped: `synthesise_seam`, `synthesise_closed_seam` and `closed_seam_trims` in `topology.rs`; `TrimKind::Seam` in `face.rs`), on `sphere.step`, `boss.step`'s cylinder and tori and the Cooke's 9 full-turn cylinder and cone faces (AD's Verdict names them); per face, watertightness by `rumi-validate` and the area and node count beside today's mesher's on the same face. The count rule is written in the plan before the run (finding 5): on each named file the faces equal OCCT's, and rumi's edges plus one per closed direction of each full-turn face equal OCCT's (degenerate edges left out, as the scoreboard does); a mismatch is a finding, not something the probe reconciles. `triplet`'s mass residual needs no patch (finding 3): since [#1778] (3f5e20b) a circle or ellipse edge on a plane has its exact rational quadratic pcurve, so ADR-0042's "no longer cubic fits" is what the reader does today, and the Verdict quotes today's residual from the table `crates/rumi-step/tests/fixtures.rs` prints. Parts 1 and 2's narrowed form is AD's caveats 2 and 7, already in the Verdict, so no survey item (finding 2). Independent of AE and AB: it edits only its plan folder and ADR-0042. Not this row's: building parts 1 and 2 ("Analytic surfaces"), any edit under `crates/`. Sized about four items (the cut on `sphere.step` and `boss.step`, the count rule, the Cooke run, the Verdict with the escalation), the four-times budget 16 | ADR-0042's Verdict gains a question 3 section with the date, machine, head, Gmsh version and commands: each full-turn face of `sphere.step`, `boss.step` and the Cooke meshed seam-free in the copy, watertight (`rumi-validate`), its area within the mesher's chord bound of today's, and each file's face and edge counts under the plan's count rule; `triplet`'s residual today, from the gate's table; the user is asked go or drop for parts 1 and 2 (the "Analytic surfaces" row) on one escalation naming the Cooke faces it changes (the 9 full-turn faces and 9 planes, none of the 8 B-splines); `git diff --stat` against the base shows only the plan's folder, ADR-0042 and the roadmap | next |
| Analytic surfaces |  | ADR-0042 parts 1 and 2, after AF and on its go (the user's verdict, 2026-11-13). It raises no outcome's rate, since AE meets R5's bar (review 2026-11-13 finding 1); what it buys is the reader without the case rules of rows Y to AA, each of which ran about four times its planned items (ADR-0042, Context). `rumi-nurbs` gains the plane, cylinder, cone, sphere and torus in their own parameters (closed-form inversion, poles as known rows), `rumi-brep` trims on them carry no fitted curve (the period fixed once per loop by continuity, the integer closure test), `rumi-step` reads analytic faces to them and removes the case rules AD showed fall away, keeping the pole-row trims (AD's caveat 2); the seam edge is dropped only if AF said so. AD's surface-swap defect (a plane given its neighbour's cylinder), refused `Unsupported` today, reads once the cylinder is a supported surface and must then be flagged (ADR-0042's kill clause for part 3; finding 6). Core: specs E1-06, E3-06 and E4-05 amended, `CONVENTIONS.md`'s parameter-domain clause gains the analytic case, ADR-0042 accepted at M1's verdict with its Decision rewritten to what was built; `mass.rs`, `query.rs`, `rumi-validate`'s `PcurveOnEdge` and `rumi-mesh-surf`'s `face.rs` read the new trims. A public API change (Risks, API churn): phos-core at `3c62fc4` (2026-11-13) names no rumi geometry crate, so no paired PR today. Likely several plans: `/roadmap next` re-scopes it from AF's Verdict and may make it a group. Existing issue: [#1933] (pole membership, moot once built) | The case rules of rows Y to AA that AF's Verdict lets go are gone from `topology.rs` and named in spec E3-06; every fixture and the committed tier read and pass `rumi-validate` without them; the scoreboard does not fall; AD's surface-swap defect is flagged in the local gate (finding 7) | later |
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
| AF / R5 | After one CR on the cut, a full-turn face (`sphere.step`, `boss.step`, the Cooke's 9) meshed with no seam edge fails `rumi-validate`'s watertightness, or a named file's counts break the plan's count rule (faces equal OCCT's; rumi's edges plus one per closed direction of each full-turn face equal OCCT's), or the row passes 16 items (four times its four) | drop parts 1 and 2 (ADR-0042 dropped), keep the seam edge and build parts 1 and 2 with seams, or continue? |
| AE / R5 | After one CR on the widening or the chord gate, AD's flipped `ORIENTED_EDGE` defect reads with no widening over the chord and meshes under the chord gate (AD's surface-swap defect is refused `Unsupported` until parts 1 and 2, so it is "Analytic surfaces"'s: review 2026-11-13 finding 6), or the no-ceiling scoreboard at the row's base is under 29 of 32, or a file matched today mismatches OCCT once the ceiling is gone, or the row passes 24 items (four times its six) | drop part 3 (ADR-0045 stays `proposed`, ADR-0041 stands), narrow to ADR-0041's `bounded` (k = 2), or continue? |
| AD / R5 | Question 2 shows fewer than half of the analytic case rules of rows Y to AA fall away (their faces' loops close and their solid's area residual is no worse than the reader's), or an all-analytic solid's area residual is worse than the reader's (ADR-0042's mass clause, measured here as area; `triplet`'s mass with exact trims is the follow-up row's: review 2026-11-11 finding 5), or a seeded defect is flagged by neither the gap over the chord nor question 2's checks (the OCCT comparison is recorded, but a user's file has none), or a question cannot be answered without the prototype edits the row leaves out, or the row passes 24 items (four times its six) | drop the part (ADR-0042 narrowed or dropped), widen to a prototype row, or continue? |
| AC / R5 | After one CR on a case's mapping, a model still refuses or mismatches on an entity of that case, legal in Part 42 (the mapping is the wrong model, not a bug; a refusal on another case is the count's, not a signal), or the count shows CTC 2 ap242-e2's `Nurbs` error comes from an entity `rumi-nurbs` cannot represent without a public API change (phos-core consumes it: Risks, API churn; review 2026-11-10 finding 5) (the row is AC since 2026-11-10; the rate is no signal on this row: 26 of 32 is its known bound under ADR-0041, and the bar is the user's at its end, asked at row AD's verdict since 2026-11-11) | drop the case and end the row on the other, a `rumi-nurbs` row first, or continue? |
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

Row AC's count (plan [#1914], 2026-11-10 on MacMini1, head bfcd262, release; scratch reads outside the tree; the plan's Ground truth has the tables): CTC 2 ap242-e2 refuses `Nurbs(Inversion("singular Jacobian at (0, 0), a pole or an apex"))` from `pcurve::invert_samples` (face #2891, edge #8326) on #1712, a bicubic `B_SPLINE_SURFACE_WITH_KNOTS` whose `u = 0` control row collapses to one point: `Face::new` looks for collapsed rows at the `v` ends only (case F); with `u` rows detected too (scratch) it reads and scores `Matched` (widened 88, largest 3.84e-3 mm, declared 1e-2 mm, 0.38×), with the missing `Singular` trim hidden by `widen_loop_closure`. CTC 2 ap203 refuses `Unsupported` #506 from `closed_seam_trims` on six closed B-spline bands (#506 and #507 degree 1 x 3, #414–#417 rational 3 x 2) whose rims' vertices sit off the closed direction's end, on one iso-line or two (case G); bypassed, the chord seam needs 240 mm, so nothing behind G shows until it is mapped. On a scratch skew band (`band.py`, vertices at 0.6 and 1.2 rad, rims inside the surface) OCCT 7.8.1 counts 3 faces and 4 edges (`band.step`: 3 and 3): the seam on one vertex's iso-line and the other rim split, spec E3-06's rule for two circles at differing angles. Neither case needs a `rumi-nurbs` API change (Kill criteria, AC / R5, not fired). [#1733]'s check: still refuses `OuterBound` with the hole mirrored across the seam. The bound stays 26 of 32.

Row AC's scoreboard run (plan [#1914], [#1922], 2026-11-11 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`, head f88f44d, after [#1919] and [#1843]): no panic. Of the 33 files OCCT refused 1 (`nist_ftc_08_asme1_ap242-e1-tg`, outside the denominator); of the 32 it reads, 25 matched (78%), 1 mismatched and 6 `rumi-step` refused, row AA's 24 matched and 8 refused before. R5's 90% (29 of 32) is not met: 25 of 32, 4 short. First refusals: `PcurveFit` 5 (CTC 4 ap242-e1, CTC 5 ap242-e1, FTC 11 ap242-e2, STC 7, STC 10), `Brep` `ToleranceAboveCeiling` 1 (FTC 6 ap242-e2). Healed column (ADR-0041, `read` refuses and `read_healed` matches; beside the rate, not counted): 6, the same six. CTC 2 ap242-e2 is `Matched` (case F). CTC 2 ap203 is `Mismatched("counts")`, no longer `Unsupported` (case G read): rumi reads 487 faces and 1200 edges, the record 487 faces and 1287 edges less 86 degenerate = 1201; the file has 942 `EDGE_CURVE`s. The record is not wrong: `record_oracle` on a copy of the file in an empty directory wrote the same `.oracle.json` byte for byte, so nothing was re-recorded and no record was found wrong. The one-edge difference is the reader's or Gmsh's seam and degenerate-edge count on this file, a refusal behind case G, which is a CR, not a fix here (CR [#1945]). Print lines of the 25 matched files, `widened <n>, largest <to>, declared <u> (<to/u>)`: CTC 1 ap203 4, 6.55e-3 mm, 5.08e-2 mm (0.13×); CTC 1 ap242-e1 14, 3.37e-3, 1e-2 (0.34×); CTC 1 rd 4, 6.55e-3, 5.08e-2 (0.13×); CTC 2 ap242-e2 88, 3.84e-3, 1e-2 (0.38×); CTC 2 rc 78, 3.86e-2, 1.192e-1 (0.32×); CTC 3 ap203, CTC 3 ap242-e2, CTC 3 rc, CTC 4 ap203, CTC 4 rd, FTC 6 rd, FTC 8 ap242-e2, FTC 8 rc, FTC 9 ap242-e1, FTC 9 rd, FTC 11 rb, STC 6, STC 8 and STC 9: none widened; CTC 5 ap203 18, 9.09e-3, 5.08e-2 (0.18×); CTC 5 rd 6, 1.82e-2, 9.32e-2 (0.20×); FTC 7 ap242-e2 50, 3.46e-2, 1.27e-1 (0.27×); FTC 7 rd 40, 5.92e-3, 1.0e-2 (0.59×); FTC 10 ap242-e2 5, 2.18e-3, 5e-3 (0.44×); FTC 10 rb 4, 2.18e-3, 1e-2 (0.22×); no file passes 0.59× its declared value. The run still fails `committed_tier_scores` (it asserts no mismatch, CTC 2 ap203) and `scoreboard_is_the_committed_tier` on the fetched directory; the scoreboard print is the measurement. Re-run at the row's end ([#1954], 2026-11-11 on MacMini1; Gmsh 4.15.2; the same command, head 4b8ec8c, after [#1957] and [#1958] were resolved by [#1963]): no panic; of the 33 files OCCT refused 1; of the 32 it reads, 26 matched (81%), 0 mismatched and 6 `rumi-step` refused, the first run's 25 matched, 1 mismatched and 6 refused. CTC 2 ap203 is `Matched` (widened 32, largest 1.28e-2 mm, declared 5.08e-2 mm (0.25×)); CTC 2 ap242-e2 stays `Matched`. The refusals are the same six: `PcurveFit` 5 and `Brep` `ToleranceAboveCeiling` 1, all six the healed column (ADR-0041, `read_healed` matches them, not counted). R5's 90% (29 of 32) is not met: 26 of 32, 3 short, and 26 is the bound the plan set under ADR-0041. CRs [#1945], [#1952] and [#1955] are resolved (the count, the area and the loop-closure causes by [#1963]). The widened lines of the first run stand for the other 25 files, unchanged; the run still fails `scoreboard_is_the_committed_tier` on the fetched directory, and `committed_tier_scores` now passes; the scoreboard print is the measurement.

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

ADR-0042's spike (row AD, plan [#1994], PR [#2003]) is in the ADR's Verdict, measured at `BASE` e1450ff, before AC's
reader changes. The user's verdict (2026-11-13): part 3 go, parts 1 and 2 after a question 3 prototype row, R5's bar
`count-healed` (30 of 32 with no ceiling, 94%, once part 3 makes the healed column the read). Part 3's test changes
need ADR-0011 and the user's `tests-changed-approved` label on that row's PR. AD ran 20 items against six planned.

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
| [#1933] | "Analytic surfaces" (pole membership is `COINCIDENT` in `topology.rs` and the edge tolerance in `pcurve.rs`: moot once parts 1 and 2 make poles known rows; plan [#1994] left it related), or the next item editing either pole test with behaviour | 2026-11-13 |
| [#1973] | AC's review backlog (plan [#1914] merged without it): the next item editing `closed_seam_trims` in `topology.rs` with behaviour (AF drops the seam in a scratch copy only) | 2026-11-13 |
| [#1975] | nit, as \[#1973\]: the next item editing `plan_band_split` in `topology.rs` with behaviour | 2026-11-13 |
| [#1974] | an inline epsilon in an existing `topology.rs` test (the Tolerances invariant): the next plan listing that test with the user's `tests-changed-approved` label (ADR-0011); nothing fails open | 2026-11-13 |
| [#1829] | plan [#1772]'s review backlog in its Files (`crates/rumi-mesh-tet/src/refine.rs`, a rescan of all tets per point): its orchestrator's, else the next item editing `refine` with a mesh that shows the cost ("Volume mesher", after AB) | 2026-11-13 |
| [#1830] | as \[#1829\]: `NotDelaunay` checks `recovered.mesh` while refinement runs on the store; plan [#1772]'s orchestrator's, else "Volume mesher" | 2026-11-13 |
| [#1912] | plan [#1772]'s Files (`refine`'s rustdoc, the crate README, spec E4-08: `InvalidSurface` from the final carve is unnamed): its orchestrator's, else the next plan listing spec E4-08 (Core) | 2026-11-13 |
| [#1900] | plan [#1772]'s review backlog in its Files (`crates/rumi-mesh-tet/src/constrained.rs`): its orchestrator's, else the next item editing `insert_on_walls`'s split-edge seeding with behaviour ("Volume mesher", after AB); the `ambiguous` check refuses the case today, so nothing fails open | 2026-11-10 |
| [#1901] | plan [#1772]'s review backlog in its Files (`crates/rumi-mesh-tet/src/constrained.rs`, a clone per on-wall insertion): its orchestrator's, else the next item editing `insert_on_walls` with a mesh that shows the cost ("Volume mesher", after AB) | 2026-11-10 |
| [#1733] | AC's count (Facts) still refuses `OuterBound` with the hole mirrored across the seam, so: the next item editing `split_holes` or the synthesised seam with behaviour (review 2026-11-10 finding 3) | 2026-11-10 |
| [#1745] | a counted file with a closed rim that winds about the axis off-circle (AA's and AC's counts did not reach one; row AE's six files are the next), or the next item editing `topology.rs`'s implicit apex rule with behaviour | 2026-11-10 |
| [#1790] | a fixture whose few-span curved trim puts a mesh node past the chord (`rumi-mesh-surf`'s fixtures pass today; [#1778] worked around it), or the next item editing `crates/rumi-brep/src/query.rs`'s containment polygon with behaviour | 2026-11-10 |
| [#1805] | the next item editing `crates/rumi-mesh-gmsh/tests/step_import.rs` (AC adds its own stems only if its planner needs them; a missing stem skips a re-run, nothing fails open) | 2026-11-10 |
| [#1806] | a fixture under 1 mm³ in the item that adds it (a relative-only mass check is additive, ADR-0011); `seam_fillet`'s counts, bbox and `validate()` still bite | 2026-11-10 |
| [#1565] | a rejected CR of plan [#1310] (W's kill criterion; the user chose study [#1598] on [#1566]), kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1699] | a rejected CR of plan [#1310], kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1689] | a rejected CR of plan [#1569], kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1665] | a rejected CR of plan [#1569], kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1615] | a rejected CR (study [#1598]'s download permissions; the user on [#1616]), kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1746] | the next plan listing `rumi-core/src/tolerance.rs` with spec E3-06 (Core; the spec sentence and `ORACLE_BBOX_TESS`'s justification comment change together, review 2026-11-10 finding 3; the value is unchanged, 2.9 times the headroom instead of 3.5); plan [#1752] merged 2026-11-10 without it | 2026-11-06 |
| [#1734] | a seamless torus face past about 1.2π in `v` in a counted file (the corpus faces are concave fillets of at most π/2), or the next CR on spec E3-06:101's circular-mean rule (Core; the fix cuts at the largest gap between the sorted sample angles) | 2026-11-06 |
| [#1648] | a torus band past 180° of the tube in a counted file (the corpus's two-circle torus faces span 39.9° to 163.5°), or the next item editing `topology.rs`'s torus `seam_curve` with behaviour | 2026-11-06 |
| [#1658] | nit: the next item editing `EDGE_CURVE`'s ends and geometry in `topology.rs` with behaviour (a refactor alone is not strictly smaller) | 2026-11-06 |
| [#1619] | nit: the next item editing the all-samples-at-a-pole refusal in `topology.rs` with a new test (no fixture reaches it today) | 2026-11-06 |
| [#1621] | nit: the next plan editing `topology.rs`'s older tests with the user's `tests-changed-approved` label (guarding an existing `.replace` chain is an ADR-0011 change) | 2026-11-06 |
| [#1735] | gate time becomes the constraint (`cargo test -p rumi-step --test corpus` 35.3 s at 64 against 28.5 s at 8, within E3-05's budget), or the next item editing `rumi-brep`'s `builder.rs` gap sampling with behaviour; the committed tier passes at 8, so nothing fails by it | 2026-11-06 |
| [#1749] | nit: the next item editing `crates/rumi-validate/tests/brep.rs` (a second, stricter test is additive; tightening the committed assertion is an ADR-0011 change with the label); the fixture's only violation is the period gap today, so the test still pins [#1737] | 2026-11-06 |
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
| [#1357] | nit: the next item editing `topology.rs`'s read pass with a new test (strengthening the [#1351] test is an ADR-0011 change with the label) | 2026-10-29 |
| [#1294] | the next plan listing `rumi-core::tolerance` with `crates/rumi-mesh-tet/src/lib.rs` (the 1e9 mm coordinate bound is a new Core constant; W merged without it, and AB lists neither: plan [#1752] merged 2026-11-10 without it); a NaN ends in a panic, not a wrong mesh | 2026-10-29 |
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
| [#988] | the next item editing `FreeCurveSet::curves`, or a fixture with a mixed `GEOMETRIC_CURVE_SET`; count all or `Unsupported` is an E3-06 amendment; or row AE's no-ceiling read of the six healed-column files reaches it (Z's, AA's and AC's counts did not) (a model's first refusal is the scoreboard's; review 2026-10-29 finding 2) | 2026-10-24 |
| [#987] | a row that needs `bbox` well under a second on the Cooke (the CDT mesher classifies without it, plan [#1077] Non-goals; the volume mesher's sizing or point location, if it reads `bbox` per face) | 2026-10-24 |
| [#955] | a fixture closed in both directions (Y reads the fillet torus only, closed in `u`, and a torus face never reaches `closed_seam_trims`: review 2026-10-29 finding 6), or the next item editing `closed_seam_trims`; or row AE's no-ceiling read of the six healed-column files reaches it (Z's, AA's and AC's counts did not) | 2026-10-18 |
| [#954] | nit: the next item editing `synthesise_seam` or `synthesise_closed_seam` | 2026-10-18 |
| [#933] | nit: the next item editing one of its four sites (`geometry.rs:429`, `topology.rs:720`, `:1131`, `pcurve.rs:39`) | 2026-10-18 |
| [#886] | the next item editing `pcurve.rs:35` or `topology.rs`'s inversion error mapping | 2026-10-18 |
| [#885] | the next item editing `topology.rs`'s `face()` (surface sharing) or `pcurve.rs`'s `GUESS_GRID`; the spec deviation is amended or kept with [#910]'s E3-06 amendment (in Q) | 2026-10-18 |
| [#884] | a fixture with many placed occurrences (the fixtures have at most 4, so the cost does not show), or the next item editing `topology.rs`'s `place`; or row AE's no-ceiling read of the six healed-column files reaches it (Z's, AA's and AC's counts did not) (a model's first refusal is the scoreboard's; review 2026-10-29 finding 2) | 2026-10-18 |
| [#875] | a row reading other CAD exports (Facts for later rows, from PR [#850]), or the next item editing `topology.rs`'s `placements`; or row AE's no-ceiling read of the six healed-column files reaches it (Z's, AA's and AC's counts did not) (a model's first refusal is the scoreboard's; review 2026-10-29 finding 2) | 2026-10-18 |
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

- 2026-11-13: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted in part: "Analytic surfaces" and AF raise no outcome's rate once AE meets R5's bar, and both rows now say so; rejected: dropping the one and moving AF to `later`, because the user's verdict (`question3`) and answers of the same day (both `next`; the parts 1 and 2 row written now) put them there; the alternative is put to the user at approval
  - 2: accepted: AF's pole and case survey item dropped; AD's caveats 2 and 7 hold it
  - 3: accepted: no `triplet` patch; a conic on a plane has its exact pcurve since [#1778], so the Verdict quotes today's residual
  - 4: accepted: AF / R5's `triplet` clause deleted
  - 5: accepted: the count rule is fixed in the plan before the run, and a mismatch fires
  - 6: accepted: AE / R5 and AE's exit name only the flipped `ORIENTED_EDGE`; the surface-swap defect is "Analytic surfaces"'s
  - 7: accepted: "Analytic surfaces" exits on the case rules gone and the B-reps validating without them
  - 8: accepted: [#867] dropped from the sentence; the reason is the dev-dependency
  - 9: accepted: no new report type; the gate reads `rumi-brep`'s entity tolerances, and the loop-closure widening is the one new measurement
  - 10: accepted: the chord-gate test passes explicit chords ten times above and below `gap.step`'s gap, which equals `MESH_CHORD`
  - 11: accepted: the refusal names the entity, its gap and the chord it would need, or `read_healed`

- 2026-11-13 (`/roadmap`, the user, interactive on Isaacs-MacBook-Pro): AE = Gaps measured and AF = Seam-free mesh spike next, "Analytic surfaces" later, from AD's verdict `go3, question3, count-healed` (plan [#1994]; PR [#2003] merged before this edit, at the user's choice, so the roadmap did not conflict). The user's answers: part 3 under its own ADR-0045, not ADR-0042 accepted in part; AF a spike with patches as AD was, not a skeleton; AE first and both `next`, unpinned; the pre-mortem for AE, "wrong mesh, no warning" (the chord gate and the scoreboard's report columns are in AE's exit); kill rows AE / R5 and AF / R5 approved, then reworded by the review below (findings 4 to 6; AF sized at four items, its budget 16); the parts 1 and 2 row written now as `later`; the stale `plan/1359-corpus` branch deleted. Approved as drafted after the review (the user declined finding 1's alternative, AF `later` and no parts 1 and 2 row). R5's outcome now counts every file `read` matches with no ceiling (`count-healed`). Since the last entry (2026-11-12): no commit on `main` but two workflow updates ([#1983], [#2050]); AB (plan [#1772], MacMini2) is blocked on [#2031] (CR [#2030], the user's); no kill criterion fired (AD's strict reading was ruled not a kill by the user, 2026-11-12). Found for the rows: no tool reaches `rumi_step::read` today (`rumi-step` is a dev-dependency only); phos-core at `3c62fc4` names no rumi geometry crate. Old roadmap shape: the archive migration waits for `plan/1772-*` to merge (the history seed landed with [#2050]). Deferred: 7 issues added (AC's review backlog [#1933], [#1973], [#1974], [#1975]; AB's [#1829], [#1830], [#1912]), 3 moved to AE's Existing issues ([#1356], [#1804], [#1891]), 6 conditions refreshed ([#875], [#884], [#955], [#988], [#1733], [#1745]).
- 2026-11-13 (plan [#1994] done, interactive on Isaacs-MacBook-Pro): row AD done on PR [#2003]. O1–O5 met: ADR-0042
  has a Verdict (Question 1 and 2's numbers, the seeded defects, the census beyond NIST), and the user answered its
  escalation `go3, question3, count-healed`. The follow-up rows (part 3; the question 3 prototype) are `/roadmap`'s.

- 2026-11-12 (plan [#1914] done, headless on MacMini1): row AC done on PR [#1924]. O1–O4 met: spec E3-06 amended and approved, case F (a collapsed `u` row) and case G (a band whose rims' vertices sit off the end) read on `pole_row.step` and `band_skew.step`, and the scoreboard re-run is in Facts: 26 of 32 (81%), CTC 2 ap203 and CTC 2 ap242-e2 `Matched`, the six refusals ADR-0041's healed column. That is the bound under ADR-0041; R5's 90% (29 of 32) is not met, and the bar waits for row AD's verdict (the user's `wait`, 2026-11-11). Behind case G, CTC 2 ap203 needed four CRs ([#1945], [#1947], [#1952], [#1955]); one new Core tolerance, `BAND_SPLIT`, was accepted by the user on [#1948].

- 2026-11-11: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted: no baseline run; `git diff --stat` against the newest final scoreboard, as AC's row did
  - 2: accepted: the share of linear trims dropped
  - 3: accepted: the 33 fetched files and the Cooke (the committed tier is 8 of the 33)
  - 4: accepted: the numbers go in ADR-0042's Verdict; the orchestrator adds one Facts line pointing to it
  - 5: accepted: a closed loop unwraps to whole turns by construction, so the external check is each all-analytic solid's area against `step_import`'s record; the kill row names it, and `triplet`'s mass stays the follow-up row's
  - 6: accepted: the seeded defects are a face on a neighbouring surface and a flipped edge or bound orientation; the period-off pcurve is an argument in the ADR
  - 7: accepted: question 1 uses `read_healed`, so no scratch edit to `rumi-brep`'s builder
  - 8: accepted: question 1 is one scratch print of `widening_of` and the heal report beside the scoreboard's healed column
  - 9: rejected: finding 5's area against OCCT's record is the external check; a per-point comparison with Gmsh's parametrization adds an item and a mapping between OCCT's angle origin and the reader's frame, for a spike that changes no reader
  - 10: accepted in part: row AC's exit and kill note say the bar waits for AD's verdict; no comment on the plan issue (the pick reads the roadmap)
  - 11: accepted: the count of matched files above `MESH_CHORD` (three in AA's Facts) is measured and stated in the verdict question, and in ADR-0042
  - 12: accepted: the verdict question says, per part, which of the Cooke's 26 faces it changes

- 2026-11-11 (`/roadmap`, the user, interactive on Isaacs-MacBook-Pro): AD = Import redesign spike next, a new row for ADR-0042 (`proposed`, drafted the same day from a review of rows Y to AC; it lands on `main` with this entry's push), beside AB (plan [#1772], MacMini2) and AC (plan [#1914], MacMini1), which it shares no file with. The user's answers (round 1): the ADR's `spike` option; the row answers questions 1 and 2, and question 3 with `triplet`'s mass residual waits for a follow-up row; unpinned, for the first free Mac; R5's bar is `wait` until AD's verdict, so the pick at AC's end opens no bar escalation (row AC's exit and kill note now say so). Since the last entry (2026-11-10): no plan done, no commit on `main`, no open escalation. Measured for the ADR: 1248 of the 1278 faces (97.7%) of the 8 committed NIST files lie on a plane, cylinder, cone, sphere or torus

- 2026-11-10 (`/roadmap next`, headless on MacMini1): AC = Reader coverage 4 next, a new row beside AB, which is open on another Mac (plan [#1772] on MacMini2: M1 done, M2's items [#1786]–[#1789] open). The user's `coverage-keep` on [#1908] (the bullet below) is the pick: the two reader-side refusals of AA's final scoreboard (CTC 2 ap203, [#1843]; CTC 2 ap242-e2's `Nurbs`), R5's bar kept at 90%, the question returned at AC's end. Since the last pick (2026-11-10, this Mac, the escalation): nothing new on `main` but the apply commit; no paired phos-core PR (OQ-9); no kill criterion fired (AA's fired at its end and is settled by [#1877] and [#1908]). From PR [#1769]'s learning: ADR-0041 decided `healed-apart`, so the healed column is printed and not counted; loosening `read_healed`'s ceiling also loosened a loop-mapping retry (CR [#1879]), so a row that touches a ceiling checks every `closure_limit()` use; case C's widening was not needed once B-spline edges were clipped to their vertices (CR [#1841]). Weighed: "Volume mesher" is not independent of plan [#1772] (it refines AB's output in AB's crate); the reader row is (its files in the row); the backlog holds no verified bug that fails open: AA's review backlog ([#1790], [#1795], [#1804], [#1805], [#1806], [#1843], [#1891]) is typed refusals, stale spec text, test coverage and a debug-only panic with no committed reproduction, and AB's ([#1829], [#1830], [#1900], [#1901]) is plan [#1772]'s files. Runner-up: `count-healed` or `lower` with no row, this Mac idle until AB is done, declined by the user on [#1908]. [#1733] and [#1745], AA's conditional absorbs that PR [#1769] left open, wait in Deferred (review finding 3). Deferred: 9 issues added (AA's review backlog [#1733], [#1745], [#1790], [#1804], [#1805], [#1806], [#1891]; AB's [#1900], [#1901]), [#1746] kept on a new condition, [#883] (closed by PR [#1769]) dropped, 115 waiting.

- 2026-11-10: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted: AA's final scoreboard is the baseline (`git diff --stat 9098f88` on the reader paths: two tests); the corpus runs once, at the row's end
  - 2: accepted: [#1805] and [#1806] to Deferred
  - 3: accepted: [#1746] back in Deferred with both Core files; [#1733], [#1745], [#1804], [#1790] and [#1891] one Deferred line each; the amendment keeps [#1795]'s sentence only
  - 4: accepted: the exit names both NIST files `Matched`, or the next refusal in Facts with its CR
  - 5: accepted: the count prints `{e:?}` and names the inner variant and call site; the constructor wording dropped; the kill clause worded on what the count finds
  - 6: accepted: Facts' `--release` command for the count and the end-of-row run
  - 7: accepted: a fixture through Gmsh's `occ` kernel or written as text, as `band.py` and `gap.py` are
  - 8: accepted: the end question offers `count-healed`, `lower` or `wait`; a coverage option only if the count names a new reader-side case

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

[#1]: https://github.com/ELEOptics/rumi/issues/1
[#4]: https://github.com/ELEOptics/rumi/issues/4
[#25]: https://github.com/ELEOptics/rumi/issues/25
[#44]: https://github.com/ELEOptics/rumi/issues/44
[#60]: https://github.com/ELEOptics/rumi/issues/60
[#61]: https://github.com/ELEOptics/rumi/issues/61
[#62]: https://github.com/ELEOptics/rumi/issues/62
[#79]: https://github.com/ELEOptics/rumi/issues/79
[#81]: https://github.com/ELEOptics/rumi/issues/81
[#87]: https://github.com/ELEOptics/rumi/issues/87
[#94]: https://github.com/ELEOptics/rumi/issues/94
[#104]: https://github.com/ELEOptics/rumi/issues/104
[#132]: https://github.com/ELEOptics/rumi/issues/132
[#133]: https://github.com/ELEOptics/rumi/issues/133
[#134]: https://github.com/ELEOptics/rumi/issues/134
[#186]: https://github.com/ELEOptics/rumi/issues/186
[#187]: https://github.com/ELEOptics/rumi/issues/187
[#226]: https://github.com/ELEOptics/rumi/issues/226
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
[#422]: https://github.com/ELEOptics/rumi/issues/422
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
[#800]: https://github.com/ELEOptics/rumi/issues/800
[#801]: https://github.com/ELEOptics/rumi/issues/801
[#803]: https://github.com/ELEOptics/rumi/issues/803
[#834]: https://github.com/ELEOptics/rumi/issues/834
[#850]: https://github.com/ELEOptics/rumi/pull/850
[#858]: https://github.com/ELEOptics/rumi/issues/858
[#859]: https://github.com/ELEOptics/rumi/issues/859
[#866]: https://github.com/ELEOptics/rumi/issues/866
[#867]: https://github.com/ELEOptics/rumi/issues/867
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
[#947]: https://github.com/ELEOptics/rumi/issues/947
[#954]: https://github.com/ELEOptics/rumi/issues/954
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#958]: https://github.com/ELEOptics/rumi/issues/958
[#965]: https://github.com/ELEOptics/rumi/issues/965
[#980]: https://github.com/ELEOptics/rumi/issues/980
[#987]: https://github.com/ELEOptics/rumi/issues/987
[#988]: https://github.com/ELEOptics/rumi/issues/988
[#1003]: https://github.com/ELEOptics/rumi/issues/1003
[#1006]: https://github.com/ELEOptics/rumi/issues/1006
[#1007]: https://github.com/ELEOptics/rumi/issues/1007
[#1016]: https://github.com/ELEOptics/rumi/issues/1016
[#1019]: https://github.com/ELEOptics/rumi/issues/1019
[#1027]: https://github.com/ELEOptics/rumi/issues/1027
[#1036]: https://github.com/ELEOptics/rumi/issues/1036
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
[#1323]: https://github.com/ELEOptics/rumi/pull/1323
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
[#1520]: https://github.com/ELEOptics/rumi/issues/1520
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
[#1685]: https://github.com/ELEOptics/rumi/issues/1685
[#1689]: https://github.com/ELEOptics/rumi/issues/1689
[#1699]: https://github.com/ELEOptics/rumi/issues/1699
[#1719]: https://github.com/ELEOptics/rumi/issues/1719
[#1720]: https://github.com/ELEOptics/rumi/issues/1720
[#1721]: https://github.com/ELEOptics/rumi/issues/1721
[#1722]: https://github.com/ELEOptics/rumi/issues/1722
[#1723]: https://github.com/ELEOptics/rumi/issues/1723
[#1733]: https://github.com/ELEOptics/rumi/issues/1733
[#1734]: https://github.com/ELEOptics/rumi/issues/1734
[#1735]: https://github.com/ELEOptics/rumi/issues/1735
[#1737]: https://github.com/ELEOptics/rumi/issues/1737
[#1745]: https://github.com/ELEOptics/rumi/issues/1745
[#1746]: https://github.com/ELEOptics/rumi/issues/1746
[#1749]: https://github.com/ELEOptics/rumi/issues/1749
[#1751]: https://github.com/ELEOptics/rumi/issues/1751
[#1752]: https://github.com/ELEOptics/rumi/issues/1752
[#1754]: https://github.com/ELEOptics/rumi/issues/1754
[#1757]: https://github.com/ELEOptics/rumi/issues/1757
[#1766]: https://github.com/ELEOptics/rumi/issues/1766
[#1768]: https://github.com/ELEOptics/rumi/issues/1768
[#1769]: https://github.com/ELEOptics/rumi/pull/1769
[#1770]: https://github.com/ELEOptics/rumi/issues/1770
[#1771]: https://github.com/ELEOptics/rumi/issues/1771
[#1772]: https://github.com/ELEOptics/rumi/issues/1772
[#1778]: https://github.com/ELEOptics/rumi/issues/1778
[#1786]: https://github.com/ELEOptics/rumi/issues/1786
[#1789]: https://github.com/ELEOptics/rumi/issues/1789
[#1790]: https://github.com/ELEOptics/rumi/issues/1790
[#1795]: https://github.com/ELEOptics/rumi/issues/1795
[#1804]: https://github.com/ELEOptics/rumi/issues/1804
[#1805]: https://github.com/ELEOptics/rumi/issues/1805
[#1806]: https://github.com/ELEOptics/rumi/issues/1806
[#1829]: https://github.com/ELEOptics/rumi/issues/1829
[#1830]: https://github.com/ELEOptics/rumi/issues/1830
[#1841]: https://github.com/ELEOptics/rumi/issues/1841
[#1843]: https://github.com/ELEOptics/rumi/issues/1843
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
[#1912]: https://github.com/ELEOptics/rumi/issues/1912
[#1914]: https://github.com/ELEOptics/rumi/issues/1914
[#1919]: https://github.com/ELEOptics/rumi/issues/1919
[#1922]: https://github.com/ELEOptics/rumi/issues/1922
[#1924]: https://github.com/ELEOptics/rumi/pull/1924
[#1933]: https://github.com/ELEOptics/rumi/issues/1933
[#1945]: https://github.com/ELEOptics/rumi/issues/1945
[#1947]: https://github.com/ELEOptics/rumi/issues/1947
[#1948]: https://github.com/ELEOptics/rumi/issues/1948
[#1952]: https://github.com/ELEOptics/rumi/issues/1952
[#1954]: https://github.com/ELEOptics/rumi/issues/1954
[#1955]: https://github.com/ELEOptics/rumi/issues/1955
[#1957]: https://github.com/ELEOptics/rumi/issues/1957
[#1958]: https://github.com/ELEOptics/rumi/issues/1958
[#1963]: https://github.com/ELEOptics/rumi/issues/1963
[#1973]: https://github.com/ELEOptics/rumi/issues/1973
[#1974]: https://github.com/ELEOptics/rumi/issues/1974
[#1975]: https://github.com/ELEOptics/rumi/issues/1975
[#1983]: https://github.com/ELEOptics/rumi/pull/1983
[#1994]: https://github.com/ELEOptics/rumi/issues/1994
[#2003]: https://github.com/ELEOptics/rumi/pull/2003
[#2030]: https://github.com/ELEOptics/rumi/issues/2030
[#2031]: https://github.com/ELEOptics/rumi/issues/2031
[#2050]: https://github.com/ELEOptics/rumi/pull/2050
