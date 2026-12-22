# ADR-0085: Exact plane coordinates move two recorded values

Status: accepted (2026-12-19, by the user, relayed by the director, on CR [#3375]: "Approve"; the
`tests-changed-approved` label for the two tests below is the user's to put on the PR)
Date: 2026-12-19

## Context

CR [#3375] adds three rules for flat faces:

- **Spec E1-05, the shared coordinate:** a coordinate every control point of a curve shares is the curve's exactly.
- **Spec E4-05, the plane snap:** a node of a face on a plane normal to an axis takes the plane's coordinate, a move of
  at most `COINCIDENT`.
- **Spec E4-05, the bowed piece:** a chord-bad triangle on a boundary piece the surface bows away from asks for the
  piece.

ADR-0011 lets an expected value of a test on main change only with an ADR and the user's `tests-changed-approved`
label. Two tests move with the three rules:

- `crates/rumi-mesh-inhouse/tests/identity.rs`, `thin_tubes_mesh_as_before_the_speed_up`, holds the 5 mm tube's
  mesh to the bit: (4335 nodes, 22360 tets), digest 0x89e38b6289d147d2 (ADR-0083).
- `crates/rumi-mesh-inhouse/src/interface.rs`, `two_rings_sample_their_common_circles_differently`, asserts that the
  spacer's `end1` loop and the retainer's `end0` loop on their shared annulus are different node sets. That is the
  2026-12-08 quirk: each solid split a boundary piece of the circles the other did not, 144 nodes against 145.

With the circles' samples exactly in their planes, both values move. No curve changes shape: the shared coordinate
removes rounding only, and the snap moves a node by at most `COINCIDENT`.

## Decision

1. **The 5 mm tube is re-recorded** at (4344 nodes, 22410 tets), digest 0x5bea1d8d14b43be7. The 2 mm tube is
   unchanged.
2. **The ring test becomes `two_rings_sample_their_common_circles_alike`:** both loops are the same 144 nodes by x,
   y and z, and the test asserts the two sets equal.
3. **The R9 band test is not changed here.** `crates/rumi-mesh-axi/tests/band.rs`, `one_lens_is_within_r9s_band_of_tet10`,
   also goes red with the three rules (the back cap's `u_z` 0.08% past its band). Its band is R9's rule, which the user
   changes in its own ADR, ADR-0086.

Measured on the farm (job rumi-3651e76, the snap unbounded, and job rumi-f7f2f59, bounded): the suite's only failures
are these three tests.

## Alternatives

- **Keep the rounding:** ftc_08 rc's facet split breaks on two nodes 1.8e-15 mm off z = 0, ctc_03 rc stays at 1.1
  degrees, and the bowed-piece cascade keeps ending by ulp luck.
- **Delete the ring test:** its quirk is resolved, but the test now pins that two solids sample a shared circle alike,
  so a bond of the two takes the overlay's identical-loop path.

## Consequences

- The digest records the exact-plane mesh. A later change that brings rounding back off a plane moves it again.
- The 2026-12-08 quirk (11-quirks.md) is resolved, and a note says so (the file is append-only).
- `two_samplings_of_one_circle_bond_on_their_union` still passes, but its two loops are now the same, so it no longer
  reaches the overlay's union path. A fixture whose two samplings differ (by size, say) would cover that path again;
  it is not added here.
- Revisit if surfaces get the shared-coordinate rule too (not proposed): the digest would move again.

[#3375]: https://github.com/ELEOptics/rumi/issues/3375
