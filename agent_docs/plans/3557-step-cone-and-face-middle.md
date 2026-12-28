# Plan #3557: Two bugs in reading and querying STEP parts

Status: done 2026-12-28
Branch: `plan/3557-step-cone-and-face-middle` PR: #3558 Depends on: none Roadmap: `agent_docs/roadmap.md`, row BC
Course check: none — one milestone of two small, independent items. Switch signal: under either fix a committed digest changes, an existing test fails, or a model of the committed NIST tier regresses

## Problem

A countersunk hole in a STEP file written by OpenCASCADE crashes the in-house mesher in a debug build, the build
`docs/getting-started.md` has users make (#3526). Separately, `point_on_face` and `closest_point` say, with no error, that the middle
of a flat round face lies millimeters off it (#3527). The mesher asks both queries; no wrong mesh is known from it.

## Ground truth

Both fixes were tried on 5422ae1e (2026-12-28, MacMini1) in a scratch worktree, since removed.

- #3526: `Reader::face` (`crates/rumi-step/src/topology.rs`, the `at_apex` loop) samples every edge of a cone face through `self.edge`,
  which adds the edge to the B-rep. `relink` then drops the seam, so no trim uses it and the debug check panics (`trim-sense`).
  `cap_face`, in the same file, already tests a seam by its two end vertices, which adds no edge.
- With the seam tested that way, a debug build reads and meshes both parts at 3 mm:

  | Part | Faces, edges, turns | B-rep volume against the closed form | Mesh volume, closed form (mm³) | Bound `2 * MESH_CHORD * A` (mm³) |
  | -- | -- | -- | -- | -- |
  | frustum | 3, 2, 1 | 1.9e-13 relative | 1830.49, 1832.60 | 10.5 |
  | countersunk plate | 8, 15, 2 | 2.0e-14 relative | 6756.89, 6755.99 | 5.1 |

- #3527: `Region::new` (`crates/rumi-brep/src/query.rs`) leaves a loop's polygon open by about 1e-15 to 1e-12 in `v`, and `winding` counts
  no segment there. Spec E3-05 already calls loops closed; the code falls short of it.
- With both fixes, #3527's two tests and every existing test of `rumi-step`, `rumi-brep`, `rumi-mesh-surf` and `rumi-mesh-inhouse` pass
  (704 passed, 0 failed, 2 ignored).
- In-house meshes at 3 mm, `linear`, before any fix and with both: `mesh.vtk` is identical byte for byte on `band`, `band_skew`,
  `boss`, `cut_hole`, `ring` and `triplet` (a copy without its `faces.json`, which this mesher refuses). `apex` is refused both times (insertion budget).
- The 8 committed NIST parts (`crates/rumi-mesh-score/tests/committed.rs`, about 7 minutes), without and with the #3527 fix: no
  regression, and the same outcome, tet count, smallest dihedral and largest aspect on each; `ftc_07_asme1_rd` is over budget both times, so has no mesh to compare.
- Gmsh numbers its products per process (`Open CASCADE STEP translator 7.8 1`, then `7.8 2`), so `apex_wide.py`'s literal match fails on a second file.

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A truncated cone and a countersunk plate from OpenCASCADE read and mesh in-house in a debug build | given the two new files / when each is read / then the full B-rep check passes, faces, edges and turns are 3, 2, 1 and 8, 15, 2, and the exact volume is the closed form within `MASS_OCCT_REL`; and when each is meshed in-house at 3 mm / then every mesh check passes and the volume is within `axi::CHORD_FACTOR * MESH_CHORD * A` (`tests/tolerances.rs`) of the closed form, `A` the area of the curved faces | closed-form frustum `pi h (R² + R r + r²) / 3`; plate `7200 - 36 pi - 316 pi / 3` mm³; counts by hand from the shapes | `crates/rumi-step/tests/cone_seam.rs::a_truncated_cone_reads_with_no_unused_edge`, `::a_countersunk_plate_reads_with_no_unused_edge`; `crates/rumi-mesh-inhouse/tests/cone_seam.rs::a_truncated_cone_meshes_to_its_volume`, `::a_countersunk_plate_meshes_to_its_volume` |
| O2 | A point level with a loop's closing gap is on its face, the middle of a flat round face included | given `band.step`'s flat end / when its middle (0, 0, 0.05) is asked for / then it is on the face, at most `ORACLE_BBOX` away; and given every loop with such a gap in seven fixtures / when points along it are asked for / then each is on the face where the points just above and below are, and at least one such point was asked for | closed-form the end meets the axis at z = 0.05; property a face holds the points between two of its points this close | `crates/rumi-step/tests/queries.rs::the_middle_of_a_cylinders_end_is_on_it`, `::a_point_level_with_the_gap_of_a_loop_is_on_its_face` |

## Non-goals

- A sphere zone's kept seam (#2947): the same function, another fault.
- How finely the face polygon samples a curved edge (#1790): it can move meshes, and needs its own comparison.
- The OpenCASCADE loft that fails `loop-closure` (#3526, "Near it"): nobody knows the cause yet.
- `.oracle.json` and `.mass.json` for the new files (#3526's "Done when"): both have closed forms and no test sweeps `fixtures/step/cone/`.
- The new files in `fixtures/step/`, and a `BASE_RESIDUAL` line: an existing count there would change (`non_cylinder_full_turn_areas_match`, ADR-0011).
- Changing what `at_apex` answers when only the seam reaches the apex: it stays true, as today.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #3526 | absorb | work item, reused |
| #3527 | absorb | work item, reused |
| #2947 | related | a sphere zone's seam |
| #1790 | related | the polygon's sampling |
| #1804 | related | a debug build panics on a bad B-rep instead of returning an error: it would soften #3526, not cure it |

## Constraints and assumptions

- No existing assertion, tolerance, digest or fixture changes (ADR-0011). Tolerances come from `rumi-core` or `crates/rumi-mesh-inhouse/tests/tolerances.rs`.
- Assumption: no file has a cone seam that passes through the apex between its ends. Today's samples would see it, the end vertices would not.
- Independent of plan #3390 (row AX) and PR #3547: no shared file but `agent_docs/roadmap.md`.

## Decisions

None. No ADR, no core change, no new dependency. Spec E3-05 and spec E3-06 already say what the fixes make true.

## Milestones

### M1: Both STEP bugs gone ✅ done 2026-12-28 GitHub: `P3557 M1: Both STEP bugs gone`

Demo: from the repo root, with `request.json` holding
`{"step_path": "fixtures/step/cone/countersunk.step", "size_mm": 3, "mesher": "inhouse", "order": "linear"}`,
`cargo run -p rumi-cli -- mesh request.json --runs runs` (a debug build) prints a 64-digit run id where it panicked with `trim-sense`; the six tests pass; the PR shows the before and after mesh table. Then the full
`scripts/check.sh` is green. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3526 reuse | A cone face's dropped seam edge no longer enters the B-rep, so a truncated cone and a countersunk plate read and mesh. `fixtures/README.md` lists the two new files with their script, command and SHA-256 | in the `at_apex` loop, an edge the face uses twice in opposite senses is tested by its two end vertices, as `cap_face` does, because that adds no edge and keeps today's answer; considered #3526's patch (skip such edges), which changes the answer when only the seam reaches the apex. Considered testing every edge by its ends, which misses an edge that passes the apex between them. The scan for such edges is already in `cap_face` and `relink`: one small helper serves all three. `truncated.py` writes both files on `apex_wide.py`'s pattern (product renamed, timestamp pinned), but matches `translator 7.8 \d+` and requires exactly one `PRODUCT`. Invocation and output: the Demo | `crates/rumi-step/src/topology.rs`; `fixtures/step/cone/truncated.py`, `frustum.step`, `countersunk.step`; `fixtures/README.md`; tests: `crates/rumi-step/tests/cone_seam.rs`, `crates/rumi-mesh-inhouse/tests/cone_seam.rs` | O1's four, red first: all panic with `trim-sense` | none |
| #3527 reuse | A loop that doesn't turn round the surface is closed in the containment polygon. `crates/rumi-brep/README.md`'s line on the loop polygons says so. The mesh comparison is repeated on the committed fix, over the files in Ground truth, the NIST tier included, before the milestone's full gate; its table goes on the issue and in the PR, with the affected files it leaves out and why | push the first point again when `turns` is `[0, 0]` and the last differs, because an unpaired turning loop, which a release build doesn't refuse, must not get a chord across the face; considered closing every polygon after the two turning loops are joined, which is shorter but gives it one. A mesh that moves is not a failure: the PR shows it with the reason | `crates/rumi-brep/src/query.rs`, `crates/rumi-brep/README.md`; tests: `crates/rumi-step/tests/queries.rs` | O2's two, from #3527, red first; the second also asserts that it asked at least one point, which the issue's text doesn't, because the gaps are rounding and could vanish | none |

Each acceptance test is written and passed in its item's one commit, never committed skipped, so either fix can land without the other.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The query fix moves a mesh not compared here (a fetched NIST file, other sizes) | a digest or tier test goes red | the item runs the committed tier, the full gate the rest; a changed digest is a CR, never an edit |
| Gmsh writes the new files differently on another machine | the script no longer reproduces them | the venv pins Gmsh 4.15.2; the SHA-256 is in `fixtures/README.md` |

## Change log

- 2026-12-28 headless: planned from row BC, one milestone of two items; #3526 and #3527 absorbed, #2947, #1790 and #1804 left open (row: Choose, add or reorder rows).
- 2026-12-28 headless: the oracles are the row's exit criterion (closed forms) and #3527's own two, so no new oracle (row: Choose, add or reorder rows).
- 2026-12-28 critique on opus (You've hit your Fable limit · resets Dec 29 at 3pm (America/Phoenix)): all 8 findings applied. The NIST tier was measured before publishing (finding 2). Findings 4 and 5 (a shorter form of each fix) keep the plan's shape, with a reason that rules the shorter one out.
- 2026-12-28 headless: plan approved, the acceptance tests and their oracles with it; no contested Approach cell (row: Choose, add or reorder rows).
- 2026-12-28 headless: #3527 done (c13efa25) and #3526 done (e92ba572); the push ran the full gate green. The demo's debug build meshes `frustum.step` to 1830.49 mm³ and `countersunk.step` to 6756.89 mm³ at 3 mm, both within O1's bound.
- 2026-12-28 headless: mesh comparison for #3527: every compared mesh or outcome is the same without and with the fix. On this Mac `ftc_10` was over budget both times too, besides `ftc_07`; two more affected files were compared (`cone/apex_wide`, the Cooke triplet barrel).
- 2026-12-28 review M1 round 1: 0 blocking, nothing filed or pulled in; its one backlog finding (the comparison table was not posted) was settled by posting it on #3527.
- 2026-12-28 headless: M1 accepted, both acceptance tests have a machine oracle and no `proposed` ADR is exercised (row: milestone acceptance within the plan).
- 2026-12-28 headless: no catch-up needed, `origin/main` (5422ae1e) is an ancestor of the branch. `CLAUDE.md` commands re-verified: `rumi tools` lists the tools; the three `rumi-mcp-*` bins are in `crates/rumi-cli/src/bin`; cargo-deny 0.20.2, `uvx`, gitleaks, the Gmsh venv and `ccx` 2.23 are present; the named scripts exist.
- 2026-12-28 headless: Status done; roadmap row BC marked done (row: milestone acceptance within the plan).
- 2026-12-28 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
