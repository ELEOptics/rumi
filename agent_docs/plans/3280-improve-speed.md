# Plan #3280: improve-speed, exact speed-ups of the in-house volume mesher's improvement pass

Status: approved 2026-12-15
Branch: `plan/3280-improve-speed` PR: (opened with this commit) Depends on: none Roadmap: `agent_docs/roadmap.md`, row improve-speed
Course check: M1 — M1's baseline spike counts how often a tet's insertion fails again with nothing around it changed, the premise of M2's retry memo, the plan's largest and least certain cut. Switch signal: on stc_08 ap242-e3 and triplet-2816, under 30% of round k's failed `try_insert` calls are on a tet (same id, same node bits) that also failed in round k-1 (then M2's memo would save little and is cut)

## Problem

With (A') (row restore-flatten, CR #3223: `recover_split`'s split rounds), refinement completes on the four
restore-flatten parts (nist ftc_08 rc, ftc_08 ap242-e2, stc_08 ap242-e3, stc_10 ap242-e2), and E4-09's `improve` then
runs past 3 CPU hours on each. A sample of stc_10 puts 90% of the time in the insertion pass's `try_split`, 78% in the
smoothing search it runs on each trial point, and most of that in `dihedrals` (six `acos` per tet). The restoring step
also runs twice per solid (248 to 272 s on ftc_08 and stc_08, 2,151 s on stc_10). Cut that time with every mesh
exactly as it is, and measure it before and after (the row's Exit).

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | Every in-house mesh is bit for bit what it was before the row's speed-ups (the row's "a hash that moves stops the row") | Given triplet-2816's surface dump (`fixtures/repro/triplet-2816.txt`, the one committed fixture that runs split rounds, refinement and an `improve` that inserts); when `rumi_mesh_inhouse::mesh_surface` meshes it at 5 mm; then the FNV digest of its node bits and tets equals the value recorded at the plan's base head 9ebbdfb5. And the 2 mm and 5 mm tube digests, the committed tier and `triplet_2816_meshes_with_split_rounds` pass unchanged | fixture `fixtures/repro/triplet-2816.txt` meshed at base head 9ebbdfb5 (metamorphic: the same input before and after the speed-ups); the existing digests and tier as recorded | `rumi-mesh-score/tests/improve_identity.rs::triplet_2816_meshes_as_at_the_base_head` |
| O2 | The restoring step runs once per solid on the in-house path | Given `recover_split` results that cover each branch of `restored` (a jittered grid box whose restore flips nothing, one whose restore flips, triplet-2816 after its split round); when `refine_frozen_sized` refines each with the restore `recover_split` carried and with the restore run again (test toggle); then the two `Frozen` results are equal bit for bit (nodes, tets, exception, `received`, `restore_flips`), each fixture asserts the branch it hits, and with the carried restore the restoring step runs once per solid (test-only call count) | metamorphic: with and without the carried restore | `rumi-mesh-tet/src/refine.rs::tests::the_carried_restore_refines_as_a_second_restore` |
| O3 | `improve` does not smooth a trial point it has already seen fail with nothing around it changed | Given the jittered grid box refined at 1.5 mm (the fixture of `improve_with_the_floor_does_what_it_does_without`), with at least one memo hit asserted; when `improve` runs with the retry memo and without it (test toggle); then the meshes and `Ops` are equal bit for bit, and the memo run smooths fewer new vertices (test-only count); and a failed `try_insert` gives the same result after its nodes' stars are permuted | metamorphic: with and without the memo, and under a permutation of the stars; property: the count is lower | `rumi-mesh-tet/src/improve.rs::tests::a_failed_insertion_is_not_smoothed_again` |
| O4 | Each speed-up's time, and each stage's time on the four parts, measured before and after | Each speed-up item: the 5 mm tube and the triplet's largest solid at 1.5 mm, `improve` replayed before and after, completed CPU seconds (as 31e429d2 recorded). The four parts: fetched (`tools/corpus/fetch.py`), each meshed alone by the `solids` example with `--band` at the size `rumi-mesh-score` gives it (its entry's `size`, a twentieth of the bounding-box diagonal), under an 8 CPU-hour limit each, at 9ebbdfb5 and at the plan's head; each stage reached prints its wall seconds, `/usr/bin/time -l` gives the run's CPU seconds, the load is recorded | measurement `rumi-mesh-inhouse --example solids`, release, MacMini2 | the items' and the measurement spikes' issue comments; the table in the row's cell at row end |

## Non-goals

- A faster mesh that differs (graded interior size, an `improve` stopping rule): row graded-size, held for the user.
- Making the four parts finish within a budget: the row's Exit is the measured time, not a budget (the budget is the user's).
- Other `restore` call sites (`refine`, the non-frozen driver; `refine.rs` lines near 1444, 1775 and 1803): not on the in-house path's profile.
- Caching dihedrals per tet: rejected in 31e429d2's commit (memory on million-tet meshes, and an invalidation scheme); next plan if the M2 measurement points there.
- #2242's whole-mesh work in `refine`'s boundary splits: the frozen driver never splits the boundary.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #2242 | related | `refine`'s boundary splits; the frozen driver used here splits none |
| #3223 | related | CR (A') of row restore-flatten, whose `recover_split` this plan reads; its open E4-09 question is not touched |

## Constraints and assumptions

- The row's first candidate is done: 31e429d2 (on main) stops reading a star once a smoothing candidate cannot win,
  measured 5 mm tube 8.1 to 3.1 CPU s, the triplet's largest solid 17.9 to 8.9; it is in the base head 9ebbdfb5,
  so the baseline (O4) already includes it, and the row's ">3 CPU h" was measured before it.
- Exactness is bit for bit, never "close": a speed-up whose equivalence test cannot be made bit for bit stops its item
  (the row: a hash that moves stops the row, the user's call).
- `acos` is monotone on this platform's libm, so `PI - acos(min cos)` is `min(PI - acos(cos))` bit for bit: the one-acos
  item's property test checks it on generated tets (degenerate, flat and near-flat included) before the item claims it.
- A failed `try_split` is not a no-op on the structure: its undo removes the ring's tets and revives them, which moves
  their ids to the end of every `star` and `face` list they are on (an invalid try reorders nothing). The `star`
  order feeds later choices (`ring_tets` fixes the order of a kept split's new tets and of `ring`'s walk, so
  `plan_removal`'s indexing and ties); the `face` order does not (`plan_flip23` gives the same tets either way). So the
  retry memo replays the undo's reordering for each try that was valid, and skips nothing else but the smoothing.
- The outcome of a `try_insert` on a tet is a function of the sets of tets of its six edges' rings and their nodes'
  positions, not of the lists' order (the mins are folds, `smooth`'s link is a `BTreeSet`, and `star_q_at`'s early exit
  returns only values the caller rejects); the node cap is checked before it. So the memo's stamp tracks star
  membership and positions, not order: a node's stamp is bumped when it moves (with its link, which `smooth` already
  computes) and when a kept operation adds or removes a tet on it; the undo and the replay bump nothing. Every edge of a
  tet has its ends among the tet's four nodes, so the memo checks those four stamps.
- `restore` is deterministic: its only hash iteration feeds a sorted list or a `BTreeSet` (`restore.rs`,
  `interior_edges` and `Faces`), so `stuck`'s restored copy is what `restored()` would compute.
- The fetched NIST files are not on MacMini2: the measurement items fetch them (`python3 tools/corpus/fetch.py`).
- The four-part runs outlast one 4 h tool call: each is started with `nohup`, its own log, and polled from foreground
  calls. A run killed at the limit records the last stage it finished and the limit, a lower bound; the per-speed-up
  times on the tube and the triplet are the completed figures.

## Decisions

- Relies on: ADR-0007 (exact predicates: the memo and the carried restore make no new topological decision), ADR-0011
  (tests immutable: only new tests), spec E4-09 (`improve`) and E4-08 step 1 (the restoring step), as amended by
  CR #3223; ADR-0078 (triplet-2816 meshes).
- No ADR, no spec change: every output is unchanged, and `Recovered`'s new field is `pub(crate)` (its `store` already is,
  so no caller outside `rumi-mesh-tet` builds one).
- Core changes: none.

## Milestones

### M1: the restoring step once, one `acos` per tet, and a profile of the parts GitHub: `P3280 M1: restore once, one acos, baseline`

Demo: `cargo test -p rumi-mesh-score --test improve_identity`, O2's test and the tube digests green; #3283's profile and the repeat-failure share (course check) beside stc_08's stage times at M1's head. Proves: O1, O2,
O4 (before and M1's cuts).

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3281 | O1's acceptance test, live: triplet-2816's digest recorded at 9ebbdfb5, the `fnv` and `digest` of `rumi-mesh-inhouse/tests/identity.rs` copied (they are private to that test) | live, not skipped, because it pins the base head's mesh and cannot fail first, and skipping it would take the row's stop condition out of the gate for exactly the commits it guards (the exception to `workflow.md`'s TDD skip-first rule, logged); a bit digest because "unchanged" means bit for bit; considered asserting counts only, which a reordering would pass | `crates/rumi-mesh-score/tests/improve_identity.rs` | `improve_identity.rs::triplet_2816_meshes_as_at_the_base_head` |  |
| #3282 | The `solids` example runs the production path and times each stage: `recover_split` with `RESTORE_SPLIT_ROUNDS`, then `refine_frozen_sized`, then `improve`, one line per stage as it ends; its header rewritten to match | an example because it already meshes each solid alone and prints a record, not a gate; considered a `rumi-mesh-score` subcommand, which would put timing into the scorer's child protocol. `cargo run --release -p rumi-mesh-inhouse --example solids -- <file.stp> <h> --band` prints `<name>: recover_split 12.3 s`, `<name>: refine_frozen_sized 45.6 s`, `<name>: improve 789.0 s`, then its summary line | `crates/rumi-mesh-inhouse/examples/solids.rs` | the example on `fixtures/step/triplet.step 1.5 --band` prints the three stage lines and the summary counts it printed before |  |
| #3283 | Profile where the four parts' time goes (spike, rescoped by the user 2026-12-16): at the plan head, a release `solids` build with debug symbols on ftc_08 rc (or stc_08 ap242-e3), sampled with `/usr/bin/sample` several times in the slow stage, flamegraphs attached; which stage and call paths take the time, whether that much work is expected for the part at its size (scratch-build counts, not committed), and what to cut; plus the first run's data (two parts at the 8 CPU-h limit in `refine_frozen_sized`, the repeat-failure share) | forced (the first run found the time in `refine_frozen_sized`, not `improve`, so the plan's premise needs a profile before M2); considered finishing the four-part baseline, 20 more hours to confirm a lower bound the limit already gives | issue comment | none (measurement) | #3282 |
| #3284 | One `acos` per tet in `min_dihedral`: the dihedral of the smallest of the six cosines, the fold from cosine +1 (PI) keeping the degenerate tet's 0 and `f64::min`'s NaN skipping; `dihedrals` kept for `try_insert`; its time on the tube and the triplet (issue comment) | `PI - acos(min cos)` because `acos` is monotone and the five other `acos` are the profile's largest leaf; considered comparing cosines throughout, which changes every caller's threshold arithmetic | `crates/rumi-mesh-tet/src/improve.rs` | `improve.rs::tests::one_acos_gives_the_six_acos_minimum` (generated tets, degenerate, flat and grid tets, and adjacent-float cosine pairs around 0, ±1/3, ±1/2, ±1/√2, ±1, bit for bit), the improve-level toggle as `improve_with_the_floor_does_what_it_does_without`, and O1 | #3281 |
| #3285 | The restoring step once per solid: `recover_split` keeps the store and patches its last `stuck` restored, with the flip and face counts, in a `pub(crate)` field of `Recovered` (`None` from `recover`, documented stale if `mesh` or `patches` are changed); `restored()` takes it (`Option::take` on its clone, so the store is not held twice through refinement), keeping the `NodeCap` check and the `flips == 0` branch; the README's `refine_frozen` paragraph says so; its time on the tube and the triplet (issue comment) | carried beside the original because `stuck` already restored that exact store on a copy and restore is deterministic; considered putting the restored store in place of the original, which changes the public `patches` after a wall swap; considered `stuck` returning the copy to `volume_of`, a new public signature; considered the field and its reader first and the writer later, whose first half has no behaviour to test. Four files: one behaviour, the field cannot land apart from its reader and writer | `crates/rumi-mesh-tet/src/split.rs`, `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/README.md` | `refine.rs::tests::the_carried_restore_refines_as_a_second_restore` (O2), written red first, and O1 | #3281 |
| #3286 | Measure M1's head (spike): stc_08 ap242-e3's stage times, as item 3 ran them | forced (the M1 demo: where the time stands before M2) | issue comment | none (measurement) | #3283, #3284, #3285 |

### M2: the retry memo, and the time after GitHub: `P3280 M2: retry memo, time after`

Demo: O3's test green, O1's digest still green; the before and after table of the four parts. Proves: O3, O4 (after).

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3287 | O3's acceptance test, skipped, with its test-only toggle and counts (new-vertex smooths, memo hits) | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-mesh-tet/src/improve.rs` | `improve.rs::tests::a_failed_insertion_is_not_smoothed_again` |  |
| #3288 | The retry memo, and O3 unskipped: the stamps of the Constraints; a tet whose `try_insert` failed records its four nodes' stamps and which of its tries were valid; while none is newer, the next `try_insert` replays, for each valid try only, `ring_tets` and the ring's remove and revive, and returns false; a skip-outright variant shown red on O3 or O1; the README's `improve` paragraph and a quirk note on the undo's `star` order | a replay because the undo's reordering of `star` feeds later choices, so skipping it would move the mesh; considered skipping the tet outright, cheaper but not exact; considered restoring the lists' order in the undo, which changes the base behaviour and the digests; considered gathering the six rings' nodes' stamps, which the link bump on a move makes unnecessary. Three files: the memo and the two docs its change owns | `crates/rumi-mesh-tet/src/improve.rs`, `crates/rumi-mesh-tet/README.md`, `agent_docs/knowledge/11-quirks.md` | O3 and O1; its time on the tube and the triplet (issue comment) | #3287 |
| #3289 | Measure after (spike): the four parts at the plan's head as item 3 ran them; the before and after table | forced (the row's Exit: the time after) | issue comment | none (measurement) | #3288 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A speed-up is not bit for bit (libm `acos` not monotone, `restore` not deterministic, a memo condition that misses a read) | the row stops (the user's call) | each item's equivalence test first, with a deliberately wrong variant shown red (as 31e429d2 did); a red equivalence is the item's stop condition, escalated, never re-recorded |
| The memo saves little: the failed tries are not repeated across rounds | M2's cut is small | M1's baseline and the course check; the after measurement reports it as measured |
| The four parts still run past 8 CPU h after the plan | the Exit is a lower bound | the stage line printed before the kill names where the time is; the numbers go to the director (graded-size, the user) |
| The four parallel runs on MacMini2 contend with other work | noisy times | run on a quiet machine, `/usr/bin/time -l` per run for CPU seconds, the load in the comment |

## Change log

- 2026-12-15 headless: planned row improve-speed from its cell; the first candidate (the smooth search's early stop) is already on main as 31e429d2, so the plan carries the other three (row: Choose, add or reorder rows).
- 2026-12-15 headless: O1's triplet-2816 digest is the row's "the triplet-2816 record as it is" read bit for bit, recorded at the base head, within the row's oracle (row: Choose, add or reorder rows).
- 2026-12-15 headless: O1's digest test lands live in M1's first item, not skipped: a pin of the base head cannot fail first, and skipped it would leave the row's stop condition out of the gate while items 4 and 5 land (critic finding 4; row: Choose, add or reorder rows).
- 2026-12-15 critique (fable): applied the stamp's definition (membership and positions, undo and replay bump nothing, a permutation test), per-speed-up completed times on the tube and the triplet, O2's test as item 5's own, the live O1 pin, the course check on the repeat-failure share, `restored()`'s branches, memo hits asserted and the skip-outright variant shown red, adjacent-float cosine pairs, detached measurement runs with CPU time and the size's source, the README in items 5 and 8, the four-tet-stamp check and the valid-try mask replay, items 8 and 9 merged, M1's measurement split from its unskip. Rejected: the reader-first split of item 5 (its first half has no behaviour to test); a per-round progress hook in `improve` (a production change for a record; the completed tube and triplet times and the stage line stand instead).
- 2026-12-15 headless: approved the plan, its outcomes, oracles and Approach cells (no contested cell left after the critique) (row: Choose, add or reorder rows).
- 2026-12-16 user: #3283 rescoped from the four-part baseline to a profile. The first run, stopped after 23 h, found ftc_08 rc and ftc_08 ap242-e2 at the 8 CPU-hour limit in `refine_frozen_sized` (after a 17 to 21 s `recover_split`), never reaching `improve`, so the Problem's premise (the time is in `improve`) is in question; the profile says where the time goes and whether it is expected, for M1's course check. The full baseline is not rerun; #3289 measures after.
