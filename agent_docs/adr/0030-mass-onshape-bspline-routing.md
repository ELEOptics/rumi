# ADR-0030: O5 compares B-spline solids with Onshape at MASS_OCCT_BSPLINE_REL

Status: accepted
Date: 2026-10-24

Plan: #965 (B-rep queries), milestone M3; spec E3-05. CR #1041, decided by the user on #1042. This is ADR-0011's
ADR for O5's change; the PR still needs the user's `tests-changed-approved` label, which covers O4's (ADR-0029) and
O5's routing.

## Context

O5 (`crates/rumi-step/tests/fixtures.rs::mass_properties_match_onshape`) compares Gauss-Green mass properties with
Onshape's, now taken from the API at full precision (#978) instead of 6 displayed digits. Measured by CR #1041:

- Analytic fixtures (`bar`, `two_slab`, `cutters`, `overlap3`, `sphere`): worst residual 1.2e-15.
- `triplet`: OCCT and Onshape agree to 1e-13, so rumi's miss against Onshape (up to 7.6e-5) is the cubic-pcurve
  residual ADR-0029 already accepts.
- Cooke lenses: the two reference kernels disagree with each other by up to 9.6e-4 in volume. rumi lies between them
  and within 5e-6 of the mesh-extrapolated Lens 1 volume. The worst rumi vs Onshape residual is 1.7e-3 (Lens 1
  centroid z).

## Decision

O5 compares a solid with a B-spline face or a fitted pcurve (`triplet` and the Cooke) against Onshape at
`MASS_OCCT_BSPLINE_REL` (`1e-2`, ADR-0029), as O4 does against OCCT. The analytic fixtures stay at
`MASS_ONSHAPE_REL`, set to `1e-10` from the measured residual, with `MASS_OCCT_REL`'s margin. No new constant.

## Consequences

- The Onshape comparison on B-spline solids is a gross-error check, as the OCCT one is; precision there rests on the
  mesh cross-check (ADR-0029).
- The constant and the test edit land in #979.
- Revisit with ADR-0029: tighter pcurve fits remove the `triplet` part of the residual.
