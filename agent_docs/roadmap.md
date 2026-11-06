# Roadmap: rumi v1

Status: active
Goal: the geometry, meshing and thermal-structural half of STOP (structural-thermal-optical performance)
analysis, driven by agents: STEP + materials + loads in; temperature and displacement fields on tagged faces
out, every result reproducible. phos-core (`ELEOptics/phos-core`, formerly aurora) builds the optical half on top (ADR-0014);
phos wraps phos-core and rumi in a GUI (ADR-0017). Architecture and data flow: `README.md`.
ADRs: 0001–0034 (0001, 0002, 0003 and 0008 superseded in part by 0015, 0013, 0028 and 0014). 0006, 0007, 0009–0021 and 0023–0034
accepted (0033: rational B-splines read, at Y; 0034: corpus tiers, at X's M1 on [#1505]; 0029 and 0030: B-spline mass properties match OCCT and Onshape to 1e-2, accepted at Q's M3 on [#1019] and [#1042];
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
| R5 | In-house STEP → `rumi-brep` round trip matches OCCT on the fixtures and 90% of the corpus (E3 exit); ADR-0003 and ADR-0004 verdicts | `reference` OCCT through Gmsh's `occ` kernel (`rumi_mesh_gmsh::step_import`, ADR-0004) (face and edge count, bbox, area, volume); `fixture` Onshape tessellations (E3-11); N's NURBS evaluator oracle is proposed by its planner and approved by the user with the E1-05 spec (approved on [#741]: `reference` truck-geometry 0.5, `closed-form` the circle and cylinder); O's B-rep checker oracle likewise, with the E1-06 spec | N (NURBS core); O (B-rep core); P (STEP reader); Q (B-rep queries); U (B-rep healing); X (Corpus: E1-08, the 90%); Z (Reader coverage 2) |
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
and W were split out before it; "Volume mesher" keeps E4-08–E4-12, after W and X. Y is "Reader coverage" (`/roadmap next`, 2026-10-29, headless on MacMini1 while W runs on another Mac): X's kill row fired at its premise check and the user's `coverage` on [#1363] put the two entity classes ahead of X. Z is "Reader coverage 2" (`/roadmap next`, 2026-11-02, headless on MacMini1 while W runs on another Mac): X done on PR [#1465] with 1 of 32 models matched, and the user's `accept` on [#1531] names reader coverage picked from the counts as the next row, beside W as Y and X were; "Volume mesher" keeps E4-08–E4-12, after W and X.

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
| W |  | Boundary recovery (toward R6; `/roadmap next` 2026-10-29, headless on MacMini2: split from "Volume mesher" beside U, as V was; the weighing is the Change log's). After V and T: its input is the `SurfaceMesh` `rumi_mesh_surf::mesh` returns (closed, outward, one node set across faces: `Check::SURFACE`, spec E4-05), its output a `VolumeMesh` with one region whose `boundary` carries the surface's face tags; no B-rep in the API (`rumi-mesh-tet` keeps `rumi-mesh` as its data dependency; `rumi-step` and `rumi-mesh-surf` enter as dev-dependencies for the fixtures; `crates/rumi-mesh-tet/Cargo.toml` is not Core). E4-07 \[SPEC\]: `agent_docs/specs/E4-07-boundary-recovery.md` from the template (Si 2015, the paper only, TetGen is AGPL; Cheng, Dey and Shewchuk 2012 ch. 5; `07-references.md`): tetrahedralize the surface nodes, recover every surface edge and then every surface triangle by flips and Steiner points, carve the tets outside the recovered surface, map each boundary facet to its tag, and report what was inserted; the Steiner policy is the spec's one bundled decision: none on an `opt:` face (R6's exit criterion); on another tag's edge at its chord midpoint, not projected (projection is E4-10's; review 2026-10-29 finding 11), each point reported with its coordinates and tag; one solid at a time, so a later row can mirror a point onto the neighbouring solid (cross-solid conformity is "Volume mesher"'s: finding 10); the user approves the spec on its issue (ADR-0012). Every topological decision goes through `rumi-predicates` (a segment against a facet is `orient3d` signs; a new predicate, if the spec needs one, is one additive Core approval, as E2-06 was on V). No new `rumi-core::tolerance` constant: coincidence is `COINCIDENT`; a constant the spec cannot do without waits for plan [#1208]'s [#1213] to land (`tolerance.rs`, the one file the plans would share) and is then the planner's Core edit. Fixtures named, not globbed: `bar.step`, each `triplet.step` solid and each Cooke solid, read as `rumi-mesh-surf/tests/fixtures.rs` reads them (`IMPORT_COOKE` for the Cooke, `IMPORT_BOOLEAN` otherwise; `Params::default()`) in W's own test helper, because `gap.step` (plan [#1208]) is refused by `read` and plan [#1208] lists `rumi-mesh-surf/tests/*`. A planar face's coplanar nodes at the front of the node list are no refusal since [#1289]. Absorbs [#1290] (the `rumi-mesh-tet` README's Gmsh recipe and its two "not yet measured" lines, and an `11-quirks.md` entry). Leaves [#1254], [#1280] and [#1294] in Deferred. Sized as V (about ten items; the four-times budget: V ran 40 against 15) | The E4-07 spec is approved; `rumi-mesh-tet` tetrahedralizes the `rumi-mesh-surf` mesh of `bar.step`, each `triplet.step` solid and each Cooke solid into a `VolumeMesh` that passes `rumi-validate`'s checks, whose `boundary` holds every input triangle under its tag (a facet split by a Steiner point as the triangles whose union it is, each such point reported with its coordinates and tag), with no Steiner point on an `opt:` face and none at all on the bar, and no tet outside the surface (with conformity and orientation, the tets then fill the surface's volume: no OCCT comparison, which is T's), in the local gate | next |
| Y | [#1366] | Reader coverage (toward R5): the fillet torus and rational B-splines read by `rumi-step` and `rumi-nurbs` (ADR-0033), E3-06 amended, two scripted fixtures. | - | done 2026-10-30 |
| X | [#1449] | Corpus (toward R5): ADR-0034's two tiers (8 NIST files committed, 33 fetched by `tools/corpus/fetch.py`); the scoreboard: 1 of 32 matched, R5's exit not met. | - | done 2026-11-02 |
| Z | [#1569] | Reader coverage 2 (toward R5: the E3 exit's 90%; `/roadmap next` 2026-11-02, headless on MacMini1: X's kill row fired at its scoreboard, 1 of 32 models matched, and the user's `accept` on [#1531] names reader coverage picked from the counts as the next row; a new row beside W, which is open on another Mac, as Y and X were picked). After X and Y: the scoreboard (`crates/rumi-step/tests/corpus.rs` under `RUMI_CORPUS`, the 33 NIST files by `tools/corpus/fetch.py`, 8 of them committed in `fixtures/step/nist/` with `step_import` records) and Y's rational evaluation exist; independent of W (no file in `rumi-mesh-tet`, not spec E4-07; its learning goes in `crates/rumi-step/README.md` and spec E3-06, not `11-quirks.md`, which plan [#1310] lists; no new `rumi-core::tolerance` constant, which plan [#1310] lists, so a constant the row cannot do without is a CR; an ADR, if the amendment needs one, takes the number after W's two, which renumber to 0035 and 0036 on [#1567]). A row that extends the reader by the classes X counted and nothing else, in count order: `PcurveFit` 8, `TOROIDAL_SURFACE` 7, `CYLINDRICAL_SURFACE` 6, `ELLIPSE` 4, `CONICAL_SURFACE` at its apex 3, and the 3 `free_curves` mismatches (Facts, "Row X's scoreboard run"). First, before anything is built, the count by case: a per-file `grep -c` census of the six classes over the 33 fetched files, as X's premise check was (`read` reports a model's first refusal only, so the scoreboard's count understates the work and the census bounds the rate the row can reach: a reviewer's census found `ELLIPSE` in 10 files, `TOROIDAL_SURFACE` in 22, `CONICAL_SURFACE` in 25; finding 4), then, since plan [#1449]'s Ground truth diagnosed two classes only, the planner reads each of the 28 refused and 3 mismatched files with `rumi_step::read` and names the case per class: the `PcurveFit` faces' surface and edge classes, span counts and gaps (plan [#1449] measured 64 spans at 1.1e-3 to 5.4e-3 mm, not diagnosed); the torus face (a whole torus, [#1404]'s seamless partial-turn concave face, or a `v` range across the cut); the cylinder's seamless form (spec E3-06, "The seamless periodic face": one closed circle, several edges with no seam, or circle vertices at differing angles); where the `ELLIPSE` stands (an edge curve, a free curve, or a trim on a plane); the apex cone (`CONICAL_SURFACE` with radius 0 at its placement, legal in Part 42, plan [#1449]'s Ground truth; STC 7's radius −1.1e-12 at a height is the same case); and the 3 `free_curves` mismatches by one uncommitted scratch run with `score_model`'s free-curve check after the mass check (free curves are not among R5's fields: counts, bbox, area, volume): they are Z's only if they match on those fields and the difference is the reader's (spec E3-06, Free curves, counts the sets reached from a `SHAPE_REPRESENTATION`; a PMI file's annotation sets may be reached otherwise, or [#988]'s members skipped), while a record-side count is [#1481]'s, the oracle protocol, Core, in Deferred (finding 9). The count stands in Facts before the plan's second item; the refusals that wait on the one-refusal rule ([#875], [#884], [#932], [#955], [#988], [#1353], [#1356], [#1404]) enter the plan only if the count reaches them, as X's rule was (review 2026-10-29 finding 2). E3-06 amendment \[SPEC\] (Core; one amendment for the row, the user approves it on its issue, ADR-0012): the `ELLIPSE` row moves from Out of scope to a rational quadratic `Curve3D` built as `circle_arc_3d` is: an `ellipse_arc_3d` in `rumi-nurbs` that maps `unit_arc`'s net through two radii (NURBS are affine invariant, so the weights are the circle's; review finding 10), its trims classified on the `CIRCLE` path's angle over the scaled coordinates (STEP's `ELLIPSE` takes the same eccentric angle); a `CONICAL_SURFACE` with radius 0 at its placement reads through an additive `rumi-nurbs` function for the cone at its apex (the apex a pole as the sphere's; a trim through it is the pole's `VERTEX_LOOP` case), since `cone_patch` and `ruled_patch` refuse radius 0 and their contract is public API phos-core may consume (Core, Risks: the planner checks phos-core's use of `cone_patch` before the amendment; finding 11); the seamless cylinder forms and the torus cases the count names move from `Unsupported` to their mapping, naming what stays refused; the Free curves rule says which sets a PMI file counts; [#1514]'s Binding bullet and [#1435]'s tense in the same edit. The `PcurveFit` class opens with a spike item (workflow.md, Work items: no production code): why the fit does not converge on the 8 files' faces (the inversion's first guess, the periodic unwrap, or an edge off its surface by more than `edge.tolerance`, which is the file's and not the fit's); step 5's 64-span limit and its tolerance stay as written (a loosened limit is a CR the user decides on the spec issue). Fixtures scripted as Y's (`fixtures/step/<stem>.py`, Gmsh's `occ` kernel, the timestamp pinned; the planner verifies the written entities before a fixture is committed): a cone to its apex (`addCone` with one radius 0), the one class no committed file carries; every other class is tested on the committed NIST file in `fixtures/step/nist/` that refuses first on it (`ELLIPSE`: FTC 6 rd and FTC 7 rd are in the tier, so no scripted ellipse: finding 3; its `.oracle.json` is recorded: no new fixture) and, when only a fetched file carries it, by the dated scoreboard run in Facts, not the gate (`scripts/check.sh` sets no `RUMI_CORPUS`, and moving a file into the tier edits `scoreboard_is_the_committed_tier`'s list, an ADR-0011 change the row does not plan: finding 7); each new fixture with its `.oracle.json` and `.mass.json` from `step_import`, read by `fixtures.rs` at the named constants (`MASS_OCCT_REL` for the analytic classes, `MASS_OCCT_BSPLINE_REL` for a fitted pcurve's B-spline face) and by the committed tier's test. Absorbs the `rumi-step` and test issues plan [#1449] left whose files the row rewrites (churn beats age): [#1514] (`geometry.rs`'s unit-context fallback contradicts spec E3-06's Binding bullet; it refuses no corpus model, so it rides the amendment only: code or spec, the user's call on the spec issue), [#1524] (`pcurve.rs`'s `snap_into` clamps a sample unwrapped by a whole period: the spike's file), [#1527] (`periodic_trims`' retry hides the first chain's `LoopNotClosed`, after [#1524]), [#1435] (spec E3-06's tense, the amendment). Leaves [#1520], [#1501] and [#1493] (hardening and nits the 90% does not need; the row re-runs `corpus.rs` and adds a fixture to `fixtures.rs` without editing their logic: finding 1), [#1481] (`record.rs` and `step_import.py`, the oracle protocol, Core), [#1503] (an ADR-0011 test merge), [#1561]'s `ci.yml` half (Core; the roadmap half is fixed in this pick) and [#1562] (`fetch.py`, which the row runs and does not edit) in Deferred. Sized as X and Y (about ten items; the four-times budget) | The count by case is in Facts; the E3-06 amendment is approved; each class in the count reads on its fixture or committed NIST file into a `rumi-brep` that passes `rumi-validate`'s checks and matches `step_import`'s face and edge counts, bbox, area and volume within the named constants in the local gate (a class only a fetched file carries, by the dated scoreboard run instead); the scoreboard re-run on the 33 fetched files stands in Facts with the date, machine and Gmsh version: at 90% of the models OCCT reads, R5's E3 exit is met; below it the rate is the fact the next pick weighs, another coverage row from the new counts against lowering the bar, which is the user's (finding 5) | done 2026-11-05 |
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
| W / R6 | After one CR on the Steiner policy or the recovery order, a surface triangle of `triplet.step` or a Cooke solid stays unrecovered under the policy (no Steiner point on an `opt:` face) (the row is W since 2026-10-29; the signal was "Volume mesher"'s since approval, as "E4-07 boundary recovery fails to recover every face of the bar and lens-assembly fixtures without Steiner points on optical faces": `04-meshing.md`, not every polyhedron tetrahedralizes without Steiner points, Schönhardt; a Steiner point on an `opt:` face or on the bar is a bug against the row's exit criterion, not a signal: review 2026-10-29 finding 9) | Steiner points on optical faces, snapped to the surface and reported (the optical face mesh changes, so phos-core's `opt:` nodes with it, ADR-0023); a conforming Delaunay (Steiner points wherever recovery needs them); keep `rumi-mesh-gmsh` as the volume mesher (ADR-0005's no-go); or continue? |
| Z / R5 | After one CR on a class's mapping, a model still refuses or mismatches on an entity of that class, legal in Part 42 (the mapping is the wrong model, not a bug; a refusal on another class is the count's, not a signal: finding 5), or the pcurve spike finds the 64-span fit does not converge on a `PcurveFit` face at the file's edge tolerance (spec E3-06, Pcurves, step 5: a CR, not a loosened tolerance) (the row is Z since 2026-11-02; X's signal, the 90%, fired 2026-10-31 at its scoreboard, 1 of 32, and the user's `accept` on [#1531] kept the bar) | loosen step 5's limit or tolerance (the spec is the user's; the 33 files carry no `PCURVE`, so reading the export's pcurves is no second path for them: finding 6), lower R5's bar to the measured rate, or continue? |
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
| [#1520] | the next item editing `topology.rs`'s product loop (`:259`), or a spec E3-06 amendment that names the rule (refuse an item under two products, or build it under both); no corpus file does it today | 2026-11-02 |
| [#1501] | nit: the next item editing `fixtures.rs`'s tolerance routing, or a fixture whose name misroutes `has_bspline` (none today) | 2026-11-02 |
| [#1493] | nit: the next item editing `corpus.rs`'s scoreboard writer with behaviour | 2026-11-02 |
| [#1353] | the next item editing `read_healed`'s `LINE` pre-pass (its `CIRCLE` arcs and synthesised seams stay on the unhealed vertex points), or a row reading other exports through `read_healed` (the corpus calls `read` only: review 2026-11-02 finding 8) | 2026-10-29 |
| [#1481] | the next plan listing `tools/oracle-gmsh/step_import.py` and `crates/rumi-mesh-gmsh/src/record.rs` (the oracle protocol `agent_docs/oracles/gmsh.md` is Core); the one OCCT refusal today is a Gmsh SIGSEGV in `importShapes`, so X's count stands | 2026-11-02 |
| [#1503] | nit: an ADR-0011 test merge with the user's `tests-changed-approved` label, when the Gmsh test time matters (one more `step_import` per run today) | 2026-11-02 |
| [#1561] | the next plan listing `.github/workflows/ci.yml` (Core: its comment names the dropped ABC nightly); the roadmap's E1-08 half is done in the 2026-11-02 pick | 2026-11-02 |
| [#1562] | the next plan listing `tools/corpus/fetch.py` (Z runs it and does not edit it), or a fetch that fails on size or a missing path (none seen on the 33 files) | 2026-11-02 |
| [#1404] | Z's count by case names a NIST torus face as the seamless partial-turn concave one (X's 7 `TOROIDAL_SURFACE` refusals, not yet diagnosed), a fixture with one (Y's boss fillet is seamed, so none scripted), or the next item editing `topology.rs`'s `set_tube_cut` (a typed refusal today, not a wrong read) | 2026-10-30 |
| [#1340] | the next item editing `crates/rumi-mesh-tet/src/recover.rs` with a mesh that shows the cost (raised by W's M1 review as backlog for [#1319]; plan [#1310] names it and does not absorb it; W's orchestrator takes it first if an item rewrites the scans; else [#1254]'s row, a row that needs `tetrahedralize` faster) | 2026-10-29 |
| [#1341] | nit: the next item editing `crates/rumi-mesh-tet/src/recover.rs` with behaviour (raised by W's M1 review as backlog for [#1319]; plan [#1310] names it and does not absorb it; W's orchestrator takes it first if an item touches the blocks) | 2026-10-29 |
| [#1242] | the next plan listing spec E3-10 (Core: its Outputs and Algorithm disagree on when a vertex moves; plan [#1208], which raised it for its M3, closed with the spec as written) | 2026-10-29 |
| [#1355] | as \[#1242\]: spec E3-10's Test plan still promises the Cooke's `Widened` edge and exact curve equality; the same Core edit | 2026-10-29 |
| [#1354] | nit: the next item editing the heal centroid rule in `rumi-step`'s `read_healed` or `rumi-brep`'s `heal` with behaviour (one rule, two copies today) | 2026-10-29 |
| [#1356] | the next item editing `read_healed`, or a fixture whose widening survives the `LINE` pre-pass (`HealReport::widened` may always be empty on the STEP path; the corpus calls `read` only, so Z's count cannot supply one: review 2026-11-02 finding 8) | 2026-10-29 |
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
| [#988] | the next item editing `FreeCurveSet::curves`, or a fixture with a mixed `GEOMETRIC_CURVE_SET`; count all or `Unsupported` is an E3-06 amendment; or Z's count by case reaches it (a model's first refusal is the scoreboard's; review 2026-10-29 finding 2) | 2026-10-24 |
| [#987] | a row that needs `bbox` well under a second on the Cooke (the CDT mesher classifies without it, plan [#1077] Non-goals; the volume mesher's sizing or point location, if it reads `bbox` per face) | 2026-10-24 |
| [#955] | a fixture closed in both directions (Y reads the fillet torus only, closed in `u`, and a torus face never reaches `closed_seam_trims`: review 2026-10-29 finding 6), or the next item editing `closed_seam_trims`; or Z's count by case reaches it | 2026-10-18 |
| [#954] | nit: the next item editing `synthesise_seam` or `synthesise_closed_seam` | 2026-10-18 |
| [#933] | nit: the next item editing one of its four sites (`geometry.rs:429`, `topology.rs:720`, `:1131`, `pcurve.rs:39`) | 2026-10-18 |
| [#932] | a fixture with a seamless full-turn bound of several arcs, or the next item editing `topology.rs`'s seamless check (`:904`); or Z's count by case reaches it (a model's first refusal is the scoreboard's; review 2026-10-29 finding 2) | 2026-10-18 |
| [#886] | the next item editing `pcurve.rs:35` or `topology.rs`'s inversion error mapping | 2026-10-18 |
| [#885] | the next item editing `topology.rs`'s `face()` (surface sharing) or `pcurve.rs`'s `GUESS_GRID`; the spec deviation is amended or kept with [#910]'s E3-06 amendment (in Q) | 2026-10-18 |
| [#884] | a fixture with many placed occurrences (the fixtures have at most 4, so the cost does not show), or the next item editing `topology.rs`'s `place`; or Z's count by case reaches it (a model's first refusal is the scoreboard's; review 2026-10-29 finding 2) | 2026-10-18 |
| [#875] | a row reading other CAD exports (Facts for later rows, from PR [#850]), or the next item editing `topology.rs`'s `placements`; or Z's count by case reaches it (a model's first refusal is the scoreboard's; review 2026-10-29 finding 2) | 2026-10-18 |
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
[#1464]: https://github.com/ELEOptics/rumi/issues/1464
[#1481]: https://github.com/ELEOptics/rumi/issues/1481
[#1565]: https://github.com/ELEOptics/rumi/issues/1565
[#1566]: https://github.com/ELEOptics/rumi/issues/1566
[#1567]: https://github.com/ELEOptics/rumi/issues/1567
[#1569]: https://github.com/ELEOptics/rumi/issues/1569
[#1589]: https://github.com/ELEOptics/rumi/issues/1589
[#1733]: https://github.com/ELEOptics/rumi/issues/1733
[#1734]: https://github.com/ELEOptics/rumi/issues/1734
[#1735]: https://github.com/ELEOptics/rumi/issues/1735
[#1745]: https://github.com/ELEOptics/rumi/issues/1745
[#1747]: https://github.com/ELEOptics/rumi/issues/1747
[#1749]: https://github.com/ELEOptics/rumi/issues/1749
