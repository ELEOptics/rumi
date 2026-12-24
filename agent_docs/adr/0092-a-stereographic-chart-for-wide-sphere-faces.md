# ADR-0092: a sphere face too wide for the tangent plane gets a stereographic chart

Status: accepted (2026-12-23, by the user, relayed by the director, on CR [#3429]: "Approve, prototype first"; the
prototype stayed inside what the CR says)
Date: 2026-12-24

## Context

The sized surface mesher triangulates a face with a pole in the tangent plane at the pole (spec E4-05, step 4). No plane is a
chart for a face that turns 90 degrees or more, and the spec stops at 75. Three NIST parts are refused for it: ftc_06 ap242-e2,
ftc_06 rd and stc_06 ap242-e3, whose sphere faces reach 130 degrees from their middle or hold both poles.

## Decision

1. **A face on an analytic sphere that the tangent-plane chart refuses is triangulated in a stereographic chart.** It covers any
   part of a sphere but one point, keeps angles, and has nothing singular at a pole. The spec has its formulas.
2. **The tests that refuse a face run first, unchanged,** so a face that has a chart today keeps it bit for bit.
3. **A sphere stored as a spline surface is still refused past today's limits.** The mesher reads the surface's kind, not its
   shape. None of the 33 fetched NIST parts is refused for such a face. One, ctc_02 ap203, stops earlier for another reason (an
   edge off its face), so its later faces are not known; the other two ctc_02 files get a whole surface.
4. **The limit is 150 degrees of tilt from the face's middle.** The projection works under 180; the limit is for the stretch, 5.6
   times at 130 degrees, 15 at 150 and 33 at 160. A whole sphere is still refused.

## What it gives

Through the whole mesher at 0.05 of the diagonal (farm job rumi-296654d-1224-104919, 2026-12-24). All three were refused before.

| Part | Outcome | Worst angle | Tets | CPU |
| -- | -- | -- | -- | -- |
| ftc_06 ap242-e2 | under-bar | 11.45 degrees | 3,336,806 | 134 s |
| ftc_06 rd | under-bar | 8.03 degrees | 3,315,357 | 124 s |
| stc_06 ap242-e3 | under-bar | 10.58 degrees | 3,328,417 | 125 s |

The prototype, whose mean normal `a` differs in its last digits, gave the last two 9.86 and 8.04 degrees: their worst corners, where
other faces meet, move that much with a rounding. The other 30 fetched parts give what `main` gives, bit for bit (the same job).

## One recorded outcome changes

`fixtures/step/nist/inhouse.baseline.json` records the committed tier's outcomes, and ADR-0011 says a recorded value on `main`
changes only with an ADR and the `tests-changed-approved` label. The CR has it: "If that outcome changes, it is recorded again."

| ftc_06 rd | `main` | with the chart |
| -- | -- | -- |
| recorded | `refused:not-implemented/rumi_mesh_surf::mesh: sized pole face wider than its chart` | `over-budget` |
| CPU, five runs alone on an idle host | refused | 124.6, 124.0, 125.1, 125.3 and 124.0 s |
| without the limit | refused | under-bar at 8.03 degrees, all five times |

The five runs are farm job rumi-ca966b5-1224-105049 (2026-12-24, load 1.5 to 3.2 before each). They sit 3 to 4 percent over the
tier's 120 CPU seconds a model, so a faster host can print `under-bar` where this one prints `over-budget`. The test passes on
either: it fails only on an outcome later in R11's order than the recorded one, and `under-bar` comes before `over-budget`, which
comes before a refusal (ADR-0084). With the old record it would pass too, but a return to the refusal would go unseen. The budget,
the sizes and the other seven outcomes are unchanged.

## No existing test changes

The CR expected two to: `two_poles_and_a_hemisphere_are_not_implemented` and
`a_cap_past_the_limit_is_wider_than_its_chart_and_one_past_a_hemisphere_is_named`. Their spheres are spline surfaces
(`sphere_patch`), which the chart does not take, so they are refused as before and all three refusals keep a test. The closed-form
areas the CR proposed for those caps are new tests on analytic spheres.

## Alternatives

- **Split the face in two and give each half today's chart.** It needs an inner edge both halves agree on, and two or three
  pieces for a cap of 130 degrees.
- **Raise the 75 degree limit.** It can't reach past 90, and none of these faces is under 90.
- **Lambert's equal-area projection.** It keeps step 5's area limit exact but bends angles, so Delaunay in the chart would not be
  Delaunay on the sphere.

## Consequences

- Near a wide rim the chart's area limit asks for more triangles than the size needs. On the three parts the chord and the turn
  test ask for more than that already.

[#3429]: https://github.com/ELEOptics/rumi/issues/3429
