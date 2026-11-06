# Plan [#1772]: Delaunay refinement

Status: draft
Branch: `plan/1772-delaunay-refinement` PR: pending Depends on: plan [#1310] (done) Roadmap: `agent_docs/roadmap.md`, row AB

## Problem

`rumi_mesh_tet::recover` (row W, plan [#1310]) gives a conforming Tet4 mesh of each fixture solid, but its tets are raw:
on the triplet lenses 88 to 92% of them are above a radius-edge ratio of 2 (Baseline, below). Row AB refines that mesh by
Delaunay refinement (spec E4-08: Shewchuk 1998; Cheng, Dey and Shewchuk 2012 ch. 8), so "Volume mesher" (E4-09 slivers,
E4-10 to E4-12) has quality meshes to work on toward R6. The row freezes the boundary: only interior points go in, so no
Steiner point lands on an `opt:` face and two bonded solids keep their shared faces.

## Ground truth

### Baseline (the row's first item, run at planning)

2026-11-06, MacMini2, head 3a13486, release build. A scratch test (deleted, never committed) read each fixture through
`tests/surface/mod.rs`'s `read` (`Params::default()`; `rename_opt` and every `opt:` tag protected, as W's O3 does), ran
`recover`, and measured `Recovered.mesh`. "btri rho > 2": boundary triangles whose own circumradius over shortest edge
exceeds 2. "non-LD": interior facets that fail `insphere` (`tests/common/mod.rs::locally_delaunay`'s test, counted). The
solid is one region and every recovered facet is on its skin, so the constrained Delaunay check is that every interior
facet is locally Delaunay. "Sharp": boundary edges whose two triangles meet inside the solid below 90°.

| Solid | Nodes | Tets | Boundary tris | btri rho > 2 | Tets rho > 2 | non-LD facets | Sharp edges (min) | Edge min / max (mm) | `recover` (s) |
| -- | -- | -- | -- | -- | -- | -- | -- | -- | -- |
| bar | 8 | 6 | 12 | 8 (67%) | 6 | 0 of 6 | 0 (90.0°) | 10.0 / 100.5 | 0.0 |
| triplet barrel | 1504 | 4260 | 3008 | 2200 (73%) | 4219 | 0 of 7016 | 0 (90.0°) | 0.435 / 21.4 | 1.0 |
| triplet lens1 | 4241 | 13546 | 8478 | 636 (7.5%) | 11913 | 0 of 22853 | 0 (90.0°) | 0.0055 / 1.55 | 23.4 |
| triplet lens2 | 2139 | 6809 | 4274 | 322 (7.5%) | 6468 | 0 of 11481 | 0 (90.0°) | 0.0081 / 1.95 | 5.8 |
| triplet lens3 | 3387 | 10781 | 6770 | 569 (8.4%) | 9928 | 0 of 18177 | 0 (90.0°) | 0.0062 / 1.78 | 16.0 |
| Cooke Lens 1 | 795 | 1939 | 1586 | 125 (7.9%) | 1276 | 9 of 3085 | 0 (90.8°) | 0.064 / 6.21 | 0.8 |
| Cooke Lens 3 | 582 | 1577 | 1160 | 30 (2.6%) | 619 | 9 of 2574 | 0 (94.4°) | 0.026 / 2.51 | 0.5 |
| Cooke Image Plane | 256 | 378 | 508 | 502 (99%) | 378 | 0 of 502 | 0 (90.0°) | 0.100 / 34.4 | 0.0 |
| Cooke Lens 2 | 372 | 995 | 740 | 133 (18%) | 277 | 1 of 1620 | 128 (75.7°) | 0.116 / 2.25 | 0.4 |
| Cooke Barrel | 2073 | 7144 | 4146 | 2322 (56%) | 6456 | 4 of 12215 | 64 (52.2°) | 0.025 / 19.3 | 7.8 |

No solid needed a Steiner point. Not yet measured: Gmsh's node count per solid at the row's maximum edge length (the
cap); it stays the first item's.

What it shows:

1. **The frozen boundary sets a floor.** A tet's circumradius is at least that of each of its faces, and its shortest edge
   at most each face's shortest edge, so a tet on a boundary triangle with radius-edge `r` has radius-edge at least `r`.
   With the boundary frozen, every "btri rho > 2" triangle keeps its one tet above 2 whatever is inserted. On the bar that
   is 8 of its 12 triangles (the 10 x 100 mm faces' halves, radius-edge 5.0), so the row's exit ("no tet above the bound
   outside the input-derived exception, empty on the bar") cannot hold as written. On the Image Plane and both barrels it
   is 56 to 99% of the boundary. `rumi-mesh-surf` meshes by chord and normal angle only (`Params`, spec E4-05), so a flat
   face is a few long triangles. Escalated (Change log).
2. **`recover`'s output is not always constrained Delaunay.** The bar and the triplet are; four Cooke solids have 1 to 9
   non-locally-Delaunay interior facets. The spec needs its Delaunay-restoring step (the row's conditional), or the exit's
   Delaunay clause holds only where the baseline says it does.
3. **Sharp boundary pairs are few.** Only Cooke Lens 2 (128 edges, 75.7°) and the Cooke Barrel (64, 52.2°) have them:
   the row's input-derived exception (finding 5) is empty on the bar and the triplet.
4. **The shortest features are tiny.** The triplet lenses have edges of 5.5 to 8.1 µm, below the Cooke's 0.1 mm rim
   (finding 12): radius-edge refinement grades from them, so the cap (4 times Gmsh's count) is where the lenses are tested.

### Code

- `crates/rumi-mesh-tet/src/triangulation.rs`: `Triangulation::insert` (Bowyer-Watson, `insphere_sos`; the cavity floods
  through adjacency with no constraint check), `insert_at`, `locate`. `crates/rumi-mesh-tet/src/segment.rs:43`:
  `acute_vertices`. `crates/rumi-mesh-tet/src/cavity.rs`: the facet-recovery cavity ([#1722]).
- `crates/rumi-mesh-tet/tests/common/mod.rs`: `check_delaunay`, `locally_delaunay`, `all_nodes_delaunay` (V's test helper,
  E4-02's promotion is AB's). `tests/surface/mod.rs`: the fixture reader and `rename_opt`.
- `crates/rumi-validate/src/lib.rs`: `Check` is `#[non_exhaustive]`; `Check::ALL` is the six mesh checks, pinned by tests
  under ADR-0021, so the constrained Delaunay check goes in beside `validate`, as `Check::SURFACE` and `Check::BREP` are,
  not into `Check::ALL` (it is not an invariant of every `VolumeMesh`: Gmsh's meshes need not be Delaunay).
- `crates/rumi-mesh-gmsh/src/lib.rs:150`: `mesh_step(step, size, runs_root)`, regions per STEP product name (the triplet
  and Cooke tests use 1 mm). `rumi-mesh-tet` does not yet dev-depend on it.
- Plan [#1752] (row AA, MacMini1) lists no file in `rumi-mesh-tet`, `rumi-validate` or `rumi-mesh-surf`, and lists
  `crates/rumi-core/src/tolerance.rs`, which AB does not touch.

### Prior art

Shewchuk's tetrahedral Delaunay refinement (1998) and Cheng, Dey and Shewchuk (2012) ch. 8 are the sources (permissive:
papers). TetGen is AGPL (clean room: never read). No maintained permissive Rust crate does constrained 3D Delaunay
refinement; the row builds on V's and W's code, as the row says.

## Outcomes

Proposed; the escalation's answer decides the exception and O2's bar clause.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | Spec E4-08 approved | given `agent_docs/specs/E4-08-delaunay-refinement.md` / when the user reads it on its issue / then the user approves it (ADR-0012) | `user` approval on the spec's issue | the spec issue's approval comment |
| O2 | The bar refines | given `recover`'s output of `bar.step` / when `rumi_mesh_tet::refine` with the spec's bound and a maximum edge length / then it terminates under the cap, the mesh passes `Check::ALL` and the constrained Delaunay check, its boundary equals the input's as node triples per tag, and no tet is above the bound or has an edge longer than the maximum outside the input-derived exception | `property` Cheng, Dey and Shewchuk 2012 ch. 8 (the bound) with `rumi-validate`'s checkers; `closed-form` the exception on the bar's 12 triangles | `crates/rumi-mesh-tet/tests/refinement.rs::bar_refines` |
| O3 | The triplet and the Cooke refine | as O2 on each `triplet.step` solid and each Cooke solid, the cap 4 times Gmsh's node count on the solid at the same maximum edge length | `property` as O2; `reference` Gmsh 4.15.2 `mesh_step` (the cap only, R6's `reference`) | `refinement.rs::fixture_solids_refine` |

## Non-goals

- Sliver removal, min dihedral above 15°, E4-10–E4-12 and ADR-0005's verdict: row "Volume mesher" (3D Delaunay bounds
  radius-edge, never dihedral).
- Cross-solid conformity at bonded interfaces: the frozen boundary keeps each solid's faces; matching two solids' copies of
  a face is "Volume mesher"'s.
- A new `rumi-core::tolerance` constant or an ADR (the row's independence of plan [#1752]).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#1722] | absorb (proposed) | refinement inserts through a constrained cavity; the fix (refuse to expand across a working-surface triangle) is the same rule, if the spec puts it in `cavity.rs` |
| [#1280] | related (proposed) | absorbed only if `insert` is rewritten, with the user's `tests-changed-approved` label (ADR-0011) |
| [#1294] | related | `tolerance.rs` is on plan [#1752] ([#1766]) |
| [#1719], [#1720], [#1721], [#1723], [#1340], [#1341] | related | files AB does not edit (`recover.rs`, `patch.rs`, `segment.rs`'s placement: review 2026-11-06 finding 2) |
| [#1752] | related | plan AA on MacMini1; no shared file |

## Constraints and assumptions

- Input `Recovered` (one region, its `boundary` per tag, its `patches`); output a `VolumeMesh` with the same boundary and
  tags. No B-rep in the API.
- Every topological decision through `rumi-predicates` (`orient3d`, `insphere`); no new predicate.
- The bound is a dimensionless quality target kept in the crate, as `DEFAULT_FACE_BUDGET` is; the maximum edge length a
  caller argument with no default.

## Decisions

Pending the escalation. No ADR planned (the row).

## Milestones

Written after the escalation's answer.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The frozen boundary floors the quality of the boundary tets (Baseline, point 1) | the exit is unreachable as written | escalated before the plan is finished |
| `recover`'s output is not constrained Delaunay on four Cooke solids | the restoring step is needed | the spec writes it (the row's conditional) |
| The lenses' µm edges grade the refinement | the cap fires on the lenses | the kill row (AB / R6) |

## Change log

- 2026-11-06 headless: baseline measured at planning, not as the plan's first item, as plan [#1752] did, so the plan is
  scoped on measured facts (row: Choose, add or reorder rows).
- 2026-11-06 headless: the baseline shows the frozen boundary at `rumi-mesh-surf`'s density floors the boundary tets'
  radius-edge (8 of the bar's 12 triangles, 56 to 99% on three solids); the row's exit is the user's, escalated before
  the plan is finished.
- 2026-11-06 [#1774] (user): split

[#1280]: https://github.com/ELEOptics/rumi/issues/1280
[#1294]: https://github.com/ELEOptics/rumi/issues/1294
[#1310]: https://github.com/ELEOptics/rumi/issues/1310
[#1340]: https://github.com/ELEOptics/rumi/issues/1340
[#1341]: https://github.com/ELEOptics/rumi/issues/1341
[#1719]: https://github.com/ELEOptics/rumi/issues/1719
[#1720]: https://github.com/ELEOptics/rumi/issues/1720
[#1721]: https://github.com/ELEOptics/rumi/issues/1721
[#1722]: https://github.com/ELEOptics/rumi/issues/1722
[#1723]: https://github.com/ELEOptics/rumi/issues/1723
[#1752]: https://github.com/ELEOptics/rumi/issues/1752
[#1766]: https://github.com/ELEOptics/rumi/issues/1766
[#1772]: https://github.com/ELEOptics/rumi/issues/1772
[#1774]: https://github.com/ELEOptics/rumi/issues/1774
