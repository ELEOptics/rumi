# Plan #2319: Frozen-boundary spike

Status: done 2026-11-21
Branch: `plan/2319-frozen-boundary-spike` PR: draft, opened at publish Depends on: plan [#1772] (merged, PR [#1791]) Roadmap: `agent_docs/roadmap.md`, row Frozen-boundary-spike
Course check: M1 — M1 is the first time `recover` and the frozen driver meet a Gmsh surface, flat (the hex prism) and curved (triplet lens 1). Switch signal: M1's surface table shows a `recover` Steiner point on any Gmsh surface or a boundary triangle under 11.5° after `recover` (below it the exception has a floor), or the frozen run on the hex prism or on lens 1 is killed or ends with the exception above 5%

## Problem

Kill row AB / R6 fired (CR [#2229]): boundary-splitting `refine` does not end on `rumi-mesh-surf`'s surfaces of the
triplet and Cooke solids, so O3 of plan [#1772] stays ignored ([#2233]) and ADR-0005's tet half has no verdict. The review
of PR [#1791] found three separate causes (Cooke Lens 1's input surface, a defect of the split path on the exact hex
prism, [#1878], and both plus [#2222]'s hang on `triplet_barrel`) and one reading: Gmsh meshes bottom-up (edges to a size,
then surfaces with the edge nodes fixed, then the volume with the surface fixed), rumi top-down (a surface with no size
or angle floor, and a volume step that repairs it as a side effect). The user asked on [#2230] (item 3) for a scratch
spike that tests the bottom-up arrangement before `Volume-mesher` is scoped: Gmsh's 2D triangles as the surface, the
boundary frozen, with go, kill and the item cap fixed before the run.

## Ground truth (2026-11-20, `36b771d`, Isaacs-MacBook-Pro)

| Where | Today | So the spike |
| -- | -- | -- |
| `rumi_mesh_tet::refine` (`crates/rumi-mesh-tet/src/refine.rs:764`) | `Driver::seed` (`:732`) queues every subsegment, subfacet and bad tet; `take_tet` (`:638`) inserts a bad tet's circumcentre through `Store::insert_walled`; on `Walled::Refused` it splits the encroached subsegments, then subfacets ([#1774]'s `split`), and requeues the tet only when something split ([#2234]: a refused tet whose subfacets `FACET_SEGMENT_RATIO` shields is dropped, and `finished`, `:690`, then ends `InvalidSurface`) | patches a frozen entry in the scratch copy: no boundary split, a refused tet into the exception |
| `restore` (`refine.rs:784`, `crates/rumi-mesh-tet/src/restore.rs`) | spec E4-08 step 1, before the driver: `flatten` flips diagonals inside a patch's plane, and a 3-2 flip may swap two single-triangle patches of one tag; both rewrite the patches. Faces it cannot flip away end `NotDelaunay` (`refine.rs:792`) | keeps step 1 as merged, counts its flips, and checks the frozen boundary against what the driver receives after it |
| `recover` (`crates/rumi-mesh-tet/src/recover.rs:59`) | returns `flips` and `steiner`, and replaces each patch by the store's triangles after snapping wall nodes onto their plane; a flat face can come back re-triangulated with both counts 0 | the surface table compares the triangles and the nodes, not only the two counts |
| `Driver::bad` (`:301`) | a tet is bad above the radius-edge bound or with any edge over `max_edge`; a tet of the input-derived exception is never bad | must say how the size bound reads a boundary edge no interior point can shorten (fixed below) |
| The 900 s bound | checked nowhere in `refine`; plan [#1772]'s probes checked it between queue items, which [#2222]'s hang (inside `Triangulation::place` -> `locate`) never reaches. Each point costs whole-mesh scans (`take_tet`'s `position`, `push_around`, the `interior` flood; [#1829]), and the split-on barrel was still growing at 900 s (doc 14: 16489 nodes, cap 34688) | needs a watcher outside the driver's loop, and the node count at 450 s and 900 s in every record, so a slow run reads apart from a hung one |
| `rumi_mesh::read_msh` (`crates/rumi-mesh/src/msh.rs:23`) | reads MSH 4.1 ASCII: nodes, Tet4 and boundary Tri3 tagged `gmsh:<surface entity tag>`; it does not orient the triangles | Gmsh's surface and volume mesh come in through it, from one file per solid; the probe orients each boundary triangle outward from its one tet and compacts the nodes to the surface's |
| `count.py` (spec E4-08, Facts: a scratch script, never committed) | one solid alone, `Mesh.MeshSizeMax`, `Geometry.ToleranceBoolean`, `generate(3)`, `removeDuplicateNodes()`; gave 8672 (`triplet_barrel`), 1963 (triplet lens 1) and 1332 (Cooke Lens 1) nodes at 1 mm on Gmsh 4.15.2 | writes it again in the plan folder, with the mesh saved and the hex prism built |
| `crates/rumi-mesh-tet/tests/refinement.rs` | `refines_at_one_mm` (`:349`) is O3's check: `recover` with every `opt:` tag protected, `refine` at 1 mm under the cap, `validate()` with every `Check::ALL` run, `constrained_delaunay`, no tet above the bound outside `Refined.exception`, `boundary_refines`; `radius_edge` (`:44`, private to that file) is Crelle's formula and shares no code with `refine`; `hex_prism()` (`:271`) is [#1878]'s solid, 20 triangles | the probe copies `radius_edge` and the prism's outline; `tests/surface/mod.rs` (`read`, `rename_opt`, `boundary_refines`) is reachable from a test file in the scratch `tests/` |
| `tools/render/render.py` | renders a VTK to a PNG, `--cell NAME` colouring by a cell-data field; a demo tool with its own venv requirements, not in CI | draws the Verdict's images |
| AF's harness (`agent_docs/plans/2063-seam-free-mesh-spike/run.sh`) | exports a pinned `BASE` with `git archive`, copies the folder's `*.rs` into the scratch `crates/rumi-mesh-surf/tests/`, applies `<name>.deps`' patches, runs `<name>.cmd` | is copied and re-pinned, the `*.rs` going to `crates/rumi-mesh-tet/tests/` |

Other facts. Gmsh 4.15.2 is installed in this clone's venv (`tools/oracle-gmsh/.venv`). `crates/` is the same at
`36b771d` and at PR [#1791]'s merge (`d22d527`). On `rumi-mesh-surf`'s surface the four inputs' input-derived exception
is empty (spec E4-08 Facts: no acute dihedral segment on `triplet_barrel`, triplet lens 1 or Cooke Lens 1; the hex
prism's dihedrals are 90° and 120°); on Gmsh's surface it is measured, not assumed. The review's scratch run of Gmsh on
these solids ([#2233]) gave smallest triangle angles of 38.7° (Cooke Lens 1), 33.6° (`triplet_barrel`) and 42.6° (hex
prism, 129 nodes); none of it is committed, and every count below is measured anew at `BASE`.

## Outcomes

A spike as AD and AF were (`workflow.md`, Work items): no production code, no test or `rumi-core::tolerance` constant
changed. Each probe runs through `<folder>/run.sh <name>`, which exports the pinned `BASE` with `git archive` into a
scratch directory under `$TMPDIR`, applies the folder's patches there, and runs the probe in `--release`. A re-run
compares the printed tables at the recorded head.

**Hypothesis, fixed before the run ([#2233]):** with edges and surfaces already at size and well shaped, a volume step
that never changes the boundary ends under the cap. "At size" is the premise on the input's edges and surfaces; the
interior's size is recorded, not required (the user, course check M1, 2026-11-21). "Well shaped" holds of the volume
too: every tet outside the exception has all dihedrals ≥ 15° (the user, 2026-11-21, after [#2323]'s v2 records).

**Inputs and sizes, fixed before the run:**

| Input | Source | Gmsh `Mesh.MeshSizeMax` and `refine`'s `max_edge` | `Geometry.ToleranceBoolean` |
| -- | -- | -- | -- |
| exact hex prism (`hex`) | built in `surf.py` through Gmsh's `occ` kernel: vertices (±10, 0) and (±5, ±8.75), height 10 mm ([#1878]'s solid) | 5 mm | default |
| `triplet_barrel` (`barrel`) | `fixtures/step/triplet.step`, that solid alone | 1 mm | `IMPORT_BOOLEAN`, 1e-3 mm |
| triplet lens 1 (`lens1`) | `fixtures/step/triplet.step`, that solid alone | 1 mm | 1e-3 mm |
| Cooke Lens 1 (`cooke1`) | `fixtures/step/Cooke Triplet Barrel Demo.step`, that solid alone | 1 mm | `IMPORT_COOKE`, 2e-3 mm |

**The frozen driver, fixed before the run** (`refine_frozen`, a second `pub` entry beside `refine` in the scratch
copy, which sets a `frozen` field on the one `Driver`):

0. Spec E4-08 step 1 runs as merged: `restore` may flip wall diagonals before the driver starts. Its flips are counted
   per input. "The boundary" below is the one the driver receives, after `restore`.
1. No subsegment or subfacet is queued, tested for encroachment or split: the queue holds bad tets only, and
   `Refined.steiner` is empty.
2. A bad interior tet's circumcentre goes in through `insert_walled`, as today. `Inserted` is handled as today.
3. A tet whose circumcentre does not go in (`Refused`, with or without a wall named, or `Coincident`) joins the
   exception by its vertices: it is never requeued and never bad again. This is [#2234]'s case too: with the boundary
   frozen a refused tet is the exception's, not a dropped tet.
4. The frozen driver applies no size bound: a tet is bad only above the merged radius-edge bound, and `max_edge` is
   tested on no edge. Size is recorded, not thresholded: interior edge length over `max_edge` and over the input's
   longest boundary edge (max, median, p95), the longest boundary edge, and the count of interior points inserted.
   (Rule v2, the user, course check M1, 2026-11-21: shape and fit before a length constraint, and no slack factor or
   penalty weight fitted to one input. Rule v1, M1's run, tested the size bound on interior edges only, the user in
   round 1; M1's hex prism and lens 1 records stand as built, as the size-on control.)
5. `Refined.exception` is the input-derived exception plus every refused tet still in the mesh at the end, and
   `finished` accepts those.
6. The node cap is `max_nodes`, as today: 4 times Gmsh's node count on that solid alone, measured by `surf.py`.
7. After refinement, an interior-only improvement pass raises the worst dihedral: vertex smoothing, topological
   transformations (edge removal, multi-face removal, 2-3 and 3-2 flips) and interior vertex insertion, after
   Geuzaine and Remacle (IJNME 2009, §4.4.2), Ollivier-Gooch (AIAA 98-0218, 1998: max-min sine swaps, edge removal
   N to 2N-4 for N up to 7, bad-tet removal, optimisation-based smoothing), the GRUMMP user guide's algorithm chapters
   (documentation only: GRUMMP's code is licensed non-commercial and is never read) and Klingner and Shewchuk
   (IMR 2007); papers only. Boundary vertices
   and triangles never change; every orientation decision goes through `rumi-predicates`. (The user, 2026-11-21:
   "Isn't the whole point of refinement to produce well behaved and regularized meshes, including the volume?")

**Ended, go, no-go and mixed, fixed before the run:**

- A run has *ended* when `refine_frozen` returns: `Ok`, or an error (`NodeCap`, `NotDelaunay`, `InvalidSurface` or any
  other), which is named in the record and does not meet go. A run still going 900 s after the call started is killed
  and has not ended (a hang guard: the node cap ends growth). The 900 s covers the refinement call only, not Gmsh, the
  read or `recover`. A killed run whose node count rose between 450 s and 900 s is recorded as slow, one whose count
  stood still as hung; neither meets go.
- An input *meets go* when its frozen run ends `Ok` under the cap, the exception holds at most 5% of the result's
  tets, `validate()` passes with every `Check::ALL` run, and every tet outside the exception has all dihedrals ≥ 15°
  (R6's bar). `constrained_delaunay` is recorded before and after the improvement pass, not required: improving
  dihedrals generally leaves a mesh non-Delaunay (the user, 2026-11-21). M1's v1 and [#2323]'s v2 records were judged
  on the earlier go (constrained_delaunay required, no dihedral bar) and stand as built.
- A frozen run is a frozen run only if the result's boundary triangles equal the ones the driver received, tag by
  tag, and `Refined.steiner` is empty. A run that fails this is a defect of the patch (a CR on the driver), never a
  result.
- **Go:** all four inputs meet go. **No-go:** none does. **Mixed:** anything between, the failing inputs named with
  what sets them apart; the user decides.
- The split-on runs (the merged `refine`, its decisions unpatched, on the same Gmsh surfaces) are records. They never
  decide go and never fire the kill row.

Runs are in release, one process per run, one at a time on an idle machine; each record names the machine and its
wall time (AB's 900 s readings were the MacMinis').

Oracle: Gmsh 4.15.2 through the subprocess boundary (node counts, the surface, its own volume mesh),
`rumi-validate`'s checkers, and Crelle's formula in the probe; never the patched code.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The surface table exists for the four inputs: per input, Gmsh's surface beside `rumi-mesh-surf`'s, each with its nodes, triangles, smallest triangle angle, shortest and longest boundary edge and `recover`'s `flips` and `steiner` counts; for Gmsh's, also what `recover` changed (triangles that differ from Gmsh's per tag, nodes moved, the smallest angle after `recover`) and the input-derived exception's node count; and per input Gmsh's node count on the solid, the cap (4 times it) and the minimum dihedral of Gmsh's own volume mesh. Each Gmsh surface passes `Check::SURFACE` and `recover` accepts it | given the copy at `BASE`, when the orchestrator runs `run.sh gmsh` then `run.sh surfaces`, then it prints the table on the item's issue, row for row | `reference` Gmsh 4.15.2 via the subprocess (surface, node count, volume mesh); `property` `rumi-validate` `Check::SURFACE`; `fixture` spec E4-08 Facts (8672, 1963, 1332: `surf.py` must reproduce `count.py`) | manual re-run, M1 acceptance (spike) |
| O2 | The frozen driver runs on all four inputs, each to an end or its 900 s kill, and each run's record is printed: machine, wall time, end state, node count (at 450 s, at 900 s, at the end) and its ratio to Gmsh's, `restore`'s flips and the triangles of the driver's boundary that differ from Gmsh's with its smallest angle, the exception's share of tets split by cause (radius-edge, size only) and by place (with a boundary face, with a boundary node only, with neither), the worst radius-edge ratio inside it, `rumi-validate`'s verdict, the minimum dihedral beside Gmsh's, the longest boundary edge, and `meets go` or what it fails; then, over the four records, one line: go, no-go or mixed | given O1's meshes and `frozen.patch`, when the orchestrator runs `run.sh frozen hex lens1` (M1, rule v1, the size-on control), then `run.sh frozen hex lens1 barrel cooke1` and `run.sh summary` (M2, rule v2), then each run prints its record and the boundary check (triangles equal the driver's per tag, no Steiner point) passes on every run that ended `Ok` | `property` `rumi-validate` (`Check::ALL`; `constrained_delaunay` recorded, not required, since [#2336]); `closed-form` the probe's own dihedral, independent of the patch (the 15° bar); `closed-form` Crelle's formula (radius-edge, as `refinement.rs:44`); `property` the boundary equals the one the driver received; `reference` Gmsh 4.15.2 (the cap, the dihedral beside) | manual re-run, M1 and M2 acceptance |
| O3 | The split-on record exists for the four inputs: the merged `refine` on Gmsh's surfaces, per run the end state, the node count at 450 s and at 900 s, each tag's patch area against the input's at the end or at the kill, and whether it meets go's thresholds | given O1's meshes, when the orchestrator runs `run.sh split hex barrel lens1 cooke1`, then each run prints its record; and in the patched copy `git apply --numstat` shows no deleted line in `refine.rs` and `cargo test --release -p rumi-mesh-tet --lib --test acceptance --test recovery --test refinement` passes, so the patch changed no decision of the split path | `property` each tag's patch area equals its input's (`boundary_refines`' rule); `property` the crate's own suite on the patched copy | manual re-run, M2 acceptance |
| O4 | The record is written and the user has answered one escalation: the Verdict comment on [#2233] and a "Frozen boundary" section appended to `agent_docs/knowledge/14-refinement-planar-walls-study.md` (date, machine, `BASE`, Gmsh version, commands; O1's to O3's tables; go, no-go or mixed; what stays unrun; that every count was measured at `BASE`, after main's AG merge). The escalation: on go, the surface source (a new row ahead of `Volume-mesher`, or Gmsh's 2D mesher through the subprocess boundary), covering both drivers where a split-on run met go's thresholds; on mixed, the user's decision; on no-go, ADR-0005's tet half | given the PR, when the user reads the Verdict and the escalation, then each number cites an issue comment's table, and `git diff --stat` against the base shows only the plan file and folder, doc 14, `11-quirks.md` and the roadmap | `user` the verdict | M2 review and the escalation |

## Non-goals

- Any edit under `crates/` in the tree, and any test or `rumi-core::tolerance` constant changed: a spike. A run that
  needs an edit under `crates/` beyond the folder's patches is a kill signal.
- Fixing [#1878] (the hex prism's overlapping patch triangles), [#2222] (the `locate` hang) or [#2234] (the dropped refused
  tet) in the tree: the frozen driver does not run that code, and a go does not clear them.
- The angle-limit run on `rumi-mesh-surf` (spade's `with_angle_limit`): cut by the user, 2026-11-20. If the user picks
  the in-house surface source, that row's first item runs it.
- A costing of an edges-first surface mesher, and a split-on run with the worst tet taken first: cut by the user,
  2026-11-20.
- A size-on (rule v1) run on `triplet_barrel` or Cooke Lens 1: M1's hex prism and lens 1 records are the size-on control.
  (The round-1 cut of a size-off control run is reversed: rule v2 is size-off, the user, course check M1, 2026-11-21.)
- A slack factor on `max_edge`, a size penalty function, or vertex-moving optimisation in the spike: the continuous
  size penalty is the user's direction for `Volume-mesher`'s scoping (shape and fit first, size a soft target), carried
  in the Verdict's escalation.
- The sin/cos prism and the other nine O3 solids: four inputs, the user's list.
- The surface-source row itself: `/roadmap` writes it after the user's answer (no placeholder row before the Verdict).
- Accepting or changing ADR-0005, unignoring `fixture_solids_refine` or the prism tests.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#2233] | related | O3 stays ignored until a mesher meets it; the Verdict is a comment on it and it stays open |
| [#1878] (E4-15) | related | the split path's overlap on the hex prism; the split-on run records whether it recurs on Gmsh's surface, and the Verdict item links that table from it |
| [#2222] | related | the `locate` hang; the split-on run's node counts at 450 s and 900 s show whether it recurs; linked likewise |
| [#2234] | related | the frozen driver treats that tet as the exception's in the scratch patch; the tree is not fixed |
| [#2302] | absorb | its fix is one dated line in `11-quirks.md` saying main's AG merge moved Cooke Lens 1's `recover` counts; the Verdict item appends it with the counts the spike measures at `BASE` |
| [#1829], [#2242], [#2249], [#1901] | related | `refine`'s whole-mesh work per point: they bear on the 900 s, which is why wall time, machine and the 450 s count are recorded |
| [#2241] | related | `split_crossed`'s ratio: split-path code, run only by the recorded split-on runs |
| [#1178] | related | no uv scaling in `rumi-mesh-surf`: the reason the angle-limit run was cut |
| [#2278] (plan, row AH, MacMini1) | independent | changes `crates/rumi-step`; this plan edits only its file and folder, doc 14, `11-quirks.md` and its roadmap row, and the pinned `BASE` keeps the numbers still |

Rejected CRs read: [#1859] (a worker could not stop an unbounded `hex_prism_refines` run) is why every run here has the
node cap and the 900 s kill.

## Constraints and assumptions

- `BASE` is `36b771d` (main, 2026-11-20), after PR [#1791]'s merge; `run.sh` holds it. Plan [#2278] changes `crates/`
  meanwhile; the pin keeps the numbers still.
- The row is pinned to this Mac, and this Mac is not on the `Director:` line, so `/orchestrate` runs here by hand.
- Kill row Frozen-boundary-spike / R6: the row passes 12 items (sized 6 here); or two of the four inputs, on the driver
  as it stands, are killed at 900 s or end with the exception above 5% of their tets; or a run needs an edit under
  `crates/` beyond the folder's patches. Then the user is asked: cut that input, drop the spike, or continue. Changes
  to the frozen driver are not counted by the kill row (the user, course check M1, 2026-11-21).
- Gmsh's surface tags are Gmsh's surface entity numbers, not `rumi-brep` face tags, so no `opt:` tag exists on a Gmsh
  surface and `recover` protects nothing there; its flips are recorded per input. On `rumi-mesh-surf`'s column the
  `opt:` tags are protected as `refines_at_one_mm` does.
- Assumption: Gmsh's 3D step leaves its 2D triangles in place, so one `generate(3)` per solid gives the surface, the
  node count and Gmsh's own volume mesh. M1's first item checks it (the triangle count after `generate(2)` equals the
  boundary's after `generate(3)`); if false, `surf.py` saves both meshes.
- Assumption: `recover` accepts a Gmsh surface as it is (one tag per face, many triangles per tag). If it refuses one,
  that is a finding for the Verdict and a kill signal (an edit under `crates/`), not something the probe works round.
- `recover` and `restore` may re-triangulate a flat face of Gmsh's surface with the same nodes. That is recorded
  (the differing triangles, the smallest angle after), not a kill signal: the hypothesis is about a surface at size
  and well shaped, and the angle shows whether it still is.
- The probe fills `SurfaceMesh.shells` (one shell) and `genus` (from Euler's formula on the closed triangle mesh)
  itself; `read_msh` gives neither.
- Timebox: one worker session per item.

## Decisions

- ADR-0005 (`proposed`): untouched; a no-go puts its tet half to the user. ADR-0002 and the subprocess boundary
  (Gmsh runs only as `python surf.py`, a separate process writing a file). ADR-0011 (no test changes). ADR-0038 and
  ADR-0039 (`recover`'s Steiner points and flips, the two counts the surface table reads).
- No ADR is written: the spike decides nothing by itself; its Verdict feeds the user's choice of the surface source.
- Core changes: none. `agent_docs/knowledge/` is not Core.

## Milestones

`<folder>` is `agent_docs/plans/2319-frozen-boundary-spike/`. `run.sh <name> [args]` is AF's, re-pinned: it exports
`BASE` into `$TMPDIR/rumi-fb-scratch`, copies the folder's `*.rs` into the scratch `crates/rumi-mesh-tet/tests/`,
applies the patches `<name>.deps` lists, and runs `<name>.cmd` with the repo's Gmsh venv on `PATH` and a persistent
`CARGO_TARGET_DIR`. Acceptance tests are manual re-runs, as AD's and AF's were (a spike is the TDD exemption). A
probe's one-line `.cmd` and `.deps` files and its row in the folder's README ride with the item that adds it.
`frozen.cmd` and `split.cmd` start one process per input, in the order given, and each run's record is also written
to `$TMPDIR/rumi-fb-out/<input>-<driver>.txt`, so a 900 s kill of one run loses no other.

### M1: Surfaces and the frozen driver on the hex prism and lens 1 ✅ done 2026-11-21 GitHub: `P2319 M1: Surfaces and the frozen driver`

Demo: `run.sh gmsh`, `run.sh surfaces` and `run.sh frozen hex lens1` print O1's table and the frozen records of the
hex prism and triplet lens 1 at `BASE`. Proves: O1, O2 (hex prism, lens 1)

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2320] | Harness and Gmsh's meshes: `run.sh` at `BASE`; `surf.py` meshes one input alone as `count.py` did (the hex prism built through `occ`), saves it as MSH 4.1 ASCII after `generate(3)` and `removeDuplicateNodes()`, and prints its node, tet and surface triangle counts and whether the triangle count after `generate(2)` equals the boundary's; `run.sh gmsh` runs it on the four inputs into `$TMPDIR/rumi-fb-gmsh/` | AF's `run.sh` copied and re-pinned because its `git archive` export and `.deps` and `.cmd` conventions already do what the row asks; considered giving AF's script overrides for the prefix and test directory, which edits a finished plan's pinned folder. One MSH file per solid because `rumi_mesh::read_msh` already reads nodes, tets and tagged boundary triangles; considered a hand-written dump of the triangles, a second reader for the same data. `run.sh gmsh` prints the header (date, machine, `BASE`, Gmsh), then `barrel: size 1, nodes 8672, tets ..., surface triangles ... (generate(2): same)` per input | `<folder>/run.sh`, `<folder>/surf.py` (+ `<folder>/README.md`) | O1 re-run (Gmsh's counts); stop: a node count differs from spec E4-08's Facts (8672, 1963, 1332), or Gmsh fails on an input |  |
| [#2321] | The surface table: the probe reads each MSH through `read_msh`, orients every boundary triangle outward from its one tet (`orient3d`), compacts the nodes to the surface's, builds the `SurfaceMesh` (tags `gmsh:<surface>`, one shell, genus by Euler's formula), checks `Check::SURFACE` and runs `recover`; beside it `rumi-mesh-surf`'s surface of the same solid as `refines_at_one_mm` reads it (the hex prism: `refinement.rs`'s 20 triangles). `run.sh surfaces` prints O1's table | orientation from the volume mesh's own tets because each boundary triangle has exactly one and `orient3d` decides it exactly; considered `getBoundary(oriented=True)`'s signs in `surf.py`, which trusts Gmsh's face orientation with no check on the rumi side. `run.sh surfaces` prints `cooke1 / gmsh: nodes ..., triangles ..., min angle 38.7°, edges 0.41 to 1.38 mm, recover flips 0 steiner 0, differs 0 triangles, moved 0 nodes, min angle after 38.7°, exception nodes 0; Gmsh solid nodes 1332, cap 5328, min dihedral ...°` and the `rumi-mesh-surf` row under it | `<folder>/fb_probe.rs` (+ `surfaces.cmd`, the README's row) | O1 re-run; stop: a Gmsh surface fails `Check::SURFACE` or `recover` refuses it (kill signal: an edit under `crates/`); a `recover` Steiner point or an angle under 11.5° after `recover` is printed and is the course check's signal, not a stop | [#2320] |
| [#2322] | The frozen driver: `frozen.patch` adds `refine_frozen` beside `refine` in the scratch `refine.rs`, setting a `frozen` field on the one `Driver` (the seven rules above, as added branches: the patch deletes no line), which also returns the boundary the driver received and `restore`'s flip count; and counters the probe can read from another thread (the node count, and each tag's patch area, published at most once a second) that change no decision. The probe's `frozen` runs one input under a watcher thread that records the node count at 450 s and at 900 s, then prints the record so far and exits the process. `run.sh frozen hex lens1` prints O2's records for the hex prism and lens 1, each with the boundary check, after printing `git apply --numstat` for `refine.rs` and that the crate's named test targets pass in the patched copy | one `Driver` with a `frozen` field and a second `pub` entry because both drivers must come from one build of one base, the loop is not duplicated, and a patch of added branches leaves the split path provably unchanged; considered a flag on `refine`'s signature, which changes every caller in the copy, and a parallel frozen loop, which duplicates `run`, `seed` and `finished`. A watcher thread because [#2222]'s hang is inside `locate`, where a check between queue items never runs; considered `perl -e 'alarm 900'` alone ([#1565]'s way), which kills without the counts at 450 s and 900 s. `run.sh frozen hex` prints `hex / frozen: Isaacs-MacBook-Pro, 0.4 s, Ok, nodes 310 (450 s -, 900 s -; Gmsh 150, 2.07x, cap 600), restore flips 0, boundary differs 0 triangles, min angle 42.6°, exception 12 of 1400 tets (0.9%: 9 radius-edge, 3 size only; 9 boundary face, 3 boundary node, 0 neither), worst rho 3.1, validate pass, CD pass, min dihedral 11.2° (Gmsh 24.0°), longest boundary edge 5.9 mm, boundary = driver's: yes; meets go` | `<folder>/frozen.patch`, `<folder>/fb_probe.rs` (+ `frozen.cmd`, `frozen.deps`, the README's row) | O2 re-run (hex prism, lens 1); stop: the boundary check fails, the patch deletes a line of `refine.rs` or the crate's targets fail in the patched copy (a defect of the patch: one CR on the driver). A killed run or an exception above 5% is recorded and is the course check's signal | [#2321] |
| [#2329] | Review M1 round 1, findings 1, 3 and 4 (backlog, pulled in): a frozen record that ends `Ok` without meeting go names what it fails (`does not meet go: exception 18.3% > 5%`); one dihedral formatter and one `scratch_dir` helper; the watcher and the main thread share one `Mutex<bool>`, so a run returning at 900 s is never written up as killed | the three fixes as the review states them, because each is small and named in one file M1 already changed; considered three items, which cost three gate pushes for one file's edits | `<folder>/fb_probe.rs` (+ `surfaces.deps`) | `run.sh surfaces` and `run.sh frozen hex lens1` print #2321's and #2322's numbers; stop: any number changes | [#2322] |
| [#2334] | Review M1 round 2, findings 1 to 3 (backlog, pulled in): a frozen record runs `validate()` once (one dihedral formatter taking the `Option` minimum); the verdict's reasons are the exact complement of `meets` (a NaN share names a reason; the share prints with two decimals); the README's `surfaces` row names `surfaces.deps` | the three fixes as the review states them, because each is small and named in two files M1 already changed; considered three items, which cost three gate pushes | `<folder>/fb_probe.rs`, `<folder>/README.md` | `run.sh surfaces` and `run.sh frozen hex lens1` print #2329's numbers (lens1's reason with two decimals); stop: any other number changes | [#2329] |

### M2: The four inputs, the split-on record and the Verdict ✅ done 2026-11-21 GitHub: `P2319 M2: Four inputs and the Verdict`

Demo: `run.sh frozen hex lens1 barrel cooke1` (rule v2), `run.sh summary` and `run.sh split hex barrel lens1 cooke1` print O2's and O3's
records; the "Frozen boundary" section, the Verdict comment and the escalation. Proves: O2, O3, O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2323] | Rule v2 and the frozen runs on all four inputs: `frozen.patch` changes the frozen `bad` to the radius-edge bound alone (rule 4, v2; added branches only, the merged `Driver::bad` untouched); each record adds interior edge length over `max_edge` and over the longest boundary edge (max, median, p95), the interior points inserted, and the exception split refused against coincident; `run.sh frozen hex lens1 barrel cooke1` runs one process each, to an end or the 900 s kill; the probe writes each `Ok` result as `$TMPDIR/rumi-fb-out/<input>-frozen.vtk` with cell data `exception`; `run.sh summary` reads the four v2 record files and prints them, M1's v1 records for the hex prism and lens 1 beside them, then `go`, `no-go` or `mixed` by the rule above on v2 | the course check M1 amend (the user, 2026-11-21): size recorded, not thresholded, because all 6662 of lens 1's v1 exception tets were size only and 97.6% touched a frozen boundary whose own edges reach 1.51 mm at a 1 mm target; considered a slack factor and a weighted penalty, constants fitted to one input (the user). One process per input and a summary read from the record files because the watcher ends its process at 900 s; considered one process for all inputs, which a kill cuts short. `run.sh summary` prints four v2 records in M1's format plus the new fields, the two v1 records marked `v1 (size on)`, then `frozen v2: 4 of 4 meet go: go` | `<folder>/frozen.patch`, `<folder>/fb_probe.rs` (the fields, the VTK; + `summary.cmd`, the README's rows) | O2 re-run; stop: two of the four inputs, on v2, are killed at 900 s or end with the exception above 5% (kill row) | [#2322] |
| [#2336] | The improvement pass and the 15° bar: rule 7 in `frozen.patch` (added lines only); each record adds the min dihedral before and after improvement outside the exception and the exception's own, the tets under 15° outside the exception, the operations by kind, and `constrained_delaunay` before and after (recorded); go as above; `run.sh frozen hex lens1 barrel cooke1` and `run.sh summary` print v1, v2 and v2 with improvement, then `go`, `no-go` or `mixed` on the last | Klingner and Shewchuk's schedule (smoothing, topological passes, then insertion) because it is published with dihedral results on this quality measure; considered smoothing alone, which cannot remove a sliver whose four vertices are boundary vertices. Papers only (ADR-0002). `run.sh summary` ends `frozen v2+improve: 4 of 4 meet go: go` | `<folder>/frozen.patch`, `<folder>/fb_probe.rs` (+ `summary.cmd`, the README's rows) | O2 re-run; an input under 15° is a result, not a stop; stop: the boundary check fails, or two of the four inputs are killed at 900 s or end with the exception above 5% (kill row) | [#2323] |
| [#2324] | The split-on runs: the merged `refine` (the patched copy's unchanged entry) on the four Gmsh surfaces, one process each under the same watcher; `run.sh split hex barrel lens1 cooke1` prints per run the end state, the node count at 450 s and 900 s, each tag's patch area over its input's at the end or at the kill (the last published), and whether the run meets go's thresholds | the merged `refine` keeps its size rule (rule v2 patches the frozen branch only), because the split-on record answers whether `split` is sound on a good surface; the same build as the frozen runs because the two drivers are compared on one base and one surface; considered the unpatched `BASE` with an outside timer, which gives neither the patch areas at a kill nor the 450 s count. `run.sh split hex barrel lens1 cooke1` prints `hex / split: 5.6 s, NodeCap 601, nodes at 450 s -, at 900 s -, patch area gmsh:3 1.043x, others 1.000x; does not meet go` | `<folder>/fb_probe.rs` (+ `split.cmd`, `split.deps`, the README's row) | O3 re-run; stop: none of the runs' outcomes (records, never signals); a probe failure to print a kill's record is fixed in the item | [#2322] |
| [#2325] | The Verdict and the escalation: a "Frozen boundary" section appended to doc 14 (O4's fields; the hypothesis; the three tables; go, no-go or mixed on rule v2 with the improvement pass ([#2336]), with what sets the failing inputs apart; lens 1 and the hex prism under v1 beside v2, and the size cause of lens 1's v1 exception; that a v2 go means the run ends valid with the boundary unchanged, not that the interior is at size or well regularised (the min dihedral beside Gmsh's, the node ratio and the size distribution stand beside go); a slow kill named apart from a hung one; that a go does not clear [#1878]; what stays unrun); per input one image of the frozen result coloured by `exception`, drawn with `tools/render/render.py <input>-frozen.vtk <folder>/<input>-frozen.png --cell exception` and committed in `<folder>` (a killed run has no mesh: its kill record stands in); a dated line in `11-quirks.md` ([#2302]); the Verdict comment on [#2233] and a link to the split-on table on [#1878] and [#2222]; one escalation as O4 says, which carries the user's direction for `Volume-mesher`'s scoping: shape and fit first, size a soft target (a continuous penalty) | forced (the row's exit: the Verdict comment on [#2233], the section appended to doc 14 and its escalation; `workflow.md`, Escalations: Context leads with an image drawn from the real artifact, and `tools/render/render.py` is the repo's renderer) | `agent_docs/knowledge/14-refinement-planar-walls-study.md`, `agent_docs/knowledge/11-quirks.md` (+ the images in `<folder>`) | full `scripts/check.sh` green (the site build); stop: the user's answer | [#2336], [#2324] |
| [#2344] | Doc 14's "Frozen boundary" section, five corrections from review M2 round 1 (findings 1, 4, 5, 6, 7): the barrel's go is the pass's added tets diluting a fixed 1237-tet exception (7.0% of 17642 before); multi-face removal beyond 2-3 flips was not built; the wall times include the before-measurement; the hex's τ and band are against the 5 mm cap; the surface table regains #2321's "Min angle after `recover`" column | forced (the review's findings, each with its fix stated) | `agent_docs/knowledge/14-refinement-planar-walls-study.md` | full `scripts/check.sh` green (the site build) | [#2325] |
| [#2345] | Doc 14's "Wall times" bullet gives the after-improvement seconds (before-measurement and pass: 5.1, 39.1, 53.4, 10.2 s), from review M2 round 2 | forced (the review's finding, its fix stated) | `agent_docs/knowledge/14-refinement-planar-walls-study.md` | full `scripts/check.sh` green | [#2344] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| `recover` or `restore` changes a Gmsh surface (Steiner points, flips, a flat face re-triangulated) | that input's boundary is no longer Gmsh's, and the run tests another surface | the surface table and each frozen record print the differing triangles and the smallest angle after; a Steiner point or an angle under 11.5° is the course check's switch signal |
| `refine`'s `max_edge` is a strict maximum on tets while Gmsh's size is a target, so the interior is denser than Gmsh's and tets on boundary edges near the size fail the bound on their interior edges | a run ends near the cap, or the exception fills, for a reason that is the size rule's, not the boundary's | the node ratio to Gmsh's and the exception's split by cause (radius-edge, size only) are in every record; the Verdict names the cause; fired on lens 1 in M1 (18.3%, all size only) and answered by rule v2 |
| Rule v2 has no size bound, and radius-edge does not see slivers | a go says nothing about a coarse interior or slivers (lens 1 v1: min dihedral 0.1°, Gmsh's 13.5°); nodes may fall below Gmsh's | every v2 record prints the min dihedral beside Gmsh's, the node ratio, the size distribution and the interior points inserted beside go, and the Verdict says what a go does not mean; answered by rule 7 and the 15° bar ([#2336]) |
| The improvement pass cannot reach 15° next to a frozen boundary | an input fails go on shape, for a reason that is the frozen surface's | the record splits tets under 15° by place (boundary face, boundary node, neither) and the Verdict names it; that is a finding for `Volume-mesher`, not a stop |
| A converging run is slow (whole-mesh scans per point) and is killed at 900 s | a kill reads as a hang | the node count at 450 s and 900 s is in every record; a kill still growing is named slow in the Verdict |
| The watcher cannot read a kill's patch areas while the driver is inside a hang | a split-on kill has no area record | the patch publishes the areas at most once a second, so the watcher prints the last published ones and the publishing does not move the timings |
| The patch changes the split path by accident | the split-on record is not the merged `refine`'s | the patch deletes no line of `refine.rs` (`git apply --numstat`), and the crate's named targets pass on the patched copy (O3) |
| The frozen patch moves the boundary by accident | a go that proves nothing | the boundary check on every run that ended `Ok` (O2) |
| A patch stops applying when plan [#2278] lands | a re-run fails | `run.sh` pins `BASE`; re-runs use it |
| 900 s on this Mac is not 900 s on a MacMini | results read against AB's are off | the record names the machine and wall time; the 900 s is a hang guard, the node cap ends growth |

## Change log

- 2026-11-20 draft from row Frozen-boundary-spike (already pinned to Isaacs-MacBook-Pro: `21de812`, redefined
  `36b771d`; no pin commit made, and this host is not on the `Director:` line).
- 2026-11-20 round 1 (user): issues "Absorb [#2302]", everything else related; the frozen driver's size rule
  "Interior edges only"; the size control "No control run" (the node ratio to Gmsh's is in every record, and a
  `NodeCap` end names it in the Verdict).
- 2026-11-20 critique (plan critic, on Fable; the draft was written while this session ran on claude-opus-5-5, and
  the session's model changed to claude-fable-5-2 before the findings were applied), 10 findings. Applied: rule 0,
  `restore` runs as merged and the frozen boundary is checked against what the driver receives, and every `Err` is an
  end that does not meet go (1); the surface table and the frozen record show what `recover` and `restore` changed,
  by differing triangles, moved nodes and the angle after (2, in part); one process per input, records in files,
  `run.sh summary`, and a killed run's record standing in for its image (3); the suite on the patched copy names its
  targets and the patch deletes no line (4); the node count at 450 s and 900 s in the frozen record, a slow kill named
  apart from a hung one (5); the exception split by cause, and the input-derived exception measured on Gmsh's surface
  (6); the counters published at most once a second (7); lens 1 runs frozen in M1 and joins the switch signal (8);
  the images through `tools/render/render.py` (9); `radius_edge` copied, the nodes compacted (10); one `Driver` with a
  `frozen` field in place of a parallel loop, and the frozen-runs cell's alternative replaced (Approach). Rejected: a
  count of differing triangles as a switch signal (2), because a flat face re-triangulated on the same nodes is not
  evidence against the approach; the signal is the angle after `recover` under 11.5°, the row's own floor. No cell is
  contested.
- 2026-11-20 approval (user): "Approve": 4 outcomes, 6 items in 2 milestones (the row sized 5: the harness and the
  surface table are two items), the Non-goals and the acceptance tests and oracles as one batch; plan issue [#2319],
  items [#2320] to [#2325].
- 2026-11-21 review M1 round 1 (code-reviewer): 0 blocking, 4 backlog. Findings 1, 3 and 4 (all `fb_probe.rs`) are pulled
  into M1 as one item, [#2329]. Finding 2 (fold the patch's frozen branches into the merged bodies) is optional and is
  backlog [#2330]. Items: 7 of the cap of 12.
- 2026-11-21 [#2329]'s worker found `run.sh surfaces` failing to compile since `b222169`: `fb_probe.rs` imports
  `refine_frozen` and `NODES`, which only `frozen.patch` adds, and `surfaces` applied no patch. `surfaces.deps`
  (`frozen.patch`) is added to [#2329]'s Files: a one-line `.deps` file rides with the item that needs it, and the patch
  changes no decision of `recover`, so the surface table is unchanged.
- 2026-11-21 review M1 round 2 (code-reviewer): 0 blocking, 3 backlog, all small and named in `fb_probe.rs` and the
  README, pulled into M1 as one item, [#2334]. Items: 8 of the cap of 12.
- 2026-11-21 review M1 round 3 (code-reviewer): 0 blocking, nothing pulled in (backlog [#2335]: a clippy lint that
  matters only if the probe moves into a crate); M1 ticked.
- 2026-11-21 course check M1 planned (user): amend. Report (course-reviewer, two passes): amend; the switch signal fired
  on lens 1 (exception 18.3%, all size only, 97.6% touching the frozen boundary). The user's direction, asked for a
  slack factor: "Why have a hard cap on edge length? Could we instead make a penalty function that is more continuous?
  Picking an arbitrary size multiple seems prone to errors. I would rather prioritize getting the geometry to fit well
  and be regularized than have it all meet some length constraint. Run a course check on this." A second course check
  (two passes) on that direction: amend, rule v2 (no size bound in the frozen driver; size recorded, not thresholded;
  the continuous penalty to `Volume-mesher`'s scoping). The user: "I want to remove the driver changes from the kill
  criterion. Apply as written." M1 accepted as built. Applied: rule 4 v2, the hypothesis's gloss, [#2323] rewritten
  (all four inputs on v2), [#2324] unchanged (merged `refine`), [#2325] reports v1 beside v2, the Non-goals, the
  kill row (driver changes not counted; the roadmap row likewise), Risks. Items: 8 of the cap of 12.
- 2026-11-21 [#2323]'s v2 records: 3 of 4 meet go (barrel 7.01%, 1236 of 1237 input-derived), min dihedral 0.1° to
  0.8° against Gmsh's 11° to 15°. The user: "If the plan doesn't define a well-shaped volume mesh, what is its point?
  Isn't the whole point of refinement to produce well behaved and regularized meshes, including the volume?" Asked,
  "Yes, add both": go gains the 15° bar (R6's) on every tet outside the exception, and the improvement pass is
  added as [#2336] (rule 7). `constrained_delaunay`: "Record it, don't require". The 15° scope: "Outside the
  exception". Reading Gmsh's papers is allowed (the user; ADR-0002 bars source, not papers). The Non-goal that left
  R6's 15° to `Volume-mesher` is struck. Items: 9 of the cap of 12.
- 2026-11-21 the user supplied Geuzaine and Remacle (2009), Ollivier-Gooch (AIAA 98-0218) and the GRUMMP user guide's
  algorithm chapters, to read and cite (papers and documentation; ADR-0002 bars source, and GRUMMP's licence bars its
  code). Ollivier-Gooch's 3D results with the boundary fixed keep the overall minimum dihedral at 3.8° to 10° (tets
  with all four vertices on the boundary are immune to smoothing), against 18.4° inside. Asked whether the 15° bar
  covers those tets: "Keep it on all". [#2336]'s record splits both; the bar covers every tet outside the exception.
- 2026-11-21 review M2 round 1: 0 blocking, 8 backlog. Findings 1, 4, 5, 6 and 7 (doc 14 corrections, small and in a
  file M2 changed) pulled into M2 as [#2344]; 2, 3 and 8 filed as [#2341], [#2342], [#2343]. Items: 10 of the cap of 12.
- 2026-11-21 review M2 round 2: 0 blocking, 1 backlog (the Wall times bullet), pulled in as [#2345]. Items: 11 of the
  cap of 12.
- 2026-11-21 review M2 round 3: 1 blocking (doc 14's Wall times parenthetical), CR [#2346] accepted, fixed with plan row
  [#2345]'s wording. Breaker (counts 1, 1, 1) asked: "continue" (the user). Items: 11 of the cap of 12.
- 2026-11-21 review M2 round 4: 0 blocking, CR [#2346] resolved; M2 ticked. M2 demo (PR comment): "go" (the user).
- 2026-11-21 O4's escalation, the surface source ahead of `Volume-mesher` on the go: "inhouse" (the user): a new row
  ahead of `Volume-mesher` for an in-house surface source, its first item the cut angle-limit run on `rumi-mesh-surf`
  (roadmap review 2026-11-20 finding 1), carrying the user's direction (shape and fit first, size a soft target, a
  continuous penalty); `/roadmap` writes the row. Offered `gmsh` (recommended, the measured path) and `stop`.
- 2026-11-21 plan end: `CLAUDE.md`'s commands re-verified (`scripts/check.sh` through `scripts/push.sh`, green on every
  push; `cargo test --workspace` inside it; `rumi tools` lists the tools); none changed in this plan. Status done.

[#1178]: https://github.com/ELEOptics/rumi/issues/1178
[#1565]: https://github.com/ELEOptics/rumi/issues/1565
[#1772]: https://github.com/ELEOptics/rumi/issues/1772
[#1774]: https://github.com/ELEOptics/rumi/issues/1774
[#1791]: https://github.com/ELEOptics/rumi/issues/1791
[#1829]: https://github.com/ELEOptics/rumi/issues/1829
[#1859]: https://github.com/ELEOptics/rumi/issues/1859
[#1878]: https://github.com/ELEOptics/rumi/issues/1878
[#1901]: https://github.com/ELEOptics/rumi/issues/1901
[#2222]: https://github.com/ELEOptics/rumi/issues/2222
[#2229]: https://github.com/ELEOptics/rumi/issues/2229
[#2230]: https://github.com/ELEOptics/rumi/issues/2230
[#2233]: https://github.com/ELEOptics/rumi/issues/2233
[#2234]: https://github.com/ELEOptics/rumi/issues/2234
[#2241]: https://github.com/ELEOptics/rumi/issues/2241
[#2242]: https://github.com/ELEOptics/rumi/issues/2242
[#2249]: https://github.com/ELEOptics/rumi/issues/2249
[#2278]: https://github.com/ELEOptics/rumi/issues/2278
[#2302]: https://github.com/ELEOptics/rumi/issues/2302
[#2319]: https://github.com/ELEOptics/rumi/issues/2319
[#2320]: https://github.com/ELEOptics/rumi/issues/2320
[#2321]: https://github.com/ELEOptics/rumi/issues/2321
[#2322]: https://github.com/ELEOptics/rumi/issues/2322
[#2323]: https://github.com/ELEOptics/rumi/issues/2323
[#2324]: https://github.com/ELEOptics/rumi/issues/2324
[#2325]: https://github.com/ELEOptics/rumi/issues/2325
[#2329]: https://github.com/ELEOptics/rumi/issues/2329
[#2330]: https://github.com/ELEOptics/rumi/issues/2330
[#2334]: https://github.com/ELEOptics/rumi/issues/2334
[#2335]: https://github.com/ELEOptics/rumi/issues/2335
[#2341]: https://github.com/ELEOptics/rumi/issues/2341
[#2342]: https://github.com/ELEOptics/rumi/issues/2342
[#2343]: https://github.com/ELEOptics/rumi/issues/2343
[#2344]: https://github.com/ELEOptics/rumi/issues/2344
[#2345]: https://github.com/ELEOptics/rumi/issues/2345
[#2346]: https://github.com/ELEOptics/rumi/issues/2346
[#2336]: https://github.com/ELEOptics/rumi/issues/2336
