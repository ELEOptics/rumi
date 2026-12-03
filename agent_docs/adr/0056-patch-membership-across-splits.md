# ADR-0056: A patch is computed once and its membership is carried across splits

Status: accepted 2026-12-03 (decided by the user at plan #2746's M1 demo)
Date: 2026-12-02

Plan: [#2746] (Boundary recovery 2), milestone M1, work item [#2749]. Spike [#2635]; tilted spike [#2748]. Amends the
patch definition of [ADR-0040](0040-coplanar-patches-as-one-facet.md) and narrows
ADR-0007 for one decision; neither is edited. Revisits
ADR-0052 by the unignore, as it says.

## Context

`rumi_mesh_tet::recover` ends in `NoProgress` on Cooke solid 4's cone at 3 of 11 chord settings (0.01, 0.0105,
0.011 mm). The spike on [#2635] found the cause: a Steiner point is rounded to `f64`, so it is not exactly in its
patch's plane. ADR-0040 defines a patch as a maximal set of triangles that are exactly coplanar (`orient3d` = 0), and
`recover` recomputes patches every round, so after a split the rounded point falls off the plane, the patch splits
in two, its chords become segments, and they split again without end. The spike's fix recovers all 11 settings, 30
unseen ones and the solid 4 test.

## Decision

1. A patch is computed once, at step 6.0, by ADR-0040's definition. When a segment is split, each half joins the patch
   of its parent (membership is carried, not recomputed); the triangles, outline and segments of the patch are
   updated in place.
2. A carried patch's plane is its step-6.0 seed triangle's three input nodes, kept in `Patch`. Later nodes of the
   patch, rounded Steiner points among them, do not define the plane.
3. In step 6.2 (the cavity step) a patch's own vertices are on its plane by definition: `side` returns `Zero` for
   them without calling `orient3d`. This is a combinatorial rule, not a tolerance.
4. Every other side and orientation decision stays an exact predicate through `rumi-predicates`: a vertex that is not
   the patch's own is classified by `orient3d` against the carried plane, and winding in step 6.3 comes from the
   outline, not from a `HashMap`-order witness.

Point 3 narrows ADR-0007 for that one decision: "this vertex is on this plane" is no longer asked of the predicate
for the patch's own vertices. The user approved this with the plan. ADR-0040's patch definition is amended: a patch is
exactly coplanar when computed, and stays one patch after rounded splits.

## Consequences

- Solid 4's three failing settings recover, and its test returns to the recovery test (ADR-0052's way back).
- **A measured regression on tilted input.** On six rotated copies of the STEP at the 11 chord settings (66 meshes), with
  `recover`, `validate` and the O3 replay all passing, the fix passes 41 of 66 and main 42 ([#2748]). Per rotation it is
  worse on rot4 (4 to 0) and rot6 (9 to 5), better on rot1, 2, 3 and 5, and on the unrotated solid 4 it passes 11 of
  11 against main's 8. The spike's stop rule fired; the user chose to go on (plan Change log 2026-12-02). The rot4 and rot6 failures
  are `no progress: a Steiner point on edge (...) falls on an existing node` (`brep:11`, `brep:13`) and one patch that
  "cannot be recovered as one facet". The fix is therefore an improvement on the live solid and a net loss
  of one mesh, concentrated in two rotations, on tilted input. Tracked as backlog [#2766]; this ADR does not fix it.
- Exact Steiner points (`a + t(b - a)` in `BigRational`) were tried and do not repair it: 27 of 66 on tilted input,
  worse than main, because the f64 mesh that `validate` sees is off its planes. Not adopted ([#2748]).
- A patch is treated as its seed's plane even if rounding has moved a member off it. The other decisions stay exact, so a
  cavity inconsistent with the plane is expected to end in an error; the spike did not test this beyond the cases above.
- `rumi-predicates`' public API is unchanged; no tolerance is added.
- Revisit if [#2766] finds the tilted regression is caused by this rule rather than by the rounding of Steiner points,
  if a consumer needs exact on-plane points, or when the Steiner point is made exact by construction.

## Verdict

Go (the user, 2026-12-03, at the M1 demo of plan [#2746]). The Decision stands as built: `Patches::split` (point 1), `Patch.plane`
(point 2, CR [#2771]), the cavity step's own-vertex rule (point 3) and step 6.3's winding from the outline (point 4).
Measured at M1 ([#2753]):

- Cooke solid 4's frozen surfaces at chord 0.01, 0.0105 and 0.011 recover (`frozen_cooke_4_surfaces_recover`, 3 of 3).
- Cooke solid 4 recovers at all 11 chord settings (`cooke_solid_4_recovers_at_eleven_chords`, 11 of 11), and
  `cooke_solid_4_recovers_under_the_policy` is unignored.
- No assertion of an existing test changed; `cooke_solids_recover_under_the_policy` keeps its solid 4 filter.
- Rotated STEP, 6 rotations by 11 settings: 41 of 66 against main's 42 (spike [#2748]; backlog [#2766]).
- The Decision is unchanged by these measurements.

[#2635]: https://github.com/ELEOptics/rumi/issues/2635
[#2746]: https://github.com/ELEOptics/rumi/issues/2746
[#2748]: https://github.com/ELEOptics/rumi/issues/2748
[#2749]: https://github.com/ELEOptics/rumi/issues/2749
[#2766]: https://github.com/ELEOptics/rumi/issues/2766
[#2771]: https://github.com/ELEOptics/rumi/issues/2771
