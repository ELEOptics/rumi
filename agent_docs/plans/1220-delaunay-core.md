# Plan [#1220]: Delaunay core

Status: done 2026-10-29
Branch: `plan/1220-delaunay-core` PR: [#1237] Depends on: none Roadmap: `agent_docs/roadmap.md`, row V

## Problem

The in-house volume mesher (R6, row "Volume mesher") needs a Delaunay tetrahedralization to recover boundaries
into and refine, and that needs an exact in-sphere test. rumi has neither: `rumi-predicates` exposes only
`orient3d` (`crates/rumi-predicates/src/lib.rs`), and no crate builds tets (only `rumi-mesh-gmsh`, through the
Gmsh subprocess). This row builds the point-set half: `insphere` and its perturbed form `insphere_sos`, tested
against an exact reference (R4), and `rumi-mesh-tet`, the Delaunay tetrahedralization of a finite point set (E4-06).

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `insphere` and `insphere_sos` give the exact sign on adversarial inputs | given proptest generators (uniform random, cospherical, coplanar, collinear, near-degenerate, extreme magnitudes) / when `cargo test -p rumi-predicates` / then every `insphere` sign equals the exact rational determinant's, and every `insphere_sos` sign equals it where that is non-zero and is the documented perturbation's sign (non-zero for a non-flat tet) where it is zero | `reference` `num-rational` `BigRational` (OQ-11, [#1221]: `rational`): the 5×5 lifted determinant of the `f64` inputs, each taken exactly by `BigRational::from_float` | `crates/rumi-predicates/tests/insphere_props.rs::{insphere_matches_exact, insphere_sos_matches_exact_or_perturbation, insphere_sos_matches_exact_sos}` |
| O2 | `rumi-mesh-tet` tetrahedralizes a point set into a `VolumeMesh` that is its Delaunay tetrahedralization, and refuses sets it cannot mesh | given each generator's set (uniform random; a regular grid; points on a sphere; a cube's corners with its centre) / when `rumi_mesh_tet::tetrahedralize` / then the mesh passes `rumi-validate`'s checks (orientation, conformity, watertightness, manifoldness, Euler) and the Delaunay check (every input point a node, every hull facet with no point strictly outside it by `orient3d` (`Zero` allowed: a grid's points lie on its hull), every interior facet locally Delaunay by `insphere`: neither opposite vertex strictly inside the other tet's circumsphere (`Zero` allowed: cospherical sets)); and given two points within `COINCIDENT`, fewer than four points, or a coplanar set / then the matching typed error | `property` the Delaunay lemma (Cheng, Dey and Shewchuk 2012, ch. 4, with the closed forms) with `rumi-validate`'s checkers: a mesh passing all of them is the Delaunay tetrahedralization of its input (the unique one in general position) | `crates/rumi-mesh-tet/tests/acceptance.rs::{uniform_random_is_delaunay, grid_is_delaunay, sphere_is_delaunay, cube_with_centre_is_delaunay, refusals_are_typed}` |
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
- OQ-11 is decided ([#1221], user: `rational`): the exact reference is `num-rational` 0.4 (MIT OR Apache-2.0), a
  dev-dependency of `rumi-predicates` only.
- Sizing: rows of this shape ran about four times their planned items (roadmap, Facts for later rows); 15 items
  are planned, about 40 issues budgeted, and milestones split before the row does.

## Decisions

- Relies on ADR-0005 (`proposed`: in-house tet mesher; its verdict stays with "Volume mesher", O3 is its first
  evidence), ADR-0007 (exact predicates, Simulation of Simplicity named), ADR-0009 (no bare `f64` in public
  signatures), ADR-0012 (spec E4-06 approved on its issue before the mesher's items), ADR-0013 (no port here),
  ADR-0026 (the debug hook).
- M1 is not the walking skeleton: row V orders the predicates (E2-06) before the mesher that consumes them
  (E4-06), so M2 is the skeleton, the first slice through production code to a `VolumeMesh`.
- No new ADR: `insphere_sos` is ADR-0007's named scheme, and the crate is ADR-0005's.
- Core changes (approved with this plan):
  - `Cargo.toml` `[workspace.dependencies]`: add `num-rational = "0.4"` (OQ-11, [#1221]), drop `rug = "1"` (LGPL-3.0+, unused). `num-traits` is not added: the reference compares against
    `BigRational::from_float(0.0)` (`num-rational` does not re-export `Zero`). No `rand`: the example seeds
    `proptest`'s `TestRng::from_seed(RngAlgorithm::ChaCha, ..)`, a dev-dependency.
  - `rumi-predicates`' public API, additive: `insphere` and `insphere_sos`.
  - `agent_docs/specs/E4-06-delaunay-core.md`, new (the name `agent_docs/specs/README.md` gives), the user approves it on its issue.

## Milestones

### M1: Exact in-sphere ✅ done 2026-10-28 GitHub: `P1220 M1: Exact in-sphere`

Demo: `cargo test -p rumi-predicates` runs both property suites against the exact reference, green. Proves: O1

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1222] | Add `num-rational = "0.4"` to `[workspace.dependencies]`, drop `rug` from the workspace, and give `rumi-predicates` its `[dev-dependencies]`: `proptest` and `num-rational` | forced ([#1221], user: `rational`) | `Cargo.toml`, `crates/rumi-predicates/Cargo.toml` | none (the gate's `cargo deny` licence check and build) |  |
| [#1223] | `insphere(a, b, c, d, e) -> Orientation`: `Positive` when `e` is strictly inside the circumsphere of the positively oriented (rumi convention) tet `abcd`, wrapping `robust::insphere` with its sign mapped as `orient3d` does; the doc comment states the precondition (`robust` needs Shewchuk-positive, which is rumi-`Negative`, so the wrapper passes the points in the order that makes `robust`'s precondition hold) and a `debug_assert!(orient3d(a, b, c, d) != Negative)`; `rumi-predicates` README lists it | wrap `robust` because ADR-0007 names it and it is already the crate's one dependency; considered a hand-written adaptive determinant, which duplicates `robust` | `crates/rumi-predicates/src/lib.rs`, `crates/rumi-predicates/README.md` | `lib.rs` unit: inside, outside and cospherical points on the rumi-positive unit tet `(o, x, y, z)` | above |
| [#1224] | O1 acceptance tests, skipped: proptest generators and the exact `BigRational` 5×5 lifted determinant as the reference (signs compared against `BigRational::from_float(0.0)`); the `insphere_sos(points: [Point3; 5], ids: [usize; 5]) -> Orientation` signature lands here with a `todo!("#1225")` body so the ignored tests compile | forced (`workflow.md`, TDD: the first item writes them skipped, and the gate stays green, so the signature they call exists); the reference in the test file because an oracle is never the code under test; considered a `rumi-predicates` reference module, which would ship test arithmetic in the crate | `crates/rumi-predicates/tests/insphere_props.rs`, `crates/rumi-predicates/src/lib.rs` | `insphere_matches_exact`, `insphere_sos_matches_exact_or_perturbation` (ignored) | above |
| [#1225] | `insphere_sos`: the plain sign when non-zero, else the lifting-map perturbation ordered by `ids` (Devillers and Teillaud 2011), whose terms are `orient3d` signs of four of the points; `Zero` only when `abcd` is flat; reference in `07-references.md`; unskip O1 | written from the paper because its degenerate branch needs only `orient3d`, which `robust` has exactly; considered porting geogram's `in_sphere_3d_SOS` (BSD-3-Clause), which brings geogram's own expansion arithmetic and an ADR-0013 header for what is four `orient3d` calls (planner's call, row V) | `crates/rumi-predicates/src/lib.rs`, `agent_docs/knowledge/07-references.md` | `lib.rs` unit: the 8 corners of a cube with each `ids` permutation give a consistent sign; `insphere_props.rs` unskipped | above |
| [#1226] | [SPEC] E4-06: `agent_docs/specs/E4-06-delaunay-core.md` from its template: Bowyer–Watson with ghost tets, a remembering walk (Devillers, Pion and Teillaud 2002), `insphere_sos` on cospherical sets with the input index as its order, the ghost-tet conflict rule (a ghost tet conflicts when `orient3d` of its facet and the point is `Positive`; on `Zero`, iff the finite tet across the facet conflicts by `insphere_sos`), the closed-form Delaunay check, the refusals and their errors, the `VolumeMesh` output (Tet4, one region, the hull as one boundary tag), the debug hook once per call | forced (`CLAUDE.md`, Workflow: a `[SPEC]` item writes the spec first; the user approves it on its issue, ADR-0012) | `agent_docs/specs/E4-06-delaunay-core.md`, `agent_docs/knowledge/07-references.md` | `user` approval on the issue (ADR-0012); the site build |  |
| [#1258] | CR [#1250]: `insphere_sos`'s doc states the perturbation (heights lowered by `eps^rank(id)`), and a new property test checks its sign against an exact `BigRational` SoS reference | a new test beside the existing ones because tests are added, not edited (ADR-0011); considered tightening `insphere_sos_matches_exact_or_perturbation`'s `prop_assert_ne!`, an edit of a committed assertion | `crates/rumi-predicates/src/lib.rs`, `crates/rumi-predicates/tests/insphere_props.rs` | `insphere_props.rs::insphere_sos_matches_exact_sos` | [#1225] |
| [#1259] | CR [#1253]: `Orientation::Zero`'s doc names cospherical for `insphere` | forced (the doc is false) | `crates/rumi-predicates/src/lib.rs` | none (rustdoc `-D warnings`) | [#1258] |
| [#1260] | CR [#1251]: `rumi-predicates` README lists `insphere_sos` and the property suite | forced (the README is false) | `crates/rumi-predicates/README.md` | none (the site build) | [#1225] |
| [#1261] | CR [#1252]: ADR-0007's Verified-by line names `num-rational` ([#1221]), not `rug` | an amendment line because it records the user's [#1221] decision; considered a new ADR, which would supersede nothing | `agent_docs/adr/0007-exact-predicates.md` | none (the site build) | [#1222] |
| [#1255] | Backlog: `insphere_sos` debug-asserts distinct `ids` | a `debug_assert!` because a duplicate id is a caller bug, as `insphere`'s orientation precondition is; considered a `Result`, a public-API change for a programming error | `crates/rumi-predicates/src/lib.rs` | `lib.rs` unit: `#[should_panic]` on equal ids (debug) | [#1259] |
| [#1256] | Backlog: the predicates debug-assert finite inputs | a `debug_assert!` as [#1255]; considered a NaN arm returning an error, a public-API change | `crates/rumi-predicates/src/lib.rs` | `lib.rs` unit: `#[should_panic]` on a NaN coordinate (debug) | [#1255] |
| [#1257] | Backlog: `agent_docs/testing/README.md` and `05-ai-failure-modes.md` stop naming `rug` | forced (the docs name a dropped dependency) | `agent_docs/testing/README.md`, `agent_docs/knowledge/05-ai-failure-modes.md` | none (the site build) | [#1222] |
| [#1262] | Backlog: O1's Test cell names `insphere_props.rs::insphere_sos_matches_exact_sos` | forced (the cell omits the test that checks its own clause) | `agent_docs/plans/1220-delaunay-core.md` | none (the site build) | [#1256] |

### M2: Walking skeleton: uniform random points ✅ done 2026-10-29 GitHub: `P1220 M2: Walking skeleton`

Demo: `cargo test -p rumi-mesh-tet --test acceptance uniform_random_is_delaunay`: 1000 uniform random points
(fixed seeds) tetrahedralized, `rumi-validate` and the Delaunay check green. Proves: O2 (general position)

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1227] | Create `rumi-mesh-tet` (added to `members`; dependencies `rumi-core`, `rumi-mesh`, `rumi-predicates`, `rumi-validate` as `rumi-mesh-surf` has it for the hook; dev-dependency `proptest`): `tetrahedralize(&[Point3]) -> Result<VolumeMesh, TetError>` returning `NotImplemented`, the full `TetError` (`TooFewPoints`, `Coincident { a, b }`, `Coplanar`, `NotImplemented`) so M3's skipped tests compile, and its README | forced (ADR-0005's crate name; `CLAUDE.md`: each crate has a README; no fake numbers); `README.md`'s layer diagram already lists the crate | `Cargo.toml` (`members`), `crates/rumi-mesh-tet/Cargo.toml`, `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/README.md` | `lib.rs` unit: four points return `NotImplemented` | [#1226] |
| [#1228] | The Delaunay check test helper (every input point a node; no point strictly outside a hull facet by `orient3d`; each interior facet's two opposite vertices not strictly inside the other tet's circumsphere by `insphere`, one call per facet; the all-nodes form for small sets) and the O2 acceptance tests, skipped | forced (`workflow.md`, TDD: the first item writes them skipped); the helper in `tests/common` because row V keeps it out of `rumi-validate` until refinement; considered `rumi-validate` now, which E4-02 owns later | `crates/rumi-mesh-tet/tests/common/mod.rs`, `crates/rumi-mesh-tet/tests/acceptance.rs` | `common` unit: two tets across a non-locally-Delaunay facet fail, the flipped pair passes, a cospherical pair passes (closed form); acceptance tests ignored | above |
| [#1229] | The tet store: tets with adjacency, an infinite vertex, and the ghost shell around a first tet | ghost tets because the hull stays exact with no removal step; considered a bounding super-tet, whose removal leaves a non-convex boundary on sets near its faces and needs coordinates far outside the input | `crates/rumi-mesh-tet/src/triangulation.rs`, `crates/rumi-mesh-tet/src/lib.rs` (module declaration, [#1263]) | `triangulation.rs` unit: four points give 1 live and 4 ghost tets, every facet two-sided | above |
| [#1230] | Bowyer–Watson insertion: the cavity by `insphere` (a ghost tet by `orient3d` of its facet), re-triangulation of the cavity boundary star-shaped from the new point, the ghost shell kept closed | cavity re-triangulation because it is the spec's and keeps adjacency local; considered insertion by 1-4 split and flips, which needs a flip queue and the same predicates | `crates/rumi-mesh-tet/src/triangulation.rs` | `triangulation.rs` unit: five points in general position give 2 or 3 tets by the closed-form configuration; a point outside the hull grows it, the ghost shell still closed | above |
| [#1231] | Remembering stochastic walk from the last inserted tet, every step by `orient3d` | the walk because it needs no extra structure and is the spec's; considered a point-location grid, a second index to keep in step | `crates/rumi-mesh-tet/src/locate.rs`, `crates/rumi-mesh-tet/src/lib.rs` (module declaration, [#1263]) | `locate.rs` unit: on a hand-built 5-tet star, each query point is located in the tet that contains it | above |
| [#1232] | `tetrahedralize` builds the `VolumeMesh` (live tets as positively oriented Tet4, the ghost facets as the boundary under one tag) and runs the `rumi-validate` debug hook once per call; unskip `uniform_random_is_delaunay` | build `VolumeMesh` straight from the live tets because the store keeps them rumi-positive and the ghost facets are the hull; considered building a `SurfaceMesh` first and tets beside it, two conversions for one output; the hook once per call as `rumi-mesh-surf`'s (ADR-0026) | `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/tests/acceptance.rs` | `uniform_random_is_delaunay` unskipped | above |
| [#1265] | CR \[#1264\]: `rumi-mesh-tet` README states what `tetrahedralize` does (general-position sets meshed, `TooFewPoints` and `Coplanar` returned, `NotImplemented` no longer) | forced (the README is false) | `crates/rumi-mesh-tet/README.md` | none (the site build) | [#1232] |
| [#1268] | CR [#1266]: `insert` seeds its cavity with the walk from `last`, the first fresh finite tet of the latest insertion, not a scan over every tet | the walk because spec E4-06 step 3 names it and the scan is quadratic (review M2 round 1); considered keeping the scan to M3, which would make O3 measure it | `crates/rumi-mesh-tet/src/triangulation.rs`, `crates/rumi-mesh-tet/src/lib.rs` | `triangulation.rs` unit: after each insertion `last` is a live finite tet with the inserted point as a vertex | [#1265] |
| [#1269] | CR [#1267]: the region is `"delaunay"` and the boundary tag `"hull"`, as spec E4-06 names them | forced (the approved spec names them) | `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/README.md` | `lib.rs` unit: five points give region `"delaunay"` and one boundary tag `"hull"` | [#1268] |
| [#1270] | Backlog: `insert` marks its cavity by a per-tet stamp, not a fresh flag array per call | a stamp because it is never cleared, so each insertion costs its cavity only; considered clearing a reused `Vec<bool>` over the cavity, a second pass for the same result | `crates/rumi-mesh-tet/src/triangulation.rs` | `triangulation.rs` unit: `the_cavity_stamp_removes_exactly_the_conflicting_tets` (each cavity equals a brute-force conflict scan) | [#1269] |
| [#1271] | Backlog: `insert` debug-asserts each new finite tet is `Positive` by `orient3d` (spec step 6) | forced (spec E4-06 step 6) | `crates/rumi-mesh-tet/src/triangulation.rs` | `triangulation.rs` unit: `every_new_finite_tet_is_positive` (the pre-commit hook needs a test with the source change) | [#1270] |
| [#1272] | Backlog: a new test checks the ghost count `2 * hull_vertices - 4` and finite `adj[3]` after the hull grows | a new test because the committed one is not edited (ADR-0011); considered deleting its vacuous loop, an edit of a committed test | `crates/rumi-mesh-tet/src/triangulation.rs` | `triangulation.rs::growing_the_hull_keeps_the_shell_euler` | [#1271] |
| [#1273] | Backlog: one `link(ids, skip)` helper pairs facets for the first tet and for `insert` | one helper because both build the same facet-key map; considered leaving both loops, two copies to keep in step | `crates/rumi-mesh-tet/src/triangulation.rs` | `triangulation.rs::link_leaves_the_skipped_facets_alone` | [#1272] |
| [#1276] | Backlog: a sibling of `growing_the_hull_keeps_the_shell_euler` grows the hull in general position (no `Zero` predicate) and checks the same shell counts | a new test because the committed one is not edited (ADR-0011); considered changing its points, an edit of a committed test | `crates/rumi-mesh-tet/src/triangulation.rs` | `triangulation.rs::growing_the_hull_in_general_position_keeps_the_shell_euler` | [#1273] |
| [#1277] | Backlog: `insert` debug-asserts that the walk's seed conflicts with the new point | a `debug_assert!` because a non-conflicting seed is M3's degenerate input ([#1274]), caught in debug as [#1271]'s assert is; considered a `Result`, an error path for what [#1234] refuses up front | `crates/rumi-mesh-tet/src/triangulation.rs` | `triangulation.rs::a_non_conflicting_walk_seed_panics_in_debug` | [#1276] |
| [#1278] | Backlog: `last` is the last fresh finite tet, as spec E4-06 step 6 says | forced (the approved spec names the last) | `crates/rumi-mesh-tet/src/triangulation.rs` | `triangulation.rs::last_is_the_last_fresh_finite_tet` | [#1277] |
| [#1279] | Backlog: `link_leaves_the_skipped_facets_alone`'s skip-1 comment says why the shared facet pairs (it is opposite slot 0), and a new test checks `tets[1].adj` there | a comment fix and a new test because no committed assertion is edited (ADR-0011); considered removing the repeated assertion, an edit of a committed test | `crates/rumi-mesh-tet/src/triangulation.rs` | `triangulation.rs::skipping_slot_1_still_pairs_both_sides` | [#1278] |
| [#1285] | CR [#1284]: `last`'s doc comment says the last fresh finite tet of the latest insertion, as spec E4-06 step 6 and [#1278] have it | forced (the doc is false since [#1278]) | `crates/rumi-mesh-tet/src/triangulation.rs` | none (comment-only; `last_is_the_last_fresh_finite_tet` checks the behaviour) | [#1279] |

### M3: Degenerate sets, refusals and evidence ✅ done 2026-10-29 GitHub: `P1220 M3: Degenerate sets and evidence`

Demo: `cargo test -p rumi-mesh-tet --test acceptance` all green (grid, sphere, cube with centre, refusals); then
`cargo run --release -p rumi-mesh-tet --example random_points -- 100000 1 <dir>` prints `tets/min`, and the
200- and 10^4-point sets match Gmsh's `tetrahedralize`, both recorded in the Change log. Proves: O2, O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1233] | M3's acceptance tests, skipped: the grid, sphere, cube-with-centre and refusal cases | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-mesh-tet/tests/acceptance.rs` | `grid_is_delaunay`, `sphere_is_delaunay`, `cube_with_centre_is_delaunay`, `refusals_are_typed` (ignored) | [#1232] |
| [#1234] | Typed refusals before insertion: `TetError::TooFewPoints`, `Coincident { a, b }` (two points within `COINCIDENT`, found by a hash grid of that cell size, each point checked against its 27 neighbour cells), `Coplanar` (every `orient3d` against the first non-collinear triple is `Zero`); `refusals_are_typed` unskipped | refuse up front because Bowyer–Watson has no first tet on such a set and a near-coincident pair makes slivers; considered skipping duplicates silently, which hides a broken input (`CLAUDE.md`: no fake numbers); a sort on quantised coordinates instead of the grid misses pairs across a cell boundary just the same, so it saves nothing | `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/tests/acceptance.rs` | `refusals_are_typed` | above |
| [#1289] | CR [#1288]: `tetrahedralize` seeds with the first affinely independent quadruple in input order (`points[0]`, `points[1]`, the first point off their line, the first off that plane) and inserts the rest in input order; the store keeps each vertex's input index, so the `VolumeMesh` lists nodes in input order and [#1235] has the index for `insphere_sos` | the first such quadruple because it is found in one pass with the `orient3d` calls `is_coplanar` already makes; considered reordering `points` in `lib.rs` alone, which renumbers the output nodes and hides the input index [#1235] needs | `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/src/triangulation.rs` | `lib.rs` unit: `the_seed_is_the_first_affinely_independent_quadruple` (cube in loop order, grid prefix) | [#1234] |
| [#1235] | The cavity test goes through `insphere_sos` with the input indices as `ids`; a ghost tet on `Zero` conflicts iff the finite tet across its facet does (the spec's rule); the walk resolves a `Zero` `orient3d` (a point on a facet or edge) by the same order; unskip the grid, sphere and cube tests | the input index as the perturbation order because any fixed total order is valid and the index is free; considered the insertion order, which a later spatial sort would change, and with it the output on cospherical sets | `crates/rumi-mesh-tet/src/triangulation.rs`, `crates/rumi-mesh-tet/src/locate.rs` | `grid_is_delaunay`, `sphere_is_delaunay`, `cube_with_centre_is_delaunay` unskipped | [#1234], [#1289] |
| [#1236] | `examples/random_points.rs` (points from `proptest`'s `TestRng::from_seed(RngAlgorithm::ChaCha, ..)`): `cargo run --release -p rumi-mesh-tet --example random_points -- 1220 <seed> <out-dir>` writes `points.txt` (one `x y z` per line) and `tets.txt` (four 0-based point indices per line) and prints `points 1220 tets <m> seconds <s> tets/min <r>`; the README gives the Gmsh comparison (`gmsh.algorithm.tetrahedralize` on `points.txt` in the pinned venv, both tet lists as sets of sorted quadruples, compared) and records the measured line and the comparison result with its date | an example because the measurement is a release run, not a gated test (row V: no oracle script); considered a `criterion` bench, a new dependency for one number (`cargo bench`'s built-in harness is nightly-only) | `crates/rumi-mesh-tet/examples/random_points.rs`, `crates/rumi-mesh-tet/README.md` | none gated (examples build under `cargo test`); at the M3 demo the orchestrator runs the example at 200, 10^4 and 10^5 points and the README's Gmsh comparison, and records both in this plan's Change log | above |
| [#1287] | CR [#1286]: `rumi-mesh-tet` README states [#1234]'s refusals (`TooFewPoints`, `Coincident` by the hash grid, `Coplanar` over the whole set) | forced (the README is false) | `crates/rumi-mesh-tet/README.md` | none (the site build) | [#1234] |
| [#1292] | CR [#1291]: `rumi-mesh-tet` README's Status says degenerate sets (cospherical, a point on a facet or edge) are meshed, ties broken by `insphere_sos` ordered by input index | forced (the README is false) | `crates/rumi-mesh-tet/README.md` | none (the site build) | [#1235] |
| [#1296] | CR [#1293]: `tetrahedralize`'s rustdoc says degenerate sets (cospherical points, a point on a facet or edge) are meshed, ties broken by `insphere_sos` ordered by input index | forced (the rustdoc is false since [#1235]) | `crates/rumi-mesh-tet/src/lib.rs` | none (comment-only; rustdoc `-D warnings` in the gate) | [#1235] |
| [#1295] | Backlog from review M3: the README's Gmsh comparison snippet reads the out-dir from `sys.argv[1]` and the prose gives `python3 -I compare.py <out-dir>`; the equal-sets criterion stays [#1290]'s | forced (the snippet does not run) | `crates/rumi-mesh-tet/README.md` | none (the site build) | none |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| Degeneracies in the walk or the ghost tets that the perturbation does not cover | M3's grid or cube fails the Delaunay check | Kill criterion V / R6: after one CR on the scheme or the point location, escalate (Devillers–Teillaud lower-dimensional tests, keep `rumi-mesh-gmsh`, or continue) |
| Plain random insertion is too slow on 10^5 points | O3's number looks bad | Recorded, not gated; ADR-0005's verdict and any spatial sort are "Volume mesher"'s |

## Change log

- 2026-10-27 headless: drafted row V; 3 milestones, 14 items (row: Choose, add or reorder rows).
- 2026-10-27 headless: `insphere_sos` written from Devillers and Teillaud 2011, not ported from geogram (row V names it the planner's call; row: Choose, add or reorder rows).
- 2026-10-27 headless: ghost tets, not a super-tet; a remembering walk; no spatial sort (row: Choose, add or reorder rows).
- 2026-10-27 headless: OQ-11 (the exact reference, a new dev-dependency, R4's oracle) escalated before scoping E2-06, as the row says.
- 2026-10-28 [#1221] (user): rational
- 2026-10-28 headless: plan critic (Fable 5.1) applied: M1 reordered so the skipped O1 tests compile (`insphere` first, `insphere_sos`'s signature with the tests), the full `TetError` in M2's first item; the Delaunay check and O2 allow `Zero` (on the hull, cospherical); the ghost-tet `Zero` rule in the spec and M3; `insphere`'s orientation precondition; the dev-dependencies listed, no `num-traits` or `rand`; the tet store split from insertion (15 items); filler Approach cells given alternatives; the spec named `E4-06-delaunay-core.md`; O3's Gmsh comparison owned by the M3 demo (row: Choose, add or reorder rows).
- 2026-10-28 headless: approved, no contested Approach cells (row: Choose, add or reorder rows).
- 2026-10-28 [#1245] (user): approve
- 2026-10-28 headless: review M1 round 1: 4 blocking, filed as CRs [#1250]–[#1253] and accepted (they keep every invariant; [#1252] amends ADR-0007's Verified-by line only to record the user's [#1221] answer, superseding nothing), fixed by [#1258]–[#1261] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: backlog [#1255] into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: backlog [#1256] into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: backlog [#1257] into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: backlog [#1254] (flat check off `insphere_sos`'s hot path) stays a plain issue: it changes [#1225]'s approved contract (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: dropped a stray `#` cell from [#1236]'s row, which made it one cell wider than its header (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: review M1 round 2: 0 blocking, carried [#1250]–[#1253] fixed; backlog [#1262] into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: review M1 round 3: 0 blocking, nothing pulled in.
- 2026-10-28 headless: M1 accepted: O1's oracle is the machine `reference` `num-rational` `BigRational`, and M1 exercised no `proposed` ADR (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-28 headless: CR [#1263] accepted: [#1229] and [#1231] add `crates/rumi-mesh-tet/src/lib.rs` to Files for their module declarations (a new module compiles only once `lib.rs` declares it); not Core and keeps every invariant, so the items are re-scoped instead of getting a separate item that could not land alone (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: stale doc from [#1232]'s worker filed as CR [#1264] and accepted (not Core, keeps every invariant), fixed by [#1265] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: review M2 round 1: 2 blocking, filed as CRs [#1266] (the walk never called) and [#1267] (tags off spec) and accepted (not Core, keep every invariant: the code is brought to the approved spec), fixed by [#1268] and [#1269] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: backlog [#1270], [#1271], [#1272], [#1273] into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: backlog [#1274] (degenerate sets panic or mesh wrongly) stays a plain issue: M3's [#1234] and [#1235] own those cases (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: [#1270] gets a new unit test (the commit hook refuses a source change with none; adding a test keeps ADR-0011), Test cell updated (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-28 headless: [#1273] gets a new unit test (the commit hook refuses a source change with none; adding a test keeps ADR-0011), Test cell updated (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: review M2 round 2: 0 blocking, carried [#1263], [#1264], [#1266], [#1267] fixed; backlog [#1276], [#1277], [#1278], [#1279] into M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: backlog [#1280] (stamp by point id, drop `insertions`) stays a plain issue: it removes a field a committed assertion reads (ADR-0011) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: review M2 round 3: 1 blocking, filed as CR [#1284] (`last`'s doc says first after [#1278]) and accepted: a doc fix within M2, item [#1285]; carried [#1263], [#1264], [#1266], [#1267] resolved (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: review M2 round 4: 0 blocking, nothing pulled in; carried [#1263], [#1264], [#1266], [#1267], [#1284] resolved (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: M2 accepted: O2's oracle is a machine `property` (the Delaunay lemma with `rumi-validate`'s checkers); `uniform_random_is_delaunay` green (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-29 headless: stale doc from [#1234]'s worker filed as CR [#1286] and accepted (not Core, keeps every invariant), fixed by [#1287] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: CR [#1288] accepted: `tetrahedralize` seeded with the first four input points, so the grid (collinear prefix) and the cube with centre (a face first) return `Coplanar` ([#1274]'s case); the seed choice is [#1289], before [#1235]. Not Core, keeps every invariant; a CR on the seed tet, not on the perturbation scheme or the point location, so kill criterion V does not trip (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: stale doc from [#1235]'s worker filed as CR [#1291] and accepted (not Core, keeps every invariant), fixed by [#1292] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: review M3 round 1: 1 blocking, filed as CR [#1293] (`tetrahedralize`'s rustdoc stale after [#1235]) and accepted (not Core, keeps every invariant), fixed by [#1296] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: backlog [#1295] into M3 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: backlog [#1294] (the spec's debug assert of finite, below-1e9 mm coordinates) stays a plain issue: the bound would be a new constant in `rumi-core::tolerance`, which is Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: review M3 round 2: 0 blocking, nothing pulled in; carried [#1286], [#1288], [#1291], [#1293] resolved; its one backlog finding is [#1290], already filed, which stays a plain issue: its criterion is O3's oracle, the user's (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: M3 demo run (release build, on MacMini2): `random_points` 200 1: 1131 tets; 10^4 1: 66410 tets; 10^5 1: 672699 tets in 0.746 s, 54084570 tets/min. Gmsh 4.15.2 `tetrahedralize` on the same points: 1048 tets (200) and 65357 (10^4), no Steiner points, Gmsh's set a strict subset of rumi's in both (rumi has 83 and 1053 extra tets); O3's "equal sets" fails as [#1290] found, so M3's acceptance goes to the user as a demo request (row: milestone acceptance within the plan).
- 2026-10-29 [#1297] (user): go
- 2026-10-29 headless: caught up with `main` (`catchup.sh`: clean); full `scripts/check.sh` green on the merge.
- 2026-10-29 headless: `CLAUDE.md` commands re-verified on MacMini2: `scripts/setup.sh` (all ok once `.env` was set to mode 600), the Gmsh `PATH`, `scripts/check.sh` green, `rumi tools` lists `mesh`, `inspect`, `thermal_steady`, `structural_static`, the three `rumi-mcp-*` binaries, `tools/oracle-onshape/mass.py` and `docs/agent-guide.md` present.
- 2026-10-29 headless: plan done; roadmap row V marked done.
- 2026-10-29 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#1178]: https://github.com/ELEOptics/rumi/issues/1178
[#1208]: https://github.com/ELEOptics/rumi/issues/1208
[#1220]: https://github.com/ELEOptics/rumi/issues/1220
[#1221]: https://github.com/ELEOptics/rumi/issues/1221
[#1222]: https://github.com/ELEOptics/rumi/issues/1222
[#1223]: https://github.com/ELEOptics/rumi/issues/1223
[#1224]: https://github.com/ELEOptics/rumi/issues/1224
[#1225]: https://github.com/ELEOptics/rumi/issues/1225
[#1226]: https://github.com/ELEOptics/rumi/issues/1226
[#1227]: https://github.com/ELEOptics/rumi/issues/1227
[#1228]: https://github.com/ELEOptics/rumi/issues/1228
[#1229]: https://github.com/ELEOptics/rumi/issues/1229
[#1230]: https://github.com/ELEOptics/rumi/issues/1230
[#1231]: https://github.com/ELEOptics/rumi/issues/1231
[#1232]: https://github.com/ELEOptics/rumi/issues/1232
[#1233]: https://github.com/ELEOptics/rumi/issues/1233
[#1234]: https://github.com/ELEOptics/rumi/issues/1234
[#1235]: https://github.com/ELEOptics/rumi/issues/1235
[#1236]: https://github.com/ELEOptics/rumi/issues/1236
[#1245]: https://github.com/ELEOptics/rumi/issues/1245
[#1250]: https://github.com/ELEOptics/rumi/issues/1250
[#1251]: https://github.com/ELEOptics/rumi/issues/1251
[#1252]: https://github.com/ELEOptics/rumi/issues/1252
[#1253]: https://github.com/ELEOptics/rumi/issues/1253
[#1254]: https://github.com/ELEOptics/rumi/issues/1254
[#1255]: https://github.com/ELEOptics/rumi/issues/1255
[#1256]: https://github.com/ELEOptics/rumi/issues/1256
[#1257]: https://github.com/ELEOptics/rumi/issues/1257
[#1258]: https://github.com/ELEOptics/rumi/issues/1258
[#1259]: https://github.com/ELEOptics/rumi/issues/1259
[#1260]: https://github.com/ELEOptics/rumi/issues/1260
[#1261]: https://github.com/ELEOptics/rumi/issues/1261
[#1262]: https://github.com/ELEOptics/rumi/issues/1262
[#1263]: https://github.com/ELEOptics/rumi/issues/1263
[#1264]: https://github.com/ELEOptics/rumi/issues/1264
[#1265]: https://github.com/ELEOptics/rumi/issues/1265
[#1266]: https://github.com/ELEOptics/rumi/issues/1266
[#1267]: https://github.com/ELEOptics/rumi/issues/1267
[#1268]: https://github.com/ELEOptics/rumi/issues/1268
[#1269]: https://github.com/ELEOptics/rumi/issues/1269
[#1270]: https://github.com/ELEOptics/rumi/issues/1270
[#1271]: https://github.com/ELEOptics/rumi/issues/1271
[#1272]: https://github.com/ELEOptics/rumi/issues/1272
[#1273]: https://github.com/ELEOptics/rumi/issues/1273
[#1274]: https://github.com/ELEOptics/rumi/issues/1274
[#1276]: https://github.com/ELEOptics/rumi/issues/1276
[#1277]: https://github.com/ELEOptics/rumi/issues/1277
[#1278]: https://github.com/ELEOptics/rumi/issues/1278
[#1279]: https://github.com/ELEOptics/rumi/issues/1279
[#1280]: https://github.com/ELEOptics/rumi/issues/1280
[#1284]: https://github.com/ELEOptics/rumi/issues/1284
[#1285]: https://github.com/ELEOptics/rumi/issues/1285
[#362]: https://github.com/ELEOptics/rumi/issues/362
[#1287]: https://github.com/ELEOptics/rumi/issues/1287
[#1286]: https://github.com/ELEOptics/rumi/issues/1286
[#1288]: https://github.com/ELEOptics/rumi/issues/1288
[#1289]: https://github.com/ELEOptics/rumi/issues/1289
[#1291]: https://github.com/ELEOptics/rumi/issues/1291
[#1292]: https://github.com/ELEOptics/rumi/issues/1292
[#1294]: https://github.com/ELEOptics/rumi/issues/1294
[#1295]: https://github.com/ELEOptics/rumi/issues/1295
[#1296]: https://github.com/ELEOptics/rumi/issues/1296
[#1290]: https://github.com/ELEOptics/rumi/issues/1290
[#1293]: https://github.com/ELEOptics/rumi/issues/1293
[#1297]: https://github.com/ELEOptics/rumi/issues/1297
[#1237]: https://github.com/ELEOptics/rumi/pull/1237
