# ADR-0033: Rational B-splines read; rational_bspline_is_unsupported expects BadParameter

Status: accepted
Date: 2026-10-30

Plan: #1366 (reader coverage), milestone M2; spec E3-06 as amended (#1368). This is ADR-0011's ADR for the changed
expected value of `rational_bspline_is_unsupported`; accepted when the user applies `tests-changed-approved` to the
plan PR. Accepted: the user applied it to PR #1379 on 2026-10-30.

## Context

`rumi-step` answered every `RATIONAL_B_SPLINE_CURVE` and `RATIONAL_B_SPLINE_SURFACE` complex instance with
`Error::Unsupported`. Spec E3-06 now lists them as covered: `Curve3D::new` and `Surface::new` take one weight per
control point, and a weight list whose shape differs from the control net, or a weight <= 0, is `BadParameter`.
The unit test `rational_bspline_is_unsupported` (`crates/rumi-step/src/geometry.rs`) asserts the old answer
(`Unsupported { entity: "RATIONAL_B_SPLINE_SURFACE", id: 2 }`) on a hand-written instance. Reading rationals makes
that assertion false.

## Decision

The reader reads rational B-spline complex instances with their weights. `rational_bspline_is_unsupported` keeps its
name and its input and expects `Error::BadParameter` instead. Its input has 2x2 weights against an empty control net
(`((),())`), so the weight-shape check fires before the constructor. Its oracle comment cites this ADR and spec E3-06.
The change lands in the rational-reader item (#1377), once the user has applied `tests-changed-approved` to the plan PR.

## Consequences

- The test still guards a malformed rational instance, now with the typed error the spec names.
- `scripts/check-immutable.sh` passes on that item only with the label; without it the gate fails by design.
- Revisit if the spec's weight rule changes (for example, non-positive weights allowed).
