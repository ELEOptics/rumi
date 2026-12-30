# rumi-nurbs

A part of [rumi](https://github.com/ELEOptics/rumi). To use rumi, start with `rumi-fea` (Rust) or `rumi-cli` (command
line); this page is for people who work on this part.

NURBS curves (2D pcurves, 3D) and tensor-product surfaces, with the B-spline and rational evaluation moved
from phos-core (spec `agent_docs/specs/E1-05-nurbs-move.md`, ADR-0013). Depends on `rumi-core` and
`thiserror` only.

Surveyed phos-core SHA: `e7b5cc4befa9add0c569894239fefc32ed5b93da` (2026-10-06, branch `main`).

## Key types
- `Curve2D`, `Curve3D`, `Surface`: built only through `new`, which checks degree, knots, control points and
  weights (`CONVENTIONS.md`, NURBS and surfaces). A value that exists passes every check.
- `Curve3D::{knots, control_points, weights}`: read-only, as `Curve3D::new` takes them, so `new` rebuilds an equal curve.
- `Error`: the constructor and evaluation errors; converts to `rumi_core::Error::Failed { what: "nurbs", .. }`.
- `Curve2D::{evaluate, derivatives}`, same for `Curve3D`: point and derivatives `0..=order`, order at most 2, above that
  `NotImplemented` (A3.2, A4.2), one routine in `src/curve.rs` for 2D, 3D, rational or not. A parameter outside the domain is an error.
  A coordinate every control point shares is the curve's exactly, and its derivatives' 0 (spec E1-05, CR #3375: the
  convex hull, P4.2 and P4.3; A4.1 and A4.2 in f64 round it an ulp or two off, taking a planar face's edge samples off
  its plane). Tested by `tests/shared_coordinate.rs`.
- `Surface::{evaluate, partials}`: the point and `[S, S_u, S_v, S_uu, S_uv, S_vv]` (prefix for order 0, 1, 2; above that
  `NotImplemented`), one routine in `src/surface.rs` for rational or not (A3.6, A4.4). A parameter outside the domain is an error.
- `Curve2D::new_lifted(edge, sub_domain, reversed, analytic, periods, anchors, pole_radius)` (`src/lifted.rs`, spec E1-06 Pcurve row): a pcurve that is the
  closed-form inversion of a 3D edge onto a cylinder, cone, sphere or torus, unwrapped against its anchors (`N >= 32`) plus whole
  periods, a sample within `pole_radius` of the axis keeping its anchor's angle; `s` is linear in the edge parameter over `sub_domain`, `degree` 1, `spans` the edge's spans inside it, `derivatives` by the
  chain rule (order 2 by difference). `Curve2D::lifted()` returns the parts (`Lifted`), `None` for a B-spline.
- `Curve2D::spans`, `Curve3D::spans`, `Surface::spans` (per direction): the distinct knots of the domain, ends included, as `Param`;
  span `i` is `spans[i]..spans[i + 1]`. The box, the inside test and the quadrature sample per span.
- `Frame`, `circle_arc_3d`, `ellipse_arc_3d` (eccentric angle, two radii), `circle_arc_2d`, `cylinder_patch`, `cone_patch` (radius 0 allowed while the range stays short of the apex), `apex_cone_patch` (apex on one row), `sphere_patch`, `torus_patch` (`src/analytic.rs`): exact rational
  arcs (A7.1) and revolved or ruled patches (A8.1) as `Curve3D`, `Curve2D` and `Surface`. Angles are radians as `Param`; the
  domain is the angle (or height) range given, exact at the knots only. Bad input is `Error::Analytic`.
- `Surface::{plane, cylinder, cone, sphere, torus}`, `Surface::analytic()` -> `Analytic`, `Surface::poles()` -> `Pole` (`src/own.rs`, spec
  E1-06 Surface row): analytic kinds inside `Surface`, parametrised as ISO 10303-42 does (angle in radians, length or
  latitude), closed-form `evaluate` and `partials` inside the box; a parameter within `KNOT_ROUND_OFF` of an end is taken as that end, as a patch does (`basis.rs`'s `span_index`), and `OutOfDomain` is beyond. `domains`, `spans`,
  `degrees` and `is_rational` answer as the patch each replaces. `poles()` returns the sphere's `v = +-pi/2` rows and an apex cone's (`radius` 0) `v = 0` row when
  the box ends exactly there, no sampling; `analytic()` is `None` for a patch. `cone`'s `v` is the height with the radius `radius + v tan(half_angle)`; `torus`'s `v` is the tube angle. `invert` is closed form on all five kinds (next bullet).
- `Surface::invert(point, guess)` (`src/inversion.rs`): the `(u, v)` nearest a point. On the plane, cylinder, cone, sphere and torus
  it is closed form and never fails: projection onto the plane, `atan2` about the axis for the angle,
  latitude on the sphere, the foot on the generator line for the cone's height, `atan2(z, rho - R)` for the torus's tube angle.
  At a pole or the cone's apex it is `Ok` with the guess's `u` and the pole or apex row as `v`. An angle is wrapped by whole
  turns into the box (the nearest end when the box is partial); a parameter is clamped to the box. Only a
  NURBS patch uses Newton, with Piegl and Tiller §6.1's two stopping tests (`INVERT_POINT`, `INVERT_COSINE` in
  `rumi-core::tolerance`), Gauss-Newton where the Hessian is not positive definite, backtracking, clamped to the domain
  and wrapped across the seam of a closed direction (the end edges coincide). On a patch, a pole or apex (singular
  Jacobian) or no convergence is `Error::Inversion`.

## Test
`cargo test -p rumi-nurbs`. `tests/oracle.rs` holds the O3 and O4 acceptance tests against truck-geometry
0.5 (dev-dependency) and the closed-form circle and cylinder.
