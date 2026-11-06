# ADR-0039: `recover` pre-flips same-tag surface diagonals to the convex hull's

Status: accepted 2026-10-30 (decided by the user on #1483, option d). Amended 2026-11-01: the pre-flip applies to
protected tags only (CR #1537, accepted by the user on #1538; measurement in #1536)
Date: 2026-10-30

Plan: #1310 (Boundary recovery), milestone M2; spec E4-07. CR #1482, from the diagnosis in #1472. Builds on
[ADR-0038](0038-steiner-points-on-protected-tags.md), whose surface contract it changes.

## Context

CR #1482's evidence (#1472's diagnosis): 5101 of triplet solid 1's 12717 surface edges are missing after `delaunay`.
They are same-tag cap diagonals chosen opposite to the convex hull's, so each crosses facets of a hull layer that no
E4-07 step 3 move (2-3 flip, edge removal, 3-2, 4-4) can change, and ADR-0038's Steiner last resort does not
help them. Flipping those diagonals over the same nodes before `delaunay` leaves 1 missing edge on solid 1, 3 on
solid 2 and 2 on solid 3. The user decided on #1483.

## Decision

Before `delaunay`, `recover` flips a surface edge `ab` shared by two triangles `abc`, `bad` of the same tag, **a tag
named in `recover`'s `protected` argument**, to the other diagonal `cd` of their quad when the two triangles lie on the
convex hull's wrong side of it, decided by `orient3d` through `rumi-predicates`. An edge inside an unprotected tag
never pre-flips. It repeats until no such edge is left, over the same nodes. A coplanar quad is not flipped.
The rule is keyed on the tag, not on the geometry: a valley (reflex edge) inside an unprotected tag is left to
steps 3 to 6, and a valley inside a protected tag still flips.
`Recovered` reports the flips so a caller, and O3's replay, can reproduce them.

## Consequences

- Solids whose cap diagonals oppose the hull's recover without the step 3 moves having to change a hull layer.
- For flipped pairs the recovered boundary is no longer the input triangles; the geometry moves by the quad's sag
  (about 1e-4 mm on the triplet's caps).
- ADR-0038's surface contract (the boundary is the input surface plus Steiner points) changes: it is the surface
  after the flips, then the splits. O3's replay oracle changes (ADR-0011: needs the user's `tests-changed-approved`
  label on the plan PR).
- Spec E4-07 step 1 and its Outputs and degenerate table change (the next item, #1485); `recover` implements them
  after.
- The pre-flip turns a single-tag Schönhardt side quad's reflex diagonal into the hull's, so a Schönhardt prism with
  single-tag side quads needs no Steiner point; step 6's oracle is a prism with one tag per triangle.
- The test is local, so it also flips a reflex (valley) edge of a nonconvex solid, not only an edge on the convex
  hull's wrong side. Existing units that assert every input surface edge survives check against the surface after
  the flips (ADR-0011, `tests-changed-approved` on #1323).
- A consumer that reads `recover`'s boundary as the input surface reads the flip list.
- #1536 measured the rule on the four triplet solids (release, every `opt:` tag protected; each cell is missing edges
  before any Steiner point / flips / Steiner points / result / time; "no ret" is no result within 180 s):

  | rule | solid 0 | solid 1 | solid 2 | solid 3 |
  | -- | -- | -- | -- | -- |
  | off | 47 / 0 / 47 / Ok / 149 ms | 5101 / 0 / - / no ret | 2421 / 0 / - / no ret | 4599 / 0 / - / no ret |
  | all same-tag edges (the first form of this ADR, ff8be90) | 1338 / 2427 / - / no ret | 1 / 9464 / 1 / Ok / 125 ms | 3 / 4541 / 3 / Ok / 49 ms | 2 / 8357 / 2 / Ok / 92 ms |
  | (i) new diagonal is a hull edge | 48 / 3 / 55 / Ok / 527 ms | 3406 / 2555 / - / no ret | 1588 / 1289 / - / no ret | 3317 / 1708 / - / no ret |
  | (ii) new diagonal is a Delaunay edge | 47 / 185 / - / Err `InvalidSurface` / 194 ms | 2952 / 3309 / - / no ret | 1355 / 1725 / - / no ret | 2927 / 2355 / - / no ret |
  | (iii) protected (`opt:`) tags only | 47 / 0 / 47 / Ok / 197 ms | 1 / 9464 / 1 / Ok / 134 ms | 3 / 4541 / 3 / Ok / 56 ms | 2 / 8357 / 2 / Ok / 97 ms |

- The pre-flip helps only on the finely tessellated `opt:` spherical caps (solids 1 to 3) and harms only solid 0's
  non-hull planar `brep:` faces. Both geometric tests (i, ii) throw away cap flips the caps need, because those are
  reflex-edge flips inside one tag, so neither recovers solids 1 to 3. The tag rule leaves solids 1 to 3 as before
  and puts solid 0 back at 47 Steiner points, all on `brep:` tags.
- An unprotected curved face gets no pre-flip. Caveats of the measurement: it used `starts_with("opt:")`, which equals
  `protected` for the triplet; the `protected` form itself and the Cooke solid were not run; (iii) was not combined
  with (i) or (ii).
- Revisit if `rumi-mesh-surf` emits the hull diagonal itself, or if a step 3 move that changes a hull layer is found.

## Alternatives

| Option | Trade-off |
| -- | -- |
| geometric narrowing: (i) hull edge, (ii) Delaunay edge (CR #1534) | Rejected on #1536's measurement: each leaves solids 1 to 3 unrecovered (table above). |
| a, b, c (CR #1470) | Rejected on #1472's diagnosis: none changes a hull layer. |
| e: `rumi-mesh-surf` emits the hull diagonal | Fixes only this surface source; `recover` still meets any other. |
| flip after `delaunay` | Needs a move that folds the hull, which no step 3 move is. |
| reject | The CR stays open and the plan stalls at M2 on solid 1. |
