# Roadmap: rumi v1

Status: active
Goal: the geometry, meshing and thermal-structural half of STOP (structural-thermal-optical performance)
analysis, driven by agents: STEP + materials + loads in; temperature and displacement fields on tagged faces
out, every result reproducible. phos-core (`ELEOptics/phos-core`, formerly aurora) builds the optical half on top (ADR-0014);
phos wraps phos-core and rumi in a GUI (ADR-0017). Architecture and data flow: `README.md`.
ADRs: 0001–0032 (0001, 0002, 0003 and 0008 superseded in part by 0015, 0013, 0028 and 0014). 0006, 0007, 0009–0021 and 0023–0032
accepted (0029 and 0030: B-spline mass properties match OCCT and Onshape to 1e-2, accepted at Q's M3 on [#1019] and [#1042];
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
| R5 | In-house STEP → `rumi-brep` round trip matches OCCT on the fixtures and 90% of the corpus (E3 exit); ADR-0003 and ADR-0004 verdicts | `reference` OCCT through Gmsh's `occ` kernel (`rumi_mesh_gmsh::step_import`, ADR-0004) (face and edge count, bbox, area, volume); `fixture` Onshape tessellations (E3-11); N's NURBS evaluator oracle is proposed by its planner and approved by the user with the E1-05 spec (approved on [#741]: `reference` truck-geometry 0.5, `closed-form` the circle and cylinder); O's B-rep checker oracle likewise, with the E1-06 spec | N (NURBS core); O (B-rep core); P (STEP reader); Q (B-rep queries); U (B-rep healing); X (Corpus: E1-08, the 90%) |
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
and W were split out before it; "Volume mesher" keeps E4-08–E4-12, after W and X.

### rumi v1

| Row | Plan | Scope | Exit criterion | Status |
| -- | -- | -- | -- | -- |
| A | [#4] | Walking skeleton (R1): minimal slices of E0-01, E0-02, E2-01, E2-02, E2-04, E4-01, E4-04, E5-01–E5-04, E6-01, E6-02; E7-03 provisional | Analytic bar tests green in the local `scripts/check.sh` | done 2026-09-26 |
| B | [#25] | Trustworthy solvers (R2): E1-01 (ADR-0016), E1-04, heat source and body force, MMS order and the closed-form slices of E5-05 and E6-05 (rod with generation, gravity column) | MMS L2 ≥ 1.8 and H1 ≥ 0.9, thermal and structural, on the Gmsh bar; rod and gravity column match closed form; ADR-0016 decided | done |
| C | [#60] | Multi-material fields on named faces (toward R3): E3-09 v1 (solid names from the STEP through Gmsh's Python API, face names from a tag map `<stem>.faces.json` beside the STEP, since STEP face labels never reach Gmsh; both in `names.json`), bonded parts on one conformal mesh, a conductivity and an elastic material per region, E7-03 (field export, ADR-0018), on a stand-in two-slab fixture. Absorbs [#45], [#46] (`scripts/`, core: listed in the plan), [#47], [#54], [#57] (comment-only, ride with a test), [#51], [#55], [#56], [#58] (fem and structural helpers), [#52] (`render.py` vector colour limits) | Two-slab series wall and bimaterial column match closed form; each run writes `export.json` per ADR-0018 on named faces | done |
| D | [#133] | Lens loads (toward R3). First milestone, the face-map bugs plan [#60] left: [#104] (verified: a repeated `faces.json` name exits 0 and names the wrong face), [#105], [#106], [#103] (`mesh.py` and `gmsh.md`, Core: listed in the plan as C did for [#45]), [#102] (`Display` only, when `status.success()`: no test edit), [#131] (`write_export` asserts finite values). Then convection BC and sphere (rest of E5-05), E6-04 element stress recovery (without nodal averaging). Absorbs [#99], [#92] (thermal, fem and structural tests and READMEs), [#113] (`solve_elastic`'s `Loads`) | A repeated, interior-surface or malformed `faces.json` entry fails naming the face; a non-finite field value fails before `export.json` is written; convection sphere matches closed form; element stresses on the two-slab fixture match closed form | done 2026-10-06 |
| E | [#186] | After D (split from D by plan [#133], user on [#134]). First milestone, the verified bugs plan [#133] left: [#175] (a convective tag's reported flow mixes in fixed flow at shared edge nodes; a mount on a convective face hits it), [#184] (a non-finite `u` from `solve_elastic` is named as an element stress failure), [#159] (`mesh.py` reads `faces.json` in the locale's encoding: a UTF-8 name is silently mis-named under a non-UTF-8 locale; [#158] is the same fix), with [#160] and [#152] on the same lines of `mesh.py`. Then E6-03 (mount idealizations, ADR: fixed, pinned, prescribed displacement, kinematic 3-2-1, selection by face name), the rest of E6-04 (nodal stress averaging with a flag), E2-03 (OQ-10 review with the human first; its resolution item absorbs [#107], [#116]). Absorbs, in the files it rewrites: [#166] (negative h; the plan picks (a) or (b)), [#172] (the rustdoc sentence, the smaller fix), [#167], [#179], [#185] (`rumi-fem`); the Core doc lines [#183] (`CLAUDE.md:68` gains element stress; ADR-0014 is accepted and stays the dated record, superseding it is the user's), [#165] (`CONVENTIONS.md` units row) and [#98] (`CLAUDE.md` hooks line, `ci.yml` comment), listed in the plan as C did for [#45]; `CLAUDE.md` and `.github/workflows/` are `merge.sh` security triggers, so the user merges E's PR | Mounts on the two-slab fixture; 6061-T6 looks up its cited record (O7); a convective tag's reported flow excludes the fixed-node flow where the two tags share an edge; a UTF-8 face name names its face under `LC_ALL=en_US.ISO8859-1` | done 2026-10-06 |
| F | [#252] | After E (user on [#251]: E1-07 had not landed when E ended). R4 on the Gmsh path: rest of E0-02 (predicate lint; tolerance and assertion diff, ADR-0011), E2-05 (`Validate` trait and report type; the checkers run once after `open_mesh`, since nothing in v1 mutates a mesh: the debug-build auto-run hook lands with "B-rep core", its first mutating consumer), E4-02 (conformity, orientation, manifoldness, watertightness, Euler and quality histograms on the Gmsh meshes; the Delaunay check goes to "Volume mesher", whose mesher is the only one that must keep it). E2-06 moves to "Volume mesher" (its consumers E4-06 and the Delaunay check; OQ-11), E4-03 to "Agents" (E8-02 `inspect`). Absorbs [#125], [#128] (one fix in `scripts/check-tests-touched.sh`, Core: listed in the plan as C did for [#45]; the planner also weighs PR [#203]'s note that the script refuses a source diff with no added `#[test]`). At each milestone acceptance the orchestrator checks `fixtures/step/` for the E1-07 STEP and notes it on [#132] | Predicate lint and the tolerance and assertion diff run in `scripts/check.sh`; the mesh checkers run in the local gate on `bar`, `sphere` and `two_slab` and fail a non-conforming, non-manifold or open mesh built in a test | done |
| G | [#336] | After F (moved behind Harness by the user on [#251]; next as written, the user on [#335]). R3. E1-07 landed 2026-10-09 (commit 0409431: `fixtures/step/Cooke Triplet Barrel Demo.step`, AP242 from an Onshape Part Studio: solids `Barrel`, `Lens 1`–`Lens 3` and `Image Plane`, 26 faces, none named, 40 `Curve N` sketch products, no assembly structure, no spacers or retaining ring; the file name has spaces). First milestone, the verified bugs plan [#252] left, both failing open in the gate `merge.sh` relies on: [#327] (an edited `let want = ...` above an unchanged assertion passes `check-immutable.sh`), [#333] (`check-immutable.sh` and `lint-predicates.sh` exit 0 when awk or grep breaks), with the same-file hardening [#328], [#331], [#332], [#334], [#324] and [#284], [#285] (`check-tests-touched.sh`); `scripts/` is Core, listed in the plan as F did. Second milestone, the face-map hardening only the real STEP exercises: [#93] (the volume-to-region map is one-to-one: a collision errors or falls back to the full path, the rule picked on the real STEP), [#91] (a probe-point tolerance in `rumi-core::tolerance`, Core), [#108], [#114] with [#212] and [#303] (the same temp-dir pattern in `rumi-mesh-gmsh`, `rumi-thermal` and `rumi-validate` tests), [#118] (adds assertions, keeps the existing one), [#119], with the `rumi-mesh-gmsh` `lib.rs` nit [#145]. Plan [#336] cut [#324] (the actor check needs a design), [#153] and [#154] (no outcome needs them). The run moved to "Lens assembly run" (split, the user on [#337]): the Gmsh probe found Lens 2 does not mesh and no lens shares a face with the barrel | `check-immutable.sh` fails an edited expected value above an unchanged assertion, and both gate scripts fail when awk or grep breaks; `{"glass:top": [5, 5, 50.0001]}` on `two_slab.step` names the top face | done |
| H | [#381] | CAD healing spike (R3; E4-14, first of two plans). The user replaced the `wait` on [#380] (2026-10-11): real exports will look like E1-07's, so learn to heal rather than wait for a clean file. Spike items only (workflow.md, Work items: no production code), on `Cooke Triplet Barrel Demo.step` as exported, through the pinned Gmsh subprocess (`tools/oracle-gmsh/.venv`; its `occ` namespace reaches OCCT's shape healing). Its three defects: Lens 2's rim does not mesh (`PLC Error`), Lens 1 and Lens 3 overlap the barrel wall (Lens 1 r 12.43 mm against the barrel's outer r 12.05 mm), Lens 2 shares no face with the barrel. Cites, does not repeat, what the 2026-10-09 probe tried (`11-quirks.md`: `Geometry.OCCFix*`, `occ.healShapes()`, `OCCSewFaces`, 2D algorithms 1, 2, 5, 6, 8, HXT, four sizes, curvature sizing). Probes only the untried, option names checked in Gmsh's reference manual: `Geometry.Tolerance` and `Geometry.ToleranceBoolean` sweeps with the `OCCFix*` options; `occ.cut` of the barrel by each lens, then the existing `fragment`, with `Geometry.OCCBooleanGlue` (interference into a shared seat face); defeaturing Lens 2's rim by `occ.cut`; pass or fail per lens. On paper only: bonding by tied contact across non-matching faces, with its cost (new solver work: ADR-0019 rules out MPCs and assumes an SPD system; picking it supersedes that consequence, the user's decision). A taxonomy of the other dirty-CAD classes (gaps, sliver faces, tiny edges, non-manifold shells), each method cited to a manual or paper and marked unprobed. Clean room: manuals, papers and the binaries only, never Gmsh or OCCT source (ADR-0002). Output: `agent_docs/knowledge/12-cad-healing.md` and a `proposed` ADR picking the v1 approach: heal on the Gmsh path, or a scripted triplet fixture now (built as `fixtures/step/two_slab.py` builds its STEP: seat radius equals the barrel bore, coincident annular faces) with healing as its own later row. The director takes either at H's end (pre-authorized by the user, 2026-10-11) | The knowledge doc names, for each of the three defects, the method that fixes it and the probe that shows it (or the probes that show none does); the ADR is `proposed` with a v1 approach | done 2026-10-11 |
| I | [#422] | Triplet fixture (R3; E4-14's second plan, was "CAD healing prototype", renamed to what it builds: H's ADR-0022 picked the scripted fixture, taken by the director as the user pre-authorized, 2026-10-11). Accepts ADR-0022 at M1's verdict, on H's probes and the triplet's measurements. First milestone, the fixture: `fixtures/step/triplet.py` and its STEP, built as `two_slab.py` builds its (Gmsh `occ`, solids named by their `PRODUCT` lines, `FILE_NAME` pinned): a barrel and three lenses whose radii and z ranges are the Cooke's measured bboxes (`12-cad-healing.md`, "Solid bboxes": Lens 1 r 12.43, Lens 2 r 6.53, Lens 3 r 9.81), each lens bonded to the barrel on a planar annular seat only (the coplanar case `fragment` bonds in `two_slab`), its rim at a radial clearance from the bore well above the mesh tolerance (not the Cooke's rim-on-bore coincidence, which `fragment` did not unify, nor a 0.005 mm gap, which gave `overlapping facets`; `12-cad-healing.md`, Lens 2 rows); `triplet.faces.json` with a probe point per optical face (R3's `opt:` faces) and the `fixtures/README.md` rows, the Cooke STEP's recording that it does not mesh (defect table; ADR-0022). Second milestone, the one gate gap plan [#336] left that fails open on a form the tree has (`scripts/` is Core, listed in the plan as F and G did): [#349] (a `vec!`-wrapped expected value, the form of `crates/rumi-structural/src/mount.rs:198`, edits past `check-immutable.sh`), with [#324]'s label-name match on the same lines (the actor check stays cut, as plan [#336] did: it needs a design); the other lexer gaps wait on OQ-12. Absorbs, in the `rumi-mesh-gmsh` tests its fixture test joins: [#368], [#153], [#370] (its fix is in those tests), [#379]; and [#405] (one appended `11-quirks.md` entry) | `triplet.step` meshes through `mesh_step` as one conformal mesh (no coincident nodes, as `two_slab_step_gives_metal_and_glass_bonded` checks) with a region per solid and each lens sharing an interior surface with the barrel, and passes the `rumi-validate` checkers in the local gate; each optical face named by `triplet.faces.json` has the meshed area of its spherical cap (2πRh from `triplet.py`'s radii and apertures) within a `rumi-core::tolerance` constant; `check-immutable.sh` fails an edited `vec!`-wrapped expected value above an unchanged assertion | done |
| J | [#453] | Lens assembly run (R3; next as written, `/roadmap next` 2026-10-11: no clean re-export of E1-07 landed after the user's 2026-10-11 answer, `fixtures/step/` still holds a541054's, so the run is on `triplet.step`, ADR-0022, row I done on PR [#434]). After I (split from G by plan [#336], the user on [#337]; moved behind H and I by the user, 2026-10-11; the re-export history is in the Change log and on [#132]). E0-05, the run, phos-core reads the export (its reader validates `version` against `export.schema.json`, ADR-0018: [#130] waits here); settles [#132] (E1-07: the export landed, and I carried its agent half, the face map and README rows, to the triplet; whether `Image Plane` and the `Curve N` free curves are meshed is "CAD healing"'s); the `opt:` numbering: plan [#422] named the faces `opt:1`–`opt:6` along +Z, assuming phos-core numbers the triplet that way (PR [#434]), so J renames them in `triplet.faces.json` and `crates/rumi-mesh-gmsh/tests/triplet.rs` if not, and takes [#437], [#440] (the triplet tests) when it edits that file; re-weigh [#94] (`VolumeMesh` regions as indices, a public API) before phos-core reads it; [#302] if the coincident-node check is the slowest test on the triplet mesh; [#154] (`rumi-mesh` export tests) in the files [#130] touches | fields on the lens assembly's `opt:` faces, read by phos-core | done |
| K | [#472] | Bending accuracy (toward R2: trust on bending; `/roadmap next` 2026-10-12, the order as written). After J (independent of R3; its lens-assembly cross-check has `triplet.step`, PR [#461]). Tet10 (E5-01, E4-10 promotion on the Gmsh path; `VolumeMesh` gains a second element type, a public API phos-core consumes, so the change is a CR that re-weighs [#94] in the same change), cantilever and constrained bar ΔT (rest of E6-05), cross-check against CalculiX as a pinned subprocess exchanging files, as `tools/oracle-gmsh` does (E6-06; ADR-0016 names it, Elmer the fallback; clean room: its manual and binary only). Every full gate already runs the 1 mm triplet solve (about a minute in debug, PR [#461]): the plan weighs a `[profile.test]` opt-level (`Cargo.toml`, Core) or a coarser mesh before its cross-check adds a triplet run. Absorbs, in the files Tet10 rewrites: [#235] (`rumi-fem` `nodal_stress` weights by \|volume\|), [#223], [#225], [#226] (`mount.rs`: face node sets gain mid-edge nodes), [#242] (`rumi-structural` `lib.rs`), [#466] (`assert_keys` into `tests/common/mod.rs`, which the new benchmarks join), [#311], [#270] (`rumi-validate`, whose checkers run on the Tet10 meshes), [#302] if the coincident-node check is the slowest test on a Tet10 mesh, [#241] (the README's "exact, case-sensitive" sentence, the smaller fix, keeps [#201]'s approved exact match) and [#236] (one appended `11-quirks.md` entry) | Tet10 cantilever and constrained bar match closed form; the external solver agrees on the bar and the lens assembly within a relative L2 displacement and a max \|ΔT\| tolerance the plan sets in `rumi-core::tolerance`, each justified | done |
| L | [#572] | Agents (R7; `/roadmap next` 2026-10-12, the order as written and the runner-up on record since 2026-10-06; K done on PR [#496]). After K: its tools wrap the Tet10 mesh and solver APIs K changed (ADR-0024). E8-01 (`rmcp` pinned in its first item: `Cargo.toml` `[workspace.dependencies]`, Core, listed in the plan; its `#[tool]` macros and schemars schemas, no macro of our own; one job-backed long-call helper on `rumi-jobs`), E8-02 and E8-03 (one server per discipline, ADR-0008; thin wrappers over `mesh_step`, `open_mesh`, `steady_run_with` and `run_static_with`), E8-05 (`rumi-cli` mirroring every tool; its scripted end-to-end session in the local gate runs on `bar.step` or a coarse mesh: the full gate already runs the 1 mm triplet solve, PR [#461], and the CalculiX cross-checks, PR [#496]), E8-06 (`docs/agent-guide.md`, contract tests), with E4-03 (`inspect_mesh`, the tool behind E8-02's `inspect`; from F, review 2026-10-06: the text report over the `rumi-validate` report, quality fields as VTK cell data). Re-weighs [#94] (`VolumeMesh` regions as `String`, kept by ADR-0024 while no consumer outside rumi reads the type) before a tool serialises `VolumeMesh`. Absorbs, in the files its items rewrite: [#568] (`CLAUDE.md`'s subprocess boundary and the README layout omit CalculiX; Core, listed in the plan as C did for [#45], beside the Commands line E8-05 adds; `CLAUDE.md` is a `merge.sh` security trigger, so the user merges L's PR), [#514] (`vtk.rs`'s header, which E4-03's quality cell data edits), [#525] (an `Index` violation sited past a tag's last triangle, which E4-03's report would print; today only `Display` reads sites); [#302] if the coincident-node check is the slowest test on the meshes E4-03 inspects; [#369] if E8-01's long-call helper lists `crates/rumi-jobs`; [#530] if an E8-03 tool calls `nodal_stress` outside `run_static_with` | E8 exit criterion: a fresh agent completes a thermal-structural run from `docs/agent-guide.md` alone (R7; `user` oracle, the human watches), with `rumi-cli`'s scripted session green in the local gate | done |
| M | [#659] | CAD healing (R3; `/roadmap next` 2026-10-13, the order as written: the last v1 row, L done on PR [#586]). After L and the v1 rows (ADR-0022: healing on the Gmsh path is not v1; E4-14's prototype half, in `rumi-mesh-gmsh` before `fragment`). Starts from the one method H's probes support: the barrel cut by each lens, then `fragment` with `Geometry.OCCBooleanGlue` 0, which bonds Lens 1 and Lens 3 of the Cooke STEP as exported (`12-cad-healing.md`: `probe2.py`, `probe4.py`); handles the orphan faces a `removeTool=False` cut leaves (`11-quirks.md`, 2026-10-11); needs a face identity better than area signatures (ADR-0022, Decision). Lens 2 (a rim that meshes only trimmed, a contact with no shared face) only after the user decides the optical trim or tied contact (which supersedes ADR-0019's "no MPCs": the user's). Lens 2's decision is asked only if a milestone needs it: the exit criterion is Lens 1 and Lens 3 (ADR-0022, Consequences). The healing milestone runs first: it carries the risk the kill row names. Second milestone, the verified bug plan [#572] left: [#601] (`crates/rumi-mcp/src/tools.rs:283` maps a negative convection `h` to `unknown_face`, a bad value, not a missing face), with [#602] on the same lines (kinds from substring matches on Gmsh stderr and face names: match the typed `rumi_mesh_gmsh::Error`, anchor the rest on the Display prefix, a test per kind) and [#647] (`inspect` on a non-mesh run id fails with `io`); their kinds are spec E8-01's (`agent_docs/specs/E8-01-mcp-tools.md`, approved, Core: listed in the plan as C did for [#45]), so the same spec edit settles [#611] and [#620]. Conditional absorbs: [#302] if the coincident-node check is the slowest test on the Cooke mesh; [#646] if the healing item edits `open_mesh`; [#511] if the plan lists `msh.rs` | the Cooke STEP as exported meshes through `mesh_step` with Lens 1 and Lens 3 each sharing an interior surface with the barrel and every optical face's area unchanged within a `rumi-core::tolerance` constant, in the local gate; a negative `h` and a non-mesh run id are request errors of the kind spec E8-01 names | done |

### rumi v2: in-house kernel and mesher

After v1. Replaces the Gmsh and OCCT subprocess path with rumi's own; ADR-0003, ADR-0004 and ADR-0005 get their verdicts here.

| Row | Plan | Scope | Exit criterion | Status |
| -- | -- | -- | -- | -- |
| N | [#729] | NURBS core (toward R5; `/roadmap next` 2026-10-15: v1 complete, M done on PR [#665]; split from "B-rep core", whose NURBS half is its own plan). After M. First milestone, the verified bugs plan [#659] left, as D, E, G, I and M took the previous plan's: [#719] (`scripts/check-tests-touched.sh`'s Python docstring exemption counts a moved closing `"""` as docstring, so code passes the pre-commit TDD check without a test: fails open, reproduced by the reviewer; `scripts/` is Core, listed in the plan as F, G and I did), [#728] (`rumi_mesh_gmsh::Error::Names` is `io` from `mesh` and `inspect` but `gmsh_failed` from `thermal_steady`: its Display shares `FaceMap`'s prefix, so `gmsh_kind` falls through; spec E8-01 says one kind per error; check phos-core and phos for the old Display text first, a public error's text). It lands before the spec blocks the plan: a blocked plan makes the director skip the repo. Then E1-05 [SPEC] \[HUMAN\]: survey phos-core's NURBS code (`~/code/ELEOptics/phos-core`, `tools/src/geometry/{nurbs,b_spline}/{curve,surface}.rs`, the `phos_tools` crate) against OQ-1's scope default (curves and surfaces, rational, second derivatives, no knot insertion) and write the move spec `agent_docs/specs/E1-05-nurbs-move.md`: what moves into `rumi-nurbs`, what stays (its `bvh` and `sample` coupling), how phos-core re-exports, and the phos-core commit it surveyed (the phos-core plan diffs `geometry/{nurbs,b_spline}` from that SHA before switching its call sites: the two copies drift until then); the user approves it on the issue (ADR-0012), with one more decision bundled into that escalation: the evaluator's oracle, not in R5's column (proposed: `reference` truck-geometry's `NurbsCurve` and `NurbsSurface`, Apache-2.0, "Read, port, depend" in `06-licenses.md`, as a dev-dependency, on random rational curves and surfaces; `closed-form` the circle as a rational quadratic; a new oracle and a new dependency are the user's). Then E3-01, rumi's half: `rumi-nurbs` holds the code the spec names (ELEO's own code moves with no relicensing and no added notice, ADR-0013 Consequences; its README records the surveyed phos-core SHA), a public API with `rumi-core` newtypes at its boundary (ADR-0009), its tests green in the local gate; the phos-core half (re-export, switch the call sites) is a phos-core plan the user runs [HUMAN] | The E1-05 spec is approved; `rumi-nurbs` evaluates the spec's curves and surfaces (point, first and second derivatives) against its approved oracle within a `rumi-core::tolerance` constant, in the local gate; phos-core unchanged; `check-tests-touched.sh` fails a moved docstring delimiter that exempts code, and `Names` is one kind from every tool | done |
| O | [#774] | B-rep core (toward R5; `/roadmap next` 2026-10-15: the order as written, N done on PR [#737]; E1-05 and E3-01 moved to N on 2026-10-15). After N: its faces and edges carry `rumi-nurbs` surfaces and curves. Accepts ADR-0003 (port the ON_Brep data model; `proposed` until a walking skeleton tests its premise) at M1's verdict. First milestone, what plan [#729] left, as D, E, G, I, M and N took the previous plan's: [#759] (`basis::derivative` returns zeros for the last basis function at the last knot while `value` returns 1 there: the reviewer's evidence against `basis.rs:260`; no caller yet; orders 1..n take the left limit, as A2.4's special case does for order 0), [#755] and [#769] (every curve and surface evaluation copies the whole knot vectors, net and weights and finds the span twice; the E1-05 spec's budget is O(p²), O(pq + p² + q²) and no allocation beyond basis columns; O's faces are the first consumer) with [#756] (`Curve2D` and `Curve3D` share one private `Raw<const D>`) as one change; the E1-05 spec's two corrections, [#772] (truck's `uuder`/`vvder` are wrong at degree 3 rational or not: `tolerance.rs`, the spec, `oracle.rs`) and [#773] (the spec's New tests list omits [#771]'s test): the plan lists the approved spec as Core, as M did for E8-01, so the user approves the edits with the plan; [#604] rides the plan's first appended `11-quirks.md` entry (one correcting line: `rumi-mcp/Cargo.toml` has no `[dev-dependencies]`). Then E1-06 \[SPEC\]: `agent_docs/specs/E1-06-onbrep-port.md` from the template: entity set (Vertex, Edge, Trim, Loop, Face, Surface, Curve2d/3d; shells and solids per `03-kernel-strategy.md`), arena storage and ids, tolerance fields, orientation rules (right-handed frames, outward normals, `CONVENTIONS.md`), out of scope (booleans, fillets, offsets, surface-surface intersection); read from openNURBS's public headers and docs (MIT; a ported file keeps the original notice, ADR-0013), truck and foxtrot as reading references (ADR-0003), never OCCT source (ADR-0002); the user approves it on the issue (ADR-0012) with one more decision bundled into that escalation: the checkers' oracle, not in R5's column (proposed: `property` the Euler–Poincaré formula, loop closure and opposite senses on shared edges, on programmatic fixtures built in tests, a box with planar faces and a cylinder with `rumi-nurbs` faces, since no STEP reaches `rumi-brep` before "STEP reader and OCCT oracle"; `reference` openNURBS through `ELEOptics/ro-nurbs` only if the user wants the dependency). Then E3-02 (the entities in `rumi-brep`, arena storage; the Euler–Poincaré check in `rumi-validate` and E2-05's debug-build auto-run hook, which F left for the first mutating consumer: review 2026-10-06 finding 4), E3-03 (2D pcurves in surface parameter space over the knot range, `CONVENTIONS.md`; loop orientation; trim ↔ edge sense; checkers: loops close, senses opposite on shared edges), E3-04 [ADR] (per-entity tolerances, Jackson 1995; global vs local, drafted `proposed` and decided before the code that rests on it; the constants in `rumi-core::tolerance`). No consumer switches to `rumi-brep` in O: the Gmsh path stays v1's. The planner splits milestones, not the row; if the plan outgrows the cap it escalates as plans [#60] and [#133] did | ADR-0003 has its verdict; the E1-06 spec is approved; a box and a cylinder (`rumi-nurbs` faces) built as `rumi-brep` entities pass the topology, trim and tolerance checkers in `rumi-validate` in the local gate, and a broken fixture of each kind (an open loop, a flipped trim sense, a vertex outside its edge's tolerance) fails them; debug builds run the checkers after every mutating `rumi-brep` operation; `rumi-nurbs` evaluates within the E1-05 spec's budget (no per-call copy of the net) | done |
| P | [#834] | STEP reader (toward R5; `/roadmap next` 2026-10-16: the order as written, O done on PR [#786]; split 2026-10-16 from "STEP reader and OCCT oracle", Change log). After O: it builds its entities through `BrepBuilder::new(checker)` and relies on O's checkers. Accepts ADR-0004's oracle half (OCCT as a subprocess, the reference for `rumi-step`) at M1's verdict; v1 shipped on the Gmsh path with no `CadBackend`, so the plan edits the proposed ADR's Decision to drop the v1-backend claim and the user approves the edit with the plan (`agent_docs/adr/` is Core). First milestone, as plan [#774]'s M1 put the leftovers and the skeleton together: what plan [#774] left ([#799]: face-to-loop, shell and solid ownership and the trim's start vertex under `reversed` are enforced by nothing in `build()` or `Referential`, so a Brep read from STEP with a loop in two faces passes; each check with a unit test, the hardening the reader relies on. [#826]: `scripts/check.sh` runs debug only, so `brep_hook`'s release test is compiled out of every gate run; one `cargo test --release` line; `scripts/` is Core, listed in the plan as F, G, I and N did. [#832]: E1-06's TrimSense row names a clause `Referential` enforces; the plan lists the approved spec as Core, as O did for E1-05, and P's analytic surfaces edit it anyway), plus the skeleton, E3-07's `step_import` on `bar.step` compared with the bar's known face and edge counts and bbox: ADR-0004's verdict. The oracle's process is one decision bundled into the plan's approval, as N's and O's oracles were (an oracle's source is the user's): pythonocc in a new pinned micromamba env (ADR-0004 as written; `agent_docs/oracles/occt.md`, Core) or Gmsh's `occ` kernel in `tools/oracle-gmsh`, pinned at 4.15.2 and reading these files today, whose `importShapes`, `getEntities`, `getBoundingBox` and `getMass` give counts, bbox, area and volume, so one OCCT build serves the v1 mesh path and the oracle (proposed: Gmsh's; review 2026-10-16 finding 12); `heal` and `tessellate` wait for their consumers. Then E1-03 [ADR], aimed at the unknown: six of the seven `fixtures/step/*.step` are AP214 and the Cooke is AP242, while `ruststep` 0.4.0 ships AP201 and AP203 modules only, its `schemas/APs` holds AP214 EXPRESS but no AP242, and its "Parse ap214" issue is open (`10-solver-options.md`), so the taxonomy is what `espr` generates from the AP214 EXPRESS, what the fixtures need beyond it, and the size of an own Part 21 reader for the `rumi-brep` subset; the ADR decides depend, fork or own reader (pinned in `Cargo.toml` at its first item if it stays: a `[workspace.dependencies]` edit the user approves with the plan, CLAUDE.md Gotchas) and corrects `06-licenses.md`'s ruststep, foxtrot and truck rows from `10-solver-options.md` (E1-02's full audit waits for a row that ports from MFEM or fenris). Then E3-06 [SPEC] (`agent_docs/specs/E3-06-step-reader.md` from the template: the AP214 and AP242 subset the fixtures need → `rumi-brep`, an entity coverage table, an unsupported entity a typed error naming it, never a partial Brep; the analytic surfaces O left (plane, cylinder, cone, sphere, torus: as `rumi-nurbs` rational surfaces, as `cylinder_is_exact` builds one, or their own types; the spec decides and edits E1-06's Surface row); counts per solid, free curves reported separately and excluded from the equality (the Cooke's 40 `Curve N` sketch products, which the Gmsh path strips); face names and colours not read yet (E3-09 v2 goes with the consumer that switches); the user approves it on the issue, ADR-0012), E3-08's counts and bbox (for each fixture, `rumi-step`'s per-solid face and edge counts equal the oracle's and its bbox matches within a `rumi-core::tolerance` constant; area and volume need E3-05's mass properties, so they are the next row's). No consumer switches to `rumi-brep` in P: the Gmsh path stays v1's. The planner splits milestones, not the row; if the plan outgrows the cap it escalates as plans [#60] and [#133] did | ADR-0004 has its verdict and its Decision names what was tested; the E1-03 ADR is decided and the E3-06 spec approved; every `fixtures/step/*.step` reads into `rumi-brep` entities that pass `Check::BREP`, with per-solid face and edge counts equal to and bbox within tolerance of the oracle's, in the local gate; an unsupported entity is a typed error naming it; `brep_hook`'s release test runs in `scripts/check.sh` | done |
| Q | [#965] | B-rep queries (toward R5; `/roadmap next` 2026-10-18: the order as written, P done on PR [#850]; the row since the 2026-10-16 split). After P: its queries run on the `rumi-brep` entities `rumi-step` builds from every `fixtures/step/*.step`, and `rumi-step`'s `summarize` (today's bbox, `crates/rumi-step/src/summary.rs`) becomes their client. First milestone, the verified bugs plan [#834] left, as D, E, G, I, M, N, O and P took the previous plan's: [#866] (`mesh.py:189` calls a bare `gmsh.initialize()`, so every `mesh_step` run reads the user's `~/.gmshrc` and `~/.gmsh-options`: the reviewer's probe doubled `bar.step`'s bbox with `Geometry.OCCScaling = 2` in `HOME`; fails open, a silently wrong mesh; [#863] fixed `step_import.py` only; `mesh.py` is hashed into the run id, so the fix re-ids every mesh run, and no test pins one, checked 2026-10-18) and [#920] (`summarize`'s box is exact only when a quadric's frame X axis lies on a world axis: the reviewer's rotated `sphere.step` reads ±9.99937 against ±10, 630 times `ORACLE_BBOX`; every fixture's frame has X = (1,0,0), so no test fails today). [#920] is E3-05's bbox, so the bbox item carries it with [#915] (a uniform 192-grid, not E3-06's knot grid, and `orient3d` on lifted points, not the spec's `orient2d`: a public knot accessor on `rumi-nurbs::Surface`, or the spec says so), [#921] (37k samples per curved face, 4.4 s on the triplet in debug) and [#922] (unwrapped pcurves leave the periodic domain, so a grid sample can miss part of a face), and [#887] with it (`summarize(model, free_curves)` makes its caller parse the file twice; E3-06 has `StepModel::summary`). Plus the Core corrections the plan lists, as P listed [#832] and ADR-0004 (the user approves them with the plan): [#910] (E3-06's `Unsupported` row omits the unreached solid, `MAPPED_ITEM` and nested NAUO cases `read` refuses) with [#883]'s spec items no code owns yet (`StepModel::{free_curves, file_uncertainty, length_unit}` and `summary`: implemented here or struck from the spec), and [#858] (ADR-0016:24 still names pythonocc as the CAD oracle; ADR-0004 accepted Gmsh's `occ` kernel on [#837]: one correcting line, superseding nothing). Then E3-05 [SPEC] (`agent_docs/specs/E3-05-brep-queries.md` from the template: bbox (the knot grid, and the analytic axis extremes [#920] needs), point-on-face, closest point by Newton on the surface (`rumi-nurbs` inversion, as `pcurve::fit` uses it), face normal, edge tangent, mass properties (area, volume, centroid) by the divergence theorem over the trimmed faces, with the quadrature named and its tolerances in `rumi-core::tolerance`; the user approves it on the issue, ADR-0012), E3-08's area and volume (`step_import` records per-solid area and volume, `getMass` on dimensions 2 and 3, as a new field of `fixtures/step/*.oracle.json`, the seven re-recorded, existing fields unchanged; `agent_docs/oracles/` is Core, listed in the plan; then for each fixture `rumi-step`'s per-solid area and volume match the oracle's within `rumi-core::tolerance` constants; the Cooke's B-spline faces are the hard case), E3-11's mass properties [HUMAN] (Onshape volume, area and centroid per fixture in `fixtures/<name>.props.toml`, `agent_docs/oracles/onshape-manual.md` step 4; the planner says what and when; its tessellation goldens are "Surface mesher"'s). No consumer switches to `rumi-brep` in Q: the Gmsh path stays v1's. Size: P ran 66 items against 16 planned, mostly review and CR fixes (PR [#850]), so the planner budgets for that shape; the planner splits milestones, not the row; if the plan outgrows the cap it escalates as plans [#60] and [#133] did | The E3-05 spec is approved; area, volume and centroid of every `fixtures/step/*.step` match OCCT (through Gmsh's `occ` kernel) and Onshape within `rumi-core::tolerance` constants in the local gate; `summarize`'s bbox is exact on a rotated-frame quadric, in one parse; `mesh_step` ignores the user's Gmsh option files, with a test as `step_import_isolation.rs`; the E3-06 amendment and ADR-0016's line are approved with the plan | done 2026-10-24 |
| R | [#1036] | Toolchain pin (R4, the gate; `/roadmap next` 2026-10-24, headless on MacMini2: Q is open on another Mac (plan [#965], claim `Q`), no row as written is independent of it ("Surface mesher" consumes E3-05's queries and adds `rumi-core::tolerance` constants, Core, which Q edits; "Volume mesher" is after it), and the backlog's one verified bug touches nothing plan [#965] lists, so it is its own row, beside Q). [#1027] (the user, 2026-10-24): rustc 1.99.1 (stable since 2026-10-13) adds `clippy::chunks_exact_to_as_chunks`, so `scripts/check.sh` (`-D warnings`) is red at `crates/rumi-fem/src/elastic.rs:291` on any machine that updates and green on one that has not (the minis run 1.94.1), and the user pushed `073323d` with a plain `git push` to get past it: the gate's verdict depends on which machine runs it. One milestone, no Core: first `rust-toolchain.toml` at the repo root pinning one stable release with the `clippy` and `rustfmt` components (proposed: 1.99.1, the newest a machine of the user's runs; rustup 1.29 on the minis installs a named release on the first `cargo` call), then every clippy hit on that release listed (`cargo clippy --workspace --all-targets --keep-going -- -D warnings`: the issue's log shows one error, after which cargo starts no new job, so `rumi-thermal` and `rumi-structural`, which depend on `rumi-fem`, were never linted on 1.99.1, review 2026-10-24 finding 4) and each fixed in place (`elastic.rs:291` to `as_chunks::<3>()`, stable since 1.88, the workspace `rust-version`; the existing tests cover them), so the laptop, the minis and the director run the same lints and a toolchain bump is a deliberate change that fixes new lints in its own PR. Unchanged: `CLAUDE.md` ("stable Rust" stays true and the file documents itself; review finding 2), `rust-version = "1.88"` in `Cargo.toml` (the MSRV phos-core builds against), `ci.yml` (CI is off; rustup ranks `rust-toolchain.toml` above the default `dtolnay/rust-toolchain@stable` sets) and `scripts/` (`cargo` reads the file through rustup; no script names a toolchain). The same `elastic.rs` hunk on Q's branch, which is where the laptop saw the red gate and which catches up with `main` only at plan end, is a CR on plan [#965] (its orchestrator's or the user's); the identical hunk merges cleanly (finding 9). Absorbs nothing: no backlog issue names `rumi-fem` or the toolchain | `rustc --version` and `cargo clippy --version` in the clone name the pinned release and the full `scripts/check.sh` is green, on the Mac that runs the plan and on the laptop, whose output the user posts on the PR at the demo [HUMAN]; `elastic.rs` is on `as_chunks` and the laptop's red run on [#1027] is green | done 2026-10-24 |
| S | [#1066] | Immutable-test gate (R4, the gate; `/roadmap next` 2026-10-24, headless on MacMini2, a row beside Q, which is at its plan end on another Mac: Change log). [#1063] (review of PR [#1040], finding 2; shown at `48c2d5d`): `scripts/check-immutable.sh` flags only a removed assertion-macro line, a removed tolerance const and a removed literal `let`, so a diff that deleted the whole `#[test] fn displacement_is_one_triple_per_node_in_node_order`, whose one check is a helper call (`assert_field(...)`), exited 0 and went through the gate (CR [#1061], restored by [#1062]): the check ADR-0011 rests on passes the change it exists to refuse. One milestone, two items. The fix keys on test names, not diff lines: the set of `#[test]`-attributed `fn` names in the base tree against the same set at `HEAD` (`git grep -A1 '#\[test\]'` on each, no build; libtest's `--list` is the alternative if the plan accepts building the base tree), and any name that disappears fails the check unless the PR carries `tests-changed-approved`, so a rename is a labelled change. A removed-`#[test]`-line rule would not do: the script excuses a removed line when an identical one is added elsewhere ("each added line excuses one removed copy"), every `#[test]` line is identical, and `48c2d5d` added `per_node_groups_three_dofs_in_order` in the same diff (review 2026-10-24 finding 7); the awk lexer (`islit`, `letscan`) is not extended. Its test is a new `scripts/tests/check-immutable-*.test.sh` in `48c2d5d`'s shape, one test deleted and another added in the same diff (ADR-0011: no existing script test is edited). Then [#452] (a longer label name does not count as approval: a new case in the label test). S lists `scripts/check-immutable.sh`, so it raises OQ-12 at scoping, as its Discussion says; the default stands (patch only what fails open on a form the tree has; the lexer gaps wait, none has a form in `crates/`) unless the user picks ast-grep, and the gaps stay in Deferred with [#324], [#364] and [#362] (review findings 1–3). `scripts/` is Core: listed in the plan for the user's approval, as F, G, I and N listed it, the one decision the row asks of the user. Not in the row: [#1057] (its `tools/oracle-onshape` half is on Q's branch and its `tools/render` half needs pyvista, which `setup.sh` does not install: Deferred), `CLAUDE.md`, `rust-toolchain.toml` and every crate (the row shares no file and no Core path with plan [#965]) | On `48c2d5d`'s diff shape (one `#[test]` deleted, another added), `scripts/check-immutable.sh` exits non-zero naming the deleted test, and exits 0 when the PR carries `tests-changed-approved`; [#452]'s longer label name exits non-zero; `scripts/test-scripts.sh` and the full gate green | done 2026-10-24 |
| T | [#1077] | Surface mesher (toward R6; `/roadmap next` 2026-10-24, headless on MacMini2: the order as written, Q done on PR [#980], R on [#1040], S on [#1069], no plan open). After Q: the per-face mesher runs on E3-05's queries over the `rumi-brep` entities `rumi-step` builds from every `fixtures/step/*.step`. E4-05; the loop-orientation (winding) checker O cut (plan [#774] Non-goals: a curved loop's winding is a sampled area sum, not one `rumi-predicates` decision, and the mesher needs it in parameter space); E3-11's tessellation goldens, read through the Onshape API at a fixed chord and angle tolerance and hashed, as Q read the masses (PR [#980]: an agent with the keys and `tools/oracle-onshape`, so the [HUMAN] step is the keys; the planner verifies the tessellated-faces endpoint and its tolerance parameters against the Onshape docs before the spec names it); E3-10 [SPEC] (minimal healing: sew faces within tolerance, fix trim gaps, report what changed; E4-14's v2 half, after E3-04's tolerance model; its consumer is this mesher on real exports). First milestone, what plan [#965] left, as D, E, G, I, M, N, O, P and Q took the previous plan's: [#1058] (`crates/rumi-brep/src/mass.rs`: a trim loop crossing the closed domain end after one shift is `Failed`, not integrated; fails closed, no fixture has the form; the mesher walks the same loops in parameter space, so the loop walk and the mass integration share the fix or the fixture). Absorbs [#987] (the Cooke's bbox takes about 4 s on the knot grid × `orient3d` winding; the per-face loop needs the summary well under a second, its Deferred condition) and [#1057] (no gate runs `tools/oracle-onshape`'s or `tools/render`'s unittest suites; `scripts/test-scripts.sh` is Core: the goldens edit `tools/oracle-onshape`, so the row that edits it adds its tests to the gate; `tools/render`'s half needs pyvista, which `scripts/setup.sh` does not install, so it runs from a render venv or skips with exit 77, review 2026-10-24 finding 10). The `query.rs` leftovers ([#1003], [#1004], [#1005], [#1007], [#1012], [#1013], [#989]) ride with the plan if it lists `query.rs` or spec E3-05 (Deferred) Planned 2026-10-24 as plan [#1077] (headless): E3-10 and the gap-sewing exit moved to "B-rep healing", the row after it; "matched to OCCT" is OCCT's mass properties; [#987] stays deferred (its condition does not hold for a CDT mesher) | Watertight surface meshes of the fixtures, matched to OCCT's mass properties and Onshape's tessellation | done 2026-10-26 |
| U | [#1208] | B-rep healing (toward R5 and R6; `/roadmap next` 2026-10-27, headless on MacMini1: the order as written, T done on PR [#1096], no plan open; split from T on 2026-10-24 when plan [#1077] was scoped: T as written was two specs and about 30 items). After T: its consumer is `rumi-mesh-surf` on real exports, and its sew runs on E3-05's queries. First milestone, the verified bug plan [#1077] left, as D, E, G, I, M, N, O, P, Q and T took the previous plan's: [#1154] (`rumi_brep::query::closest_point` on the Cooke's solid 3, face 0 returns `distance` up to 4.7e-2 mm for points on edge 0's own 3D curve, 3.1e-2 mm at parameter 999/1000, while edges 1 and 2 give 4e-15: the edge candidate's nearest-sample search or its ranking misses; and an edge candidate's `distance` is to the edge point, not to the surface at the returned uv, so O3's node-on-face assertion in `crates/rumi-mesh-surf/tests/fixtures.rs` would not see a 1 µm gap; seen by [#1152]'s worker, outside its Files; the sew's closest point is the same query). That item lists `query.rs`, so the `query.rs` leftovers whose lines its fix rewrites ride with it ([#1005], [#1012], [#1013], [#989], [#1007], [#1003]; [#1004]'s `point_on_face` wording is a spec E3-05 edit, Core, listed in the plan as Q listed [#910]); the rest keep their Deferred rows. Then E3-10 [SPEC] (`agent_docs/specs/E3-10-brep-healing.md` from the template: sew faces within tolerance, fix trim gaps, report what changed; after ADR-0027's per-entity tolerances, which `build()` already widens to the gaps it finds and lists in `BrepBuilder::widened()` (E1-06 spec, Propagation); the user approves it on the issue, ADR-0012, with one decision bundled into that escalation: whether healing moves geometry (a vertex, a re-fitted pcurve) or only tolerances and the report, since a moved optical face changes the fields rumi exists to deliver). Its fixtures with a gap: the Cooke as exported (solid 3, edge 0 lies 1.25 µm off its face, past `BREP_DEFAULT` 1 µm, which T widened to `IMPORT_COOKE` 2 µm: CRs [#1153], [#1156]), the six `rumi-brep` test fixtures whose 3D edge curves are off their faces ([#1158]), and one scripted fixture built as `fixtures/step/cutters.py` builds its STEP, with a gap past the import ceiling, which `rumi-step` refuses today (`ToleranceAboveCeiling`, E3-06 spec) and reads after healing; no corpus model (E1-08 is "Volume mesher"'s). Conditional absorbs, in the files its items rewrite: [#1102] if the plan lists `crates/rumi-validate/src/brep/tolerance.rs`; [#1059] if `mass.rs` changes with behaviour; [#1122] and [#1178] if it lists spec E4-05 (Core); [#1127], [#1187] if `face.rs` changes with behaviour. Size: P, Q and T each ran about four times their planned items (PR [#1096]: 19 planned, 67 items, 37 CRs), so the planner budgets for that shape; the planner splits milestones, not the row; if the plan outgrows the cap it escalates as plans [#60] and [#133] did | The E3-10 spec is approved; `closest_point` returns a distance within `BREP_DEFAULT` for points on every Cooke edge's own curve, with the returned uv on the surface within the same tolerance, in the local gate; the scripted gap fixture, refused by `rumi-step` today, sews and reports what changed, then meshes watertight through `rumi-mesh-surf` with mass properties matching OCCT's within the E4-05 bounds; the Cooke's healed mesh still passes O3 and O4 | done 2026-10-29 |
| V | [#1220] | Delaunay core (toward R6, and R4's predicates; `/roadmap next` 2026-10-27, headless on MacMini2: U is open on another Mac (plan [#1208], claim `U`, blocked on the user's E3-10 spec approval, [#1218]); "Volume mesher" as written is not independent of it (E1-08's corpus edits `fixtures/README.md`, which its [#1212] lists; its sizing and quality thresholds are `rumi-core::tolerance` constants, Core, which its [#1213] edits; E4-07 and E4-10 consume `rumi-mesh-surf` and `rumi-brep`'s `closest_point`, which its [#1154] rewrites) and is several plans, so its first plan is split out, as N was from "B-rep core" and P from "STEP reader and OCCT oracle": the point-set half, which shares no file with plan [#1208]). After T (its input is a point set, not a B-rep; "Volume mesher" consumes its tetrahedralization). E2-06, its 3D part: `insphere` beside `orient3d` in `rumi-predicates`, and its perturbed form `insphere_sos` for Bowyer–Watson's degeneracies (Simulation of Simplicity, Edelsbrunner and Mücke 1990, which ADR-0007 names; `robust` ships only the plain sign, so the perturbed form is ported from geogram's `in_sphere_3d_SOS` (BSD-3-Clause, the header kept per ADR-0013, the licence verified in `06-licenses.md` first) or written from Devillers and Teillaud 2011, the planner's call; both in one Core approval of `rumi-predicates`' API, additive; `incircle` waits for its first consumer, E4-13: review 2026-10-27 finding 2), each with property suites on adversarial generators (uniform random, cospherical sets, coplanar and collinear sets, near-degenerate and extreme magnitudes) against OQ-11's exact reference (default `num-rational`, MIT OR Apache-2.0, already in `deny.toml`'s allow list; a new dev-dependency the user approves with the answer, in `Cargo.toml`'s `[workspace.dependencies]`, Core, where the unused `rug = "1"` line, LGPL-3.0+, goes with it); the planner raises OQ-11 before scoping E2-06 (Open questions). E4-06 \[SPEC\]: `rumi-mesh-tet` (ADR-0005's name; a new crate beside `rumi-mesh-surf`, added to `members`) builds the Delaunay tetrahedralization of a finite point set as a `rumi_mesh::VolumeMesh` (Tet4, one region, the convex hull as its one boundary tag): Bowyer–Watson with a walking point location and `insphere_sos` on cospherical sets (Cheng, Dey and Shewchuk 2012 the spec's source, `07-references.md`), every decision through `rumi-predicates`, no new `rumi-core::tolerance` constant (two input points within the existing `COINCIDENT`, an absolute 1e-6 mm, are refused, so the mesher is for mm-scale sets and the extreme-magnitude generators are the predicates' only), fewer than four points or an affinely dependent set (all coplanar) refused with typed errors, each refusal with a generator case (finding 10); the `rumi-validate` debug hook (ADR-0026) runs once per `tetrahedralize` call, as `rumi-mesh-surf`'s does, not per insertion (finding 9); the user approves the spec on its issue (ADR-0012). Its Delaunay check is a test helper in `rumi-mesh-tet` (promoted to `rumi-validate` as E4-02's Delaunay property when "Volume mesher"'s refinement needs it: finding 3): every input point is a node, every boundary facet has every point on its inner side by `orient3d` (the hull), and every interior facet is locally Delaunay, each of its two opposite vertices outside the other tet's circumsphere by `insphere`, one call per facet (the Delaunay lemma; the all-nodes form only as a cross-check on small sets: finding 8), after the existing checkers. Oracles: `property` those checks with the existing checkers (orientation, conformity, watertightness, manifoldness, Euler), since a mesh passing all of them is the Delaunay tetrahedralization of its input, and in general position the unique one; `reference` OQ-11's exact arithmetic for the predicates. Gmsh 4.15.2's `gmsh.algorithm.tetrahedralize` (the pinned venv; checked 2026-10-27: 200 uniform random points give 1056 tets and no Steiner point, but a 3×3×3 grid 67 tets, more than the 48 non-degenerate lattice tets its volume holds, so on a degenerate set its output has zero-volume tets and is no reference) is a manual cross-check of the tet set on uniform random sets, recorded in the plan: not a gated oracle, no oracle script, no change to `agent_docs/oracles/gmsh.md` (finding 1). Not here: E4-07–E4-12 and E1-08 ("Volume mesher": boundary recovery, refinement, slivers, Tet10, the corpus and scoreboard; proptest's shrinking stands in for E4-12's point-set half on this row), `incircle` (E4-13), a `Mesher` implementation, tool or MCP tool (no outcome needs one before boundary recovery), any sizing field. Sizing: E2-06's 3D part about 1 session (two predicates and their suites), E4-06 3 (Backlog), about 4 sessions planned as about ten items; rows of this shape ran four times their planned items (Facts for later rows), so the planner budgets about 40 rows, splits milestones, not the row, and past the cap escalates, as plans [#60] and [#133] did (finding 6) | `cargo test -p rumi-predicates` runs the `insphere` and `insphere_sos` property suites against OQ-11's reference, green; `rumi-mesh-tet` tetrahedralizes each adversarial generator's set (uniform random, a regular grid, points on a sphere, a cube's corners with its centre; a set with two points within `COINCIDENT`, fewer than four points or a coplanar set is refused with its typed error) into a `VolumeMesh` that passes `rumi-validate`'s checks and the row's Delaunay check (every input point a node, the hull by `orient3d`, every interior facet locally Delaunay); on uniform random sets the tet set equals Gmsh's `tetrahedralize` on the same points, recorded in the plan; the tets per minute on 10^5 uniform random points in release are measured and recorded in the plan (ADR-0005's first evidence; its verdict stays with "Volume mesher") | done 2026-10-29 |
| W |  | Boundary recovery (toward R6; `/roadmap next` 2026-10-29, headless on MacMini2: split from "Volume mesher" beside U, as V was; the weighing is the Change log's). After V and T: its input is the `SurfaceMesh` `rumi_mesh_surf::mesh` returns (closed, outward, one node set across faces: `Check::SURFACE`, spec E4-05), its output a `VolumeMesh` with one region whose `boundary` carries the surface's face tags; no B-rep in the API (`rumi-mesh-tet` keeps `rumi-mesh` as its data dependency; `rumi-step` and `rumi-mesh-surf` enter as dev-dependencies for the fixtures; `crates/rumi-mesh-tet/Cargo.toml` is not Core). E4-07 \[SPEC\]: `agent_docs/specs/E4-07-boundary-recovery.md` from the template (Si 2015, the paper only, TetGen is AGPL; Cheng, Dey and Shewchuk 2012 ch. 5; `07-references.md`): tetrahedralize the surface nodes, recover every surface edge and then every surface triangle by flips and Steiner points, carve the tets outside the recovered surface, map each boundary facet to its tag, and report what was inserted; the Steiner policy is the spec's one bundled decision: none on an `opt:` face (R6's exit criterion); on another tag's edge at its chord midpoint, not projected (projection is E4-10's; review 2026-10-29 finding 11), each point reported with its coordinates and tag; one solid at a time, so a later row can mirror a point onto the neighbouring solid (cross-solid conformity is "Volume mesher"'s: finding 10); the user approves the spec on its issue (ADR-0012). Every topological decision goes through `rumi-predicates` (a segment against a facet is `orient3d` signs; a new predicate, if the spec needs one, is one additive Core approval, as E2-06 was on V). No new `rumi-core::tolerance` constant: coincidence is `COINCIDENT`; a constant the spec cannot do without waits for plan [#1208]'s [#1213] to land (`tolerance.rs`, the one file the plans would share) and is then the planner's Core edit. Fixtures named, not globbed: `bar.step`, each `triplet.step` solid and each Cooke solid, read as `rumi-mesh-surf/tests/fixtures.rs` reads them (`IMPORT_COOKE` for the Cooke, `IMPORT_BOOLEAN` otherwise; `Params::default()`) in W's own test helper, because `gap.step` (plan [#1208]) is refused by `read` and plan [#1208] lists `rumi-mesh-surf/tests/*`. A planar face's coplanar nodes at the front of the node list are no refusal since [#1289]. Absorbs [#1290] (the `rumi-mesh-tet` README's Gmsh recipe and its two "not yet measured" lines, and an `11-quirks.md` entry). Leaves [#1254], [#1280] and [#1294] in Deferred. Sized as V (about ten items; the four-times budget: V ran 40 against 15) | The E4-07 spec is approved; `rumi-mesh-tet` tetrahedralizes the `rumi-mesh-surf` mesh of `bar.step`, each `triplet.step` solid and each Cooke solid into a `VolumeMesh` that passes `rumi-validate`'s checks, whose `boundary` holds every input triangle under its tag (a facet split by a Steiner point as the triangles whose union it is, each such point reported with its coordinates and tag), with no Steiner point on an `opt:` face and none at all on the bar, and no tet outside the surface (with conformity and orientation, the tets then fill the surface's volume: no OCCT comparison, which is T's), in the local gate | next |
| Y | [#1366] | Reader coverage (toward R5; `/roadmap next` 2026-10-29, headless on MacMini1: the user's `coverage` on [#1363], X's kill row fired at its premise check: 22 of 33 NIST MBE PMI files and 8 of 11 parts carry `TOROIDAL_SURFACE` or `RATIONAL_B_SPLINE_*`, both `Error::Unsupported` in `rumi-step`; a new row ahead of X, beside W, which is open on another Mac, as X was picked). After Q and U: the reader (`rumi_step::read`), `rumi-nurbs`'s rational evaluation (`src/curve.rs` and `src/surface.rs` take weights; the cylinder, cone and sphere patches of `src/analytic.rs` are rational already) and E3-08's comparison (`crates/rumi-step/tests/fixtures.rs`) exist; independent of W (no file in `rumi-mesh-tet`, not spec E4-07). A row that extends the reader by the two classes X measured and nothing else: ellipses, surfaces of revolution and extrusion, offsets, `BREP_WITH_VOIDS` stay `Unsupported` (spec E3-06, Out of scope). The torus in its fillet form, the one [#1363] names as the common one: a face closed in `u` only (the angle about the axis) whose tube angle `v` does not wrap; a face closed in `v` too (the full torus), or one whose `v` range crosses the branch cut, stays a typed `Unsupported`, so [#955] stays in Deferred (its hint is the B-spline closed-in-`u` path's, which a torus face never reaches: review 2026-10-29 finding 6). E3-06 amendment \[SPEC\] (Core: the coverage table's two rows move from `Unsupported` to their mapping, the torus row naming the wrapping cases it refuses; the Out of scope line loses the two classes; the user approves it on its issue, ADR-0012). `rumi-nurbs`: a `torus_patch` beside `sphere_patch` (Piegl and Tiller A8.1: the sphere's meridian arc moved out by the major radius, one helper for both; `u` about the axis, `v` around the tube, as ISO 10303-42 parameterises `TOROIDAL_SURFACE`; tested as `sphere_patch` is, sampled points on the implicit form `(sqrt(x² + y²) − R)² + z² = r²`: finding 7). `rumi-step`: the `RATIONAL_B_SPLINE_SURFACE` and `RATIONAL_B_SPLINE_CURVE` complex instances read into `Surface::new` and `Curve3D::new` with their weights (`geometry.rs`'s `bspline_surface` and its curve sibling; a weight list whose shape differs from the control net is `BadParameter`); `TOROIDAL_SURFACE` as a `Shape::Torus` arm of the quadric path (`geometry.rs`'s `coords`, `v_scale` and `patch`; `topology.rs`'s `classify` for its circles and a `v` range for the tube angle, which `periodic_surface` takes from the sample coords today, seam in `u` only: finding 6); each with a unit test on a hand-written entity, as the refusals are tested today; `rational_bspline_is_unsupported` changes its expected value (ADR-0011: the user's `tests-changed-approved` label, named in the plan), `toroidal_surface_is_unsupported` stands (`face_plane` still refuses every non-plane: finding 2). Fixtures scripted as `sphere.py` is (`fixtures/step/<stem>.py`, Gmsh's `occ` kernel, the timestamp pinned, no `tools/oracle-*` change): a cylinder with a filleted rim (OCC's `fillet`, torus faces closed in `u` only) and a surface built by `addBSplineSurface` with weights, which Gmsh writes as the `RATIONAL_B_SPLINE_SURFACE` complex instance (the planner verifies the written entities before a fixture is committed; a fixture Gmsh cannot write is a kill signal, not a hand-edited file); each with its `.oracle.json` and `.mass.json` from `step_import` as `gap`'s were and no `.props.json` (`gap` has none; a later row asks the user for the Onshape part if OCCT needs a tie-breaker: finding 3), read by `fixtures.rs` with E3-08's counts, bbox, area and volume at the named constants: `MASS_OCCT_REL` for the torus, an analytic patch as `sphere` is, `MASS_OCCT_BSPLINE_REL` for the rational surface, whose pcurves are fitted (finding 8). The row ends at its fixtures: reading the 33 NIST files is X's re-plan's first ground-truth step (finding 5), and whether the mesher takes a torus face is "Volume mesher"'s (finding 4). Leaves [#1353], [#932], [#884], [#882], [#875] in Deferred (X's scoreboard, review 2026-10-29 finding 2). Sized as V and W (about ten items; the four-times budget) | The E3-06 amendment is approved; `rumi_step::read` reads the two fixtures (filleted rim, rational surface) into a `rumi-brep` that passes `rumi-validate`'s checks and matches `step_import`'s face and edge counts, bbox, area and volume within `MASS_OCCT_REL` (torus) and `MASS_OCCT_BSPLINE_REL` (rational) in the local gate; the hand-written `TOROIDAL_SURFACE` and rational entities read in unit tests, and a full torus is refused with a typed error | done 2026-10-30 |
| X | [#1449] | Corpus (toward R5: the E3 exit's "90% of the corpus", ADR-0003's verification line; `/roadmap next` 2026-10-29, headless on MacMini1: split from "Volume mesher" beside W, which is open on another Mac, as V and W were; the weighing is the Change log's; `/roadmap next` 2026-10-30, headless on MacMini1: back to `next` by the user's `coverage` on [#1363], Y done on PR [#1379], W still open on another Mac; re-planned under a new plan issue from plan [#1359]'s Ground truth on `plan/1359-corpus`, whose premise check is done: its first ground-truth step reads the 33 NIST files with Y's reader before anything is built, and the plan expects reversed face loops in real exports, counted per model by `StepSolid::reversed_loops` ([#1396]; PR [#1379], For the roadmap)). After Q and Y: its reader and oracle exist (`rumi_step::read`, `rumi_mesh_gmsh::step_import`, E3-08's counts, bbox, area and volume on the eight fixtures); independent of W (no file in `rumi-mesh-tet`, not spec E4-07). A row that measures, not one that extends the reader: a model `rumi-step` refuses is a count by `Error` variant and entity, and reader coverage is the next row, picked from those counts (review 2026-10-29 finding 3). First, before anything is built, a cheap check of the premise (finding 7): on a few dozen candidate files, the share that carry `TOROIDAL_SURFACE` or a rational B-spline; over 10% fails the 90% before a script exists, and the kill row asks then (fired 2026-10-29 at the planner's ground truth, 22 of 33 NIST files: Facts; answered `coverage` on [#1363], Y read both classes, so the re-plan's first step is the same count with `rumi_step::read` on the 33 files, by `Error` variant and entity: [#1404]'s partial-turn concave torus and the refusals [#875], [#882], [#884], [#932], [#955], [#988], [#1353] enter the plan only if that count reaches them). E0-05 [ADR] (the tag is the Backlog's; the decision is the source and the tiers, the user's): a committed tier under 5 MB, multi-CAD and unrestricted, in `fixtures/step/` with `step_import` records like the eight fixtures and run by `scripts/check.sh` (candidate: NIST's MBE PMI test cases, STEP from CATIA, NX, Inventor, Creo and SolidWorks, "can be used without any restrictions"; sizes and terms verified by the planner: findings 8, 10, 11), and a fetched tier for E1-08's 200 models (ABC: per-model Onshape public-document terms, `06-licenses.md`, one exporter, downloaded by chunk of thousands of models, gigabytes each, an md5 per chunk published; or Onshape public documents through `tools/oracle-onshape`, as Q and T read their goldens), verified by checksum into a gitignored directory, never redistributed and never in the default gate (by hand or under a named flag); the manifest's name (`fixtures/corpus.toml` in `agent_docs/testing/README.md`, `corpus.yml` in E1-08) and the fetch tool are the ADR's (a Python package for verified fetch-and-cache is a new dependency, the user's). The fetch item rewrites `agent_docs/testing/README.md`'s corpus lines (nightly and CI smoke runs: CI is off; finding 1). E1-08: the selection and fetch script (size-bounded, one checksum per model, no fetched model committed; it refuses every unknown argument, Facts), recording `step_import`'s JSON beside each model as `<stem>.oracle.json` and `<stem>.mass.json` are recorded for the fixtures. E3-08's corpus half, R5's verdict: the scoreboard is `crates/rumi-step/tests/fixtures.rs`'s comparison helpers made generic over the directory (finding 9), one summary JSON by `serde_json` (not `rumi-jobs`: a test measurement is no tool result, ADR-0010; `rumi-step` gains no dependency, so `Cargo.lock` does not change: finding 4), counting per model: `step_import` refused (listed apart, outside the denominator: finding 6); read by `rumi_step::read` and matching OCCT's face and edge counts, bbox, area and volume within E3-08's tolerances; or refused, by `Error` variant and the entity it names; each total also per originating system, from the STEP header's `FILE_NAME` (finding 10); the totals written to Facts as measured (no fake numbers). The `rumi-step` hardening that waits on a fixture ([#875], [#882], [#884], [#988], [#932], [#955], [#1353]) stays in Deferred and enters X's plan only when the scoreboard reports a model that reaches it (finding 2). E4-11, the mesher's scoreboard, stays on "Volume mesher". Sized as V and W (about ten items; the four-times budget) | The premise check is recorded; the ADR is accepted with its source and tiers; the committed tier reads and matches OCCT in `scripts/check.sh`; the manifest names the fetched models with their checksums and licence, and the script downloads and verifies them into the gitignored directory with `step_import`'s record beside each; the scoreboard's totals (OCCT refused; read and matched; refused by variant; per originating system) stand in Facts with the date, machine and Gmsh version; at 90% of the models OCCT reads, R5's E3 exit is met, below it the kill row has asked | done 2026-11-02 |
| Volume mesher |  | R6: E4-08–E4-12; after W, whose recovered meshes it refines, and X, whose corpus E4-11's scoreboard runs on (E1-08 moved to X on 2026-10-29; E4-07 moved to W on 2026-10-29; E2-06's `insphere` and E4-06 to V on 2026-10-27, Change log; E4-02's Delaunay checker, from F with E2-06 (review 2026-10-06: v1 calls neither), enters `rumi-validate` here from V's test helper, when refinement needs it); its Gmsh comparison (R6's `reference`) reads `mesh_step`'s meshes by quality and volume, never tet sets ([#1290]); cross-solid conformity at the assembly's interfaces (W recovers one solid at a time and reports its Steiner points with coordinates and tag; the Gmsh path gets it from `fragment`, Facts; review 2026-10-29 finding 10); Gmsh stays as fallback | E4 exit criterion; ADR-0005 verdict | later |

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
| B / R2 | ADR-0016 finds against in-house solvers | pivot, cut, or continue? |
| B / R2 | MMS order still below threshold after a finer mesh is added by CR | pivot, cut, or continue? |
| P / R5 | E1-03's ADR finds no path that reads the seven fixtures within the row: `ruststep` as shipped (AP201 and AP203 only), `espr` over its AP214 EXPRESS, and an own Part 21 reader for the `rumi-brep` subset each put E3-06 past the plan cap (the row is P since 2026-10-16; the earlier signal, ">20% entity gaps in `ruststep` on AP242", was struck that day: certain to fire, `ruststep` has no AP242 schema, review 2026-10-16 finding 8) | an own Part 21 reader as its own row, keep Gmsh's import for v2's STEP path, or continue? |
| W / R6 | After one CR on the Steiner policy or the recovery order, a surface triangle of `triplet.step` or a Cooke solid stays unrecovered under the policy (no Steiner point on an `opt:` face) (the row is W since 2026-10-29; the signal was "Volume mesher"'s since approval, as "E4-07 boundary recovery fails to recover every face of the bar and lens-assembly fixtures without Steiner points on optical faces": `04-meshing.md`, not every polyhedron tetrahedralizes without Steiner points, Schönhardt; a Steiner point on an `opt:` face or on the bar is a bug against the row's exit criterion, not a signal: review 2026-10-29 finding 9) | Steiner points on optical faces, snapped to the surface and reported (the optical face mesh changes, so phos-core's `opt:` nodes with it, ADR-0023); a conforming Delaunay (Steiner points wherever recovery needs them); keep `rumi-mesh-gmsh` as the volume mesher (ADR-0005's no-go); or continue? |
| X / R5 | The premise check finds over 10% of the candidate models carrying an `Unsupported` entity class (torus, rational B-spline), or the first full scoreboard run reads and matches fewer than 90% of the models `step_import` reads (no CR first: findings 5 and 7); or no source passes the licence and size check within the ADR's item (the row is X since 2026-10-29; the signal was R5's own "90% of the corpus" with no row to fire it). The premise half fired 2026-10-29 at the planner's ground truth (22 of 33 NIST MBE PMI files, 8 of 11 parts; [#1363]): the user answered `coverage`, row Y read both classes (PR [#1379], 2026-10-30), and the scoreboard and source halves stand for the re-plan | a reader-coverage row per missing entity class (from the refusal counts), lower R5's bar to the measured rate (the outcome's exit is the user's), or continue? For the source: the committed tier alone, Onshape public documents through the API, or cut the corpus to the fixtures? |
| Y / R5 | A torus or rational B-spline fixture's area or volume misses `step_import`'s beyond its constant (`MASS_OCCT_REL` for the torus, `MASS_OCCT_BSPLINE_REL` for the rational surface) after one CR on the patch or the weights (the sphere and cylinder patches pass at `MASS_OCCT_REL` today, so the quadrature is not the first suspect); or the filleted rim's torus faces do not read after one CR on the quadric path's `v` range; or Gmsh's `occ` kernel writes no `RATIONAL_B_SPLINE_SURFACE` for `addBSplineSurface` with weights, so the class has no scripted fixture (the row is Y since 2026-10-29) | take a NIST geometry-only file as the fixture ahead of X's ADR (its terms allow it: "can be used without any restrictions"), leave the class `Unsupported` and lower R5's bar, or continue? |
| all rows / R3 | paired rumi + phos-core (or phos) PRs needed on more than one row (OQ-9) | reopen OQ-9 (merge the repos), or continue? |
| G / R3 | E1-07 (the Onshape STEP) has not landed when the row before "Lens assembly" ends (fired at E's end, 2026-10-06: Harness next, [#251]; fired at F's end, 2026-10-09: Lens assembly next, [#335]). Cleared 2026-10-09: the STEP landed in commit 0409431 | wait for the export, or pick a row (Bending accuracy without its lens-assembly cross-check, Agents)? |
| J / R3 | Superseded 2026-10-11 by H (the user replaced the `wait` on [#380]; history in the Change log); the row is J since 2026-10-11 | none |
| CAD healing prototype / R3 | Did not fire: ADR-0022 picked the scripted fixture at H's end (2026-10-11), so the row is I, "Triplet fixture"; the healing row has its own signal below | none |
| I / R3 | A planar-seat triplet does not bond all three lenses through `fragment` by the end of its fixture milestone. Did not fire: all three lenses bond on `triplet.step` (PR [#434], O1, 2026-10-11) | cut the run to the lenses that bond, or continue? Tied contact stays with the healing decision |
| M / R3 | The interference cut changes an optical face's area beyond tolerance or loses a shared face at its first milestone (the healing milestone; the row is M since 2026-10-13). Fired 2026-10-14 at M1's demo: the healed mesh failed conformity on 264 seam nodes ([#669]) and the user answered no-go on [#685] with continue as CR [#686] (every run fragments at an import boolean tolerance, 1 µm, adjustable per request; the node merge on every run); go on the re-demo [#722], ADR-0025 accepted. Lens 2 stays dropped ([#696]) | trim the optical face, tied contact (supersedes ADR-0019), or cut? |
| N / R5 | The `use` closure of the set the E1-05 spec moves reaches a phos-core module outside `geometry/{nurbs,b_spline}`, `bvh`, `error` and `sample`, or needs a type that carries an optical quantity (index, wavelength: ADR-0014, rumi knows no optics) | move a reduced set (curves only, OQ-1's smaller default), port or depend on truck-geometry's nurbs module instead, or continue? |
| O / R5 | ADR-0003's premise fails at M1 (the row is O since 2026-10-15): the box or the cylinder cannot be represented with the E1-06 entity set as ported (an entity or field outside ON_Brep's model is needed, or a `rumi-nurbs` surface cannot carry a trim's pcurve over its knot range), or the Euler–Poincaré and loop-closure checks do not pass on the skeleton's box | port truck's topology model instead, reduce E1-06's entity set (no shells or solids), or continue? |
| Q / R5 | E3-08's area or volume on a fixture with B-spline faces (the Cooke) still misses the oracle's beyond its `rumi-core::tolerance` constant after the plan has refined the quadrature once by CR, or needs E3-07's `tessellate` to get there (the row is Q since 2026-10-18). Fired 2026-10-18 at M3's mass item ([#977]): a Cooke lens centroid missed `MASS_OCCT_BSPLINE_REL` 1e-4 by 5.0e-3 and the quadrature was not the cause (8 and 16 extra Gauss points agree to 1e-9), so no refinement would reach it; the user answered widen on [#1019] (CR [#1018] accepted: 1e-2, with E3-05's loop-orientation erratum, recorded by [#1029] in the spec and ADR-0029 on the plan branch) | compare mass properties on the analytic fixtures only and leave the Cooke's to "Surface mesher" (tessellate and sum), widen the constant (a tolerance change is the user's), or continue? |
| S / R4 | The name-set check flags a moved test on a PR with no deleted test more than once across the plan's own branch and the open plan PRs it is run against (a false positive per PR: the check is noise and will be labelled around; a rename is a hit by the row's Scope, reworded 2026-10-24 as PR [#1069] asked) (the row is S since 2026-10-24). Measured at S's demo 2026-10-24: 0 on its branch and PR [#980]; did not fire | require the label on every rename, key on test bodies instead of names, or continue? |
| T / R6 | Per-face meshes of a fixture cannot be made watertight across shared edges after the plan has snapped to shared edge samples once by CR (Risks: edge-first meshing), or a trimmed B-spline face of the Cooke does not triangulate in parameter space without a Steiner point on a trim boundary (the row is T since 2026-10-24) | mesh edges first (one sample set per edge, faces conform to it), take Gmsh's `tessellate` (E3-07) as v2's surface mesh and keep the row to the checkers, or continue? |
| U / R5 | Healing moves a Cooke optical face's area, volume or centroid beyond `MASS_OCCT_BSPLINE_REL`, or the healed Cooke fails O3's watertight test, after the plan has limited the sew to tolerances once by CR; or no scripted gap that `rumi-step` refuses today (`ToleranceAboveCeiling`) can be built within the fixture milestone, so healing has nothing to heal beyond ADR-0027's widening (the row is U since 2026-10-27) | report-only healing (widen and report, no geometry change), wait for the corpus (E1-08) as its fixture, or continue? |
| V / R6 | After one CR on the degeneracy scheme or the point location, `rumi-mesh-tet` still yields a mesh that fails the row's Delaunay check or a `rumi-validate` check on a generated set (a regular grid, cospherical points, a cube's corners with its centre) (the row is V since 2026-10-27; the tets-per-minute measurement is ADR-0005's evidence, not a kill signal, and an `insphere` mismatch with OQ-11's reference is a work item's bug: review 2026-10-27 finding 5) | a different degeneracy scheme (Devillers and Teillaud's lower-dimensional orientation tests instead of Simulation of Simplicity), keep `rumi-mesh-gmsh` as the volume mesher (ADR-0005's no-go on the tet mesher), or continue? |
| R / R4 | With the pin merged, `rustc --version` in the clone differs from the pinned release on any of the three machines (the laptop, MacMini1, MacMini2): its `cargo` is not rustup's (a Homebrew Rust), or rustup could not fetch the release there, so its gate still runs its own stable | require rustup in `CLAUDE.md`'s Setup line (the operator installs it; Core), pin the oldest stable the machines share with the lints fixed only, or continue? |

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
| E1-08 | Corpus: ABC subset selection script (200 models, size-bounded, licence-checked), checksums, download in `corpus.yml`. On row X since 2026-10-29 (from "Volume mesher"; the manifest's name is E0-05's ADR's) |  | E0-05 | 1 |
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
| E3-06 | `rumi-step` reader: AP203/214/242 subset → `rumi-brep`; entity coverage table; unsupported → typed error; the analytic surface types O left (plan [#774] Non-goals). On row P since 2026-10-16; the torus and rational B-splines on row Y since 2026-10-29 | [SPEC] | E1-03, E3-03 | 3 |
| E3-07 | `step_import` client in `rumi-mesh-gmsh` (Gmsh's `occ` kernel, ADR-0004; done on row P, 2026-10-16); `heal` and `tessellate` wait for their consumers; timeouts; version pin | [ORACLE] | E0 | 1.5 |
| E3-08 | Oracle tests: for each fixture and corpus model, compare `rumi-step` vs OCCT on face count, edge count, bbox, area, volume (tolerances in registry). Counts (per solid, free curves excluded) and bbox on row P since 2026-10-16; area and volume on row Q since 2026-10-18 (they need E3-05's mass properties, and `step_import` to record them); the corpus half (the scoreboard, R5's 90%) on row X since 2026-10-29 | [ORACLE] | E3-06, E3-07 | 1 |
| E3-09 | Face tagging. v1 on the Gmsh path (done, plan [#60]): solid names from `getEntityName` after fragmenting; face names from a human-editable map `<stem>.faces.json`, a point per face, since STEP face labels never reach Gmsh (spike [#62]: `Geometry.OCCImportLabels` gives no `$PhysicalNames`); both written to `names.json`. v2 from STEP names and colours plus a geometric fallback, after E3-06 |  | E4-04 (v1), E3-06 (v2) | 1 |
| E3-10 | Minimal healing: sew faces within tolerance, fix trim gaps, report what changed. On "Surface mesher" since 2026-10-16 (its consumer; E4-14 names it v2's healing); on "B-rep healing" since 2026-10-24 (split from T, plan [#1077]) | [SPEC] | E3-04 | 2 |
| E3-11 | Manual Onshape oracle procedure: human exports tessellation at fixed chord/angle tolerance for fixtures; stored as golden reference with ADR-guarded hashes. Since 2026-10-16: the mass properties (`props.toml`) on row Q (2026-10-18), through E3-05; the tessellation goldens on "Surface mesher" | [HUMAN] | E1-07 | 0.5 |

#### E4 — Meshing (G4: tet mesh of sample assembly with min dihedral > 15°, all optical faces tagged, passes all checkers)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E4-01 | `rumi-mesh` types: `SurfaceMesh`, `VolumeMesh`, tags, sizing field trait, IO (legacy VTK, MSH 4.1; XML or OBJ only when a consumer needs one, via `vtkio`) | [SPEC] | E2 | 1.5 |
| E4-02 | `rumi-validate` mesh checkers: conformity, orientation, manifoldness, watertightness, Euler, Delaunay property (a `rumi-mesh-tet` test helper on V since 2026-10-27, promoted here when "Volume mesher" needs it; the rest done, row F), quality histograms |  | E4-01 | 1.5 |
| E4-03 | `inspect_mesh` tool: text report (worst 10 elements, histograms, components) ; quality fields (dihedral, aspect) as VTK cell data that `tools/render/render.py` draws. On "Agents" since 2026-10-06 (E8-02's `inspect`) |  | E4-02 | 1.5 |
| E4-04 | `rumi-mesh-gmsh` subprocess fallback behind `Mesher`; temporary; documented GPL isolation |  | E4-01 | 1 |
| E4-05 | `rumi-mesh-surf` v1: per-face parametric-space CDT (Ruppert via `spade` (`ConstrainedDelaunayTriangulation::refine`)), curvature sizing, trim boundaries sampled to chord tolerance, edge matching across faces → watertight | [SPEC] [ORACLE] | E3-05, E4-02 | 3 |
| E4-06 | 3D Delaunay core: Bowyer-Watson with `rumi-predicates`, point location, symbolic perturbation for degeneracies; property tests on adversarial generators. On V since 2026-10-27 (`rumi-mesh-tet`, ADR-0005) | [SPEC] | E2-06, E4-02 | 3 |
| E4-07 | Boundary recovery (Si 2015): constrained facets/segments, Steiner insertion policy, recovery report. On W since 2026-10-29 (`rumi-mesh-tet`, on T's surface meshes) | [SPEC] | E4-06 | 3 |
| E4-08 | Delaunay refinement with sizing field (Shewchuk 1998 / CDS ch. 8); termination guarantees documented | [SPEC] | E4-07 | 2 |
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
| [#1404] | a fixture with a seamless partial-turn concave torus face (Y's boss fillet is seamed, so none scripted), or X's re-plan's first count reports a NIST part that reaches it (PR [#1379], For the roadmap), or the next item editing `topology.rs`'s `set_tube_cut` (a typed refusal today, not a wrong read) | 2026-10-30 |
| [#1435] | nit: the next amendment of spec E3-06 (Core: one tense, "did not cover"; X's re-plan amends it only if the count needs a new row) | 2026-10-30 |
| [#1340] | the next item editing `crates/rumi-mesh-tet/src/recover.rs` with a mesh that shows the cost (raised by W's M1 review as backlog for [#1319]; plan [#1310] names it and does not absorb it; W's orchestrator takes it first if an item rewrites the scans; else [#1254]'s row, a row that needs `tetrahedralize` faster) | 2026-10-29 |
| [#1341] | nit: the next item editing `crates/rumi-mesh-tet/src/recover.rs` with behaviour (raised by W's M1 review as backlog for [#1319]; plan [#1310] names it and does not absorb it; W's orchestrator takes it first if an item touches the blocks) | 2026-10-29 |
| [#1242] | the next plan listing spec E3-10 (Core: its Outputs and Algorithm disagree on when a vertex moves; plan [#1208], which raised it for its M3, closed with the spec as written) | 2026-10-29 |
| [#1355] | as \[#1242\]: spec E3-10's Test plan still promises the Cooke's `Widened` edge and exact curve equality; the same Core edit | 2026-10-29 |
| [#1354] | nit: the next item editing the heal centroid rule in `rumi-step`'s `read_healed` or `rumi-brep`'s `heal` with behaviour (one rule, two copies today) | 2026-10-29 |
| [#1356] | the next item editing `read_healed`, or a fixture whose widening survives the `LINE` pre-pass (`HealReport::widened` may always be empty on the STEP path; X's corpus may supply one) | 2026-10-29 |
| [#1357] | nit: the next item editing `topology.rs`'s read pass with a new test (strengthening the [#1351] test is an ADR-0011 change with the label) | 2026-10-29 |
| [#1294] | the next plan listing `rumi-core::tolerance` with `crates/rumi-mesh-tet/src/lib.rs` (the 1e9 mm coordinate bound is a new Core constant; W lists neither, and its spec E4-07 defers the assertion to this issue); a NaN ends in a panic, not a wrong mesh | 2026-10-29 |
| [#1280] | nit: the next plan listing `crates/rumi-mesh-tet/src/triangulation.rs` with the user's `tests-changed-approved` label (its fix edits a committed assertion, ADR-0011); W's planner asks for it if W rewrites `insert` | 2026-10-29 |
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
| [#988] | the next item editing `FreeCurveSet::curves`, or a fixture with a mixed `GEOMETRIC_CURVE_SET`; count all or `Unsupported` is an E3-06 amendment; or X's scoreboard reports a model that reaches it (review 2026-10-29 finding 2) | 2026-10-24 |
| [#987] | a row that needs `bbox` well under a second on the Cooke (the CDT mesher classifies without it, plan [#1077] Non-goals; the volume mesher's sizing or point location, if it reads `bbox` per face) | 2026-10-24 |
| [#955] | a fixture closed in both directions (Y reads the fillet torus only, closed in `u`, and a torus face never reaches `closed_seam_trims`: review 2026-10-29 finding 6), or the next item editing `closed_seam_trims`; or X's scoreboard reports a model that reaches it | 2026-10-18 |
| [#954] | nit: the next item editing `synthesise_seam` or `synthesise_closed_seam` | 2026-10-18 |
| [#933] | nit: the next item editing one of its four sites (`geometry.rs:429`, `topology.rs:720`, `:1131`, `pcurve.rs:39`) | 2026-10-18 |
| [#932] | a fixture with a seamless full-turn bound of several arcs, or the next item editing `topology.rs`'s seamless check (`:904`); or X's scoreboard reports a model that reaches it (review 2026-10-29 finding 2) | 2026-10-18 |
| [#902] | the next item editing `topology.rs`'s unreached-solid check; one of the three cases [#910]'s amendment (in Q) names | 2026-10-18 |
| [#886] | the next item editing `pcurve.rs:35` or `topology.rs`'s inversion error mapping | 2026-10-18 |
| [#885] | the next item editing `topology.rs`'s `face()` (surface sharing) or `pcurve.rs`'s `GUESS_GRID`; the spec deviation is amended or kept with [#910]'s E3-06 amendment (in Q) | 2026-10-18 |
| [#884] | a fixture with many placed occurrences (the fixtures have at most 4, so the cost does not show), or the next item editing `topology.rs`'s `place`; or X's scoreboard reports a model that reaches it (review 2026-10-29 finding 2) | 2026-10-18 |
| [#882] | a fixture that mixes units (every `LENGTH_UNIT` agrees today), a row reading other CAD exports, or the next item editing `geometry.rs`'s unit scale; or X's scoreboard reports a model that reaches it (review 2026-10-29 finding 2) | 2026-10-18 |
| [#875] | a row reading other CAD exports (Facts for later rows, from PR [#850]), or the next item editing `topology.rs`'s `placements`; or X's scoreboard reports a model that reaches it (review 2026-10-29 finding 2) | 2026-10-18 |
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

- 2026-11-02 (plan [#1449] done, headless on MacMini1): row X done on PR [#1465]: O1–O6 green (the premise check is in Facts; ADR-0034 accepted at M1 on the user's go on [#1505], a committed tier of 8 NIST geometry-only files in `fixtures/step/nist/` with `step_import` records, scored by `corpus::committed_tier_scores` in the default `cargo test`; `fixtures/corpus.toml` and `tools/corpus/fetch.py` fetch and verify the 33 NIST files into gitignored `fixtures/fetched/nist/`, `record_oracle` records each; the scoreboard's totals stand in Facts). The kill row X / R5 fired: 1 matched of the 32 models OCCT reads (3%), below 90%; the user accepted on [#1531] (CR [#1530]): totals as measured, R5's E3 exit not met, the next row is reader coverage picked from the counts (`PcurveFit` 8, `Unsupported` torus 7, cylinder 6, ellipse 4, `BadParameter` apex cone 3, and 3 `free_curves` mismatches). Scope changes: M2 read inch and degree units and both chains, amending spec E3-06 (approved on [#1506]); a validation-property SDR is skipped and a periodic seam loop closes (CRs [#1509], [#1515], [#1517]). Left for later rows, filed from reviews: [#1493], [#1501], [#1503], [#1514] (spec E3-06, Core), [#1520], [#1524], [#1527], [#1561] (`ci.yml`, Core), [#1562]. `agent_docs/adr/`, approved spec E3-06, `agent_docs/oracles/`, `rumi-core::tolerance` and `scripts/` changed, so `merge.sh` may leave the merge to the user.
- 2026-10-30 (`/roadmap next`, headless on MacMini1): X = Corpus next, back from `later` by the user's `coverage` on [#1363] ("X stays `next` after it, and this draft is re-planned then"), Y done on PR [#1379] (the bullet below); beside W, which is open on another Mac (plan [#1310] on MacMini2, PR [#1323] open, M2 running: its latest CRs [#1440], [#1442], [#1443] are its orchestrator's, and W's kill signal is its plan's to raise, not this run's). Since the last pick (2026-10-29, on MacMini1): Y done; no new ADR beyond Y's 0033; no kill signal beyond X's, already answered; no paired phos-core PR (OQ-9). From PR [#1379]'s learning: real exports carry reversed face loops (`StepSolid::reversed_loops`, [#1396]), a seamless partial-turn concave torus face is still refused ([#1404]), spec E3-06 has a tense nit ([#1435]): the first two go to X's row text and Facts, the last two to Deferred. Independence from W: X lists `rumi-step` tests, `fixtures/step/`, `agent_docs/testing/README.md`, a new ADR and a fetch script; plan [#1310] lists `rumi-mesh-tet`, spec E4-07, `07-references.md`, `11-quirks.md` and `rumi-core/src/tolerance.rs`; no file or Core path in common. No row added or moved, so no review (Next mode step 4). Runner-up: none ("Volume mesher" waits on W and X; every other row is done). Deferred: 85 issues.

- 2026-10-30 (plan [#1366] done, headless on MacMini1): row Y done on PR [#1379]: O1–O3 green in the full gate (`rumi_step::read` reads `fixtures/step/boss.step`, a plate and boss with a convex and a concave fillet torus, and `fixtures/step/rational.step`, a box cut by a weighted `RATIONAL_B_SPLINE_SURFACE`, into solids that pass `validate()`, match OCCT's face and edge counts and both box tiers, and match OCCT's area, volume and centroid within `MASS_OCCT_BSPLINE_REL` (the rational solid to about 3e-7), the boss's volume also matching Pappus; a whole torus is a typed `Unsupported`). The kill row Y / R5 did not fire. Scope changes by CR: the boss compares at `MASS_OCCT_BSPLINE_REL`, not the row's `MASS_OCCT_REL` (its planar faces carry fitted pcurves, ADR-0029's class); OCCT writes the concave fillet's loop reversed, so a shell-wide edge-use repair pass reverses one loop under a tight rule and `StepSolid` reports it as `reversed_loops` (CR [#1389], the user on [#1392]; spec E3-06 states it, CR [#1401], the user on [#1409]); spec E3-06's B-spline rows name the rational complex instances (CR [#1424], the user on [#1428]). ADR-0033 accepted with the user's `tests-changed-approved` label. Left for later rows: [#1404] (a seamless partial-turn concave torus face is refused as closed in `v`; needs a fixture), [#1435] (spec E3-06 wording, Core). Approved spec E3-06 and `agent_docs/adr/` changed, so `merge.sh` may leave the merge to the user.

- 2026-10-29 (`/roadmap next`, headless on MacMini1): Y = Reader coverage next, a new row ahead of X by the user's `coverage` on [#1363] (the bullet below), beside W, which is open on another Mac (plan [#1310] on MacMini2: M1 done 2026-10-29, M2 running; its Status cell reads `active` on its branch). Since the last pick (today, on MacMini1): no plan done, no PR merged, `main` moved only by [#1363]'s application (8e9b1af); no new ADR (0001–0032 unchanged); the new issues since are W's ([#1364] and [#1365], its CRs; [#1340] and [#1341], its M1 review's backlog for [#1319], which plan [#1310] names and does not absorb: they enter Deferred); no kill signal beyond X's, already fired. Independence from W: Y lists `rumi-step`, `rumi-nurbs`, new `fixtures/step/` files and spec E3-06; W lists `rumi-mesh-tet` and spec E4-07; no file or Core path in common. Runner-up: none as written (X is parked by the user's answer until Y is done and is re-planned then; "Volume mesher" waits on W and X). [#955] stays in Deferred (the user's answer bundled it with the torus; review finding 6: a torus face never reaches its path, and Y reads the fillet torus only). Deferred: 83 issues.

- 2026-10-29: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted: the torus in its fillet form only, closed in `u`; the full torus a typed `Unsupported`; [#955] back in Deferred (the user's `coverage` answer named it with the torus; its path is the B-spline one, finding 6, so Y cannot test it)
  - 2: accepted: only `rational_bspline_is_unsupported` changes under ADR-0011
  - 3: accepted: no `.props.json` for Y's fixtures
  - 4: accepted: the mesher's take on a torus face is "Volume mesher"'s
  - 5: accepted: Y ends at its fixtures; X's re-plan reads the 33 files first
  - 6: accepted: `topology.rs` named (`Shape::Torus`, `classify`, the `v` range); the wrapping cases refused
  - 7: accepted: `torus_patch` tested on its implicit form as `sphere_patch` is, one helper for both
  - 8: accepted: `MASS_OCCT_REL` for the torus, `MASS_OCCT_BSPLINE_REL` for the rational surface

- 2026-10-29 (plan [#1359] parked, headless on MacMini1): X back to `later` by the user's answer `coverage` on [#1363]. X's premise check fired before any item: on NIST's MBE PMI STEP files (the committed tier's candidate, 33 files, sha256 `8fa78429…1911`), 22 of 33 files and 8 of 11 parts carry `TOROIDAL_SURFACE` or a rational B-spline, both `Error::Unsupported` in `rumi-step` (`crates/rumi-step/src/geometry.rs`), over the kill row's 10%; NIST strips `originating_system` from every header, so per-system totals cannot come from `FILE_NAME` on that tier. The answer: `/roadmap` adds a reader-coverage row ahead of X (`TOROIDAL_SURFACE` and `RATIONAL_B_SPLINE_*` in `rumi-step`, on `rumi-nurbs`'s rational NURBS, with [#955]'s torus seam), and X goes back to `next` after it and is re-planned then, from the measured Ground truth on branch `plan/1359-corpus` (`agent_docs/plans/1359-corpus.md`). Plan [#1359] closed, not planned

- 2026-10-29 (`/roadmap next`, headless on MacMini1): X = Corpus next, a new row split from "Volume mesher", beside W, which is open on another Mac (plan [#1310] on MacMini2: M1 done 2026-10-29 with spec E4-07 approved, M2 running; its Status cell reads `active` on its branch). Since the last pick (today, on MacMini2): U done on PR [#1217] (the bullet below); no new ADR (0001–0032 unchanged); no kill signal fired (U's did not: the healed Cooke passes O3 and O4 with an empty report; W's needs its M2; R's needs a machine off the pin, none reported); no paired phos-core PR (OQ-9). From PR [#1217]'s learning: `read_healed` rebuilds each `LINE` through the healed vertices before `heal`; the Cooke heals with an empty report at `IMPORT_COOKE`; a row reading other exports meets [#1353] and [#1356]; spec E3-10's Outputs, Algorithm and Test plan need one Core edit ([#1242], [#1355]). Weighed under the independence rule: "Volume mesher" as written refines W's recovered meshes in `rumi-mesh-tet`, plan [#1310]'s crate, so the order as written picks nothing; its E1-08 corpus, with E0-05's policy ADR and E3-08's corpus half, is R5's remaining exit ("90% of the corpus"; ADR-0003's verification line) and needs nothing from W: its files are `fixtures/`, a fetch script beside the oracles, `crates/rumi-step/tests`, `agent_docs/testing/README.md` and `agent_docs/adr/`, none of which plan [#1310] lists (`rumi-mesh-tet`, spec E4-07, `07-references.md`, `11-quirks.md`), and its Core path (a new ADR) is not W's (spec E4-07); `11-quirks.md` is append-only and W's one item on it ([#1290]) is done; `Cargo.lock`, which W's CR [#1358] still edits, stays untouched because `rumi-step` gains no dependency (the scoreboard is its fixture test's helpers on recorded `step_import` JSON). So it is its own row, as V and W were split out before it. Backlog: no verified bug (plan [#1208]'s reviews left [#1353], [#1354], [#1356], [#1357]: hardening on inputs no fixture sends, a duplicated rule, a test that pins nothing; and two Core spec edits, the user's); the `rumi-step` hardening that waits on a fixture ([#875], [#882], [#884], [#988], [#932], [#955], [#1353]) enters X's plan when its scoreboard reaches a model that needs it and stays deferred until then; none a row alone. The pick adds a row, so the roadmap-reviewer ran (below): the draft had an ADR restating the written fixture policy, seven absorbs taken out of Deferred, reader growth by CR inside the row, `rumi-jobs` on a test measurement (which would edit `Cargo.lock`, the independence argument's one shared file), a kill signal that waited for that CR, an undefined denominator and ABC as the one source; the review cut the row to a measuring one with a premise check first, a committed multi-CAD tier in the gate beside the fetched tier, the denominator as the models OCCT reads, totals per originating system, and the six issues back in Deferred with a scoreboard clause. Runner-up: commit nothing until W lands and plan "Volume mesher" whole, rejected as on 2026-10-27 and 2026-10-29: a free host, a row R5 needs whatever "Volume mesher" becomes, and its one user decision (the E0-05 ADR naming the source and the tiers) is asked by the plan at its start. Deferred table: [#1242], [#1354], [#1355], [#1356] and [#1357] enter, each with its condition; [#875], [#882], [#884], [#988], [#932] and [#955] keep their rows, each with the scoreboard clause; [#1294]'s condition loses its "edits `tolerance.rs` now" clause (plan [#1208] landed). 81 rows in the table: 77 issues deferred, each with its condition, and the four rejected CRs kept open.

- 2026-10-29: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted in part: the fetch item rewrites `agent_docs/testing/README.md`'s corpus lines; the ADR stays, because E0-05 carries the Backlog's `[ADR]` tag and the source and tiers are the user's decision, which the ADR records
  - 2: accepted: the six issues keep their Deferred rows with the scoreboard clause; the row names them as conditional, not as absorbs
  - 3: accepted: X measures and reports; reader coverage is the next row, picked from the refusal counts
  - 4: accepted: one summary JSON by `serde_json`; `rumi-jobs` is for tool results (ADR-0010), and `rumi-step` gains no dependency
  - 5: accepted: the signal fires at the first full scoreboard run, no CR first
  - 6: accepted: the denominator is the models `step_import` reads; OCCT's refusals are listed apart
  - 7: accepted: the premise check is the row's first item, and the kill row's first signal
  - 8: accepted in part: NIST's MBE PMI test cases are the candidate committed tier (sizes and terms verified by the planner); E1-08's fetched 200 stay as the second tier, because R5's 90% was written for real CAD at that scale, and the ADR decides both with the user
  - 9: accepted in part: `fixtures.rs`'s comparison helpers made generic over the directory; ABC's published md5 per chunk is noted; a fetch-and-cache package is a new dependency, the user's, so the row names it as the ADR's question rather than choosing pooch
  - 10: accepted: totals per originating system from the STEP header's `FILE_NAME`; the committed tier is multi-CAD
  - 11: accepted: the committed tier runs in `scripts/check.sh`; the fetched tier by hand
  - 12: rejected: the link block's order is the workflow's format hook's (it re-sorts the block on every edit of this file, so a hand-restored order is undone by the next edit), not the draft's; the mismatch with `catchup.sh`'s numeric order is [#1075], deferred to the user

- 2026-10-29 (plan [#1208] done, headless on MacMini1): row U done on PR [#1217]: O1–O6 green (`closest_point` finds the nearest point of every Cooke edge and measures `distance` to the surface at the returned uv; spec E3-10 approved on [#1218] with healing that moves vertices only; `fixtures/step/gap.step`, a B-spline-edged cube with one vertex moved 10 µm, is refused by `rumi_step::read` and OCCT reads it; `rumi_step::read_healed` moves that vertex back, reports it as `Moved`, and the healed model meshes watertight through `rumi-mesh-surf` with OCCT's area and volume; the Cooke healed at `IMPORT_COOKE` reports nothing and still passes O3 and O4). The kill row U / R5 did not fire. Scope changes by CR: `read_healed` builds each `LINE` through the healed vertex points before `heal` (CR [#1328], the user on [#1329]), and O4 and O6 read the Cooke at `IMPORT_COOKE` (CR [#1343], the user on [#1344]). Left for later rows, filed from reviews: [#1240], [#1241], [#1244] (test edits, ADR-0011), [#1242], [#1355] (spec E3-10, Core), [#1353] (the pre-pass misses `CIRCLE` arcs and seams), [#1354], [#1356], [#1357]. Approved specs E3-05 and E3-10, `rumi-core::tolerance` and `agent_docs/oracles/` changed, so `merge.sh` may leave the merge to the user.

- 2026-10-27 (`/plan headless row U`, MacMini1): U planned as plan [#1208] (3 milestones, 9 items) and active. Its exit's "`closest_point` returns a distance within `BREP_DEFAULT`" is stated as O1's bound (no farther than the face's own trim point; the returned point on the surface within `BREP_DEFAULT`): `BREP_DEFAULT` is 1 nm, not 1 µm, and the Cooke's solid 3 edge 0 lies 1.253 µm off its face ([#1153]). The gap fixture has B-spline edges (`rumi-step` builds a `LINE` through its vertices). The conditional absorbs stay deferred: the plan lists neither `rumi-validate`'s `tolerance.rs`, spec E4-05 nor `face.rs`.

- 2026-10-29 (`/roadmap next`, headless on MacMini2): W = Boundary recovery next, a new row split from "Volume mesher", beside U, which is open on another Mac (plan [#1208] on MacMini1: M1 done 2026-10-28 with the E3-10 spec approved on [#1218] and [#1154] fixed, M2 running on the gap fixture). Since the last pick (2026-10-27): V done on PR [#1237] (the bullet below); no new ADR (0001–0032 unchanged); OQ-11 answered on [#1221] (`num-rational`, `rug` gone from the workspace); no kill signal fired (V's did not: the four generated sets mesh and the degenerate ones are refused; U's needs its plan's M3; R's needs a machine off the pin, none reported); no paired phos-core PR (OQ-9). From PR [#1237]'s learning, Facts for later rows gains Gmsh's `tetrahedralize` subset ([#1290]), the throughput, the affinely independent seed and the four-times budget, a fourth time. Weighed under the independence rule: "Volume mesher" as written is several plans and still meets plan [#1208]'s files (`fixtures/README.md`, its [#1303]; `rumi-core::tolerance`, its [#1213]); its `closest_point` clause ([#1154]) is settled, M1 done; its next plan, E4-07 on V's `tetrahedralize` and T's surface meshes, lists `rumi-mesh-tet`, a new spec and, if the spec needs a predicate, `rumi-predicates`' API, none of which plan [#1208] lists, so it is its own row, as V was split out on 2026-10-27 and N and P from theirs. Backlog: no verified bug. [#1274] closed in this run as moot (a scratch run on `06ca2a5`: the cube in loop order gives 6 tets, a duplicate `Coincident { a: 7, b: 9 }`, the reordered 4×4×4 grid 162 tets, 27 cells by 6; `find_coincident`'s hash grid and the affinely independent seed, [#1234] and [#1289] on PR [#1237]). [#1290] is a Gmsh quirk, not a rumi bug (rumi's extra tets are real volume inside the hull), so W absorbs it as the README and quirks fix in its own file; [#1294] needs a Core constant in the file plan [#1208] edits; [#1254] is a contract change no consumer needs for speed; [#1280] needs the label; plan [#1208]'s plain issues ([#1240], [#1241], [#1244]) are in its files, and [#1242] is that plan's own (a spec E3-10 CR its review raised for its M3, needed before \[#1214\]: neither deferred nor cited, review finding 6); none a row alone. The pick adds a row, so the roadmap-reviewer ran (below): the draft had the split's reasoning in the row, an OCCT volume clause in W's exit (T's check, and stricter than T's B-spline bound), `IMPORT_COOKE` for every fixture, a kill row whose bar and `opt:` clauses are the exit criterion's own, and no owner for cross-solid conformity or for a Steiner point's chord offset; the review cut the row to its contract, the exit to recovery and carving, the kill row to its one real signal, and gave the spec its per-solid and chord-midpoint lines, with conformity at the interfaces on "Volume mesher". Runner-up: commit nothing until U lands and plan "Volume mesher" whole, rejected as on 2026-10-27: a free host, the row's next plan ready on V's core, a split the row needs anyway (one plan per row), and its one user decision (the E4-07 spec with its Steiner policy) is asked by the plan at its start. Deferred table: [#1059] leaves it (closed 2026-10-28 with PR [#1096]); [#1294], [#1280], [#1254], [#1240], [#1241], [#1244] and [#1281] enter, each with its condition. 76 rows in the table: 72 issues deferred, each with its condition, and the four rejected CRs kept open.

- 2026-10-29: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted in part: the W row opens with one clause and points at the Change log for the weighing; the Plans paragraph keeps its sentence per letter, the convention since C
  - 2: accepted: Gmsh's tet-set caveat stays in Facts and on "Volume mesher"; both mentions left row W
  - 3: accepted: one short absorb clause; no docs-only commit, outside a roadmap run
  - 4: accepted: the seed sentence left Facts; one clause in row W cites [#1289]
  - 5: accepted: the parenthetical left "Volume mesher"'s exit criterion
  - 6: accepted: [#1242] is plan [#1208]'s, its row dropped
  - 7: accepted: the OCCT volume clause is gone; recovery, carving and `rumi-validate`'s checks imply the volume
  - 8: accepted: per-stem import tolerance, as `fixtures.rs` reads them
  - 9: accepted: the kill row keeps the unrecovered-triangle clause; the bar and `opt:` clauses are the exit criterion's
  - 10: accepted: per-solid in the spec, Steiner points reported with coordinates and tag; cross-solid conformity on "Volume mesher"
  - 11: accepted: chord midpoint, not projected; projection is E4-10's

- 2026-10-29 (plan [#1220] done, headless on MacMini2): row V done on PR [#1237]: O1 and O2 green in the full gate (`insphere` and `insphere_sos` match the exact `BigRational` determinant on every adversarial generator; `rumi-mesh-tet` tetrahedralizes uniform random, grid, sphere and cube-with-centre sets into meshes passing `rumi-validate`'s checkers and the Delaunay lemma, and refuses too few, coincident and coplanar sets with typed errors). O3, ADR-0005's first evidence: 10^5 uniform random points in 0.746 s (54084570 tets/min, release, MacMini2); Gmsh 4.15.2's `tetrahedralize` tet set is a strict subset of rumi's (200 points: 1048 vs 1131; 10^4: 65357 vs 66410), not equal as the row's done-when says ([#1290], open); the user accepted M3 on that evidence ([#1297]). Backlog left: [#1254], [#1274], [#1280], [#1290], [#1294].

- 2026-10-27 (`/roadmap next`, headless on MacMini2): V = Delaunay core next, a new row split from "Volume mesher", beside U, which is open on another Mac (plan [#1208], claim `U`, labelled `blocked`: M1's first wave done, the E3-10 spec waiting on the user's approval, escalation [#1218]). Since the last pick (today, on MacMini1): no plan done; on `main`, one workflow update (PR [#1219]); no new ADR (0001–0032 unchanged); no kill signal fired (U's needs its plan's M3; R's needs a machine off the pin, none reported); no paired phos-core PR (OQ-9). Weighed under the independence rule: "Volume mesher" as written shares files with plan [#1208] (E1-08's corpus edits `fixtures/README.md`, [#1212]; its sizing and quality thresholds are `rumi-core::tolerance` constants, [#1213]; E4-07 and E4-10 consume `rumi-mesh-surf` and `rumi-brep`'s `closest_point`, [#1154]) and is several plans, so the order as written picks nothing; its first plan, the point-set half (E2-06, E4-06, E4-02's Delaunay checker), lists `rumi-predicates`, a new `rumi-mesh-tet` and `Cargo.toml`, none of which plan [#1208] lists, so it is its own row, as N and P were split from theirs and R and S were added beside Q. Backlog: no verified bug outside plan [#1208]'s ([#1154], its first milestone); the rest is hardening waiting on a fixture, a Core spec choice or the user's label, or nits, none a row alone and no area's nits adding up to a plan in files plan [#1208] does not list (`rumi-ccx` three, `rumi-mcp` six, `rumi-structural` and `rumi-thermal` four). The oracle was checked before the pick: Gmsh 4.15.2's `gmsh.algorithm.tetrahedralize` runs in the pinned venv (200 uniform random points: 1056 tets, no Steiner point; a 3×3×3 grid: 67 tets). The pick adds a row, so the roadmap-reviewer ran (below): the draft had a gated Gmsh `tetrahedralize` reference (an oracle script and a Core protocol change), `incircle`, the Delaunay checker in `rumi-validate` as an all-nodes circumsphere test, and a kill row with throughput and predicate-mismatch clauses; the review cut the reference to a manual cross-check on uniform random sets (the grid's 67 tets exceed the 48 non-degenerate lattice tets its volume holds, so Gmsh is no reference on a degenerate set), `incircle` to E4-13, the checker to a `rumi-mesh-tet` test helper with the hull, every-point-a-node and per-facet checks, and the kill row to its degeneracy clause; it added the perturbed `insphere_sos` to E2-06's one Core approval, typed refusals for degenerate input, and the once-per-call debug hook. V now touches Core only in `rumi-predicates`' API, `Cargo.toml` and the E4-06 spec. Runner-up: commit nothing until U lands and plan "Volume mesher" whole, rejected: a free host with the next row's independent first plan ready, a split the row needs anyway (one plan per row), and its two user decisions (OQ-11's dependency, the E4-06 spec) are asked by the plan at its start, as U's spec is. Deferred table: [#1004], [#1005], [#1012], [#1013] and [#989] leave it (plan [#1208] absorbs them in its [#1154] item, its Existing issues); [#1003], [#1007], [#1059], [#1102], [#1122], [#1127] and [#1187] keep their rows with their "U, if its plan lists" clause settled (plan [#1208] lists none of their files or specs, its Non-goals). 70 rows in the table: 67 issues deferred, each with its condition, and the three rejected CRs kept open.

- 2026-10-27: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted in part: the gated Gmsh reference and its oracle script are gone (no Core protocol change); Gmsh stays a manual cross-check on uniform random sets, recorded in the plan; the check gains the hull and every-point-a-node clauses
  - 2: accepted: `insphere` only; `incircle` waits for E4-13
  - 3: accepted: a `rumi-mesh-tet` test helper, promoted to `rumi-validate` when "Volume mesher" needs it
  - 4: accepted: no count or tet-set comparison on degenerate sets; the tet set against Gmsh on uniform random sets only; the Gmsh-core fallback is gone from the kill row
  - 5: accepted: the kill row keeps its degeneracy clause; throughput is ADR-0005's evidence; an `insphere` mismatch is a work item's bug
  - 6: accepted: about 4 sessions as about ten items, the four-times budget stated in rows; milestones split, escalate past the cap
  - 7: accepted: `insphere_sos` named in E2-06 on V (geogram's `in_sphere_3d_SOS`, BSD-3-Clause, or Devillers and Teillaud 2011), one Core approval
  - 8: accepted: locally Delaunay per interior facet, one `insphere` call each; the all-nodes form a cross-check on small sets
  - 9: accepted: the debug hook runs once per `tetrahedralize` call, as `rumi-mesh-surf`'s does
  - 10: accepted: typed refusals for fewer than four points and affinely dependent sets, each with a generator case; mm-scale sets only

- 2026-10-27 (`/roadmap next`, headless on MacMini1): U = B-rep healing next, the order as written: no plan is open (T done on PR [#1096], 2026-10-26), so the independence rule binds nothing and v2 goes on at its next row. Since the last pick (2026-10-24): T done (the bullet below); ADR-0031 and ADR-0032 accepted on `main` with PR [#1096] (the header's ADR line now reads 0001–0032, with 0029 and 0030, which the 2026-10-24 picks left at 0028); no kill signal fired (T's measured at its demo: every fixture watertight across shared edges; R's needs a machine off the pin, none reported); no paired phos-core PR (OQ-9). From PR [#1096]'s learning, Facts for later rows gains the live-oracle-tool rule (refuse unknown arguments from the first item: `tess.py --help` created seven Onshape documents) and the four-times sizing, now three rows running. Weighed: the one verified bug plan [#1077] left, [#1154] (`closest_point` up to 47 µm off on a Cooke edge, a worker's run log; its `distance` would also hide a 1 µm gap from O3's node-on-face check), is in `query.rs`, which the sew consumes, so U's first milestone takes it and the `query.rs` leftovers its fix reaches ride with it (churn beats age); the rest of plan [#1077]'s backlog is hardening with no failure ([#1078], [#1122], [#1178], [#1195], [#1196], [#1203]: ADR-0011 test changes and Core spec choices, each deferred to the plan that lists its file or spec) or nits ([#1102], [#1127], [#1133], [#1177], [#1182], [#1187]), none a row alone. U's row gains its fixtures (the Cooke's 1.25 µm edge gap, the six off-face `rumi-brep` fixtures, one scripted gap past the import ceiling), one bundled spec decision (whether healing moves geometry) and a kill row (a moved optical face, or nothing to heal). Runner-up: "Volume mesher" moved ahead of U (it delivers R6 and ADR-0005's verdict, and healing has no failing consumer today), rejected: healing before the volume mesher is the order the user signed off (E3-10 sat in "Surface mesher" and before it in "STEP reader and OCCT oracle"), the Cooke's gaps show real exports need it, and the volume mesher as written is several plans whose first item (E2-06's reference, OQ-11) waits on the user; its turn is next. The pick keeps the order as written, so no review ran (as Q's and T's picks). Closed in this run: [#1125] (fixed by PR [#1096]: `face.rs` wraps a closed direction and clamps an open one before `surface.evaluate`, M3) and [#1101] (this commit: the [#1058] row is gone with its closing, [#1059] has plan [#1077]'s wording). Deferred for the first time, each with its condition: [#1078], [#1102], [#1122], [#1127], [#1133], [#1177], [#1178], [#1182], [#1187], [#1195], [#1196], [#1203]; [#987] gets the row T's pick promised it (its condition: a row that needs `bbox` well under a second on the Cooke); the seven `query.rs` leftovers now name U's [#1154] item first; [#912] (closed 2026-10-24) and [#1058] (closed with PR [#1096]) leave the table. 75 rows in the table: 72 issues deferred, each with its condition, and the three rejected CRs kept open.

- 2026-10-26 (plan [#1077] done, headless on MacMini2): row T done on PR [#1096]: O1–O4 green (a pie-slice prism whose loop crosses a closed surface's domain end builds and integrates; `rumi-mesh-surf` meshes `bar.step` watertight and exact; every `fixtures/step/*.step` solid, the Cooke included, meshes watertight within the chord and matches OCCT's mass properties; the same meshes match Onshape's `tessellatedfaces`, recorded live by `tools/oracle-onshape/tess.py`). The kill row T / R6 did not fire: every fixture, the Cooke included, meshes watertight across shared edges (O3, edge-first sampling), and no Cooke face exceeded its insertion budget. Planned at 19 items, it closed at 67 table rows with 37 accepted CRs; M4's review ran five rounds, mostly on `tess.py`'s argument refusals.

- 2026-10-24 (`/plan headless row T`, MacMini2): T planned as plan [#1077] (4 milestones, 19 items) and active. Split: E3-10 healing and the exit "a fixture with a gap sews and reports what changed" move whole to a new row "B-rep healing" after T (Decision rights: add or reorder rows; T as written was two `[SPEC]` approvals and about 30 items, against P's 4x overrun); T's exit is now "matched to OCCT's mass properties and Onshape's tessellation" (E3-07's `tessellate` stays unbuilt). [#987] stays deferred: the mesher classifies by the CDT, not `bbox`'s winding. [#1058] (with [#1059]) and [#1057] are absorbed; [#1078] filed (`setup.sh` installs no pyvista, the render suite's skip).

- 2026-10-24 (`/roadmap next`, headless on MacMini2): T = Surface mesher next, the order as written: no plan is open (Q done on PR [#980], R on [#1040], S on [#1069], all today), so the independence rule binds nothing and v2 goes on at its next row. Since the last pick (today): Q and S done (the bullets below); ADR-0029 and ADR-0030 on `main` with PR [#980] (B-spline masses match OCCT and Onshape to 1e-2; a row that needs tighter masses revisits them); no kill signal fired (S measured 0 false positives; R needs a machine off the pin, none reported). From PR [#980]'s learning, the row's E3-11 goldens come through the Onshape API, as the masses did, so its [HUMAN] step is the keys; the planner verifies the tessellation endpoint first. T's first milestone takes [#1058], the one `bug` plan [#965] left (fails closed, no fixture; the mesher walks the same trim loops), and the row absorbs [#987] (its Deferred condition names this row's per-face loop) and [#1057] (its condition, PR [#980] merged, has happened; the goldens edit `tools/oracle-onshape`, so this row adds its tests to the gate rather than a `scripts/` row of its own: churn beats age). Kill row T / R6 added (watertightness across shared edges, the Risks row's signal). S's kill row reworded as PR [#1069] asked: a rename is a hit by the row's Scope, so the signal counts moved tests. The pick keeps the order as written, so no review ran (as Q's pick, 2026-10-18). Runner-up: a `scripts/` row for [#1057] alone, rejected: hardening with no failure (its tests pass by hand) and T edits the tool it tests. [#1076] ([#1066]'s missing link definition) is fixed in this commit. Deferred: the seven `rumi-brep` query leftovers ([#1003], [#1004], [#1005], [#1007], [#1012], [#1013], [#989]) lose their "plan [#965]'s next item" clause, closed today, and wait for the next plan listing `query.rs` or spec E3-05 (T, if its plan does); first-time deferrals [#1075] (cure's `catchup.sh`, the user's) and the rejected CR [#1016], kept open as [#540] and [#695] are. 64 rows in the table: 61 issues deferred, each with its condition, and the three rejected CRs kept open.

- 2026-10-24 (plan [#1066] done, headless): row S done on PR [#1069]: `scripts/check-immutable.sh` fails on a `#[test]` fn name whose count under `crates/*.rs` falls (a multiset, base tree against the working tree), so `48c2d5d`'s shape exits 1 naming the deleted test and exits 0 with `tests-changed-approved`; [#452]'s longer label name pinned by a new case. Review found the name check failing open under `color.ui=always` (CR [#1070], fixed). Kill row S / R4 measured at the demo: 0 false positives (this branch and [#980]: 0 names lost); the row's Scope makes a rename a hit while the kill row counts a flagged rename, left for `/roadmap` to reword.

- 2026-10-24 (`/roadmap next`, headless on MacMini2): S = Immutable-test gate next, a new row beside Q, which is at its plan end on another Mac (plan [#965], claim `Q`: all three milestones accepted, the catch-up merge blocked on the user's [#1065], a Core `CLAUDE.md` conflict). Since the last pick (today): R done on PR [#1040] (the bullet below); on `main`, PR [#1033] (CR [#1028], `scripts/setup.sh`, with [#1027]'s lint fix) and two workflow updates ([#1023], [#1024]); no new ADR on `main` (0029 and 0030 are on Q's branch, decided by the user on [#1019] and [#1042]); no kill signal fired (R's needs a machine whose `rustc` differs from the pin; none reported). Weighed under the independence rule: neither mesher row is independent of Q (unchanged since R's pick), so the order as written still picks nothing. Backlog: one verified bug, [#1063] (review of PR [#1040]: `check-immutable.sh` exited 0 at `48c2d5d` on a diff that deleted a whole test whose one check is a helper call, CR [#1061]), a gate that passes what it exists to refuse, in `scripts/`, which plan [#965] does not list, so it is its own row, as [#1027] was; R4's Plan column gains S. The pick adds a row, so the roadmap-reviewer ran (below): the draft had S absorb the whole `scripts/` backlog ([#324], [#350], [#358], [#362]–[#365], [#448], [#452], [#1057]) and fix [#1063] by a removed-`#[test]`-line rule; the review cut it to [#1063] and [#452] (the lexer gaps wait under OQ-12's default, [#324] needs a design, [#364] is deliberate tampering, [#1057]'s halves are on Q's branch and on pyvista) and keyed the fix on test names (the move excuse would pass `48c2d5d`). S lists `check-immutable.sh`, so it raises OQ-12 at scoping; the default stands unless the user picks ast-grep. Runner-up: commit nothing until Q lands and pick "Surface mesher" as written, rejected as on R's pick: a fail-open gate bug with a free host, independent of Q, and one Core approval is all it asks of the user. Deferred for the first time, each with its condition: [#1057] (PR [#980] merged, or the next plan listing `scripts/test-scripts.sh`) and plan [#965]'s own M3 leftovers [#1058] (a closed face trimmed across its domain end, fails closed, no fixture), [#1059] (nit, a no-test refactor of `mass.rs`) and [#1060] (a test speed-up within budget); its accepted CRs and done items close with PR [#980], and the run after it closes any left open, as the 2026-10-16 run did for plan [#774]'s. 64 rows in the table: 62 issues deferred, each with its condition, and the two rejected CRs [#540], [#695] kept open.

- 2026-10-24: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted: the five lexer gaps leave S and keep their Deferred rows; S raises OQ-12 at scoping and the default (wait) stands unless the user picks ast-grep
  - 2: accepted: [#324] stays deferred (the actor check needs a design, cut by plan [#336] and row I)
  - 3: accepted: [#364] stays deferred (deliberate local tampering)
  - 4: accepted: [#1057] is deferred to PR [#980] merged or the next plan listing `scripts/test-scripts.sh`
  - 5: accepted in part: the row cell opens at the issue and points to the Change log; the preamble keeps its one-sentence pattern (review 2026-10-16 finding 7)
  - 6: accepted: OQ-12's default is quoted as written; the "no other route" claim is gone
  - 7: accepted: the fix keys on test names (base tree against `HEAD`), and the exit test is `48c2d5d`'s shape, one test deleted and another added
  - 8: accepted in part: the exit names the `48c2d5d` shape and [#452]'s stub; the kill row is rewritten to a measurable signal (a false positive on renames per PR) rather than deleted, since every row has one
  - 9: accepted in part: `git grep`'s name set (no build), with libtest `--list` named as the plan's alternative; the awk lexer is not extended
  - 10: accepted: with 4; [#1057]'s Deferred condition records the pyvista venv or the exit-77 skip
  - 11: accepted: one milestone, [#1063] and [#452]; the user's part is one Core approval
  - 12: accepted: "the bullet below"

- 2026-10-24 (plan [#965] done, headless): row Q done on PR [#980]: O1-O5 green in the full gate; M3's mass properties match OCCT (`reference`) and Onshape (`fixture`) on the seven STEP fixtures. Backlog left: [#1057]-[#1060], [#1075], [#1076].

- 2026-10-24 (plan [#1036] done, headless): row R done on PR [#1040]: O1 and O2 green on MacMini2 (`rust-toolchain.toml` pins 1.99.1 with `clippy` and `rustfmt`; `rumi-validate`'s `toolchain` test checks that `rustc` and `cargo clippy` are the pinned build and fails naming both releases under `cargo +1.94.1`; `elastic.rs` groups displacements through `per_node` on `as_chunks::<3>()`); the user answered go on the M1 demo ([#1047]), which included the laptop run. [#1027] closed with it. The catch-up merge with `main` conflicted in `elastic.rs`, because `main` had the same `as_chunks` fix inline. The first resolution dropped `main`'s test `displacement_is_one_triple_per_node_in_node_order` (CR [#1061], restored by [#1062]), and `check-immutable.sh` did not catch it: [#1063] (Core). Left for later rows: [#1063].

- 2026-10-24 (`/roadmap next`, headless on MacMini2): R = Toolchain pin next, a new row beside Q, which is open on another Mac (plan [#965], claim `Q`, M3 in progress). Since 2026-10-18: no plan done; on `main`, four agent-workflow updates (PRs up to [#1024]), `.env` ignored and `Director: on MacMini2 MacMini1` (b28ccbd); no new ADR on `main` (ADR-0029 is on the plan branch, [#1029]). Q's kill criterion fired at M3 and was answered inside the plan: the user accepted CR [#1018] on [#1019] (`MASS_OCCT_BSPLINE_REL` 1e-2), recorded in Kill criteria. Weighed under the independence rule: neither mesher row is independent of Q ("Surface mesher" consumes E3-05's queries and adds `rumi-core::tolerance` constants, which Q edits; "Volume mesher" is after it), so the order as written picks nothing while Q runs. Backlog: one verified bug, [#1027] (the user's run log: rustc 1.99.1's `clippy::chunks_exact_to_as_chunks` turns `scripts/check.sh` red at `rumi-fem/src/elastic.rs:291` on any updated machine, green on the minis' 1.94.1, and `073323d` went past `scripts/push.sh` with a plain `git push`): a gate whose verdict depends on the machine, in files no open plan lists, so it is its own row, as the issue scopes it (`rust-toolchain.toml`, then every clippy hit on the pinned release fixed; no Core after the review); R4's Plan column gains R. The pick adds a row, so the roadmap-reviewer ran (below). Runner-up: commit nothing until Q lands and pick "Surface mesher" as written, rejected: every machine that updates stable hits the red gate, and the row is independent of Q, which is what a second host is for. [#1028] is an accepted CR outside any plan (from the MacMini1 director setup, b28ccbd), which the user is building on a branch: not weighed. The `## Deferred` table is added in this commit, seeded from the 2026-10-18 comments on the issues (its conditions) and the Change log (its dates); deferrals are no longer commented on issues (workflow.md, Closing issues). Ten issues from plan [#965]'s reviews ([#987], [#988], [#989], [#1003]–[#1007], [#1012], [#1013]) are deferred for the first time: the `query.rs` hardening and nits wait on plan [#965]'s own next item or review round touching the file (its orchestrator's, as a CR on an open plan is; review finding 8), then on the next plan listing it; two are spec questions ([#1004] E3-05, [#988] E3-06) and one an acceptance-test edit ([#1006], ADR-0011). 61 rows in the table: 59 issues deferred, each with its condition, and the two rejected CRs [#540], [#695] kept open.

- 2026-10-24: review (roadmap-reviewer, claude-opus-5-5)

  - 1: rejected: [#1027] is scoped for an agent (two parts, no "I'll do it"), unlike [#1028], which the user is building; a free host has no route to work but a row; after finding 2 the row has no Core and is one milestone
  - 2: accepted: no `CLAUDE.md` edit ("stable Rust" stays true; the file documents itself); no security trigger, no overlap with [#1026]'s or [#1028]'s Commands edits
  - 3: accepted: the R-specific parentheticals leave the Deferred rows; [#87]'s note and the row's "reads the pin" clause were wrong (rustup ranks `rust-toolchain.toml` above the default the action sets)
  - 4: accepted: the row no longer claims one fix makes 1.99.1 green; the plan's first item lists every hit with `--all-targets --keep-going` on the pin and fixes each
  - 5: accepted: the [#1028] wording is corrected (an accepted CR outside any plan); with finding 2, R touches nothing plan [#965] lists
  - 6: accepted: the exit is `rustc --version` and `cargo clippy --version` matching the pin with the full gate green, on the Mac that runs the plan and on the laptop (the user posts its output); the design clause and the wrong command are gone
  - 7: accepted: the kill signal is a per-machine `rustc --version` differing from the pin once merged
  - 8: accepted in part: the six `query.rs` rows wait first on plan [#965]'s own next item or review round (its orchestrator's), then on the next plan listing the file; they stay in the table, since the table is the only record of a deferral
  - 9: accepted in part: the row records that the same hunk on Q's branch is a CR on plan [#965] (its orchestrator's or the user's), merging cleanly; R stays its own row (finding 1)

- 2026-10-18 (`/roadmap next`, headless): Q = B-rep queries next, the order as written: P done on PR [#850], and the row has held E3-05, E3-08's area and volume and E3-11's mass properties since the 2026-10-16 split. No review: the pick adds and moves no row. No kill criterion fired on this pick: PR [#850] needed no paired phos-core PR (OQ-9); P's signal did not fire (ADR-0028 chose rumi's own Part 21 reader and the seven fixtures read within the plan, 66 items against 16 planned). From PR [#850]'s notes, Facts for later rows now records ADR-0028's verdict in place of the "E1-03 may end in" line ([#903], closed in this run: the edit is this commit), the AP242 assembly chain that took M4 four review rounds, the `Unsupported` leftovers (rational B-splines, the torus, the seam hint [#955]) and the four-times sizing. Weighed: two verified bugs plan [#834] left, [#866] (a bare `gmsh.initialize()` in `mesh.py`: the reviewer's probe doubled `bar.step`'s bbox from `HOME`'s Gmsh options; fails open) and [#920] (the reviewer's rotated `sphere.step`: `summarize`'s bbox 630 times `ORACLE_BBOX` short), so Q's first milestone takes them; [#920] is E3-05's bbox, so the bbox item absorbs [#915], [#921] and [#922] (churn beats age: Q rewrites `summary.rs`) and [#887] with [#883]'s `summary` items; the Core corrections [#910] (E3-06's `Unsupported` row) and [#858] (ADR-0016's pythonocc line) are listed in the plan for the user's approval, as P listed [#832]. E3-08's area and volume also need `step_import` to record them (`getMass` serves only the degenerate-edge check today): an additive `oracle.json` field, in the row. Hardening deferred to the next plan listing the `rumi-step` file each names, or a row reading other CAD exports: [#875], [#882], [#884], [#885], [#886], [#902], [#912], [#932], [#955]; [#867] to the item that exposes `step_import` through MCP. Nits ([#859], [#933], [#954]) ride the next item touching their files. Runner-up: a "STEP reader hardening" row first (the nine `rumi-step` issues as one plan), rejected: none fails on a fixture in the tree, and Q's queries are what "Surface mesher" needs next; the nine stay cited by condition. [#540] and [#695] stay open, rejected. 49 issues deferred, each with its condition on the issue.

- 2026-10-17: P done (plan [#834], PR [#850]): `rumi-step` reads the seven STEP fixtures, the Cooke included, through its own Part 21 reader (ADR-0028), checked against Gmsh's `occ` kernel (`step_import`, ADR-0004).

- 2026-10-16: R5's Oracle cell and E3-07 name Gmsh's `occ` kernel (`rumi_mesh_gmsh::step_import`) as the OCCT oracle, not `tools/oracle-occt`; E3-07 is the `step_import` client in `rumi-mesh-gmsh`, done on row P, with `heal` and `tessellate` waiting for their consumers. Records the oracle the user chose on [#835] (CR [#856], ADR-0004 accepted on [#837]); it does not change it.

- 2026-10-16 (`/roadmap next`, headless): P = STEP reader next, the order as written: O done on PR [#786]. "STEP reader and OCCT oracle" as written was two plans (E1-02, E1-03, E3-05–E3-08, E3-10, E3-11: about 12 sessions against O's 8), so it was split: P is the reader with its oracle (E1-03, E3-06, E3-07's `step_import`, E3-08's counts and bbox) and "B-rep queries" keeps E3-05, E3-11's mass properties and the area and volume comparison, after P, since those need E3-05's mass properties; E3-10 and E3-11's tessellation goldens go to "Surface mesher", their consumer (review finding 5). P also takes the analytic surface types O left and "Surface mesher" the loop-orientation checker (plan [#774] Non-goals). ADR-0003 has its verdict (O, [#801]), so P owes ADR-0004's, on its oracle half only (v1 shipped with no `CadBackend`; finding 10); the header's ADR line now reads 0001–0027. The pick adds a row, so the roadmap-reviewer ran (below): the draft lost E0-05 and the 50 fetched models (plan [#453] cut E0-05 for E1-08; the fixtures decide E1-03), E1-02 (its three rows ride E1-03), E3-09 v2 and [#800]; E1-03 is aimed at the AP214 and AP242 codegen question (six fixtures are AP214, one AP242, `ruststep` ships AP201 and AP203), and its kill signal is the plan cap, not an AP242 gap certain to fire; the oracle's process (pythonocc, or Gmsh's `occ` kernel already pinned in `tools/oracle-gmsh`) is bundled into the plan's approval, the user's; R5's Plan column gains "Volume mesher" for the 90%. No kill criterion fired on this pick: PR [#786] needed no paired phos-core PR (OQ-9); O's signal did not fire (ADR-0003 go at M1). Weighed: no open verified bug; P's first milestone takes what plan [#774] left ([#799], [#826], [#832]: hardening its reader relies on, or Core files its plan lists anyway) with the `step_import` skeleton. Runner-up: "B-rep queries" first (E3-05's queries also serve the surface mesher), rejected: without a reader every query runs on programmatic fixtures only, and ADR-0004 would wait another plan. 36 issues deferred, each with its condition on the issue. The 19 accepted CRs of plan [#774] ([#790], [#792]–[#794], [#802], [#803], [#805]–[#807], [#809]–[#815], [#823]–[#825]) closed in this run: their fixes merged in PR [#786].

- 2026-10-16: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted: face names and colours leave P (no fixture has a named face; no consumer switches); E3-06's spec says they are not read yet
  - 2: accepted: E0-05 and the fetched models leave P (plan [#453] cut E0-05 for E1-08, on "Volume mesher"); E1-03 runs on the seven in-repo fixtures
  - 3: accepted: E1-02 leaves P; E1-03 corrects the ruststep, foxtrot and truck rows of `06-licenses.md` from `10-solver-options.md`; the full audit waits for a row that ports from MFEM or fenris
  - 4: accepted: [#800] is deferred to a row that changes `rumi-nurbs` evaluation
  - 5: accepted: the row is "B-rep queries"; E3-10 and E3-11's tessellation goldens go to "Surface mesher" with the "sews and reports" exit clause
  - 6: accepted: the Facts paragraph keeps `build()` widening and `debug_check` only
  - 7: accepted in part: the Change log keeps the rationale and the row's parenthetical points to it; the preamble keeps its one-sentence pattern (every row since C has one there)
  - 8: accepted in part: the signal is rewritten to what is unknown (no depend, fork or own-reader path fits the plan cap) and E1-03 is aimed at `espr` over the AP214 EXPRESS; the question is not asked now: the E1-03 ADR carries it to the user with the plan (an [ADR] item is decided before the code that rests on it)
  - 9: accepted: P's M1 is the leftovers plus E3-07's `step_import` on `bar.step`, as plan [#774]'s M1 was
  - 10: accepted: the verdict covers the oracle half; the plan edits the proposed ADR's Decision (Core; the user approves it with the plan)
  - 11: accepted: the corpus clause leaves the queries row's exit; R5's Plan column gains "Volume mesher"
  - 12: accepted in part: Gmsh's `occ` kernel is the proposed process and the pythonocc env the alternative, bundled into the plan's approval; an oracle's source is the user's (Decision rights), not settled here
  - 13: accepted: counts are per solid, free curves reported separately and excluded, in the E3-06 spec and the row's exit
  - 14: accepted: Facts names row P and its kill criterion

- 2026-10-16 (plan [#774] done, headless): row O done on PR [#786]: O1–O4 green (`rumi-nurbs` curve and surface evaluation allocate independent of the net size, E1-05's budget; a box and a seamed cylinder built as `rumi-brep` entities pass Referential, Euler–Poincaré, loop closure, trim sense, vertex-on-edge and pcurve-on-edge in `rumi-validate`, and an open loop, a missing face, a flipped trim and a vertex moved out of tolerance each fail theirs; debug builds run `rumi_validate::BrepChecks` after `build()` and `move_vertex`, release builds do not). E1-06 approved, ADR-0026 (option 1, a `BrepChecker` taken by `BrepBuilder::new`) and ADR-0027 accepted on [#787]; ADR-0003 accepted at M1's go ([#801]). The only mutator so far is `move_vertex`; `flip_trim`, `remove_face` and `set_trim_curve` wait for a consumer. Left for later rows, filed from reviews: [#799], [#800], [#826] (a release run of `brep_hook` in `scripts/check.sh`, Core), [#832] (E1-06's TrimSense row, Core). `Cargo.toml`, `Cargo.lock`, approved spec E1-05 and `agent_docs/adr/` changed, so `merge.sh` may leave the merge to the user.

- 2026-10-15 (`/roadmap next`, headless): O = B-rep core next, the order as written: N done on PR [#737], and the row kept the ON_Brep port (E1-06, E3-02–E3-04) when N was split from it; it also lands E2-05's debug-build auto-run hook, which F left for the first mutating consumer (review 2026-10-06 finding 4), and gives ADR-0003 its M1 verdict. No kill criterion fired on this pick: PR [#737] needed no paired phos-core PR (OQ-9: phos-core keeps its copy until its own plan switches the call sites); N's `use`-closure signal did not fire (the spec's set moved whole, approved on [#741]). Weighed: no open fail-open bug. One verified bug, [#759] (`basis::derivative` is zeros for the last basis function at the last knot while `value` is 1: the reviewer's evidence against `basis.rs:260`; no caller yet), so O's first milestone takes it with the `rumi-nurbs` hardening O's faces will rely on, [#755] and [#769] (every evaluation copies the whole net, against the E1-05 spec's budget) and [#756] (the `Curve2D`/`Curve3D` duplication the same change removes); the E1-05 spec's corrections [#772] and [#773] go in the same plan, which lists the approved spec as Core, as M did for E8-01 ([#611], [#620]). Promoted: [#604], whose condition fired (PR [#737] appended `11-quirks.md` entries, [#766], without correcting it; `rumi-mcp/Cargo.toml` still has no `[dev-dependencies]`), rides O's first appended quirk entry. Hardening deferred: [#684] (a heal test), [#711] (the node merge; in Facts), [#740] (spec E8-01's kind table; no v2 row lists it). From PR [#737]'s notes, two facts recorded in Facts for later rows: truck-geometry's second partials at degree 3, and the phos-core copy drifting from `e7b5cc4`. Closed as fixed elsewhere: [#747] ([#753] moved A2.4, A2.5 and the four `b_spline.rs` tests, `basis.rs:468`–`:521`, merged in PR [#737]) and the 8 accepted CRs of plan [#729] whose work items merged in PR [#737] without a `Closes` line for the CR: [#742] ([#743]), [#744] ([#746]), [#748] ([#751]), [#749] ([#753]), [#750] ([#752]), [#760] ([#762]), [#763] ([#771]), [#764] ([#765]); [#540] and [#695] stay open, rejected. No review: the pick adds and moves no row. Runner-up: "B-rep core" split again into topology (E1-06, E3-02) and trims and tolerances (E3-03, E3-04); rejected because trims and loops are entities of the model E3-02 ports, so the first half would have no demoable slice: the planner splits milestones, not the row, and escalates as plans [#60] and [#133] did if the plan outgrows the cap. 35 issues deferred: [#684] (the next item editing the heal cut in `rumi-mesh-gmsh`), [#324], [#350], [#358], [#363], [#364], [#365], [#448], [#452] (OQ-12: the next plan listing `scripts/check-immutable.sh`), [#362] (`scripts/lint-predicates.sh`), [#226], [#563], [#530] (the next item with a test that changes `resolve`, `steady_run_with`/`fixed_selection`/`constraints`, or `nodal_stress`), [#511] (the next item with a test that touches `msh.rs`), [#630] (`rumi-mcp/tests/stdio.rs`), [#646] (the next item editing `rumi-mcp`'s `inspect` tool or `open_mesh`), [#645] (`rumi-validate/src/inspect.rs`, a public API), [#466], [#648] (each edits an existing test, ADR-0011: the next plan listing its file with the user's `tests-changed-approved` label), [#542], [#565], [#567] (the next item editing `rumi-ccx`; no row lists it), [#623] (a row that runs many jobs per server), [#740] (the next plan listing spec E8-01 or editing `tools.rs`'s kind map), [#652] (`CLAUDE.md`, Core, the user's), [#94] (a consumer outside rumi reads `VolumeMesh`), [#302] (the next plan listing `rumi-validate`'s coincident-node check, or a mesh on which it is the slowest test; O adds B-rep checkers, not that one), [#696] (the user's Lens 2 decision: a `fragment` order ADR with `tests-changed-approved`, the rim rebuild, or the optical trim or tied contact), [#711] (the next row that relies on `fragment` bonding on the Gmsh path or edits `mesh.py`'s node merge), [#443] (a one-time `cargo clean` per clone, the operator's), [#44] (the human's ADR-0011 verdict), [#79], [#287] (cure's managed lines), [#81], [#87] (CI turned back on).

- 2026-10-15 (plan [#729] done, headless): row N done on PR [#737]: the E1-05 spec approved on [#741]; O1 (`check-tests-touched.sh` fails a moved docstring delimiter) and O2 (`Names` is `io` from every tool) green; O3 and O4 green: `rumi-nurbs` 2D and 3D rational curves and rational surfaces (point and partials to second order) match truck-geometry 0.5 (a dev-dependency) and the closed-form circle and cylinder within `rumi-core::tolerance` constants. Surprise: truck-geometry's `uuder`/`vvder` are wrong on degree-3 surfaces, so O4 compares S_uu and S_vv against a central difference of its first partials (CR [#760], user on [#761]; step 1e-6, CR [#763], user on [#770]). The phos-core half of E3-01 is a phos-core plan the user runs, diffing from the SHA the spec records. Backlog left open: [#740] (E8-01), [#755], [#756], [#759], [#769], [#772], [#773] (E1-05: [#772] and [#773] change an approved spec). The PR touches `Cargo.toml` and `Cargo.lock`, so the user merges it.

- 2026-10-15 (`/roadmap next`, headless): N = NURBS core next: v1 is complete (M done on PR [#665]), so v2 starts with the order as written, but "B-rep core" as written was two plans (E1-05 and E3-01, the NURBS move whose other half is a phos-core plan the user runs; then E1-06 and E3-02–E3-04, the ON_Brep port, about 8 sessions on its own), so it was split: N is the NURBS half and "B-rep core" keeps the port, after N. The pick adds a row, so the roadmap-reviewer ran (below). No kill criterion fired on this pick: PR [#665] needed no paired phos-core PR (OQ-9); no re-export of E1-07 landed (`fixtures/step/` holds 0409431's). M's own signal fired at its M1 and was answered inside the plan (no-go on [#685], CR [#686], go on [#722]): recorded in Kill criteria. Weighed: two verified bugs plan [#659] left, [#719] (a moved Python docstring delimiter exempts code from `check-tests-touched.sh`: fails open, reproduced by the reviewer; `scripts/` is Core) and [#728] (`Names` maps to two error kinds; spec E8-01 says one), so N's first milestone takes them before the E1-05 spec escalation blocks the plan; [#684] (test-only hardening of a heal test) and [#711] (the node merge on every run can hide a failed bond; no fix chosen) are hardening, [#711] recorded in Facts for later rows. The user's decisions N needs are bundled into the spec's one escalation: the spec itself (ADR-0012) and the evaluator's oracle (R5's column has none for NURBS evaluation; proposed: `reference` truck-geometry as a dev-dependency, with the closed-form circle). Closed as fixed elsewhere: the 17 accepted CRs of plan [#659] whose work items merged in PR [#665] without a `Closes` line for the CR: [#667] ([#668]), [#669] ([#671]), [#672] ([#679]), [#673] ([#680]), [#682] ([#683]), [#686] ([#688], [#689], [#690], [#691], [#708]), [#692] ([#694]), [#697] ([#701]), [#698] ([#702]), [#699] ([#703]), [#700] ([#703], [#704]), [#709] ([#712]), [#710] ([#713]), [#715] ([#717]), [#718] ([#720], [#721]), [#723] ([#601], its unskip accepted on [#724]), [#725] ([#727]); [#540] and [#695] stay open, rejected. Runner-up: "B-rep core" unsplit, as written, leaving the split to the planner, which would escalate it as plans [#60] and [#133] did. 35 issues deferred: [#684] (the next item editing the heal cut in `rumi-mesh-gmsh`), [#324], [#350], [#358], [#363], [#364], [#365], [#448], [#452] (OQ-12: the next plan listing `scripts/check-immutable.sh`), [#362] (`scripts/lint-predicates.sh`), [#226], [#563], [#530] (the next item with a test that changes `resolve`, `steady_run_with`/`fixed_selection`/`constraints`, or `nodal_stress`), [#511] (the next item with a test that touches `msh.rs`), [#630] (`rumi-mcp/tests/stdio.rs`), [#646] (the next item editing `rumi-mcp`'s `inspect` tool or `open_mesh`), [#645] (`rumi-validate/src/inspect.rs`, a public API), [#466], [#648] (each edits an existing test, ADR-0011: the next plan listing its file with the user's `tests-changed-approved` label), [#542], [#565], [#567] (the next item editing `rumi-ccx`; no row lists it), [#623] (a row that runs many jobs per server), [#604] (the next appended quirk entry or `rmcp` client dev-dependency), [#652] (`CLAUDE.md`, Core, the user's), [#94] (a consumer outside rumi reads `VolumeMesh`), [#302] (the next plan listing `rumi-validate`'s coincident-node check, or a mesh on which it is the slowest test), [#696] (the user's Lens 2 decision: a `fragment` order ADR with `tests-changed-approved`, the rim rebuild, or the optical trim or tied contact; left out of plan [#659] on [#693]), [#711] (the next row that relies on `fragment` bonding on the Gmsh path or edits `mesh.py`'s node merge), [#443] (a one-time `cargo clean` per clone, the operator's), [#44] (the human's ADR-0011 verdict), [#79], [#287] (cure's managed lines), [#81], [#87] (CI turned back on).

- 2026-10-15: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted: the OQ-9 clause is struck from N's Scope; the "all rows / R3" kill row covers it
  - 2: accepted in part: OQ-11 is out of N's escalation (N's oracle needs no exact arithmetic; OQ-11 stays with "Volume mesher"); E3-01 is restored to "per the E1-05 spec" but keeps a note that its tests follow the spec's oracle, not `rug`, which is LGPL-3.0+ and cannot stand in a backlog row as written
  - 3: accepted: [#684] is deferred to the next item editing the heal cut; N's first milestone keeps [#719] and [#728]
  - 4: accepted: no per-file notice; ADR-0013 Consequences says ELEO's code moves with no relicensing; provenance once in `rumi-nurbs/README.md`
  - 5: accepted: the signal is the `use` closure of the moved set reaching a module outside the known five, or an optical type; the approval clause is struck
  - 6: accepted in part: truck-geometry is the proposed `reference` oracle and the kill row's fallback; it is a dependency, so it is proposed in the spec's escalation for the user, not settled here (Decision rights)
  - 7: accepted: the spec records the surveyed phos-core SHA, `rumi-nurbs/README.md` carries it, and the phos-core plan diffs from it
  - 8: accepted: the 17 CRs close in this run, before the commit and push

- 2026-10-15 (plan [#659] done, headless): row M done on PR [#665]: O1–O3 green (the Cooke STEP as exported meshes through `mesh_step` with a `heal.json` sidecar, Lens 1 and Lens 3 each bonded to the barrel, as one valid mesh; `opt:0`, `opt:1`, `opt:4`, `opt:5` keep their areas as exported within `FACET_SAG`; a negative `h` is `invalid_request` and `inspect` of a non-mesh run is `run_not_found`, spec E8-01). ADR-0025 (heal map) accepted at M1 on the user's go ([#722]). Scope change, CR [#686] (M1 no-go [#685]): every run fragments at an import boolean tolerance, `IMPORT_BOOLEAN` 1 µm, adjustable per request (`boolean_tolerance_mm`), and merges coincident nodes; Gmsh protocol v7. Lens 2 stays dropped: spike CR [#695] found only a smallest-volume-first `fragment` order meshes it, which renumbers surfaces existing tests pin; follow-on [#696]. [#601], [#602], [#603], [#611], [#620], [#647] closed with it. Left for later rows, filed from reviews: [#684] (a heal test edit, ADR-0011), [#711] (the node merge can hide a failed bond), [#719] (`check-tests-touched.sh`, Core), [#728] (`Names` Display error kind). `scripts/`, `agent_docs/adr/`, `agent_docs/oracles/` and approved spec E8-01 changed, so `merge.sh` may leave the merge to the user.

- 2026-10-13 (`/roadmap next`, headless): M = CAD healing next, the order as written: the last v1 row (L done on PR [#586]; v2 is after v1). Its exit criterion needs no decision from the user: Lens 1 and Lens 3 bond by the one method H's probes support (the barrel cut by each lens, then `fragment` with `Geometry.OCCBooleanGlue` 0); Lens 2 stays behind the user's optical-trim or tied-contact decision (ADR-0022), asked only if a milestone needs it. No kill criterion fired: PR [#586] needed no paired phos-core PR (OQ-9); no re-export of E1-07 landed (`fixtures/step/` holds a541054's), so M runs on the Cooke STEP as exported. Weighed: one verified bug, [#601] (`tools.rs:283` maps a negative convection `h` to `unknown_face`; not fail-open), so M's second milestone takes it with [#602] on the same lines (kinds from substring matches on Gmsh stderr and face names) and [#647] (`inspect` on a non-mesh run id gives `io`), whose kinds are spec E8-01 questions: the plan lists the approved spec as Core and settles [#611] and [#620] in the same edit; the healing milestone runs first (it carries the risk the kill row names). Closed as fixed elsewhere: the 21 accepted CRs of plan [#572] whose work items merged in PR [#586] without a `Closes` line for the CR: [#587] ([#588]), [#590] ([#576]), [#591] ([#577]), [#592] ([#605]), [#593] ([#608]), [#594] and [#595] ([#606]), [#613] ([#614]), [#615] ([#580]), [#616] ([#625]), [#617] ([#627]), [#618] ([#628]), [#619] ([#626]), [#629] ([#632]), [#633] and [#634] ([#581]), [#635] ([#636]), [#637] ([#583]), [#638] ([#639]), [#640] ([#641]), [#650] ([#651]); [#540] stays open, rejected. No review: the pick adds and moves no row. Runner-up: B-rep core (v2's first row, R5), which needs the human for E1-05 (the phos-core NURBS survey, OQ-1's scope) before its spec; after M, v1 is complete, so the user may want to run `/roadmap` before the director reaches v2. 32 issues deferred: [#324], [#350], [#358], [#363], [#364], [#365], [#448], [#452] (OQ-12: the next plan listing `scripts/check-immutable.sh`), [#362] (`scripts/lint-predicates.sh`), [#226], [#563], [#530] (the next item with a test that changes `resolve`, `steady_run_with`/`fixed_selection`/`constraints`, or `nodal_stress`), [#511] (the next item with a test that touches `msh.rs`), [#630] (`rumi-mcp/tests/stdio.rs`), [#646] (`open_mesh`: M, if its healing item edits that function), [#645] (`rumi-validate/src/inspect.rs`, a public API), [#466], [#603], [#648] (each edits an existing test, ADR-0011: the next plan listing its file with the user's `tests-changed-approved` label), [#542], [#565], [#567] (the next item editing `rumi-ccx`; no row lists it), [#623] (a row that runs many jobs per server), [#604] (the next appended quirk entry or `rmcp` client dev-dependency), [#652] (`CLAUDE.md`, Core, the user's), [#94] (a consumer outside rumi reads `VolumeMesh`), [#443] (a one-time `cargo clean` per clone, the operator's), [#44] (the human's ADR-0011 verdict), [#79], [#287] (cure's managed lines), [#81], [#87] (CI turned back on). [#302] stays M's conditional absorb.

- 2026-10-13 (plan [#572] done, headless): row L done on PR \[#586\]: O1–O4 green (`rumi` chains mesh → thermal → structural on `bar.step` and matches u = αΔT·x; the three stdio MCP servers `rumi-mcp-mesh`, `rumi-mcp-thermal` and `rumi-mcp-structural` list input schemas and return the CLI's content-hashed run ids, with long calls as `rumi-jobs` jobs; `inspect` gives the regular and right-corner tets' closed-form dihedrals and aspect ratios, with quality as VTK cell data; `docs/agent-guide.md` is held to the tool table by a contract test). E8 exit criterion met: the user watched a fresh agent run the bar from the guide alone and answered go on [#658] (R7). [#369], [#514], [#525], [#568] closed with it; still related: [#94], [#302], [#530], [#563]. Left for later rows, filed from reviews: [#601], [#602], [#603] (changes O1's acceptance test, the user's), [#604], [#611] and [#620] (the approved E8-01 spec, Core), [#623], [#630], [#645], [#646], [#647], [#648] (a test tolerance, ADR-0011), [#652] (`CLAUDE.md` over its 80-line target, Core). `CLAUDE.md`, `Cargo.toml`, `Cargo.lock` and `scripts/` changed, so `merge.sh` may leave the merge to the user.

- 2026-10-12 (`/roadmap next`, headless): L = Agents next, the order as written and the runner-up on record since 2026-10-06 (K done on PR [#496]; its MCP tools wrap the Tet10 mesh and solver APIs K changed, ADR-0024). No kill criterion fired: PR [#496] needed no paired phos-core PR (OQ-9), no re-export of E1-07 landed (`fixtures/step/` holds a541054's) and the user has not decided Lens 2, so "CAD healing" stays last. Weighed: no open verified bug ([#525] is cosmetic today, only `Display` reads sites; [#530]'s one caller in the repo is guarded by `solve_elastic`); both are hardening L's tools would read or call, so L takes [#525] with E4-03's report and weighs [#530]; [#568] (Core doc, CalculiX missing from the subprocess boundary) rides the `CLAUDE.md` line E8-05 adds; [#514] rides E4-03's `vtk.rs` edit; [#94] is re-weighed in L, as plan [#472] asked, before a tool serialises `VolumeMesh`. Closed as fixed elsewhere: the 16 accepted CRs of plan [#472] whose work items merged in PR [#496] without a `Closes` line for the CR: [#520] ([#521]), [#524] ([#526]), [#528] ([#531]), [#529] ([#532]), [#535] ([#536]), [#538] and [#541] ([#539]), [#543] ([#495]), [#544] ([#546]), [#547] ([#548]), [#549] ([#550]), [#551] ([#552]), [#553] ([#557]), [#554] ([#558]), [#555] ([#560]), [#566] ([#571]); [#540] stays open, rejected. ADR header: 0023 and 0024 accepted. Condition for later rows (PR [#496]): `ci.yml` has no CalculiX step; the row that turns CI back on installs both oracles there. No review: the pick adds and moves no row. Runner-up: CAD healing, after the v1 rows as written and waiting on a real export with only interference defects or the user's Lens 2 decision. 22 issues deferred: [#324], [#350], [#358], [#363], [#364], [#365], [#448], [#452] (OQ-12: the next plan listing `scripts/check-immutable.sh`), [#362] (the next plan listing `scripts/lint-predicates.sh`), [#226] (the next item with a test that changes `resolve`'s signature), [#563] (the next item with a test that changes `steady_run_with`, `fixed_selection` or `constraints`), [#511] (the next item with a test that touches `msh.rs`), [#466] (the next plan listing `triplet_run.rs` with the user's `tests-changed-approved` label: its fix deletes assertion lines, ADR-0011), [#542], [#565], [#567] (the next item editing `rumi-ccx`; no row after K lists it), [#443] (a one-time `cargo clean` per clone, the operator's), [#44] (the human's ADR-0011 verdict), [#79], [#287] (cure's managed lines), [#81], [#87] (CI turned back on).

- 2026-10-12 (plan [#472] done, headless): row K done on PR [#496]: O1–O5 green (a Tet10 cantilever under self-weight matches Timoshenko's tip deflection within `CANTILEVER_TIP_REL`; a Tet10 bar held at both ends and heated carries σ_zz = −EαΔT on every tet and every node; `rumi-validate` checks the mid-edge indices without growing its check list; CalculiX 2.23, pinned through micromamba and run as a subprocess by the new `rumi-ccx`, agrees with rumi on the bar and on `triplet.step` within `XCHECK_T` and `XCHECK_U_REL`). ADR-0024 (quadratic tets) accepted at M1. [#35], [#36], [#37], [#223], [#225], [#235], [#236], [#241], [#242], [#270], [#311] closed. Left for later rows, filed from reviews: [#511], [#514], [#525], [#530], [#542], [#563], [#565], [#567], [#568] (`CLAUDE.md`'s subprocess boundary and layout omit CalculiX, Core); still related: [#94], [#226], [#302], [#466]. `CLAUDE.md`, `Cargo.toml`, `Cargo.lock`, `agent_docs/adr/` and `agent_docs/oracles/` changed, so `merge.sh` may leave the merge to the user.

- 2026-10-12 (`/roadmap next`, headless): K = Bending accuracy next, the order as written (independent of R3; its lens-assembly cross-check has `triplet.step`, row J done on PR [#461]). No kill criterion fired: PR [#461] needed no paired phos-core PR (OQ-9), and no re-export of E1-07 landed (`fixtures/step/` holds a541054's), so "CAD healing" stays last. Weighed: no open verified bug. [#94] (`VolumeMesh` regions, a public API) rides K's Tet10 change to `VolumeMesh`, a CR either way; the `mount.rs`, `rumi-fem`, `rumi-materials` and `rumi-validate` issues deferred on 2026-10-11 to this row are its absorbs, and [#466] (`rumi-structural/tests`) joins them. Closed as moot: [#275] (`Site::Node` is constructed at `crates/rumi-validate/src/mesh.rs:175` and `topology.rs:84` since plan [#252] M2). PR [#461]'s gate-time note (every full gate runs the 1 mm triplet solve) is a condition on K's cross-check run. No review: the pick adds and moves no row. Runner-up: Agents (R7): its MCP tools (E8-02, E8-03) wrap the mesh and solver APIs Tet10 changes, so the API change goes first. 16 issues deferred: [#448], [#365], [#363], [#358], [#350], [#364], [#452], [#324] (OQ-12: the next plan listing `scripts/check-immutable.sh`), [#362] (the next plan listing `scripts/lint-predicates.sh`), [#369] (the next plan listing `scripts/tests/no-temp-dir-roots.test.sh` or `rumi-jobs`), [#443] (a one-time `cargo clean` per clone, the operator's), [#44] (the human's ADR-0011 verdict), [#79], [#287] (cure's managed lines), [#81], [#87] (CI turned back on).

- 2026-10-12 (plan [#453] done, headless): row J done on PR [#461]: O1–O3 and O5 green (a thermal then structural run on `triplet.step` matches uniform heating's free expansion on every node; the 1 mm run with 6061-T6 and N-BK7 writes ADR-0018 exports with `T_K` and `u_mm` on `opt:0`–`opt:5` and balances its heat flow; `FieldExport` rejects a `version` other than 1; the optical faces are phos-core's interface indices, ADR-0023). O4 accepted on the user's go ([#470]) without a phos-core reader, which phos-core has no row for. [#130], [#154], [#437], [#440] fixed; [#132] superseded. Left for later rows: [#466] (a shared `assert_keys`), [#94], [#302]. `Cargo.toml` and `Cargo.lock` changed (a path dev-dependency), so `merge.sh` may leave the merge to the user.

- 2026-10-11 (`/roadmap next`, headless): J = Lens assembly run next, the order as written. No clean re-export of E1-07 landed after the user's 2026-10-11 answer (`fixtures/step/` still holds a541054's), so J runs on `triplet.step` (ADR-0022; row I done on PR [#434]); the "I / R3" kill criterion did not fire (O1: all three lenses bond). Weighed: no open verified bug. [#448] (more wrapped forms past `islit`) fails open on no form in `crates/` that an assertion reads today and joins OQ-12; [#452] (a test for a longer label name) and [#443] (old per-pid dirs, a one-time `cargo clean`) are nits; [#437], [#440] ride J when it edits `triplet.rs` (the `opt:` numbering phos-core expects, PR [#434]'s note), as plan [#422] left them. Closed as fixed elsewhere: [#444] (the rejected CR; [#431] merged in PR [#434] with its files written through the Write tool, as [#344] was). The `gh` colour quirk from PR [#434] goes to Facts for later rows. No review: the pick adds and moves no row. Runner-up: a gate row batching the `check-immutable.sh` gaps ([#350], [#358], [#363], [#365], [#448], [#364], [#452], [#324], [#362]), which needs OQ-12's answer first (ast-grep is a dependency, the user's) and no form in the tree trips them. 26 issues deferred: [#448], [#365], [#363], [#358], [#350], [#364] (OQ-12: the next plan listing `scripts/check-immutable.sh`), [#452], [#324] (the same plan: a test case, and an actor check that needs a design), [#362] (the next plan listing `scripts/lint-predicates.sh`), [#369] (the next plan listing `scripts/tests/no-temp-dir-roots.test.sh` or `rumi-jobs`), [#443] (a one-time `cargo clean` per clone), [#270], [#275], [#311] (the next plan listing `crates/rumi-validate`: J if it takes [#302], else Bending accuracy), [#223], [#225], [#226], [#235], [#236], [#241], [#242] (the next plan listing `mount.rs`, `rumi-fem` or `rumi-materials`: Bending accuracy, after J), [#44] (the human's ADR-0011 verdict), [#79] (cure's site-build line), [#287] (cure's follow-up carrying the hook's exemptions into the managed `workflow.md`), [#81], [#87] (CI turned back on).

- 2026-10-11 (plan [#422] done, headless): row I done on PR [#434]: O1–O4 green (`triplet.step` meshes as one conformal, valid mesh with each lens bonded to the barrel on its seat annulus only; each `opt:k` face meshes at its spherical cap's area within `tolerance::FACET_SAG`; no test names its run dir with `process::id()`; `check-immutable.sh` fails an edited `vec!`-, `&`- or newtype-wrapped expected value, and only a label named `tests-changed-approved` excuses it). ADR-0022 accepted at M1's verdict (the user's go on [#441]). Left for later rows: [#437], [#440] (triplet tests), [#443] (old per-pid dirs), [#448] (OQ-12), [#452]. `scripts/` changed, so `merge.sh` may leave the merge to the user.

- 2026-10-11 (`/roadmap next`, headless): I = Triplet fixture next: "CAD healing prototype" renamed to what it builds, since H's ADR-0022 picked the scripted triplet fixture (the director's pick, pre-authorized by the user, 2026-10-11); the healing row "CAD healing" added last in v1 (ADR-0022: healing on the Gmsh path is not v1; the user asked for the row on 2026-10-11), starting from the interference cut and the orphan quirk, with Lens 2 behind the user's trim or tied-contact decision. R3's oracle changed with the pick (the review's finding 9): the scripted triplet, with a `closed-form` spherical-cap area per optical face, instead of the Onshape STEP, which v1 does not mesh; the user's pre-authorization of a synthetic fixture covers it, and this line names it for the push. No re-export of E1-07 landed (`fixtures/step/` holds a541054's), so "Lens assembly run" follows I on the triplet and settles [#132]. Weighed: [#349] is a verified gate gap that fails open on a form the tree has (`mount.rs:198`'s `vec!` expected value edits past `check-immutable.sh`), so I takes it, as D, E and G did with the previous plan's bugs, after the fixture milestone (the review: the fixture carries the risk); [#324]'s label match rides on the same lines, its actor check stays cut. The four awk-lexer gaps with no form in the tree ([#358], [#363], [#365], [#350]) wait on OQ-12 (patch, or ast-grep: a dependency, the user's). I's fixture test joins the `rumi-mesh-gmsh` tests, so it absorbs [#368], [#153], [#370], [#379], and [#405] (one quirk entry); [#154] goes to "Lens assembly run" with [#130]. Runner-up: Bending accuracy (independent of R3; its lens-assembly cross-check has the triplet to run on after "Lens assembly run"). 22 issues deferred: [#358], [#363], [#365], [#350] (OQ-12); [#362], [#364] (the next plan listing `scripts/lint-predicates.sh` or `scripts/check-immutable.sh` beyond [#349]); [#369] (the next plan listing `scripts/tests/` or `rumi-jobs`); [#270], [#275], [#311] (the next plan listing `crates/rumi-validate`); [#223], [#225], [#226], [#235], [#236], [#241], [#242] (the next plan listing `mount.rs`, `rumi-fem` or `rumi-materials`: Bending accuracy); [#44] (the human's ADR-0011 verdict); [#79], [#287] (cure's managed lines); [#81], [#87] (CI turned back on).

- 2026-10-11: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted in part: I's gate milestone is [#349] and [#324]'s label match; [#362] is `lint-predicates.sh`, deferred; the four lexer gaps go to OQ-12 (with 11)
  - 2: accepted for [#369] (`scripts/tests/` and `rumi-jobs`), deferred; rejected for [#370]: its fix is `remove_dir_all` at the end of the meshing tests, the tests I's fixture test joins
  - 3: rejected: the user asked for a healing row after "Lens assembly run" (2026-10-11 answers, PR [#388]); it stays last in v1 with its ADR-0022 note. Accepted for the kill clause: "Lens 2 reached with no decision" cannot fire, struck
  - 4: rejected: the table keeps fired and cleared signals as one line, as the G and "Lens assembly run" rows do (review 2026-10-11 finding 6)
  - 5: rejected: the user's 2026-10-11 answer makes "Lens assembly run" eligible on a clean re-export; dropping that path is the user's
  - 6: accepted: planar annular seats only, rim at a clearance well above tolerance; the fixture milestone runs first
  - 7: accepted: the signal is a planar-seat triplet that does not bond; the ask is cut or continue, tied contact stays with the healing decision
  - 8: accepted: `closed-form` spherical-cap area per optical face, a `rumi-core::tolerance` constant
  - 9: accepted: R3's oracle is the scripted triplet; the user's pre-authorization is cited and the Change log names the change for the push
  - 10: accepted: `triplet.py` takes the Cooke's measured radii and z ranges
  - 11: accepted as OQ-12, not an ADR: no plan takes the lexer gaps yet; the next one that does raises it

- 2026-10-11 (plan [#381] done, headless): row H done on PR [#388]: `agent_docs/knowledge/12-cad-healing.md` names, per defect, the method and its probe: Lens 1 and Lens 3 interference heals (barrel cut by each lens, then `fragment` with `OCCBooleanGlue` 0; `Geometry.ToleranceBoolean` from 1e-3 mm also passes); Lens 2's rim and contact have no passing method that keeps the optical faces, and the methods do not compose (the rim ring removes the contact). ADR-0022 `proposed` picks the scripted triplet fixture for v1, healing as a later row; the director takes it (pre-authorized by the user, 2026-10-11), so "CAD healing prototype" accepts the ADR and builds `fixtures/step/triplet.py`. Left for later rows: [#405] (quirk wording).

- 2026-10-11: review (roadmap-reviewer, claude-fable-5-1)

  - 1: rejected: the user keeps the dirty-CAD taxonomy, each method cited and marked unprobed, to frame the later healing row
  - 2: accepted: H cites the 2026-10-09 probe (`11-quirks.md`) and probes only `Geometry.Tolerance`, `ToleranceBoolean`, `OCCBooleanGlue` and a rim cut
  - 3: accepted: no MPC machinery exists (ADR-0019 rules MPCs out); tied contact stays in the ADR's options on paper, with its solver cost, at the user's choice
  - 4: accepted: `tools/oracle-occt` does not exist; struck, Gmsh's `occ` namespace reaches OCCT's healing
  - 5: rejected in part: the user keeps the spike first, slimmed; the scripted triplet fixture (as `two_slab.py`) is the ADR's alternative, which the director may take at H's end; "Lens assembly run" cut to its remaining work
  - 6: accepted: the "Lens assembly run / R3" kill row cut to "Superseded 2026-10-11 by H"
  - 7: accepted: the fallback is decided at H's end; the prototype's exit criterion and verdict split by the ADR's pick
  - 8: accepted: imprint is `fragment`; one probe, `occ.cut` then `fragment` with `OCCBooleanGlue`
  - 9: accepted: the backlog item is E4-14 (Gmsh path), not E3; `04-meshing.md` is left alone

- 2026-10-11 (`/roadmap`, user): H = "CAD healing spike" next, then "CAD healing prototype", both before "Lens assembly run"; backlog E4-14 added. The user replaced the `wait` on [#380]: real CAD exports will look like E1-07's (the a541054 re-export still fails: Lens 2's rim, Lens 1 and Lens 3 overlap the barrel, Lens 2 touches nothing), so heal rather than wait. Answers: H is next now; its output is `agent_docs/knowledge/12-cad-healing.md` and a `proposed` ADR; tied contact on paper only, in the ADR's options; two plans (the spike, then a prototype whose M1 gives the ADR its verdict); probe the file's three defects (only what the 2026-10-09 probe did not try) and list the other dirty-CAD classes, marked unprobed; the director may take the easier case (a cleaned or synthetic fixture, healing as a later row) without asking, at H's end or as the prototype's kill criterion; a clean re-export landing meanwhile does not stop the spike and makes "Lens assembly run" eligible right after H.

- 2026-10-09 (`/roadmap next`, headless): no row `next`: the user's `wait` on [#380]. The re-export the "Lens assembly run / R3" signal waits for has not landed: commit a541054 (2026-10-09, "Lens edge faces in contact with barrel to simulate gluing", 90 changed lines of the STEP) was probed with Gmsh 4.15.2 (posted on [#132]): Lens 2 is unchanged and still fails at its rim; Lens 1 (r 12.43 mm) and Lens 3 (r 9.81 mm) now overlap the barrel wall (outer r 12.05 mm), so `fragment` carves Lens 1 and the barrel into two volumes each and `generate(3)` fails on a seam edge; Lens 2 shares no face with the barrel. The director idles until the next push to `main`, when one `/roadmap` run re-probes the file and marks "Lens assembly run" `next` if it meshes and bonds (no second escalation for the same signal; the kill-criterion row says so). Closed as fixed elsewhere: [#366], [#373], [#345], [#347], [#344] (work items [#372], [#374], [#375], [#339], [#338] and the lint's direct awk pass, merged in PR [#343]). 29 issues deferred: the gate gaps and hardening [#349], [#358], [#363], [#365], [#364], [#350], [#362], [#324] (the next row's first milestone, whichever it is); the `rumi-mesh-gmsh` and `target/tmp` nits [#368]–[#370], [#379], [#153], [#154] ("Lens assembly run"); [#223], [#225], [#226], [#235], [#236], [#241], [#242] (the next plan listing `mount.rs`, `rumi-fem` or `rumi-materials`); [#270], [#275], [#311] (the next plan listing `crates/rumi-validate`); [#44], [#79], [#287], [#81], [#87] keep their conditions. No review: the pick adds and moves no row.

- 2026-10-09 [#380] (user): wait. No pick until a re-export of E1-07 that meshes and bonds each lens to the barrel lands ([#132]); the director idles on the repo meanwhile.

- 2026-10-09 (`/roadmap next`, headless): waiting on [#380]. The "Lens assembly run / R3" kill criterion fired: row G ended and no re-export of E1-07 has landed (`fixtures/step/` holds the one Onshape export, commit 0409431; nothing on [#132] since the Gmsh probe), so the pick is the user's. Asked: Bending accuracy next without its lens-assembly cross-check (recommended, the runner-up on record; `ccx` is still not installed, so the bar cross-check is its last milestone, [HUMAN]), Agents, the run on the file as exported (drop Lens 2, mount each floating lens), or wait. Weighed for the pick run: plan [#336] left four fail-open gate gaps with reviewer scratch runs, [#349], [#358], [#363], [#365] (no form in `crates/` trips them today; [#364] needs local tampering, [#350] fails closed, [#362] is the lint's rustfmt form); they open the chosen row's first milestone, as D, E and G did with the previous plan's bugs, with [#324], [#368]–[#370], [#379] riding by churn. [#366], [#373], [#345] are settled by PR [#343] (work items [#371], [#372], [#376], [#339] merged without a `Closes` line), to close as fixed elsewhere at the pick. The `rumi-structural`, `rumi-fem`, `rumi-materials` deferrals ([#223], [#225], [#226], [#242], [#235], [#236], [#241]) are absorbed if Bending accuracy is picked; the `rumi-validate` ones ([#270], [#275], [#302], [#311]) and the conditioned ones ([#44], [#79], [#81], [#87], [#287]) keep their conditions.

- 2026-10-09 (plan [#336] done, headless): row G done on PR [#343]: O1–O7 green (`check-immutable.sh` fails an edited literal expected value above an unchanged assertion; `check-immutable.sh` and `lint-predicates.sh` fail when awk or grep breaks; the parsers hold on the [#252] review's forms; `{"glass:top": [5, 5, 50.0001]}` names the top face through `tolerance::PROBE`; two solids whose names end alike, or a solid named `gmsh:<n>`, are `Error::RegionName`; `open_mesh` names a missing file; tests root under `target/tmp`). `scripts/` changed, so `merge.sh` may leave the merge to the user. Left for later rows, filed from reviews: [#349], [#350], [#358], [#362]–[#365] (gate parser edges), [#368]–[#370], [#379] (`rumi-mesh-gmsh` tests, `target/tmp` run dirs, doc wrapping). "Lens assembly run" still waits on a re-export of E1-07 that meshes and bonds ([#132]).

- 2026-10-09 (plan [#336] published, headless): G split on the user's answer "split" on [#337]. The Gmsh 4.15.2 probe of `Cooke Triplet Barrel Demo.step` (plan [#336], Ground truth; posted on [#132]): Lens 2 does not mesh with any tried setting, no lens shares a face with the barrel, and `Image Plane` is a reference disc. G keeps its gate and face-map milestones and is active; the run, E1-07's agent half, E0-05, phos-core reading the export, [#130] and [#94] move to the new row "Lens assembly run" after G, with a kill criterion. The plan cut [#324], [#153] and [#154] from G's scope; [#302] moves with the run.

- 2026-10-09 (`/roadmap next`, headless): G = Lens assembly next, the order as written (the user on [#335]). The E1-07 STEP landed the same day, after the escalation opened (commit 0409431, `fixtures/step/Cooke Triplet Barrel Demo.step`: Onshape AP242, solids `Barrel`, `Lens 1`–`Lens 3`, `Image Plane`, 26 unnamed faces, 40 `Curve N` sketch products, no spacers or retaining ring, spaces in the name), so the "G / R3" kill criterion is cleared and G runs on the real STEP from its second milestone; [#132] stays open for E1-07's agent half (`faces.json`, `fixtures/README.md`). Weighed: two verified bugs fail open in the gate `merge.sh` relies on, [#327] and [#333], so they open G's first milestone, as D and E did with the previous plan's bugs, with the same-file hardening [#328], [#331], [#332], [#334], [#324] and [#284], [#285] absorbed by churn. [#303] joins [#114] and [#212] (the same temp-dir pattern). [#287] is not absorbed: `agent_docs/agents/workflow.md` is cure's managed copy. No review: the pick adds and moves no row. Runner-up: Bending accuracy (Tet10 for the bending-dominated barrel; [#37] needs `ccx` installed, which the director's Mac lacks, and the assembly, which G now provides). 16 issues deferred: [#44] (the human's ADR-0011 verdict), [#79] (a workflow-level line), [#81], [#87] (CI turned back on), [#287] (cure's follow-up carrying the hook's exemptions into the managed `workflow.md`), [#223], [#225], [#226], [#242], [#235], [#236], [#241] (the next plan listing `mount.rs`, `rumi-fem` or `rumi-materials`: Bending accuracy, after G), [#270], [#275], [#302], [#311] (the next plan listing `crates/rumi-validate`; G's planner takes [#302] if the coincident-node check is the slowest test on the Onshape STEP).

- 2026-10-09 [#335] (user): assembly. "Lens assembly" is next as written; Bending accuracy and Agents follow it.

- 2026-10-09 (`/roadmap next`, headless): waiting on [#335]. The "Lens assembly / R3" kill criterion fired again: row F ended and E1-07 has not landed (`fixtures/step/` holds `bar`, `sphere` and `two_slab`; [#132] has only the orchestrator's M1 and M3 checks), so the pick is the user's. Asked: Bending accuracy next without its lens-assembly cross-check (recommended, the runner-up on record; `ccx` is not installed and Homebrew has no formula, so the bar cross-check is its last milestone), Agents, Lens assembly's fixture-free first milestone then block on [#132], or wait. Weighed for the pick run: F left two verified bugs that fail open in the gate `merge.sh` relies on, [#327] (an edited `let want = ...` above an unchanged assertion passes `check-immutable.sh`) and [#333] (both gate scripts exit 0 when awk or grep breaks); they open the chosen row's first milestone, as D and E did with the previous plan's bugs, with the same-file hardening [#328], [#331], [#332], [#334], [#324] and the `check-tests-touched.sh` items [#284], [#285], [#287] absorbed by churn. [#270], [#275], [#302], [#303], [#311] (`rumi-validate`) are hardening and nits for the next row touching that crate; the older deferrals keep their conditions.

- 2026-10-09 (plan [#252] done, headless): row F done on PR [#266]: O1–O6 green (`open_mesh` refuses a wrongly wound mesh; the three Gmsh fixtures pass orientation, conformity, manifoldness, watertightness and Euler, and a test-built mesh breaking each fails it, named; the report gives the dihedral histogram; `scripts/lint-predicates.sh` fails a raw sign test of a predicate quantity; `scripts/check-immutable.sh` fails a changed assertion, tolerance or fixture without `tests-changed-approved`; `check-tests-touched.sh a..` reads HEAD). ADR-0021 added (wiring the checks into `validate` changed two M1 assertions, the user on [#290]). `CLAUDE.md` and `scripts/check.sh` changed, so `merge.sh` leaves the merge to the user. Left for later rows, filed from reviews: [#270], [#275] (unused `rumi-validate` derives), [#302] (quadratic coincident-node window), [#303] (a test's temp dir), [#284], [#285], [#287] (`check-tests-touched.sh` parsing), [#311] (`Dihedral::degrees()` uncalled), [#324] (who set `tests-changed-approved`), [#327] (expected values outside assertions), [#328] and [#331]–[#334] (lint and immutability-diff parser hardening). `fixtures/step/` still has no E1-07 STEP ([#132]).

- 2026-10-06 (`/roadmap next`, headless): F = Harness next, moved ahead of "Lens assembly" by the user's answer on [#251] (E1-07 has not landed; "Lens assembly" follows F). F is cut to the Gmsh-path harness on the review below: E2-06 goes to "Volume mesher" and E4-03 to "Agents", so F needs nothing from the human. Weighed: no verified bug fails open; [#235]'s premise is wrong on the Gmsh path (`read_msh` rejects a non-positive tet through `orient3d`, `crates/rumi-mesh/src/msh.rs:128`), so it is hardening for meshes built in code and waits for the next `rumi-fem` plan. F absorbs [#125] and [#128] (F owns `scripts/`; PR [#203] notes `check-tests-touched.sh` refuses a source diff with no added `#[test]`). Found while weighing: R4's reference `rug` is LGPL-3.0+, which `deny.toml` denies and the clean room forbids linking; OQ-11 (default `num-rational`) asks the user before E2-06 is scoped. [#212] joins [#114] in "Lens assembly". Closed as fixed elsewhere: [#237], [#243], [#249] (work items [#238], [#244], [#250] merged in PR [#203]). The "Lens assembly / R3" kill criterion stays and now asks "wait, or pick a row" when F ends with no STEP. Runner-up: Bending accuracy (Tet10 for the bending-dominated barrel and ring; [#37] needs CalculiX installed and the lens assembly for its cross-check). 12 issues deferred: [#223], [#225], [#226], [#241], [#242], [#236] (the next plan listing `mount.rs`, `rumi-materials` or `rumi-structural`), [#235] (the next `rumi-fem` plan), [#212] (cited by "Lens assembly"), [#44] (the human's ADR-0011 verdict), [#79] (a workflow-level line), [#81], [#87] (CI turned back on).

- 2026-10-06: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted: E2-06 moves to "Volume mesher", its only consumer; R4's Plan column names both rows
  - 2: accepted for the Delaunay check ("Volume mesher"); rejected for the quality histograms: a sliver Gmsh accepts is the one v1 mesh defect a solver swallows, and Gmsh's own number stays in the subprocess, not the gate
  - 3: accepted: E4-03 goes to "Agents" with E8-02's `inspect`
  - 4: accepted: F ships the trait, report and checkers, run once after `open_mesh`; the auto-run hook lands with "B-rep core"
  - 5: accepted: [#236] deferred with the materials issues
  - 6: rejected: Closing issues has no duplicate case while the issue carrying the scope is open; F's one item closes both through the PR
  - 7: accepted: the [#235] sentence and exit clause dropped; [#235] deferred, not closed: a mesh built in code (tests, the v2 mesher) still bypasses `read_msh`
  - 8: accepted through 1: F needs nothing from the human
  - 9: accepted: the ask no longer calls either row fixture-free
  - 10: accepted: "`rug` is LGPL-3.0+"; R4's oracle marked pending OQ-11, not changed (the user's)
  - 11: accepted: OQ-11's default is `num-rational`'s `BigRational::from_float` plus a cofactor determinant, a dev-dependency the user approves with the answer
  - 12: accepted: F's orchestrator checks `fixtures/step/` at each milestone and notes the STEP on [#132]
  - 13: accepted: OQ-11 added; F's cell cut to its items

- 2026-10-06 [#251] (user): harness. Harness is next (R4), the runner-up on record; "Lens assembly" follows it.

- 2026-10-06 (`/roadmap next`, headless): waiting on [#251]. The "Lens assembly / R3" kill criterion fired: row E ended and E1-07 has not landed (`fixtures/step/` holds `bar`, `sphere` and `two_slab`; [#132] has no reply), so the pick is the user's. Asked: Harness next (recommended, the runner-up on record), Bending accuracy, Lens assembly's fixture-free first milestone then block on [#132], or wait. Weighed for the pick run: no verified bug fails open ([#225] fails closed with a wrong message; [#235] needs an inverted tet Gmsh does not produce, and Harness's mesh checkers would guard it); the rest of E's leftovers ([#212], [#223], [#226], [#241], [#242], [#236]) are hardening and nits for the rows that next touch their files; [#237], [#243], [#249] are accepted CRs whose work items merged in PR [#203] without a `Closes` line, to close as fixed elsewhere at the pick.

- 2026-10-06 (plan [#186] done, headless): row E done on PR [#203]: O1–O7 green (a convective tag's flow excludes the fixed flow at a shared edge, a non-finite u fails as `elastic solve`, a UTF-8 face name survives a Latin-1 locale, kinematic 3-2-1 and face-name mounts match closed form, nodal stress averages per region, 6061-T6 looks up its cited record). `CLAUDE.md` and `.github/workflows/` changed, so `merge.sh` leaves the merge to the user. Left for later rows, filed from reviews: [#223], [#225], [#226] (`mount.rs` nits), [#235] (`nodal_stress` weights by signed volume), [#241] (exact, case-sensitive material lookup), [#242] (`material_per_tet` wrapper).

- 2026-10-06 (plan [#186], [#198]): OQ-10 answered by value (user on [#187], ADR-0020). Row E's exit criterion "E2-03 resolve test green" becomes "6061-T6 looks up its cited record (O7)"; the "E / R3" kill criterion (E2-03's resolve test fails) is removed as answered; E2-03 loses its glass records, TOML loader and catalog-resolve test.

- 2026-10-06 (`/roadmap next`, headless): E = Lens mounts and materials next, the order as written (the row the user split from D on [#134]). No kill criterion fired: E1-07 has still not landed ([#132] has no reply; `fixtures/step/` holds `bar`, `sphere` and `two_slab`), and the "Lens assembly" criterion asks only when E ends, so E's planner orders fixture-free items only (all of E). Weighed: three verified bugs come first, as E's first milestone: [#175] (a convective tag's reported flow mixes in fixed flow at shared nodes, which a mount on a convective face hits; PR [#144]'s note), [#184] (a non-finite `u` reported as an element stress failure), [#159] (a UTF-8 face name silently mis-named under a non-UTF-8 locale, the mis-name plan [#133]'s O1 forbids; [#158] is the same fix), with [#160] and [#152] on the same lines of `mesh.py`. Churn: E rewrites `rumi-fem`'s assembly, `rumi-structural` and `rumi-thermal`, so it absorbs [#166], [#172], [#167], [#179], [#185]; the Core doc lines [#183] (`CLAUDE.md`), [#165] (`CONVENTIONS.md`) and [#98] (`CLAUDE.md`, `ci.yml` comment) ride it, listed in the plan as C and D did for Core files (`CLAUDE.md` and `.github/workflows/` are `merge.sh` security triggers, so the user merges E's PR). The `rumi-mesh-gmsh` `lib.rs` and `rumi-mesh` export-test nits [#145], [#153], [#154] go to "Lens assembly", which rewrites those files. Runner-up: Harness, independent of E and needing nothing from the human; it moves up if E1-07 has not landed when E ends (kill criterion). 6 issues deferred: [#44] (the human's ADR-0011 verdict), [#79] (a workflow-level line), [#81], [#87] (wait for CI turned back on), [#125], [#128] (one `scripts/check-tests-touched.sh` bug, no caller hits it; the next plan listing the file).

- 2026-10-06 (plan [#133] done, headless): row D done on PR \[#144\]: O1–O4 green (face-map errors name the face, non-finite export values fail, convection sphere and bimaterial element stresses match closed form). Left for later rows: [#175] (a convective tag's reported flow mixes in fixed flow at shared edge nodes, which a mount on a convective face will hit), [#183] (`CLAUDE.md` and ADR-0014 omit element stress, Core), [#165] (`CONVENTIONS.md` units, Core), [#166] (negative h accepted); the rest are cleanups ([#145], [#152]–[#154], [#159], [#160], [#167], [#179], [#184], [#185]). E1-07 has still not landed.

- 2026-10-06 (`/roadmap next`, headless): D = Lens loads next, the order as written, with the face-map bugs plan [#60] left as its first milestone. Weighed: [#104] is a verified bug that fails open (a repeated `faces.json` name exits 0 and names the wrong face), so bugs come first; [#105], [#106], [#103], [#102] and [#131] sit in the same code. The rest of that hardening ([#93], [#91], [#108], [#114], [#118], [#119]) bites only on the Onshape STEP and opens "Lens assembly"; [#130] waits for phos-core's reader there (ADR-0018 puts the version check in the reader). A hardening row "D" drafted before the review was dropped on its findings 1–3. Runner-up: Harness, independent and needing nothing from the human; a kill criterion now asks the user for it if E1-07 has still not landed when D ends (`fixtures/step/` holds `bar.step` and `two_slab.step`; the export is asked on [#132]). D absorbs [#99], [#92], [#113], [#107], [#116] (churn: E2-03 and its tests rewrite their files). [#83] fixed here: row C and E3-09 said face names come from STEP. 7 issues deferred: [#125], [#128] (one `scripts/` bug, two issues, no caller hits it), [#98], [#87], [#81] (wait for CI turned back on, or a plan listing `CLAUDE.md`), [#79] (a workflow-level line), [#44] (the human's ADR-0011 verdict). ADR header: 0016 and 0018 accepted; E7-03 marked done.

- 2026-10-06: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted: [#130] leaves D; the version check is phos-core's reader's (ADR-0018). Deferred to "Lens assembly", not closed: closing needs the reader's test as evidence
  - 2: accepted: [#107] and [#116] go with E2-03's resolution item
  - 3: accepted: the hardening row is dropped; [#104]–[#106], [#103], [#102] open "Lens loads" (now D), the Onshape-only items open "Lens assembly"
  - 4: accepted: kill criterion on "Lens assembly" for E1-07; Harness is the runner-up
  - 5: accepted: "issues close on the PR" replaced by the probe-point test on `two_slab.step`
  - 6: accepted: E7-03 marked done, Deps dropped
  - 7: accepted: [#93]'s rule (error or full-path fallback) is picked on the real STEP
  - 8: accepted: [#102] and [#118] pinned to the options that edit no assertion
  - 9: accepted: [#132] opened for E1-07; "Lens assembly" cites it instead of [#61]

- 2026-10-06 (plan [#60] done, headless): row C done on PR [#74]: O1–O3 green against closed form and ADR-0018. Left for later rows: [#93] (`region_name` merges parts whose names end alike, which the lens assembly will hit), [#116] (per-region resolution duplicated), [#130], [#131] (export version and NaN hardening), [#128] (`scripts/`, Core). E1-07 has still not landed.

- 2026-10-05 (`/roadmap next`, headless): C = Sample assembly to phos-core next, the order as written. The E1-07 STEP has not landed (`fixtures/step/` holds `bar.step` only), so the planner escalates the export and orders the fixture-free items first. Runner-up: Harness, independent of C and with no human dependency; it moves up if the export stalls. Backlog weighed: no verified bug fails open ([#46] fails closed, the hook and `a..b` forms work); C absorbs [#45]–[#47], [#51], [#52], [#54]–[#58] (churn: its items touch their files); 1 issue deferred ([#44], the human's ADR-0011 verdict on PR [#34]). ADR-0016's `ruststep` note added to Facts for later rows.

- 2026-10-05 (plan [#25]): row B done. MMS orders, rod and gravity column met; ADR-0016 accepted (in-house on faer, CalculiX as the external oracle). Backlog from its reviews: [#44]–[#47], [#51], [#52], [#54]–[#58].

- 2026-10-04 approval (user): roadmap approved after the two groups and the E9 move.

- 2026-10-04: aurora renamed phos-core (`ELEOptics/phos-core`, crates `phos_*`); phos is the GUI over phos-core and rumi (ADR-0017). Names outside this Change log updated; entries below keep "aurora".

- 2026-10-04: review (roadmap-reviewer, claude-fable-5-1)

  - 1: accepted (user): R5 and R6 rows move to a "rumi v2" group in this file
  - 2: accepted (user): E9 moves to phos
  - 3: accepted (user): the corpus (E1-08) goes with v2's Volume mesher row
  - 4: accepted
  - 5: accepted: answered OQs cut to one line, ids kept (ADRs cite them)
  - 6: accepted
  - 7: accepted
  - 8: accepted
  - 9: accepted: E4-11 and E4-12 move to Volume mesher
  - 10: accepted: E3-09 v1 reads Gmsh `$PhysicalNames`, depends on E4-04
  - 11: accepted
  - 12: accepted: the plan sets the tolerances; no numbers invented here
  - 13: accepted
  - 14: accepted
  - 15: accepted
  - 16: accepted
  - 17: accepted
  - 18: accepted
  - 19: rejected: one MCP binary supersedes ADR-0008 in part, a user decision; the Agents planner raises it
  - 20: accepted

- 2026-10-04 round 3 (user): [#37] stays in Bending accuracy; the FEA agreement is that row's exit (bar and lens assembly), not R3's.

- 2026-10-04 round 2 (user): the E1-07 lens-assembly STEP exists before plan [#25] ends, so sample assembly stays next after B; no date or external deadline; pre-mortem: numbers disagreeing with commercial FEA and painful aurora integration (kill criterion added on paired PRs); no general overrun criterion.

- 2026-10-04 round 1 (user): Outcomes oracle column approved as drafted; [#35]–[#37] form one "Bending accuracy" row after sample assembly; default Decision rights kept; row order aurora-first as drafted.

- 2026-10-04: migrated from `agent_docs/roadmaps/rumi.md` (issue [#1]) into this file, the workflow 87bcd07 roadmap. Old rows R1–R7 become outcomes R1–R7 with oracles; plan rows take letters (A = plan [#4], B = plan [#25]) and one plan each (R5 and R6 split); [#35]–[#37] get the "Bending accuracy" row; measurable risks become kill criteria; plan [#25]'s roadmap edit (below) carried over from its branch.

- 2026-09-27 (plan [#25]): R2 active, scoped to MMS order, the rod-with-generation and gravity-column closed forms, and full E1-01 and E1-04. E2-03, E6-03, E6-04 and the rest of E5-05 move to R3 (scoped against the lens assembly); cantilever, constrained bar and Tet10 wait for a later row.

- 2026-09-26 (plan [#4]): R1 done. Its exit criterion said "green in CI"; CI does not gate (no runners, no paid minutes; human), so the analytic bar tests are green in the local `scripts/check.sh`.

- 2026-09-26 (plan [#4]): Plans table reshaped into vertical rows R1–R7; R1 walking skeleton active. R1 skips OCCT (Gmsh imports STEP itself), so ADR-0004 waits for R5.

- 2026-09-26: renamed stopkit → rumi, crate prefix `sk-` → `rumi-` (ADR-0015). Entries below use the new names.

- 2026-09-26: OQ-10 default adopted, flagged for review before E2-03 (material name key is brittle); risk added.

- 2026-09-26: ADR-0014: aurora depends on rumi and owns everything optical. E7 becomes "Fields for aurora"; E7-01/02/04–08 and E8-04 move to aurora (kept here, marked, so their ids stay citable). OQ-1, OQ-2, OQ-9 answered; OQ-10 (materials split) added.

- 2026-09-26: ADR-0013 (ELEO-owned, private, proprietary) supersedes ADR-0002's license clauses. OQ-3 and OQ-4 answered; OQ-9 (aurora boundary) added. The solver-sourcing ADR is no longer pre-numbered 0013.

- 2026-09-26: created from PLAN.md v0.1 (2026-09-24) at workflow adoption. Epics → rows, gates → exit criteria, §0 open questions merged with `knowledge/08-open-questions.md`, §8 risks kept. §1 is the ADR directory, §2–3 moved to `README.md`, §4 replaced by `agent_docs/agents/workflow.md`, §7 status → the Status column.

[#1]: https://github.com/ELEOptics/rumi/issues/1
[#1003]: https://github.com/ELEOptics/rumi/issues/1003
[#1004]: https://github.com/ELEOptics/rumi/issues/1004
[#1005]: https://github.com/ELEOptics/rumi/issues/1005
[#1006]: https://github.com/ELEOptics/rumi/issues/1006
[#1007]: https://github.com/ELEOptics/rumi/issues/1007
[#1012]: https://github.com/ELEOptics/rumi/issues/1012
[#1013]: https://github.com/ELEOptics/rumi/issues/1013
[#1016]: https://github.com/ELEOptics/rumi/issues/1016
[#1018]: https://github.com/ELEOptics/rumi/issues/1018
[#1019]: https://github.com/ELEOptics/rumi/issues/1019
[#102]: https://github.com/ELEOptics/rumi/issues/102
[#1023]: https://github.com/ELEOptics/rumi/issues/1023
[#1024]: https://github.com/ELEOptics/rumi/issues/1024
[#1026]: https://github.com/ELEOptics/rumi/issues/1026
[#1027]: https://github.com/ELEOptics/rumi/issues/1027
[#1028]: https://github.com/ELEOptics/rumi/issues/1028
[#1029]: https://github.com/ELEOptics/rumi/issues/1029
[#103]: https://github.com/ELEOptics/rumi/issues/103
[#1033]: https://github.com/ELEOptics/rumi/issues/1033
[#1036]: https://github.com/ELEOptics/rumi/issues/1036
[#104]: https://github.com/ELEOptics/rumi/issues/104
[#1040]: https://github.com/ELEOptics/rumi/issues/1040
[#1042]: https://github.com/ELEOptics/rumi/issues/1042
[#1047]: https://github.com/ELEOptics/rumi/issues/1047
[#105]: https://github.com/ELEOptics/rumi/issues/105
[#1057]: https://github.com/ELEOptics/rumi/issues/1057
[#1058]: https://github.com/ELEOptics/rumi/issues/1058
[#1059]: https://github.com/ELEOptics/rumi/issues/1059
[#106]: https://github.com/ELEOptics/rumi/issues/106
[#1060]: https://github.com/ELEOptics/rumi/issues/1060
[#1061]: https://github.com/ELEOptics/rumi/issues/1061
[#1062]: https://github.com/ELEOptics/rumi/issues/1062
[#1063]: https://github.com/ELEOptics/rumi/issues/1063
[#1065]: https://github.com/ELEOptics/rumi/issues/1065
[#1066]: https://github.com/ELEOptics/rumi/issues/1066
[#1069]: https://github.com/ELEOptics/rumi/issues/1069
[#107]: https://github.com/ELEOptics/rumi/issues/107
[#1070]: https://github.com/ELEOptics/rumi/issues/1070
[#1075]: https://github.com/ELEOptics/rumi/issues/1075
[#1076]: https://github.com/ELEOptics/rumi/issues/1076
[#1077]: https://github.com/ELEOptics/rumi/issues/1077
[#1078]: https://github.com/ELEOptics/rumi/issues/1078
[#108]: https://github.com/ELEOptics/rumi/issues/108
[#1096]: https://github.com/ELEOptics/rumi/pull/1096
[#1101]: https://github.com/ELEOptics/rumi/issues/1101
[#1102]: https://github.com/ELEOptics/rumi/issues/1102
[#1122]: https://github.com/ELEOptics/rumi/issues/1122
[#1125]: https://github.com/ELEOptics/rumi/issues/1125
[#1127]: https://github.com/ELEOptics/rumi/issues/1127
[#113]: https://github.com/ELEOptics/rumi/issues/113
[#1133]: https://github.com/ELEOptics/rumi/issues/1133
[#1135]: https://github.com/ELEOptics/rumi/issues/1135
[#114]: https://github.com/ELEOptics/rumi/issues/114
[#1152]: https://github.com/ELEOptics/rumi/issues/1152
[#1153]: https://github.com/ELEOptics/rumi/issues/1153
[#1154]: https://github.com/ELEOptics/rumi/issues/1154
[#1156]: https://github.com/ELEOptics/rumi/issues/1156
[#1158]: https://github.com/ELEOptics/rumi/issues/1158
[#116]: https://github.com/ELEOptics/rumi/issues/116
[#1177]: https://github.com/ELEOptics/rumi/issues/1177
[#1178]: https://github.com/ELEOptics/rumi/issues/1178
[#118]: https://github.com/ELEOptics/rumi/issues/118
[#1182]: https://github.com/ELEOptics/rumi/issues/1182
[#1187]: https://github.com/ELEOptics/rumi/issues/1187
[#119]: https://github.com/ELEOptics/rumi/issues/119
[#1193]: https://github.com/ELEOptics/rumi/issues/1193
[#1195]: https://github.com/ELEOptics/rumi/issues/1195
[#1196]: https://github.com/ELEOptics/rumi/issues/1196
[#1201]: https://github.com/ELEOptics/rumi/issues/1201
[#1203]: https://github.com/ELEOptics/rumi/issues/1203
[#1205]: https://github.com/ELEOptics/rumi/issues/1205
[#1207]: https://github.com/ELEOptics/rumi/issues/1207
[#1208]: https://github.com/ELEOptics/rumi/issues/1208
[#1212]: https://github.com/ELEOptics/rumi/issues/1212
[#1213]: https://github.com/ELEOptics/rumi/issues/1213
[#1217]: https://github.com/ELEOptics/rumi/pull/1217
[#1218]: https://github.com/ELEOptics/rumi/issues/1218
[#1219]: https://github.com/ELEOptics/rumi/issues/1219
[#1220]: https://github.com/ELEOptics/rumi/issues/1220
[#1221]: https://github.com/ELEOptics/rumi/issues/1221
[#1234]: https://github.com/ELEOptics/rumi/issues/1234
[#1237]: https://github.com/ELEOptics/rumi/pull/1237
[#1240]: https://github.com/ELEOptics/rumi/issues/1240
[#1241]: https://github.com/ELEOptics/rumi/issues/1241
[#1242]: https://github.com/ELEOptics/rumi/issues/1242
[#1244]: https://github.com/ELEOptics/rumi/issues/1244
[#125]: https://github.com/ELEOptics/rumi/issues/125
[#1254]: https://github.com/ELEOptics/rumi/issues/1254
[#1274]: https://github.com/ELEOptics/rumi/issues/1274
[#128]: https://github.com/ELEOptics/rumi/issues/128
[#1280]: https://github.com/ELEOptics/rumi/issues/1280
[#1281]: https://github.com/ELEOptics/rumi/issues/1281
[#1289]: https://github.com/ELEOptics/rumi/issues/1289
[#1290]: https://github.com/ELEOptics/rumi/issues/1290
[#1294]: https://github.com/ELEOptics/rumi/issues/1294
[#1297]: https://github.com/ELEOptics/rumi/issues/1297
[#130]: https://github.com/ELEOptics/rumi/issues/130
[#1303]: https://github.com/ELEOptics/rumi/issues/1303
[#131]: https://github.com/ELEOptics/rumi/issues/131
[#1310]: https://github.com/ELEOptics/rumi/issues/1310
[#1319]: https://github.com/ELEOptics/rumi/issues/1319
[#132]: https://github.com/ELEOptics/rumi/issues/132
[#1328]: https://github.com/ELEOptics/rumi/issues/1328
[#1329]: https://github.com/ELEOptics/rumi/issues/1329
[#133]: https://github.com/ELEOptics/rumi/issues/133
[#134]: https://github.com/ELEOptics/rumi/issues/134
[#1340]: https://github.com/ELEOptics/rumi/issues/1340
[#1341]: https://github.com/ELEOptics/rumi/issues/1341
[#1343]: https://github.com/ELEOptics/rumi/issues/1343
[#1344]: https://github.com/ELEOptics/rumi/issues/1344
[#1351]: https://github.com/ELEOptics/rumi/issues/1351
[#1353]: https://github.com/ELEOptics/rumi/issues/1353
[#1354]: https://github.com/ELEOptics/rumi/issues/1354
[#1355]: https://github.com/ELEOptics/rumi/issues/1355
[#1356]: https://github.com/ELEOptics/rumi/issues/1356
[#1357]: https://github.com/ELEOptics/rumi/issues/1357
[#1358]: https://github.com/ELEOptics/rumi/issues/1358
[#1359]: https://github.com/ELEOptics/rumi/issues/1359
[#1363]: https://github.com/ELEOptics/rumi/issues/1363
[#1366]: https://github.com/ELEOptics/rumi/issues/1366
[#1364]: https://github.com/ELEOptics/rumi/issues/1364
[#1365]: https://github.com/ELEOptics/rumi/issues/1365
[#144]: https://github.com/ELEOptics/rumi/issues/144
[#145]: https://github.com/ELEOptics/rumi/issues/145
[#152]: https://github.com/ELEOptics/rumi/issues/152
[#153]: https://github.com/ELEOptics/rumi/issues/153
[#154]: https://github.com/ELEOptics/rumi/issues/154
[#158]: https://github.com/ELEOptics/rumi/issues/158
[#159]: https://github.com/ELEOptics/rumi/issues/159
[#160]: https://github.com/ELEOptics/rumi/issues/160
[#165]: https://github.com/ELEOptics/rumi/issues/165
[#166]: https://github.com/ELEOptics/rumi/issues/166
[#167]: https://github.com/ELEOptics/rumi/issues/167
[#172]: https://github.com/ELEOptics/rumi/issues/172
[#175]: https://github.com/ELEOptics/rumi/issues/175
[#179]: https://github.com/ELEOptics/rumi/issues/179
[#183]: https://github.com/ELEOptics/rumi/issues/183
[#184]: https://github.com/ELEOptics/rumi/issues/184
[#185]: https://github.com/ELEOptics/rumi/issues/185
[#186]: https://github.com/ELEOptics/rumi/issues/186
[#187]: https://github.com/ELEOptics/rumi/issues/187
[#198]: https://github.com/ELEOptics/rumi/issues/198
[#201]: https://github.com/ELEOptics/rumi/issues/201
[#203]: https://github.com/ELEOptics/rumi/issues/203
[#212]: https://github.com/ELEOptics/rumi/issues/212
[#223]: https://github.com/ELEOptics/rumi/issues/223
[#225]: https://github.com/ELEOptics/rumi/issues/225
[#226]: https://github.com/ELEOptics/rumi/issues/226
[#235]: https://github.com/ELEOptics/rumi/issues/235
[#236]: https://github.com/ELEOptics/rumi/issues/236
[#237]: https://github.com/ELEOptics/rumi/issues/237
[#238]: https://github.com/ELEOptics/rumi/issues/238
[#241]: https://github.com/ELEOptics/rumi/issues/241
[#242]: https://github.com/ELEOptics/rumi/issues/242
[#243]: https://github.com/ELEOptics/rumi/issues/243
[#244]: https://github.com/ELEOptics/rumi/issues/244
[#249]: https://github.com/ELEOptics/rumi/issues/249
[#25]: https://github.com/ELEOptics/rumi/issues/25
[#250]: https://github.com/ELEOptics/rumi/issues/250
[#251]: https://github.com/ELEOptics/rumi/issues/251
[#252]: https://github.com/ELEOptics/rumi/issues/252
[#266]: https://github.com/ELEOptics/rumi/issues/266
[#270]: https://github.com/ELEOptics/rumi/issues/270
[#275]: https://github.com/ELEOptics/rumi/issues/275
[#284]: https://github.com/ELEOptics/rumi/issues/284
[#285]: https://github.com/ELEOptics/rumi/issues/285
[#287]: https://github.com/ELEOptics/rumi/issues/287
[#290]: https://github.com/ELEOptics/rumi/issues/290
[#302]: https://github.com/ELEOptics/rumi/issues/302
[#303]: https://github.com/ELEOptics/rumi/issues/303
[#311]: https://github.com/ELEOptics/rumi/issues/311
[#324]: https://github.com/ELEOptics/rumi/issues/324
[#327]: https://github.com/ELEOptics/rumi/issues/327
[#328]: https://github.com/ELEOptics/rumi/issues/328
[#331]: https://github.com/ELEOptics/rumi/issues/331
[#332]: https://github.com/ELEOptics/rumi/issues/332
[#333]: https://github.com/ELEOptics/rumi/issues/333
[#334]: https://github.com/ELEOptics/rumi/issues/334
[#335]: https://github.com/ELEOptics/rumi/issues/335
[#336]: https://github.com/ELEOptics/rumi/issues/336
[#337]: https://github.com/ELEOptics/rumi/issues/337
[#338]: https://github.com/ELEOptics/rumi/issues/338
[#339]: https://github.com/ELEOptics/rumi/issues/339
[#34]: https://github.com/ELEOptics/rumi/issues/34
[#343]: https://github.com/ELEOptics/rumi/issues/343
[#344]: https://github.com/ELEOptics/rumi/issues/344
[#345]: https://github.com/ELEOptics/rumi/issues/345
[#347]: https://github.com/ELEOptics/rumi/issues/347
[#349]: https://github.com/ELEOptics/rumi/issues/349
[#35]: https://github.com/ELEOptics/rumi/issues/35
[#350]: https://github.com/ELEOptics/rumi/issues/350
[#358]: https://github.com/ELEOptics/rumi/issues/358
[#36]: https://github.com/ELEOptics/rumi/issues/36
[#362]: https://github.com/ELEOptics/rumi/issues/362
[#363]: https://github.com/ELEOptics/rumi/issues/363
[#364]: https://github.com/ELEOptics/rumi/issues/364
[#365]: https://github.com/ELEOptics/rumi/issues/365
[#366]: https://github.com/ELEOptics/rumi/issues/366
[#368]: https://github.com/ELEOptics/rumi/issues/368
[#369]: https://github.com/ELEOptics/rumi/issues/369
[#37]: https://github.com/ELEOptics/rumi/issues/37
[#370]: https://github.com/ELEOptics/rumi/issues/370
[#371]: https://github.com/ELEOptics/rumi/issues/371
[#372]: https://github.com/ELEOptics/rumi/issues/372
[#373]: https://github.com/ELEOptics/rumi/issues/373
[#374]: https://github.com/ELEOptics/rumi/issues/374
[#375]: https://github.com/ELEOptics/rumi/issues/375
[#376]: https://github.com/ELEOptics/rumi/issues/376
[#379]: https://github.com/ELEOptics/rumi/issues/379
[#380]: https://github.com/ELEOptics/rumi/issues/380
[#381]: https://github.com/ELEOptics/rumi/issues/381
[#388]: https://github.com/ELEOptics/rumi/issues/388
[#4]: https://github.com/ELEOptics/rumi/issues/4
[#405]: https://github.com/ELEOptics/rumi/issues/405
[#422]: https://github.com/ELEOptics/rumi/issues/422
[#431]: https://github.com/ELEOptics/rumi/issues/431
[#434]: https://github.com/ELEOptics/rumi/pull/434
[#437]: https://github.com/ELEOptics/rumi/issues/437
[#44]: https://github.com/ELEOptics/rumi/issues/44
[#440]: https://github.com/ELEOptics/rumi/issues/440
[#441]: https://github.com/ELEOptics/rumi/issues/441
[#443]: https://github.com/ELEOptics/rumi/issues/443
[#444]: https://github.com/ELEOptics/rumi/issues/444
[#448]: https://github.com/ELEOptics/rumi/issues/448
[#45]: https://github.com/ELEOptics/rumi/issues/45
[#450]: https://github.com/ELEOptics/rumi/issues/450
[#451]: https://github.com/ELEOptics/rumi/issues/451
[#452]: https://github.com/ELEOptics/rumi/issues/452
[#453]: https://github.com/ELEOptics/rumi/issues/453
[#46]: https://github.com/ELEOptics/rumi/issues/46
[#461]: https://github.com/ELEOptics/rumi/pull/461
[#466]: https://github.com/ELEOptics/rumi/issues/466
[#47]: https://github.com/ELEOptics/rumi/issues/47
[#470]: https://github.com/ELEOptics/rumi/issues/470
[#472]: https://github.com/ELEOptics/rumi/issues/472
[#495]: https://github.com/ELEOptics/rumi/issues/495
[#496]: https://github.com/ELEOptics/rumi/pull/496
[#51]: https://github.com/ELEOptics/rumi/issues/51
[#511]: https://github.com/ELEOptics/rumi/issues/511
[#514]: https://github.com/ELEOptics/rumi/issues/514
[#52]: https://github.com/ELEOptics/rumi/issues/52
[#520]: https://github.com/ELEOptics/rumi/issues/520
[#521]: https://github.com/ELEOptics/rumi/issues/521
[#524]: https://github.com/ELEOptics/rumi/issues/524
[#525]: https://github.com/ELEOptics/rumi/issues/525
[#526]: https://github.com/ELEOptics/rumi/issues/526
[#528]: https://github.com/ELEOptics/rumi/issues/528
[#529]: https://github.com/ELEOptics/rumi/issues/529
[#530]: https://github.com/ELEOptics/rumi/issues/530
[#531]: https://github.com/ELEOptics/rumi/issues/531
[#532]: https://github.com/ELEOptics/rumi/issues/532
[#535]: https://github.com/ELEOptics/rumi/issues/535
[#536]: https://github.com/ELEOptics/rumi/issues/536
[#538]: https://github.com/ELEOptics/rumi/issues/538
[#539]: https://github.com/ELEOptics/rumi/issues/539
[#54]: https://github.com/ELEOptics/rumi/issues/54
[#540]: https://github.com/ELEOptics/rumi/issues/540
[#541]: https://github.com/ELEOptics/rumi/issues/541
[#542]: https://github.com/ELEOptics/rumi/issues/542
[#543]: https://github.com/ELEOptics/rumi/issues/543
[#544]: https://github.com/ELEOptics/rumi/issues/544
[#546]: https://github.com/ELEOptics/rumi/issues/546
[#547]: https://github.com/ELEOptics/rumi/issues/547
[#548]: https://github.com/ELEOptics/rumi/issues/548
[#549]: https://github.com/ELEOptics/rumi/issues/549
[#55]: https://github.com/ELEOptics/rumi/issues/55
[#550]: https://github.com/ELEOptics/rumi/issues/550
[#551]: https://github.com/ELEOptics/rumi/issues/551
[#552]: https://github.com/ELEOptics/rumi/issues/552
[#553]: https://github.com/ELEOptics/rumi/issues/553
[#554]: https://github.com/ELEOptics/rumi/issues/554
[#555]: https://github.com/ELEOptics/rumi/issues/555
[#557]: https://github.com/ELEOptics/rumi/issues/557
[#558]: https://github.com/ELEOptics/rumi/issues/558
[#56]: https://github.com/ELEOptics/rumi/issues/56
[#560]: https://github.com/ELEOptics/rumi/issues/560
[#563]: https://github.com/ELEOptics/rumi/issues/563
[#565]: https://github.com/ELEOptics/rumi/issues/565
[#566]: https://github.com/ELEOptics/rumi/issues/566
[#567]: https://github.com/ELEOptics/rumi/issues/567
[#568]: https://github.com/ELEOptics/rumi/issues/568
[#57]: https://github.com/ELEOptics/rumi/issues/57
[#571]: https://github.com/ELEOptics/rumi/issues/571
[#572]: https://github.com/ELEOptics/rumi/issues/572
[#576]: https://github.com/ELEOptics/rumi/issues/576
[#577]: https://github.com/ELEOptics/rumi/issues/577
[#58]: https://github.com/ELEOptics/rumi/issues/58
[#580]: https://github.com/ELEOptics/rumi/issues/580
[#581]: https://github.com/ELEOptics/rumi/issues/581
[#583]: https://github.com/ELEOptics/rumi/issues/583
[#586]: https://github.com/ELEOptics/rumi/issues/586
[#587]: https://github.com/ELEOptics/rumi/issues/587
[#588]: https://github.com/ELEOptics/rumi/issues/588
[#590]: https://github.com/ELEOptics/rumi/issues/590
[#591]: https://github.com/ELEOptics/rumi/issues/591
[#592]: https://github.com/ELEOptics/rumi/issues/592
[#593]: https://github.com/ELEOptics/rumi/issues/593
[#594]: https://github.com/ELEOptics/rumi/issues/594
[#595]: https://github.com/ELEOptics/rumi/issues/595
[#60]: https://github.com/ELEOptics/rumi/issues/60
[#601]: https://github.com/ELEOptics/rumi/issues/601
[#602]: https://github.com/ELEOptics/rumi/issues/602
[#603]: https://github.com/ELEOptics/rumi/issues/603
[#604]: https://github.com/ELEOptics/rumi/issues/604
[#605]: https://github.com/ELEOptics/rumi/issues/605
[#606]: https://github.com/ELEOptics/rumi/issues/606
[#608]: https://github.com/ELEOptics/rumi/issues/608
[#61]: https://github.com/ELEOptics/rumi/issues/61
[#611]: https://github.com/ELEOptics/rumi/issues/611
[#613]: https://github.com/ELEOptics/rumi/issues/613
[#614]: https://github.com/ELEOptics/rumi/issues/614
[#615]: https://github.com/ELEOptics/rumi/issues/615
[#616]: https://github.com/ELEOptics/rumi/issues/616
[#617]: https://github.com/ELEOptics/rumi/issues/617
[#618]: https://github.com/ELEOptics/rumi/issues/618
[#619]: https://github.com/ELEOptics/rumi/issues/619
[#62]: https://github.com/ELEOptics/rumi/issues/62
[#620]: https://github.com/ELEOptics/rumi/issues/620
[#623]: https://github.com/ELEOptics/rumi/issues/623
[#625]: https://github.com/ELEOptics/rumi/issues/625
[#626]: https://github.com/ELEOptics/rumi/issues/626
[#627]: https://github.com/ELEOptics/rumi/issues/627
[#628]: https://github.com/ELEOptics/rumi/issues/628
[#629]: https://github.com/ELEOptics/rumi/issues/629
[#630]: https://github.com/ELEOptics/rumi/issues/630
[#632]: https://github.com/ELEOptics/rumi/issues/632
[#633]: https://github.com/ELEOptics/rumi/issues/633
[#634]: https://github.com/ELEOptics/rumi/issues/634
[#635]: https://github.com/ELEOptics/rumi/issues/635
[#636]: https://github.com/ELEOptics/rumi/issues/636
[#637]: https://github.com/ELEOptics/rumi/issues/637
[#638]: https://github.com/ELEOptics/rumi/issues/638
[#639]: https://github.com/ELEOptics/rumi/issues/639
[#640]: https://github.com/ELEOptics/rumi/issues/640
[#641]: https://github.com/ELEOptics/rumi/issues/641
[#645]: https://github.com/ELEOptics/rumi/issues/645
[#646]: https://github.com/ELEOptics/rumi/issues/646
[#647]: https://github.com/ELEOptics/rumi/issues/647
[#648]: https://github.com/ELEOptics/rumi/issues/648
[#650]: https://github.com/ELEOptics/rumi/issues/650
[#651]: https://github.com/ELEOptics/rumi/issues/651
[#652]: https://github.com/ELEOptics/rumi/issues/652
[#658]: https://github.com/ELEOptics/rumi/issues/658
[#659]: https://github.com/ELEOptics/rumi/issues/659
[#665]: https://github.com/ELEOptics/rumi/pull/665
[#667]: https://github.com/ELEOptics/rumi/issues/667
[#668]: https://github.com/ELEOptics/rumi/issues/668
[#669]: https://github.com/ELEOptics/rumi/issues/669
[#671]: https://github.com/ELEOptics/rumi/issues/671
[#672]: https://github.com/ELEOptics/rumi/issues/672
[#673]: https://github.com/ELEOptics/rumi/issues/673
[#679]: https://github.com/ELEOptics/rumi/issues/679
[#680]: https://github.com/ELEOptics/rumi/issues/680
[#682]: https://github.com/ELEOptics/rumi/issues/682
[#683]: https://github.com/ELEOptics/rumi/issues/683
[#684]: https://github.com/ELEOptics/rumi/issues/684
[#685]: https://github.com/ELEOptics/rumi/issues/685
[#686]: https://github.com/ELEOptics/rumi/issues/686
[#688]: https://github.com/ELEOptics/rumi/issues/688
[#689]: https://github.com/ELEOptics/rumi/issues/689
[#690]: https://github.com/ELEOptics/rumi/issues/690
[#691]: https://github.com/ELEOptics/rumi/issues/691
[#692]: https://github.com/ELEOptics/rumi/issues/692
[#693]: https://github.com/ELEOptics/rumi/issues/693
[#694]: https://github.com/ELEOptics/rumi/issues/694
[#695]: https://github.com/ELEOptics/rumi/issues/695
[#696]: https://github.com/ELEOptics/rumi/issues/696
[#697]: https://github.com/ELEOptics/rumi/issues/697
[#698]: https://github.com/ELEOptics/rumi/issues/698
[#699]: https://github.com/ELEOptics/rumi/issues/699
[#700]: https://github.com/ELEOptics/rumi/issues/700
[#701]: https://github.com/ELEOptics/rumi/issues/701
[#702]: https://github.com/ELEOptics/rumi/issues/702
[#703]: https://github.com/ELEOptics/rumi/issues/703
[#704]: https://github.com/ELEOptics/rumi/issues/704
[#708]: https://github.com/ELEOptics/rumi/issues/708
[#709]: https://github.com/ELEOptics/rumi/issues/709
[#710]: https://github.com/ELEOptics/rumi/issues/710
[#711]: https://github.com/ELEOptics/rumi/issues/711
[#712]: https://github.com/ELEOptics/rumi/issues/712
[#713]: https://github.com/ELEOptics/rumi/issues/713
[#715]: https://github.com/ELEOptics/rumi/issues/715
[#717]: https://github.com/ELEOptics/rumi/issues/717
[#718]: https://github.com/ELEOptics/rumi/issues/718
[#719]: https://github.com/ELEOptics/rumi/issues/719
[#720]: https://github.com/ELEOptics/rumi/issues/720
[#721]: https://github.com/ELEOptics/rumi/issues/721
[#722]: https://github.com/ELEOptics/rumi/issues/722
[#723]: https://github.com/ELEOptics/rumi/issues/723
[#724]: https://github.com/ELEOptics/rumi/issues/724
[#725]: https://github.com/ELEOptics/rumi/issues/725
[#727]: https://github.com/ELEOptics/rumi/issues/727
[#728]: https://github.com/ELEOptics/rumi/issues/728
[#729]: https://github.com/ELEOptics/rumi/issues/729
[#737]: https://github.com/ELEOptics/rumi/pull/737
[#74]: https://github.com/ELEOptics/rumi/issues/74
[#740]: https://github.com/ELEOptics/rumi/issues/740
[#741]: https://github.com/ELEOptics/rumi/issues/741
[#742]: https://github.com/ELEOptics/rumi/issues/742
[#743]: https://github.com/ELEOptics/rumi/issues/743
[#744]: https://github.com/ELEOptics/rumi/issues/744
[#746]: https://github.com/ELEOptics/rumi/issues/746
[#747]: https://github.com/ELEOptics/rumi/issues/747
[#748]: https://github.com/ELEOptics/rumi/issues/748
[#749]: https://github.com/ELEOptics/rumi/issues/749
[#750]: https://github.com/ELEOptics/rumi/issues/750
[#751]: https://github.com/ELEOptics/rumi/issues/751
[#752]: https://github.com/ELEOptics/rumi/issues/752
[#753]: https://github.com/ELEOptics/rumi/issues/753
[#755]: https://github.com/ELEOptics/rumi/issues/755
[#756]: https://github.com/ELEOptics/rumi/issues/756
[#759]: https://github.com/ELEOptics/rumi/issues/759
[#760]: https://github.com/ELEOptics/rumi/issues/760
[#761]: https://github.com/ELEOptics/rumi/issues/761
[#762]: https://github.com/ELEOptics/rumi/issues/762
[#763]: https://github.com/ELEOptics/rumi/issues/763
[#764]: https://github.com/ELEOptics/rumi/issues/764
[#765]: https://github.com/ELEOptics/rumi/issues/765
[#766]: https://github.com/ELEOptics/rumi/issues/766
[#769]: https://github.com/ELEOptics/rumi/issues/769
[#770]: https://github.com/ELEOptics/rumi/issues/770
[#771]: https://github.com/ELEOptics/rumi/issues/771
[#772]: https://github.com/ELEOptics/rumi/issues/772
[#773]: https://github.com/ELEOptics/rumi/issues/773
[#774]: https://github.com/ELEOptics/rumi/issues/774
[#786]: https://github.com/ELEOptics/rumi/issues/786
[#787]: https://github.com/ELEOptics/rumi/issues/787
[#79]: https://github.com/ELEOptics/rumi/issues/79
[#790]: https://github.com/ELEOptics/rumi/issues/790
[#792]: https://github.com/ELEOptics/rumi/issues/792
[#794]: https://github.com/ELEOptics/rumi/issues/794
[#799]: https://github.com/ELEOptics/rumi/issues/799
[#800]: https://github.com/ELEOptics/rumi/issues/800
[#801]: https://github.com/ELEOptics/rumi/issues/801
[#802]: https://github.com/ELEOptics/rumi/issues/802
[#803]: https://github.com/ELEOptics/rumi/issues/803
[#805]: https://github.com/ELEOptics/rumi/issues/805
[#807]: https://github.com/ELEOptics/rumi/issues/807
[#809]: https://github.com/ELEOptics/rumi/issues/809
[#81]: https://github.com/ELEOptics/rumi/issues/81
[#815]: https://github.com/ELEOptics/rumi/issues/815
[#823]: https://github.com/ELEOptics/rumi/issues/823
[#825]: https://github.com/ELEOptics/rumi/issues/825
[#826]: https://github.com/ELEOptics/rumi/issues/826
[#83]: https://github.com/ELEOptics/rumi/issues/83
[#832]: https://github.com/ELEOptics/rumi/issues/832
[#834]: https://github.com/ELEOptics/rumi/issues/834
[#835]: https://github.com/ELEOptics/rumi/issues/835
[#837]: https://github.com/ELEOptics/rumi/issues/837
[#850]: https://github.com/ELEOptics/rumi/pull/850
[#856]: https://github.com/ELEOptics/rumi/issues/856
[#858]: https://github.com/ELEOptics/rumi/issues/858
[#859]: https://github.com/ELEOptics/rumi/issues/859
[#863]: https://github.com/ELEOptics/rumi/issues/863
[#866]: https://github.com/ELEOptics/rumi/issues/866
[#867]: https://github.com/ELEOptics/rumi/issues/867
[#87]: https://github.com/ELEOptics/rumi/issues/87
[#875]: https://github.com/ELEOptics/rumi/issues/875
[#881]: https://github.com/ELEOptics/rumi/issues/881
[#882]: https://github.com/ELEOptics/rumi/issues/882
[#883]: https://github.com/ELEOptics/rumi/issues/883
[#884]: https://github.com/ELEOptics/rumi/issues/884
[#885]: https://github.com/ELEOptics/rumi/issues/885
[#886]: https://github.com/ELEOptics/rumi/issues/886
[#887]: https://github.com/ELEOptics/rumi/issues/887
[#902]: https://github.com/ELEOptics/rumi/issues/902
[#903]: https://github.com/ELEOptics/rumi/issues/903
[#91]: https://github.com/ELEOptics/rumi/issues/91
[#910]: https://github.com/ELEOptics/rumi/issues/910
[#912]: https://github.com/ELEOptics/rumi/issues/912
[#915]: https://github.com/ELEOptics/rumi/issues/915
[#92]: https://github.com/ELEOptics/rumi/issues/92
[#920]: https://github.com/ELEOptics/rumi/issues/920
[#921]: https://github.com/ELEOptics/rumi/issues/921
[#922]: https://github.com/ELEOptics/rumi/issues/922
[#93]: https://github.com/ELEOptics/rumi/issues/93
[#932]: https://github.com/ELEOptics/rumi/issues/932
[#933]: https://github.com/ELEOptics/rumi/issues/933
[#94]: https://github.com/ELEOptics/rumi/issues/94
[#947]: https://github.com/ELEOptics/rumi/issues/947
[#954]: https://github.com/ELEOptics/rumi/issues/954
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#958]: https://github.com/ELEOptics/rumi/issues/958
[#965]: https://github.com/ELEOptics/rumi/issues/965
[#977]: https://github.com/ELEOptics/rumi/issues/977
[#98]: https://github.com/ELEOptics/rumi/issues/98
[#980]: https://github.com/ELEOptics/rumi/issues/980
[#987]: https://github.com/ELEOptics/rumi/issues/987
[#988]: https://github.com/ELEOptics/rumi/issues/988
[#989]: https://github.com/ELEOptics/rumi/issues/989
[#99]: https://github.com/ELEOptics/rumi/issues/99
[#1379]: https://github.com/ELEOptics/rumi/pull/1379
[#1389]: https://github.com/ELEOptics/rumi/issues/1389
[#1392]: https://github.com/ELEOptics/rumi/issues/1392
[#1401]: https://github.com/ELEOptics/rumi/issues/1401
[#1404]: https://github.com/ELEOptics/rumi/issues/1404
[#1409]: https://github.com/ELEOptics/rumi/issues/1409
[#1424]: https://github.com/ELEOptics/rumi/issues/1424
[#1428]: https://github.com/ELEOptics/rumi/issues/1428
[#1435]: https://github.com/ELEOptics/rumi/issues/1435
[#1396]: https://github.com/ELEOptics/rumi/issues/1396
[#1323]: https://github.com/ELEOptics/rumi/pull/1323
[#1440]: https://github.com/ELEOptics/rumi/issues/1440
[#1442]: https://github.com/ELEOptics/rumi/issues/1442
[#1443]: https://github.com/ELEOptics/rumi/issues/1443
[#1449]: https://github.com/ELEOptics/rumi/issues/1449
[#1465]: https://github.com/ELEOptics/rumi/pull/1465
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
[#1561]: https://github.com/ELEOptics/rumi/issues/1561
[#1562]: https://github.com/ELEOptics/rumi/issues/1562
