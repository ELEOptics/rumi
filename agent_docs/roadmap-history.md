# Roadmap history

## Done rows

| Row | Plan | Topic | After | Scope | Exit criterion | Status |
| -- | -- | -- | -- | -- | -- | -- |
| A | [#4] | rumi v1 |  | Walking skeleton (R1): STEP → Gmsh → Tet4 thermal → static with thermal strain → fields on tags, each step a `rumi-jobs` run. | - | done 2026-09-26 |
| B | [#25] | rumi v1 |  | Trustworthy solvers (R2): MMS order, closed-form rod and gravity column; ADR-0016 decided (in-house solvers on faer, CalculiX the oracle). | - | done |
| C | [#60] | rumi v1 |  | Multi-material fields on named faces (toward R3): solid and face names through Gmsh, bonded parts, field export (ADR-0018) on the two-slab fixture. | - | done |
| D | [#133] | rumi v1 |  | Lens loads (toward R3): the face-map bugs plan [#60] left, convection BC and sphere, element stress recovery. | - | done 2026-10-06 |
| E | [#186] | rumi v1 |  | Lens mounts and materials (toward R3): the bugs plan [#133] left, mount idealizations (ADR-0019), materials by value (ADR-0020), nodal averaging. | - | done 2026-10-06 |
| F | [#252] | rumi v1 |  | Harness (R4 on the Gmsh path): predicate lint, tolerance and assertion diff (ADR-0011), the `Validate` trait and mesh checkers on the Gmsh meshes. | - | done |
| G | [#336] | rumi v1 |  | Lens assembly (R3): the fail-open gate bugs plan [#252] left, the face-map hardening, and the E1-07 Cooke STEP's first read. | - | done |
| H | [#381] | rumi v1 |  | CAD healing spike (R3, E4-14): probes of the Cooke STEP's three defects through Gmsh's `occ` kernel; ADR-0022 picked the scripted fixture. | - | done 2026-10-11 |
| I | [#422] | rumi v1 |  | Triplet fixture (R3): `fixtures/step/triplet.py` and its STEP, a barrel and three lenses that bond through `fragment`; ADR-0022 accepted. | - | done |
| J | [#453] | rumi v1 |  | Lens assembly run (R3): the thermal-structural run on `triplet.step`; phos-core reads the export (ADR-0018, ADR-0023's `opt:` faces). | - | done |
| K | [#472] | rumi v1 |  | Bending accuracy (toward R2): Tet10 (ADR-0024), cantilever and constrained bar, CalculiX cross-check as a pinned subprocess (E6-06). | - | done |
| L | [#572] | rumi v1 |  | Agents (R7): `rmcp` MCP servers per discipline, `rumi-cli`, `docs/agent-guide.md`; a fresh agent completes a run from the guide alone. | - | done |
| M | [#659] | rumi v1 |  | CAD healing (R3): the Cooke healed by the barrel cut and `fragment` at an import boolean tolerance (ADR-0025); Lens 2 stays dropped ([#696]). | - | done |
| N | [#729] | rumi v2: in-house kernel and mesher |  | NURBS core (toward R5): `rumi-nurbs` per spec E1-05 (curves, surfaces, inversion), the bugs plan [#659] left; oracle truck-geometry 0.5. | - | done |
| O | [#774] | rumi v2: in-house kernel and mesher |  | B-rep core (toward R5): `rumi-brep` as the ON_Brep port per spec E1-06 (ADR-0003 accepted), `BrepChecker` (ADR-0026), per-entity tolerances (ADR-0027). | - | done |
| P | [#834] | rumi v2: in-house kernel and mesher |  | STEP reader (toward R5): `rumi-step`'s own Part 21 reader per spec E3-06 (ADR-0028), `step_import` as the OCCT oracle (ADR-0004's oracle half). | - | done |
| Q | [#965] | rumi v2: in-house kernel and mesher |  | B-rep queries (toward R5): spec E3-05's queries and mass properties against OCCT and Onshape (ADR-0029, ADR-0030); the bugs plan [#834] left. | - | done 2026-10-24 |
| R | [#1036] | rumi v2: in-house kernel and mesher |  | Toolchain pin (R4): rustc pinned by `rust-toolchain.toml`, so the gate runs the same release on every machine ([#1027]). | - | done 2026-10-24 |
| S | [#1066] | rumi v2: in-house kernel and mesher |  | Immutable-test gate (R4): `scripts/check-immutable.sh` flags a deleted or moved test, not only a removed assertion line ([#1063]). | - | done 2026-10-24 |
| T | [#1077] | rumi v2: in-house kernel and mesher |  | Surface mesher (toward R6): `rumi-mesh-surf`'s per-face CDT per spec E4-05 (ADR-0031, ADR-0032), Onshape tessellation goldens (E3-11). | - | done 2026-10-26 |
| U | [#1208] | rumi v2: in-house kernel and mesher |  | B-rep healing (toward R5 and R6): spec E3-10's sew and widen with a report, `read_healed`; the bug plan [#1077] left ([#1154]). | - | done 2026-10-29 |
| V | [#1220] | rumi v2: in-house kernel and mesher |  | Delaunay core (toward R6, R4): `rumi-predicates`' `insphere` on `num-rational` (OQ-11), `rumi-mesh-tet`'s point-set tetrahedralization (spec E4-06). | - | done 2026-10-29 |
| W | [#1310] | rumi v2: in-house kernel and mesher |  | Boundary recovery (toward R6): spec E4-07's `rumi_mesh_tet::recover` on T's surface meshes; Steiner policy ADR-0038, pre-flips ADR-0039, coplanar patches ADR-0040. | - | done 2026-11-06 |
| Y | [#1366] | rumi v2: in-house kernel and mesher |  | Reader coverage (toward R5): the fillet torus and rational B-splines read by `rumi-step` and `rumi-nurbs` (ADR-0033), E3-06 amended, two scripted fixtures. | - | done 2026-10-30 |
| X | [#1449] | rumi v2: in-house kernel and mesher |  | Corpus (toward R5): ADR-0034's two tiers (8 NIST files committed, 33 fetched by `tools/corpus/fetch.py`); the scoreboard: 1 of 32 matched, R5's exit not met. | - | done 2026-11-02 |
| Z | [#1569] | rumi v2: in-house kernel and mesher |  | Reader coverage 2 (toward R5): the E3-06 amendment and ADR-0037; apex cone, ellipse, seamless cylinder and torus faces read; the scoreboard: 15 of 32 (47%), R5's exit not met. | - | done 2026-11-05 |
| AA | [#1752] | rumi v2: in-house kernel and mesher |  | Reader coverage 3 (toward R5): cases A–D read; ADR-0041 (`read` keeps the declared ceiling, `read_healed` has none); scoreboard 24 of 32 (75%), R5 not met. | - | done 2026-11-09 |
| AC | [#1914] | rumi v2: in-house kernel and mesher |  | Reader coverage 4 (toward R5: the E3 exit's 90%; `/roadmap next` 2026-11-10, headless on MacMini1: picked as the Plans preamble and the Change log say, the user's `coverage-keep` on [#1908]; a new row beside AB, open on another Mac, plan [#1772]). After AA: its final scoreboard, 24 of 32 (Facts, "Row AA's final scoreboard run", head 9098f88), is this row's baseline (the reader, `rumi-nurbs`, `rumi-brep`, the fixtures and the tools changed only inside two `topology.rs` tests since: `git diff --stat 9098f88` on those paths, review 2026-11-10 finding 1), so the corpus runs once, at the row's end, with Facts' `--release` command (the README's debug run checks the B-rep after every mutator and panics where `read` would refuse, [#1804]: finding 6). The 8 refusals: 6 are ADR-0041's (the five `PcurveFit` files and FTC 6 ap242-e2's `ToleranceAboveCeiling`: `read` keeps the file's declared ceiling and `read_healed` matches all 6, the healed column; not this row's, and no item loosens a `read` ceiling or a `closure_limit()` use, PR [#1769]'s learning) and 2 are the reader's, this row's two cases: CTC 2 ap203, `Unsupported` `B_SPLINE_SURFACE_WITH_KNOTS` from `closed_seam_trims` on a degree 1 x 3 band whose rim is not at an end or whose seam is not straight ([#1843]; `band.step`'s degree 1 x 2 reads), and CTC 2 ap242-e2, `Nurbs` (`Error::Nurbs` is `#[from]`, so any `?` on a `rumi_nurbs::Error` in any reader file raises it, and the scoreboard drops the inner error: finding 5), whose entity is not yet counted. Independent of AB (no file in `rumi-mesh-tet`, not `rumi-validate`'s Delaunay check, spec E4-08 or `07-references.md`, which plan [#1772] lists; its learning goes in `crates/rumi-step/README.md` and spec E3-06; `rumi-core::tolerance` is on neither plan's Files, so a constant this row cannot do without is a CR). First, the count: the planner reads CTC 2 ap242-e2 with `rumi_step::read` in release, prints the error's `{e:?}` and names the inner `rumi_nurbs::Error` variant, the call site and the Part 42 entity behind it, and reads CTC 2 ap203 on a scratch copy with [#1843]'s check bypassed to see what refuses next; the count stands in Facts before the plan's second item; a refusal found behind either case is a CR, not a free item (Z's and AA's rule), and the bound on the rate is 26 of 32 (81%) whatever the count finds. E3-06 amendment [SPEC] (Core; one amendment for the row, the user approves it on its issue, ADR-0012): the band rule the count names (a degree 1 x n band read with its rim at any row and its seam on any isoparametric line, or the refusal kept with its reason), the `Nurbs` case's rule, and [#1795]'s one-sentence correction with no item (a rational quadratic edge on a plane is its exact rational quadratic image; any other trim is fitted). Fixtures: one scripted fixture per case in the gate (`fixtures/step/<stem>.py`, through Gmsh's `occ` kernel with the timestamp pinned, or written as STEP text as `band.py` and `gap.py` are when OCCT does not write the form (finding 7); its `.oracle.json` and `.mass.json` from `step_import`, read by `fixtures.rs` at the named constants); the dated fetched-tier run in Facts measures the rate (`scripts/check.sh` sets no `RUMI_CORPUS`); the row re-records a fetched record it finds wrong, as Z and AA did. Absorbs [#1843]. Leaves AA's review backlog ([#1733], [#1745], [#1790], [#1804], [#1805], [#1806], [#1891]), [#1746] and AB's ([#1900], [#1901]) in Deferred on the conditions written there (findings 2 and 3): an item of this row that reaches one takes it. Sized as Y: two cases, one fixture and one mapping each, the count, the amendment and the end-of-row run, about six items (the four-times budget: Y ran 66 against 16, so a refusal behind a case is a CR, not a free item) | The count is in Facts; the E3-06 amendment is approved; CTC 2 ap203's band and CTC 2 ap242-e2's entity each read on a scripted fixture into a `rumi-brep` that passes `rumi-validate`'s checks and matches `step_import`'s face and edge counts, bbox, area and volume within the named constants in the local gate; `read` keeps ADR-0041's ceiling (the healed column is printed beside the rate, not counted); the scoreboard re-run on the 33 fetched files with Facts' `--release` command stands in Facts with the date, machine and Gmsh version, and in it CTC 2 ap203 and CTC 2 ap242-e2 are each `Matched`, or the next refusal of each is named in Facts with its CR (finding 4). R5's bar stays 90% (29 of 32; the user's `coverage-keep` on [#1908]) and the reader reaches at most 26 of 32 under ADR-0041, so R5's bar is the user's again at the row's end; since 2026-11-11 it waits for row AD's verdict (the user's `wait`), so the pick at AC's end opens no bar escalation, and AD's exit asks it with `count-healed`, `lower` or `wait`, a coverage option only if the count named a new reader-side case (finding 8; four coverage rows: Y from [#1363], Z and AA from [#1531], AC from [#1908]; the bar is the user's: Kill criteria, AC / R5) | done 2026-11-12 |
| AD | [#1994] | rumi v2: in-house kernel and mesher |  | Import redesign spike (toward R5; `/roadmap` 2026-11-11, the user, interactive: a spike row for ADR-0042, `proposed`, as H was for ADR-0022; the user chose the ADR's `spike` option and, of its three questions, 1 and 2). A spike (workflow.md, Plans): timeboxed, no production code, and no test or `rumi-core::tolerance` constant changed; scratch code runs outside the repo, as ADR-0041's spike did, and its sources are kept in the plan's folder (`agent_docs/plans/<n>-<slug>/`), as H's probes are. Independent of AB (plan [#1772]) and AC (plan [#1914]): it edits only its own plan folder and ADR-0042 (its numbers go in the ADR's Verdict, not in Facts, which AC's plan writes: review 2026-11-11 finding 4). No baseline run (finding 1): `git diff --stat <head>` on the reader's paths against the newest final scoreboard in Facts (AA's 24 of 32, or AC's if AC has merged) says whether that scoreboard still stands, as AC's row did. Question 1 (ADR-0042 part 3, gaps measured and not gated) uses what exists (findings 7 and 8): `read_healed` has no ceiling (ADR-0041) and the scoreboard already prints the healed column and each matched file's widened edges, so the item is one scratch print, for the files `read` refuses and `read_healed` matches, of `widening_of` on the healed model and of the `HealReport`'s moved vertices (a file in which healing moved a vertex is healed, not merely ungated, and is named), with loop closure added only if `widened` lacks it; from that and Facts, the count that would read with no gate, each file's largest gap over `MESH_CHORD`, and the number of files matched today whose largest widened gap already exceeds `MESH_CHORD` (three in AA's Facts: CTC 2 rc 3.86e-2 mm, FTC 7 ap242-e2 3.46e-2, CTC 5 rd 1.82e-2; finding 11), which a gate at the mesher's default chord would refuse. Then two defects seeded on purpose in a committed-tier file, each one a STEP file can carry (finding 6): a face given a neighbouring surface, and a flipped `ORIENTED_EDGE` or `FACE_BOUND` orientation, whose 3D gap is zero; each is recorded as flagged or not by the gap over the chord, by question 2's checks, and by the comparison with OCCT. A pcurve one period off is an argument in the ADR, not a run: no file carries a pcurve, and part 2 recomputes the period. Question 2 (parts 1 and 2, analytic surfaces): on every face of the 33 fetched files and the Cooke (finding 3) that lies on a plane, cylinder, cone, sphere or torus, the `(u, v)` of each edge's samples in closed form from the reader's own `Quadric::coords` (no new surface type), unwrapped around each loop, each loop's turn count and closure residual, and each failure with its face and reason. A loop closed in 3D unwraps to a whole number of turns by construction, so the external check is area (finding 5): for each solid whose faces are all analytic, each face's area from its unwrapped loops (Green's theorem with the surface's closed-form area element), summed and compared with the area `step_import` recorded (`<stem>.mass.json`), the residual printed beside the current reader's on the same solid. For each analytic case rule of rows Y to AA (the torus fillet, the apex cone, the seamless cylinder and torus, cases A and B), the faces it fires on today; the rule falls away only where those faces' loops close and their solid's area residual is no worse than the reader's. Not this row's (the user, 2026-11-11): ADR-0042's question 3 (the mesher cutting a full-turn face on its sampled boundary) and `triplet`'s mass residual with exact trims, which need prototype edits to `rumi-mesh-surf`, `rumi-brep` and `rumi-nurbs`; they are a follow-up row if parts 1 and 2 are go. R5's bar: the user's `wait` (2026-11-11) stands until this row's verdict; the bar is asked once, with ADR-0042's verdict, at this row's end. Sized at about six items (question 1's print, the two seeded defects, question 2's loops, its areas, the case-rule count, the ADR's Verdict with the escalation) | ADR-0042 gains a Verdict section holding both questions' numbers with the date, machine, head, Gmsh version and commands (it is `proposed`, so it is edited, not superseded), the scratch sources that produced them are in the plan's folder, and the orchestrator adds one Facts line pointing to the Verdict when it ticks the row; the user is asked for a verdict per part on one escalation (part 3: go or drop; parts 1 and 2: go, drop, or the follow-up row for question 3 first), which states how many of today's matched files exceed `MESH_CHORD` and, per part, which of the Cooke's 26 faces it changes (8 are B-splines, the optical faces among them, which parts 1 and 2 leave alone: finding 12), with R5's bar (`count-healed`, `lower` or `wait`) in the same question; `git diff --stat` against the row's base shows only the plan's folder, ADR-0042 and the roadmap | done 2026-11-13 on Isaacs-MacBook-Pro |
| AE | #2051 | rumi v2: in-house kernel and mesher |  | Gaps measured (toward R5): ADR-0042 part 3 under its own ADR-0045. `read` refuses on no gap size; gaps go in `rumi-brep`'s entity tolerances and `Widened` entries; two immutable tests change under the user's label; `rumi-mesh-surf` refuses a face over the caller's chord; spec E3-06 amended. | ADR-0045 accepted and spec E3-06 amended and approved; `rumi_step::read` returns a `rumi-brep` for `gap.step` and for each of the six healed-column files with the gap in its entity tolerances and `Widened` entries, refusing on no gap size, the two immutable tests changed under the user's label; `rumi-mesh-surf` refuses a face whose largest edge or vertex tolerance exceeds the caller's chord, its error naming the entity, the gap and the chord it would need, on a scripted fixture at explicit chords ten times above and below the gap, in the local gate; AD's flipped `ORIENTED_EDGE` defect (from the plan folder's `seed.py`, as a scripted fixture) is refused with a typed error naming edge `#80`, with no panic in the debug gate (#2111); the scoreboard re-run on the 33 fetched files with Facts' `--release` command at the row's end stands in Facts with the date, machine and Gmsh version and reads at least 29 of 32 `Matched` by `read` alone (R5's bar, the user's `count-healed`), the count over `MESH_CHORD` printed beside it | done 2026-11-17 |
| AF | #2063 | rumi v2: in-house kernel and mesher |  | Seam-free mesh spike (ADR-0042's question 3): patches on a scratch copy, as AD was, no production code. `rumi-mesh-surf` cuts the full-turn faces of `sphere.step`, `boss.step` and the Cooke with no seam edge; the count rule is fixed before the run; the numbers go in ADR-0042's Verdict. | ADR-0042's Verdict gains a question 3 section with the date, machine, head, Gmsh version and commands: each full-turn face of `sphere.step`, `boss.step` and the Cooke meshed seam-free in the copy, watertight (`rumi-validate`), its area within the mesher's chord bound of today's, and each file's face and edge counts under the plan's count rule; `triplet`'s residual today, from the gate's table; the user is asked go or drop for parts 1 and 2 (the "Analytic surfaces" row) on one escalation naming the Cooke faces it changes (the 9 full-turn faces and 9 planes, none of the 8 B-splines); `git diff --stat` against the base shows only the plan's folder, ADR-0042 and the roadmap | done 2026-11-16 on Isaacs-MacBook-Pro |
| AG | #2171 | rumi v2: in-house kernel and mesher |  | Analytic surfaces 1 (ADR-0042 part 1): the plane, cylinder, cone, sphere and torus in their own parameters in `rumi-nurbs` (closed-form inversion, poles and apex as known rows); `rumi-step` reads analytic faces to them, the fitted trims kept; `CONVENTIONS.md` and spec E1-06 amended. | Spec E1-06 and `CONVENTIONS.md`'s parameter-domain clause amended and approved; `rumi-nurbs` evaluates and inverts each of the five surfaces closed-form, each evaluated point satisfying the surface's implicit equation within `NURBS_ORACLE` (no new constant) and each grid point inverting onto today's rational patch as a point set, not parameter-matched (its parameter is not angle-proportional: review 2026-11-17 finding 9), the plane, sphere and torus also against truck-geometry 0.5's `Plane`, `Sphere` and `Torus` (`reference`, E1-05's dev-dependency; finding 11), its poles and apex known rows with no sampled search; `rumi_step::read` builds every analytic face of the fixtures and the committed tier on them, each file matching OCCT as today (face and edge counts, bbox, area, volume) and passing `rumi-validate`, the scoreboard re-run with Facts' `--release` command at the row's end standing in Facts at 32 of 32; `mass`, `query`, `PcurveOnEdge` and `rumi-mesh-surf` read the new surfaces with no existing assertion changed; ADR-0042's part 1 rewritten to what was built (`proposed` until AI); no new `rumi-core::tolerance` constant and no new `rumi-validate` check (independence of plan #1772) | done 2026-11-19 |
| AJ | #2269 | rumi v2: in-house kernel and mesher |  | Release gate (#2264): `scripts/check.sh` builds only `rumi-validate` in release, so a release-only compile error passes the gate (CR #2263, commit 7887f06); one release check of the whole workspace in the full gate, `--fast` unchanged. Core: `scripts/`, approved with the plan. | The full `scripts/check.sh` runs `cargo check --release --workspace --all-targets` (or `cargo build --release`, the planner's call); `--fast` is unchanged (review 2026-11-19 finding 3); the oracle is the real defect, not a scratch crate (finding 2): in a `git worktree` at 7887f06 the new line fails and at 0dac0b6 (#2265) it passes, both recorded in the PR, with the full gate's wall time on this host before and after (finding 4); a test under `scripts/tests/` only where one step of the gate can run alone; no other gate step changed, no existing assertion changed; the user approves the plan (Core: `scripts/`) | done 2026-11-19 |

## Done outcomes

| ID | Outcome | Oracle | Plan |
| -- | -- | -- | -- |
| R1 | Walking skeleton: STEP → Gmsh → Tet4 steady thermal → linear static with thermal strain → fields on `gmsh:<id>` tags, each step a `rumi-jobs` run | `closed-form` linear T profile on the bar; free expansion u = αΔT·x | A ([#4]) |
| R2 | Trustworthy solvers: thermal and structural converge at Tet4's rate; source and body force match closed forms; solver sourcing decided | `property` MMS observed order (L2 ≥ 1.8, H1 ≥ 0.9; Brenner and Scott ch. 4–5); `closed-form` rod with generation, gravity column; `user` ADR-0016 at the M1 demo | B ([#25]), K (bending) |
| R3 | Fields on the sample lens assembly's `opt:` faces, in a form phos-core reads (E7 exit criterion) | `fixture` the scripted triplet (`fixtures/step/triplet.py`, ADR-0022; the user pre-authorized a synthetic fixture for R3 on 2026-10-11, so the oracle changed with the pick: review 2026-10-11 finding 9) with its face-tag expectations, `closed-form` each optical face's meshed area against its spherical cap; the Onshape STEP (E1-07, `Cooke Triplet Barrel Demo.step`) is "CAD healing"'s fixture; `user` phos-core reads the exported fields | C, D, E, G, H, I, J, M (CAD healing) |
| R4 | Harness: exact predicates pass adversarial suites; mesh checkers run in the local gate | `reference` arbitrary-precision evaluation, named `rug` at approval; `rug` is LGPL-3.0+, so OQ-11 asks the user for the reference (default `num-rational`); answered `num-rational` on [#1221] (V, 2026-10-28); `property` mesh checker invariants (Euler, conformity, orientation) | F (checkers, gate), R (toolchain pin), S (immutable-test gate), V (predicates, E2-06) |
| R7 | A fresh agent completes a thermal-structural run from `docs/agent-guide.md` alone (E8 exit) | `user` the human watches a fresh-agent run | L |

## Done kill criteria

| Row | Signal | Ask |
| -- | -- | -- |
| AD / R5 | Question 2 shows fewer than half of the analytic case rules of rows Y to AA fall away (their faces' loops close and their solid's area residual is no worse than the reader's), or an all-analytic solid's area residual is worse than the reader's (ADR-0042's mass clause, measured here as area; `triplet`'s mass with exact trims is the follow-up row's: review 2026-11-11 finding 5), or a seeded defect is flagged by neither the gap over the chord nor question 2's checks (the OCCT comparison is recorded, but a user's file has none), or a question cannot be answered without the prototype edits the row leaves out, or the row passes 24 items (four times its six) | drop the part (ADR-0042 narrowed or dropped), widen to a prototype row, or continue? |
| AC / R5 | After one CR on a case's mapping, a model still refuses or mismatches on an entity of that case, legal in Part 42 (the mapping is the wrong model, not a bug; a refusal on another case is the count's, not a signal), or the count shows CTC 2 ap242-e2's `Nurbs` error comes from an entity `rumi-nurbs` cannot represent without a public API change (phos-core consumes it: Risks, API churn; review 2026-11-10 finding 5) (the row is AC since 2026-11-10; the rate is no signal on this row: 26 of 32 is its known bound under ADR-0041, and the bar is the user's at its end, asked at row AD's verdict since 2026-11-11) | drop the case and end the row on the other, a `rumi-nurbs` row first, or continue? |
| AF / R5 | After one CR on the cut, a full-turn face (`sphere.step`, `boss.step`, the Cooke's 9) meshed with no seam edge fails `rumi-validate`'s watertightness, or a named file's counts break the plan's count rule (faces equal OCCT's; rumi's edges plus one per closed direction of each full-turn face equal OCCT's), or the row passes 16 items (four times its four) | drop parts 1 and 2 (ADR-0042 dropped), keep the seam edge and build parts 1 and 2 with seams, or continue? |
| AE / R5 | After one CR on the widening or the chord gate, AD's flipped `ORIENTED_EDGE` defect reads with no widening over the chord and meshes under the chord gate (AD's surface-swap defect is refused `Unsupported` until parts 1 and 2, so it is "Analytic surfaces"'s: review 2026-11-13 finding 6), or the no-ceiling scoreboard at the row's base is under 29 of 32, or a file matched today mismatches OCCT once the ceiling is gone, or the row passes 24 items (four times its six) | drop part 3 (ADR-0045 stays `proposed`, ADR-0041 stands), narrow to ADR-0041's `bounded` (k = 2), or continue? |
| AG / R5 | After one CR on the analytic surface types or their inversion, a fixture or counted file matched today mismatches OCCT or refuses once its analytic faces are read to their own parameters (the scoreboard under 32 of 32), or a pole or apex needs a sampled search (ADR-0042 part 1: known rows), or the row passes four times its planned items | drop part 1 (analytic faces stay rational NURBS; parts 1 and 2 of ADR-0042 dropped), build part 2 on the rational patches, or continue? |
| AJ | After one CR on the release check, the full gate's wall time on this host rises by more than 5 minutes (the PR's before and after), or a crate compiles in release only with a change outside `scripts/` | run the check in `scripts/push.sh` only, or drop it? |

## Change log

- 2026-11-19: review (roadmap-reviewer, claude-opus-5-5)
  - 1: accepted: the `locate` clause and #2222 out of the spike (the split path is off); #2222 to Deferred, the user's item 2
  - 2: accepted in part: the oracle is the real commits in a worktree (7887f06 red, 0dac0b6 green), recorded in the PR; rejected: no test at all, a script test stays where one gate step runs alone (the planner's call)
  - 3: accepted: the full gate only, `--fast` unchanged
  - 4: accepted: the wall time in the PR, the `CLAUDE.md` clause dropped
  - 5: accepted: AH's exit keeps only the independence clause; the three issues stay in `### AH` and go to Deferred as AH's planner's
  - 6: accepted in part: the new sentences cut to the order facts; rejected: cutting the paragraph's older text, not this run's (the skill)
  - 7: accepted in part: no new knowledge doc, the Verdict on #2233 and a section in doc 14; rejected: nothing in an ADR, since the user said the verdict is not ADR-0005's
  - 8: accepted: AB's exit carries the user's amendment (appended, the record kept)
  - 9: accepted: go is AB's thresholds, the worst ratio inside the exception
  - 10: accepted: a 900 s kill is that input's no-go; the kill row fires at two of four
  - 11: accepted: the Baseline's boundary-triangle column first, the driver only under 5%
  - 12: accepted in part: the same column on `rumi-mesh-surf` with spade's `with_angle_limit`, a one-line patch beside Gmsh's; rejected: making it the input, the user named Gmsh 2D
  - 13: accepted: the command, not the line
- 2026-11-19 (`/orchestrate headless` on MacMini1): AG done (plan #2171). The plane, cylinder, cone, sphere and torus are read in their own parameters in `rumi-nurbs` (closed-form inversion, poles and the apex as known rows), the fitted trims kept and checked at 65 samples (spec E3-06); specs E1-06 and E3-06 amended; the fetched scoreboard reads 32 of 32 (kill row AG / R5 not fired); ADR-0042 stays `proposed` until AI (PR #2188).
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
- 2026-11-16 (`/orchestrate`, interactive on Isaacs-MacBook-Pro): AF done (plan #2063). ADR-0042's Verdict has its question 3 section: the 13 full-turn faces of `sphere.step`, `boss.step` and the Cooke mesh with no seam edge, watertight and within bound; `boss.step`, refused today, meshes; the count rule holds except Cooke solid 3 (the known `healed` +1, both columns); Cooke solid 3's mass residual rises 1.961e-4 to 3.562e-4 under its 1e-2 bound (the rim pcurve, #2125). The user answered `go` for parts 1 and 2: `Analytic-surfaces` may run. `triplet` seam-free is unrun (question 2 unmeasured).
- 2026-11-14 (`/roadmap next`, the user, interactive on Isaacs-MacBook-Pro): the order as written. Pick: AF (Seam-free mesh spike) stays the one unclaimed `next` row, for whichever Mac frees first; it edits only its plan folder and ADR-0042, so it is independent of both open plans. Runner-up: none moved up: `Analytic-surfaces` waits for AF's Verdict and the user's go, `Volume-mesher` for AB. Since the last pick (2026-11-13): nothing merged; AE is claimed by MacMini1 (its `/plan` run, no plan issue yet); AB (plan #1772, MacMini2) is in M2 after the user's `accept` on #2031 (CR #2030: a diagnosis item before #1968 lands); no kill criterion fired (AB's prism CRs are outside its kill row, which watches the triplet and Cooke solids); no new ADR. No row added or moved, so no review. Backlog: every open issue is in Deferred, cited by a row or plan #1772's. Deferred: 3 rows dropped (#954, #955, #1619, absorbed by plan #1914 and closed at its merge, which the 2026-11-13 run missed; the Facts line on #955 corrected), 116 issues deferred, no condition met.
- 2026-11-13 (`/roadmap`, the user, interactive on Isaacs-MacBook-Pro): archive migration to the new roadmap shape, at the user's word while `plan/1772-delaunay-refinement` is still open (its roadmap conflict is fixed by hand at its merge). `director/roadmap-archive.sh` folded Plans into one table and moved the done rows, outcomes R1 to R4 and R7, the old Change log, `## Deferred`, the Plans prose and the link definitions to `roadmap-history.md`. By hand: the Scope cells of AB, AE, AF, `Analytic-surfaces` and `Volume-mesher` shortened, their full text under `## Row notes`; those two row keys hyphenated and the outcomes' Plan cells comma-separated (the script reads single-token keys); AB added to R6's Plan cell; the kill rows of AD and AC moved to history (the script matches a bare row key, not `<row> / <outcome>`); the Goal rewrapped to three lines.
- 2026-11-13: review (roadmap-reviewer, claude-opus-5-5)
  - 1: accepted in part: "Analytic surfaces" and AF raise no outcome's rate once AE meets R5's bar, and both rows now say so; rejected: dropping the one and moving AF to `later`, because the user's verdict (`question3`) and answers of the same day (both `next`; the parts 1 and 2 row written now) put them there; the alternative is put to the user at approval
  - 2: accepted: AF's pole and case survey item dropped; AD's caveats 2 and 7 hold it
  - 3: accepted: no `triplet` patch; a conic on a plane has its exact pcurve since #1778, so the Verdict quotes today's residual
  - 4: accepted: AF / R5's `triplet` clause deleted
  - 5: accepted: the count rule is fixed in the plan before the run, and a mismatch fires
  - 6: accepted: AE / R5 and AE's exit name only the flipped `ORIENTED_EDGE`; the surface-swap defect is "Analytic surfaces"'s
  - 7: accepted: "Analytic surfaces" exits on the case rules gone and the B-reps validating without them
  - 8: accepted: #867 dropped from the sentence; the reason is the dev-dependency
  - 9: accepted: no new report type; the gate reads `rumi-brep`'s entity tolerances, and the loop-closure widening is the one new measurement
  - 10: accepted: the chord-gate test passes explicit chords ten times above and below `gap.step`'s gap, which equals `MESH_CHORD`
  - 11: accepted: the refusal names the entity, its gap and the chord it would need, or `read_healed`
- 2026-11-13 (`/roadmap`, the user, interactive on Isaacs-MacBook-Pro): AE = Gaps measured and AF = Seam-free mesh spike next, "Analytic surfaces" later, from AD's verdict `go3, question3, count-healed` (plan #1994; PR #2003 merged before this edit, at the user's choice, so the roadmap did not conflict). The user's answers: part 3 under its own ADR-0045, not ADR-0042 accepted in part; AF a spike with patches as AD was, not a skeleton; AE first and both `next`, unpinned; the pre-mortem for AE, "wrong mesh, no warning" (the chord gate and the scoreboard's report columns are in AE's exit); kill rows AE / R5 and AF / R5 approved, then reworded by the review below (findings 4 to 6; AF sized at four items, its budget 16); the parts 1 and 2 row written now as `later`; the stale `plan/1359-corpus` branch deleted. Approved as drafted after the review (the user declined finding 1's alternative, AF `later` and no parts 1 and 2 row). R5's outcome now counts every file `read` matches with no ceiling (`count-healed`). Since the last entry (2026-11-12): no commit on `main` but two workflow updates (#1983, #2050); AB (plan #1772, MacMini2) is blocked on #2031 (CR #2030, the user's); no kill criterion fired (AD's strict reading was ruled not a kill by the user, 2026-11-12). Found for the rows: no tool reaches `rumi_step::read` today (`rumi-step` is a dev-dependency only); phos-core at `3c62fc4` names no rumi geometry crate. Old roadmap shape: the archive migration waits for `plan/1772-*` to merge (the history seed landed with #2050). Deferred: 7 issues added (AC's review backlog #1933, #1973, #1974, #1975; AB's #1829, #1830, #1912), 3 moved to AE's Existing issues (#1356, #1804, #1891), 6 conditions refreshed (#875, #884, #955, #988, #1733, #1745).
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

## Deferred

The only record of a deferral (never an issue comment: workflow.md, Closing issues). One row per open issue that no row
cites and no open plan absorbs: the condition it waits for, or "outranked by <row or issue>", and the date it was first
deferred (from the Change log; the comments the 2026-10-18 pick left on the issues seeded the conditions). `/roadmap next`
rewrites it on every pick. A CR on an open plan is that plan's (its orchestrator triages it) and is not listed.

| Issue | Waits for | Since |
| -- | -- | -- |
| [#2277] | hardening (AJ's review backlog, P3): `scripts/tests/no-temp-dir-roots.test.sh` traps only EXIT, so an interrupted run leaves `target/tmp-guard-case.*` behind; the next plan listing `scripts/tests/` (Core; #2276 made the same fix in `release-check.test.sh`), or batched with the other `scripts/` nits | 2026-11-19 |
| [#2222] | in the Backlog by the user's item 2 on [#2230]: `refine` hangs in `locate` on `triplet_barrel` at about 16000 nodes on the boundary-split path (`split_at` → `place` → `locate`), which `Frozen-boundary-spike` turns off; the next row that runs [#1774]'s `split` again, or the next item editing `Triangulation::place` with a mesh that shows the hang | 2026-11-19 |
| [#2201] | row AH's planner (spec E3-06 is amended there, Core): its rows name `Surface::cone` and `Surface::torus`; nothing fails | 2026-11-19 |
| [#2211] | row AH's planner: the 65-sample fit check's 22-50% on the corpus and mesh-surf fixtures is measured again once an analytic trim carries no fit (`### AH`); E3-05's budget holds today | 2026-11-19 |
| [#2226] | row AH's planner (`pcurve.rs`'s `invert_point` and `crossing` start Newton from a plain `grid_guess`; the reviewer could not show a pole-row face reaches either): fixed or shown unreachable where AH rewrites the inversion | 2026-11-19 |
| [#2234] | plan [#1772]'s backlog in its Files (`crates/rumi-mesh-tet/src/refine.rs`: `take_tet` drops a refused tet whose subfacets `FACET_SEGMENT_RATIO` shields, without requeueing it; CR [#2229] saw it 32 times on the hex prism): its orchestrator's, else `Frozen-boundary-spike`'s driver, which meets that refusal with the boundary frozen, else the next item editing `take_tet` with behaviour ("Volume mesher") | 2026-11-19 |
| [#2241] | plan [#1772]'s review backlog in its Files (`split_crossed`'s facet-to-subsegment ratio skips two of its three subsegment splits: code or spec E4-08, a choice): its orchestrator's, else the next plan listing spec E4-08 (Core) | 2026-11-19 |
| [#2242] | plan [#1772]'s review backlog in its Files (each boundary split does whole-mesh work: `split_at` scans, `flatten` rebuilds): its orchestrator's, else the next item editing `refine`'s boundary split with a mesh that shows the cost ("Volume mesher", after `Frozen-boundary-spike`) | 2026-11-19 |
| [#2249] | as \[#2242\]: `committed` clones every patch on every boundary split; plan [#1772]'s orchestrator's, else "Volume mesher" | 2026-11-19 |
| [#1804] | a committed reproducer (plan [#2051] left it related, none committed: PR [#2062]), or the next item editing `rumi-brep`'s `build()` loop-closure check with behaviour; row AH's integer closure test replaces the fitted loop's distance check, so its planner re-reads it | 2026-11-17 |
| [#2092] | nit: the next item editing `topology.rs`'s closure limits with behaviour (row AH rewrites the trims; [#2088]'s fix may make the two differ again) | 2026-11-17 |
| [#2150] | nit: the next item editing `topology.rs`'s `closure` with behaviour (row AH's trim rewrite reaches it) | 2026-11-17 |
| [#1973] | AC's review backlog (plan [#1914] merged without it): the next item editing `closed_seam_trims` in `topology.rs` with behaviour: row AI removes the seam rules from `topology.rs`, its planner's (AF dropped the seam in a scratch copy only) | 2026-11-13 |
| [#1975] | nit, as \[#1973\]: the next item editing `plan_band_split` in `topology.rs` with behaviour (row AH removes the case rules there: its planner's) | 2026-11-13 |
| [#1974] | an inline epsilon in an existing `topology.rs` test (the Tolerances invariant): the next plan listing that test with the user's `tests-changed-approved` label (ADR-0011); nothing fails open | 2026-11-13 |
| [#1829] | plan [#1772]'s review backlog in its Files (`crates/rumi-mesh-tet/src/refine.rs`, a rescan of all tets per point): its orchestrator's, else the next item editing `refine` with a mesh that shows the cost ("Volume mesher", after AB) | 2026-11-13 |
| [#1830] | as \[#1829\]: `NotDelaunay` checks `recovered.mesh` while refinement runs on the store; plan [#1772]'s orchestrator's, else "Volume mesher" | 2026-11-13 |
| [#1912] | plan [#1772]'s Files (`refine`'s rustdoc, the crate README, spec E4-08: `InvalidSurface` from the final carve is unnamed): its orchestrator's, else the next plan listing spec E4-08 (Core) | 2026-11-13 |
| [#1900] | plan [#1772]'s review backlog in its Files (`crates/rumi-mesh-tet/src/constrained.rs`): its orchestrator's, else the next item editing `insert_on_walls`'s split-edge seeding with behaviour ("Volume mesher", after AB); the `ambiguous` check refuses the case today, so nothing fails open | 2026-11-10 |
| [#1901] | plan [#1772]'s review backlog in its Files (`crates/rumi-mesh-tet/src/constrained.rs`, a clone per on-wall insertion): its orchestrator's, else the next item editing `insert_on_walls` with a mesh that shows the cost ("Volume mesher", after AB) | 2026-11-10 |
| [#1733] | AC's count (Facts) still refuses `OuterBound` with the hole mirrored across the seam, so: row AI, whose exit meshes or refuses a hole across the cut on a scripted fixture (AF's unrun case), its planner's; else the next item editing `split_holes` with behaviour (review 2026-11-10 finding 3) | 2026-11-10 |
| [#1745] | a counted file with a closed rim that winds about the axis off-circle (AA's, AC's and AE's counts did not reach one; AE read all 32), or the next item editing `topology.rs`'s implicit apex rule with behaviour (row AH's, if the rule is one AD's Verdict lets go) | 2026-11-10 |
| [#1790] | a fixture whose few-span curved trim puts a mesh node past the chord (`rumi-mesh-surf`'s fixtures pass today; [#1778] worked around it), or the next item editing `crates/rumi-brep/src/query.rs`'s containment polygon with behaviour (rows AG and AH change what `query.rs` reads: their planners') | 2026-11-10 |
| [#1805] | the next item editing `crates/rumi-mesh-gmsh/tests/step_import.rs` (AC adds its own stems only if its planner needs them; a missing stem skips a re-run, nothing fails open) | 2026-11-10 |
| [#1806] | a fixture under 1 mm³ in the item that adds it (a relative-only mass check is additive, ADR-0011); `seam_fillet`'s counts, bbox and `validate()` still bite | 2026-11-10 |
| [#1565] | a rejected CR of plan [#1310] (W's kill criterion; the user chose study [#1598] on [#1566]), kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1699] | a rejected CR of plan [#1310], kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1689] | a rejected CR of plan [#1569], kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1665] | a rejected CR of plan [#1569], kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1615] | a rejected CR (study [#1598]'s download permissions; the user on [#1616]), kept open so the question is not asked twice (workflow.md, Core, CRs, ADRs); closing it is the user's | 2026-11-06 |
| [#1746] | the next plan listing `rumi-core/src/tolerance.rs` with spec E3-06 (Core; the spec sentence and `ORACLE_BBOX_TESS`'s justification comment change together, review 2026-11-10 finding 3; the value is unchanged, 2.9 times the headroom instead of 3.5); plan [#1752] merged 2026-11-10 without it | 2026-11-06 |
| [#1734] | a seamless torus face past about 1.2π in `v` in a counted file (the corpus faces are concave fillets of at most π/2), or the next CR on spec E3-06:101's circular-mean rule (Core; the fix cuts at the largest gap between the sorted sample angles); row AH reads the torus in its own parameters and amends E3-06, its planner's | 2026-11-06 |
| [#1648] | a torus band past 180° of the tube in a counted file (the corpus's two-circle torus faces span 39.9° to 163.5°), or the next item editing `topology.rs`'s torus `seam_curve` with behaviour (row AI removes the seam rules: its planner's) | 2026-11-06 |
| [#1658] | nit: the next item editing `EDGE_CURVE`'s ends and geometry in `topology.rs` with behaviour (a refactor alone is not strictly smaller) | 2026-11-06 |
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
| [#1178] | rows AH and AI list spec E4-05 and AI `face.rs`'s cut (AF ran the cut in raw radians against mm with no sliver on 13 faces, not a long thin band): AI's planner puts step 4's uv scaling to the user, implement or strike (Core); the fixtures meet the chord without it and quality is R6's | 2026-10-27 |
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
| [#988] | the next item editing `FreeCurveSet::curves`, or a fixture with a mixed `GEOMETRIC_CURVE_SET`; count all or `Unsupported` is an E3-06 amendment; or a counted file reaches it (Z's, AA's, AC's and AE's counts did not; AE read all 32: a model's first refusal is the scoreboard's, review 2026-10-29 finding 2) | 2026-10-24 |
| [#987] | a row that needs `bbox` well under a second on the Cooke (the CDT mesher classifies without it, plan [#1077] Non-goals; the volume mesher's sizing or point location, if it reads `bbox` per face) | 2026-10-24 |
| [#933] | nit: the next item editing one of its four sites (`geometry.rs:429`, `topology.rs:720`, `:1131`, `pcurve.rs:39`) | 2026-10-18 |
| [#886] | the next item editing `pcurve.rs:35` or `topology.rs`'s inversion error mapping (row AH's, as [#885]) | 2026-10-18 |
| [#885] | the next item editing `topology.rs`'s `face()` (surface sharing) or `pcurve.rs`'s `GUESS_GRID`; the spec deviation is amended or kept with [#910]'s E3-06 amendment (in Q); row AH replaces `pcurve.rs`'s fit and amends E3-06, its planner's | 2026-10-18 |
| [#884] | a fixture with many placed occurrences (the fixtures have at most 4, so the cost does not show), or the next item editing `topology.rs`'s `place`; or a counted file reaches it (Z's, AA's, AC's and AE's counts did not; AE read all 32: a model's first refusal is the scoreboard's, review 2026-10-29 finding 2) | 2026-10-18 |
| [#875] | a row reading other CAD exports (Facts for later rows, from PR [#850]), or the next item editing `topology.rs`'s `placements`; or a counted file reaches it (Z's, AA's, AC's and AE's counts did not; AE read all 32: a model's first refusal is the scoreboard's, review 2026-10-29 finding 2) | 2026-10-18 |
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

## Plans notes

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

After v1. Replaces the Gmsh and OCCT subprocess path with rumi's own; ADR-0003, ADR-0004 and ADR-0005 get their verdicts here.

Not on a row: E4-13 (axisymmetric mesher, waits for Hex elements), E5-06 (transient, v1.1).

## Row notes

### AB

Delaunay refinement (toward R6; `/roadmap next` 2026-11-06, headless on MacMini2: split from "Volume mesher" beside AA, open on another Mac, plan [#1752]; the weighing is the Change log's). After W: its input is `Recovered` (`rumi_mesh_tet::recover`'s Tet4 mesh with one region, its `boundary` per tag and its `patches`; spec E4-07 recovers by flips, so the mesh is conforming, not constrained Delaunay, and its 6.1c bars Bowyer-Watson `insert` through a recovered facet: review 2026-11-06 finding 3), its output a `VolumeMesh` with the same boundary, the tags kept; no B-rep in the API (`rumi-step` and `rumi-mesh-surf` stay dev-dependencies for the fixtures). The boundary is frozen (finding 10): only interior points are inserted, a circumcentre whose cavity would reach a boundary facet is rejected and its tet goes into the exception, so no facet or segment split, no Steiner report, and two bonded solids refined one at a time keep their shared faces (boundary density is T's `Params`); E4-09 (slivers), E4-10, E4-11 and E4-12 stay on "Volume mesher" (3D Delaunay bounds radius-edge, never dihedral, `04-meshing.md`, so R6's 15° is that row's). Its first item is a baseline in Facts, as AA's is: on `recover`'s output of `bar.step`, each `triplet.step` solid and each Cooke solid, `check_delaunay` with the recovered facets exempt, the minimum dihedral between boundary facets and the shortest feature per solid (Cooke solid 2's 0.1 mm rim drives the point count, not an angle: finding 12), and Gmsh's node count on the same solid at the same maximum edge length (`mesh_step`, R6's `reference`), which fixes the point cap at 4 times it (finding 6). E4-08 \[SPEC\]: `agent_docs/specs/E4-08-delaunay-refinement.md` from the template (Shewchuk 1998; Cheng, Dey and Shewchuk 2012 ch. 8; `07-references.md`): insert the circumcentre of each tet above the radius-edge bound (the spec's value, above 2, where the termination proof holds: finding 4) or, when the caller gives a maximum edge length, with an edge longer than it (no graded field: radius-edge refinement grades from the boundary by itself, finding 1); a Delaunay-restoring step if the baseline shows `recover`'s output is not constrained Delaunay, else none (the exit's Delaunay clause follows the baseline); the exception computed from the input alone (the boundary facet pairs meeting below 90° and the tets touching them: finding 5), empty on the bar; termination documented; the spec names `Triangulation::insert` (its cavity checked against the boundary) and `acute_vertices` as its primitives, so AB writes only the circumcentre and encroachment logic (finding 9); the bound is a dimensionless quality target kept in the crate as `DEFAULT_FACE_BUDGET` is, not a tolerance, and the maximum length a caller argument with no default, so no new `rumi-core::tolerance` constant (`tolerance.rs` is on plan [#1752]'s Files, [#1766]; `MESH_ANGLE` is the precedent AB does not follow: finding 7) and no ADR (ADR-0041 is [#1754]; W's ADRs collided with X's, CR [#1567]; ADR-0005's verdict stays with "Volume mesher", R6's exit); the user approves the spec on its issue (ADR-0012). Every topological decision goes through `rumi-predicates` (`orient3d`, `insphere`; no new predicate). E4-02's Delaunay check enters `rumi-validate` from V's `check_delaunay` test helper as a constrained check (every face not on a boundary facet locally Delaunay), after the baseline says what it may assert. Existing issues for its planner: [#1722] (`cavity.rs`'s expansion absorbing a recovered facet is AB's insertion hazard) and [#1280] (with the user's label, if `insert` is rewritten); [#1294] stays (`tolerance.rs`); W's other review backlog ([#1719]–[#1721], [#1723], [#1340], [#1341]) is in files AB does not edit (finding 2).

### AE

Gaps measured (toward R5: the E3 exit's 90%; `/roadmap` 2026-11-13, the user, interactive: ADR-0042 part 3, the user's `go3` on AD's Verdict). After AD: the Verdict's question 1 counts 30 of 32 files matched with no ceiling (29 with nothing moved) against 24, at `BASE` e1450ff; the reader changed after that and after AC's final run at 4b8ec8c (`git log 4b8ec8c..HEAD -- crates/rumi-step/src`), so the first item re-runs that count at the row's base (`read_healed` with no ceiling on the 33 fetched files, Facts' `--release` command) and puts it in Facts before any test edit. ADR-0045 [ADR] (Core, `proposed`, accepted with the plan: AD's spike tested its premise): `read` takes vertex and edge identity from the file and refuses on no gap size; it supersedes ADR-0037's and ADR-0041's `read` ceiling in part; `read_healed` stays for sewing edges the file does not share (spec E3-10) and `BrepBuilder`'s ceiling for programmatic callers. The report is `rumi-brep`'s own, no new type (review 2026-11-13 finding 9): the `Vertex` and `Edge` tolerances `build()` widens to the gaps it finds (ADR-0027) and the `Widened` entries of the `HealReport` (ADR-0041); `PcurveFit`, `LoopNotClosed` and the builder's `ToleranceAboveCeiling` on the read route become widenings there, and the tolerance argument is the threshold above which an entity is flagged. The one measurement missing is loop closure where the widening misses it: AD's flipped `ORIENTED_EDGE` read with 0 widened against a 201 mm closure, so that item first finds why `widen_loop_closure` left it. Of AD's two seeded defects only that one reads; the plane given its neighbour's cylinder is refused `Unsupported` by both readers and stays a refusal until parts 1 and 2 (finding 6). The two immutable tests change under ADR-0045 with the user's `tests-changed-approved` label (ADR-0011): `crates/rumi-step/tests/gap.rs` (`gap_fixture_is_refused_and_occt_reads_it`, `gap_refusal_needs_the_moved_distance`) and `corpus.rs`'s `off_surface_edges_widen_within_the_uncertainty`. E3-06 amendment [SPEC] (Core; the user approves it on its issue, ADR-0012): the gap rule, from refusal to report. The alarm (the user's pre-mortem, 2026-11-13: a dirty file with no OCCT record must not mesh wrong in silence): `rumi-mesh-surf`, which depends on `rumi-brep` and on `rumi-step` only in dev, refuses a face whose largest edge or vertex tolerance exceeds the caller's `Params.chord`; the `Error::Failed` detail names the entity, its gap and the chord it would need, or `read_healed` (finding 11: at the default chord the gate refuses 7 of the 30 files part 3 matches, 3 of them matched today). Its test passes an explicit chord ten times above and ten times below the fixture's gap: `gap.step`'s 0.01 mm equals `MESH_CHORD`, so the default would decide by round-off (finding 10); the plan states `gap.step`'s outcome at the default chord, and `healed_gap_fixture_meshes_watertight` (`crates/rumi-mesh-surf/tests/heal.rs`) is unchanged. The scoreboard prints each file's largest widening and the count over `MESH_CHORD` beside the rate, and the healed column retires (`read` reads those six). No tool reaches `rumi_step::read` today (`rumi-step` is a dev-dependency only, of `rumi-mesh-surf` and `rumi-mesh-tet`: finding 8), so showing the report in `rumi-cli` or an MCP tool belongs to the row that exposes the in-house import. Independent of AB (plan [#1772]): no file in `rumi-mesh-tet` or `rumi-validate`'s Delaunay check; `rumi-core::tolerance` is on AB's Files, so a constant AE needs is a CR; independent of AF (a spike, no production file). Existing issues for its planner: [#1356] (`HealReport::widened` on the STEP path), [#1804] (loop closure panics in debug instead of an error: it becomes a widening), [#1891] (`solid()`'s ceiling plumbing); the Deferred rows that waited on AC's count ([#875], [#884], [#955], [#988]) wait on this row's six files. Sized about six items (the baseline count; ADR-0045 with the amendment; the read path with the loop-closure widening; the two tests with the label and the scoreboard columns; the chord gate; the flipped-bound gate test and the end-of-row run), the four-times budget 24

### AF

Seam-free mesh spike (ADR-0042's question 3; `/roadmap` 2026-11-13, the user, interactive: the user's `question3` on AD's Verdict, so parts 1 and 2 wait for it; it raises no outcome's rate, since AE meets R5's bar: review 2026-11-13 finding 1, the row kept on the user's verdict). A spike as AD was (workflow.md, Plans): no production code, no test or `rumi-core::tolerance` constant changed; the prototype edits to `rumi-mesh-surf`, `rumi-brep` and `rumi-nurbs` are patches applied by the plan folder's `run.sh` to a `git archive` copy of a pinned base, as AD's `q1.patch` and `cases.patch` are, and their numbers go in ADR-0042's Verdict (a question 3 section). Question 3: in the copy, `rumi-mesh-surf` cuts a full-turn analytic face on its sampled boundary with no seam edge in the B-rep (the reader's synthesised seam dropped: `synthesise_seam`, `synthesise_closed_seam` and `closed_seam_trims` in `topology.rs`; `TrimKind::Seam` in `face.rs`), on `sphere.step`, `boss.step`'s cylinder and tori and the Cooke's 9 full-turn cylinder and cone faces (AD's Verdict names them); per face, watertightness by `rumi-validate` and the area and node count beside today's mesher's on the same face. The count rule is written in the plan before the run (finding 5): on each named file the faces equal OCCT's, and rumi's edges plus one per closed direction of each full-turn face equal OCCT's (degenerate edges left out, as the scoreboard does); a mismatch is a finding, not something the probe reconciles. `triplet`'s mass residual needs no patch (finding 3): since [#1778] (3f5e20b) a circle or ellipse edge on a plane has its exact rational quadratic pcurve, so ADR-0042's "no longer cubic fits" is what the reader does today, and the Verdict quotes today's residual from the table `crates/rumi-step/tests/fixtures.rs` prints. Parts 1 and 2's narrowed form is AD's caveats 2 and 7, already in the Verdict, so no survey item (finding 2). Independent of AE and AB: it edits only its plan folder and ADR-0042. Not this row's: building parts 1 and 2 ("Analytic surfaces"), any edit under `crates/`. Sized about four items (the cut on `sphere.step` and `boss.step`, the count rule, the Cooke run, the Verdict with the escalation), the four-times budget 16

### AG

Analytic surfaces 1: split 2026-11-17 from `Analytic-surfaces` into AG, AH and AI (the pick's Change log bullet); the text below was the one row's. AG builds part 1 alone: `rumi-nurbs` gains the plane, cylinder, cone, sphere and torus in their own parameters (angle in radians, unbounded in a periodic direction; closed-form evaluation and inversion; poles and apex as known rows, not found by sampling), beside today's rational patches in `analytic.rs` (Piegl and Tiller A7.1, A8.1), which are its `closed-form` oracle; `rumi-step`'s `geometry.rs` reads `PLANE`, `CYLINDRICAL_SURFACE`, `CONICAL_SURFACE`, `SPHERICAL_SURFACE` and `TOROIDAL_SURFACE` to them and `pcurve.rs` inverts on them closed-form, today's fitted trims kept (part 2 is AH's); `mass.rs`, `query.rs`, `PcurveOnEdge` and `face.rs` read the new surfaces where they read a surface. Core: `CONVENTIONS.md`'s parameter-domain clause ("the knot range") gains the analytic case; spec E1-06 amended; ADR-0042's part 1 rewritten to what was built, the ADR `proposed` until AI. Files for independence of plan [#1772] (the Order paragraph, 2026-11-17): AB's are `rumi-mesh-tet`, `rumi-validate`'s Delaunay check and README, spec E4-08, `rumi-core/src/tolerance.rs`, ADR-0043 and 0044; AG's are `rumi-nurbs`, `rumi-brep`, `rumi-step`, `rumi-validate`'s `brep/tolerance.rs`, `rumi-mesh-surf`'s `face.rs`, spec E1-06, `CONVENTIONS.md` and ADR-0042 (both append `11-quirks.md`). Existing issue candidates: [#1790] (`query.rs`'s containment polygon), [#800] (`rumi-nurbs`'s evaluation budget). Scope as first written, over the cap: Analytic surfaces 1 (ADR-0042 part 1): the plane, cylinder, cone, sphere and torus in their own parameters in `rumi-nurbs` (closed-form inversion, poles and apex as known rows); `rumi-step` reads analytic faces to them, the fitted trims kept; `CONVENTIONS.md` and spec E1-06 amended. Raises no outcome's rate.

The one row as written 2026-11-13: ADR-0042 parts 1 and 2, after AF and on its go (the user's verdict, 2026-11-13). It raises no outcome's rate, since AE meets R5's bar (review 2026-11-13 finding 1); what it buys is the reader without the case rules of rows Y to AA, each of which ran about four times its planned items (ADR-0042, Context). `rumi-nurbs` gains the plane, cylinder, cone, sphere and torus in their own parameters (closed-form inversion, poles as known rows), `rumi-brep` trims on them carry no fitted curve (the period fixed once per loop by continuity, the integer closure test), `rumi-step` reads analytic faces to them and removes the case rules AD showed fall away, keeping the pole-row trims (AD's caveat 2); the seam edge is dropped only if AF said so. AD's surface-swap defect (a plane given its neighbour's cylinder), refused `Unsupported` today, reads once the cylinder is a supported surface and must then be flagged (ADR-0042's kill clause for part 3; finding 6). Core: specs E1-06, E3-06 and E4-05 amended, `CONVENTIONS.md`'s parameter-domain clause gains the analytic case, ADR-0042 accepted at M1's verdict with its Decision rewritten to what was built; `mass.rs`, `query.rs`, `rumi-validate`'s `PcurveOnEdge` and `rumi-mesh-surf`'s `face.rs` read the new trims. A public API change (Risks, API churn): phos-core at `3c62fc4` (2026-11-13) names no rumi geometry crate, so no paired PR today. Likely several plans: `/roadmap next` re-scopes it from AF's Verdict and may make it a group. Existing issue: [#1933] (pole membership, moot once built)

### AH

Analytic surfaces 2, part 2 of ADR-0042, after AG. A trim on an analytic surface carries no fitted curve: its `(u, v)` at an edge parameter is the closed-form inversion plus a whole number of periods fixed once per loop by continuity, and a loop closes when its periods sum to zero or one turn (the integer test; AD's Verdict: every loop of 34 files closed to -1, 0 or +1). What stays is the pole-row trim for the apex cone and case A (AD's caveat 2: the turn count is not well defined at a pole) and the period cut's anchor (`u0`; PR [#2071]); what goes is detecting them by sampling, and the case rules AD's Verdict lets go (torus fillet, apex cone, case A, case B at the declared uncertainty; the seamless cylinder and torus rules are AI's). Trims on a NURBS surface keep inversion and fit. The seam edge stays in this row (AF's kill option "parts 1 and 2 with seams"): AI drops it. Watch Cooke solid 3: part 2's exact trims raised its mass residual 1.961e-4 to 3.562e-4 under its 1e-2 bound in AF (CR [#2125]: the rim pcurve read as an iso-v line instead of today's cubic fit, not the cut), the open reading of ADR-0042's mass kill clause. AD's surface-swap defect (a plane given its neighbour's cylinder; plan [#1994]'s `seed.py`), refused `Unsupported` today, reads once the cylinder is a supported surface and must be flagged (review 2026-11-13 finding 6). Core: specs E3-06 and E4-05 amended (E3-06's Degenerate cases name what stays and what went); ADR-0042's part 2 rewritten to what was built. `mass.rs`, `query.rs`, `PcurveOnEdge` and `face.rs` read a trim's `Curve2D` (ADR-0042, Consequences). Existing issue: [#1933] (pole membership `COINCIDENT` in `topology.rs` and `pcurve.rs`: moot once poles are known rows). Candidates, by their Deferred conditions: [#885], [#886] (`pcurve.rs`), [#1734], [#1745], [#1975], [#2092], [#2150] (`topology.rs`), [#1804] (the loop-closure debug panic). Scope as first written, over the cap: Analytic surfaces 2 (ADR-0042 part 2): a trim on an analytic surface carries no fitted curve (closed-form inversion plus a period fixed once per loop by continuity, the integer closure test; pole-row trims kept, AD's caveat 2); the case rules of rows Y to AA out of `topology.rs`; specs E3-06 and E4-05 amended. [#1933] Added 2026-11-19 from AG's learning (PR [#2188]): AG took 37 items against 16, most of them the fitted trims (a strict analytic box check, the fit at 65 samples, a uv spade on triplet face 5), which AH removes, so the four-times clause of its kill row stands; AG's scoreboard fell to 31 of 32 twice when Newton started on a pole row (the user's `continue` on [#2216] and [#2223]), and two sites still start from a plain grid guess ([#2226], `invert_point` and `crossing` in `pcurve.rs`), AH's to close; [#2211] (the 65-sample check's 22-50% on the corpus and mesh-surf fixtures) is measured again once an analytic trim carries no fit, and [#2201] (E3-06's rows name `Surface::cone` and `Surface::torus`) goes with AH's E3-06 amendment. Files for independence of plan [#1772]: AH's are `rumi-step` (`topology.rs`, `pcurve.rs`, its tests), `rumi-brep` (`mass.rs`, `query.rs`), `rumi-validate`'s `brep/tolerance.rs`, `rumi-mesh-surf`'s `face.rs`, specs E3-06 and E4-05 and ADR-0042; AB's are in `### AG`; both append `11-quirks.md`.

### AI

Seam-free faces: ADR-0042's question 3 in production, after AH, on the user's `go` (2026-11-16, asked on plan [#2063]'s escalation with Cooke solid 3's mass reading and `triplet`'s unrun column named). AF showed on a scratch copy (plan [#2063]: `seam.patch`, `cut.patch`, `mass.patch`) that the 13 full-turn faces of `sphere.step`, `boss.step` and the Cooke mesh with no seam edge, watertight under `Check::SURFACE`, within the bounds, equal to today's mesher on the Cooke; `boss.step`, refused today ([#2064], `TooSmall` on its first torus face), meshes; `mass` holds each solid within its bound with a cut term. AI makes it the tree: `rumi-step` reads a full-turn face with no seam edge (the seamless cylinder and torus rules and `closed_seam_trims` out of `topology.rs`: [#1973], [#1648]), `rumi-mesh-surf` cuts a full-turn face on its sampled boundary (a straight `(u, v)` segment between the two held-back loops, its interior points from the edge sampler; the spike's `triangulate` takes exactly two loops going opposite ways), `rumi_brep::mass` integrates the cut. Owed by AF's "what stays unrun", each a scripted fixture or a typed refusal: a hole across the cut ([#1733]'s case), a face with a single turning loop or two turning the same way (`mass` returns `Failed`), a torus closed in both directions, `query.rs` on a seam-free face, `triplet` seam-free (question 2: today's residual is at round-off), the NIST tier, the `(u, v)` scaling of spec E4-05 step 4 ([#1178]: the cut ran in raw radians against mm with no sliver on 13 faces). The count rule (faces equal OCCT's; edges plus one per closed direction of each full-turn face equal OCCT's) held on all but Cooke solid 3, the known +1 ([#2066]). Existing issues: [#2064]; [#2080] (`without_seams` mixes two rims when a bound starts mid-rim) and [#2081] (the whole-period jump test is exact where the mesher's hold-back allows 1e-6: case logic), both hardening on the spike's patch and so on the production cut; [#2082] (the patch's `uses` map built twice: moot once the production cut replaces the patch, closed then with the PR). Core: spec E4-05 amended; ADR-0042 accepted at the row's end. Scope as first written, over the cap: Seam-free faces (ADR-0042 question 3, the user's go 2026-11-16): `rumi-step` reads a full-turn face with no seam edge, `rumi-mesh-surf` cuts it on its sampled boundary (AF's `cut.patch` as production code), `mass` integrates the cut; `boss.step` meshes ([#2064]); the seam rules out of `topology.rs`. [#2080], [#2081]

### AJ

Release gate (`/roadmap next` 2026-11-19, headless on MacMini1; the weighing is the Change log's). [#2264], from plan [#1772]'s review M2 round 3 (code-reviewer finding 1's follow-up): `scripts/check.sh` builds only `rumi-validate` in release (`cargo test --release -p rumi-validate --test brep_hook`), so a release-only compile error in a crate no workspace crate depends on passes the gate; it did at 7887f06 ([#2250]'s `debug_assert!` on a `cfg(debug_assertions)` snapshot, CR [#2263], fixed by [#2265] with one `#[cfg]`). A verified bug that fails open (a gate that passes when it should refuse: Weighing, rule 1), so it goes ahead of AH. The fix the issue proposes: `cargo check --release --workspace --all-targets` in the full gate only (`--fast` promises seconds and the full gate runs before every push: review 2026-11-19 finding 3); the planner may choose `cargo build --release` where the gate already builds in release (the scoreboard and `rumi` run `--release`: Facts). The oracle is the real defect (finding 2): a `git worktree` at 7887f06 fails the new line and 0dac0b6 ([#2265]) passes it, both recorded in the PR with the full gate's wall time before and after (finding 4; not Facts, the file is over its size cap); a scratch crate cannot run the full gate (`cargo test -p rumi-validate`, `cargo deny`, `test-scripts.sh` itself), so a script test only where one gate step runs alone. Core: `scripts/` (the user approves the plan; a CR is not needed beyond that, workflow.md). Independent of plan [#1772] (its Files in `### AG`): no shared file, no Core path in common; once on `main`, [#1772]'s catch-up runs the new check, which [#2265] already satisfies. Candidates in the same Core area, the planner's to absorb or leave by their Deferred conditions: [#1078] (`setup.sh` and pyvista), [#362] (`lint-predicates.sh`). Not this row's: CI (`ci.yml` stays `workflow_dispatch`; [#79], [#81], [#87]), the `check-immutable` lexer gaps (OQ-12).

### Frozen-boundary-spike

Frozen-boundary spike (the user on [#2230], item 3, 2026-11-18, applied by `/roadmap next` 2026-11-19, headless on MacMini1). Kill row AB / R6 fired on CR [#2229]: plan [#1772]'s planar-walls study (`agent_docs/knowledge/14-refinement-planar-walls-study.md`, [#2217] to [#2220]) found no wall rule that ends boundary-splitting `refine` ([#1774]'s `split`) on `rumi-mesh-surf`'s current surface: the exact hex prism ends `NodeCap` 2001 (cap 2000) under every candidate, `triplet_barrel` passes Gmsh's 8672 nodes and is still growing at 900 s, Cooke Lens 1 ends `NodeCap` 5329 (cap 5328) on a cascade of 4533 subsegment splits, a property of its surface mesh (1586 single-triangle patches with angles from 4.89° to 163.6°). The user's answer: Gmsh stays for the triplet and Cooke solids, [#1789] records the finding and O3 stays ignored ([#2233]), [#2222] and E4-15 ([#1878]) stay in the Backlog, ADR-0005 stays `proposed` (the verdict is not its), and next, through `/roadmap`, a scratch spike on a frozen boundary with a quality surface mesh: Gmsh 2D surfaces as input, on the hex prism, `triplet_barrel`, Cooke Lens 1 and one triplet lens, with its kill criterion and an item cap fixed before the run. The spike's question: with the boundary frozen (AB's first shape, `### AB`: only interior points inserted, a circumcentre whose cavity would reach a boundary facet refused and its tet into the exception) and the surface mesh Gmsh's rather than `rumi-mesh-surf`'s, does `refine` end under the cap (4 times Gmsh's node count on the solid) with the exception at most 5% of the tets and `rumi-validate` green (go, AB's thresholds, written before the run: review 2026-11-19 finding 9; a 900 s kill is that input's no-go, finding 10)? A frozen boundary floors the exception (plan [#1772]'s Baseline: a tet on a boundary triangle of radius-edge r is at least r), so the first item is that column on Gmsh's `generate(2)` surfaces of the four inputs, and beside it on `rumi-mesh-surf`'s mesh with spade's `with_angle_limit` set by a one-line patch (`crates/rumi-mesh-surf/src/refine.rs`; the angle is in uv, [#1178]'s caveat; findings 11 and 12); the driver runs only on inputs under 5%. The record is the Verdict comment on [#2233] and a "Frozen boundary" section appended to doc 14 (finding 7: no new knowledge doc). A go makes a frozen-boundary `refine` on a quality surface mesh `Volume-mesher`'s input (and asks what supplies that surface mesh in production: `rumi-mesh-surf` with a minimum angle, E4-05, or Gmsh's 2D mesher through the subprocess boundary); a no-go puts ADR-0005's tet half to the user. As AD and AF: patches applied by the plan folder's `run.sh` to a `git archive` copy of a pinned base at or after plan [#1772]'s merge; no production code, no test or `rumi-core::tolerance` constant changed. Not this row's: [#2222]'s `locate` hang (on the split path, which the driver turns off; the user's item 2 keeps it in the Backlog), the sin/cos prism, the other nine O3 solids (four inputs, the user's list). After AB: it reads `refine` as plan [#1772] leaves it (so not independent of that plan while it is open). Sized about five items (the driver and the Gmsh surface input, the hex prism, the barrel and Lens 1, the triplet lens, the Verdict with the escalation); the cap is 12 items, the user's ask, in the kill row.

### Volume-mesher

R6: E4-09–E4-12; after AB, whose refined meshes its sliver pass reads, and X, whose corpus E4-11's scoreboard runs on (E4-08 and E4-02's Delaunay check moved to AB on 2026-11-06; E1-08 moved to X on 2026-10-29; E4-07 moved to W on 2026-10-29; E2-06's `insphere` and E4-06 to V on 2026-10-27, Change log; E4-02's Delaunay checker, from F with E2-06 (review 2026-10-06: v1 calls neither), enters `rumi-validate` on AB from V's test helper); its Gmsh comparison (R6's `reference`) reads `mesh_step`'s meshes by quality and volume, never tet sets ([#1290]); cross-solid conformity at the assembly's interfaces (W recovers one solid at a time and reports its Steiner points with coordinates and tag; the Gmsh path gets it from `fragment`, Facts; review 2026-10-29 finding 10); Gmsh stays as fallback

[#1096]: https://github.com/ELEOptics/rumi/pull/1096
[#1217]: https://github.com/ELEOptics/rumi/pull/1217
[#1237]: https://github.com/ELEOptics/rumi/pull/1237
[#1323]: https://github.com/ELEOptics/rumi/pull/1323
[#1465]: https://github.com/ELEOptics/rumi/pull/1465
[#1769]: https://github.com/ELEOptics/rumi/pull/1769
[#1924]: https://github.com/ELEOptics/rumi/pull/1924
[#2003]: https://github.com/ELEOptics/rumi/pull/2003
[#461]: https://github.com/ELEOptics/rumi/pull/461
[#496]: https://github.com/ELEOptics/rumi/pull/496
[#665]: https://github.com/ELEOptics/rumi/pull/665
[#737]: https://github.com/ELEOptics/rumi/pull/737
[#850]: https://github.com/ELEOptics/rumi/pull/850
[#2062]: https://github.com/ELEOptics/rumi/pull/2062
[#2071]: https://github.com/ELEOptics/rumi/pull/2071

[#4]: https://github.com/ELEOptics/rumi/issues/4
[#25]: https://github.com/ELEOptics/rumi/issues/25
[#44]: https://github.com/ELEOptics/rumi/issues/44
[#60]: https://github.com/ELEOptics/rumi/issues/60
[#61]: https://github.com/ELEOptics/rumi/issues/61
[#79]: https://github.com/ELEOptics/rumi/issues/79
[#81]: https://github.com/ELEOptics/rumi/issues/81
[#87]: https://github.com/ELEOptics/rumi/issues/87
[#94]: https://github.com/ELEOptics/rumi/issues/94
[#104]: https://github.com/ELEOptics/rumi/issues/104
[#133]: https://github.com/ELEOptics/rumi/issues/133
[#134]: https://github.com/ELEOptics/rumi/issues/134
[#186]: https://github.com/ELEOptics/rumi/issues/186
[#226]: https://github.com/ELEOptics/rumi/issues/226
[#251]: https://github.com/ELEOptics/rumi/issues/251
[#252]: https://github.com/ELEOptics/rumi/issues/252
[#287]: https://github.com/ELEOptics/rumi/issues/287
[#302]: https://github.com/ELEOptics/rumi/issues/302
[#324]: https://github.com/ELEOptics/rumi/issues/324
[#335]: https://github.com/ELEOptics/rumi/issues/335
[#336]: https://github.com/ELEOptics/rumi/issues/336
[#337]: https://github.com/ELEOptics/rumi/issues/337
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
[#453]: https://github.com/ELEOptics/rumi/issues/453
[#466]: https://github.com/ELEOptics/rumi/issues/466
[#472]: https://github.com/ELEOptics/rumi/issues/472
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
[#684]: https://github.com/ELEOptics/rumi/issues/684
[#695]: https://github.com/ELEOptics/rumi/issues/695
[#696]: https://github.com/ELEOptics/rumi/issues/696
[#711]: https://github.com/ELEOptics/rumi/issues/711
[#729]: https://github.com/ELEOptics/rumi/issues/729
[#740]: https://github.com/ELEOptics/rumi/issues/740
[#774]: https://github.com/ELEOptics/rumi/issues/774
[#786]: https://github.com/ELEOptics/rumi/issues/786
[#800]: https://github.com/ELEOptics/rumi/issues/800
[#834]: https://github.com/ELEOptics/rumi/issues/834
[#858]: https://github.com/ELEOptics/rumi/issues/858
[#859]: https://github.com/ELEOptics/rumi/issues/859
[#866]: https://github.com/ELEOptics/rumi/issues/866
[#867]: https://github.com/ELEOptics/rumi/issues/867
[#875]: https://github.com/ELEOptics/rumi/issues/875
[#883]: https://github.com/ELEOptics/rumi/issues/883
[#884]: https://github.com/ELEOptics/rumi/issues/884
[#885]: https://github.com/ELEOptics/rumi/issues/885
[#886]: https://github.com/ELEOptics/rumi/issues/886
[#910]: https://github.com/ELEOptics/rumi/issues/910
[#920]: https://github.com/ELEOptics/rumi/issues/920
[#933]: https://github.com/ELEOptics/rumi/issues/933
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#965]: https://github.com/ELEOptics/rumi/issues/965
[#980]: https://github.com/ELEOptics/rumi/issues/980
[#987]: https://github.com/ELEOptics/rumi/issues/987
[#988]: https://github.com/ELEOptics/rumi/issues/988
[#1003]: https://github.com/ELEOptics/rumi/issues/1003
[#1006]: https://github.com/ELEOptics/rumi/issues/1006
[#1007]: https://github.com/ELEOptics/rumi/issues/1007
[#1016]: https://github.com/ELEOptics/rumi/issues/1016
[#1027]: https://github.com/ELEOptics/rumi/issues/1027
[#1036]: https://github.com/ELEOptics/rumi/issues/1036
[#1040]: https://github.com/ELEOptics/rumi/issues/1040
[#1058]: https://github.com/ELEOptics/rumi/issues/1058
[#1060]: https://github.com/ELEOptics/rumi/issues/1060
[#1063]: https://github.com/ELEOptics/rumi/issues/1063
[#1066]: https://github.com/ELEOptics/rumi/issues/1066
[#1069]: https://github.com/ELEOptics/rumi/issues/1069
[#1075]: https://github.com/ELEOptics/rumi/issues/1075
[#1077]: https://github.com/ELEOptics/rumi/issues/1077
[#1078]: https://github.com/ELEOptics/rumi/issues/1078
[#1102]: https://github.com/ELEOptics/rumi/issues/1102
[#1122]: https://github.com/ELEOptics/rumi/issues/1122
[#1127]: https://github.com/ELEOptics/rumi/issues/1127
[#1133]: https://github.com/ELEOptics/rumi/issues/1133
[#1154]: https://github.com/ELEOptics/rumi/issues/1154
[#1177]: https://github.com/ELEOptics/rumi/issues/1177
[#1178]: https://github.com/ELEOptics/rumi/issues/1178
[#1182]: https://github.com/ELEOptics/rumi/issues/1182
[#1187]: https://github.com/ELEOptics/rumi/issues/1187
[#1195]: https://github.com/ELEOptics/rumi/issues/1195
[#1196]: https://github.com/ELEOptics/rumi/issues/1196
[#1203]: https://github.com/ELEOptics/rumi/issues/1203
[#1208]: https://github.com/ELEOptics/rumi/issues/1208
[#1220]: https://github.com/ELEOptics/rumi/issues/1220
[#1221]: https://github.com/ELEOptics/rumi/issues/1221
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
[#1340]: https://github.com/ELEOptics/rumi/issues/1340
[#1341]: https://github.com/ELEOptics/rumi/issues/1341
[#1351]: https://github.com/ELEOptics/rumi/issues/1351
[#1353]: https://github.com/ELEOptics/rumi/issues/1353
[#1354]: https://github.com/ELEOptics/rumi/issues/1354
[#1355]: https://github.com/ELEOptics/rumi/issues/1355
[#1356]: https://github.com/ELEOptics/rumi/issues/1356
[#1357]: https://github.com/ELEOptics/rumi/issues/1357
[#1363]: https://github.com/ELEOptics/rumi/issues/1363
[#1366]: https://github.com/ELEOptics/rumi/issues/1366
[#1390]: https://github.com/ELEOptics/rumi/issues/1390
[#1443]: https://github.com/ELEOptics/rumi/issues/1443
[#1449]: https://github.com/ELEOptics/rumi/issues/1449
[#1481]: https://github.com/ELEOptics/rumi/issues/1481
[#1482]: https://github.com/ELEOptics/rumi/issues/1482
[#1493]: https://github.com/ELEOptics/rumi/issues/1493
[#1501]: https://github.com/ELEOptics/rumi/issues/1501
[#1503]: https://github.com/ELEOptics/rumi/issues/1503
[#1520]: https://github.com/ELEOptics/rumi/issues/1520
[#1531]: https://github.com/ELEOptics/rumi/issues/1531
[#1537]: https://github.com/ELEOptics/rumi/issues/1537
[#1561]: https://github.com/ELEOptics/rumi/issues/1561
[#1562]: https://github.com/ELEOptics/rumi/issues/1562
[#1565]: https://github.com/ELEOptics/rumi/issues/1565
[#1566]: https://github.com/ELEOptics/rumi/issues/1566
[#1567]: https://github.com/ELEOptics/rumi/issues/1567
[#1569]: https://github.com/ELEOptics/rumi/issues/1569
[#1589]: https://github.com/ELEOptics/rumi/issues/1589
[#1598]: https://github.com/ELEOptics/rumi/issues/1598
[#1615]: https://github.com/ELEOptics/rumi/issues/1615
[#1616]: https://github.com/ELEOptics/rumi/issues/1616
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
[#1766]: https://github.com/ELEOptics/rumi/issues/1766
[#1770]: https://github.com/ELEOptics/rumi/issues/1770
[#1772]: https://github.com/ELEOptics/rumi/issues/1772
[#1774]: https://github.com/ELEOptics/rumi/issues/1774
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
[#1877]: https://github.com/ELEOptics/rumi/issues/1877
[#1878]: https://github.com/ELEOptics/rumi/issues/1878
[#1879]: https://github.com/ELEOptics/rumi/issues/1879
[#1883]: https://github.com/ELEOptics/rumi/issues/1883
[#1891]: https://github.com/ELEOptics/rumi/issues/1891
[#1900]: https://github.com/ELEOptics/rumi/issues/1900
[#1901]: https://github.com/ELEOptics/rumi/issues/1901
[#1908]: https://github.com/ELEOptics/rumi/issues/1908
[#1912]: https://github.com/ELEOptics/rumi/issues/1912
[#1914]: https://github.com/ELEOptics/rumi/issues/1914
[#1933]: https://github.com/ELEOptics/rumi/issues/1933
[#1945]: https://github.com/ELEOptics/rumi/issues/1945
[#1947]: https://github.com/ELEOptics/rumi/issues/1947
[#1948]: https://github.com/ELEOptics/rumi/issues/1948
[#1952]: https://github.com/ELEOptics/rumi/issues/1952
[#1955]: https://github.com/ELEOptics/rumi/issues/1955
[#1973]: https://github.com/ELEOptics/rumi/issues/1973
[#1974]: https://github.com/ELEOptics/rumi/issues/1974
[#1975]: https://github.com/ELEOptics/rumi/issues/1975
[#1994]: https://github.com/ELEOptics/rumi/issues/1994
[#2031]: https://github.com/ELEOptics/rumi/issues/2031
[#2051]: https://github.com/ELEOptics/rumi/issues/2051
[#2063]: https://github.com/ELEOptics/rumi/issues/2063
[#2064]: https://github.com/ELEOptics/rumi/issues/2064
[#2066]: https://github.com/ELEOptics/rumi/issues/2066
[#2080]: https://github.com/ELEOptics/rumi/issues/2080
[#2081]: https://github.com/ELEOptics/rumi/issues/2081
[#2082]: https://github.com/ELEOptics/rumi/issues/2082
[#2088]: https://github.com/ELEOptics/rumi/issues/2088
[#2092]: https://github.com/ELEOptics/rumi/issues/2092
[#2125]: https://github.com/ELEOptics/rumi/issues/2125
[#2150]: https://github.com/ELEOptics/rumi/issues/2150
[#2157]: https://github.com/ELEOptics/rumi/issues/2157
[#2162]: https://github.com/ELEOptics/rumi/issues/2162
[#2188]: https://github.com/ELEOptics/rumi/issues/2188
[#2201]: https://github.com/ELEOptics/rumi/issues/2201
[#2211]: https://github.com/ELEOptics/rumi/issues/2211
[#2216]: https://github.com/ELEOptics/rumi/issues/2216
[#2217]: https://github.com/ELEOptics/rumi/issues/2217
[#2219]: https://github.com/ELEOptics/rumi/issues/2219
[#2220]: https://github.com/ELEOptics/rumi/issues/2220
[#2222]: https://github.com/ELEOptics/rumi/issues/2222
[#2223]: https://github.com/ELEOptics/rumi/issues/2223
[#2226]: https://github.com/ELEOptics/rumi/issues/2226
[#2229]: https://github.com/ELEOptics/rumi/issues/2229
[#2230]: https://github.com/ELEOptics/rumi/issues/2230
[#2233]: https://github.com/ELEOptics/rumi/issues/2233
[#2234]: https://github.com/ELEOptics/rumi/issues/2234
[#2241]: https://github.com/ELEOptics/rumi/issues/2241
[#2242]: https://github.com/ELEOptics/rumi/issues/2242
[#2249]: https://github.com/ELEOptics/rumi/issues/2249
[#2250]: https://github.com/ELEOptics/rumi/issues/2250
[#2263]: https://github.com/ELEOptics/rumi/issues/2263
[#2264]: https://github.com/ELEOptics/rumi/issues/2264
[#2265]: https://github.com/ELEOptics/rumi/issues/2265
[#2277]: https://github.com/ELEOptics/rumi/issues/2277
