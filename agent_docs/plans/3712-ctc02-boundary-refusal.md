# Plan #3712: Why the last check refuses NIST ctc_02 ap203 at size 0.035

Status: done 2027-01-02
Branch: `plan/3712-ctc02-boundary-refusal` PR: #3715 Depends on: none Roadmap: `agent_docs/roadmap.md`, row BG
Course check: none — one milestone that writes a record, no production code. Switch signal: two probe runs end with the differing triangles not traced to a step (kill criterion BG), or the first probe run's early checks pass while the plain run refuses

## Problem

A user who meshes NIST ctc_02 ap203 with the in-house mesher at 0.035 of its diagonal (40.8 mm) waits about 1,000 s and is then refused: the volume
mesh's boundary is not the surface it started from. The check fails closed, so no wrong mesh gets out, but nobody knows which triangles differ or which
step changed them. This row finds out and proposes the fix; it changes no code.

## Ground truth

Read on 9a27be87 (2027-01-02, MacMini1). #3694 has no comment and no branch names it, so nobody has posted a diagnosis.

- **The steps.** `told_volume_of` (`crates/rumi-mesh-inhouse/src/lib.rs`) runs `split_to_recover` (recovery, then the restoring step's wall swaps, up to
  6 more times while a wall quad is too far off the true surface, then the refinement), then `improve`, then `check_boundary_within`.
- **The boundary is final before the refinement.** The refined mesh's boundary is a copy of the patches the wall swaps left (`carved` and `restore_walls`,
  `crates/rumi-mesh-tet/src/refine.rs`), never read back from the tets, and `improve` keeps it (#3226, #3463). So the check can be put the same question right after recovery (`Recovered::patches`) and again after the wall swaps
  (`Restored::walls`), without the refinement and `improve`. The last check still has to agree, which the plain run shows.
- **The error's text has one source.** `... split at recover's points` comes only from `unsplit` returning `None` with no put-back limit reached. `unsplit`
  takes recovery's added points newest first and merges each one's triangles back. It gives up at a point that has neither 4 triangles (2 on a
  flat patch's outline) nor wall swaps that lead there (`unswap_at`), whose triangles do not pair up or do not follow the patch's outline, or that lies over
  `PLANAR_SNAP` off its edge; also at a boundary triangle with a node past recovery's. So the cause is at one of the added points (55 on #3694) or at such a
  triangle, and the first thing to learn is which exit, and where.
- **Two known false refusals have this shape:** #3303 (two legal wall swaps at one point, its second case still open after #3342's search over orders)
  and #3248 (a one-triangle patch split on two edges). Neither has been seen on a measured part.
- **Earlier cases.** #3293 and #3463 were traced this way, by running the check after each step; #3293 was the check's fault, not the mesh's.
- `rumi-mesh-score dump` writes the surface, and `one dump-at` meshes that alone, without the STEP stage. That surface is the one before
  the true-surface splits, and `dump-at` makes none, so its one round needs no STEP file; it refuses too (below).
- **Main still refuses it, and the surface alone shows the same.** Release build of 9a27be87, two runs at once on a busy Mac, default settings:

  | Run | Result | CPU (user) | Wall | Peak memory |
  | -- | -- | -- | -- | -- |
  | `rumi-mesh-score one step fixtures/fetched/nist/nist_ctc_02_asme1_ap203.stp 0.035 alone` | `refused:boundary`, #3694's message word for word | 1,086 s | 2,083 s | 5.4 GB |
  | `rumi-mesh-score dump <the part> 40.846664490506456 <prefix>` | one surface, a 25.5 MB file | 36 s | 99 s | 0.3 GB |
  | `rumi-mesh-score one dump-at <prefix>-0.txt 40.846664490506456 alone` | `refused:boundary`, the same message | 476 s | 570 s | 4.4 GB |

  Not known: whether both are refused at the same point.

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | #3694 names the boundary triangles that differ, the step that changes them, and the commands that show it | given the part at 0.035 on main / when it is meshed plainly, and with the probe that asks the check after recovery and after the wall swaps / then the plain run's refusal is on record; the record gives the added point, its triangles with their tags and coordinates, and the first step after which the check refuses; and with that step's change put back by hand on the saved boundary, the check passes | metamorphic the same check on the same boundary, with and without the one change; measurement the runs, repeatable from `record.md` | by hand, `record.md`; the comment on #3694 |
| O2 | The user can choose the fix row from the PR | given the cause / when the PR is read / then it says whether the mesh or the check is wrong and why, which open issue it is (#3303, #3248 or neither), and the fix row's scope, files and smallest failing input, or why there is no fix row; the PR's diff has no file under `crates/` or `fixtures/`; and the full `scripts/check.sh` is green on its head | property `git diff --stat origin/main...HEAD -- crates fixtures` prints nothing, and the gate's exit status; closed-form on the smallest input, a few nodes whose right answer is read off the coordinates | by hand, `record.md`; the PR's "For the roadmap" |

## Non-goals

- The fix. `crates/rumi-mesh-inhouse/src/lib.rs` is also edited by plan #3571 (row AY), and the row says no file under `crates/`. Next row, after that merge.
- Running the check before the refinement in the product (#3226): a code change. The record gives the time it would have saved here.
- A repro committed to `fixtures/repro/`: it would need `tests/repro.rs` to read it, under `crates/`. It goes with the fix.
- The part's angles (1.9 to 10.7 degrees at every size) and the two nodes 0.00009 mm apart: #3693, the user's lane. The record only says whether the
  refused point is near them, (244.15, 71.33, -167.47) mm.
- Other parts and sizes, except a search for a faster input.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #3694 | related | gets the diagnosis as a comment; stays open until the fix |
| #3303, #3248 | related | if the cause is one of them, a comment there says so |
| #3226 | related | see Non-goals |
| #3693, #3672 | related | the lane's; not the cause as far as known (#3694 is refused with and without #3672's rule) |

## Constraints and assumptions

- No file under `crates/` or `fixtures/` changes, and no existing assertion. The probe is a patch applied in a scratch clone in `$TMPDIR`; its text is kept
  in the plan's folder. The clone costs one release build under `nice`, and has no `fixtures/fetched/` (ignored by git), so runs there take the part by the
  main clone's absolute path.
- An instrumented run, for kill criterion BG, is one run of the dump or the part with the probe. Reading a saved boundary again is not one: it takes seconds.
- Assumption: the check run early refuses at the same point as the last one. The first item compares the message with the plain run's. If the early check passes,
  the second run goes to the end on the dump and compares the boundary after the refinement and after `improve` with the one before; the part is then not confirmed, and the record says so.
- The Mac is shared and busy: runs go one or two at a time under `nice`, and CPU time is recorded beside wall time.
- Independent of plan #3571 (row AY, PR #3593): no shared file but `agent_docs/roadmap.md` and the append-only `11-quirks.md`.

## Decisions

No ADR, no core change, no new dependency. If the fix needs a change to spec E4-09's text, the PR says so and the fix row's plan carries the CR.

## Milestones

### M1: The differing triangles and the step on record ✅ done 2027-01-02 GitHub: `P3712 M1: The differing triangles and the step on record`

Demo: open `record.md`: one picture and one table show the added point, its triangles before and after the step that changes them, and the check's answer with that
change and without it; then the PR's "For the roadmap", which proposes the fix row. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3713 | Spike: the refusal on main, and its cause. The plain run is Ground truth's, run again only if main has moved under `crates/`. The probe (a patch on `rumi-mesh-inhouse`'s `lib.rs`) asks the check after recovery and after the wall swaps in each split round, the last round being the one that counts; prints which `None` of `unsplit` or `unswap_at` gave up, the point and its live triangles; saves the last round's surface (in `to_dump`'s format, so `one dump-at` can run it alone), the nodes and both boundaries; and stops before the refinement. It runs first on the dump, which has one round and no STEP stage, then on the part, to see whether the point is the same. A scratch test in the patch (`cargo test --release -p rumi-mesh-inhouse <name>`) reads them back, puts the suspect change back and asks the check again. The cause goes on #3694 and in `11-quirks.md`. Timebox: two probe runs (kill criterion BG) | ask the same check between the steps and save its input, because one run then serves every later question in seconds; considered logging inside the last check only, which costs about 1,000 s a try and cannot say which step made the change; considered a scratch program on `rumi-mesh-tet`'s public calls, which cannot reach the check, private to `lib.rs`. `nice target/release/rumi-mesh-score one step <main clone>/fixtures/fetched/nist/nist_ctc_02_asme1_ap203.stp 0.035 alone` prints one JSON line with `"outcome"` and `"detail"` | `agent_docs/plans/3712-ctc02-boundary-refusal/record.md`, `.../probe.patch`, `agent_docs/knowledge/11-quirks.md` | none, a spike: the record's table, each cell from a logged run, and the comment on #3694 | none |
| #3714 | Spike: the smallest input and the proposal. The same failure from a few hand-written nodes (the point's own triangles, as #3303 and #3463 have), and, if they do not show it, the dump cut down around the point; the mesh or the check named as wrong; the picture, drawn from the saved triangles; the comment on #3303 or #3248 if it is that; the fix row in the PR's "For the roadmap". Timebox: no run of the whole part but one to confirm | start from the unit tests of #3303's and #3248's shapes in `lib.rs` and cut the saved boundary down to the triangles around the point, because the check is pure and reads only those; considered `tools/shrink/`, which re-meshes the part on every try and is limited to 120 s each by default, used only if the cause is in recovery itself | `.../record.md`, `.../probe.patch` (the scratch test), `.../point.png` | none, a spike: the scratch test's name, the input's nodes and the check's message in the record | #3713 |
| #3717 | Correct the quirks entry of #3713: two changed diagonals that share a point (#3303's second case), not #3248's own example (CR #3716) | edit the entry in place because it is not on main yet; considered appending a correction, which would put a wrong entry and its correction on main together | `agent_docs/knowledge/11-quirks.md` | none, prose: read against `record.md` | #3714 |
| #3721 | The record gives #3693's tiny edge as what sets this refusal off, and the fix row an exit test that only the fix can pass (CR #3719); the triangle count corrected | name the twelve-node input and the boundary with both nodes present because the part meshes once #3693 changes, with no fix; considered "the part meshes at 0.035", which that change alone would pass | `.../record.md` | none, prose: read against the comment on #3694 | #3717 |
| #3722 | The replay script and the one-diagonal cases kept with the record | commit the one script the "same surface" table needs because the verdict rests on it; considered committing every analysis script, most of which back no figure | `.../replay_all.py`, `.../probe.patch`, `.../record.md` | `probe_two_quads_on_the_other_diagonal` with B alone and C alone; the script's counts | #3721 |
| #3723 | The fix row's "Done when" says where the boundary with both of #3693's nodes comes from: the saved one, or 9a27be87 and the record's commands | name the commit because main loses one of the two nodes once #3693 lands; considered committing the saved boundary, a large file the fix row can make again | `.../record.md` | none, prose: read against the record's commands | #3722 |

Each spike is one worker run; what it has not measured by then goes in the record as not measured.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The early check passes and only the last one refuses | the refinement or `improve` changes the boundary, against their specs | the second probe run goes to the end with the check after each step; that is a bigger finding, and the record says so |
| The dump and the part are refused at different points | two causes, or one cause twice | the record has both; the part's is the row's answer |
| Two probe runs do not trace it | kill criterion BG | what is known goes on #3694 and the user is asked |

## Change log

- 2027-01-02 headless: planned from row BG, one milestone of two spikes; the boundary is final before the refinement, so the probe stops there (row: Choose, add or reorder rows).
- 2027-01-02 headless: reading a saved boundary again is not counted as an instrumented run for kill criterion BG (row: Choose, add or reorder rows).
- 2027-01-02 headless: the oracles are the row's exit criterion, with the put-back test added so that the step is shown and not inferred (row: Choose, add or reorder rows).
- 2027-01-02 critique on fable: 13 findings, 4 blocking, all applied but one half: the exits of `unsplit` in full (1), the part's absolute path (2), the last split round's surface saved (3), which round counts (4), the boundary's copy cited (5), the scratch test's command (6), the full gate in O2 (7), the patch in #B's files (8), one plain run (9), another refusal as a risk (10), the comment and quirks entry in the first item (11), timeboxes (12), the build's cost (13). Not applied: `one step ... alone` needs no runs folder, as the plain run shows. Both of its Approach alternatives are in the cells.
- 2027-01-02 headless: the refusal reproduced on main before approval, on the part and on its surface dump; the probe starts from the dump (row: Choose, add or reorder rows).
- 2027-01-02 headless: plan approved, the acceptance tests and their oracles with it (row: Choose, add or reorder rows).
- 2027-01-02 headless: CR #3716 accepted, a stale quirks entry from #3713; its fix is #3717 in M1 (row: not Core, decided by the orchestrator).
- 2027-01-02 headless: review M1 round 1, 2 blocking: CR #3719 accepted (its fix is #3721), CR #3720 accepted and done by a comment on #3694 (row: not Core, decided by the orchestrator).
- 2027-01-02 headless: backlog #3722 into M1 (row: milestone acceptance within the plan).
- 2027-01-02 headless: review M1 round 2, 0 blocking; backlog #3723 into M1 (row: milestone acceptance within the plan).
- 2027-01-02 headless: review M1 round 3 says 0 blocking, nothing pulled in; CRs #3716, #3719 and #3720 resolved.
- 2027-01-02 headless: M1 accepted; every oracle is a machine's: the same check passes with one diagonal put back and refuses with both changed, and the diff has no file under `crates/` or `fixtures/` (row: milestone acceptance within the plan).
- 2027-01-02 headless: nothing to catch up, `origin/main` (9a27be87) is an ancestor. `CLAUDE.md` commands re-verified: the gates, `scripts/push.sh` and `rumi tools` ran, Gmsh 4.15.2 imports on the venv's `PATH`, `ccx`, cargo-deny 0.20.2 and `uv` are present, hooks path `.githooks`, and the named scripts, servers and docs exist; `scripts/setup.sh` and the Onshape script were not run.
- 2027-01-02 headless: Status done, row BG marked done in the roadmap (row: milestone acceptance within the plan).
- 2027-01-02 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
