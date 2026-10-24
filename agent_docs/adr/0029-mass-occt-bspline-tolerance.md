# ADR-0029: MASS_OCCT_BSPLINE_REL is 1e-2

Status: accepted
Date: 2026-10-24

Plan: #965 (B-rep queries), milestone M3; spec E3-05. CR #1018, decided by the user on #1019. This is ADR-0011's
ADR for O4's change to an existing tolerance assertion; the PR still needs the user's `tests-changed-approved` label.

## Context

E3-05 provisioned `MASS_OCCT_BSPLINE_REL` at `1e-4` and said a lens beyond it is a finding, not a reason to widen it.
#977 compared Gauss-Green mass properties with OCCT (Gmsh `occ.getMass`, `occ.getCenterOfMass`) on the seven STEP
files. Analytic solids agree to 1.6e-15. `triplet` and the Cooke Triplet Barrel Demo differ by up to 5.0e-3 (a Cooke
lens centroid coordinate) and 7.8e-4 in volume. Quadrature is not the cause: 8 and 16 extra Gauss points agree to
1e-9. Two causes: `rumi-step` fits a planar face's circle pcurves on `triplet` with cubics, about 5e-4 mm off the
circle (3.2e-5 in area, 6.4e-5 in volume, 7.6e-5 in a centroid coordinate); and OCCT's default GProp is the less
accurate side on the Cooke lenses (lens 1: mesh extrapolation 606.712 mm^3, rumi 606.715, OCCT 607.140).

## Decision

`MASS_OCCT_BSPLINE_REL` is `1e-2`, twice the worst measured residual. Its class is a solid with a B-spline face or a
fitted pcurve, which includes `triplet`: `crates/rumi-step/tests/fixtures.rs` routes `triplet` to it (#979). The
analytic class keeps `MASS_OCCT_REL`. rumi is the converged side, so kill criterion Q / R5 continues.

## Consequences

- The OCCT comparison on B-spline solids is a gross-error check (a wrong sign, a missing face), not a precision one;
  precision on those solids rests on the mesh cross-check recorded above.
- Revisit if `rumi-step` fits pcurves more tightly (the `triplet` part of the residual goes away) or if an OCCT
  quadrature setting makes the oracle converge.
