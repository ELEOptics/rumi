# ADR-0047: The existing tests row AH removes or changes

Status: accepted 2026-11-20 (decided by the user on #2314)
Date: 2026-11-20

Plan: [#2278] (Analytic surfaces 2), row AH, milestone M1, issue [#2281]; spike [#2279]; spec E3-06 as amended ([#2280]).

## Context

Row AH deletes the case rules of `topology.rs` that no read reaches once every trim on an analytic face is a lifted
`Curve2D` (spec E3-06, "The rules kept and the rules gone"). `scripts/check-immutable.sh` fails on any removed
`#[test]` or assertion line without an ADR and the `tests-changed-approved` label (ADR-0011), so the tests are named
here, from the spike's call counts and its list, before the milestone that removes them. The spike also tried every
`degree()` and `spans()` answer for the lifted kind: `degree()` 1 with the edge's spans keeps
`bspline_class_follows_each_solid` (the sphere is not B-spline class) and `sphere.step`'s residual, so [#2189]'s `test`
option (changing that test's sphere row) is not needed and this ADR does not change it.

## Decision

The user approves, with the `tests-changed-approved` label on the PR, the following removals and changes. No other
existing test, assertion, tolerance or expected value changes under this ADR; any other existing test that goes red is
a stop and a CR.

### Removed (M3, work item [#2295]): inline tests of functions and branches AH deletes

All in `crates/rumi-step/src/topology.rs`, module `tests`:

| Test | Why it goes |
| -- | -- |
| `circle_rim_classifies_horizontal` | asserts `classify`'s `Run::Horizontal` on a cylinder rim; `classify`'s call from `periodic_trims` is gone, and the pcurve it pins is now a lifted kind |
| `concave_fillet_face_reads_across_the_tube_cut` | asserts the torus fillet's tube-cut rule as exact `Horizontal` and `Vertical` runs; the lift's continuity replaces the rule |
| `torus_seam_pcurve_lies_on_its_edge_and_keeps_the_wrap` | asserts the fitted seam pcurve's start `u`; the seam trim is lifted |
| `a_cylinder_rim_on_an_angle_surface_lies_on_its_edge` | asserts `pcurve::fit_from`'s 65-sample gap on a cylinder rim; no fit runs on an analytic face |

`a_cylinder_rim_on_an_angle_surface_lies_on_its_edge` goes in #2287 (M1), not #2295 (M3), because #2287 deletes the fit
it asserts.

The lifted kind's own tests replace them: the plan's `curve_free.rs` acceptance tests assert, over the same fixtures,
that every analytic trim equals the closed-form inversion of its edge at 65 fractions, and the new unit tests
`an_apex_cone_rim_is_lifted` and `a_torus_fillet_lifts_across_its_tube_cut` ([#2293]) cover the cases the removed ones
named. The `pcurve.rs` tests call code that stays (`fit_from`, `invert_samples`, `snap_into` and the rest serve
B-spline faces, seams and plane trims), so none of them changes.

### Changed (M2, work item [#2292]): the sphere stops being a patch

Two assertions in `crates/rumi-step/tests/analytic.rs` expect no `Surface::sphere` face, `sphere` count 0, "a sphere
face stays on its patch until row AH":

| Test | Line | Now | Becomes |
| -- | -- | -- | -- |
| `plane_and_cylinder_faces_read_to_their_own_surfaces` | 170 | `n(&got, "sphere") == 0` | `n(&got, "sphere") == n(&want, "SPHERICAL_SURFACE")`; the message drops "until row AH" |
| `every_analytic_face_reads_to_its_own_surface` | 227 | `n(&got, "sphere") == 0` | the same |

The `patch` counts in the same two tests are unchanged except where a sphere face moves out of them; the census prints
stay. This is an expected-value change: the sphere is a kind from M2 on, which is what AG's `keep` deferred to this
row.

### Changed if the spec's order stands (the user's choice on [#2280])

Spec E3-06 as amended ("Error order", item 3) puts (a) the integer test before (b) the edge-use `BadParameter`. On
AD's flipped `ORIENTED_EDGE` copy (`nist_ftc_11_asme1_rb` with `#81` turned `.T.`) the loop sums to two turns, so (a)
fires first (spike [#2279]) and two existing tests, which expect (b), go red. If the user keeps that order, this ADR
changes them, in #2287 (the cylinder lift, which first makes the integer test fire on that copy), and only in the
expected error:

| Test | File:line | Now | Becomes |
| -- | -- | -- | -- |
| `a_flipped_oriented_edge_is_refused_by_the_gap_gate` | `crates/rumi-mesh-surf/tests/gap.rs:77` | `matches!(&e, rumi_step::Error::BadParameter { id: 80, entity: "EDGE_CURVE", .. })` | `matches!(&e, rumi_step::Error::LoopNotClosed { .. })` |
| `a_flipped_oriented_edge_is_flagged_by_its_loop_closure` | `crates/rumi-step/tests/gap.rs:91` | the same `BadParameter { id: 80, .. }` match | the same `LoopNotClosed { .. }` match |

Nothing else in either test changes: the fixture, the `OLD` text count check, `IMPORT_BOOLEAN`, `BrepChecks`, the
"must be refused" `unwrap_or_else` and the `{e:?}` message stay. The test names stay too, though the second now says
"loop closure" truthfully. (`LoopNotClosed` carries `{ face, gap }`; the match leaves both open, as the spec fixes
`gap`'s value in its own tests.) The refusal is still a typed error before any mesh and before `build()`, so ADR-0045's
Amendment 2026-11-15 stands in effect; only which of two typed errors names it changes.

The inline test `crates/rumi-step/src/topology.rs` `tests::read_healed_keeps_an_unbounded_loop_closure` (the flipped
`nist_ftc_11_asme1_rb` copy) has a second half that changes the same way, in #2287: `BadParameter { id: 80, .. }`
becomes `LoopNotClosed { .. }`, nothing else in it changing.

**If the user swaps (a) and (b) on [#2280]** (the edge-use test first, for a loop whose edge use is also refused),
neither test changes and this section is void.

### Changed (M1, work item [#2366]): one re-recorded base residual

In `crates/rumi-step/tests/curve_free.rs`, `BASE_RESIDUAL`'s
`nist_ftc_07_asme1_rd#0` goes from `1.603e-6` to `1.605e-6` (CR #2369, accepted by the user on #2370). Cause: lifting the cylinder trims (#2287) removed a fit error of
about 1e-9 relative in the old fitted rim pcurves (faces 88 and 164 chiefly), which happened to sit nearer OCCT's
`.mass.json`; the residual moved from 1.6029e-6 to 1.6045e-6. Both pcurve kinds converge in quadrature (`EXTRA_POINTS`
8 to 40 leaves both unchanged) and the closure is unchanged. The figure is re-measured at the lifted head and rounded up
to four digits as the others are. No other `BASE_RESIDUAL` row changes under this ADR.

### Changed (M1, work item [#2368], re-scoped): a second re-recorded base residual

In `crates/rumi-step/tests/curve_free.rs`, `BASE_RESIDUAL`'s `Cooke Triplet Barrel Demo#3` goes from `1.234e-4` to
`1.277e-4` (CR #2374, accepted by the user on #2375). Cause: lifting Lens 2's barrel face (face 248, #2365, `2ea7c11`)
removed the fit error of the old fitted rim pcurves, which happened to sit nearer OCCT's `.mass.json`; the centroid-x
residual moved from 1.2335e-4 (fitted) to 1.2760e-4 (lifted). A finer fit (`pcurve::N0` = 64) gives 1.2736e-4,
approaching the lift. Quadrature is converged (`EXTRA_POINTS` 8 to 56 leaves it unchanged to 10 digits) and the lifted
loop's closure gap is 7e-14. The figure is re-measured at the lifted head and rounded up to four digits as the others
are. `COOKE_SOLID_3_BOUND` (3.562e-4) is unchanged and still holds. No other `BASE_RESIDUAL` row changes under this
entry.

### Changed (M1, work item [#2384], named by [#2383]): a third re-recorded base residual

In `crates/rumi-step/tests/curve_free.rs`, `BASE_RESIDUAL`'s `nist_ftc_10_asme1_rb#0` goes from `3.089e-6` to
`3.092e-6` (CR #2381, accepted by the user on #2382; the edit is #2384). Cause: lifting the cylinder trims (#2287; the
file has 103 `CYLINDRICAL_SURFACE` entities) removed the fit error of the old fitted rim pcurves, which happened to sit
nearer OCCT's `.mass.json`; the residual moved from 3.0880e-6 at the base head `746581c` (below its recorded figure,
so this is not the figure's rounding) to 3.0916226655477996e-6 at the lifted head, rounded up to four digits as the
others are. `MASS_OCCT_REL` is unchanged.

[#2383] measured every `BASE_RESIDUAL` entry at the head and at `746581c` (a scratch worktree) in one pass. Three
entries have a head residual above their recorded figure; only the first needs an edit:

| Entry | Recorded | Base `746581c` | Head | Edit |
| -- | -- | -- | -- | -- |
| `nist_ftc_10_asme1_rb#0` | 3.089e-6 | 3.0880e-6 | 3.0916e-6 | to 3.092e-6 (above) |
| `Cooke Triplet Barrel Demo#2` | 7.974e-14 | 7.9739e-14 | 1.3979e-13 | none |
| `triplet#1` | 2.002e-13 | 2.0017e-13 | 2.0037e-13 | none |

The last two are analytic solids whose residual is float noise, about 1e-13, three decades under `MASS_OCCT_REL`
(1e-10, which `no_mass_residual_rises` already takes as the floor of each bound: `figure.max(MASS_OCCT_REL)`), so the
test holds with their figures unchanged and neither figure is edited. `MASS_OCCT_REL` is unchanged and still holds for
all three. No other `BASE_RESIDUAL` row changes under this ADR.

### Changed (M2, work item [#2293], named by [#2446]): an off-surface cone rim's lifted gap

In `crates/rumi-step/src/topology.rs`, module `tests`, the test
`an_off_surface_arc_widens_to_its_gap_whatever_the_declared_value`: its one `gap` figure goes from `5e-3` to `4.472e-3` mm
(5e-3 * cos(atan(0.5))), in [#2293] (CR #2441, accepted by the user on #2442). Cause: [#2293] lifts the
cone arm of `periodic_trims`, and a lifted pcurve is the closed-form inversion onto the unbounded cone, so the rim
crest's gap is its perpendicular distance to the cone; the old fitted pcurve was clamped to the face box, so the nearest
point was the rim point beside the crest, 5e-3 mm away. The test's comment changes with it (the nearest point is no
longer the rim point). Both declarations assert against that one `gap` (the 1e-2 mm read and the 1e-3 mm read), so
both reads' expected widening changes to 4.472e-3 mm. No other assertion of the test changes under this entry.

### Changed (M2, work item [#2498], named by [#2495]): the cone arm's expected `v` is the foot on the generator

In `crates/rumi-step/tests/curve_free.rs`, the `Analytic::Cone` arm of `every_analytic_trim_carries_no_fitted_curve`'s
65-sample check compares the lifted `v` with the edge point's foot on the generator,
`((rho - R) tan a + z) / (1 + tan^2 a)`, instead of its local height `z`, at the same `KNOT_ROUND_OFF * max(|z|, 1)`
bound, in [#2294] (CR #2495, accepted by the user on #2496; the ADR edit is #2498). The foot is the inversion
`Curve2D::new_lifted` uses (`crates/rumi-nurbs/src/lifted.rs`). Cause: the two agree only for a point exactly on the
cone; a file edge point `d` off its cone gives `v - z = d sin a cos a`, so `nist_ctc_01_asme1_rd` face 73 at s = 1/64
differs by 1.84e-10 against a 5.9e-12 bound. The sphere and torus arms are unchanged, and O1's wording ("the
closed-form inversion of `edge(t(s))`") stands.

### Not changed

- `bspline_class_follows_each_solid`'s sphere row and `corpus.rs`'s per-class mass bound (the spike's `degree()` 1 with
  the edge's spans keeps both green).
- The other error-order tests: `loop_not_closed_is_reported`, `loop_not_closed_gap_is_the_full_turn` (the spec's
  `r * tau * ceil(|turns| / 2)` keeps its one full turn) and `edge_use_repair_leaves_an_ambiguous_shell_refused`. The
  spike found them green once the integer test refuses `LoopNotClosed`. If the built order breaks one, the item stops
  with a CR that amends this ADR; it does not edit the test.
- `half_turn_cone_placed_off_its_apex_reads`: red in both of the spike's configurations, cause not found. It is not
  named here: if the cone's lift (M2) cannot keep it green it is a CR, not an edit.

## Consequences

- `check-immutable.sh` passes on M1's (if the spec's order stands), M2's and M3's diffs under the label, and fails on anything this ADR does not name.
- Four tests of the old fit's behaviour leave the suite; the behaviour they pinned (a pcurve lies on its edge within
  the import tolerance, a torus loop closes with no jump of a period) stays pinned by `curve_free.rs` and the
  `rumi-validate` checkers every debug build runs.
- Revisit if the cone or sphere lift needs a test not named here: amend this ADR by CR before the edit.

[#2189]: https://github.com/ELEOptics/rumi/issues/2189
[#2278]: https://github.com/ELEOptics/rumi/issues/2278
[#2279]: https://github.com/ELEOptics/rumi/issues/2279
[#2280]: https://github.com/ELEOptics/rumi/issues/2280
[#2281]: https://github.com/ELEOptics/rumi/issues/2281
[#2292]: https://github.com/ELEOptics/rumi/issues/2292
[#2293]: https://github.com/ELEOptics/rumi/issues/2293
[#2446]: https://github.com/ELEOptics/rumi/issues/2446
[#2294]: https://github.com/ELEOptics/rumi/issues/2294
[#2495]: https://github.com/ELEOptics/rumi/issues/2495
[#2498]: https://github.com/ELEOptics/rumi/issues/2498
[#2295]: https://github.com/ELEOptics/rumi/issues/2295
[#2366]: https://github.com/ELEOptics/rumi/issues/2366
[#2383]: https://github.com/ELEOptics/rumi/issues/2383
[#2384]: https://github.com/ELEOptics/rumi/issues/2384
[#2368]: https://github.com/ELEOptics/rumi/issues/2368
