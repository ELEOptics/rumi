# Plan #3668: Why closed B-spline sides overfill, and the rule change that stops it

Status: done 2027-01-01
Branch: `plan/3668-closed-bspline-overfill` PR: #3671 Depends on: none Roadmap: `agent_docs/roadmap.md`, row BE
Course check: none — one milestone that writes a record and a change request, no production code. Switch signal: with the cause removed, a shape is refused by the volume mesher, fails a mesh check or has a face over 10,000 points, or a compared fixture gets a smaller smallest angle or over a tenth more tets

## Problem

A user who meshes a leaning swept pipe or a squashed torus with the in-house mesher is refused (`over its insertion budget of 100000`), and a plain
elliptic cylinder takes minutes and 2.8 million tets at 3 mm. These parts read since row BD, so the mesher is now what stops them. The row measures
the cause and fixes only a defect against the specs as written; a cause that is a spec's rule gets a change request (CR), its fix a later row.

## Ground truth

Measured while planning on 878f48ce (2026-12-31, MacMini1) in a scratch clone: the surface stage alone (`rumi_mesh_surf::mesh`, release, 3 mm, 20 degree
floor, default chord), on shapes written by the scripts in #3594 and #3595. The probe is in `3668-closed-bspline-overfill/probe.md`.

- **One cause for all three.** Step 6's 3D-angle rule (spec E4-05) gives a triangle under 20 degrees its 3D circumcentre, placed by inverting it to
  `(u, v)`. The triangulation is Delaunay in a plane scaled by one number per direction for the whole face (step 4). Where the face's local stretch or skew
  differs from that mean, the placed point can be outside the triangle's own circle in that plane. Inserting it then does not remove the
  triangle, which asks again, while the new point makes more thin triangles. In the last logged pass that was 24,263 of 42,738 such triangles on
  the torus and 40,172 of 61,398 on the pipe.
- **Why nothing stops it.** The rule that ends the loop when the thin triangles stop falling in number (`MESH_FLOOR_PATIENCE`, 3 passes) counts only
  passes with no chord- or normal-bad triangle. The cascade keeps making a few of those, so those passes never count and the budget ends the face.
- **Removing it ends all three.** The probe skips those points (angle-only triangles whose placed circumcentre is not inside their circle in the plane):

  | Shape | Face that takes the points | Its triangles on main | No angle rule (floor 0.01 degrees) | Those points skipped |
  | -- | -- | -- | -- | -- |
  | pipe leaning 45 degrees | 1, the side | over budget, 2.8 s | 6,148 | 9,140 |
  | torus scaled 0.7 in y | 0, the whole surface | over budget, 7.7 s | 12,056 | 12,982 |
  | cylinder scaled 0.6 in y | 0, the side | 69,178 | 3,038 | 4,037 |
  | round cylinder (control) | 0, the side | 1,942 | 1,978 | 1,942 |
  | `closed/loft` (control) | 0, the side | 2,391 | not run | 2,391 |
  | `closed/pipe` (control) | 1, the side | 4,844 | not run | 4,844 |

- **Not the chord alone.** At a chord of 0.04 mm the elliptic side has 4,437 triangles and the round one 468 (with the points skipped, 1,422), so the
  excess is there at both chords and grows with a finer one.
- **What is left.** With the points skipped the elliptic cylinder's whole surface has 4,346 triangles to the round one's 2,146, just over twice, and
  triangles under 20 degrees stay: 1,293 of 9,140 on the pipe's side, 191 of 12,982 on the torus.
- **The controls do not move, `rational.step` does.** `closed/loft`, `closed/pipe` and `closed/loft_hole` have the same counts either way. Sized at 3 mm,
  `rational.step` goes from 1,786 to 1,013 triangles on face 2, its B-spline patch.
- **It is the spec's rule, not a defect.** Step 6 says such a triangle gets its circumcentre "inserted under (d)'s rules" and lists when it is skipped; the
  code (`refine` in `crates/rumi-mesh-surf/src/refine.rs`) does that. So this row ends in a CR.
- #2831 is another case: `rational.step` fails there at default `Params`, unsized, where the angle rule does not run.
- Not measured yet: the volume meshes, the smallest angles, Gmsh on the three shapes, Cooke Lens 1, the NIST tier, and which tests a changed rule
  would move.

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The PR says why each of the three shapes overfills, shown by a run that removes the cause, and whether Gmsh meshes it | given the pipe, the torus, the cylinder and the two controls (the round cylinder, `closed/pipe`) / when each is meshed at 3 mm, linear, on main, with the cause removed and with `mesher: gmsh` / then the table gives the face, its triangles and points, tets, volume against its reference, smallest angle, triangles under 20 degrees and every mesh check's result, and both cylinders at a chord of 0.04 mm, on main and with the cause removed | measurement the runs, repeatable from `probe.md`; volumes: closed-form cylinder `150 pi` and torus `126 pi^2` mm³, reference OpenCASCADE for the pipe, 203.980 mm³ | by hand, `record.md`; the table in the PR |
| O2 | The user can decide the rule change from one CR | given the candidates measured on the same shapes / when the CR is read / then it has the spec E4-05 text before and after, the in-house meshes of `closed/loft`, `closed/pipe`, `rational.step` and Cooke Lens 1 before and after (triangles, tets, smallest angle), the tests and NIST parts that change, and the row's bounds met or missed per shape | metamorphic the same parts, without and with the candidate | by hand, `record.md`; the CR |

## Non-goals

- The fix in `rumi-mesh-surf`, its tests and the new fixtures: the cause is a spec's rule, and the user approves spec text (ADR-0012). Next row, once the CR is accepted.
- The elliptic cylinder with a hole (#3595's second line): refused in another crate. Run once with the cause removed, the result goes on #3595.
- `rational.step` unsized (#2831): another path. The sized result above goes on the issue.
- The NIST sphere face (#3294) and spline fillet (#3438): only what the tier run shows is recorded.
- The chord's count on round cylinders (#3325): decided there.
- A sentence in the agent guide on `mesher: gmsh` for these shapes: the guide is in plan #3571's files. The PR's "For the roadmap" proposes it.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #3594, #3595 | related | stay open until the fix; each gets a comment with its cause and the CR |
| #2831 | related | not this cause; a comment says so |
| #3438 | related | same lead; a comment only if the tier run settles it |
| #3294, #3325 | related | not the row's |
| #2431, #2432, #2463, #2464, #2465, #2468 | related | backlog in `refine.rs`, which this plan does not edit |

## Constraints and assumptions

- No file under `crates/` or `fixtures/` changes. The probe runs in a scratch clone outside the tree, and its source is kept as text in `probe.md`.
- Assumption: a surface that finishes also volume-meshes. M1's first item tests it.
- Independent of plan #3571 (row AY, PR #3593): no shared file but `agent_docs/roadmap.md`.

## Decisions

No ADR, no core change, no new dependency. The CR proposes a change to spec E4-05 (Core) and, if an existing expectation would move, names it
(ADR-0011). The CR is not accepted or built here: it stays open for the user.

## Milestones

### M1: The cause on record and the change request open ✅ done 2027-01-01 GitHub: `P3668 M1: The cause on record and the change request open`

Demo: open `record.md`: one table says, per shape, what fails on main, what the cause is and what the mesh is without it; then the CR, which has the
exact text to approve and what it would change elsewhere. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3669 | Spike: the three shapes and the controls meshed through to tets, on main, with the cause removed and with Gmsh; the holed cylinder once | `ulimit -t 900; rumi-mesh-score one step-at <shape.step> 3 reference <runs dir>` in the scratch clone, with and without `RUMI_FIX=skip`, and `be` (`probe.md`) for counts per face and volume, because the scorer already runs every mesh check and Gmsh at the same size; considered stopping at the surface counts above, which cannot show a bound on tets met | `agent_docs/plans/3668-closed-bspline-overfill/record.md`, `.../probe.md` | none, a spike: the table, each cell from a logged run | none |
| #3670 | Spike: two candidate rules compared, and the CR with the better one's text. (A) a triangle bad by angle only takes no point when its circumcentre is outside its circle in the plane; (C) angle-only points stop after `MESH_FLOOR_PATIENCE` passes with no fall in thin triangles, chord points going on. Each on the three shapes, `closed/loft`, `closed/pipe`, `rational.step` and Cooke Lens 1; the better one on the tests of `rumi-mesh-surf` and `rumi-mesh-inhouse` and on the committed NIST tier. `11-quirks.md` gains the cause; the comments of Existing issues are posted | `be` and the scorer as in #3669 with `RUMI_FIX=skip` and `RUMI_FIX=stop`, because (A) stops the useless points and (C) changes no placement, so they bound the smallest edit; considered a finer scale in step 4, which keeps the `(u, v)` axes square and so cannot remove the leaning pipe's skew, and inserting the circle's centre in the plane, tried only if (A) and (C) both miss | `.../record.md`, `.../probe.md`, `agent_docs/knowledge/11-quirks.md` | none, a spike: the comparison table and the CR issue | #3669 |
| #3675 | The record, the quirks entry and the text of #3672 corrected against the run logs (review round 1: CR #3674 and backlog findings 4 to 7) | one item for all five because they edit the same record and come from the same logs; considered an issue each, five edits of one file in a row | `.../record.md`, `agent_docs/knowledge/11-quirks.md` | none, documents: each changed cell checked against its log | #3670 |
| #3676 | The open variant of C (rounds with no thin triangle don't count) measured and put in the record and #3672 (review round 2, findings 1 and 2) | a fifth switch in the probe because #3672 offers it as possibly better and a run takes seconds; considered leaving the guess for the fix row | `.../record.md`, `.../probe.md` | none, documents: each number from a logged run | #3675 |

Each spike is one worker run; what it has not measured by then goes in the record as not measured. The CR names every sentence of spec E4-05 step 6 it
changes: the 3D-angle rule, "The loop's end", and the Chord read's "placed, skipped and split exactly as the 3D-angle rule's", which would carry (A) over to
chord-bad triangles unless it gains an exception. The probe leaves those alone, so the CR says so or measures them too.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| Skipping leaves thin triangles the volume mesher handles badly | the candidate trades a refusal for a poor mesh | smallest angles and every check are in both tables; (C) is the alternative |
| The elliptic surface has about twice the round one's triangles (4,346 to 2,146) | the row's bound of twice the tets is close | the record gives the ratio; a miss is written in the CR, not hidden |
| The candidate moves a digest or a NIST outcome | the fix row needs an ADR and the user's label | the CR lists each one |

## Change log

- 2026-12-31 headless: planned from row BE. The cause was measured while planning, so the plan is its full record and the CR, with no fix (row: Choose, add or reorder rows).
- 2026-12-31 headless: no acceptance test in code: the plan ships no production code, and the row's evidence is tables in the PR, as O3 of plan #3559 (row: Choose, add or reorder rows).
- 2026-12-31 headless: spike-only, so M1 has no production code for a walking skeleton to hold; plan #2063 is the precedent for probes kept in a plan folder (row: Choose, add or reorder rows).
- 2026-12-31 critique on fable: 12 findings, 11 applied: `rational.step` compared (1), the chord rule's wording in the CR (2), why the loop does not end and candidate (C) (3), a wider switch signal (4), the chord claim (5), the issue comments (6), the spikes' box (7), the scorer in place of a second probe (8), `probe.md` in Files (9), the shapes' script in it (10), the plane-centre candidate kept only as a fallback (11). Finding 12 asked for nothing.
- 2026-12-31 headless: plan approved, its evidence and oracles with it (row: Choose, add or reorder rows).
- 2026-12-31 headless: #3669 met the switch signal: with the cause removed the leaning pipe's surface finishes but the volume mesher refuses it, and the elliptic cylinder has 3.50 times the round one's tets, over the row's twice. So the assumption that a surface that finishes also volume-meshes is wrong for the pipe. Go on to #3670, whose scope covers it: candidate A misses two bounds, so C and, if C misses too, the plane-centre fallback are measured, and the CR names each miss (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: CR #3672 (the rule change, spec E4-05) is filed without this plan's milestone and left open: it is the user's to decide, and its fix is a later row (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-31 headless: review M1 round 1, 3 blocking: CR #3673 (#3672's placeholder and the three issue comments, done at once) and CR #3674 (the torus's stop read from a discarded triangulation), both accepted; backlog findings 4 to 7 into M1 with CR #3674's fix as #3675 (row: milestone acceptance within the plan).
- 2026-12-31 headless: review M1 round 2, 0 blocking; findings 1 and 2 into M1 as #3676 (row: milestone acceptance within the plan).
- 2027-01-01 headless: review M1 round 3, 0 blocking, nothing pulled in. CR #3673 and CR #3674 resolved.
- 2027-01-01 headless: M1 accepted; O1 and O2 rest on logged runs, closed-form volumes and OpenCASCADE's, none on the user's eye (row: milestone acceptance within the plan).
- 2027-01-01 headless: no catch-up needed, `origin/main` (878f48ce) is an ancestor of the branch. `CLAUDE.md` commands re-verified: `scripts/setup.sh` reports hooks, Gmsh, CalculiX, cargo-deny and `uv` ok; `rumi tools` lists the tools; the three `rumi-mcp-*` bins build; the named scripts and docs exist. The full `scripts/check.sh` was green on ca8378ea, the last head that changed a file outside `DOCS_RE`.
- 2027-01-01 headless: Status done; roadmap row BE marked done (row: milestone acceptance within the plan).
- 2027-01-01 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
