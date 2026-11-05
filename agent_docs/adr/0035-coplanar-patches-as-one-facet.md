# ADR-0035: `recover` recovers each coplanar patch as one facet

Status: accepted 2026-11-05 (decided by the user on #1688)
Date: 2026-11-05

Plan: #1310 (Boundary recovery), milestone M2; spec E4-07. CR #1685, from the study `agent_docs/knowledge/13-boundary-recovery-study.md`
(#1598), sections 4 and 5. Supersedes the placement rules of [ADR-0033](0033-steiner-points-on-protected-tags.md) (chord
midpoint, concentric shells; #1545) and the constraint set of spec E4-07. Builds on
[ADR-0034](0034-recover-pre-flips-surface-diagonals.md).

## Context

The study's evidence: `recover` fails on every fan-triangulated flat disc (`disc-fan-N16`, `N32` with an error after
about 20 s, `N128` with no result in 600 s), and Cooke solid 2 (two flat 128-gon caps on a 0.1 mm rim) times out. The
cause is the constraint set: every surface edge is a segment, and an interior chord of a flat cocircular cap is never
strongly Delaunay, so each split puts a node inside the cap circle and encroaches the next chord. This is the eighth CR
on the Steiner policy or the recovery order (#1390, #1413, #1419, #1440, #1443, #1482, #1543, #1565 and now #1685),
the plan's kill criterion W and the roadmap's R6. The literature treats a coplanar patch as one facet (Si 2015 section 4;
Shewchuk 1998 and 2008; Diazzi et al. 2023). The user decided on #1688.

## Decision

`recover` recovers each coplanar patch as one facet.

- A patch is a maximal set of surface triangles that share a face tag, are connected through shared edges, and are
  exactly coplanar (`orient3d` = 0 through `rumi-predicates`). Spec E4-07's `PLANAR_SNAP` applies first. A triangle in
  no larger patch is a patch of one.
- Only a patch outline (with its holes) and an edge between non-coplanar triangles are constraints (segments). An edge
  inside a patch is not.
- Steiner points go on segments only, placed by Si's reference-point rule (Si 2015 section 4.1). None goes inside a
  patch.
- Each patch's facet is recovered by cavity retetrahedralization with no Steiner point (Si 2015 section 4.2, Lemmas 4.4
  and 4.5, Theorem 4.6), under symbolic perturbation (`insphere_sos`). When the two half-cavities overlap across the
  facet, gift-wrapping is the fallback (Diazzi et al. 2023 sections 3.5 and 4.4).
- The last-resort order of ADR-0033 is kept for segments: segments on unprotected tags are split first, a segment on a
  protected tag only when no other is left. ADR-0034's pre-flip and the planarize step are kept.

## Consequences

- Inside a patch, the outline, plane, tag and area are exact, but the input triangulation is not kept (Diazzi et al.
  2023 section 6.3). This changes plan scope, which the user accepted on #1688.
- `Recovered` reports the retriangulated patches, per patch the triangles that now represent it.
- The O3 replay compares patches by outline, plane, tag and area, not triangle by triangle (ADR-0011:
  `tests-changed-approved` on #1323).
- Units that assert an edge inside a patch survives, or that a Steiner point is at a chord midpoint, change
  expectations under this ADR.
- ADR-0033's chord-midpoint placement and spec E4-07's concentric shells (#1545) are superseded; ADR-0033 and
  ADR-0034 are accepted and not edited.
- The Steiner count on segments has no polynomial bound in the literature (Si 2015 section 4.4); termination rests on
  Si and Gärtner 2005, which the study did not read in primary form.
- Alternatives the study names if a consumer needs the input triangles kept: interior Steiner points near the patch
  (as the Gmsh probes do, at unbounded counts), or George et al. 2003's partition and elimination (documented
  numerical failures). Neither was costed.
- The study's untested prediction is 0 Steiner points on the rims of `disc-fan-N128` and `cooke-2`. If it fails, the
  study's section 4 point 2 is wrong and this ADR is revisited.
- Revisit if a consumer needs the input triangulation inside a patch, or if the prediction fails.

## Alternatives

| Option | Trade-off |
| -- | -- |
| keep every edge a constraint, change the Steiner placement again | Rejected on the study: eight CRs, fan discs fail at N = 16, 32 and 128, Cooke solid 2 times out. |
| interior Steiner points near the patch (Gmsh probes) | Keeps the input triangles, but counts are unbounded (1612 and 2257 points on the easy lens) and nothing here costs it. |
| George et al. 2003 partition and elimination | Guarantee by construction, but numerical failures on coarse, anisotropic surfaces are documented. |
| reject | The CR stays open and the plan stalls at M2 on Cooke solid 2. |
