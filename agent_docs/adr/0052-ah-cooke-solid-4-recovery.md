# ADR-0052: Cooke solid 4 leaves the recovery test until #2635

Status: accepted 2026-11-30 (decided by the user on #2633)
Date: 2026-11-30

Plan: [#2278] (Analytic surfaces 2), row AH, milestone M3, issue [#2636]; CR [#2632]; spike [#2630].

## Context

On the merge of this plan with `origin/main` (`72bad9fe`), `recover` ends in `NoProgress` on Cooke solid 4's cone
(`brep:4`) and adds 131 points to a valid surface. The spike ([#2630]) found the merged cone's rim nodes equal to main's
bit for bit and its interior nodes on the cone to 8.2e-15 mm, and none of four trial fixes works. `recover` is outside
this plan's files. `scripts/check-immutable.sh` fails on a removed assertion without an ADR (ADR-0011).

## Decision

`cooke_solids_recover_under_the_policy` in `crates/rumi-mesh-tet/tests/recovery.rs` runs on every Cooke solid but 4.
Solid 4 moves to the new test `cooke_solid_4_recovers_under_the_policy`, with the same assertions, carrying
`#[ignore = "#2635: recover runs away on this surface once plan #2278 is merged with main"]`. Every assertion of
`recovers_under_the_policy` stays, for every solid, and `triplet_solids_recover_under_the_policy` is unchanged. [#2635]
fixes `recover` and removes the ignore.

This ADR also names the figure of main's new solid `hex_prism#0` for `curve_free.rs` `BASE_RESIDUAL` ([#2637]): the
residual measured at main `72bad9fe`, which has none of this plan's lifts, computed as `fixtures.rs` computes it (largest
of area, volume and centroid, `|got - want| / max(1, |want|)`) and rounded up to four digits. The figure is: 3.101e-13.

## Consequences

- The plan merges with solid 4's recovery unproven on the merged surface; the ignore names [#2635] as the way back.
- No tolerance, assertion or `recover` code changes.
- Revisit when [#2635] lands: the ignored test is unignored, and the one test could take solid 4 back.

[#2278]: https://github.com/ELEOptics/rumi/issues/2278
[#2630]: https://github.com/ELEOptics/rumi/issues/2630
[#2632]: https://github.com/ELEOptics/rumi/issues/2632
[#2635]: https://github.com/ELEOptics/rumi/issues/2635
[#2636]: https://github.com/ELEOptics/rumi/issues/2636
[#2637]: https://github.com/ELEOptics/rumi/issues/2637
