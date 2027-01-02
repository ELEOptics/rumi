# ADR-0059: Hex8 elasticity selects its formulation through `ElasticOptions`

Status: accepted 2026-12-08 (decided by the user at plan #2980's M4 demo, [#3048])
Date: 2026-12-06

Plan: [#2980] (Hex8 and Wedge6 elements), milestone M2, work item [#2994]. Verdict at M4's demo.

## Context

Hex8 with full 2 x 2 x 2 integration shear-locks in bending: a bar one or two cells thick reads stiffer than
Euler-Bernoulli. The STOP load cases (a through-thickness thermal gradient bending a lens barrel wall) are bending, so the
formulation decides whether a hex model is usable. Wedge6 shares the linear-by-linear shear locking.

## Decision

`solve_elastic_with(mesh, material, loads, fixed, &ElasticOptions { hex8: Hex8::Full | Hex8::Incompatible })` selects
the Hex8 formulation. `solve_elastic` delegates with `Hex8::Full`, so `rumi-structural`'s calls and every existing test
are unchanged (ADR-0011). M2 ships `Full` only. M4 adds `Incompatible`: the nine Wilson modes of Taylor, Beresford and
Wilson (1976), built on the centroid Jacobian and condensed per element, with the modes' thermal load term. `Full` stays
the default until AX (the first tool run on hexes) flips it.

## Measurement (M2, [#2994])

Cantilever 10 x 10 x 200 mm of 5 mm cubes (2 through the thickness, 40 along), nu = 0, uniform lateral body force, clamped
at z = 0, full integration, mean tip u_x over Euler-Bernoulli wL^4/(8EI) (`cargo test -p rumi-fem --test hex_elastic
cantilever_locking_ratio -- --nocapture`):

| Element | Tip u_x (mm) | Euler-Bernoulli (mm) | Ratio |
| -- | -- | -- | -- |
| Hex8 | 3.05333e-1 | 3.42857e-1 | 0.8906 |
| Wedge6 | 3.05343e-1 | 3.42857e-1 | 0.8906 |

The plan predicted about 0.89, so full integration locks as expected and M4's incompatible modes have something to fix.
Patch tests hold to round-off, and the manufactured solution converges at L2 order about 2 and H1 order about 1 on both
kinds.

## Consequences

- Hex8 and Wedge6 models of thin bending members read about 11 percent stiff with `Full`; callers should not trust them
  until `Incompatible` lands.
- Wedge6 has no incompatible-mode variant planned; its ratio is recorded here, and a fix is a later row.
- Revisit when M4 measures `Incompatible`, and when AX flips the default.

## Verdict

Go (the user, 2026-12-08, on [#3048], at the M4 demo of plan [#2980]). The Decision stands as built: `ElasticOptions
{ hex8: Hex8::Full | Hex8::Incompatible }` selected through `solve_elastic_with`, `Full` the default until AX flips it.
Measured at M4 ([#2999], [#3000], [#3001]) on the cantilever above
(`cargo test -p rumi-fem --test hex_bending -- --nocapture`):

- Tip u_x over Euler-Bernoulli: `Incompatible` 1.0015 (3.43357e-1 mm), against `Full` 0.8906 and the Timoshenko shear
  term's about 1.002, inside `CANTILEVER_TIP_REL`.
- Linear-u patch, worst nodal error: 2.2e-18 mm regular, 5.2e-18 mm with an interior node moved.
- Linear-gradient thermal bend, worst nodal error: 2.4e-11 mm of 0.46 mm, against the full isotropic field (CR [#3037]).
- Wedge6 keeps its 0.8906; its fix is a later row.

[#2980]: https://github.com/ELEOptics/rumi/issues/2980
[#2994]: https://github.com/ELEOptics/rumi/issues/2994
[#2999]: https://github.com/ELEOptics/rumi/issues/2999
[#3000]: https://github.com/ELEOptics/rumi/issues/3000
[#3001]: https://github.com/ELEOptics/rumi/issues/3001
[#3037]: https://github.com/ELEOptics/rumi/issues/3037
[#3048]: https://github.com/ELEOptics/rumi/issues/3048
