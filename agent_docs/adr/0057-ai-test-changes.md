# ADR-0057: The existing tests row AI removes or changes

Status: accepted 2026-12-03 (the user's `accept` on [#2783]; `tests-changed-approved` on PR [#2692])
Date: 2026-12-03

Plan: [#2664] (Seam-free faces), row AI, milestone M1, issue [#2668]; spike [#2666]; specs E1-06, E3-05, E3-06 and E4-05 as amended ([#2667]).

## Context

Row AI makes a full-turn analytic face read with no seam edge. Spike [#2666] rebased AF's seam-free patches on today's
reader in a scratch copy: 991 tests passed before and 946 passed, 45 failed after. 21 of the 45 name a seam in their
name, doc comment or code. `scripts/check-immutable.sh` fails on any removed `#[test]`, renamed test or removed assertion
line without an ADR and the `tests-changed-approved` label (ADR-0011), so the tests are named here before the item that
changes them (ADR-0047 and ADR-0048 are the precedents).

What this list is: the 45 reds of the scratch run, each placed in the item that orphans it. What it is not: the hits of
`scripts/check-immutable.sh`, which the spike did not run (its report says so). Each milestone's last item compares the
script's hits with this list; a hit this ADR does not name is a CR, never an edit.

The scratch run had no rim pairing rule, no `query` support and no cut in `EdgeCache` (items [#2670] to [#2675]), so
groups C and D below are partly the unrebased answers. Where a "Becomes" cell is a scratch figure it is marked
(scratch); the item that makes the change re-measures it and states any difference in the PR, and a difference that is
not an improvement of the same assertion is a CR amending this ADR.

## Decision

The user approves, with the `tests-changed-approved` label on the PR, the changes below. No other existing test,
assertion, tolerance or expected value changes under this ADR.

A rename counts as a removal and an addition for the script. Every test that is renamed here has a new test of the new
behaviour with the new name, and the new assertion is written to the new spec, never copied from the scratch run.

### A. Counts: `edges + turns` (M1 for cylinders, [#2676], [#2678]; M2 for cones, tori, spheres, [#2684] to [#2687])

The seam edge is gone from the read, so the edge count of a full-turn face falls and `SolidSummary::turns` carries the
closed directions ([#2676]). `fixtures.rs`, `coverage.rs` and `corpus.rs`' scorer compare `edges + turns` with OCCT's
edges (spec E3-06, "Summary and the oracle comparison"); `turns` is 0 until the reader switches, so [#2676] changes no
figure.

| Test | File | Now | Becomes |
| -- | -- | -- | -- |
| `analytic_fixtures_match_the_oracle`, `cooke_matches_the_oracle`, `apex_matches_the_oracle`, `octant_matches_the_oracle`, and the helper `matches_the_records` (called by `seam_fillet`, `closure_gap`, `band`, `pole_row` and `band_skew`) | `crates/rumi-step/tests/fixtures.rs` | the summary's `edges` equals OCCT's volume | `edges + turns` equals it (the scratch run: `triplet` solid 0 has 14 edges against OCCT's 21 before the term) |
| `boss_matches_the_oracle` | `crates/rumi-step/tests/coverage.rs` | the same | the same |
| `scores_occt_refused_and_mismatched`, `tolerance_follows_the_solid_not_the_name`, `scores_a_tier_of_fixtures`, `off_surface_edges_widen_within_the_uncertainty`, `cylinder_file_matches`, `committed_tier_scores`, `committed_tier_matches` | `crates/rumi-step/tests/corpus.rs` | the scorer compares `edges` (`Mismatched("counts")` otherwise) | the scorer compares `edges + turns`; each test's expectation (`Matched`, the tier counts) is unchanged |
| `boss_reads_and_validates` | `crates/rumi-step/src/topology.rs` | the boss's face and edge counts with seams | the counts without them (scratch; the item prints them) |

`Matched` stays the expectation of every corpus test: the change is to what is counted, not to what must agree. Cooke
solid 3's known +1 stays inside the rule's exception, unchanged.

### B. The synthesised seam is gone (M1, [#2678], cylinders; M2, [#2684] to [#2687], the rest)

These tests read a file with no seam and assert the seam `synthesise_seam` added. They are renamed to what the reader
now does, and their counts fall by the seam edge. The new names are the old with "reads_with_a_synthesised_seam"
replaced by "reads_with_no_seam" and likewise for the others.

| Test (`crates/rumi-step/src/topology.rs`) | Now | Becomes |
| -- | -- | -- |
| `seamless_cylinder_reads_with_a_synthesised_seam` | 3 faces, 3 edges | 3 faces, 2 edges, 1 turn on the barrel (scratch: (3, 2)); renamed |
| `seamless_cone_reads_with_a_synthesised_seam` | 3 faces, 3 edges | 3 faces, 2 edges (scratch); renamed; [#2684] |
| `seamless_cylinder_with_a_closed_hole_reads_with_a_synthesised_seam` | `inner_loops == 1` | the hole is the one inner loop; the second rim is a turning loop, not an inner loop, under the spec's `Outer` rule (scratch counted 2, which is the unrebased answer); renamed |
| `seamless_band_of_arcs_beside_a_closed_circle_reads_with_a_synthesised_seam` | 3 faces, 14 edges | 3 faces, 13 edges (scratch); renamed |
| `seamless_band_beside_a_circle_at_another_angle_splits_the_circle_at_the_seam` | 3 faces, 15 edges | `keep-splits`: 3 faces, 14 edges (scratch); `drop-splits`: the figure the item measures, a CR if it is not one less split edge than `keep-splits`; renamed |
| `seamless_cylinder_circles_at_differing_angles_read_with_a_split` | 3 faces, 4 edges | `keep-splits`: 3 faces, 3 edges (scratch); `drop-splits`: 3 faces, 2 edges and the circles stay whole; renamed if "split" leaves its name |
| `seamless_torus_circles_at_differing_angles_read_with_a_split` | 3 faces, 4 edges | as the cylinder's: `keep-splits` 3, `drop-splits` 2; [#2685] |
| `apex_cone_whose_rim_vertex_is_off_the_reference_direction_splits_the_rim_at_the_seam` | 2 faces, 3 edges | `keep-splits`: 2 faces, 2 edges (scratch); `drop-splits`: 2 faces, 2 edges, the rim whole; renamed; [#2687] |

Removed, with no replacement of the same name:

| Test (`crates/rumi-step/src/topology.rs`) | Why it goes |
| -- | -- |
| `seamless_cylinder_split_bound_runs_circle_seam_halves_seam` | builds a `Solid` and calls `synthesise_seam`, which `face` no longer calls; its subject (a bound of circle, seam, halves, seam) does not exist. The replacements are [#2678]'s `a_seamed_bound_relinks_into_its_rims` and `a_bound_that_starts_mid_rim_relinks` |

### C. Structure assertions that move (M1 [#2678] for the sphere's hole-free cylinder faces; M2 for the rest)

| Test | File | Now | Becomes |
| -- | -- | -- | -- |
| `the_whole_sphere_seam_is_lifted` | `topology.rs` | 2 seam trims and 2 pole trims | 0 seam trims and 2 pole trims, one in each of two one-trim loops (scratch: (0, 2)); renamed `the_whole_sphere_has_no_seam_trim`; [#2686] |
| `an_apex_cone_rim_is_lifted` | `topology.rs` | 3 lifted trims | the rim's own lifted trim and the one `Singular` of the pole loop (scratch: 1 lifted + 1 `Singular`); [#2687] |
| `a_torus_fillet_lifts_across_its_tube_cut` | `topology.rs` | 8 lifted trims | 4 lifted trims, the four a seam would have doubled (scratch); [#2685] |
| `a_torus_face_with_a_hole_beside_tube_angle_pi_reads` | `crates/rumi-step/tests/review_2298.rs` | a torus face of 2 loops | 3 loops (the two rims and the hole; scratch); [#2685] |
| `rotated_sphere_box_is_exact` | `crates/rumi-step/tests/fixtures.rs` | the sphere's box is x, y, z of +-10 within the bound | the bound is unchanged; scratch gave x, y of +-6e-16 on the unrebased `bbox`; the spec's box rule for a turning loop ([#2673]) is to give +-10 again, and if it does not the item is a CR |

`rotated_sphere_box_is_exact` and the Cooke solid 3 box (x min -4.999188 to -4.998528, 6.6e-4 mm, scratch) are the
only box figures the spike found moving; the Cooke figure is a CR if the item cannot keep it within its recorded bound.

### D. Refusals: kept by a new rule, not by `seam_point` (M1 [#2678] for cylinders; M2 for the rest)

The refusals came out of `seam_point` and `synthesise_seam`, which the row removes. The spec's pairing rule and
`LoopClosure`'s period rule give them back. These tests keep their **assertions**; what changes is that an unrelated
rule now produces them, so the tests change only where the scratch run found the new rule answers with another typed
error. Each row is a stop and a CR if the built rule does not reach the assertion unchanged.

| Test | File | Assertion (stays) | If the rule answers otherwise, it becomes |
| -- | -- | -- | -- |
| `the_swapped_plane_face_is_caught`, `a_surface_swapped_face_is_caught_naming_it` | `topology.rs`, `crates/rumi-step/tests/curve_free.rs` | the swap names the `ADVANCED_FACE` | unchanged; [#2678]'s "rims at one height still name the `ADVANCED_FACE`" is what keeps them |
| `loop_not_closed_is_reported`, `loop_not_closed_gap_is_the_full_turn`, `edge_use_repair_leaves_an_ambiguous_shell_refused`, `unclosable_periodic_loop_is_loop_not_closed` | `topology.rs` | `LoopNotClosed`, its gap, the ambiguous shell's refusal, `Genus` | unchanged; the spec's integer-turns test fires first on an unpaired or reversed rim |
| `a_cylinder_whose_rims_do_not_meet_on_the_seam_is_refused` | `topology.rs` | `Unsupported { id: 72 }` | the rims no longer need to meet on a seam, so the test is replaced by [#2678]'s `unpaired_rims_are_unsupported`; renamed `a_cylinder_whose_rims_do_not_pair_is_refused`, the same `Unsupported` and the same fixture |
| `a_flipped_oriented_edge_is_flagged_by_its_loop_closure`, `a_flipped_oriented_edge_is_refused_by_the_gap_gate` | `crates/rumi-step/tests/gap.rs`, `crates/rumi-mesh-surf/tests/gap.rs` | a typed refusal before any mesh, from the flipped `ORIENTED_EDGE` copy | ADR-0047's `LoopNotClosed { .. }` where that ADR's order stands; otherwise as asserted |
| `torus_face_closed_in_v_is_unsupported`, `whole_torus_is_unsupported` | `topology.rs`, `crates/rumi-step/tests/coverage.rs` | `Unsupported TOROIDAL_SURFACE` for a torus closed both ways (out of scope) | unchanged; the item adds the typed refusal the scratch run lacked (it gave `BadParameter "face spans no height or latitude"`) |
| `a_mid_loop_discontinuity_widens_its_edge`, `read_healed_keeps_an_unbounded_loop_closure` | `topology.rs` | an edge widens; `read_healed` keeps an unbounded loop's closure | the seam was a chord off the cylinder and is gone, so the fixture's discontinuity moves to a trim that stays: the fixture changes to widen a rim instead of the seam, the assertion (a widening, the closure kept) stays; `builder::widen_loop_closure` ([#2670]) is the rule |

### E. Consumers of `query` and the mesher (M1, [#2673], [#2674], [#2675]; M2, [#2682], [#2683])

These went red in the scratch run only because the consumers were not rebased. They change only if the built consumers
do not give the old answer.

| Test | File | Assertion (stays) | Note |
| -- | -- | -- | -- |
| `every_fixture_meshes_watertight_within_chord`, `healed_cooke_meshes_watertight_within_chord` | `crates/rumi-mesh-surf/tests/fixtures.rs` | watertight, within the chord of the surface | `closest_point` on a turning loop and on the whole sphere is [#2673]'s and [#2686]'s |
| `queries_match_the_fixture_geometry` | `crates/rumi-step/tests/queries.rs` | the queries on the fixtures | the same |
| `encroached_piece_splits_in_both_faces` | `crates/rumi-mesh-surf/src/refine.rs` | each split piece's midpoint is a corner of triangles of two faces, or ADR-0050's one tag on a seam | the cylinder pair keeps its seam in this test's input only if it is built with a seam; on a seam-free face the piece on the **cut** carries one face's tag: the test's second arm (ADR-0050) reads "a seam or a cut edge", the first arm unchanged; [#2674] |
| `curved_inputs_are_sized_and_recover` | `crates/rumi-mesh-tet/tests/surface_source.rs` | the sized, recovered curved inputs | unchanged; red in the scratch run for the same reason as `encroached_piece_splits_in_both_faces`, a cut piece in no `EdgeCache` list ([#2674]) |

### F. A `rumi-mesh-tet` figure that moves: for the user to decide

`recovery.rs::triplet_solids_recover_under_the_policy` is the one red in `rumi-mesh-tet`'s suites. Triplet solid 1's
surface mesh changes under the seam-free read, and `recover` then fails there ("a Steiner point on edge (4853, 8887),
tag brep:3, falls on an existing node"; the base passes all 11). The spike inferred the same failure class as [#2635]
(Cooke solid 4's, ignored), and measured only the triplet surface mesh changing, not the cause. No assertion or figure
of the test is edited by this ADR. The options:

1. **Fix first.** Land [#2635]'s `recover` fix, or the fix of this failure, before the item that switches the cylinder
   (the `After` of [#2678]); the test is then green and unchanged. Cost: the row waits on the fix.
2. **Ignore with the issue.** `#[ignore = "#2635: ..."]` on `triplet_solids_recover_under_the_policy`, as Cooke solid 4's
   is (ADR-0052). Cost: a test that passed on `main` goes dark; the ignore names the issue and the row's exit cannot
   close while it stands.
3. **Keep the triplet's surface mesh.** Make the cut start where the seam did on every face, so the triplet's mesh is
   today's (the plan's "the cut starts at the first rim's first vertex"); if the spike's cause is the cut's interior
   nodes, as it was for Cooke solid 4's cone (34 nodes, at most 1.84e-14 mm), this is not enough.

The ADR's recommendation is 1, then 3; a figure is changed only on the user's word, and `r6.rs` is re-run by whoever
merges second beside plan [#2746] (AK).

### G. The off-analytic sphere branch is gone (M2, [#2948])

`synthesise_seam` and `synthesised_off_analytic` leave with the last synthesised seam on a quadric face, so the one
test of the latter leaves with no replacement:

| Test (`crates/rumi-step/src/topology.rs`) | Why it goes |
| -- | -- |
| `seamless_cylinder_rims_are_not_off_analytic` | built the face to insert the synthesised seam, then called `synthesised_off_analytic` on a bound ending in it; both are deleted, and a face with no seam has no such bound. `classify` stays, pinned by `classify_tells_a_circle_a_generator_and_neither` |

### Not changed

- Every `BASE_RESIDUAL` row and `MASS_OCCT_REL`: the spike found all 40 committed solids within their ADR-0047 figures
  under the seam-free read (`no_mass_residual_rises` is green). A residual that rises is a CR amending this ADR.
- The 46 tests that mention a seam and stay green in the scratch run (29 in name, doc or code, 17 in a comment only): they pin
  behaviour the row keeps (a B-spline face's seam, a hemisphere's equator, the sphere's meridian in the mesher's tests).
- Any test of a B-spline face, `plan_split`'s `keep-splits` form, or the torus closed in both directions.
- Cooke solid 4's cone: the spike found 34 nodes differing by at most 1.84e-14 mm, so "bit for bit" is false for it.
  `cooke_solid_4_recovers_under_the_policy` is ignored in both trees ([#2635]) and stays ignored.

## Consequences

- `check-immutable.sh` passes the milestones' diffs under the label and fails on anything this ADR does not name.
- Eight tests of the synthesised seam leave the suite under new names with the new counts; one leaves with no
  replacement of its name. The behaviour they pinned (a rim split, a seam chained between halves) is pinned by
  [#2678]'s relinking tests and by `seam_free.rs`.
- The spec's `keep-splits` or `drop-splits` answer on [#2667] settles section B's split rows; until then they carry
  both forms.
- Revisit if a test not named here goes red: amend this ADR by CR before the edit.

[#2635]: https://github.com/ELEOptics/rumi/issues/2635
[#2664]: https://github.com/ELEOptics/rumi/issues/2664
[#2666]: https://github.com/ELEOptics/rumi/issues/2666
[#2667]: https://github.com/ELEOptics/rumi/issues/2667
[#2668]: https://github.com/ELEOptics/rumi/issues/2668
[#2670]: https://github.com/ELEOptics/rumi/issues/2670
[#2673]: https://github.com/ELEOptics/rumi/issues/2673
[#2674]: https://github.com/ELEOptics/rumi/issues/2674
[#2675]: https://github.com/ELEOptics/rumi/issues/2675
[#2676]: https://github.com/ELEOptics/rumi/issues/2676
[#2678]: https://github.com/ELEOptics/rumi/issues/2678
[#2682]: https://github.com/ELEOptics/rumi/issues/2682
[#2683]: https://github.com/ELEOptics/rumi/issues/2683
[#2684]: https://github.com/ELEOptics/rumi/issues/2684
[#2685]: https://github.com/ELEOptics/rumi/issues/2685
[#2686]: https://github.com/ELEOptics/rumi/issues/2686
[#2687]: https://github.com/ELEOptics/rumi/issues/2687
[#2692]: https://github.com/ELEOptics/rumi/pull/2692
[#2746]: https://github.com/ELEOptics/rumi/issues/2746
[#2783]: https://github.com/ELEOptics/rumi/issues/2783
[#2948]: https://github.com/ELEOptics/rumi/issues/2948
