# Plan [#2470]: Volume mesher

Status: draft
Branch: `plan/2470-volume-mesher` PR: none yet Depends on: plan [#2351] (done) Roadmap: `agent_docs/roadmap.md`, row AK
Course check: to be set once the outcomes are fixed (after the user answers OQ-13, R6's dihedral bar). Switch signal: to be set with it.

## Problem

R6, the in-house tet mesh of the sample assembly, is the meshing epic's one open outcome (E4 exit, G4). The frozen-boundary
design meets its bars on four solids, but only in scratch code: plan [#2319]'s spike (`frozen.patch`, `fb_probe.rs`) on Gmsh's
surface and plan [#2351]'s rerun ([#2458]) on rumi's own surface. No tool reaches the in-house path (`mesh` and `thermal_steady`
run Gmsh only, review 2026-11-17 finding 12), so neither an agent nor phos-core can get an in-house mesh, and ADR-0005
(in-house meshers, Gmsh only as fallback) is still `proposed`.

## Ground truth

- **Volume driver.** `crates/rumi-mesh-tet` has the Delaunay core, boundary recovery and refinement (`refine.rs`, spec
  E4-08 with CR [#2449]'s circumcentre rule and CR [#2455]'s convex wedge). The improvement pass (smoothing, edge removal for
  rings of 3 to 7, 2-3 and 3-2 flips, interior insertion) exists only in `agent_docs/plans/2319-frozen-boundary-spike/frozen.patch`
  (`improve.rs`) with inline constants ([#2341]). E4-09 (sliver handling) is a `[SPEC]` backlog item.

- **Surface source.** `rumi_mesh_surf::mesh` sized (`max_edge` h, `min_angle` 20°), done on plan [#2351]; spec E4-05 and
  `rumi-mesh-surf` are AH's (plan [#2278]) until it merges, so this plan edits neither.

- **Measured, [#2458] (doc 14, "rerun on the fixed head", 2026-11-25), rumi's surface, boundary frozen:**

  | Input | Nodes (× Gmsh) | Exception | Min dihedral outside the exception | Min dihedral over the whole mesh | Gmsh's whole-mesh min |
  | -- | -- | -- | -- | -- | -- |
  | hex | 68 (0.24×) | 0 of 148 | 28.2° | 28.2° | 15.0° |
  | barrel | 8962 (1.03×) | 1509 of 32710 (4.6%) | 18.6° | 17.9° | 11.1° |
  | lens1 | 2369 (1.21×) | 0 of 9281 | 25.0° | 25.0° | 13.5° |
  | cooke1 | 1702 (1.28×) | 0 of 7010 | 25.0° | 25.0° | 12.8° |

  OQ-13's premise (the barrel's needles at 1.0°) is from Gmsh's surface ([#2319]); on rumi's surface the whole-mesh minimum
  clears 15° on all four. The whole assembly (`fixtures/step/Cooke Triplet Barrel Demo.step`, every solid) has not been run.

- **Tool boundary.** `MeshRequest` is `crates/rumi-mcp/src/tools.rs:74`; it has no `mesher` field.

- **Gate cost.** A heavy gate test is timed in debug before it is committed (CR [#2438]: O2 of plan [#2351] needed opt-level 2).

- **Sizing history.** Plan [#2351] ran 31 items against 11 planned; the kill clause keeps a four-times bound.

## Outcomes

Proposed; O2's bar waits on the user's answer to OQ-13 (Change log).

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `mesh` with `mesher: inhouse` returns an in-house tet mesh | given a fixture STEP / when `rumi mesh` runs with `mesher: inhouse` / then the run ends `Ok` through `rumi-jobs` and `validate` passes every `Check::ALL` | `property` `rumi-validate` checkers | tbd |
| O2 | R6's dihedral bar on the four inputs | given hex, lens1, barrel, cooke1 / when meshed in-house / then the bar OQ-13 settles holds | `property` quality thresholds (R6) | tbd |
| O3 | Interface conformity | given a two-solid fixture / when meshed / then the shared face's triangles match on both solids | `property` triangle sets equal | tbd |
| O4 | Gmsh comparison | given the four inputs / when both meshers run, each on its own surface / then quality and volume are reported side by side | `reference` Gmsh ([#1290]) | tbd |
| O5 | Gmsh-only inputs refused | given `inhouse` with `boolean_tolerance_mm`, a `heal.json` or a `gmsh:<id>` face name / then `invalid_request` names the accepted forms | `property` typed error | tbd |

## Non-goals

- E4-10 (Tet10), E4-11 (corpus scoreboard), E4-12 (minimizer), E4-13 (axisymmetric): not on the row (roadmap, Plans).
- Spec E4-05 and `rumi-mesh-surf` changes: AH's until plan [#2278] merges.

## Existing issues

Proposed buckets, from the row's notes (`roadmap-history.md`, `### AK`); confirmed with the outcomes.

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#2341] | absorb | the improvement pass's constants into `rumi-core::tolerance` |
| [#2233] | absorb | O3 `fixture_solids_refine` unignored by O2 |
| [#2342], [#2343], [#2330], [#2335] | absorb | the spike's defects, ported fixed |
| [#2462] | absorb | convex-wedge test reads `PLANAR_SNAP` as a sine |
| [#1878] | tbd | E4-15: whether `split` and its ignored tests stay |
| [#2222], [#2234], [#2241], [#2242], [#2249] | tbd | split-path defects: moot if `split` goes ([#1878]) |
| [#1829], [#1830], [#1900], [#1901], [#1912], [#1294], [#1723] | tbd | read at scoping |
| [#1290] | absorb | O4 |

## Constraints and assumptions

- Boundary frozen: the volume step never changes the surface (plan [#2319]'s go).
- Shape first, size a soft penalty, never a hard edge cap (the user, 2026-11-21).

## Decisions

- ADR-0005 verdict at plan end. E4-09 is `[SPEC]`: a spec work item first (ADR-0012).
- Core: `rumi-core::tolerance` ([#2341]'s constants, beside AH's `POLE_TIE`).

## Milestones

To be drafted once O2's bar is settled.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The whole assembly behaves unlike the four solids | O2 fails | M1 runs the assembly before the pass is productionised |

## Change log

- 2026-11-26 headless: draft published to ask OQ-13 (R6's 15° bar) before scoping, as the roadmap asks (row: not listed; changing an acceptance test is the user's).
- 2026-11-26 [#2471] (user): keep

[#1290]: https://github.com/ELEOptics/rumi/issues/1290
[#1294]: https://github.com/ELEOptics/rumi/issues/1294
[#1723]: https://github.com/ELEOptics/rumi/issues/1723
[#1829]: https://github.com/ELEOptics/rumi/issues/1829
[#1830]: https://github.com/ELEOptics/rumi/issues/1830
[#1878]: https://github.com/ELEOptics/rumi/issues/1878
[#1900]: https://github.com/ELEOptics/rumi/issues/1900
[#1901]: https://github.com/ELEOptics/rumi/issues/1901
[#1912]: https://github.com/ELEOptics/rumi/issues/1912
[#2222]: https://github.com/ELEOptics/rumi/issues/2222
[#2233]: https://github.com/ELEOptics/rumi/issues/2233
[#2234]: https://github.com/ELEOptics/rumi/issues/2234
[#2241]: https://github.com/ELEOptics/rumi/issues/2241
[#2242]: https://github.com/ELEOptics/rumi/issues/2242
[#2249]: https://github.com/ELEOptics/rumi/issues/2249
[#2278]: https://github.com/ELEOptics/rumi/issues/2278
[#2319]: https://github.com/ELEOptics/rumi/issues/2319
[#2330]: https://github.com/ELEOptics/rumi/issues/2330
[#2335]: https://github.com/ELEOptics/rumi/issues/2335
[#2341]: https://github.com/ELEOptics/rumi/issues/2341
[#2342]: https://github.com/ELEOptics/rumi/issues/2342
[#2343]: https://github.com/ELEOptics/rumi/issues/2343
[#2351]: https://github.com/ELEOptics/rumi/issues/2351
[#2438]: https://github.com/ELEOptics/rumi/issues/2438
[#2449]: https://github.com/ELEOptics/rumi/issues/2449
[#2455]: https://github.com/ELEOptics/rumi/issues/2455
[#2458]: https://github.com/ELEOptics/rumi/issues/2458
[#2462]: https://github.com/ELEOptics/rumi/issues/2462
[#2470]: https://github.com/ELEOptics/rumi/issues/2470
[#2471]: https://github.com/ELEOptics/rumi/issues/2471
