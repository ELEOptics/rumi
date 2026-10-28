# Plan [#1220]: Delaunay core

Status: draft
Branch: `plan/1220-delaunay-core` PR: none yet Depends on: none Roadmap: `agent_docs/roadmap.md`, row V

## Problem

The in-house volume mesher (R6, row "Volume mesher") needs a Delaunay tetrahedralization to recover boundaries
into and refine, and that needs an exact in-sphere test. rumi has neither: `rumi-predicates` exposes only
`orient3d` (`crates/rumi-predicates/src/lib.rs`), and no crate builds tets (only `rumi-mesh-gmsh`, through the
Gmsh subprocess). This row builds the point-set half: `insphere` and its perturbed form `insphere_sos`, tested
against an exact reference (R4), and `rumi-mesh-tet`, the Delaunay tetrahedralization of a finite point set (E4-06).

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `insphere` and `insphere_sos` give the exact sign on adversarial inputs | given proptest generators (uniform random, cospherical, coplanar, collinear, near-degenerate, extreme magnitudes) / when `cargo test -p rumi-predicates` / then every `insphere` sign equals the exact rational determinant's, and every `insphere_sos` sign equals it where that is non-zero and is the documented perturbation's sign (non-zero for a non-flat tet) where it is zero | `reference` OQ-11's exact arithmetic (pending the user's answer; default `num-rational` `BigRational`, a cofactor determinant of the `f64` inputs taken exactly) | `crates/rumi-predicates/tests/insphere_props.rs::{insphere_matches_exact, insphere_sos_matches_exact_or_perturbation}` |
| O2 | `rumi-mesh-tet` tetrahedralizes a point set into a `VolumeMesh` that is its Delaunay tetrahedralization, and refuses sets it cannot mesh | given each generator's set (uniform random; a regular grid; points on a sphere; a cube's corners with its centre) / when `rumi_mesh_tet::tetrahedralize` / then the mesh passes `rumi-validate`'s checks (orientation, conformity, watertightness, manifoldness, Euler) and the Delaunay check (every input point a node, every hull facet with every point on its inner side by `orient3d`, every interior facet locally Delaunay by `insphere`); and given two points within `COINCIDENT`, fewer than four points, or a coplanar set / then the matching typed error | `property` the Delaunay lemma (Cheng, Dey and Shewchuk 2012, ch. 4) with `rumi-validate`'s checkers: a mesh passing all of them is the Delaunay tetrahedralization of its input (the unique one in general position) | `crates/rumi-mesh-tet/tests/acceptance.rs::{uniform_random_is_delaunay, grid_is_delaunay, sphere_is_delaunay, cube_with_centre_is_delaunay, refusals_are_typed}` |
| O3 | ADR-0005's first evidence: the tet set agrees with Gmsh on uniform random sets, and the throughput is known | given 200 and 10^4 uniform random points (fixed seeds) / when `cargo run --release -p rumi-mesh-tet --example random_points -- 1220 <seed> <out-dir>` and the same points through Gmsh 4.15.2's `gmsh.algorithm.tetrahedralize` in the pinned venv / then the two tet sets are equal (as sets of sorted node quadruples), and the run on 10^5 points prints `tets/min`, both recorded in this plan's Change log | `reference` Gmsh 4.15.2 `tetrahedralize` (manual cross-check, not gated: row V); `measurement` the example's timing | manual, the M3 demo (`crates/rumi-mesh-tet/examples/random_points.rs`) |

## Non-goals

- Boundary recovery, refinement, slivers, Tet10, the corpus and scoreboard (E4-07–E4-12, E1-08): row "Volume mesher", next plan.
- `incircle` (E4-13): waits for its first consumer (row V, review 2026-10-27 finding 2).
- A `Mesher` implementation, `rumi` tool or MCP tool: no outcome needs one before boundary recovery (row V).
- Any sizing field, or a new `rumi-core::tolerance` constant: the mesher is for mm-scale sets; `COINCIDENT` is the only tolerance it reads (row V).
- The Delaunay check in `rumi-validate` (E4-02's Delaunay property): stays a `rumi-mesh-tet` test helper until refinement needs it (row V, finding 3).
- A Gmsh oracle script or a change to `agent_docs/oracles/gmsh.md`: the Gmsh comparison is a manual cross-check, and on degenerate sets Gmsh's output has zero-volume tets (row V, finding 1).
- A spatial sort (BRIO, Hilbert) for speed: O3 measures what plain random insertion order gives; ADR-0005's verdict, and any speed work, stays with "Volume mesher".

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#362] | related | `scripts/lint-predicates.sh` misses one rustfmt layout; this plan adds no wrapped sign method, and `scripts/` is Core |
| [#1178] | related | `rumi-mesh-surf`'s uv scaling (spec E4-05 step 4); the 2D CDT, not this crate |
| [#1208] | related | plan U (B-rep healing), on another Mac; shares no file with this plan (row V) |

## Constraints and assumptions

- Every topological decision goes through `rumi-predicates` (ADR-0007): the walk, the cavity test and the hull check.
- `robust` 1 has `insphere` (plain sign) but no perturbed form; `insphere_sos` perturbs only the lifting map, so its
  degenerate branch reduces to `orient3d` signs of four of the five points (Devillers and Teillaud 2011), with no
  new exact arithmetic.
- No new `rumi-core::tolerance` constant; two points within `COINCIDENT` (1e-6 mm) are refused.
- The `rumi-validate` debug hook (ADR-0026) runs once per `tetrahedralize` call, as `rumi-mesh-surf`'s does.
- Assumption (OQ-11, open): the exact reference is `num-rational` as a dev-dependency of `rumi-predicates`. If the
  user chooses otherwise, item 1 and the O1 oracle change before any code.
- Sizing: rows of this shape ran about four times their planned items (roadmap, Facts for later rows); 14 items
  are planned, about 40 issues budgeted, and milestones split before the row does.

## Decisions

- Relies on ADR-0005 (`proposed`: in-house tet mesher; its verdict stays with "Volume mesher", O3 is its first
  evidence), ADR-0007 (exact predicates, Simulation of Simplicity named), ADR-0009 (no bare `f64` in public
  signatures), ADR-0012 (spec E4-06 approved on its issue before the mesher's items), ADR-0013 (no port here),
  ADR-0026 (the debug hook).
- No new ADR: `insphere_sos` is ADR-0007's named scheme, and the crate is ADR-0005's.
- Core changes (approved with this plan):
  - `Cargo.toml` `[workspace.dependencies]`: add `num-rational` (OQ-11's answer), drop `rug = "1"` (LGPL-3.0+, unused).
  - `rumi-predicates`' public API, additive: `insphere` and `insphere_sos`.
  - `agent_docs/specs/E4-06-tet-mesher.md`, new, the user approves it on its issue.

## Milestones

### M1: Exact in-sphere GitHub: `P1220 M1: Exact in-sphere`

Demo: `cargo test -p rumi-predicates` runs both property suites against the exact reference, green. Proves: O1

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| # | Add OQ-11's reference as a `rumi-predicates` dev-dependency and drop `rug` from the workspace | forced (OQ-11's answer; Decision rights: adding a dependency is the user's) | `Cargo.toml`, `crates/rumi-predicates/Cargo.toml` | none (the gate's `cargo deny` licence check and build) |  |
| # | O1 acceptance tests, skipped: proptest generators and the exact `BigRational` 5×5 lifted determinant as the reference | forced (`workflow.md`, TDD: the first item writes them skipped); the reference in the test file because an oracle is never the code under test; considered a `rumi-predicates` reference module, which would ship test arithmetic in the crate | `crates/rumi-predicates/tests/insphere_props.rs` | `insphere_matches_exact`, `insphere_sos_matches_exact_or_perturbation` (ignored) | above |
| # | `insphere(a, b, c, d, e) -> Orientation`: `Positive` when `e` is strictly inside the circumsphere of the positively oriented (rumi convention) tet `abcd`, wrapping `robust::insphere` with its sign mapped as `orient3d` does; `rumi-predicates` README lists it | wrap `robust` because ADR-0007 names it and it is already the crate's one dependency; considered a hand-written adaptive determinant, which duplicates `robust` | `crates/rumi-predicates/src/lib.rs`, `crates/rumi-predicates/README.md` | `lib.rs` unit: inside, outside and cospherical points on the unit tet | 2 |
| # | `insphere_sos(points: [Point3; 5], ids: [usize; 5]) -> Orientation`: the plain sign when non-zero, else the lifting-map perturbation ordered by `ids` (Devillers and Teillaud 2011), whose terms are `orient3d` signs of four of the points; `Zero` only when `abcd` is flat; reference in `07-references.md`; unskip O1 | written from the paper because its degenerate branch needs only `orient3d`, which `robust` has exactly; considered porting geogram's `in_sphere_3d_SOS` (BSD-3-Clause), which brings geogram's own expansion arithmetic and an ADR-0013 header for what is four `orient3d` calls (planner's call, row V) | `crates/rumi-predicates/src/lib.rs`, `agent_docs/knowledge/07-references.md` | `lib.rs` unit: the 8 corners of a cube with each `ids` permutation give a consistent sign; `insphere_props.rs` unskipped | above |
| # | [SPEC] E4-06: `agent_docs/specs/E4-06-tet-mesher.md` from its template: Bowyer–Watson with ghost tets, a remembering walk (Devillers, Pion and Teillaud 2002), `insphere_sos` on cospherical sets, the refusals and their errors, the `VolumeMesh` output (Tet4, one region, the hull as one boundary tag), the debug hook once per call; the user approves it on the issue (ADR-0012) | forced (`CLAUDE.md`, Workflow: a `[SPEC]` item writes the spec first; the user approves it on its issue) | `agent_docs/specs/E4-06-tet-mesher.md`, `agent_docs/knowledge/07-references.md` | none (docs; the site build) |  |

### M2: Walking skeleton: uniform random points GitHub: `P1220 M2: Walking skeleton`

Demo: `cargo test -p rumi-mesh-tet --test acceptance uniform_random_is_delaunay`: 1000 uniform random points
(fixed seeds) tetrahedralized, `rumi-validate` and the Delaunay check green. Proves: O2 (general position)

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| # | Create `rumi-mesh-tet` (added to `members`): `tetrahedralize(&[Point3]) -> Result<VolumeMesh, TetError>` returning `Error::NotImplemented`, its README, and the crate in `README.md`'s layer diagram | forced (ADR-0005's crate name; `CLAUDE.md`: each crate has a README; no fake numbers) | `Cargo.toml` (`members`), `crates/rumi-mesh-tet/Cargo.toml`, `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/README.md`, `README.md` | `lib.rs` unit: four points return `NotImplemented` | M1's spec |
| # | The Delaunay check test helper (every input point a node; hull facets by `orient3d`; each interior facet's two opposite vertices outside the other tet's circumsphere by `insphere`, one call per facet; the all-nodes form for small sets) and the O2 acceptance tests, skipped | forced (`workflow.md`, TDD: the first item writes them skipped); the helper in `tests/common` because row V keeps it out of `rumi-validate` until refinement; considered `rumi-validate` now, which E4-02 owns later | `crates/rumi-mesh-tet/tests/common/mod.rs`, `crates/rumi-mesh-tet/tests/acceptance.rs` | `common` unit: two tets across a non-locally-Delaunay facet fail, the flipped pair passes (closed form); acceptance tests ignored | above |
| # | The tet store with ghost tets (an infinite vertex on each hull facet) and Bowyer–Watson insertion: cavity by `insphere` (a ghost tet by `orient3d` of its facet), re-triangulation of the cavity boundary star-shaped from the new point | ghost tets because the hull stays exact with no removal step; considered a bounding super-tet, whose removal leaves a non-convex boundary on sets near its faces and needs coordinates far outside the input | `crates/rumi-mesh-tet/src/triangulation.rs` | `triangulation.rs` unit: five points in general position give 2 tets or 3 tets by the closed-form configuration | above |
| # | Remembering stochastic walk from the last inserted tet, every step by `orient3d` | the walk because it needs no extra structure and is the spec's; considered a point-location grid, a second index to keep in step | `crates/rumi-mesh-tet/src/locate.rs` | `locate.rs` unit: on a hand-built 5-tet star, each query point is located in the tet that contains it | above |
| # | `tetrahedralize` builds the `VolumeMesh` (live tets as positively oriented Tet4, the ghost facets as the boundary under one tag) and runs the `rumi-validate` debug hook once per call; unskip `uniform_random_is_delaunay` | forced (row V: one region, the hull as its one boundary tag, the hook once per call as `rumi-mesh-surf`'s) | `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/tests/acceptance.rs` | `uniform_random_is_delaunay` unskipped | above |

### M3: Degenerate sets, refusals and evidence GitHub: `P1220 M3: Degenerate sets and evidence`

Demo: `cargo test -p rumi-mesh-tet --test acceptance` all green (grid, sphere, cube with centre, refusals); then
`cargo run --release -p rumi-mesh-tet --example random_points -- 100000 1 <dir>` prints `tets/min`, and the
200- and 10^4-point sets match Gmsh's `tetrahedralize`, both recorded in the Change log. Proves: O2, O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| # | M3's acceptance tests, skipped: the grid, sphere, cube-with-centre and refusal cases | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-mesh-tet/tests/acceptance.rs` | `grid_is_delaunay`, `sphere_is_delaunay`, `cube_with_centre_is_delaunay`, `refusals_are_typed` (ignored) | M2 |
| # | Typed refusals before insertion: `TetError::TooFewPoints`, `Coincident { a, b }` (two points within `COINCIDENT`, found by a hash grid of that cell size), `Coplanar` (every `orient3d` against the first non-collinear triple is `Zero`); `refusals_are_typed` unskipped | refuse up front because Bowyer–Watson has no first tet on such a set and a near-coincident pair makes slivers; considered skipping duplicates silently, which hides a broken input (`CLAUDE.md`: no fake numbers) | `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/tests/acceptance.rs` | `refusals_are_typed` | above |
| # | The cavity test and the ghost tets' test go through `insphere_sos` with the input indices as `ids`, and the walk resolves a `Zero` `orient3d` (a point on a facet or edge) by the same order; unskip the grid, sphere and cube tests | forced (row V: `insphere_sos` on cospherical sets; the spec's degeneracy scheme) | `crates/rumi-mesh-tet/src/triangulation.rs`, `crates/rumi-mesh-tet/src/locate.rs` | `grid_is_delaunay`, `sphere_is_delaunay`, `cube_with_centre_is_delaunay` unskipped | above |
| # | `examples/random_points.rs`: `cargo run --release -p rumi-mesh-tet --example random_points -- 1220 <seed> <out-dir>` writes `points.txt` and `tets.txt` and prints `points 1220 tets <m> seconds <s> tets/min <r>`; the README says how to compare with Gmsh by hand, and records the measured line and the comparison result with its date | an example because the measurement is a release run, not a gated test (row V: no oracle script); considered a `criterion` bench, a new dependency for one number | `crates/rumi-mesh-tet/examples/random_points.rs`, `crates/rumi-mesh-tet/README.md` | none (examples build under `cargo test`; the run is the demo) | above |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| Degeneracies in the walk or the ghost tets that the perturbation does not cover | M3's grid or cube fails the Delaunay check | Kill criterion V / R6: after one CR on the scheme or the point location, escalate (Devillers–Teillaud lower-dimensional tests, keep `rumi-mesh-gmsh`, or continue) |
| Plain random insertion is too slow on 10^5 points | O3's number looks bad | Recorded, not gated; ADR-0005's verdict and any spatial sort are "Volume mesher"'s |
| OQ-11 answered other than `num-rational` | item 1 and O1's oracle change | asked before any code (this draft's escalation) |

## Change log

- 2026-10-27 headless: drafted row V; 3 milestones, 14 items (row: Choose, add or reorder rows).
- 2026-10-27 headless: `insphere_sos` written from Devillers and Teillaud 2011, not ported from geogram (row V names it the planner's call; row: Choose, add or reorder rows).
- 2026-10-27 headless: ghost tets, not a super-tet; a remembering walk; no spatial sort (row: Choose, add or reorder rows).
- 2026-10-27 headless: OQ-11 (the exact reference, a new dev-dependency, R4's oracle) escalated before scoping E2-06, as the row says.
- 2026-10-28 [#1221] (user): rational

[#1178]: https://github.com/ELEOptics/rumi/issues/1178
[#1208]: https://github.com/ELEOptics/rumi/issues/1208
[#1220]: https://github.com/ELEOptics/rumi/issues/1220
[#1221]: https://github.com/ELEOptics/rumi/issues/1221
[#362]: https://github.com/ELEOptics/rumi/issues/362
