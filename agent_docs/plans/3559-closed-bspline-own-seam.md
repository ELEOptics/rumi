# Plan #3559: A closed B-spline side with its own seam reads

Status: done 2026-12-31
Branch: `plan/3559-closed-bspline-own-seam` PR: #3561 Depends on: none Roadmap: `agent_docs/roadmap.md`, row BD
Course check: none — one milestone of one item, whose fix is already tried. Switch signal: under the fix an existing test fails, a NIST file reads differently, or a NIST file's loop is refused by the new closing check

## Problem

A loft through circles or a pipe swept along a curve, written to STEP by OpenCASCADE, crashes rumi in a debug build, the build
`docs/getting-started.md` has users make. A release build reads such a part into a broken solid, and the in-house mesher then refuses most of
them with a message about something else. The side of these parts is one B-spline face that closes on itself, and the file gives it a seam edge.

## Ground truth

Measured on 293495d2 (2026-12-28, MacMini1) in a scratch clone, shapes written by the pinned Gmsh's OpenCASCADE kernel.

- Cause: `bspline_face` (`crates/rumi-step/src/topology.rs`) sends a loop with the file's own seam to `plane_trims`, which fits each trim alone. Both
  uses of the seam land on the same side of the surface's range, so the loop doesn't close: the debug check panics with `loop-closure`.
- Tried: each trim's fit starts where the last one ended (`pcurve::fit_from` already takes that hint), the loop starts at a collapsed row if it has
  one, and a loop that lands a whole period outside the range is fitted again from the shifted start. About 70 lines, only for a loop that uses
  one edge both ways on a closed surface.

  | Shape | Before, debug | Before, release at 3 mm | With the fix, B-rep volume, closed form (mm³) | With the fix, mesh volume at 3 mm |
  | -- | -- | -- | -- | -- |
  | off-axis loft: radius 10 at the origin, radius 6 at x = 4, z = 10 | panic | refused (`mesh-tet`) | 2052.50720, 2052.50720 | 2050.26 |
  | pipe: 2 mm disk along the parabola (0, 0, 0), (0, 0, 10), (0, 10, 20) | panic | refused (`mesh-tet`) | 288.47192, 288.47199 | 287.22 |
  | dome: half ball of radius 10 scaled by 0.7 in y and 0.5 in z | panic | refused (`mesh-surf`) | 733.03829, 733.03829 | refused, `not implemented`: sized pole face wider than its chart |
  | coaxial loft: radius 10, 7, 9 at z = 0, 5, 10 | panic | 1944.15 | 1943.91, OpenCASCADE gives 1943.91 | 1944.17 |
  | elliptic cylinder: radius 5, height 10, scaled by 0.6 in y | panic | refused (`mesh-tet`) | 471.23890, 471.23890 | 470.67, but 2.8 million tets in 3 minutes |
  | the row note's pipe: a disk not square to its spline spine | panic | refused (insertion budget) | 203.98, 203.98 | refused, the same message |

  | loft with a hole: the off-axis loft with a 1 mm radius hole along +x at z = 5, across the seam | panic | not run | 2021.13945, OpenCASCADE gives 2021.14053 | 2019.10 |
  | torus: radii 10 and 3, scaled by 0.7 in y, closed in both directions | panic | not run | 1243.57015, 1243.57 | refused (insertion budget) |
  | elliptic cylinder, a hole across or away from the seam | panic, or `no single outer loop` | not run | 455.752, 461.861, every check passing | refused (`mesh-tet`) |

  The last three rows are the plan critic's, on the same trial. The loft and the parabola pipe also mesh at 1, 2 and 5 mm, every mesh check passing. In a debug build at 3 mm they take 2 s and 4 s.
- The parabola's length has a closed form, `10 (√2 + asinh 1)`, and its start is square to the disk, so Pappus gives the pipe's volume. The row
  note's pipe leans 45 degrees at its start, so its volume is Pappus's times cos 45°, and it meshes with neither build.
- The 33 fetched NIST files, read in a debug build: none panics before the fix and none after, and every solid's volume, face and edge count is the
  same. One of them, `nist_ftc_08_asme1_ap242-e1-tg`, holds no solid.
- With the fix all 707 tests of `rumi-step`, `rumi-brep`, `rumi-mesh-surf` and `rumi-mesh-inhouse` pass (2 skipped, as on main).

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A part whose curved side is one closed B-spline face with its own seam reads in a debug build, and one whose loop still doesn't close is refused in every build | given the off-axis loft, the parabola pipe, the dome and the loft with a hole across its seam / when each is read / then the full B-rep check passes, faces are 3, 3, 2 and 5, edges 3, 3, 2 and 7, turns 0, 0, 0 and 1 (the hole's full cylinder wall), and the volume is the closed form within `IMPORT_BOOLEAN * A` (`A` the curved face's area or an upper bound), for the holed loft OpenCASCADE's within `MASS_OCCT_BSPLINE_REL`; given a loop that doesn't close / then the read is an error naming the surface | closed-form loft `1960 pi / 3`, pipe `40 pi (sqrt 2 + asinh 1)`, dome `700 pi / 3` mm³; reference OpenCASCADE for the holed loft, 2021.1405 mm³; counts by hand from the shapes | `crates/rumi-step/tests/own_seam.rs::an_off_axis_loft_reads`, `::a_swept_pipe_reads`, `::a_dome_reads_with_its_pole`, `::a_loft_with_a_hole_across_its_seam_reads`; `crates/rumi-step/src/topology.rs::tests::an_own_seam_loop_that_does_not_close_is_refused` |
| O2 | The loft and the pipe mesh in-house | given the same loft and pipe / when each is meshed at 3 mm, linear / then every mesh check passes and the volume is within `axi::CHORD_FACTOR * MESH_CHORD * A` of the closed form, `A` the curved face's area: Pappus's `2 pi 2 L` for the pipe, for the loft the bound `pi (10 + 6) sqrt(164)` (its longest ruling) | closed-form the same volumes; property every mesh check passes | `crates/rumi-mesh-inhouse/tests/own_seam.rs::an_off_axis_loft_meshes_to_its_volume`, `::a_swept_pipe_meshes_to_its_volume` |
| O3 | The PR says which of the 33 fetched NIST files panic in a debug read, before and after | given the fetched files / when each is read in a debug build on main and on the PR's head / then the PR lists every file with its outcome, and no file that read before panics or changes its counts or volume | metamorphic the same files, without and with the fix | by hand, the probe in M1's item; the table in the PR |

## Non-goals

- Meshing the dome: the mesher names it `not implemented` (a pole face wider than its chart), which is a surface mesher limit.
- The mesher's faults that show only once these parts read: the insertion budget (the leaning pipe, the torus) and the elliptic cylinder (millions of tets; refused with a hole). The item files one issue for each of the two.
- A whole ellipsoid (`VERTEX_LOOP` on a B-spline face): refused by name today, and stays so.
- A B-spline face closed in both directions (the scaled torus): the trial reads it, but no test holds it and the PR doesn't claim it.
- Turning a failed B-rep check into an error in a debug build (#1804).
- `.oracle.json` and `.mass.json` for the new files: three have closed forms, the script prints the holed loft's OpenCASCADE volume, and no test sweeps the new folder.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #875 | supersede | already done on main by a3f51c3c, tested by `nested_assembly_is_unsupported`; closes with the PR |
| #1804 | related | the same check on two other inputs, no reproducer |
| #1973 | related | `closed_seam_trims` is not edited |
| #2947 | related | a sphere zone's seam |
| #885, #886 | related | surface sharing, error names |

## Constraints and assumptions

- No existing assertion, tolerance, digest or fixture changes (ADR-0011). Tolerances come from `rumi-core` or `crates/rumi-mesh-inhouse/tests/tolerances.rs`.
- Spec E3-06 stays as it is: "Seam side" already asks that each trim start where the last ended. If the fix needs another rule, that is a CR.
- The new files go in `fixtures/step/closed/`, not `fixtures/step/`, whose sweeps end in counts.
- Independent of plan #3390 (row AX) and PRs #3547, #3542 and #3524: no shared file but `agent_docs/roadmap.md`.

## Decisions

None. No ADR, no core change, no new dependency.

## Milestones

### M1: Lofts and pipes read and mesh ✅ done 2026-12-31 GitHub: `P3559 M1: Lofts and pipes read and mesh`

Demo: from the repo root, with `request.json` holding
`{"step_path": "fixtures/step/closed/loft.step", "size_mm": 3, "mesher": "inhouse", "order": "linear"}`,
`cargo run -p rumi-cli -- mesh request.json --runs runs` (a debug build) prints a 64-digit run id where it panicked with `loop-closure`; the same for
`pipe.step`; O1's and O2's tests pass; the PR shows the NIST table. Then the full `scripts/check.sh` is green. Proves: O1, O2, O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3560 | A closed B-spline face whose loop uses the file's own seam edge both ways reads with that loop closed. `crates/rumi-step/README.md` says so beside the synthesised seam; Its sentence that a B-spline face has "its bounds fitted as a plane's are" is corrected for these faces. A loop whose last end is not its first start (joints at a pole aside), or that is still outside the range after the shift, is refused by name in release too, as `closed_seam_trims` does, so no gap hides in a widened tolerance. `fixtures/README.md` lists the four files with script, command, SHA-256 and the holed loft's volume. NIST: `python3 tools/corpus/fetch.py`, then an uncommitted debug probe that catches each file's panic (`RUMI_CORPUS`'s run would end at the first) and prints validity, counts and volume, on main and on the head; its source goes on the issue, the table there and in the PR. The two mesher faults in Non-goals are measured again and filed | each trim's fit starts at the last one's end, through `fit_from`, because the file's seam may be any curve with any parameter, so it must be fitted; considered rotating the loop into the shape `closed_seam_trims` takes, which draws the seam as a straight segment and takes one edge per first rim and no pole. The loop starts after a collapsed row, because across one the coordinate jumps and a hint would undo the jump; considered no pole rule, which leaves the dome panicking. Only a loop with its own seam takes the new path; considered chaining in `plane_trims` for every face, which is shorter but sends every planar face and every loop with a pole through it. The two share one fitting function with an optional start hint, not a copy. Considered fitting as today and moving each finished pcurve by whole periods, which saves the second fit but needs new code to rebuild a curve, where `fit_from` already makes that shift and `closed_seam_trims` uses it. `closed.py` follows `cone/truncated.py`. Invocation and output: the Demo | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md`; `fixtures/step/closed/closed.py`, `loft.step`, `pipe.step`, `dome.step`, `loft_hole.step`; `fixtures/README.md`; tests: `crates/rumi-step/tests/own_seam.rs`, `crates/rumi-mesh-inhouse/tests/own_seam.rs` | O1's four fixture tests and O2's two, red first: all panic with `loop-closure`; the refusal test, red without the closing check | none |
| #3600 | A closed B-spline face whose own-seam loop misses closing by a small gap reads, its edge widened and listed in `StepSolid::widened` (ADR-0045); only a loop off by a period is refused by name (CR #3599) | the refusal compares periods, not a distance in mm, because `build()` already widens a fitted loop's gap and reports it; considered an exception in ADR-0045, which refuses parts that read when another shape has the same gap | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md`, `crates/rumi-step/tests/own_seam.rs` | `own_seam.rs::a_loft_with_a_gap_at_its_seam_reads_and_reports_it` | #3560 |
| #3601 | The pole start and the range refusal of `own_seam_trims` each have a test that fails without them | the dome's loop is reordered in memory, because its file already starts at the pole; considered a second dome file, which adds nothing | `crates/rumi-step/tests/own_seam.rs`, `crates/rumi-step/src/topology.rs` (tests), `fixtures/step/closed/closed.py`, `fixtures/step/closed/ellipsoid_hole.step`, `fixtures/README.md` | `a_dome_reads_whatever_edge_its_loop_starts_at`, `an_own_seam_loop_outside_the_range_is_refused` | #3600 |
| #3611 | A dome whose seam curve misses its pole by a small gap, sideways or short, reads with the edge widened, with no debug panic (CR #3609, CR #3610) | the range check allows for the loop's own miss in space, because near a pole a tiny miss is a large angle; considered the fixed import tolerance, which refuses on a gap's size. The pole's trim runs between its neighbours' ends, because the builder widens no joint without an edge; considered teaching the builder that, which reaches every reader path | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md`, `crates/rumi-step/tests/own_seam.rs`, `fixtures/step/closed/closed.py` (docstring) | `own_seam.rs::a_dome_whose_seam_misses_its_pole_sideways_reads`, `::a_dome_whose_seam_stops_short_of_its_pole_reads` | #3601 |
| #3619 | Spec E3-06 says a pole's trim runs from the end of the trim before it to the start of the trim after it, as #3611 built it (CR #3617) | one sentence rewritten where the rule lives and a pointer from the three passages that repeat it, because three copies would drift; considered the rule for own-seam loops only, which leaves the spec untrue for the other surfaces | `agent_docs/specs/E3-06-step-reader.md` | none, text only; `scripts/check.sh --fast` | #3611 |
| #3624 | Specs E3-06 and E3-05 no longer put every pole's trim exactly on the pole's row, nor a pole sample on it (CR #3620) | each passage corrected where it stands, because the user accepted the words one by one; considered the first three rows only, which leaves E3-06 contradicting itself at its pole sample | `agent_docs/specs/E3-06-step-reader.md`, `agent_docs/specs/E3-05-brep-queries.md`, `crates/rumi-step/src/pcurve.rs` (one doc comment) | none, text only; `scripts/check.sh --fast` | #3619 |
| #3653 | Specs E1-06 and E4-05 no longer say that a pole sample takes the pole's row, nor that other points at a pole's `v` share its node (CR #3632) | each clause corrected where it stands, in the words the user accepted; considered the first only, which leaves E4-05 describing a mapping the mesher doesn't have | `agent_docs/specs/E1-06-onbrep-port.md`, `agent_docs/specs/E4-05-surface-mesher.md` | none, text only; `scripts/check.sh --fast` | #3624 |
| #3659 | Spec E3-06 says again that a B-spline surface's sample at a pole takes the pole's row (CR #3654) | one sentence where the B-spline fit is described, because the shared rule is now right only for the analytic surfaces; considered no change, which leaves a code comment and four tests citing a rule the spec doesn't hold | `agent_docs/specs/E3-06-step-reader.md` | none, text only; `scripts/check.sh --fast` | #3653 |

The acceptance tests are written and passed in the item's one commit, never committed skipped.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A part refused before now meshes slowly (the elliptic cylinder, minutes) | a user waits where they got an error | filed as an issue with the numbers; the PR says so |
| Gmsh writes the new files differently on another machine | the script no longer reproduces them | the venv pins Gmsh 4.15.2; the SHA-256 is in `fixtures/README.md` |

## Change log

- 2026-12-28 headless: planned from row BD, one milestone of one item; #875 closes as already done, the other related issues stay open (row: Choose, add or reorder rows).
- 2026-12-28 headless: the oracles are the row's exit criterion (closed forms, the NIST reads before and after). The pipe's spine is a parabola, square to its disk, so Pappus holds and its length has a closed form; the dome is added because it is the same panic and the fix must not break at a pole (row: Choose, add or reorder rows).
- 2026-12-28 critique on opus (You've hit your Fable limit · resets 3pm (America/Phoenix)): 8 findings, 7 applied: the closing check (1), a NIST procedure that survives a panic (2), the torus's result (3), a holed loft (4), a tighter volume bound (5), `turns` (6), the README sentence (8).
- 2026-12-28 headless: finding 7 (move finished pcurves by whole periods instead of fitting from a hint) keeps the plan's shape, tried and built on a function that exists; its second half, no copy of `plane_trims`, is applied (row: Choose, add or reorder rows).
- 2026-12-28 headless: plan approved, the acceptance tests and their oracles with it (row: Choose, add or reorder rows).
- 2026-12-30 #3563 (user): accept
- 2026-12-30 CR #3562 (user, #3563): accept. The holed loft's test expects 1 turn; O1 and #3560 corrected.
- 2026-12-30 O3: the 33 NIST files read the same in a debug build on 293495d2 and 374149b4, no panic in either; the table is on #3560. The two mesher faults are #3594 (insertion budget) and #3595 (elliptic cylinder).
- 2026-12-30 headless: review M1 round 1, CR #3599 accepted: refuse only a loop off by a period, which keeps ADR-0045 and O1's test; it replaces the Approach's "no gap hides in a widened tolerance", since `StepSolid::widened` lists the gap. Item #3600 (row: milestone acceptance within the plan).
- 2026-12-30 headless: backlog #3601 into M1 (row: milestone acceptance within the plan). #3602 (two poles) and #3603 (a repeated closure) stay backlog.
- 2026-12-30 headless: review M1 round 2, CR #3609 and CR #3610 accepted, both a small gap at a pole; item #3611, with the docstring finding pulled in. #3612 (a wide gap and a hole across the seam) stays backlog (row: milestone acceptance within the plan).
- 2026-12-30 O3 again on 8aa4eb28: the 33 NIST files read the same as on 293495d2.
- 2026-12-30 headless: review M1 round 3: 1 blocking, spec E3-06's sentence on a pole's trim, CR #3617; the spec is Core, so it goes to the user. The code has no open finding (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-30 O3 again on 152a9258: the 33 NIST files read the same as on 293495d2.
- 2026-12-30 #3618 (user): accept
- 2026-12-30 CR #3617 (user, #3618): accept. Item #3619; the constraint "Spec E3-06 stays as it is" ends with it.
- 2026-12-30 headless: review M1 round 4: 1 blocking, more passages in specs E3-06 and E3-05 that put a pole's trim on the pole's row, CR #3620, with the round's two backlog findings in it (same text). The specs are Core, so it goes to the user on #3621. The code has no open finding (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-30 #3621 (user): accept
- 2026-12-30 CR #3620 (user, #3621): accept. Item #3624.
- 2026-12-31 headless: #3624's worker noticed one untrue clause about a pole in each of specs E1-06 and E4-05, both older than this plan, CR #3632. The specs are Core, so it goes to the user on #3633 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 #3633 (user): accept
- 2026-12-31 CR #3632 (user, #3633): accept. Item #3653.
- 2026-12-31 headless: review M1 round 5: 1 blocking, spec E3-06 no longer says how a B-spline surface treats a sample at a pole, a side effect of #3624, CR #3654. The spec is Core, so it goes to the user. One blocking finding in each of rounds 3, 4 and 5 also trips the review breaker, which is the user's too. The code has no open finding (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 #3655 (user): accept
- 2026-12-31 #3656 (user): continue
- 2026-12-31 CR #3654 (user, #3655): accept. Item #3659.
- 2026-12-31 review M1 round 6: 0 blocking, nothing filed or pulled in. `course.sh due` prints `triggered` (five CRs the user decided since the start), so the course check runs before M1 is accepted.
- 2026-12-31 #3660 (user): continue
- 2026-12-31 course check M1 triggered (user, #3660): continue. M1 is accepted as built.
- 2026-12-31 headless: caught up with `origin/main` at 02df0302 (4debf95b): one conflict, the link lines at the end of spec E4-05, both sides kept; `catchup.sh check` found nothing outside. Main changes nothing in `rumi-step`, `rumi-brep` or `fixtures/`, so O3's table stands. Review M1 round 7, on the merge: 0 blocking.
- 2026-12-31 headless: `CLAUDE.md` commands re-verified after the catch-up: `scripts/setup.sh` reports hooks, Gmsh, CalculiX, cargo-deny and `uv` ok; `rumi tools` lists the tools; `rumi mesh` runs on the loft and the pipe; the three `rumi-mcp-*` bins build; the Gmsh venv has 4.15.2; the full `scripts/check.sh` was green on 1df96bd6 and runs again in this push.
- 2026-12-31 headless: Status done; roadmap row BD marked done (row: milestone acceptance within the plan).
- 2026-12-31 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
