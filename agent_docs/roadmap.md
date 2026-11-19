# Roadmap: rumi v1

Status: active
Goal: the geometry, meshing and thermal-structural half of STOP (structural-thermal-optical performance) analysis, driven by agents:
STEP + materials + loads in; temperature and displacement fields on tagged faces out, every result reproducible. phos-core (`ELEOptics/phos-core`,
formerly aurora) builds the optical half on top (ADR-0014); phos wraps phos-core and rumi in a GUI (ADR-0017). Architecture and data flow: `README.md`.
ADRs: 0001–0034, 0037–0042 and 0045 (0043 and 0044 on plan #1772's branch; 0001, 0002, 0003 and 0008 superseded in part by 0015, 0013, 0028 and 0014). 0006, 0007, 0009–0021 and 0023–0034 and 0037–0040
accepted (0037: the import uncertainty ceiling, at Z's M1; 0038, 0039 and 0040: a Steiner point on a protected tag as the last resort, pre-flips of same-tag diagonals, coplanar patches as one facet, at W's M2 on #1323; 0033: rational B-splines read, at Y; 0034: corpus tiers, at X's M1 on #1505; 0029 and 0030: B-spline mass properties match OCCT and Onshape to 1e-2, accepted at Q's M3 on #1019 and #1042;
0031: the per-face CDT's orientation and in-circle decisions are spade's, ADR-0007's one exception, and 0032: an untagged face
meshes under `brep:<face index>`, both accepted at T's M2 on #1135; 0003, superseded in part: port the ON_Brep data model, go at O's M1 #801, its `rumi-step`-on-`ruststep` clause replaced by 0028's own Part 21 reader; 0026: a `BrepChecker` taken by `BrepBuilder::new`, debug builds
check after `build()` and every mutator; 0027: per-entity tolerances, widened by `build()` to the gaps it finds; 0016: in-house solvers on faer, CalculiX as the external oracle; 0017: aurora renamed phos-core; 0018: field export;
0019: mount idealizations; 0020: materials by value; 0021: the validate check list grows; 0023: the triplet's optical faces are
phos-core's interface indices `opt:0`–`opt:5`; 0024: quadratic tets as mid-edge arrays beside the corner arrays, accepted at
K's M1; 0025: every run fragments at an import boolean tolerance, `heal.json` the per-file override, accepted at M's M1 after
its no-go #685 and CR #686); 0022 accepted at M1's verdict of row I (CAD healing v1: the scripted triplet fixture now, healing as a later row);
0004 accepted (its oracle half at P's M1); 0005 `proposed` until the rows that exercise it give a verdict. 0041 accepted
at AA's M1 on #1771 (`healed-apart`); 0042 `proposed` (the import redesign: analytic surfaces in their own parameters,
gaps measured and not gated) with row AD's Verdict (plan #1994; the user's `go3, question3, count-healed`, 2026-11-13):
its part 3 was built by row AE under its own ADR, 0045 (accepted 2026-11-17, PR #2062), which supersedes 0037's and 0041's
`read` ceiling; its parts 1 and 2, on the user's `go` of 2026-11-16 (AF's question 3, PR #2071), are rows AG, AH and AI, each
rewriting the part it builds while `proposed`, AI accepting it.

The one living roadmap of this repo: the only agent_docs artifact edited and appended as work lands. The
planner scopes the next plan from it; the orchestrator ticks the plan's row at plan end. A goal that needs
several plans is a set of rows in Plans that share a Topic cell. Done rows, done outcomes and old log entries move to
`roadmap-history.md` (`director/roadmap-archive.sh`); a row's full scope is its `### <key>` entry under `## Row notes` there.

Migrated 2026-10-04 from `agent_docs/roadmaps/rumi.md` (issue #1). Outcome ids R1–R7 are that file's
row ids, so "R3" in plan #25, issues and ADRs still names the same goal; plan rows now take letters.

## Outcomes

What the roadmap delivers, each with the oracle its acceptance test will cite (`<kind> <source>`, kinds in
workflow.md TDD > Oracles). Agents propose the oracles; the user approves the column in one batch.

| ID | Outcome | Oracle | Plan |
| -- | -- | -- | -- |
| R5 | In-house STEP → `rumi-brep` round trip matches OCCT on the fixtures and 90% of the corpus (E3 exit: 29 of the 32 models OCCT reads); since 2026-11-13 the rate counts every file `read` matches with no gap ceiling (the user's `count-healed` on AD's Verdict: ADR-0041's healed column folds into the read on row AE); ADR-0003 and ADR-0004 verdicts | `reference` OCCT through Gmsh's `occ` kernel (`rumi_mesh_gmsh::step_import`, ADR-0004) (face and edge count, bbox, area, volume); `fixture` Onshape tessellations (E3-11); N's NURBS evaluator oracle is proposed by its planner and approved by the user with the E1-05 spec (approved on #741: `reference` truck-geometry 0.5, `closed-form` the circle and cylinder); O's B-rep checker oracle likewise, with the E1-06 spec | N (NURBS core), O (B-rep core), P (STEP reader), Q (B-rep queries), U (B-rep healing), X (Corpus: E1-08, the 90%), Z (Reader coverage 2), AA (Reader coverage 3), AC (Reader coverage 4), AD (Import redesign spike), AE (Gaps measured), AF (Seam-free mesh spike), AG (Analytic surfaces 1), AH (Analytic surfaces 2), AI (Seam-free faces) |
| R6 | In-house tet mesh of the sample assembly: min dihedral > 15°, every optical face tagged, all checkers pass (E4 exit); ADR-0005 verdict | `property` mesh checkers and quality thresholds; `reference` Gmsh on the same geometry | T (Surface mesher), U (B-rep healing), V (Delaunay core), W (Boundary recovery), AB (Delaunay refinement), Volume-mesher |

## Plans

Order: the rows run in file order; a row becomes a plan (`agent_docs/plans/<n>-<slug>.md`) only when it is next. Row letters and the Plan column: `agent_docs/agents/workflow.md`, Artifacts (Roadmap). Scope cites the backlog ids in Shared tables, which keep their E-numbers; a row's full scope is its `### <key>` entry under `## Row notes` in `roadmap-history.md`. AG runs beside AB (plan #1772) with no shared file (both Files sets in history's `### AG`; AG adds no tolerance constant and no `rumi-validate` check). AH and AI run after AG, one at a time (both edit `topology.rs`) and in either order: AF ran seam-free on today's rational patches, so AI does not need AH (review 2026-11-17 finding 3). `Volume-mesher` ("Volume mesher") runs after AB and, with R6 the one open outcome, ahead of AH and AI in file order (finding 2). AG, AH and AI raise no outcome's rate: R5's bar is met at 32 of 32 and the user kept them under R5 (review 2026-11-13 finding 1); what they buy is the reader without rows Y to AA's case rules and `boss.step` meshing. No tool reaches `rumi_step::read` today (Facts: `rumi-step` is a dev-dependency of `rumi-mesh-surf` and `rumi-mesh-tet`), so the three rows change tests and the scoreboard, not a user's import; a row exposing the in-house import is the user's, asked at the next interactive `/roadmap` (finding 12). Not on a row: E4-13 (axisymmetric mesher, waits for Hex elements), E5-06 (transient, v1.1).

| Row | Plan | Topic | After | Scope | Exit criterion | Status |
| -- | -- | -- | -- | -- | -- | -- |
| AB |  | rumi v2: in-house kernel and mesher |  | Delaunay refinement (toward R6): spec E4-08 and `rumi_mesh_tet::refine` on `recover`'s output (`Recovered` in, a `VolumeMesh` out, tags kept), the baseline in Facts first, E4-02's constrained Delaunay check into `rumi-validate`. Plan #1772 replaced the frozen boundary with `split` (#1774). | Spec E4-08 approved; the baseline in Facts; `rumi_mesh_tet::refine` on `recover`'s output of `bar.step`, each `triplet.step` solid and each Cooke solid terminates under the cap (4 times Gmsh's node count on the solid at the same maximum edge length) and returns a `VolumeMesh` that passes `rumi-validate`'s checks (the constrained Delaunay check, E4-02, where the baseline or the spec's restoring step makes it hold), whose boundary equals the input's as node triples per tag, with no tet above the spec's radius-edge bound outside the input-derived exception (empty on the bar) and, with a maximum edge length given, no tet edge longer than it, in the local gate; no new `rumi-core::tolerance` constant and no ADR (independence of plan #1752) | next |
| AG | #2171 | rumi v2: in-house kernel and mesher |  | Analytic surfaces 1 (ADR-0042 part 1): the plane, cylinder, cone, sphere and torus in their own parameters in `rumi-nurbs` (closed-form inversion, poles and apex as known rows); `rumi-step` reads analytic faces to them, the fitted trims kept; `CONVENTIONS.md` and spec E1-06 amended. | Spec E1-06 and `CONVENTIONS.md`'s parameter-domain clause amended and approved; `rumi-nurbs` evaluates and inverts each of the five surfaces closed-form, each evaluated point satisfying the surface's implicit equation within `NURBS_ORACLE` (no new constant) and each grid point inverting onto today's rational patch as a point set, not parameter-matched (its parameter is not angle-proportional: review 2026-11-17 finding 9), the plane, sphere and torus also against truck-geometry 0.5's `Plane`, `Sphere` and `Torus` (`reference`, E1-05's dev-dependency; finding 11), its poles and apex known rows with no sampled search; `rumi_step::read` builds every analytic face of the fixtures and the committed tier on them, each file matching OCCT as today (face and edge counts, bbox, area, volume) and passing `rumi-validate`, the scoreboard re-run with Facts' `--release` command at the row's end standing in Facts at 32 of 32; `mass`, `query`, `PcurveOnEdge` and `rumi-mesh-surf` read the new surfaces with no existing assertion changed; ADR-0042's part 1 rewritten to what was built (`proposed` until AI); no new `rumi-core::tolerance` constant and no new `rumi-validate` check (independence of plan #1772) | done 2026-11-19 |
| Volume-mesher |  | rumi v2: in-house kernel and mesher | AB | R6: E4-09–E4-12 (slivers, Tet10 promotion, the corpus scoreboard, the auto-minimizer), after AB and X; the Gmsh comparison reads meshes by quality and volume, never tet sets (#1290); cross-solid conformity at the assembly's interfaces; Gmsh stays as fallback. | E4 exit criterion; ADR-0005 verdict | later |
| AH |  | rumi v2: in-house kernel and mesher | AG | Analytic surfaces 2 (ADR-0042 part 2): a trim on an analytic surface carries no fitted curve (closed-form inversion plus a period fixed once per loop by continuity, the integer test; pole-row trims kept); the case rules of rows Y to AA out of `topology.rs`; specs E3-06 and E4-05 amended. #1933 | Specs E3-06 and E4-05 amended and approved, E3-06 naming the case rules that stay (the poles, the period cut's anchor) and those gone; no trim on an analytic face of the fixtures or the committed tier holds a fitted curve, each loop closing by the integer test to -1, 0 or +1 turns (AD's Verdict: every loop did); the case rules AD's Verdict lets go are gone from `topology.rs` and `pcurve.rs`; every fixture and the committed tier read and pass `rumi-validate`; the scoreboard re-run at the row's end stands in Facts at 32 of 32; no solid's `mass` residual above today's figure, Cooke solid 3's at most AF's 3.562e-4 (CR #2125: the rim pcurve); AD's surface-swap defect (plan #1994's `seed.py`, as a scripted fixture) is refused or flagged with a typed error naming the face, in the local gate (review 2026-11-13 finding 6); ADR-0042's part 2 rewritten to what was built | later |
| AI |  | rumi v2: in-house kernel and mesher | AG | Seam-free faces (ADR-0042 question 3): `rumi-step` reads a full-turn face with no seam edge, `rumi-mesh-surf` cuts it (AF's cut), `mass` integrates the cut; `boss.step` meshes (#2064); the seam rules out of `topology.rs`; seam edge-count tests change under the label. #2080, #2081 | Each full-turn face of `sphere.step`, `boss.step`, the Cooke and the committed tier reads with no seam edge and meshes watertight (`rumi-validate`), its area within the mesher's chord bound of today's, `boss.step` held by a `rumi-mesh-surf` test (#2064); on each file rumi's face count equals OCCT's and its edge count plus one per closed direction of each full-turn face equals OCCT's (AF's count rule; Cooke solid 3's known +1 excepted); each solid's `mass` within its bound of OCCT's; a hole across the cut (#1733's case) is meshed or refused with a typed error on a scripted fixture, and `mass` returns its typed `Failed` on a builder-made face with one or three turning loops (a unit test: no valid solid carries one, review 2026-11-17 finding 7); `query`'s `closest_point` and box tested on a seam-free face; the seam rules of rows Y to AA gone from `topology.rs`; ADR-0042 accepted, and the edge-count assertions that carry the seam (`crates/rumi-step/tests/fixtures.rs`, `coverage.rs`, `corpus.rs`'s scorer, `topology.rs`'s inline tests) changed under it with the user's `tests-changed-approved` label (ADR-0011; finding 8); the scoreboard re-run at the row's end stands in Facts at 32 of 32 | later |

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
| AB / R6 | After one CR on the encroachment rule or the restoring step, `refine` on a `triplet.step` or Cooke solid stops at the cap (4 times Gmsh's node count, fixed by the baseline, not the spec: review 2026-11-06 finding 6), or ends with a tet above the spec's bound outside the input-derived exception, or that exception holds more than 5% of the solid's tets (the baseline's shortest feature, Cooke solid 2's 0.1 mm rim, is where this is expected: finding 12) | raise the cap, split the boundary after all (the per-point report and the interface problem back on the table), keep Gmsh (E4-04) for R6's sample assembly, or continue? |
| AG / R5 | After one CR on the analytic surface types or their inversion, a fixture or counted file matched today mismatches OCCT or refuses once its analytic faces are read to their own parameters (the scoreboard under 32 of 32), or a pole or apex needs a sampled search (ADR-0042 part 1: known rows), or the row passes four times its planned items | drop part 1 (analytic faces stay rational NURBS; parts 1 and 2 of ADR-0042 dropped), build part 2 on the rational patches, or continue? |
| AH / R5 | After one CR on the period rule or the integer closure test, a loop of a fixture or counted file closes to a turn count other than -1, 0 or +1, or a solid's `mass` residual exceeds today's figure in `fixtures.rs`'s table (ADR-0042's own clause; Cooke solid 3 excepted up to AF's 3.562e-4, the reading the user's go of 2026-11-16 waived, CR #2125), or a case rule AD's Verdict lets go cannot (the strict reading: 2 of 6 stay), or the row passes four times its planned items | keep that rule and name it in spec E3-06, keep the fitted trim on that surface kind, or continue? |
| AI / R5 | After one CR on the cut, a full-turn face meshed with no seam edge fails `rumi-validate`'s watertightness or `mass` fails a face (one or three turning loops, two turning the same way: AF's untested cases), or a file's counts break AF's count rule beyond Cooke solid 3's known +1, or the row passes four times its planned items | keep the seam edge (AF's option: parts 1 and 2 with seams), keep the cut for the mesher only, or continue? |
| all rows / R3 | paired rumi + phos-core (or phos) PRs needed on more than one row (OQ-9) | reopen OQ-9 (merge the repos), or continue? |

## Shared tables

### Facts for later rows

phos-core's NURBS code (`phos_tools`, formerly `aurora_tools`: `geometry/nurbs` and `geometry/b_spline`; it also
uses phos-core's `bvh`, `error` and `sample`) moves into `rumi-nurbs` (OQ-1). `ELEOptics/ro-nurbs` (public)
wraps openNURBS, a possible oracle for the ON_Brep port (ADR-0003). phos-core is private (OQ-3).

ADR-0028 (row P, 2026-10-16) decided E1-03: rumi's own Part 21 reader in `rumi-step`, no `ruststep` (its AP242 gap was the
reason, ADR-0016's flag; #903). From PR #850: Onshape's AP242 assembly chain (SR → SRR → ABSR, placements reached through
several SDRs) was missing from the E3-06 spec (CR #881) and took M4 four review rounds (CRs #947, #958), so a row that reads
other CAD exports budgets for more chain variants; rational B-splines and the torus are `Unsupported` until a fixture needs
them, and the closed-in-both-directions seam hint is wrong (#955); both read since row Y (PR #1379, 2026-10-30): the torus in its fillet form (closed in `u` only; a whole torus, and a seamless partial-turn concave face whose samples straddle the tube cut, #1404, stay typed `Unsupported`) and the `RATIONAL_B_SPLINE_*` complex instances (ADR-0033); #955 closed with AC (plan #1914: each rim hinted at its own vertex). OCCT writes a concave fillet's loop reversed, so `rumi-step` repairs one reversed loop per shell under a tight rule and `StepSolid::reversed_loops` counts them (#1396): a row reading other exports expects more. That plan ran 66 items against 16 planned, mostly review
and CR fixes: rows of its shape budget about four times their planned item count.

Row AE's baseline (plan #2051, #2052, 2026-11-14 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; a scratch export of head 1f0fabe whose `read_with` builds with `f64::MAX` as the edge and builder ceiling and whose `closure_limit()` reads `bounded`, as M1's read-path item will; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`): of the 33 files OCCT refused 1; of the 32 it reads, 32 matched (100%), 0 mismatched, 0 refused, healed column 0, no panic, and each file `Matched` before is `Matched` now. R5's 29 of 32 holds with 3 to spare. The six healed-column files all match under `read`, widened `<n>`, largest `<to>`, declared `<u>`: CTC 4 ap242-e1 3, 5.06e-2 mm, 5e-3 mm (10.12x); CTC 5 ap242-e1 16, 2.07e-2, 1.655e-2 (1.25x); FTC 6 ap242-e2 5, 2.546e-1, 1e-2 (25.46x); FTC 11 ap242-e2 24, 1.40e-2, 5e-3 (2.81x); STC 7 40, 5.19e-3, 5e-3 (1.04x); STC 10 16, 5.98e-3, 5e-3 (1.20x). Eight matched files widen past `MESH_CHORD` (0.01 mm): the four above that pass it (CTC 4 ap242-e1, CTC 5 ap242-e1, FTC 6 ap242-e2, FTC 11 ap242-e2) and CTC 2 ap203 (1.28e-2), CTC 2 rc (3.86e-2), CTC 5 rd (1.82e-2), FTC 7 ap242-e2 (3.46e-2); the other matched files stay under it (the unchanged ones as in row AC's run). Existing tests that fail with the ceiling gone, in a debug `cargo test --workspace`: `rumi-step` lib `an_off_surface_arc_widens_within_the_ceiling_and_refuses_above_it`, `bspline_cap_with_a_vertex_moved_is_refused_by_read_and_healed_by_read_healed`, `read_healed_has_no_edge_ceiling`, `the_solids_context_uncertainty_wins_over_another_contexts`, `the_declared_uncertainty_sets_the_import_ceiling`; `corpus.rs` `scores_a_tier_of_fixtures`, `off_surface_edges_widen_within_the_uncertainty`; `gap.rs` `gap_fixture_is_refused_and_occt_reads_it`, `gap_refusal_needs_the_moved_distance`; `report.rs` `read_refuses_an_edge_past_the_declared_value`; (`unclosable_periodic_loop_is_loop_not_closed` and the `rumi-mesh-surf` and `rumi-mesh-tet` tests pass; the 4 `rumi-ccx` tests fail only because `ccx` is not on the scratch PATH). Chord exposure at `Params::default()` (`MESH_CHORD` 0.01 mm): the fixtures the mesher tests read (bar, two_slab, cutters, overlap3, sphere, triplet at 1e-3 mm; the Cooke at 2e-3 mm) have a largest edge or vertex tolerance of at most 2e-3 mm, so the chord gate refuses none of them; `gap.step` reads at 9.99999999999979e-3 mm, under the chord by a rounding error, and the unmeshed `beyond_far.step` at 1.5e-2 mm is over it. AD's flipped copy (`seed.py make` on `nist_ftc_11_asme1_rb`) with the loop limit at `bounded` refuses `LoopNotClosed` on face 95 with gap 201.06 mm, which is 4 pi x 16 mm, two turns of its r 16 mm cylinder, in a debug and a release build; with that limit lifted (scratch) the debug build panics in `build()`'s checker (`loop-closure failed at brep trim 4: pcurve end is (12.566, 2.2e-16) from the next trim 0's start`, 12.566 = 4 pi rad) and the release build reads with `widened` empty and every edge at 1e-3 mm, because `widen_loop_closure` measures the 3D gap with the closed direction wrapped and sees 0: the two-turn hypothesis holds, so the loop-closure widening of #2059 must measure in the unwrapped parameters.

Row AE's end-of-row scoreboard run (plan #2051, #2061, 2026-11-17 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`, head f523dd6, after #2060): no panic. Of the 33 files OCCT refused 1 (`nist_ftc_08_asme1_ap242-e1-tg`, outside the denominator); of the 32 it reads, 32 matched by `read` alone (100%), 0 mismatched, 0 refused, row AC's 26 matched and 6 refused before. R5's 90% (29 of 32) holds, 3 to spare. The six healed-column files (CTC 4 ap242-e1, CTC 5 ap242-e1, FTC 6 ap242-e2, FTC 11 ap242-e2, STC 7, STC 10) are all `Matched` by `read`, widened `<n>` (edges and vertices, unlike the baseline row's edges: FTC 11 ap242-e2's 44 is 24 edges and 20 vertices), largest `<to>`, declared `<u>`: 3, 5.06e-2 mm, 5e-3 mm (10.12x); 16, 2.07e-2, 1.655e-2 (1.25x); 5, 2.546e-1, 1e-2 (25.46x); 44, 1.40e-2, 5e-3 (2.81x); 40, 5.19e-3, 5e-3 (1.04x); 16, 5.98e-3, 5e-3 (1.20x). Over `MESH_CHORD` (0.01 mm): 8 of 32 (those four that pass it, CTC 2 ap203, CTC 2 rc, CTC 5 rd and FTC 7 ap242-e2). The run still fails `scoreboard_is_the_committed_tier` on the fetched directory (it asserts the committed tier's file list); the scoreboard print is the measurement. Kill check, AE / R5: not fired.
Row AG's end-of-row scoreboard run (plan #2171, #2186, 2026-11-18 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`, head c67d5cd, after #2185, `read` building the cone and torus as analytic surfaces): no panic. Of the 33 files OCCT refused 1 (outside the denominator); of the 32 it reads, 32 matched (100%), 0 mismatched, 0 refused, the same as row AE's end-of-row run. Over `MESH_CHORD` (0.01 mm): 8 of 32, as at AE. Still fails `scoreboard_is_the_committed_tier` on the fetched directory (it asserts the committed tier's file list); the scoreboard print is the measurement. Kill check, AG / R5: not fired (the scoreboard is not under 32 of 32).

Row X's scoreboard run (plan #1449, #1464, 2026-10-31 on MacMini1 and re-run 2026-11-02 on MacMini1 with the same totals; Gmsh 4.15.2, the pinned venv; `python3 tools/corpus/fetch.py` then `record_oracle`, then `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test -p rumi-step --test corpus -- --nocapture`): of the 33 NIST files OCCT refused 1 (`nist_ftc_08_asme1_ap242-e1-tg`, Gmsh SIGSEGV), outside the denominator; of the 32 it reads, 1 matched (`nist_ftc_09_asme1_rd`, 3%), 3 read but mismatched on `free_curves` (CTC 3 ap242-e2, FTC 9 ap242-e1, STC 9 ap242-e3) and 28 `rumi-step` refused. Refused by variant and entity: `PcurveFit` 8 (CTC 1 ap203, ap242-e1, rd; CTC 2 rc; FTC 7 ap242-e2; FTC 11 ap242-e2; STC 7; STC 10), `Unsupported` TOROIDAL_SURFACE 7, CYLINDRICAL_SURFACE 6, ELLIPSE 4, `BadParameter` CONICAL_SURFACE 3. Per originating system: every file's `FILE_NAME` system is empty, so one `(unknown)` row: 1 matched, 3 mismatched, 28 refused, 1 OCCT-refused. No `Units`, validation-SDR or unreached-solid refusal remains (M2 held). The premise check's counts (2026-10-30, `rumi_step::read` before M1) were 4 read and 29 refused (12 `Unsupported`); after M2, 4 read (1 matched, 3 mismatched) and 28 refused, plus the 1 OCCT-refused. R5's E3 exit (90% of the models OCCT reads) is not met: 1 of 32. The user accepted on #1531 (CR #1530); the next row is reader coverage picked from these counts (`PcurveFit`, torus, cylinder, ellipse, apex cone, and the `free_curves` mismatch). Run under `RUMI_CORPUS`, two tests fail on the fetched directory: `committed_tier_scores` asserts no mismatch (the 3 `free_curves` mismatches fail it) and `scoreboard_is_the_committed_tier` asserts the committed tier's file list; the scoreboard print is the measurement.

Row Z's scoreboard run (plan #1569, #1586, 2026-11-05 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test -p rumi-step --test corpus -- --nocapture`, head a6d3fb1): of the 33 files OCCT refused 1 (`nist_ftc_08_asme1_ap242-e1-tg`, outside the denominator); of the 32 it reads, 15 matched (47%), 1 mismatched (CTC 5 rd, `counts`) and 16 `rumi-step` refused, row X's 1 matched, 3 mismatched and 28 refused before. No file panics. Each first refusal by class: `LoopNotClosed` 11 (CTC 2 ap242-e2, CTC 4 ap203 and rd, CTC 5 ap203, FTC 6 ap242-e2, FTC 7 ap242-e2, FTC 8 ap242-e2 and rc, FTC 10 ap242-e2, FTC 11 ap242-e2, STC 8), `PcurveFit` 4 (CTC 4 ap242-e1, CTC 5 ap242-e1, STC 7, STC 10), `OuterBound` 1 (CTC 2 ap203). X's 3 `free_curves` mismatches (CTC 3 ap242-e2, FTC 9 ap242-e1, STC 9) now match; the one mismatch, CTC 5 rd, is new to the read. R5's E3 exit (90% of the models OCCT reads) is not met: 15 of 32, 47%. Per originating system: one `(unknown)` row, as every `FILE_NAME` system is empty. The run still fails two tests on the fetched directory, as X's did: `committed_tier_scores` asserts no mismatch (CTC 5 rd) and `scoreboard_is_the_committed_tier` asserts the committed tier's file list; the scoreboard print is the measurement.

Row AA's scoreboard run after case A (plan #1752, #1757, 2026-11-06 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`, head 3f5e20b plus the unskipped `octant_matches_the_oracle`): of the 33 files OCCT refused 1 (`nist_ftc_08_asme1_ap242-e1-tg`, outside the denominator); of the 32 it reads, 22 matched (69%), 0 mismatched and 10 `rumi-step` refused, row Z's 15 matched and 1 mismatched before. First refusals: `PcurveFit` 4 (CTC 4 ap242-e1, CTC 5 ap242-e1, STC 7, STC 10), `LoopNotClosed` 3 (FTC 7 ap242-e2, FTC 10 ap242-e2, FTC 11 ap242-e2), `OuterBound` 1 (CTC 2 ap203), `Nurbs` 1 (CTC 2 ap242-e2), `Brep` `ToleranceAboveCeiling` 1 (FTC 6 ap242-e2). R5's 90% (29 of 32) is not met. Kill check, AA / R5: the cases still in hand (B and C for `LoopNotClosed`, D for `OuterBound`) reach at most 4 of the 10, so 26 of 32 (81%); the other 6 (`PcurveFit` 4, `Nurbs`, `ToleranceAboveCeiling`) have no case in the plan, so the cases in hand cannot reach 29 of 32: the kill criterion's escalation to the user. The run still fails `scoreboard_is_the_committed_tier` on the fetched directory, as before; the scoreboard print is the measurement.

Row AC's count (plan #1914, 2026-11-10 on MacMini1, head bfcd262, release; scratch reads outside the tree; the plan's Ground truth has the tables): CTC 2 ap242-e2 refuses `Nurbs(Inversion("singular Jacobian at (0, 0), a pole or an apex"))` from `pcurve::invert_samples` (face #2891, edge #8326) on #1712, a bicubic `B_SPLINE_SURFACE_WITH_KNOTS` whose `u = 0` control row collapses to one point: `Face::new` looks for collapsed rows at the `v` ends only (case F); with `u` rows detected too (scratch) it reads and scores `Matched` (widened 88, largest 3.84e-3 mm, declared 1e-2 mm, 0.38×), with the missing `Singular` trim hidden by `widen_loop_closure`. CTC 2 ap203 refuses `Unsupported` #506 from `closed_seam_trims` on six closed B-spline bands (#506 and #507 degree 1 x 3, #414–#417 rational 3 x 2) whose rims' vertices sit off the closed direction's end, on one iso-line or two (case G); bypassed, the chord seam needs 240 mm, so nothing behind G shows until it is mapped. On a scratch skew band (`band.py`, vertices at 0.6 and 1.2 rad, rims inside the surface) OCCT 7.8.1 counts 3 faces and 4 edges (`band.step`: 3 and 3): the seam on one vertex's iso-line and the other rim split, spec E3-06's rule for two circles at differing angles. Neither case needs a `rumi-nurbs` API change (Kill criteria, AC / R5, not fired). #1733's check: still refuses `OuterBound` with the hole mirrored across the seam. The bound stays 26 of 32.

Row AC's scoreboard run (plan #1914, #1922, 2026-11-11 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`, head f88f44d, after #1919 and #1843): no panic. Of the 33 files OCCT refused 1 (`nist_ftc_08_asme1_ap242-e1-tg`, outside the denominator); of the 32 it reads, 25 matched (78%), 1 mismatched and 6 `rumi-step` refused, row AA's 24 matched and 8 refused before. R5's 90% (29 of 32) is not met: 25 of 32, 4 short. First refusals: `PcurveFit` 5 (CTC 4 ap242-e1, CTC 5 ap242-e1, FTC 11 ap242-e2, STC 7, STC 10), `Brep` `ToleranceAboveCeiling` 1 (FTC 6 ap242-e2). Healed column (ADR-0041, `read` refuses and `read_healed` matches; beside the rate, not counted): 6, the same six. CTC 2 ap242-e2 is `Matched` (case F). CTC 2 ap203 is `Mismatched("counts")`, no longer `Unsupported` (case G read): rumi reads 487 faces and 1200 edges, the record 487 faces and 1287 edges less 86 degenerate = 1201; the file has 942 `EDGE_CURVE`s. The record is not wrong: `record_oracle` on a copy of the file in an empty directory wrote the same `.oracle.json` byte for byte, so nothing was re-recorded and no record was found wrong. The one-edge difference is the reader's or Gmsh's seam and degenerate-edge count on this file, a refusal behind case G, which is a CR, not a fix here (CR #1945). Print lines of the 25 matched files, `widened <n>, largest <to>, declared <u> (<to/u>)`: CTC 1 ap203 4, 6.55e-3 mm, 5.08e-2 mm (0.13×); CTC 1 ap242-e1 14, 3.37e-3, 1e-2 (0.34×); CTC 1 rd 4, 6.55e-3, 5.08e-2 (0.13×); CTC 2 ap242-e2 88, 3.84e-3, 1e-2 (0.38×); CTC 2 rc 78, 3.86e-2, 1.192e-1 (0.32×); CTC 3 ap203, CTC 3 ap242-e2, CTC 3 rc, CTC 4 ap203, CTC 4 rd, FTC 6 rd, FTC 8 ap242-e2, FTC 8 rc, FTC 9 ap242-e1, FTC 9 rd, FTC 11 rb, STC 6, STC 8 and STC 9: none widened; CTC 5 ap203 18, 9.09e-3, 5.08e-2 (0.18×); CTC 5 rd 6, 1.82e-2, 9.32e-2 (0.20×); FTC 7 ap242-e2 50, 3.46e-2, 1.27e-1 (0.27×); FTC 7 rd 40, 5.92e-3, 1.0e-2 (0.59×); FTC 10 ap242-e2 5, 2.18e-3, 5e-3 (0.44×); FTC 10 rb 4, 2.18e-3, 1e-2 (0.22×); no file passes 0.59× its declared value. The run still fails `committed_tier_scores` (it asserts no mismatch, CTC 2 ap203) and `scoreboard_is_the_committed_tier` on the fetched directory; the scoreboard print is the measurement. Re-run at the row's end (#1954, 2026-11-11 on MacMini1; Gmsh 4.15.2; the same command, head 4b8ec8c, after #1957 and #1958 were resolved by #1963): no panic; of the 33 files OCCT refused 1; of the 32 it reads, 26 matched (81%), 0 mismatched and 6 `rumi-step` refused, the first run's 25 matched, 1 mismatched and 6 refused. CTC 2 ap203 is `Matched` (widened 32, largest 1.28e-2 mm, declared 5.08e-2 mm (0.25×)); CTC 2 ap242-e2 stays `Matched`. The refusals are the same six: `PcurveFit` 5 and `Brep` `ToleranceAboveCeiling` 1, all six the healed column (ADR-0041, `read_healed` matches them, not counted). R5's 90% (29 of 32) is not met: 26 of 32, 3 short, and 26 is the bound the plan set under ADR-0041. CRs #1945, #1952 and #1955 are resolved (the count, the area and the loop-closure causes by #1963). The widened lines of the first run stand for the other 25 files, unchanged; the run still fails `scoreboard_is_the_committed_tier` on the fetched directory, and `committed_tier_scores` now passes; the scoreboard print is the measurement.

Row AA's final scoreboard run (plan #1752, #1768, #1888, 2026-11-09 on MacMini1; Gmsh 4.15.2, the pinned venv; the 33 fetched NIST files; `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`, head 9098f88, after #1883 and #1885): the run on all 33 files, with no symlink subset and no panic (#1876; the earlier record's panic on FTC 6 ap242-e2 was #1879's defect on the healed route, fixed by #1883). Of the 33 files OCCT refused 1 (`nist_ftc_08_asme1_ap242-e1-tg`, outside the denominator); of the 32 it reads, 24 matched (75%), 0 mismatched and 8 `rumi-step` refused, row AA's 22 matched and 10 refused after case A. First refusals: `PcurveFit` 5 (CTC 4 ap242-e1, CTC 5 ap242-e1, FTC 11 ap242-e2, STC 7, STC 10), `Unsupported` B_SPLINE_SURFACE_WITH_KNOTS 1 (CTC 2 ap203), `Nurbs` 1 (CTC 2 ap242-e2), `Brep` `ToleranceAboveCeiling` 1 (FTC 6 ap242-e2, `read`'s refusal at the ceiling). Healed column (ADR-0041, `read` refuses and `read_healed` matches; not counted toward R5): 6, the five `PcurveFit` files and FTC 6 ap242-e2. R5's 90% (29 of 32) is not met: 24 of 32, 75%. Print lines of the 24 matched files, `widened <n>, largest <to>, declared <u> (<to/u>)`: CTC 1 ap203 4, 6.55e-3 mm, 5.08e-2 mm (0.13×); CTC 1 ap242-e1 14, 3.37e-3, 1e-2 (0.34×); CTC 1 rd 4, 6.55e-3, 5.08e-2 (0.13×); CTC 2 rc 78, 3.86e-2, 1.192e-1 (0.32×); CTC 3 ap203, CTC 3 ap242-e2, CTC 3 rc, CTC 4 ap203, CTC 4 rd, FTC 6 rd, FTC 8 ap242-e2, FTC 8 rc, FTC 9 ap242-e1, FTC 9 rd, FTC 11 rb, STC 6, STC 8 and STC 9: none widened; CTC 5 ap203 18, 9.09e-3, 5.08e-2 (0.18×); CTC 5 rd 6, 1.82e-2, 9.32e-2 (0.20×); FTC 7 ap242-e2 50, 3.46e-2, 1.27e-1 (0.27×); FTC 7 rd 40, 5.92e-3, 1.0e-2 (0.59×); FTC 10 ap242-e2 5, 2.18e-3, 5e-3 (0.44×); FTC 10 rb 4, 2.18e-3, 1e-2 (0.22×); no file passes 0.59× its declared value. Kill check, AA / R5: the cases in hand are all built and the rate is 24 of 32, 5 short of 29; the eight refusals have no case in the plan (six of them are the healed column's, ADR-0041), so the kill criterion's escalation to the user fires. The run still fails `scoreboard_is_the_committed_tier` on the fetched directory, as before; the scoreboard print is the measurement.

Row Z's count by case (plan #1569's Ground truth, 2026-11-03, MacMini1; `rumi_step::read` at `IMPORT_BOOLEAN` on the 33 fetched files, the X scoreboard reproduced with the same totals, then each first refusal's entity inspected in its file): `PcurveFit` 8: in 7 the edge curve itself lies off its face's surface (max distance 5.4e-3 mm CTC 1 ap203 and rd, 3.4e-3 CTC 1 ap242-e1, 1.9e-2 CTC 2 rc, 3.0e-3 FTC 7 ap242-e2, 1.1e-3 STC 10; FTC 11 ap242-e2's `LINE` lies on its plane and its vertices 2.5e-3 to 3.7e-3 off it), each above the 1e-3 mm edge tolerance and within the file's declared `UNCERTAINTY_MEASURE_WITH_UNIT` (5e-3 to 1.2e-1 mm); STC 7 carries FTC 7's edge on a B-spline face, gap 2.9e-3 (the off-surface distance not measured), so the fit is not what fails; `TOROIDAL_SURFACE` 7: 6 a seamless partial-turn concave fillet whose `v` reaches the tube cut at ±π (#1404: CTC 5 rd, FTC 6 ap242-e2, FTC 8 rc, FTC 10 ap242-e2 and rb, STC 8), 1 a seamless full turn bounded by two closed circles whose vertices differ in angle (FTC 11 rb); `CYLINDRICAL_SURFACE` 6: 4 two closed circles whose vertices differ in angle by 90° or 180° (CTC 3 ap203 and rc, CTC 4 ap203, FTC 8 ap242-e2), 2 a full-turn band of 12 edges with no seam beside one closed circle (#932: CTC 5 ap203 and ap242-e1); `ELLIPSE` 4: every one an edge curve between a plane and a cylinder or B-spline face, none a free curve or a lone trim (CTC 2 ap203, closed; FTC 6 rd, FTC 7 rd, STC 6, arcs); `CONICAL_SURFACE` at its apex 3: radius 0 at the placement, a drill-point face whose two generator edges meet at the apex vertex (CTC 2 ap242-e2, CTC 4 ap242-e1 and rd); the same class has a second form, a positive-radius cone whose face is closed by a `VERTEX_LOOP` at the apex (in CTC 1 ap203 and rd, CTC 2 ap203, CTC 4 ap203, CTC 5 ap203 and ap242-e1, FTC 6 rd, STC 6, STC 10), and STC 7's radius −2.9e-11 at a height is a third; read at 6e-3 and 2e-2 mm, the `PcurveFit` files refuse next on these (`VERTEX_LOOP` CTC 1 ap203 and rd, radius 0 CTC 1 ap242-e1, STC 7's negative radius) and on torus and cylinder. Census by `grep -c` per file: `TOROIDAL_SURFACE` in 20 files, `ELLIPSE` in 10, `CONICAL_SURFACE` in 24 (radius 0 in 5: CTC 1 ap242-e1, CTC 2 ap242-e2, CTC 4 ap242-e1 and rd, FTC 6 ap242-e2; an apex `VERTEX_LOOP` in 9; X's review census of 22 and 25 counted differently); no file carries a `PCURVE`. The 3 `free_curves` mismatches match OCCT on counts, bbox, area and volume (a scratch `score_model` with the free-curve check after the mass check): rumi counts 1, 58 and 118 `GEOMETRIC_CURVE_SET`s, each reached from a `GEOMETRICALLY_BOUNDED_WIREFRAME_SHAPE_REPRESENTATION`, as spec E3-06 counts them, and the record says 0 because Gmsh drops free curves (as on the Cooke): the difference is the record's, not the reader's. phos-core and phos (`origin/main`, 2026-11-03) call neither `cone_patch` nor `ruled_patch`.

Row X's premise check (plan #1359's Ground truth, 2026-10-29, MacMini1, `grep -c` per file; #1363): NIST's MBE PMI STEP files (`NIST-PMI-STEP-Files.zip`, 13,976,599 bytes, sha256 `8fa78429…1911`, terms "can be used without any restrictions") unzip to 33 files, 56.7 MB, 11 parts (CTC 1–5, FTC 6–11, each geometry-only, AP203 for CTC and AP242 with PMI) plus 5 STC AP242 files; 22 of 33 files and 8 of 11 parts carry `TOROIDAL_SURFACE` or `RATIONAL_B_SPLINE_*` (CTC 1, CTC 3 and FTC 9 are clean), and every `FILE_NAME` has an empty `originating_system`, so per-system totals cannot come from the header on that tier. ABC and Onshape public documents were not sampled.

`gh` colours its JSON output under `GH_FORCE_TTY`, and `CLICOLOR_FORCE` overrides `NO_COLOR`, so a `scripts/` row
that parses `gh` output sets both `CLICOLOR_FORCE=0` and `NO_COLOR=1`, as `scripts/check-immutable.sh`'s label check
does (plan #422: three review rounds, #450, #451).

`fixtures/step/triplet.step` is a different assembly from the Cooke, not a clean copy of it: its rims (r 12.43, 6.526, 9.81) and z ranges
are the Cooke's bounding boxes, which belong to the untrimmed BSpline optical surfaces; the Cooke's rims are r 9.500,
5.000, 7.500, and its Lens 2 is biconcave where the triplet's is convex (`12-cad-healing.md`, "Lens 2 at the
micrometre scale"; 2026-10-14). Its tests are self-consistent and stand. A row that compares triplet and Cooke
results, or reads the triplet as the Cooke, rebuilds it first (new expected values: an ADR and `tests-changed-approved`).

Since plan #659 (PR #665) `mesh.py` merges coincident nodes on every run, so a failed `fragment` bond can pass the
coincident-node checks (#711: with `fragment` stubbed out, `two_slab.step` still gives two volumes sharing 14 triangles
and no coincident node). A row that relies on bonding on the Gmsh path checks for shared interior triangles (as `cooke.rs`
and `triplet.rs` do), or has `mesh.py` report the merged-node count, not only that the checkers pass.

truck-geometry 0.5's `uuder`/`vvder` are wrong at degree 3 in the differentiated direction, rational or not (`11-quirks.md`,
#766; CR #760): a row that uses truck as a reference compares second partials against a central difference of its first
partials, with the step justified by a measured derivative bound (`NURBS_FD_STEP` 1e-6, CR #763, #771). phos-core keeps
its own NURBS copy until its plan switches the call sites (the user's, PR #737); the two copies drift from phos-core
`e7b5cc4`, the SHA `rumi-nurbs/README.md` records, so a row that changes `rumi-nurbs`'s public API checks that plan's state
first (Risks: API churn).

`BrepBuilder::build()` widens entity tolerances to the gaps it finds (ADR-0027), so a fixture broken on purpose is built and
then mutated: `Brep::move_vertex` is the only mutator so far, and `flip_trim`, `remove_face` and `set_trim_curve` from E1-06
wait for a consumer (plan #774, CR #803). A row that adds a mutator ends it with `debug_check` (ADR-0026: debug builds run
`rumi_validate::BrepChecks` after `build()` and every mutator, release builds do not).

A tool that calls a live service refuses every unknown argument from its first item, `--help` included: in plan #1077's M4 the
reviewer ran `tess.py --help`, which created seven Onshape scratch documents, and the refusals took five review rounds (#1193,
#1201, #1205, #1207; PR #1096). `rumi-mesh-surf` (plan #1077) meshes every fixture watertight from `rumi-brep`
entities with spade's CDT (ADR-0031) and `brep:<i>` tags on untagged faces (ADR-0032); the Cooke needed its edge-to-face
tolerance widened to `IMPORT_COOKE` 2 µm (CRs #1153, #1156: real exports carry micrometre gaps), and `closest_point` misses
on one of its edges (#1154, row U). Rows of T's shape ran four times their planned items again (19 planned, 67 items, 37 CRs).

Gmsh 4.15.2's `gmsh.algorithm.tetrahedralize` returns a strict subset of a point set's Delaunay tets (hull tets missing, no
Steiner point: 200 points, 1048 against 1131; 10^4, 65357 against 66410; #1290, PR #1237), so it is no reference for tet
sets or counts; a row that compares with Gmsh reads `mesh_step`'s meshes by quality, volume and recovered faces. `rumi-mesh-tet`
ran 5.4e7 tets/min on 10^5 uniform random points with random insertion order and no spatial sort (ADR-0005's first evidence,
release, MacMini2), fifty times the 1e6 `04-meshing.md` calls enough, so throughput is no constraint on the fixtures.
Rows of V's shape ran 40 items against 15 planned, the four-times budget a fourth time.

ADR-0042's spike (row AD, plan #1994, PR #2003) is in the ADR's Verdict, measured at `BASE` e1450ff, before AC's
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
| OQ-10 | Materials: rumi needs thermo-mechanical properties (E, ν, ρ, α, k, cp) for metals and glasses; phos-core has a glass database with optical properties (n, dn/dT) | **Answered 2026-10-06 (user on #187, ADR-0020):** by value. Every solver API takes properties by value per region; phos-core owns glass records and passes them by value; `rumi-materials` holds cited non-optical records looked up by name within a validity range, never a cross-repo key. (Adopted 2026-09-26 until then: one material name keyed both repos) | E2-03 | The name key is a brittle cross-repo interface: catalog spellings differ (N-BK7 / NBK7), vendor equivalents (Schott vs Ohara), renames and catalog versions, and temperature-range mismatches, all failing silently. Alternatives to weigh at the review: solver APIs take material properties by value so the name is only a convenience lookup; a stable material id (catalog + name + catalog version) with an explicit mapping table; phos-core supplying the full record. The E2-03 planner raises this with the human before scoping |
| OQ-11 | Exact reference for `rumi-predicates` (E2-06, R4's oracle): `rug` was named at approval, but it is LGPL-3.0+ (crates.io, 2026-10-06), which `deny.toml` denies by omission and the clean room forbids linking (ADR-0002) | **Answered 2026-10-28 (user on #1221, with V's spec E4-06):** `num-rational` 0.4 (MIT OR Apache-2.0) in `[workspace.dependencies]`, `rug` dropped (PR #1237). The default until then: `num-rational` (MIT/Apache-2.0): `BigRational::from_float` is exact for every finite `f64`, and a cofactor determinant in `BigRational` needs no scaling code; a new dev-dependency, so the user approves it with the answer | E2-06 | Alternatives: `rug` behind the subprocess boundary (a Python `gmpy2` or `fractions` oracle under `tools/`); or trust `robust`'s own tests and drop the reference. Changing R4's oracle is the user's (Decision rights); V's planner raises it before scoping E2-06 (E2-06 on V since 2026-10-27) |
| OQ-12 | `scripts/check-immutable.sh`'s hand-written awk lexer (its `fn` regex and `islit`) has one gap per review round: #358 (comments inside a multi-line `let`), #363 (a raw string ending in a quote), #365 (a nested `fn` ends the `-W` hunk), #350 (adjacent functions merged, fails closed), #448 (`vec![x; n]`, named constructors other than `new`/`from`, struct literals; plan #422's M3 review). Patch each, or match "a `let` read by an `assert_eq!`" structurally with ast-grep (MIT, tree-sitter Rust; review 2026-10-11 finding 11)? A new tool dependency is the user's | Patch only what fails open on a form the tree has (#349, row I, done); the five lexer gaps wait, none has a form in `crates/` that an assertion reads today | #358, #363, #365, #350, #448 | ast-grep adds a binary to every clone and the gate; the awk has 18 commits and 135 lines. The next plan that lists `scripts/check-immutable.sh` beyond #349 raises it before scoping |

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
| E0-02 | Gate additions to `scripts/check.sh` (the license scan and bare-`#[ignore]` check are in it since plan #4): predicate lint (grep for raw float compare near `orient`/`insphere`), tolerance and assertion diff (ADR-0011) |  | E0-01 | 1 |
| E0-03 | ~~`CLAUDE.md`, `CONVENTIONS.md`, ADR log seeded with 0001–0012, spec template, WI template~~ Done at workflow adoption (2026-09-26) |  | E0-01 | 1 |
| E0-04 | ~~Knowledge base import: move `docs/knowledge/*` from this bundle, verify links, add index~~ Done at workflow adoption (2026-09-26) |  | E0-01 | 0.5 |
| E0-05 | Fixture policy: what lives in repo (\<5 MB), what is fetched (ABC subset script, checksummed). Cut from plan #453 (no fetched fixture); its first consumer is E1-08's corpus ("Volume mesher"); P's E1-03 runs on the in-repo fixtures only. On row X since 2026-10-29 | [ADR] | E0-01 | 0.5 |

#### E1 — Research and specs (G1: human confirms solver sourcing and kernel port scope)

| Id | Title | Tags | Deps | Est |
| -- | -- | -- | -- | -- |
| E1-01 | Deep research: open-source FEM/mesh/CAD options per `agent_docs/knowledge/09-research-backlog.md`; output `agent_docs/knowledge/10-solver-options.md` + a solver-sourcing ADR confirming in-house | [ADR] | E0 | 2 |
| E1-02 | License audit of the "read, port" rows of `agent_docs/knowledge/06-licenses.md` (openNURBS, truck, foxtrot, MFEM, Shewchuk, fenris) against upstream, plus the corrections ADR-0016 lists; linked deps are gated by `cargo deny`. Its ruststep, foxtrot and truck rows are corrected in P's E1-03 from `10-solver-options.md`; the full audit waits for a row that ports from MFEM or fenris |  | E0 | 0.5 |
| E1-03 | Evaluate `ruststep`: parse the fixtures (six AP214, one AP242; it ships AP201 and AP203 only); what `espr` generates from its AP214 EXPRESS; failure taxonomy; decide depend, fork or an own Part 21 reader for the `rumi-brep` subset. On row P since 2026-10-16, in-repo fixtures only | [ADR] | E0-05 | 1 |
| E1-04 | Evaluate `faer` sparse direct (LU/Cholesky) and CG+preconditioner on 100k-DOF synthetic systems; timings |  | E0 | 1 |
| E1-05 | Survey phos-core's NURBS code (`phos_tools::geometry::{nurbs,b_spline}`, `tools/src/geometry/` in its checkout) against OQ-1; write the move spec: what moves into `rumi-nurbs`, what stays (its `bvh`, `sample` coupling), how phos-core re-exports. On row N since 2026-10-15 | [SPEC] [HUMAN] | OQ-1 | 1 |
| E1-06 | ON_Brep port spec: entity set (Vertex, Edge, Trim, Loop, Face, Surface, Curve2d/3d), tolerance fields, orientation rules, what is out of scope (booleans, fillets). On row O since 2026-10-15 | [SPEC] | E0 | 2 |
| E1-07 | Sample assembly: human builds in Onshape, exports STEP (AP242) + parts (done 2026-10-09, commit 0409431, #132); agent writes `<stem>.faces.json` and `fixtures/README.md` with face-tag expectations (row G) | [HUMAN] | OQ-8 | 0.5 |
| E1-08 | Corpus: done on row X (ADR-0034: 8 NIST files committed in `fixtures/step/nist/`, 33 fetched by `tools/corpus/fetch.py` from `fixtures/corpus.toml`, checksummed; the ABC `corpus.yml` nightly is dropped, #1561's roadmap half). On row X since 2026-10-29 (from "Volume mesher") |  | E0-05 | 1 |
| E1-09 | ~~Evaluate `robust`~~ Settled by plan #4: `rumi-predicates` wraps `robust` (adaptive precision, exact fallback) |  |  | 0 |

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
| E3-06 | `rumi-step` reader: AP203/214/242 subset → `rumi-brep`; entity coverage table; unsupported → typed error; the analytic surface types O left (plan #774 Non-goals). On row P since 2026-10-16; the torus and rational B-splines on row Y since 2026-10-29; the ellipse, apex cone, seamless cylinder forms, torus cases, pcurve fits and the free-curve rule on row Z since 2026-11-02 | [SPEC] | E1-03, E3-03 | 3 |
| E3-07 | `step_import` client in `rumi-mesh-gmsh` (Gmsh's `occ` kernel, ADR-0004; done on row P, 2026-10-16); `heal` and `tessellate` wait for their consumers; timeouts; version pin | [ORACLE] | E0 | 1.5 |
| E3-08 | Oracle tests: for each fixture and corpus model, compare `rumi-step` vs OCCT on face count, edge count, bbox, area, volume (tolerances in registry). Counts (per solid, free curves excluded) and bbox on row P since 2026-10-16; area and volume on row Q since 2026-10-18 (they need E3-05's mass properties, and `step_import` to record them); the corpus half (the scoreboard, R5's 90%) on row X since 2026-10-29 | [ORACLE] | E3-06, E3-07 | 1 |
| E3-09 | Face tagging. v1 on the Gmsh path (done, plan #60): solid names from `getEntityName` after fragmenting; face names from a human-editable map `<stem>.faces.json`, a point per face, since STEP face labels never reach Gmsh (spike #62: `Geometry.OCCImportLabels` gives no `$PhysicalNames`); both written to `names.json`. v2 from STEP names and colours plus a geometric fallback, after E3-06 |  | E4-04 (v1), E3-06 (v2) | 1 |
| E3-10 | Minimal healing: sew faces within tolerance, fix trim gaps, report what changed. On "Surface mesher" since 2026-10-16 (its consumer; E4-14 names it v2's healing); on "B-rep healing" since 2026-10-24 (split from T, plan #1077) | [SPEC] | E3-04 | 2 |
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
| E7-03 | Field export (done, plan #60, ADR-0018): temperature and displacement fields on tagged faces and elements, with frames, units and provenance, in a form phos-core reads (interpolation to an aperture grid is phos-core's) |  |  | 1.5 |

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

## Change log

One bullet per entry (bare lines render as one paragraph). Newest first.

- 2026-11-17 (`/roadmap next`, headless on MacMini1): AG = Analytic surfaces 1 next, beside AB (plan #1772, MacMini2, in M2). `Analytic-surfaces` split into a group of three, as its row note asked this pick to do from AF's Verdict: AG (ADR-0042 part 1, the five analytic surfaces in their own parameters, the fitted trims kept), AH (part 2, trims with no fitted curve and rows Y to AA's case rules out of `topology.rs`, after AG) and AI (question 3, the seam edge dropped and the mesher's cut as production code, after AH): the ADR's own parts, which "can be taken alone" (its Decision), and AF's kill row named "parts 1 and 2 with seams" as an option, so the seam is its own row. Since the last pick (2026-11-14): AF done on PR #2071 (the user's `go`, 2026-11-16) and AE done on PR #2062 (ADR-0045 accepted, 32 of 32 by `read`), both bullets below; no kill criterion fired (AF used 15 items against its 16; Cooke solid 3's mass rise is ADR-0042's open reading, carried into AH's kill row); no new ADR on `main`. From the PRs' learning: the flipped `ORIENTED_EDGE` is refused, not flagged (#2111), so AE's kill row retires with the row (#2162 moot); 8 of 32 files widen past `MESH_CHORD`; part 2's exact trims can raise a healed rim's mass residual (CR #2125), so AH's exit prints Cooke solid 3's; the case logic that stays (the poles, the cut, `u0`'s anchor, the rim split: #2080, #2081) is named in AH's and AI's rows; `triplet` seam-free (question 2) is unmeasured and AI's. Weighed: AG is independent of plan #1772 (the Order paragraph names both Files sets; AG adds no tolerance constant and no `rumi-validate` check); `Volume-mesher` waits for AB; the backlog holds no verified bug that fails open: #1804 (a debug-only panic, no committed reproducer), #2064 (a typed refusal AF showed the cut removes: AI's), #2080 and #2081 (the spike's patch: AI's), #2082, #2092 and #2150 (nits), #2162 (moot). Runner-up: `Analytic-surfaces` next as one row (several plans in one row, against the one-plan size), or `Volume-mesher` (not independent of plan #1772). Kill rows AG / R5, AH / R5 and AI / R5 added from ADR-0042's own kill clauses and AF's. Deferred: 4 issues added (#1804, #2092, #2150, #2162), 5 moved to the rows (#1933 to AH; #2064, #2080, #2081, #2082 to AI), 13 conditions refreshed (#875, #884, #988, #1745: AE's no-ceiling read reached none; #1178, #1733, #1648, #1973: AI's; #885, #886, #1734, #1790, #1975: AH's), 119 waiting. Over caps: 1 line (the file's size, 64,669 bytes at HEAD before this pick, from Facts and Backlog), run /roadmap.

- 2026-11-17: review (roadmap-reviewer, claude-opus-5-5)

  - 1: accepted in part: the Order paragraph says the three rows raise no outcome's rate and what they buy; rejected: R5 to Done outcomes and a new outcome line, the user's (outcome acceptance; the user kept the rows under R5 on 2026-11-13)
  - 2: accepted: `Volume-mesher` moved after AG, its After cell `AB`
  - 3: accepted: AI's After is AG; AH and AI one at a time, either order
  - 4: rejected: headless shortens only the text it wrote (the skill); the bullet's over-cap note carries it to the interactive `/roadmap`
  - 5: accepted in part: the ADR range and ADR-0004's status corrected; rejected: the one-line replacement cuts text the user approved
  - 6: rejected: as 4, not this run's text
  - 7: accepted: a unit test on a builder-made face; the scripted fixture only for #1733's hole
  - 8: accepted: AI names the edge-count tests, ADR-0042's acceptance as the ADR and the label
  - 9: accepted: the implicit equation within `NURBS_ORACLE` and a point-set inversion onto today's patch
  - 10: accepted: AH's mass kill fires on a residual above today's, Cooke solid 3 excepted up to AF's reading, which the user's go waived
  - 11: accepted in part: truck-geometry 0.5's `Plane`, `Sphere` and `Torus` as `reference` for three (an existing dev-dependency); rejected: a Gmsh `getParametrization` call, a Core oracle-protocol change, left to AG's planner as a CR
  - 12: accepted in part: the Order paragraph says no tool reaches `rumi_step::read`; rejected: weighing a row that exposes the import now, a product decision for the user at the next interactive `/roadmap`

- 2026-11-17 (`/orchestrate headless` on MacMini1): AE done (plan #2051). ADR-0045 accepted and spec E3-06 amended and approved; `read` reports gaps in entity tolerances and `Widened` entries, `rumi-mesh-surf` refuses a face over the caller's chord, AD's flipped `ORIENTED_EDGE` is refused naming edge `#80`, and the scoreboard reads 32 of 32 `Matched` by `read` alone (bar 29), the count over `MESH_CHORD` beside it (PR #2062).

- 2026-11-19 (`/orchestrate headless` on MacMini1): AG done (plan #2171). The plane, cylinder, cone, sphere and torus are read in their own parameters in `rumi-nurbs` (closed-form inversion, poles and the apex as known rows), the fitted trims kept and checked at 65 samples (spec E3-06); specs E1-06 and E3-06 amended; the fetched scoreboard reads 32 of 32 (kill row AG / R5 not fired); ADR-0042 stays `proposed` until AI (PR #2188).
