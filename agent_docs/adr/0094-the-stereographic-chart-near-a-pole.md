# ADR-0094: a sphere face that ends near a pole gets the stereographic chart

Status: accepted (2026-12-24, by the user, relayed by the director, on CR [#3436]: "Approve all three (Recommended)", for the 30
degree limit, the spec paragraph and point 3 below)
Date: 2026-12-24

## Context

NIST files often trim a sphere 1 to 9 degrees short of its pole. Such a face has no pole of its own, so the sized surface mesher
triangulates it in `(u, v)` (spec E4-05, step 4), where a step in longitude is worth almost no length near the pole. Points pile up
there: on stc_07 ap242-e3 the surface has two 6e-5 mm apart and the whole mesh's worst angle is 0.42 degrees. ADR-0092 added a
chart with nothing singular at a pole, for faces refused until then, and left every face that had a chart as it was.

## Decision

1. **A sized face on an analytic sphere, with no pole of its own and a loop node less than 30 degrees from a pole, is triangulated
   in ADR-0092's stereographic chart.**
2. **Where that chart refuses the face, the face keeps `(u, v)`.** So the rule adds no refusal.
3. **This replaces one point of ADR-0092:** its Decision 2 says a face that has a chart today keeps it bit for bit. That no longer
   holds for the faces of point 1. The rest of ADR-0092 stands.

## Why 30 degrees

A choice, from made-up faces 30 to 360 degrees wide meshed both ways at a turn limit of 0.3 rad.
- Ending near both poles, 180 degrees wide or more, `(u, v)` goes over the insertion budget out to 27.5 degrees. With the real
  budget, a half turn that ends 25 degrees from both poles gets 69,121 triangles and a least angle of 0.42 degrees, against 392 and
  24.9 in the chart.
- From 30 degrees out `(u, v)` held the 20 degree minimum in every case, and the chart held it wherever it took the face.
- No sphere face of the 33 fetched NIST parts ends between 9 and 35 degrees from a pole, and their surfaces are the same at a limit
  of 20 and of 30.

## What it gives

Through the whole mesher at 0.05 of the diagonal, measured with a prototype whose surfaces this rule gives bit for bit (farm jobs
rumi-c9e2a71-1224-101623, rumi-c40a239-1224-112850 and rumi-e7d850c-1224-131917, 2026-12-24).

| Part | Before | After | CPU |
| -- | -- | -- | -- |
| stc_10 ap242-e2 | under-bar, 14.28 degrees | pass, 20.38 degrees | 689 to 821 s |
| ftc_10 rb | under-bar, 14.24 | pass, 16.29 | 443 to 455 s |
| ctc_05 ap242-e1 | under-bar, 4.46 | under-bar, 8.96 | 252 to 268 s |
| stc_07 ap242-e3 | under-bar, 0.42 | under-bar, 5.00 | 2,605 to 3,710 s |
| ftc_07 rd | refused by the volume mesher | under-bar, 6.51 | 705 to 3,584 s |
| ftc_10 ap242-e2 | under-bar, 0.53 | under-bar, 0.21 | 650 to 586 s |
| ftc_07 ap242-e2 | refused, two points coincide | refused, two other points coincide | |

The other 26 parts keep their surface bit for bit, or have none either way. No existing test and no recorded value changes.

## Alternatives

- **The chart on every sphere face.** It changes more parts and gains nothing from 35 degrees out.
- **A limit of 20 degrees.** The same 33 surfaces, but the half turn above keeps its 0.42 degrees.
- **Refuse where the chart refuses.** Nearly full rings that end near both poles mesh in `(u, v)` today and would stop meshing.

## Consequences

- Two parts pass that did not, and one that was refused has a mesh.
- stc_07 ap242-e3 takes 42 percent longer and stc_10 ap242-e2 19 percent: the improvement pass runs 8 rounds instead of 5 on
  the first and 23 instead of 8 on the second. Before, it ended early, on worst tets it could not improve.
- A face beside such a sphere gets other boundary points, so its mesh changes too. On ftc_10 rb the spline fillet brep:183 goes from
  a least angle of 10.58 to 0.51 degrees; it moves that much with any small change, with or without this rule.
- It does not make stc_07 ap242-e3 smaller: its size comes from the turn limit on 0.43 mm rounds.

[#3436]: https://github.com/ELEOptics/rumi/issues/3436
