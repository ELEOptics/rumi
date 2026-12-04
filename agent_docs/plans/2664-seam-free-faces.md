# Plan #2664: Seam-free faces

Status: approved 2026-12-01
Branch: `plan/2664-seam-free-faces` PR: #2692 Depends on: plan #2278 (done) Roadmap: `agent_docs/roadmap.md`, row AI
Course check: M1 — M1 takes the cylinder with no seam edge, and a hole across its cut, through every consumer (builder, checker, mass, query, default and sized mesher) and the reader; M2 repeats it at the poles and on the cone and torus. Switch signal: #2665's table finds a committed or fetched file whose counts break AF's count rule beyond Cooke solid 3's known +1; or `mass` returns `Failed` on a face of a committed or fetched file; or, after one CR on the cut, a full-turn cylinder of O3 fails `Check::SURFACE`; or M1 runs more than 64 items (four times its 16)

## Problem

A cylinder, cone, sphere or torus that goes all the way round has no edge where it closes, yet every such face carries a
seam edge, read from the file or invented by `topology.rs`. The seam rules of rows Y to AA are case by case, they refuse
valid parts (a hole across the invented seam, #1733; a torus band past half the tube, #1648), and `boss.step` does not mesh
(#2064). Row AF showed on a scratch copy that the mesher can cut the face itself and the B-rep needs no seam; the user said
`go` (ADR-0042 question 3, 2026-11-16). Row AH, which it waited for, merged on 2026-11-30.

## Ground truth (found while planning, at cc6a3c00)

- A turning loop is known without any seam rule: `pcurve::lift_loop` already sums each file loop's turns and throws them away. A loop of ±1 is a rim.
- Dropping a file's seam trims and splitting each bound "when it is back at its first vertex" (AF's `without_seams`) is wrong in two cases: a bound that starts mid-rim (#2080), and a hole across the seam, whose edges OCCT splits at the seam and puts in the outer bound as two open runs. Relinking the remaining trims end vertex to start vertex handles both.
- That second case has two seam edges on one closed direction, so "edges plus one per closed direction" undercounts OCCT there. AF's three files have none; the committed tier is unmeasured.
- `plan_split` calls `apex_rim_split`, `split_holes`, `two_circles`, `band_beside_circle` and `seam_point`, so keeping it keeps all five. It adds the split OCCT makes in a rim at the other rim's seam angle, and AF kept it. Deleting it may break the count rule, and keeping it leaves a seam rule. #2665 measures, the user decides on the spec item.
- Cap and apex faces (one rim, one pole) are full-turn faces too: triplet's lens caps have a file seam. AF kept their seam. Seam-free they are a rim loop and a one-trim `Singular` loop, the whole sphere's form.
- `builder.rs::widen_loop_closure` skips a gap of half a period or more (CR #1728), so a turning loop's closing joint gets no widening; `rumi-validate`'s `LoopClosure` refuses it; `query.rs`'s `Region` would close its polygon with a chord; `mass` has no cut; each must accept a turning loop before the reader emits one.
- The sized mesher (row Surface-source) post-dates AF: it splits boundary pieces through `EdgeCache`, keyed by `EdgeId`. A cut is a constraint with no `EdgeId`, so AF's `cut.patch` is not enough there.
- The surface swap's refusal (`the_swapped_plane_face_is_caught`) comes out of `seam_point`, which goes; it needs a new home.
- AK's branch (`plan/2470-volume-mesher`) adds ADR-0051 to 0053: AI's ADR takes the next free number at write time, not before. It shares no source file with AI.

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A full-turn analytic face reads with no seam edge | given `sphere.step`, `boss.step`, the Cooke, `triplet` and the committed NIST tier; when `read` runs; then no trim of a face with `Surface::analytic()` is `TrimKind::Seam`, every such face's turning loops are none, or two that turn opposite ways in one direction, and each `Brep` passes the full check | `property` the topology of a closed band; `reference` the file's own bounds | `crates/rumi-step/tests/seam_free.rs::cylinders_read_with_no_seam_edge` (M1), `::analytic_faces_read_with_no_seam_edge` (M2) |
| O2 | Counts follow AF's rule | given the same files; when `summary` runs; then faces equal OCCT's and edges plus one per closed direction of each full-turn face equal OCCT's edges less its degenerate ones; Cooke solid 3's known +1 excepted; `cut_hole`'s solids (two seam pieces on one closed direction) match as spec E3-06 fixes it from the user's answer on #2667 | `reference` OCCT through Gmsh (`<stem>.oracle.json`, ADR-0004) | `seam_free.rs::counts_follow_the_rule` and the changed assertions of `fixtures.rs`, `coverage.rs`, `corpus.rs` |
| O3 | Each full-turn face meshes watertight, `boss.step` included | given the same files, default `Params`; when `mesh` runs; then every solid passes `Check::SURFACE` and each full-turn face's area is within the chord bound of the row's base (today's mesh where it meshes, else closed form) | `reference` areas recorded at cc6a3c00, with the head; `closed-form` `sphere` 400π, `boss` 6π²−2π, 80π, 4π²+2π (AF's table); `property` `Check::SURFACE` | `crates/rumi-mesh-surf/tests/seam_free.rs::seam_free_faces_mesh_watertight` (M1 cylinders, M2 all), `::boss_meshes` (M2, #2064) |
| O4 | Mass holds | given every solid `curve_free.rs` records; when `mass::properties` runs; then each residual is at most its ADR-0047 figure floored at `MASS_OCCT_REL`, Cooke solid 3's at most 3.562e-4; and a builder-made face with one or three turning loops, or two turning the same way, is `Failed` | `reference` OCCT `.mass.json` (`no_mass_residual_rises`); `closed-form` the cylinder and sphere | `curve_free.rs::no_mass_residual_rises` (existing; one row per `cut_hole` solid added, no figure raised), `rumi_brep::mass::tests::turning_loops_that_do_not_pair_are_failed` |
| O5 | Queries answer on a seam-free face | given a builder-made seam-free cylinder and sphere; when `bbox`, `closest_point` and `point_on_face` run on points round the turn, on the closing line, inside a hole across that line and past a rim; then they give the closed form | `closed-form` cylinder and sphere | `rumi_brep::query::tests::{seam_free_cylinder_answers, seam_free_sphere_answers}` |
| O6 | A hole across the closing line is meshed, or refused with a typed error | given `fixtures/step/cut_hole.step`, a cylinder with a radial hole over the file's seam angle and the same hole clear of it; when `read`, `mass` and `mesh` run; then both read and both mesh watertight with volumes within the bound of OCCT's, the line moved off the hole (a typed `Failed` only when every start crosses one, on a builder-made face; M1) | `reference` OCCT (`cut_hole.oracle.json`, `cut_hole.mass.json`) | `crates/rumi-mesh-surf/tests/seam_free.rs::a_hole_across_the_cut_is_meshed` |
| O7 | The seam rules are gone from `topology.rs` and ADR-0042 is accepted | given spec E3-06 as amended, listing literally the functions gone and those kept for B-spline faces; when the demo greps `topology.rs`; then none of the gone list remains, the suites are green, ADR-0042 is accepted with question 3 rewritten to what was built, and the fetched scoreboard stands in Facts at 32 of 32 | `spec` E3-06's list; `user` the approvals; `reference` OCCT for the scoreboard | the grep, the approval comments and the scoreboard print (measurements; printed at M1's demo too) |

## Non-goals

- Deleting what `plan_split` calls, if the user answers `keep-splits` on #2667.
- B-spline faces: `synthesise_closed_seam`, `band_seam`, `plan_band_split` and `closed_seam_trims`' B-spline path stay (ADR-0042 leaves them alone).
- A torus closed in both directions: stays `Unsupported`, typed (no fixture has one).
- `#2635` (recovery on Cooke solid 4's cone): its own row candidate. A seam-free cone changes that mesh; the ignored test stays ignored unless it passes unchanged.
- Sized meshing of a face with two poles or a wide cap: stays `NotImplemented` (spec E4-05 step 4).
- E4-10, the CLI, phos-core: no consumer outside rumi names the seam.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #2064 | absorb | M2: #2681's `boss_meshes` |
| #2080, #2081 | absorb | M1's relinking; the one `turns` helper used by builder, checker, mass and mesher |
| #1733, #1648 | absorb | M1: the hole across the closing line; M2: the torus side from the rims' direction |
| #1745 | absorb | M2: an apex rim is a turning loop, whatever its shape |
| #2503 | absorb | M2: `whole_sphere` builds no seam |
| #2421, #2469 | absorb | M1's spec item, E4-05's loop-end wording |
| #2082 | supersede | the patch is replaced by production code |
| #2391, #2611 | supersede | already on main (048de28e; `dirs` is bound once in `lift_loop`); closed as Fixed elsewhere with the evidence |
| #1973, #1975 | related | the B-spline band path, which stays |
| #1734, #1804, #885, #886, #2092, #1790, #1746, #1196, #1122, #2392, #2575 | related | code or specs this plan does not change; #1734's partial-turn mean stays |
| #2635, #2647 | related | the row candidate after AK |

## Constraints and assumptions

- Row base: `main` at `cc6a3c00`; R5 at 32 of 32.
- The gate is green at every commit: consumers accept a turning loop first (no reader emits one), then the reader switches kind by kind.
- The cut's 3D position starts at the first rim's first vertex, where today's seam runs, so the Cooke's default mesh is expected unchanged (AF: equal counts).
- Assumptions #2665 and #2666 test: AF's count rule on the committed and fetched tiers, two-piece seams and rim splits; AF's results on lifted trims, `triplet`, caps and apexes; the Cooke's default mesh bit for bit (ADR-0052: `recover` ran away on 8e-15 differences, so equal counts prove nothing).
- Rows of this shape run four times their planned items; AI / R5's kill signal is four times this plan's 27 items, 108. A count break found by #2665 is that kill row's escalation, with its own three options, never a spec option.
- AK merges beside this plan: whoever merges second re-runs the gate, `r6.rs` included.

## Decisions

- ADR-0042: M1's demo gives question 3 its verdict; accepted, with "as built", at M2's end. ADR-0011: a new ADR (`proposed`, next free number at write time) names each test changed or removed and each `rumi-mesh-tet` figure that moves; the user decides it, and the label is on the PR before #2676. The label passes every later hit, so each milestone's last item compares `scripts/check-immutable.sh`'s hits with the ADR, and a hit the ADR does not name is a CR.
- ADR-0012: the spec amendment is approved before the code that rests on it.

Core changes, approved with this plan: specs E1-06 (`LoopClosure`, `widen_loop_closure`), E3-05 (contours, the cut term), E3-06, E4-05; `CONVENTIONS.md` (the outer loop of a face with turning loops); ADR-0042; the new ADR; `SolidSummary` gains `turns` (public API, additive apart from struct literals, phos-core constructs none); `rumi_brep::query::turns` (new).

## Milestones

Docs exemption, as plan #2278's: a crate README, `11-quirks.md` or a test file ADR-listed by #2668 beside an item's source file does not count against its two files.

### M1: a full-turn cylinder, a hole across its cut included, reads, weighs and meshes with no seam GitHub: `P2664 M1: Seam-free cylinders`

Demo: `cargo test -p rumi-step --test seam_free -- --nocapture` prints, per file, 0 seam trims on cylinders, the turns and
`edges + turns = OCCT`; `cargo test -p rumi-mesh-surf --test seam_free -- --nocapture` prints each cylinder's area beside its
reference, and `cut_hole` watertight; renders of the Cooke barrel and `cut_hole`; the fetched scoreboard (#2690's command), 32 of 32;
`check-immutable.sh`'s hits beside the ADR's list; ADR-0042's question 3 verdict. Proves: O1 to O5 for the cylinder, O6.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2665 | Spike (an hour): a read-only probe in a scratch copy of today's tree prints, per full-turn face of the committed and fetched tiers, its distinct `TrimKind::Seam` edges, its `plan_split` halves, and the count rule with and without the halves; also `cut_hole.step` generated there | today's tree suffices because the tests hold `edges` equal to OCCT's, so AF's rule holds exactly when a full-turn face has one distinct seam edge per closed direction; considered counting on a rebased seam-free reader, which answers later | none (an issue comment) | the table (a measurement) |  |
| #2666 | Spike, one session: AF's `seam.patch`, `cut.patch` and `mass.patch` rebased on lifted trims in a `git archive` copy, caps and apexes seam-free as new code, default mesher; report each mass residual, every red of the workspace's suites (`recovery.rs` included), whether the Cooke's mesh is bit for bit today's, whether the chart takes a cap with no seam unchanged, and each existing test that names a seam | rebased because AF ran on `fff63b8e`, before AG and AH rewrote the reader; considered trusting AF's tables, which exclude caps, `triplet` and the tier | none (an issue comment) | the table (a measurement) | #2665 |
| #2785 | Spike, one session: on #2666's rebased seam-free reader with `plan_split` skipped, per solid of #2665's 23 with rim splits: read or typed error, `edges + turns` against OCCT, the mass residual, `Check::SURFACE`; the other solids unchanged; reds beyond ADR-0057; the lines that go (user, #2782) | on the rebased reader because #2665 showed today's reader refuses all 23 without the splits, which says nothing about a seam-free one; considered measuring after #2678, which puts the choice after the code resting on it | none (an issue comment) | the table (a measurement) | #2666 |
| #2667 | Amend specs E1-06, E3-05, E3-06 and E4-05 and `CONVENTIONS.md`: turning loops, which rim is `Outer`, the pairing rule, the cut, the count of a two-piece seam, and #2421 and #2469's wording; the issue asks `keep-splits` or `drop-splits` with the literal list of functions gone under each, and #2785's table | forced (ADR-0012; Core); one issue because one approval is asked | the four specs, `CONVENTIONS.md` | the user's approval on the issue | #2666, #2785 |
| #2668 | ADR, `proposed`: the tests AI changes or removes, from #2666's list, with its site link | forced (ADR-0011; `workflow.md`, Docs: the symlink and nav line) | `agent_docs/adr/<next>-ai-test-changes.md`, `dev_docs/adr/`, `zensical.toml` | the user's decision on its escalation and the label on the PR | #2666 |
| #2669 | `rumi_brep::query::turns(&Brep, LoopId)`: the whole periods a loop's pcurves travel in each closed direction | one helper beside `surface_periods` because the builder, checker, mass, query and mesher need one answer (#2081 was two); considered a flag stored on `Loop`, a second source of truth | `crates/rumi-brep/src/query.rs`, `crates/rumi-brep/README.md` | `query::tests::turns_counts_whole_periods` | #2667 |
| #2670 | `widen_loop_closure` measures a turning loop's closing joint modulo its period | in the builder because a rim of several arcs may close by a period and a remainder, which the half-period skip (CR #1728) leaves unwidened; considered leaving it, which fails such a rim in `LoopClosure` (a single-edge rim needs nothing) | `crates/rumi-brep/src/builder.rs` | `builder::tests::a_turning_loops_remainder_widens_its_trims` | #2669 |
| #2671 | `LoopClosure` accepts a period at the closing joint of a loop that turns by it, within the trims' `ParamTol` | at the closing joint only because `lift_loop` always puts the step there; considered AF's period at any one joint, which accepts a pcurve on the wrong branch mid-loop | `crates/rumi-validate/src/brep/trims.rs`, `crates/rumi-validate/README.md` | `trims::tests::{a_turning_loop_closes, a_period_gap_in_a_loop_that_does_not_turn_fails, a_loop_that_turns_twice_fails}` | #2669 |
| #2672 | `mass` joins two opposite turning loops by a there-and-back segment; any other count is `Failed` | AF's term because it is independent of the path, so holes need nothing and it reproduced today's seam trims; considered virtual trims, which every reader of `Loop::trims` would see | `crates/rumi-brep/src/mass.rs`, `crates/rumi-brep/README.md` | `mass::tests::{a_seam_free_cylinder_matches_closed_form, turning_loops_that_do_not_pair_are_failed}` | #2669 |
| #2673 | `Region` joins the two turning loops into one closed polygon; holes keep the every-period test | a joined polygon because `contains` already tiles it by periods; considered a ray count against the rims, a second predicate | `crates/rumi-brep/src/query.rs`, `crates/rumi-brep/README.md` | `query::tests::{seam_free_cylinder_answers, seam_free_sphere_answers, a_hole_across_the_closing_line_is_outside}` | #2669 |
| #2674 | `EdgeCache` holds a face's cut: keyed by `FaceId`, its end nodes and `(u, v)` fixed on first use and never recomputed, sampled (default and sized) and split like a seam edge, its splits in `SplitReport` | in the cache because step 6's rounds find and split a piece there and ADR-0050's seam piece is the same case; considered splitting inside the face with no cache change, which makes a second split rule mid-refinement | `crates/rumi-mesh-surf/src/edges.rs`, `crates/rumi-mesh-surf/src/lib.rs` | `edges::tests::{a_cut_is_sampled_once_and_shared, a_cut_piece_splits_at_its_midpoint, a_cut_survives_a_rim_split}`, `tests::a_cut_split_is_reported_and_its_face_redone` | #2667 |
| #2675 | The mesher cuts a face with two turning loops, from the first rim's first point to the nearest point of the second; the uv box, scale and hole seeds come from the joined ring; a line that crosses a hole (at its period in the strip, `orient3d` at z = 0 through `rumi-predicates`) moves to the next start, and none left is `Failed` | from the first rim's first point because today's seam runs there; considered the shortest line over all pairs, which moves every mesh. `orient3d` at z = 0 before any node is made because `can_add_constraint` answers after the cut is in the CDT | `crates/rumi-mesh-surf/src/face.rs`, `crates/rumi-mesh-surf/README.md`, `crates/rumi-mesh-surf/Cargo.toml`, `Cargo.lock`, `crates/rumi-mesh-surf/src/edges.rs` (CR #2822) | `face::tests::{a_seam_free_cylinder_meshes, a_sized_seam_free_cylinder_meshes, the_cut_moves_off_a_hole, a_face_with_no_free_cut_is_failed}` | #2673, #2674 |
| #2676 | `SolidSummary::turns`; the count assertions of `fixtures.rs`, `coverage.rs` and `corpus.rs`' scorer become `edges + turns` (0 until the reader switches) | a field because the Summary is the spec's comparison rule and each assertion then shows the change; considered a test-only helper, which leaves the scorer and `Summary` disagreeing | `crates/rumi-step/src/summary.rs`, `crates/rumi-step/README.md` (+ #2668's tests) | `summary::tests::turns_counts_a_seam_free_face` | #2668, #2669 |
| #2776 | Spike, one session: the root cause of each of the five committed NIST files that do not mesh on `main` at default `Params` (`nist_ctc_01`, `ftc_07`, `ftc_10`: insertion budget; `ctc_05`: the gap gate; `ftc_06`: coincident nodes), with the smallest fix and its test per cause; a fix item is filed per cause | one spike for the five because they fail three ways and a fix is sized only once its cause is known; considered a fix item per file now, which guesses the cause (CR #2694 rejected on #2695) | none (an issue comment) | the table (a measurement) | #2666 |
| #2777 | `refine`: a triangle whose longest 3D edge is under `MESH_MIN_PIECE` is not bad by normal angle, so a full-turn apex cone meshes (#2776 cause 1: `ctc_01`, `ftc_06`) | a size floor on the normal test because a cone's normal depends on u only, so the apex fan is bad at any size, and such a triangle sags under the chord; considered a special case for `Singular` rows, a second rule for the same fan | `crates/rumi-mesh-surf/src/refine.rs` | `refine::tests::a_full_turn_cone_apex_has_no_two_nodes_within_coincident` | #2776 |
| #2790 | `rumi-mesh-surf`'s README states that a triangle whose longest lifted 3D edge is under `MESH_MIN_PIECE` is never bad by normal angle, the chord test still applying (CR #2788) | one sentence in the README's refinement lines because that is where the bad-triangle rule is described; considered a `11-quirks.md` entry, which is for surprises, not the rule | `crates/rumi-mesh-surf/README.md` | none (a doc) | #2777 |
| #2793 | Spec E4-05 step 6's bad-triangle rule states that a triangle whose longest lifted 3D edge is under `MESH_MIN_PIECE` is never bad by normal angle, the chord test still applying (CR #2789) | one sentence in step 6's bad-triangle rule because that is where the spec states the rule; considered a footnote under the step, which a reader of the rule can miss | `agent_docs/specs/E4-05-surface-mesher.md` | none (a doc) | #2790 |
| #2778 | `refine` asks a boundary-piece split when a bad triangle cannot take a node (#2776 cause 2: `ftc_07`, `ftc_10`) | through step 6's boundary-piece split because `mesh` already redoes a face after an ask; considered the nearest point in `UvScale::miss`, which the spike measured breaking `sphere`, `rational`, `pole_row` and `triplet` | `crates/rumi-mesh-surf/src/refine.rs` | `refine::tests::a_sliver_of_three_collinear_boundary_samples_splits_its_piece` | #2777 |
| #2779 | `triangulate`'s sample-to-face check allows `COINCIDENT` of round-off past the edge's tolerance (#2776 cause 3: `ftc_07`) | `COINCIDENT` because it is the existing distance below which two points are one; considered a new constant, which the tolerance rule forbids without need | `crates/rumi-mesh-surf/src/face.rs` | `face::tests::an_edge_sample_a_round_off_past_its_tolerance_triangulates` | #2776 |
| #2786 | `BrepBuilder::heal` moves a vertex to the midpoint of its farthest pair of edge ends when they are within `heal`; spec E3-10 amended; `nist_ctc_05` read with `read_healed` meshes at default `Params` (CR #2780, user on #2784) | the farthest pair's midpoint because it minimises the largest distance to the ends that set the gap; considered the centroid with a looser bound, which still lets one outlier set the tolerance | `agent_docs/specs/E3-10-brep-healing.md`, `crates/rumi-brep/src/builder.rs` | `builder::tests::heal_moves_a_vertex_to_the_midpoint_of_its_farthest_ends`, a `rumi-mesh-surf` test meshing the healed `nist_ctc_05` | #2777 |
| #2821 | Spec E3-05's cut term states that the there-and-back passes sit a period apart and add `integral F(u1, v) dv` between the rims' `v`, signed by their order; only `[1, 0]` with `[-1, 0]` on a surface not closed in `v` is accepted (CR #2818) | rewrite the paragraph in place because that is where the spec states the cut; considered a correction note under step 1, which leaves the wrong sentence for a reader to find first | `agent_docs/specs/E3-05-brep-queries.md` | none (a doc) |  |
| #2829 | Spec E3-06's item 3, the pairing rule, states the reader's kept errors: a lone rim with no file seam, and same-way fitted B-spline rims, are `Unsupported` with the surface's id; the rest `LoopNotClosed` (CR #2827) | amend item 3 in place because that is where the spec states the pairing errors; considered a note under the item, which leaves the wrong sentence for a reader to find first | `agent_docs/specs/E3-06-step-reader.md` | none (a doc) |  |
| #2841 | ADR-0057 section A's `fixtures.rs` row also names `octant_matches_the_oracle` and `matches_the_records` (with its callers): `edges + turns` equals OCCT's (CR #2833) | add them to the existing row because it already states the same change for the other count assertions; considered a new row, which repeats the Now and Becomes cells | `agent_docs/adr/0057-ai-test-changes.md` | none (a doc) |  |
| #2677 | O1 to O4 (cylinders) and O6 acceptance tests, skipped; areas recorded at `cc6a3c00` | forced (`workflow.md`, TDD) | `crates/rumi-step/tests/seam_free.rs`, `crates/rumi-mesh-surf/tests/seam_free.rs` | the tests (ignored) | #2676, #2776, #2777, #2778, #2779, #2786 |
| #2678 | `read` gives a cylinder face no seam: an edge used twice in the face in opposite senses is dropped, the rest relinked end vertex to start vertex, `lift_loop` returns its turns, the rims pair or the surface is `Unsupported`; rims at one height still name the `ADVANCED_FACE` (the swap) | by the turn sum because it decides what `two_circles`, `band_beside_circle`, `about_axis` and `full_turn` guess from samples; considered dropping the seam after `synthesise_seam`, which keeps the rules the row removes | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/pcurve.rs`, `crates/rumi-step/README.md` (+ #2668's tests), `crates/rumi-mesh-surf/src/refine.rs`'s ADR-0057 E test (CR #2826) | `topology::tests::{a_seamed_bound_relinks_into_its_rims, a_bound_that_starts_mid_rim_relinks, unpaired_rims_are_unsupported}` | #2670, #2671, #2672, #2675, #2677 |
| #2819 | `SolidSummary::turns` counts, per full-turn face and closed direction, the distinct seam edges the file gave there (one when it gave none), so a two-piece seam counts 2 (spec E3-06's `turns`) | the reader records each face's dropped seam pieces per direction on `StepSolid`, beside `widened`, and `summary` reads them, because only the reader sees the file's seam edges; considered recounting them from the file in `summary`, which would parse twice | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/src/summary.rs`, `crates/rumi-step/README.md` | `summary::tests::turns_counts_each_seam_piece` | #2678 |
| #2679 | `fixtures/step/cut_hole.py` writes `cut_hole.step` (a radial hole over the seam, and the same hole clear of it) with its oracle and mass records; one `BASE_RESIDUAL` row per solid | a Gmsh `occ` script as the other fixtures because OCCT then splits the seam and the hole's edges itself; considered hand-written STEP, which has no OCCT record. After the reader because the read-all tests pick the file up | `fixtures/step/cut_hole.*`, `fixtures/README.md`, `crates/rumi-step/tests/curve_free.rs` | `no_mass_residual_rises`, `a_hole_across_the_cut_is_meshed` (run ignored) | #2678, #2819 |
| #2680 | Unskip M1's acceptance tests; `check-immutable.sh`'s hits compared with the ADR | forced (`workflow.md`, TDD) | the two `seam_free.rs` | all green | all above |

### M2: cones, tori and poles; the seam rules gone GitHub: `P2664 M2: Seam-free cones, tori and poles`

Demo: the two `seam_free` commands of M1, now printing 0 seam trims on every analytic face and `boss_meshes ... ok`; a render of
`boss.step`; `awk` over `topology.rs` for E3-06's gone list, printing nothing; the scoreboard, 32 of 32; ADR-0042. Proves: O1 to O5, O7.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2681 | M2's acceptance tests, skipped (`boss_meshes` and #2064 included) | forced (`workflow.md`, TDD) | the two `seam_free.rs` | the tests (ignored) | #2680 |
| #2682 | The mesher takes a loop of one `Singular` trim: its vertex gets a node and the cut runs rim to pole or pole to pole | a node per pole vertex in `mesh` because no edge reaches it now; considered a degenerate edge, which the counts would see | `crates/rumi-mesh-surf/src/lib.rs`, `crates/rumi-mesh-surf/src/face.rs` | `face::tests::a_pole_loop_meshes` | #2681 |
| #2683 | The sized chart takes a rim and a one-trim pole loop with no seam (test-only unless #2666 found a red) | a test first because the chart draws no cut and one pole point adds no constraint (`chart.rs:306`); considered cutting in the chart, a constraint it does not need | `crates/rumi-mesh-surf/src/chart.rs` | `chart::tests::a_cap_with_no_seam_meshes_in_the_chart` | #2682 |
| #2684 | `read` gives a cone band no seam, off-circle rims lifted; what it orphans goes, with #2668's tests | the cylinder's path because a cone's rims turn alike; considered the fitted branch for an off-circle rim, the exception ADR-0042 promised to remove | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `topology::tests::an_off_circle_cone_rim_is_lifted` | #2681 |
| #2685 | `read` gives a torus band no seam, its tube range from the rim that turns with the face to the one against it (#1648); what it orphans goes, with #2668's tests | from the rims' direction because it says which side the face is past half the tube too; considered the circular mean, which flips for two rims (#1734) | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `topology::tests::a_torus_band_past_half_the_tube_reads` | #2684 |
| #2686 | `read` gives the whole sphere two one-trim pole loops and no meridian (#2503) | AF's form because the checkers accept it; considered one loop of two poles, which no contour closes | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `topology::tests::the_whole_sphere_has_no_edge` | #2683 |
| #2687 | `read` gives a cap or apex face no seam: a turning rim of any shape and a one-trim pole loop (#1745); what it orphans goes, with #2668's tests | by the rim's turn because it says the pole is inside; considered `about_axis`, which refuses an oblique rim | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | `topology::tests::{an_oblique_apex_rim_reads, a_cap_has_a_rim_and_a_pole_loop}` | #2685, #2686 |
| #2688 | `plan_split` and what it calls kept or deleted, as the user answered on #2667 | forced (the answer on #2667; O7's list) | `crates/rumi-step/src/topology.rs`, `crates/rumi-step/README.md` | the suites, and one genuine new test of kept code if it deletes (papercut 2026-11-29) | #2687 |
| #2689 | `11-quirks.md` gets what the row learned; ADR-0042's question 3 rewritten as built, accepted on the user's answer | forced (the row's exit: ADR-0042 accepted) | `agent_docs/adr/0042-import-topology-analytic-surfaces-measured-gaps.md`, `agent_docs/knowledge/11-quirks.md` | the user's decision (a measurement) | #2688 |
| #2690 | The end-of-row scoreboard in Facts: `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test --release -p rumi-step --test corpus -- --nocapture` prints 32 of 32 `Matched`, 1 OCCT-refused, under `edges + turns` | forced (the row's exit; R5's command) | `agent_docs/roadmap.md` | the print (a measurement) | #2688 |
| #2691 | Unskip M2's acceptance tests; `check-immutable.sh`'s hits compared with the ADR | forced (`workflow.md`, TDD) | the two `seam_free.rs` | all green | all above |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A file's counts break AF's rule (two-piece seams, rim splits) | the row's kill signal | #2665 measures first; a break is the kill row's escalation before any code |
| The cut moves when a neighbour splits a rim | the sized mesher runs to its round cap | #2674 fixes the cut on first use |
| A `rumi-mesh-tet` figure moves | an ADR-0011 change beside AK | #2666 runs `recovery.rs`; #2668 names it; `r6.rs` re-run by whoever merges second |

## Change log

- 2026-12-01 headless: scope is row AI's exit, in two milestones and 27 items; every kind of face but the B-spline and the both-ways torus (row: Choose, add or reorder rows).
- 2026-12-01 headless: cap and apex faces are full-turn faces and go seam-free too, where AF kept their seam (row: Choose, add or reorder rows; the exit says each full-turn face).
- 2026-12-01 headless: the conflict between the exit's count rule and "the seam rules gone" (`plan_split`) is put to the user on the spec item, not decided here (row: deviating from this roadmap, user).
- 2026-12-01 headless: the critic (fable) applied: the count probe before the rebase, a count break as the kill row's escalation, the hole across the cut in M1, deletions with the kind that orphans them, the cut fixed on first use, the joined ring's box, `lib.rs`, READMEs, `CONVENTIONS.md` and `curve_free.rs` in Files, the scoreboard at M1 too, M3 folded into M2 (row: Choose, add or reorder rows).
- 2026-12-01 headless: contested Approach cells decided for the draft's shape: the cut in `EdgeCache` (critic: split inside its own face; kept because step 6 has one split rule and ADR-0050's seam piece is the same case), the crossing test by `orient2d` (critic: `can_add_constraint`; kept because it answers before nodes exist), `SolidSummary::turns` (critic: a test helper; kept because the scorer and `Summary` must agree) (row: Choose, add or reorder rows).
- 2026-12-03 #2695 (user): reject repair the mesher for the five first. determine the root causes of why each don't mesh, and then develop fixes.
- 2026-12-03 CR #2694 (user, #2695): reject repair the mesher for the five first. determine the root causes of why each don't mesh, and then develop fixes.
- 2026-12-03 headless: the answer on #2695 becomes spike #2776 in M1 (root causes of the five), its fix items filed from its table, and #2677 after them; O3 and the row's exit unchanged (row: milestone scope within the plan, from the user's answer).
- 2026-12-03 headless: spike #2776's table gives three fix items in M1, #2777 (apex guard), #2778 (boundary-piece split for an uninsertable bad triangle) and #2779 (round-off slack), each before #2677; `ctc_05`'s gate is CR #2780, a Core heal change (E3-10) or O3 excluding the file, put to the user (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-03 #2782 (user): reject run a spike on drop-splits so we know its impact prior to choosing the path
- 2026-12-03 #2783 (user): accept
- 2026-12-03 #2784 (user): accept
- 2026-12-03 headless: the reject on #2782 becomes spike #2785 in M1 (drop-splits measured on the rebased seam-free reader); #2667 runs again after it, with its table, and asks again (row: milestone scope within the plan, from the user's answer).
- 2026-12-03 headless: CR #2780 accepted on #2784 becomes #2786 in M1, after #2777 and before #2677; O3 reads "read with `read_healed`" for `nist_ctc_05` (row: milestone scope within the plan, from the user's answer).
- 2026-12-03 headless: ADR-0057 accepted on #2783, with `tests-changed-approved` on #2692; #2668 done (row: milestone scope within the plan, from the user's answer).
- 2026-12-03 headless: CR #2787 (#2779's red test) rejected as drafted and re-scoped: the test triangulates the committed `nist_ftc_07_asme1_rd` face 71, Files unchanged (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-03 headless: stale-doc CR #2788 accepted as #2790 in M1 (the crate README); CR #2789 (spec E4-05, Core) put to the user (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-03 #2792 (user): accept
- 2026-12-03 CR #2789 (user, #2792): accept
- 2026-12-03 headless: CR #2789 accepted on #2792 becomes #2793 in M1 (spec E4-05's bad-triangle rule), after #2790 (row: milestone scope within the plan, from the user's answer).
- 2026-12-03 #2796 (user): keep-splits
- 2026-12-03 headless: #2676 counts one `turns` per turning direction; spec E3-06 counts each seam piece the file gave, so #2819 is added in M1 after #2678 and before #2679 (row: milestone scope within the plan).
- 2026-12-03 headless: stale-doc CR #2818 (spec E3-05's cut term, Core) put to the user (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-03 #2820 (user): accept
- 2026-12-03 CR #2818 (user, #2820): accept
- 2026-12-03 headless: CR #2818 accepted on #2820 becomes #2821 in M1 (spec E3-05's cut term) (row: milestone scope within the plan, from the user's answer).
- 2026-12-03 headless: CR #2822 (#2675 needs `rumi-predicates` in `rumi-mesh-surf`) accepted and #2675 widened to the dependency, `Cargo.lock` and `edges.rs`'s `allow(dead_code)`; `orient2d` reads `orient3d` at z = 0, as spec E3-05 does, no predicates API change (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-03 headless: #2677 records its areas at `5f0dcc85`, not `cc6a3c00`, because five NIST files did not mesh there; `boss` already meshes at that head, noted for #2681 (`boss_meshes`, #2064) (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-03 headless: CR #2826 (the seam-free reader turns `refine::tests::encroached_piece_splits_in_both_faces` red; ADR-0057 E names its change) accepted and #2678 widened to that test in `refine.rs`, so the reader and the test land in one commit (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-03 headless: stale-doc CR #2827 (spec E3-06's pairing rule, Core) put to the user on #2828 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-03 #2828 (user): accept
- 2026-12-03 CR #2827 (user, #2828): accept
- 2026-12-03 headless: CR #2827 accepted on #2828 becomes #2829 in M1 (spec E3-06's pairing rule) (row: milestone scope within the plan, from the user's answer).
- 2026-12-03 headless: CR #2830 (#2680's unskip meets the seeded `beyond_far` defect, whose gap refusal at the default chord is by design and outside O3's files) accepted; #2680 asserts that refusal in `seam_free_faces_mesh_watertight` and goes on, no assertion changed (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-03 headless: CR #2832 accepted: `seam_free_faces_mesh_watertight` skips `cut_hole` (O6's test covers it against OCCT; recording areas from the code under test is no oracle) and `rational` (fails at the merge-base `cc6a3c00`, backlog #2831), both outside O3's given files (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-03 headless: CR #2833 (ADR-0057 section A's table omits `octant_matches_the_oracle` and `matches_the_records`, two `edges + turns` hits from #2676) put to the user on #2834 (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-03 #2834 (user): accept
- 2026-12-03 CR #2833 (user, #2834): accept
- 2026-12-03 headless: CR #2833 accepted on #2834 becomes #2841 in M1 (ADR-0057 section A names the two `fixtures.rs` hits) (row: milestone scope within the plan, from the user's answer).
