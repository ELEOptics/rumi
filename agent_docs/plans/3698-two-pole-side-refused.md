# Plan #3698: The STEP reader refuses a closed B-spline side with two poles

Status: done 2027-01-02
Branch: `plan/3698-two-pole-side-refused` PR: #3699 Depends on: none Roadmap: `agent_docs/roadmap.md`, row BF
Course check: none — one milestone of one item, whose guard is already tried. Switch signal: with the guard an existing `rumi-step` test fails, or one of the 33 fetched NIST files reads differently

## Problem

`rumi` reads two hand-made STEP files as valid solids, every check passing, although the curved face's outline encloses no area or a negative
one. Mass and the in-house mesher then refuse the part with a message about mass or meshing, not about the file. Both files are a squashed
ball, whose side is one closed B-spline face with a pole at each end; the reader handles one pole. No CAD kernel is known to write either file.

## Ground truth

Measured on 053ccbbe (2027-01-01, MacMini1) in a scratch clone.

- Cause: `own_seam_trims` (`crates/rumi-step/src/topology.rs`) fits each trim from where the last one ended, and starts the loop after its first
  pole because the coordinate jumps there. At a second pole that hint undoes the jump, so both uses of the seam land on one side.
- Tried: in the loop of `own_seam_trims` that already skips a joint at a pole, count those joints and refuse the second with that function's own
  `refused()`. Six lines, no tolerance, no new fit.

  | Input (edited in memory from `fixtures/step/closed/`) | Before | With the guard |
  | -- | -- | -- |
  | `ellipsoid_hole.step` cut down to the whole ellipsoid, loop (#20, #87) or (#87, #20) | `Ok`, checks pass, area -6.5e-17 | `Unsupported`, #34 |
  | `ellipsoid_hole.step`, #30 at y = 2, 3, -2, -3 | `Ok`, checks pass, area -0.114 | `Unsupported`, #34 |
  | `ellipsoid_hole.step`, #30 at y = 0, 0.5, 1 | `Unsupported`, #34 | the same |

- The whole ellipsoid takes three replacements: #16 `CLOSED_SHELL('',(#17))`, #23 `CARTESIAN_POINT('',(0.,0.,-5.))`, #19 the two-edge loop. No
  new fixture is needed.
- #3612's other half, a wide seam gap on a side without a second pole, doesn't reproduce. `loft_hole.step` (no pole) with either seam edge moved,
  or both apart, at 0, 2.5, -2.5 and 6 mm, from each of its 8 loop starts: 96 reads, all with a positive area and a mass. A dome with the same hole
  across its seam (one pole, made by `closed.py`'s method, not committed), 4 ways of moving the seam, 7 gaps, 7 starts: 196 reads, the same. The
  reason: with at most one pole, met at the loop's start, every trim is placed by the one before, so a gap can't put part of the hole on
  the other side.
- O2's own input, `loft_hole.step` with #28 at y = 2.5 or -2.5: reads, checks pass, widened 2.4254 mm, volume 1961.48 mm³ (a seam edge's other end, #29, widens only 0.97 mm).
- The loft test can fail: with the start hint switched off, `loft_hole.step` is refused.
- All of `rumi-step`'s existing tests pass with the guard, and the 33 fetched NIST files read the same with and without it, volume for volume
  (32 hold solids, one holds none).
- `rumi mesh` at 3 mm, release, before and after, the Gmsh mesh's run id unchanged:

  | Part, mesher | Before | With the guard |
  | -- | -- | -- |
  | whole ellipsoid, `inhouse` | `invalid_mesh: mesh-surf face: face 0: a loop crosses another constraint` | `invalid_request: step: ... unsupported entity BOUNDED_SURFACE (#34)` |
  | whole ellipsoid, `gmsh` | warns `the mesh lies far off the part on 1 of its 1 faces` (0.34 mm) | warns `the mesh was not compared with the part, because rumi cannot read the STEP file (unsupported entity BOUNDED_SURFACE (#34))` |

  So on the Gmsh path such a part loses the off-part comparison and gets the warning that says so.

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A closed B-spline side whose own-seam loop meets a second pole is refused by name, never read with no area | given the whole ellipsoid with its loop in both orders, and `ellipsoid_hole.step` with #30 at y = 2, 3, -2, -3 / when each is read / then the error is `Unsupported` with id 34, the surface | property a solid face's loops enclose a positive (u, v) area, so a read that can't give one is an error; fixture `ellipsoid_hole.step` (`closed.py`, OpenCASCADE) for the surface's id | `crates/rumi-step/tests/own_seam.rs::an_ellipsoid_whose_loop_is_its_seam_both_ways_is_refused`, `::an_ellipsoid_with_a_hole_and_a_wide_seam_gap_is_refused` |
| O2 | A side with no second pole still reads when its seam gap is wider than the hole across its seam | given `loft_hole.step` with #28, the seam curve's end at z = 0, at y = 2.5 and -2.5 (replace the whole line from `#28 = `: #242 has the same coordinates) / when each is read / then it reads, the B-rep check passes, `mass::properties` gives a volume (it refuses a loop area that is not positive), and an edge is listed as widened by more than the hole's 2 mm. The row's other clause, that a refusal names the seam's edge and the gap, has no case: nothing is refused | property the same rule; closed-form the gap, the distance from the vertex (10, 0, 0) to the seam line from (10, 2.5, 0) to (10, 0, 10), `2.5 * 10 / sqrt(10^2 + 2.5^2)` = 2.4254 mm, over the hole's diameter of 2 mm | `crates/rumi-step/tests/own_seam.rs::a_loft_with_a_seam_gap_wider_than_its_hole_reads_with_a_positive_area` |
| O3 | The fetched NIST scoreboard is unchanged | given the fetched tier with its records / when it is scored on the PR's head / then 32 matched, 0 refused | reference OpenCASCADE's `step_import` records, made as `tools/corpus/README.md` says | by hand, as `tools/corpus/README.md` says: `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture`. It ends `FAILED` on `scoreboard_is_the_committed_tier` only, by design; the figure is the printed row, 32 matched, 0 mismatched, 0 refused, 1 OCCT-refused. The table goes in the PR |

## Non-goals

- Reading a side with two poles (dropping the start hint after every pole). It changes what `an_own_seam_loop_outside_the_range_is_refused`
  asserts (ADR-0011, the user's label) and no outcome needs it. The PR's "For the roadmap" says what it would take.
- A guard for #3612's wider range (the overrun allowed only beside the joint with the gap, or a refusal by the area's sign): 292 reads found no
  input that needs it, and it could refuse a part that reads today.
- A B-rep check in `rumi-validate` for the loop's area: plan #3571 edits that crate.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #3602 | absorb | the work item, reused |
| #3612 | related | its only input is refused by the same guard; reworded to what is left, the range widened for the whole loop, with no known bad input |
| #3603, #1973 | related | `closed_seam_trims`, another path |
| #1804, #2947, #885, #886, #2092 | related | other causes in the same crate |

## Constraints and assumptions

- No existing assertion, tolerance or fixture changes (ADR-0011), and no new constant: needing one is kill criterion BF, a stop.
- Spec E3-06 stays as it is. Words in it would be a CR with the text, the user's to approve (ADR-0012).
- Independent of plan #3571 (row AY, PR #3593) and the lane's PRs #3690 and #3692: no shared file but `agent_docs/roadmap.md`. If the lane changes
  `BAND_SPLIT` in `topology.rs` (#3693), whichever merges second re-runs the gate.

## Decisions

None. No ADR, no core change, no new dependency.

## Milestones

### M1: A side with two poles is refused by name ✅ done 2027-01-02 GitHub: `P3698 M1: A side with two poles is refused by name`

Demo: `cargo test -p rumi-step --test own_seam` passes with the three new tests; the PR shows the NIST scoreboard and `rumi mesh`'s messages on the
whole ellipsoid before and after, `gmsh` and `inhouse`: save `ellipsoid_hole.step` with Ground truth's three replacements as `$TMPDIR/ellipsoid.step`, write
`{"step_path": "<that path>", "size_mm": 3, "mesher": "inhouse", "order": "linear"}` to `$TMPDIR/request.json`, and run
`cargo run --release -p rumi-cli -- mesh $TMPDIR/request.json --runs $TMPDIR/runs`; then the same with `"mesher": "gmsh"`. Then the full `scripts/check.sh` is green. Proves: O1, O2, O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3602 reuse | An own-seam loop with a second joint at a collapsed row (a pole) is `Unsupported`, naming the surface. `crates/rumi-step/README.md` says so in its own-seam passage, in those words, and the function's doc comment with it; the README also says that with at most one such joint, where the loop starts, a seam gap can't put a hole on the other side (292 reads, #3612). O2's test is added beside it. By hand, by the orchestrator: the NIST scoreboard and the Demo's `rumi mesh` runs, in the PR; the PR's "For the roadmap" (what reading a side with two poles would take, and that one guard served both issues where the row says one each); #3612's body reworded to what is left | count the pole joints in the joint loop that already skips them, because the loop's structure decides and no threshold is needed; considered a refusal by the loop area's sign, which rounding decides here (-6.5e-17); considered refusing before the fit, which is no shorter and tests the start points, a condition not tried. `rumi mesh` on the whole ellipsoid, `inhouse`: `error: invalid_request: step: <path>: unsupported entity BOUNDED_SURFACE (#34)` | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md`; tests: `crates/rumi-step/tests/own_seam.rs` | O1's two, red first (both read `Ok` today); O2's holds today's behaviour and is green from the start | none |
| #3707 | CR #3705: the README's sentence on seam gaps claims only what the 292 reads showed, sides with at most one pole, and says a pole missed by more than the import tolerance is not counted (#3706). It corrects the wording #3602 asked for | state the claim about the side, because the reader's count of pole joints can miss a pole; considered dropping the sentence, which loses the 292 reads | `crates/rumi-step/README.md` | none, prose only; the gate | #3602 |

The acceptance tests are written and passed in the item's one commit, never committed skipped.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A real part with two poles and its own seam reads today and is refused after | a user loses a part | none of the 33 NIST files does; O3 runs them again |
| The fetched tier has no oracle records after `fetch.py`, and its tests then panic | the scoreboard looks broken | record them first (`record_oracle`, `tools/corpus/README.md`; about 21 minutes, the Gmsh venv's `bin` on `PATH`), then score in about 1 minute, and run one corpus test process at a time: two share a temp folder |

## Change log

- 2027-01-01 headless: planned from row BF, one milestone of one item; #3612 gets O2's test and no guard, since no input on a side without a second pole reads badly (row: Choose, add or reorder rows).
- 2027-01-01 headless: the oracles are the row's exit criterion; #3602 is the work item, #3612 stays open, reworded, as the row says (row: Choose, add or reorder rows).
- 2027-01-01 critique on fable: 8 findings, none blocking, all applied: O2's input measured and named exactly (1), its closed form's reason (2), O3's command and its expected `FAILED` (3), the cost of recording (4), the by-hand work in the item (5), the demo's commands (6), the 292 reads kept in the README (7), "a second joint at a collapsed row" (8). Its Approach alternative, refusing before the fit, is rejected: no shorter and not tried.
- 2027-01-01 headless: plan approved, the acceptance tests and their oracles with it (row: Choose, add or reorder rows).
- 2027-01-01 headless: CR #3705 accepted, fix item #3707 added to M1; the pole the guard misses is backlog #3706 (row: Split, CR triage, commit order, wave dispatch).
- 2027-01-02 headless: review M1 round 2 says 0 blocking, nothing pulled in; CR #3705 resolved by #3707.
- 2027-01-02 headless: M1 accepted; every oracle is a machine's. O3 on 04376de3: 32 matched, 0 mismatched, 0 refused, 1 OCCT-refused (row: milestone acceptance within the plan).
- 2027-01-02 headless: nothing to catch up, `origin/main` (053ccbbe) is an ancestor. `CLAUDE.md` commands re-verified: the gates, `rumi tools`, Gmsh on the venv's `PATH` and the corpus commands ran, and the named scripts and docs exist; `scripts/setup.sh` and the Onshape script were not run.
- 2027-01-02 headless: Status done, row BF marked done in the roadmap (row: milestone acceptance within the plan).
- 2027-01-02 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
