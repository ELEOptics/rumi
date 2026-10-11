# Plan #381: CAD healing spike

Status: done 2026-10-11
Branch: `plan/381-cad-healing-spike` PR: #388 Depends on: plan #336 Roadmap: `agent_docs/roadmap.md`, row H

## Problem

The Onshape lens assembly (`fixtures/step/Cooke Triplet Barrel Demo.step`, E1-07) does not mesh or bond on the
Gmsh path, and the re-export (commit a541054) did not fix it. The user expects real exports to look like this one,
so rather than wait for a clean file, rumi has to learn which healing methods fix which defects (the user replaced
the `wait` on #380, roadmap Change log 2026-10-11). This spike answers that with probes and papers, no production
code, and ends in a `proposed` ADR picking the v1 approach that "CAD healing prototype" builds.

## Outcomes

A probe "passes" for a lens when, after the method and the existing `occ.fragment` of the solids probed: the lens
and the barrel are each still one volume, at least one surface is shared by the lens and the barrel (the owners
probe on #132), and `gmsh.model.mesh.generate(3)` at `Mesh.MeshSizeMax` = 1 mm completes. The interference probes
(O1) run on Barrel, Lens 1 and Lens 3 only: Lens 2 fails `generate(3)` with every setting tried (`11-quirks.md`,
#340 entry), so it would fail them regardless. `Image Plane` and the `Curve N` free curves are removed before
`fragment` in every probe.

Each probe runs as `tools/oracle-gmsh/.venv/bin/python3 -I probe.py "<copy of the STEP>"` on a copy outside the
tree (the file name has spaces; #108's `-I`). Import options (`Geometry.Tolerance`, `Geometry.OCCFix*`,
`Geometry.OCCAutoFix`) are set before `gmsh.merge`, or they set nothing. Its script and output go in the knowledge
doc in `<details>`. A re-run compares the pass or fail per lens and the shared-surface and volume counts, never tet
counts or entity tags, which drift between runs.

Oracle: the STEP is the R3 fixture; the pinned Gmsh 4.15.2 binary is the runner, never rumi code. Option and API
names come from Gmsh's reference manual (clean room: manuals, papers and binaries only, ADR-0002).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | Interference (Lens 1 and Lens 3 overlap the barrel wall) has a method that passes, or the probes that show none does | given `12-cad-healing.md`, when the orchestrator re-runs its interference probes (the `Geometry.ToleranceBoolean` sweep on `fragment`; `occ.cut` of each lens by the barrel, and of the barrel by each lens, then `fragment`, with `Geometry.OCCBooleanGlue` 0 and 1) on a copy of the STEP, then each prints the pass or fail per lens the doc records | `fixture` `Cooke Triplet Barrel Demo.step` (E1-07, a541054) through the pinned Gmsh 4.15.2 | manual re-run, M1 acceptance (spike: `workflow.md`, Work items) |
| O2 | Lens 2's unmeshable rim (`PLC Error` at curve 11 against surface 12) has a method that passes, or the probes that show none does | given the doc, when the orchestrator re-runs its Lens 2 rim probes (`Geometry.Tolerance` × `Geometry.OCCFix*` and `OCCAutoFix`; `occ.defeature` on the rim faces; a cut ring if `defeature` fails), then each prints the recorded result for Lens 2 meshed alone | same | manual re-run, M1 acceptance |
| O3 | Lens 2's missing contact (distance 0, no shared face) has a method that passes, or the probes that show none does | given the doc, when the orchestrator re-runs its Lens 2 contact probe (the contact located by `occ.getDistance`'s two points, then a finite-thickness glue solid overlapping both bodies there, fragmented with both), then it prints the recorded pass or fail | same | manual re-run, M1 acceptance |
| O4 | The methods that pass for O1–O3, applied together, mesh and bond Barrel and Lenses 1–3 in one `fragment`, or the probe shows which combination breaks | given the doc, when the orchestrator re-runs the combined probe, then it prints the recorded pass or fail per lens | same | manual re-run, M1 acceptance |
| O5 | The knowledge doc covers what was not probed: tied contact across non-matching faces with its cost to rumi (ADR-0019 rules out MPCs and keeps K SPD), and the other dirty-CAD classes (gaps, sliver faces, tiny edges, non-manifold shells), each method cited to a manual or paper and marked unprobed | given the doc, when the M2 reviewer checks each class and the tied-contact section, then each method cites a manual section or a paper listed in `07-references.md`, and none is marked probed | `paper` / `spec` the cited sources | M2 review |
| O6 | A `proposed` ADR picks the v1 approach: heal on the Gmsh path (the methods of O4) or a scripted triplet fixture now with healing as a later row; its Context cites the doc's probe results | given ADR-0022, when the director reads it at H's end, then it is `proposed`, names one approach, and each claim about a defect cites a probe in the doc | `user` the director's pick at H's end (pre-authorized by the user, 2026-10-11) | M2 review, and the full `scripts/check.sh` site build |

## Non-goals

- Production code, a healing step in `rumi-mesh-gmsh`, or `fixtures/step/triplet.py`: "CAD healing prototype" (next plan).
- Probing what the 2026-10-09 probe already tried (`11-quirks.md`, #340 entry: `OCCFix*` set after import,
  `occ.healShapes()`, `OCCSewFaces`, 2D algorithms 1, 2, 5, 6, 8, HXT, four sizes, curvature sizing): cited, not
  repeated. `OCCFix*` set before `merge` is new.
- Probing tied contact: on paper only (the user, 2026-10-11); building it supersedes an ADR-0019 consequence, the user's decision.
- Probing the other dirty-CAD classes: the file has none of them; marked unprobed.
- The run, `faces.json`, E1-07's agent half (#132), E0-05, phos-core reading the export: "Lens assembly run".
- Accepting ADR-0022: in "CAD healing prototype" either way (at its M1 verdict if it heals; at its start on H's probes if it builds the fixture).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #132 | related | E1-07's agent half moves with "Lens assembly run"; the spike cites its probes |
| #153, #368, #369, #370, #379 | related | `rumi-mesh-gmsh` and `target/tmp` nits: the spike changes no code; "CAD healing prototype" touches `rumi-mesh-gmsh` |
| #349, #350, #358, #362–#365, #324 | related | gate script edges: a spike plan changes no script; outranked by the next code row |

Every other open issue is unrelated (crates and scripts this plan does not touch).

## Constraints and assumptions

- Ground truth (`11-quirks.md` #340 entry; #132 comment of 2026-10-09 on a541054): five volumes; Lens 2 alone fails
  `PLC Error: A segment and a facet intersect` at (4.99933, −0.00012, 8.69646), curve 11 against surface 12; Lens 2's
  bbox r 6.526 mm, z 8.20–11.51 mm; Lens 1 r 12.43 mm and Lens 3 r 9.81 mm against the barrel's outer r 12.05 mm, so
  `fragment` splits Lens 1 and the barrel into two volumes each; Lens 2 is at distance 0 and shares no surface; the
  assembly's `generate(3)` fails on a seam edge (`Embedded edge node 672 ... seam edge of surface 79`).
- The pinned 4.15.2 Python API has `gmsh.model.occ.defeature` (checked with `hasattr` on `tools/oracle-gmsh/.venv`
  by the plan critic, 2026-10-11).
- Cutting the barrel by Lens 1 may sever it (Lens 1 reaches past the barrel's outside); item 2 records every solid's
  bbox first, and cutting the lens by the barrel is probed as well.
- Gmsh 4.15.2 is pinned in `tools/oracle-gmsh/requirements.txt`; probes need it (`tools/oracle-gmsh/README.md`).
- Probe scripts live in the doc, not in the tree: a `.py` under `tools/` is source to `check-tests-touched.sh`
  (`scripts/workflow.env`, `SRC_RE`) and `tools/oracle-*/` is Core.
- Timebox: one worker session per spike item. A probe that does not finish in it is recorded as "not run, why".

## Decisions

- ADR-0002 (clean room): manuals, papers, binaries only; never Gmsh or OCCT source.
- ADR-0019: no MPCs, K stays SPD; tied contact would supersede that consequence (the user's).
- ADR-0016: in-house solvers on faer (the cost of tied contact is weighed against it).
- Writes ADR-0022 (`proposed`), #387. It stays `proposed` through H (Non-goals).
- Core changes: `agent_docs/adr/` (the new ADR). None other.
- Spike items: no failing test first and no skipped acceptance tests (`workflow.md`, Work items: "The only TDD
  exemption"); M1's acceptance is the orchestrator's re-run of the doc's probes, M2's the review and the site build.

## Milestones

### M1: Probe the three defects ✅ done 2026-10-11 GitHub: `P381 M1: Probe the three defects`

Demo: `agent_docs/knowledge/12-cad-healing.md` has a defect table (defect, method, probe, pass or fail per lens) and
the combined probe, each probe's script and output folded; the orchestrator re-runs each probe and gets the
recorded pass or fail. Proves: O1, O2, O3, O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #382 | Spike: tolerance sweeps. Creates the doc ("Last verified", defect table, pass criterion, probe recipe with options set before `merge`) and its index row; sweeps `Geometry.Tolerance` × `Geometry.OCCFix*` and `OCCAutoFix` on Lens 2 alone (O2), and `Geometry.ToleranceBoolean` on the Barrel + Lens 1 + Lens 3 `fragment` (O1), values from the manual's defaults up to 0.2 mm (the Lens 1 gap scale) | one script with two grids because both are the cheapest probes, option-only, and share the import and the pass check; considered one script per defect, which repeats the import and the check | `agent_docs/knowledge/12-cad-healing.md`, `agent_docs/knowledge/README.md` | probe output in the doc (spike) | |
| #383 | Spike: interference. Records each solid's bbox; then for Lens 1 and Lens 3, `occ.cut` of the lens by the barrel (lens trimmed to the bore) and of the barrel by the lens, each then `fragment` with `Geometry.OCCBooleanGlue` 0 and 1; pass or fail per lens; the lens's surfaces before and after (a changed optical surface fails) | cut then fragment because it turns interference into a coincident seat face, the form `fragment` already bonds (plan #60); the lens-by-barrel direction first because it keeps the barrel one volume and its faces untouched; considered keeping the overlap volume as a glue region, which leaves a sliver solid per lens | `agent_docs/knowledge/12-cad-healing.md` | probe output in the doc (spike) | #382 |
| #384 | Spike: Lens 2. Rim: `occ.defeature` on the rim faces around curve 11 (manual section cited); only if it fails, `occ.cut` with a ring removing the rim band; Lens 2 meshed alone. Contact: `occ.getDistance`'s two points and the barrel entity they lie on; a finite-thickness glue solid overlapping both bodies there, fragmented with Lens 2 and the barrel | `occ.defeature` first because it is OCCT's maintained defeaturing through the binary, and the cut ring only as its fallback; the glue solid overlaps both because a ring of zero thickness at a line contact is a sliver; considered rebuilding Lens 2 from its surfaces (`classifySurfaces`/`createGeometry`), which drops the CAD faces the face tags need | `agent_docs/knowledge/12-cad-healing.md` | probe output in the doc (spike) | #383 |
| #385 | Spike: combined. The passing methods of #382–#384 applied together on Barrel and Lenses 1–3, one `fragment`, `generate(3)`; pass or fail per lens; where it breaks, which pair of methods | its own probe because each method passing alone does not show they compose (the defeature may remove Lens 2's contact line), and the prototype's M1 builds the combination; considered leaving it to the prototype, which would find an incompatibility only after the ADR is written | `agent_docs/knowledge/12-cad-healing.md` | probe output in the doc (spike) | #384 |
| #390 | Fix (CR #389): the `only Lens N` combined rows are orphan Lens 2 faces left by `remove(recursive=True)` after a `removeTool=False` cut, not a pocket; drop orphan surfaces before `mesh_ok()`, re-record, quirk appended | orphan surfaces dropped in `run` because the reviewer showed they alone fail the mesh; considered only rewording the bullet, which leaves rows that test nothing | `agent_docs/knowledge/12-cad-healing.md`, `agent_docs/knowledge/11-quirks.md` | probe output in the doc (spike) | |
| #391 | Doc: tolerance-sweep summary counts (`shared=0` in 58 of 70) match the recorded output | forced (review M1 r1 finding 2) | `agent_docs/knowledge/12-cad-healing.md` | probe output in the doc (spike) | |
| #392 | Doc: the Lens 2 face facts (rim bbox, 1e-4 mm curve, contact faces) printed by `probe3.py` or marked ad hoc | print from the probe because a re-run can then check them; considered marking all ad hoc, which leaves them unchecked | `agent_docs/knowledge/12-cad-healing.md` | probe output in the doc (spike) | |
| #393 | Doc: Lens 3 overlaps the barrel wall (mass loss), Lens 1 reaches past its outside; `getDistance` does not detect the overlap | forced (review M1 r1 finding 4) | `agent_docs/knowledge/12-cad-healing.md` | probe output in the doc (spike) | |
| #394 | Doc: rim face growth 0.006 mm2 or less | forced (review M1 r1 finding 5) | `agent_docs/knowledge/12-cad-healing.md` | probe output in the doc (spike) | |
| #395 | Doc: header cites #385; index row says what the doc covers | forced (review M1 r1 finding 6) | `agent_docs/knowledge/12-cad-healing.md`, `agent_docs/knowledge/README.md` | probe output in the doc (spike) | |
| #396 | Doc: dead code out of the probe scripts (`NAMES`, `changed_optical`, `glue()`'s `d`) | forced (review M1 r1 finding 7) | `agent_docs/knowledge/12-cad-healing.md` | probe output in the doc (spike) | |
| #397 | Doc: the #390 quirk says the orphans are not in the cut volume's `getBoundary`, yet `occ.copy` carries them | forced (review M1 r2 finding 1) | `agent_docs/knowledge/11-quirks.md` | ad hoc reproduction (spike) | |
| #398 | Doc: #390's orphan facts (barrel mass and faces, orphan tags, bore surface 43, the removal attempts) printed by `probe4.py` or marked ad hoc | print from the probe because a re-run can then check them, as #392; considered marking all ad hoc, which leaves them unchecked | `agent_docs/knowledge/12-cad-healing.md`, `agent_docs/knowledge/11-quirks.md` | probe output in the doc (spike) | #397 |
| #399 | Doc: the combined-probe bullet cites #385's Approach, not the risk table | forced (review M1 r2 finding 4) | `agent_docs/knowledge/12-cad-healing.md` | none (doc) | |
| #400 | Doc: remaining dead code out of the probe scripts (`tol_bool`, `bb0`, `itertools`, `r`, `d, hits`) | forced (review M1 r2 finding 5) | `agent_docs/knowledge/12-cad-healing.md` | probe output in the doc (spike) | |
| #401 | Plan: Change log records #390 as built | forced (review M1 r2 finding 3) | `agent_docs/plans/381-cad-healing-spike.md` | none (plan) | |
| #402 | Doc: the `only Lens 1/3` orphan counts name their glue setting (2 at glue 0, 3 at glue 1) | forced (review M1 r3 finding 1) | `agent_docs/knowledge/12-cad-healing.md`, `agent_docs/knowledge/11-quirks.md` | none (doc) | |
| #403 | Doc: `removeTool=True` and `Mesh.MeshOnlyVisible` recorded, ad hoc, among the orphan removal attempts | forced (review M1 r3 finding 2) | `agent_docs/knowledge/12-cad-healing.md` | none (doc) | #402 |
| #404 | Probe: `probe4.py` finds the bore instead of hardcoding tag 43; `run()` uses `orphans()` | one item for findings 3 and 4 because both change `probe4.py` and share its re-run; considered two items, which re-run the same probe twice | `agent_docs/knowledge/12-cad-healing.md` | probe output in the doc (spike) | #403 |

### M2: Paper and decision ✅ done 2026-10-11 GitHub: `P381 M2: Paper and decision`

Demo: the doc's tied-contact and taxonomy sections, every method cited; ADR-0022 `proposed`, on the developer site
under Decisions (`uvx zensical@0.0.67 serve`). Proves: O5, O6

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #386 | Paper: tied contact across non-matching faces (mortar or node-to-surface ties; what it costs rumi: an MPC or Lagrange form, an indefinite or penalised K against ADR-0019 and faer's Cholesky) and the taxonomy of gaps, sliver faces, tiny edges, non-manifold shells, each method cited and marked unprobed; new sources added to the references | papers and manuals only because the user put tied contact on paper and the file has none of the other classes; considered probing a synthetic sliver, which answers a question no row asks yet | `agent_docs/knowledge/12-cad-healing.md`, `agent_docs/knowledge/07-references.md` | M2 review (spike) | #385 |
| #387 | ADR-0022 `proposed`: the v1 approach, heal on the Gmsh path (O4's methods) or the scripted triplet fixture with healing as a later row; an `## Alternatives` section as ADR-0019 has, tied contact among them with its cost; knowledge docs cited as code spans (`agent_docs/knowledge/12-cad-healing.md`), not links, since links resolve from `dev_docs/adr/` and `--strict` fails a broken one; symlinked and in the nav, with ADR-0021's missing symlink and nav line in the same two files | forced (row H's output: a `proposed` ADR; `workflow.md`, Docs: each ADR a symlink under `dev_docs/adr/` with a nav line in `zensical.toml`) | `agent_docs/adr/0022-cad-healing-v1.md`, `dev_docs/adr/0022-cad-healing-v1.md` and `dev_docs/adr/0021-*.md` (symlinks), `zensical.toml` | full `scripts/check.sh` (site build `--strict`) | #386 |
| #408 | Fix (CR #406): the taxonomy says its sliver, tiny-edge and degenerated switches were set in `grid_lens2` on Lens 2 (1.2e-4 mm edge, curve 12) and fixed nothing; class methods stay unprobed | forced (CR #406, review M2 r1 finding 1) | `agent_docs/knowledge/12-cad-healing.md` | none (doc) | |
| #409 | Fix (CR #407): the doc header cites #386 and scopes "only documentation used" to the probes | forced (CR #407, review M2 r1 finding 2) | `agent_docs/knowledge/12-cad-healing.md` | none (doc) | |
| #410 | Doc: every tied-contact row (node-to-surface, dual mortar, penalty) is an MPC that supersedes ADR-0019's consequence | forced (review M2 r1 finding 3) | `agent_docs/knowledge/12-cad-healing.md` | none (doc) | |
| #411 | ADR-0022: the heal-now alternative does not cite orphan faces the combined rows lack | forced (review M2 r1 finding 4) | `agent_docs/adr/0022-cad-healing-v1.md` | full `scripts/check.sh` (site build) | |
| #412 | ADR-0022: the Lens 2 contact claim matches `grid_lens2` (12 settings share surfaces, none meshes) | forced (review M2 r1 finding 5) | `agent_docs/adr/0022-cad-healing-v1.md` | full `scripts/check.sh` (site build) | |
| #413 | Doc: the knowledge index row for `12-cad-healing.md` names tied contact and the taxonomy | forced (review M2 r1 finding 6) | `agent_docs/knowledge/README.md` | none (doc) | |
| #414 | ADR-0022: `ToleranceBoolean` passes from 1e-3 to 0.2 mm, the range swept | forced (review M2 r1 finding 7) | `agent_docs/adr/0022-cad-healing-v1.md` | full `scripts/check.sh` (site build) | |
| #415 | Doc: `removeAllDuplicates` out of the Gmsh manual reference entry | forced (review M2 r1 finding 8) | `agent_docs/knowledge/07-references.md` | none (doc) | |
| #416 | ADR-0022: `ToleranceBoolean` passes for every swept value from 1e-3 up, not "the range swept" | forced (review M2 r2 finding 1) | `agent_docs/adr/0022-cad-healing-v1.md` | none (doc) | |
| #417 | ADR-0022: the orphan-face sentence leaves the "do not compose" bullet (combined rows have `orphans=0`) | forced (review M2 r2 finding 2) | `agent_docs/adr/0022-cad-healing-v1.md` | none (doc) | #416 |
| #418 | Doc: the taxonomy intro says `OCCSewFaces` and `healShapes()` were run on Lens 2 by the #340 probe | forced (review M2 r2 finding 3) | `agent_docs/knowledge/12-cad-healing.md` | none (doc) | |
| #419 | Doc: the dual-mortar row's sign, u_s = D⁻¹ M u_m, with M defined | forced (review M2 r2 finding 4) | `agent_docs/knowledge/12-cad-healing.md` | none (doc) | #418 |
| #420 | ADR-0022: the paper-only sections pointed to by name, one `ToleranceBoolean` citation, the glue 1 claim cites `probe4.py` | one item for findings 1-3 because all are wording in one file with one check; considered three items, which re-check the same ADR three times | `agent_docs/adr/0022-cad-healing-v1.md` | none (doc) | |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| No method fixes Lens 2's rim | heal path incomplete for v1 | the doc records the probes that fail; the ADR then picks the scripted fixture (the director's, pre-authorized) |
| An option set after import, or a name that differs in 4.15.2 | a probe silently sets nothing | set import options before `gmsh.merge`; read each back with `gmsh.option.getNumber`; record the manual section |
| The interference cut changes a lens's optical faces | face tags the prototype needs are lost | the probe lists the lens's surfaces before and after; a changed optical surface fails the probe |
| Gmsh manual reached through the web | clean-room breach if a page links to source | read the reference manual only (gmsh.info doc pages); never a `.cpp` or repository page |

## Change log

One bullet per entry.

- 2026-10-11 headless: H planned from the row as written; no issue absorbed or superseded (a spike plan changes no code, so the gate and `rumi-mesh-gmsh` nits stay with code rows) (row: Choose, add or reorder rows).
- 2026-10-11 headless: beyond the row's probe list, inside its exit criterion: a glue-solid probe for Lens 2's contact (the row's cut cannot make a face from a line contact), `occ.defeature` before the row's cut ring, the lens-by-barrel cut direction, and a combined probe (O4) (row: Choose, add or reorder rows).
- 2026-10-11 headless: no skipped acceptance tests: spike items are TDD-exempt; M1's acceptance is the orchestrator re-running the doc's probes (row: Choose, add or reorder rows).
- 2026-10-11 headless: plan critic (fable) findings applied: 1 (bbox, both cut directions), 2 (O1 without Lens 2), 3 (locate the contact, finite glue solid), 4 (options before `merge`), 5 (grids split by option), 6 (`defeature` unconditional), 7 (combined probe, O4), 8 (ADR accepted in the prototype row either way), 9 (code spans, not links), 10 (ADR-0021 symlink and nav), 11 ("Last verified"), 12 (#380 cited through the roadmap), 14, 15 (ring conditional), 17 (`## Alternatives` as ADR-0019), 18 (re-run compares pass or fail, not counts). Rejected: 13 (the index row lands with the doc: the knowledge README asks for it when a doc is added). 16 needed no change (row: Choose, add or reorder rows).
- 2026-10-11 headless: approved: no contested Approach cells; outcomes, oracles (the R3 fixture through the pinned Gmsh; `user` the director's pick, pre-authorized) and Non-goals as above (row: Choose, add or reorder rows).
- 2026-10-11 #389: review M1 round 1 blocking finding filed as CR #389 and accepted: a doc fix inside M1's Files, every invariant kept; work item #390 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-11 headless: backlog #391, #392, #393, #394, #395, #396 into M1 (review M1 round 1 findings 2-7: each one or two files, fix named, all in files M1 changed) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-11 #390 as built (#401): orphan surfaces are counted (`orphans=N`), not dropped, because no API tried removes them (`occ.remove` and `removeEntities` with and without `recursive`, `removeTool=True`, `occ.copy`; `healShapes` renumbers volumes and broke the fragment; `Mesh.MeshOnlyVisible` gives `PLC Error`); the "only Lens N, no Lens 2" rows isolate the artefact (Lens 1 and Lens 3 pass at glue 0, orphans 0).
- 2026-10-11 headless: backlog #397, #398, #399, #400, #401 into M1 (review M1 round 2 findings 1-5, 0 blocking: each one or two files, fix named, all in files M1 changed) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-11 headless: backlog #402, #403, #404 into M1 (review M1 round 3 findings 1-4, 0 blocking: small, fix named, in files M1 changed; #402 and #403 before the merge freezes the append-only quirk entry; findings after round 3 stay plain issues) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-11 headless: review M1 round 4: 0 blocking. Its one backlog finding came after round 3, so it stays a plain issue: #405 (the #390 quirk does not list `removeTool=True` and `Mesh.MeshOnlyVisible`) (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-11 headless: M1 accepted. The oracles of O1-O4 are all `fixture` (the R3 STEP through the pinned Gmsh 4.15.2). The orchestrator re-ran `probe4.py` after #404, and the reviewer re-ran all four probes: each output matches its recorded block. The full `scripts/check.sh` is green on 7b1c4e4. No CI checks. M1 exercises no `proposed` ADR (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-11 #406, #407: review M2 round 1 blocking findings 1 and 2 filed as CRs #406 and #407 and accepted: doc fixes inside M2's Files, every invariant kept; work items #408, #409 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-11 headless: backlog #410, #411, #412, #413, #414, #415 into M2 (review M2 round 1 findings 3-8: each one file, fix named, all in files M2 changed) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-11 headless: backlog #416, #417, #418, #419 into M2 (review M2 round 2 findings 1-4, 0 blocking: each one file, fix named, all in files M2 changed) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-11 headless: backlog #420 into M2 (review M2 round 3 findings 1-3, 0 blocking: one file, fixes named) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-11 headless: review M2 round 4: 0 blocking, 0 backlog. No CI checks. O5's oracle (the cited sources) was checked by the review. O6's oracle is `user` (the director's pick, pre-authorized), so M2 goes to the user as a demo request rather than self-accepted (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-11 #421 (user): go
- 2026-10-11 headless: `CLAUDE.md` commands re-verified on f9ce34f: full `scripts/check.sh` green (bare-`#[ignore]` check, lints, licenses with `cargo-deny` 0.20.2, fmt, clippy, tests, rustdoc, `uvx zensical` site build) and `scripts/check.sh --fast` green, with `core.hooksPath` `.githooks`, Gmsh 4.15.2 from `tools/oracle-gmsh/.venv` on `PATH`, `uv` 0.12.23, rustc 1.94.1.
- 2026-10-11 headless: plan done: every work item `done`, M1 accepted (headless) and M2 accepted on the user's go (#421); roadmap row H marked done. ADR-0022 stays `proposed`: the "CAD healing prototype" row accepts it at its start (row: Choose, add or reorder rows).
- 2026-10-11 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
