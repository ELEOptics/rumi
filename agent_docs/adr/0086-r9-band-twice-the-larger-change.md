# ADR-0086: R9's band is twice the larger of the two runs' changes

Status: accepted (2026-12-19, by the user, relayed by the director, on CR [#3376]: "Widen by a stated rule"; the
`tests-changed-approved` label for the assertion below is the user's to put on the PR)
Date: 2026-12-19

## Context

Roadmap R9 holds a hex lens's fields to the all-tet value, Tet10 for displacement and Tet4 for temperature, extrapolated
from two sizes. Since 2026-12-10 (the user, "Your R17 rule (Recommended)"), the band has been the larger of two values:

- twice the hex run's own change under one halving;
- the all-tet run's own change under its last halving.

`crates/rumi-mesh-axi/tests/band.rs`, `one_lens_is_within_r9s_band_of_tet10`, asserts it on four scalars of the
triplet's second lens.

The flat-face rules (CR [#3375], ADR-0085) leave the hex runs bit-identical and move only the Tet10 runs:

- the back cap's extrapolated `u_z` moves by 1.6e-9 mm (7 ppm);
- the Tet10 change, which is that scalar's band, shrinks 3.4% (1.3714e-6 to 1.3254e-6 mm);
- the back cap's `u_z` was already at 96.6% of its band (1.3249e-6 mm off) and goes 0.08% past it.

So this is a band too tight for any change to the Tet10 meshes, not a field value moving. Both runs are computed live,
so there is nothing to re-record.

## Decision

1. **R9's band is `BAND_FACTOR` (2) times the larger** of the hex run's change and the all-tet run's change, each
   under its last halving.
   - **Why the factor:** the hex run is off the extrapolated reference by at most the sum of the two runs' errors.
     Each error is about its own change under a halving, or less (order 1 or better). That sum is at most twice the
     larger change.
   - **What was wrong before:** the old rule put the factor on the hex change alone. The reference's change is only an
     estimate of the reference's own error, and so needs the same factor.
2. **One assertion changes** (ADR-0011), in `band.rs`:
   - before: `band = max(BAND_FACTOR * |Δhex|, |Δtet10|)`;
   - after: `band = BAND_FACTOR * max(|Δhex|, |Δtet10|)`.
   - **Red, under the old band with the three rules:** u_z back is 0.08% past (farm job rumi-3651e76).
   - **Green under the new band:** u_z back is 1.33e-6 mm off, against 2.65e-6.
3. **Docs that change with it:**
   - `BAND_FACTOR`'s justification, in `crates/rumi-mesh-axi/tests/tolerances.rs`;
   - spec E4-13's test plan.
   - Roadmap R9's oracle text is the director's edit.
4. **What doesn't change:** R17's own band (`crates/rumi-mcp/tests/r9_band.rs`: the in-house run against Gmsh, the
   floor at Gmsh's change). The user's choice is about R9's test. Carrying the rule over to R17 would be its own CR.

## Alternatives

- **Keep the band and add a third Tet10 level at h/4:** a better extrapolation, but about 8 times the Tet10 tets, on
  a test that takes 45 s in release today.
- **Re-record:** impossible, since nothing in the test is recorded.

## Consequences

- The band is at most twice as wide as before, where the Tet10 change is the larger: u_z back's goes from 1.33e-6 to
  2.65e-6 mm. A real error in the hex mesher still has to exceed twice the larger of the two runs' own changes.
- R9 and R17 now state different rules. Revisit if the user wants them the same.

[#3376]: https://github.com/ELEOptics/rumi/issues/3376
[#3375]: https://github.com/ELEOptics/rumi/issues/3375
