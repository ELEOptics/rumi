# ADR-0038: A protected tag is the Steiner step's last resort, not a ban

Status: accepted 2026-10-30 (decided by the user on #1444, option b)
Date: 2026-10-30

Plan: #1310 (Boundary recovery), milestone M2; spec E4-07. CR #1443, from the diagnosis in #1442.

## Context

Spec E4-07 step 6 puts a Steiner point only on a missing edge whose tags are all unprotected; a missing edge with a
protected tag ends in `UnrecoverableEdge`. CR #1443's evidence: triplet solid 1's `opt:0` edge (0, 5) crosses 68
facets and no edge; every 2-3 flip is correctly refused (the union of the two tets is not convex), edge removal, 3-2
and 4-4 never run (no crossed edge), and no unprotected edge is left to split (5100 surface edges missing, all on
`opt:0` or `opt:1`). This is the fifth CR on the Steiner policy or the recovery order (#1390, #1413, #1419, #1440,
#1443), the plan's kill criterion W and the roadmap's R6. The user decided on #1444.

## Decision

A protected tag is a last resort, not a ban. Step 6 splits every missing item it can on unprotected tags first. Only
when none is left does a missing edge with a protected tag get a Steiner point at its chord midpoint (step 6a's
placement: on the surface mesh, not projected onto the B-rep, which stays E4-10's), and a missing triangle with no
unprotected edge split its longest edge. Each point is reported with its tag, as today. `UnrecoverableEdge` and
`UnrecoverableFacet` remain, for the point cap only.

## Consequences

- Recovery of a protected-tag surface no longer fails for want of an unprotected edge; every protected face stays
  unsplit wherever an unprotected split suffices.
- An `opt:` face mesh can gain nodes, within `MESH_CHORD` of the B-rep (no projection). phos-core reads `opt:` nodes
  (ADR-0023), so a consumer of `recover` there reads the Steiner list.
- O3's "no Steiner node on an `opt:` triangle" assertion and the Schönhardt unit's typed-error expectation change
  (ADR-0011: needs the user's `tests-changed-approved` label on the plan PR).
- Plan #1310's Constraints (Steiner policy) and its Decisions line "No new ADR" are amended by this ADR.
- Amended 2026-11-01 (CR #1543, accepted by the user on #1544, option a): midpoint splits did not converge on Cooke
  solid 2 (1598 points, `NoProgress`, crowding node 749). Spec E4-07 step 6's split position is now Ruppert's and
  Shewchuk's concentric shell for an edge between a surface node and a Steiner point, the chord midpoint otherwise;
  the last-resort protected splits (6a', 6b') and the unprotected ones follow the same rule. O3's replay oracle
  checks the shell position (an acceptance-helper change: `tests-changed-approved` on #1323).
- Amended 2026-11-06 (the user's `split` on #1774, plan #1772, spec E4-08): `refine` (Delaunay refinement) does not freeze
  the boundary. It splits an encroached subsegment and an encroached subfacet of a protected tag by Shewchuk's rule
  (midpoint, concentric shell about an acute vertex; the subfacet at its circumcentre), each point reported with its
  tag as `recover`'s are, on the input triangle and not projected onto the B-rep. A point on a subsegment between two
  tags is reported once, under the smallest tag. The #1774 Options row that named this ADR's last-resort rule is the
  origin: `refine` has no unprotected-first order, since it takes no `protected` list.
- Cross-solid conformity at interfaces is still not provided: a Steiner point on a shared `opt:` face is not mirrored.
- Revisit if a consumer needs `opt:` faces unsplit, or if E4-10 projects Steiner points onto the B-rep.

## Alternatives

| Option (#1444) | Trade-off |
| -- | -- |
| a: facet-then-edge flips (Si, Shewchuk) as a step-3 fallback | Keeps `opt:` unsplit, but a spec edit and several items, and unproven: #1442's greedy experiment took the crossed facets from 68 to 46 and stalled; edge (0, 5) stayed missing. |
| c: treat solid 1 as outside the policy (change O3's triplet expectation or protect fewer tags) | A test change with no recovery gain; solid 1 stays unrecovered or loses its protection. |
| reject | The CR stays open and the plan stalls at M2, with `ProtectedEdge` on solid 1. |
