# Plan [#1772]: Delaunay refinement

Status: done 2026-11-20
Branch: `plan/1772-delaunay-refinement` PR: pending Depends on: plan [#1310] (done) Roadmap: `agent_docs/roadmap.md`, row AB

## Problem

`rumi_mesh_tet::recover` (row W, plan [#1310]) gives a conforming Tet4 mesh of each fixture solid, but its tets are raw:
on the triplet lenses 88 to 92% of them are above a radius-edge ratio of 2 (Baseline, below). Row AB refines that mesh by
Delaunay refinement (spec E4-08: Shewchuk 1998; Cheng, Dey and Shewchuk 2012 ch. 8), so "Volume mesher" (E4-09 slivers,
E4-10 to E4-12) has quality meshes to work on toward R6. The row froze the boundary; the Baseline shows that a frozen
boundary keeps most boundary tets of the bar, both barrels and the Image Plane above any bound, and the user chose `split`
([#1774]): encroached boundary subsegments and subfacets are split, each new boundary node reported with its tag.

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

Post-merge note (2026-11-19, MacMini2, release build): the table above was measured at head 3a13486. Main's plan #2171
(AG) moved the Cooke rows after it. On the catch-up merge of `origin/main` (merge 6d41af0), `recover` gives nodes 804
(Lens 1), 598 (Lens 3), 256 (Image Plane), 385 (Lens 2), 2030 (Barrel), and Cooke Lens 1 has 12 non-LD faces (was 9).
Values from #2305's measurement (ADR-0046). The 2026-11-06 rows stay as the record of what the plan was scoped on;
the other columns of the Cooke rows were not re-measured.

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
   (finding 12): radius-edge refinement grades from them, so the cap (the larger of 4 times Gmsh's count and 2 times the input's, [#1801]) is where the lenses are tested.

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

The user's `split` on \[#1774\]: the boundary is not frozen. `refine` splits encroached boundary subsegments and subfacets
(Shewchuk 1998; Cheng, Dey and Shewchuk 2012 ch. 8), so a boundary triangle above the bound is split, not excepted, and
each new boundary node is reported with its tag, as `recover`'s Steiner points are (ADR-0038).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | Spec E4-08 approved | given `agent_docs/specs/E4-08-delaunay-refinement.md` / when the user reads it on its issue / then the user approves it (ADR-0012) | `user` approval on the spec's issue | the spec issue's approval comment |
| O2 | The bar refines | given `recover`'s output of `bar.step` (as plan [#1310]'s O2 reads it) / when `rumi_mesh_tet::refine` with the spec's default bound, a maximum edge length of 10 mm and a node cap of 4 times Gmsh's node count on the bar at mesh size 10 mm (the spec's Facts) / then it returns `Ok` under the cap; the mesh passes `Check::ALL` and `Check::ConstrainedDelaunay` (E4-02: every face of two tets that is not a boundary face is locally Delaunay); its boundary refines the input's: per tag the area equals the input's, every boundary node is an input node or a reported Steiner point, each Steiner point is a node of a boundary triangle of its tag and lies on an input triangle of that tag (within `COINCIDENT`); no tet is above the bound and no edge longer than 10 mm; the input-derived exception is empty | `property` Cheng, Dey and Shewchuk 2012 ch. 8 (radius-edge bound above 2, encroachment) with `rumi-validate`'s checkers; `closed-form` the bar's angles are all 90°, so its exception is empty; `fixture` spec E4-08's Facts (Gmsh 4.15.2 node count, the cap only) | `crates/rumi-mesh-tet/tests/refinement.rs::bar_refines` |
| O3 | The triplet and the Cooke refine | as O2 on each `triplet.step` solid and each Cooke solid (every `opt:` tag renamed as plan [#1310]'s O3), at a maximum edge length of 1 mm and a cap of the larger of 4 times Gmsh's node count on that solid alone at mesh size 1 mm and 2 times `recover`'s node count (the user's `cap2x` on [#1801]) (the spec's Facts: each solid meshed by itself, since `mesh_step`'s Cooke heal sidecar drops Lens 2 and the Image Plane and cuts the Barrel); no tet above the bound outside the input-derived exception (the spec's rule, computed from the input alone); the exception's share and the Steiner points per tag are printed | `property` as O2; `fixture` spec E4-08's Facts (Gmsh 4.15.2 node counts, the cap only, R6's `reference`) | `refinement.rs::fixture_solids_refine` |

## Non-goals

- Sliver removal, min dihedral above 15°, E4-10 to E4-12 and ADR-0005's verdict: row "Volume mesher" (3D Delaunay bounds
  radius-edge, never dihedral, `04-meshing.md`).
- Cross-solid conformity at bonded interfaces: two solids refined one at a time split a shared face differently. Each
  point is reported with its tag, so "Volume mesher" can mirror them; ADR-0038 already records that recovery does not.
- Projecting boundary Steiner points onto the B-rep: a point stays on its input triangle (no B-rep in the API), as
  ADR-0038's are; E4-10's.
- A new `rumi-core::tolerance` constant (`tolerance.rs` is on plan [#1752], [#1766]), a new `rumi-predicates` function
  (Constraints) and a new ADR number (Decisions).
- A graded sizing field: radius-edge refinement grades from the boundary by itself (the row, finding 1).
- A live Gmsh call in the test: the cap is recorded once in the spec's Facts (no `rumi-mesh-gmsh` dev-dependency, no
  `Cargo.lock` change).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#1722] | related | `refine` floods the store `recover` keeps (`constrained.rs`), with walls; `cavity.rs`, the recovery cavity of [#1722], is not edited |
| [#1280] | related | `refine` adds a walled insertion beside `insert`, not a rewrite of it, so no committed assertion changes |
| [#1294] | related | `tolerance.rs` is on plan [#1752] ([#1766]) |
| [#1719], [#1720], [#1721], [#1723], [#1340], [#1341] | related | `recover.rs` gains only a kept field (no behaviour, no edit to the blocks [#1341] names, nor to placement, planarize or cost); `patch.rs` and `segment.rs` are read, not edited (review 2026-11-06 finding 2) |
| [#1752] | related | plan AA on MacMini1; no shared file |

## Constraints and assumptions

- Input `&Recovered`; output `Refined { mesh, steiner, exception }`, `steiner: Vec<Steiner>` (`recover`'s type, in
  insertion order), the mesh's tags kept. No B-rep in the API. A point on a subsegment between two tags is reported
  once, under the rule the spec states; O2's check accepts any tag of the boundary triangles it is a node of.
- The store: `recover` keeps its pre-carve `Triangulation` (ghost shell and exterior tets intact, Shewchuk's setting) and
  its working-surface triangles in a crate-private field of `Recovered`, so `refine` reuses `locate`, `insphere_sos`,
  `flip23` and `flip32` and carves at the end. `Recovered`'s public fields are unchanged.
- A subfacet is a boundary triangle inside its `RecoveredPatch` (ADR-0040); a subsegment an edge of a patch outline. A
  point put on a subfacet is on that wall by construction (the subfacet split is the one chosen, not a predicate's
  answer): both sides are flooded. An `f64` circumcentre is not exactly in a tilted patch's plane, so in-plane Delaunay
  decisions use `insphere` with a tet apex off the plane (exact: that sphere meets the plane in the circumcircle), never
  a new `incircle`.
- Every topological decision through `rumi-predicates`. ADR-0007 reads "All kernel and mesher decisions call these";
  encroachment (inside a subsegment's diametral ball or a subfacet's equatorial ball, whose centres are constructed, so
  no `insphere` on input points decides it exactly) only chooses which point goes in, and is computed in `f64`, as
  `segment.rs::split_point`'s diametric-ball test already is (W, reviewed). The spec records this as its decision (O1:
  the user approves it): a misjudged encroachment costs a point or a split, never validity (the flood decides by
  `insphere_sos` and checks each cavity facet by `orient3d`), and the cap bounds any ping-pong.
- The radius-edge bound is a dimensionless crate newtype with a crate default (above 2, the spec's value); the maximum
  edge length `Option<Length>` and the node cap caller arguments with no default (ADR-0009).
- `refine` runs the `rumi-validate` debug hook once per call, as `tetrahedralize` does, and returns
  `TetError::NotDelaunay` when its input fails the constrained check after the restoring step (before M2 lands, with no
  restoring step, on the four Cooke solids of Baseline point 2), never a mesh from a non-Delaunay cavity.

## Decisions

- ADR-0007, ADR-0009, ADR-0011, ADR-0012, ADR-0021 (`Check::ALL` stays the six mesh checks), ADR-0038, ADR-0040.
- No new ADR number (plan [#1752] holds ADR-0041). ADR-0038 gains an amendment, as its 2026-11-01 one: `refine` splits
  protected subfacets and subsegments by Shewchuk's rule, each reported with its tag, recording the user's `split` on
  [#1774] (whose Options row named ADR-0038's last-resort rule).
- Core changes, approved with this plan: the ADR-0038 amendment (`agent_docs/adr/`). Everything else is additive: a
  `Check` variant of a `#[non_exhaustive]` enum (its in-crate `Display` match gains an arm; not in `Check::ALL`, so
  ADR-0021's pinned tests are untouched), `TetError` variants (`#[non_exhaustive]`), and `refine`; phos-core consumes
  neither crate.

## Milestones

### M1: The bar refines ✅ done 2026-11-10 GitHub: `P1772 M1: The bar refines`

Demo: `cargo test --release -p rumi-mesh-tet --test refinement bar_refines -- --nocapture` prints
`bar: nodes 8 -> <n> (cap <c>), tets above <b> 6 -> 0, steiner <tag>: <k> ..., max edge <l> mm` and writes
`target/refine/bar.vtk`, rendered by `tools/render/render.py`. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1779] | Spec E4-08 \[SPEC\]: refinement on `Recovered` with boundary splits: the bound's value (above 2) and its termination argument; the queue (encroached subsegments, then subfacets, then tets; a rejected circumcentre splits what it encroaches); subsegment splits by Shewchuk's midpoint and concentric shells about an acute vertex at the spec's angle (90°, not `acute_vertices`' 60°); subfacet split at the circumcentre on its wall (outside its patch or encroaching a subsegment: split that); the store and the walled flood (Constraints); the restoring step and its failure (`NotDelaunay`); the input-derived exception at the same angles; the Steiner tag rule; the `Refined` API and errors; the f64 encroachment decision; the gate-time budget. Facts, by scratch tests: the exception's share per solid, and Gmsh 4.15.2's node count on each solid alone (bar at 10 mm, the others at 1 mm). It also writes the ADR-0038 amendment and adds Shewchuk 1998 to `07-references.md`. The user approves it on its issue | forced (ADR-0012: a `[SPEC]` item writes its spec first, from `agent_docs/specs/TEMPLATE.md`); the cap recorded in Facts because `mesh_step` meshes the Cooke healed (two solids dropped, the Barrel cut) and the exception measured before the spec fixes it so the user approves on the numbers; considered computing the cap live in the test, which has no count for Lens 2 and the Image Plane | `agent_docs/specs/E4-08-delaunay-refinement.md`, `agent_docs/adr/0038-steiner-points-on-protected-tags.md`, `agent_docs/knowledge/07-references.md` | none (spec); its Facts hold the measurements and their commands |  |
| [#1780] | O2 acceptance test, skipped, with the boundary-refines helper (per tag area, nodes are input or Steiner, each Steiner point on an input triangle of its tag and a node of a triangle of its tag) | forced (`workflow.md`, TDD: the first item writes them skipped); a new helper beside `replay_patches` because that one matches Steiner points to segments only and `refine` also puts them inside patches; considered extending `replay_patches`, which plan [#1310]'s O3 reads (ADR-0011) | `crates/rumi-mesh-tet/tests/refinement.rs`, `crates/rumi-mesh-tet/tests/surface/mod.rs` | `bar_refines` (ignored); helper tests: the bar's recovered boundary passes with no Steiner point; a hand-split square passes, and fails with one point moved off its plane | [#1779] |
| [#1781] | Constrained Delaunay check (E4-02): `Check::ConstrainedDelaunay` and `constrained_delaunay(&VolumeMesh) -> Report`, beside `Check::ALL`: every face of two tets that is not a boundary face is locally Delaunay (`insphere`), from V's `locally_delaunay`; `rumi-validate`'s README lists it | a `Check` variant beside `Check::ALL` because it reports through `Report` and `Violation` as the other checks do, and ADR-0021 keeps `Check::ALL` to the invariants of every `VolumeMesh` (Gmsh's meshes need not be Delaunay); considered a free function returning `Result<(), String>` like V's helper, which `refine`'s debug hook could not report | `crates/rumi-validate/src/delaunay.rs`, `crates/rumi-validate/src/lib.rs`, `crates/rumi-validate/README.md` | `crates/rumi-validate/tests/delaunay.rs`: V's bipyramid (the non-locally-Delaunay pair fails, the flipped triple passes), and the pair passes when the shared face is a boundary face | [#1779] |
| [#1782] | Keep the store: `recover` keeps its pre-carve `Triangulation` and working-surface triangles in a crate-private field of `Recovered`; `carve` of the kept store gives `mesh`'s tets | forced (the store, Constraints: `locate` and the flips need the closed triangulation with ghosts, which the carved `VolumeMesh` is not); considered a new store built from `Recovered.mesh` with walls, which needs its own walk and flips because `locate` and `flip.rs` assume a closed convex shell | `crates/rumi-mesh-tet/src/recover.rs` | inline: on the bar, the kept store carved again equals `r.mesh.tets` | [#1779] |
| [#1783] | Walled insertion: `insert_walled(p, from)` on the store: the walk from tet `from` toward `p` stops at a wall (that subfacet is encroached), the cavity floods by `insphere_sos` without crossing a wall, each cavity facet is checked visible from `p` by `orient3d`; it returns the encroached subsegments and subfacets (f64 balls) instead of inserting when any is | a walled flood beside `Triangulation::insert` because `insert` floods through every face and its committed tests pin it ([#1280]); considered a wall flag in `insert_at`, which edits its hot path for every caller | `crates/rumi-mesh-tet/src/constrained.rs`, `crates/rumi-mesh-tet/src/lib.rs` | inline: an interior point of the bar goes in and the carved mesh passes `Check::ALL`; a point inside a subfacet's equatorial ball is refused with that subfacet; a point past a wall leaves the exterior untouched | [#1782] |
| [#1784] | Boundary splits: a subsegment split (Shewchuk's midpoint, concentric shells about an acute vertex) and a subfacet split (circumcentre on its wall; its patch kept Delaunay in its plane by flips decided by `insphere` with an off-plane apex), each through the walled insertion, each reported as a `Steiner` | Shewchuk's split points because his termination argument needs them; considered reusing `split_point`, which is Si's recovery rule (a node in the ball, else the midpoint) with no shells, and degenerates to midpoints when the encroacher is a rejected circumcentre | `crates/rumi-mesh-tet/src/subdivide.rs`, `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/src/constrained.rs` | inline: one of the bar's 10 x 100 mm triangles split at its circumcentre gives triangles of its tag whose areas sum to it; a subsegment split is a node of both its patches; a shell split near a 45° vertex lands at a power-of-two distance | [#1783] |
| [#1785] | `refine` driver and unskip O2: `refine(&Recovered, RadiusEdge, Option<Length>, max_nodes) -> Result<Refined, TetError>` with `DEFAULT_RADIUS_EDGE`; the queue; `TetError::NodeCap` past the cap and `NotDelaunay` on a non-Delaunay input; the carve at the end; the debug hook; O2's test prints the demo line and writes `target/refine/bar.vtk`; the crate README gains `refine` | forced (spec E4-08's queue and API); one driver because the spec's order is the termination argument; the unskip in this item because nothing else lands after it in M1; considered tets first and encroachment repaired after, which the termination proof does not cover | `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/tests/refinement.rs`, `crates/rumi-mesh-tet/README.md` | `bar_refines`; inline: a regular tet needs no point; V's bipyramid pair in a box returns `NotDelaunay` | [#1784], [#1781], [#1780] |
| [#1822] | Swallowed walls: the on-wall cavity opens or refuses every wall it contains (CR [#1821]) | forced (review M1 finding 1: the flood crosses unopened walls on a non-convex solid); `unseen` because `Complex::insert` already opens or refuses those; considered stopping the flood at every wall not being split, which refuses the reflex-edge split the L prism needs | `crates/rumi-mesh-tet/src/constrained.rs`, `crates/rumi-mesh-tet/tests/refinement.rs` | `l_prism_refines` in `tests/refinement.rs` (red today: `InvalidSurface`) |  |
| [#1824] | On-wall split by construction: the cavity is seeded with every tet around the split element (CR [#1823]); a subfacet right at a corner (the exception's `PLANAR_SNAP` test) is split at its hypotenuse's midpoint as an edge split, both walls opened by construction (CR [#1835]); on an exactly representable hexagonal prism, the sin/cos one in [#1851] (CR [#1847]); a centroid-to-circumcentre ray leaving the patch at an outline node drops the facet (CR [#1861]); a ray crossing a subsegment that is not an edge of the subfacet splits the subfacet's longest edge as an edge split, and `Complex::insert` refuses a non-star-shaped open set with `Refused::Blocked` (CR [#1869]); the depth-0 `Blocked` arm splits only encroached walls and `insert_on_walls` refuses a non-manifold fan, the prism test ignored for [#1878] (CR [#1872]) | forced (review M1 finding 2; spec E4-08 step 5: on the wall by construction, not by a predicate's answer; CR [#1835], the user on [#1836]: a right subfacet's circumcentre is on a second wall, which no `f64` point hits); seeding by the split element because its tets are known exactly; the edge split reuses `PLANAR_SNAP` and step 4's seeding, adding no tolerance or predicate; considered snapping the point onto the line, which `f64` cannot do for a non-axis-aligned segment, and refusing a non-star-shaped open set with `Refused::Blocked`, which leaves the hex prism failing [#1826]'s final check; a node crossing dropped (CR [#1861], the user on [#1862]) because halving a subsegment that ends at the node never moves the crossing; considered Shewchuk's diametral-ball rule, the reject option on [#1862]; a non-edge crossing split at the subfacet's longest edge (CR [#1869], the user on [#1870]) because halving a subsegment the subfacet does not touch never changes it, reusing CR [#1835]'s edge split; the non-star-shaped refusal moved in from [#1826] because the prism reaches it first; considered Shewchuk's diametral-ball rule and moving `hex_prism_refines` to [#1851], the reject options on [#1870]; encroached-only `Blocked` splits and the prism test in M2 (CR [#1872], the user on [#1873]) because its last defect, non-Delaunay faces near off-plane circumcentres, needs [#1787]'s restoring step; considered pulling [#1787] into M1 and dropping the `unseen_open` fallback, the reject options on [#1873] | `agent_docs/specs/E4-08-delaunay-refinement.md`, `crates/rumi-mesh-tet/src/constrained.rs`, `crates/rumi-mesh-tet/src/subdivide.rs`, `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/tests/refinement.rs` | `hex_prism_refines` in `tests/refinement.rs`, on the exact prism, ignored for [#1878]; inline in `refine.rs`: a depth-0 blocked split with a wall the point does not encroach splits only the encroached ones; inline in `constrained.rs`: a non-manifold fan is refused with `Refused::Blocked`; inline in `subdivide.rs`: a right subfacet of the exact hexagon's side face splits at its hypotenuse's midpoint, a node of both subfacets on that edge; inline in `refine.rs`: a ray through an outline node gives `None`; inline in `refine.rs`: a sliver subfacet whose ray crosses a subsegment not its edge splits its longest edge; inline in `constrained.rs`: a non-star-shaped open set is refused with `Refused::Blocked` | [#1822] |
| [#1826] | Subfacet split at a circumcentre elsewhere in its patch; no Ok with a bad tet left (CR [#1825]); `split_facet`'s depth-1 `Blocked` branch splits only the walls `p` encroaches (CR [#1847]) | forced (review M1 finding 3; spec E4-08 step 5 diverts only a circumcentre outside the patch or encroaching a subsegment); a final check because the queue's correctness is the termination argument and must not fail silently; considered re-queuing the tet, which loops when the split is never made | `crates/rumi-mesh-tet/src/subdivide.rs`, `crates/rumi-mesh-tet/src/refine.rs` | inline in `subdivide.rs`: the hex prism's bottom fan triangle [0,1,2], circumcentre (0,0) on diagonal 0-3, splits and is no longer a wall; inline in `refine.rs`: the final check refuses a result with a bad interior tet; a blocked depth-1 split past two walls, encroaching one, splits only that one | [#1824] |
| [#1828] | One circumcircle: refine and the walled insertion call subdivide's (CR [#1827]) | forced (review M1 finding 4: three copies with no reason); in `subdivide.rs` because the subfacet split owns it; considered `rumi-core`, which is Core | `crates/rumi-mesh-tet/src/subdivide.rs`, `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/src/constrained.rs`, `crates/rumi-mesh-tet/src/recover.rs` | inline in `subdivide.rs`: the circumcircle of a right triangle is its hypotenuse's midpoint and half its length; every existing test passes unchanged | [#1826] |
| [#1831] | refine's debug hook runs Check::ALL only, not constrained_delaunay (review backlog) | forced (spec E4-08's Checkers run; [#1781]'s Approach cell); in the debug block because the release build skips it as the other checks do; considered only the acceptance test, which misses every other caller | `crates/rumi-mesh-tet/src/refine.rs` | inline in `refine.rs` (debug): a regular tet and the bar refine with the hook running both checks; `bar_refines` in a debug build stays green | [#1828] |
| [#1832] | constrained.rs: five stale #[allow(dead_code)] for [#1784] (review backlog) | forced (review M1 finding 8: stale since [#1784]); considered leaving them, which hides real dead code later | `crates/rumi-mesh-tet/src/constrained.rs` | none (an attribute removal): clippy `-D warnings` in `scripts/check.sh --fast` is the check | [#1828] |
| [#1833] | rumi-validate README: Check variant list omits ConstrainedDelaunay (review backlog) | forced (review M1 finding 9: stale doc from [#1781]); considered nothing else | `crates/rumi-validate/README.md` | none (doc) |  |
| [#1834] | subdivide.rs: `found` bound then discarded (review backlog) | forced (review M1 finding 10); considered nothing else | `crates/rumi-mesh-tet/src/subdivide.rs` | none (no behaviour change): the existing inline tests pass unchanged | [#1828] |
| [#1902] | A recovered sliver reaches `outline_crossing`'s non-edge split (CR [#1895]) | forced (review M1 round 2 finding 1: the CR [#1869] test passes `crossed` by hand on an acute triangle, so the gate never runs the branch); a new test beside the old one because existing tests are immutable (ADR-0011); considered rewriting the old test's fixture, which changes an existing test | `crates/rumi-mesh-tet/src/refine.rs` | inline in `refine.rs`: a recovered sliver whose centroid-to-circumcentre ray crosses a subsegment not its edge, reached through `outline_crossing`, splits its longest edge |  |
| [#1903] | `insert_on_walls`' fan refusal and rollback are tested (CR [#1896]) | forced (review M1 round 2 finding 2: [#1824]'s Test cell named both tests and neither landed); through `insert_on_walls` because the refusal and the rollback live there; considered testing only `fan_is_surface`, which is the test that exists | `crates/rumi-mesh-tet/src/constrained.rs` | inline in `constrained.rs`: a non-star-shaped open set and a non-manifold fan are each refused, the store unchanged |  |
| [#1904] | A blocked depth-1 split encroaching one of two walls splits only that one (CR [#1897]) | forced (review M1 round 2 finding 3: the existing test has no encroached wall, so a `split_walls` that always returns `Ok(false)` passes); considered nothing else | `crates/rumi-mesh-tet/src/refine.rs` | inline in `refine.rs`: one Steiner point, on the encroached wall |  |
| [#1905] | `hex_prism_refines`' ignore reason names the NodeCap (CR [#1899]) | forced (review M1 round 2 finding 5: the test ends in `NodeCap { nodes: 2001, max_nodes: 2000 }`, never reaching `constrained_delaunay`); considered nothing else | `crates/rumi-mesh-tet/tests/refinement.rs` | none (an ignore reason): the bare-`#[ignore]` check |  |
| [#1906] | constrained.rs: `insert_on_walls` doc says coplanar, code matches by membership (review backlog) | forced (review M1 round 2 finding 8); considered nothing else | `crates/rumi-mesh-tet/src/constrained.rs` | none (doc) |  |
| [#1909] | refine's final-check `InvalidSurface` is named in spec E4-08's Errors, `refine`'s rustdoc, the variant's doc and the crate README (CR [#1898]) | forced (CR [#1898], the user on [#1907]: `finished()` from [#1826] returns it and no doc names it; `TetError` is public API); one clause in each of the four places because each is read alone; considered the spec alone, which leaves the rustdoc wrong | `agent_docs/specs/E4-08-delaunay-refinement.md`, `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/README.md` | none (doc): rustdoc `-D warnings` |  |
| [#1910] | `insert_on_walls`' ambiguous fan refusal: its equivalent mutant recorded (review backlog; CR [#1926]) | CR [#1926] option 2 (the worker found no input setting `ambiguous` with a surface fan, so the mutant is believed equivalent): keep the arm as defence in depth because its redundancy is measured, not proved; considered removing it as dead code, which reverses CR [#1896]'s wording on an unproved claim | `crates/rumi-mesh-tet/src/constrained.rs` (comment), `agent_docs/knowledge/11-quirks.md` | none (a comment and a quirk): the existing tests pass unchanged |  |
| [#1911] | constrained.rs: `assert_fan_refused` takes its callers' store (review backlog) | forced (review M1 round 3 finding 4: a second `recover`, and a plural doc for one triangle); considered nothing else | `crates/rumi-mesh-tet/src/constrained.rs` | none (test helper): the existing inline tests pass unchanged | [#1910] |
| [#1925] | `split_crossed`'s equivalent mutant on planar patches recorded (CR [#1895], round 3; CR [#1927]) | CR [#1927] option 1, the user on [#1929] (on a planar Delaunay patch the sliver's longest-edge midpoint is always inside the crossed subsegment's diametral ball, so the mutant `split_crossed` → `split_seg` is believed equivalent there): keep `split_crossed` and record the argument and search; considered a curved-patch fixture (option 2, may need a spike) and dropping `split_crossed` (option 3, changes spec E4-08 step 5, Core) | `crates/rumi-mesh-tet/src/refine.rs` (comment), `agent_docs/knowledge/11-quirks.md` | none (a comment and a quirk): the existing tests pass unchanged |  |
| [#1937] | refine.rs and 11-quirks: [#1925]'s equivalence argument states \|Mg\| = h/3 only for an apex above M (review backlog) | forced (review M1 round 4 finding 1: M − g = (M − C)/3, so \|Mg\| = \|MC\|/3, h/3 only when the apex projects onto M); a new quirk entry correcting the 2026-11-10 one because `11-quirks.md` is append-only; considered editing that entry in place, which breaks append-only | `crates/rumi-mesh-tet/src/refine.rs` (comment), `agent_docs/knowledge/11-quirks.md` | none (a comment and a quirk): the existing tests pass unchanged |  |

### M2: The triplet and the Cooke refine ✅ done 2026-11-19 GitHub: `P1772 M2: The triplet and the Cooke refine`

Demo: `cargo test --release -p rumi-mesh-tet --test refinement fixture_solids_refine -- --nocapture` prints, per solid,
`<solid>: nodes <n> (cap <c>), tets above <b> <before> -> <after>, exception <k> (<p>%), steiner <tag>: <k> ..., min dihedral <d>°, <s> s` and writes `target/refine/<solid>.vtk`; a lens's `opt:` face rendered by `tools/render/render.py`.
Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1786] | O3 acceptance test, skipped | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-mesh-tet/tests/refinement.rs` | `fixture_solids_refine` (ignored) | [#1785] |
| [#1851] | Sliver on-wall split by construction (CR [#1847], C; re-scoped as CR [#1939]'s fix item, letter A): spec E4-08 steps 3 and 5 amended, and on the walled path the on-wall star is built from the seed tets' facets with no `orient3d` visibility test, so a near-flat sliver's rounding sign refuses no split (`unseen_open`); `sincos_hex_prism_refines` written ignored for [#1878] | CR [#1939] letter A, the user on [#1940] (measured: 6 to 16 rounding refusals on each curved triplet lens); considered letter B (`recover` and `segment.rs` place Steiner points on their line), which f64 cannot do off an axis (CR [#1835]), so the refusal would come back on another lens | `agent_docs/specs/E4-08-delaunay-refinement.md`, `crates/rumi-mesh-tet/src/constrained.rs`, `crates/rumi-mesh-tet/src/subdivide.rs`, `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/tests/refinement.rs` | inline in `constrained.rs`: an on-wall split on a sliver of flatness below 1e-12 is accepted (red today: `unseen_open`); `sincos_hex_prism_refines` (ignored, [#1878]) | [#1824] |
| [#1787] | Delaunay-restoring step: before refinement, flip the faces of two interior tets that are not locally Delaunay (`flip23`, `flip32` on the store) under the spec's flip cap; a 3-2 flip may remove two wall triangles of one patch when it puts the quad's other diagonal in that same patch (CR [#1943], A), or of two single-triangle patches of one tag on a near-planar quad, swapping both patches to the other diagonal (CR [#1950]; spec E4-08 step 1 amended: a flip never changes a patch's outline, plane or tag, except that same-tag diagonal swap); what remains is `NotDelaunay` | flips on the kept store because `flip.rs` already keeps it valid; the in-patch diagonal flip (CR [#1943] option A, the user on [#1944]) and the same-tag single-triangle swap (CR [#1950], the user on [#1951]) because the 9 faces left on Cooke Lens 1 each sit on a wall quad's diagonal across two single-triangle `brep:0` patches that no other flip reaches; considered Shewchuk's own route, a constrained Delaunay tetrahedralization by walled re-insertion of the nodes, which rebuilds what `recover` built for the 1 to 9 faces Baseline point 2 counts, accepting the unreachable faces (option B), which weakens `Check::ConstrainedDelaunay` on the result, and a `recover` pre-flip (CR [#1950] D), a change to `recover.rs` | `agent_docs/specs/E4-08-delaunay-refinement.md` (step 1, Errors), `crates/rumi-mesh-tet/src/restore.rs`, `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/tests/refinement.rs` (a new test only) | inline: V's bipyramid pair in a box becomes the triple and refines; `cooke_lens_1_is_restored`: Cooke Lens 1's store ends with 0 faces and passes `constrained_delaunay` (red today: `Restored { flips: 0, faces: 9 }`) | [#1785], [#1851] |
| [#1788] | Input-derived exception: the spec's rule (facet pairs and segment pairs meeting below its angle) computed from `Recovered` alone, the tets it covers returned in `Refined.exception` and skipped by the queue; re-scoped as CR [#1959]'s fix item, then CR [#1976]'s: ADR-0043 records the four regular-tet assertions it changes (the fourth, `the_final_check_refuses_a_result_with_a_bad_interior_tet`, refuses on a 2 mm box instead) (the regular tet is all-exception), new box tests carry the debug-hook and `NodeCap` cases; the PR needs `tests-changed-approved` | forced (spec E4-08; the row's exception, finding 5); its own angle test at the spec's 90° because `acute_vertices` is Si's 60°; computed from the input because the oracle must not be the code's output; considered a threshold argument on `acute_vertices`, which edits `segment.rs` (finding 2); CR [#1959] option A, the user on [#1965]: keep the spec's rule and change the three assertions under an ADR; CR [#1976], the user on [#1977]: a fourth assertion, its refused case on a 2 mm box (dihedrals 90°, exception empty) because `finished()` must skip excepted tets; considered option B (`max_edge` inside the exception), which amends the spec and leaves `a_regular_tet_needs_no_point` failing | `crates/rumi-mesh-tet/src/refine.rs`, `agent_docs/adr/0043-regular-tet-tests-under-the-exception.md` | inline: empty on the bar; on a wedge of two facets at 60° it holds the tets on their shared edge; on a box, a refined mesh passes the debug hook with a Steiner point and a low cap gives `NodeCap` | [#1787] |
| [#1961] | Plane drift (CR [#1964] defect 1; first scoped by CR [#1960], whose measurement CR [#1964] reports): each input wall keeps a reference plane and `split_at` projects a subfacet's circumcentre onto it | CR [#1964] option A, the user on [#1966]: a reference plane per input wall because a plane from the wall's own drifted nodes compounds rounding each generation; considered snapping each node after insertion, which moves a point the cavity was built around | `crates/rumi-mesh-tet/src/subdivide.rs`, `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/src/constrained.rs` | inline in `subdivide.rs` (CR [#1988]): a bar wall corner drifted 1e-10 mm off z = 100, each z1 split point exactly on z = 100 (red without the projection: the split is refused) | [#1787], [#1851] |
| [#1967] | Coincidence check against every node in `split_at` (CR [#1964] defect 2), measured first (CR [#1992]): run both hex prisms (release) at the plan head and record whether any `split_at` inserts a point within `COINCIDENT` of an existing node; a duplicate found is reduced to an inline fixture and fixed; none found, the item closes as not reproducible after [#1961] and defect 2 leaves [#1878]'s prerequisites | CR [#1992], the user on [#1993]: measure first because cocircular walls cannot reach the duplicate (an encroached chord is split by `recover`, and a node at c is never strictly inside another wall), so CR [#1964]'s cause may be rounding or the plane drift [#1961] changed; considered a synthetic fixture with a node at c that f64 puts strictly inside a wall, which tests a state the code may never reach, and dropping the item without measuring | `crates/rumi-mesh-tet/src/subdivide.rs` | a duplicate found: inline in `subdivide.rs`, its reduced store and wall, the split refused `Coincident` (red today: a duplicate node); none found: none, the measurement on the issue | [#1961] |
| [#1968] | In-plane wall flips (CR [#1964] defect 3): spec E4-08 step 1 amended so each patch stays constrained Delaunay in its plane before refinement and after each boundary split, never across a subsegment; `Driver::committed` flattens the new node's ring and `split_at` starts `place` from a scanned tet holding the point, so `locate` cannot cycle (CR [#2102], A) | CR [#2102] option A, the user on [#2103]: land without the prism criterion because the flips and the scan keep the store walkable and the side-face cascade is not measured; considered raising the cap (B) and taking the prisms out of M2 (C); CR [#1964] option A, the user on [#1966]: in-plane flips because sliver walls not Delaunay in their plane put circumcentres next to subsegments and [#1787] flips only 3D faces; considered Shewchuk's circumcentre-to-subsegment ratio (option B, a new `rumi-core::tolerance` constant) and raising the cap (option C, hides the runaway) | `agent_docs/specs/E4-08-delaunay-refinement.md` (step 1), `crates/rumi-mesh-tet/src/restore.rs`, `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/src/subdivide.rs` | inline in `restore.rs`: a planar patch with a wall triangle not Delaunay in its plane ends Delaunay in its plane, outline unchanged (the prism criterion is [#1878]'s, CR [#2102]) | [#1967], [#1990], [#2072], [#2075] |
| [#2104] | Diagnose the hex prism side-face cascade (CR [#2102], A): on one side face, log each Steiner point's split reason and step, its triggering circumcentre and its distance to the face's plane, the nearest node, and the split triangle's radius-edge ratio; no code change; the measurement names the fix the evidence supports, the user's choice | CR [#2102] option A, the user on [#2103]: diagnose first because [#2075] bounded the corner edge and the side-face cause is not measured, as [#2072] measured before [#2075]; considered raising the cap (B), which only delays a geometric cascade, and taking the prisms out of M2 (C) | none (measurement only) | none: the measurement in the issue | [#1968] |
| [#2110] | Diagnose `refine` non-termination on `triplet_barrel` (CR [#2109]): measure a bounded run (node count against iterations, the rule that fires, queue sizes, a repeating cycle or the hot function) and run Cooke Lens 1 alone for [#1787]'s predicted `orient3d` panic; no code change; the measurement scopes the fix item | CR [#2109], the orchestrator's: diagnose first because the run neither ends nor panics, so livelock or per-node cost is unmeasured, as [#2072] and [#2104] measured before their fixes; considered a wall-clock cap in `refine`, which hides the defect, and dropping `triplet_barrel` from the acceptance test, the user's | none (measurement only) | none: the measurement in the issue | [#1968] |
| [#1990] | Exact hex prism refines in debug past 89 nodes with no `insphere` precondition panic (CR [#1989]); re-scoped as CR [#2009]'s fix item: an on-wall split whose retriangulation would build a non-positive tet is refused and diverted to a wall split, ADR-0044 changes `an_on_wall_split_on_a_sliver_is_accepted_whatever_the_rounding_sign`, spec E4-08 steps 4-5 amended; the PR needs `tests-changed-approved` | CR [#2009] option A, the user on [#2010]: refuse and divert at `insert_on_walls`, where the inverted tet is made, because every later predicate trusts the store's orientation; before [#1968] (CR [#2006]); considered the worker's mitigation (`conflicts` swaps a Negative tet's vertices), which removes the panic and leaves the store invalid for [#1968]'s `locate` | `agent_docs/adr/0044-on-wall-split-refused-on-an-inverted-tet.md`, `agent_docs/specs/E4-08-delaunay-refinement.md` (steps 4-5), `crates/rumi-mesh-tet/src/constrained.rs`, `crates/rumi-mesh-tet/src/subdivide.rs`, `crates/rumi-mesh-tet/src/refine.rs` | inline in `refine.rs` (debug): the exact hex prism refines past 89 nodes, every store tet positively oriented after each split (red today: the panic); the sliver test under ADR-0044: refused and diverted, no non-positive tet |  |
| [#2072] | Diagnose the hex prism corner-edge cascade (CR [#2030], A): measure what encroaches each subsegment of edge x=10, y=0 on both prisms (a rejected facet circumcentre or an existing node, and which step placed it), no code change; the measurement names the fix the evidence supports (CR [#1964] B or C, or another), the user's choice | CR [#2030] option A, the user on [#2031]: diagnose first because every patch is already Delaunay in its plane at the cap, so B or C chosen blind may fix the wrong cause or hide it; considered landing `flatten` now (CR [#2030] B), which does not stop the cascade, and CR [#1964] B or C directly | none (measurement only) | none: the measurement in the issue | [#1990] |
| [#2075] | Facet-to-subsegment ratio (CR [#2073], CR [#1964] B): spec E4-08 steps 4-5 amended with the ratio's value and justification; a `RelTol` in `rumi-core::tolerance`; a subfacet's refused circumcentre within ratio x its circumradius of the subsegment it encroaches does not split it (the fallback or nothing instead), and `split_crossed`'s subsegment splits get the same bound | CR [#2073], the user on [#2074]: Shewchuk's ratio because [#2072] measured the facet-circumcentre cascade, which the ratio bounds and his termination argument uses; considered raising the cap (CR [#1964] C), which [#2072] showed hides the runaway, and taking the prisms out of M2 | `agent_docs/specs/E4-08-delaunay-refinement.md` (steps 4, 5), `crates/rumi-core/src/tolerance.rs`, `crates/rumi-mesh-tet/src/refine.rs` | inline in `refine.rs`: a refused circumcentre within the ratio does not split the subsegment, one beyond it does; prism node counts with stash@{0} as scratch in `notes:` | [#2072] |
| [#2122] | Classify the hex prism coplanar encroachers (CR [#2119], c): instrument `take_facet` on both prisms (release) and class each encroacher: exact `orient3d` zero or rounding-flat, own-patch node or not, hull or interior diagonal and its ring size, whether `flatten` flips it and why not; check the suspected `flatten_edge` `off`-node defect; no code change; the count re-scopes [#2113] | CR [#2119] option (c), the user on [#2120]: measure first because `recover` snaps wall nodes onto their plane, so a coplanar encroacher can only be a rounding-flat sliver, and `flatten` made 0 flips on a hull-wall pyramid fixture; considered widening `flatten` to rounding-flat hull pairs (a), which changes the E4-07 flip rules unmeasured, and rescoping [#2113]'s test (b), which does not exercise the defect | none (measurement only) | none: the measurement in the issue | [#2116] |
| [#2141] | Diagnose the folded patch fan (CR [#2144], A; re-scoped from CR [#2134] item 1): on the exact hex prism (release), find the first step that writes a patch triangle with reversed winding or a folded fan around a Steiner node (`insert_on_walls`, `split_at`, a patch-triangle split in `subdivide.rs`, `committed`'s flattening), at which Steiner point, with the predicate signs; no code change; the measurement names the fix item | CR [#2144] option A, the user on [#2145]: measure first because [#2141]'s worker found the duplicate copied by a convex flip from a fan already folded before `flatten`, and no fixture made the convexity guard red; considered the guard plus a duplicate-key refusal (B), which treats the symptom with no red test, and dropping [#2141] to run [#2113] on folded patches (C) | none (measurement only) | none: the measurement in the issue | [#2122] |
| [#2154] | Convex quad guard (from [#2141]'s measurement; CR [#2134] item 1): `flatten_edge` flips d-e to b-c only when the patch quad (d, b, e, c) is strictly convex by exact `orient3d` against an off-plane node; the prism rerun measured in `notes:` (node 63's fold, folds at `committed` entry before `flatten`, the new failure) | [#2141]'s measurement: guard convexity because the first fold on the exact hex prism is a `flatten` flip of a reflex quad at Steiner node 63 (inside triangle 60, 37, 61), which neither the circle test nor `swap_edge` refuses; exact `orient3d` because convexity is topological (ADR-0007); considered a duplicate-key refusal (CR [#2144] B), which treats the symptom, and diagnosing the pre-`flatten` folds first, which this item's rerun measures | `crates/rumi-mesh-tet/src/restore.rs`, `crates/rumi-mesh-tet/src/refine.rs` (tests) | `refine.rs` tests (CR [#2155]): `a_flatten_flip_never_duplicates_a_patch_triangle_on_the_exact_hex_prism` (exact hex prism driven to 100 nodes, no duplicate patch triangle key; red without the guard) | [#2141] |
| [#1987] | rumi-mesh-tet README: `Refined.exception` is filled since [#1788] (CR [#1986]) | forced (CR [#1986]: stale doc from [#1788]); considered folding it into [#1789], which runs after the prisms and leaves the README wrong until then | `crates/rumi-mesh-tet/README.md` | none (doc): rustdoc `-D warnings` | [#1788] |
| [#2116] | `refine`'s per-attempt cost is local ([#2110]'s measurement): `insert_on_walls` finds the tets across its open walls by adjacency and tests walls against a kept set, and `Driver` keeps the subsegment set incrementally instead of rebuilding it from every patch triangle; output unchanged; the barrel's bounded run measured again in `notes:` | [#2110]'s measurement (CR [#2109], the orchestrator's): local work because the profile puts ~55% and ~20% of the time in those two full rebuilds, quadratic in the node count; considered a cap or a wall-clock limit in `refine`, which hides the defect, and the tet queue's duplicates first, minor in the profile | `crates/rumi-mesh-tet/src/constrained.rs`, `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/src/subdivide.rs` | inline in `refine.rs`: after boundary splits on the bar, `Driver`'s kept subsegments equal `Complex::subsegments` recomputed, and the kept walls equal the set rebuilt from every triangle | [#2110] |
| [#2217] | Study 1, ledger (the user on [#2157], 3a): `agent_docs/knowledge/14-refinement-planar-walls-study.md` with the study question and one table of every measurement and refuted fix in M2 ([#2072], [#2104], [#2110], [#2116], [#2119], [#2122], [#2141], [#2154], [#2156]), indexed | the user on [#2157], 3a: ledger first so no later item proposes what is ruled out (CR [#2119] recorded the hull fold CR [#2134] then proposed); considered folding it into the last study item | `agent_docs/knowledge/14-refinement-planar-walls-study.md`, `agent_docs/knowledge/README.md` | none (doc): the docs site build | [#2154] |
| [#2218] | Study 2, literature (the user on [#2157], 3d): Shewchuk 1998 and Cheng, Dey and Shewchuk 2012 ch. 8 on coplanar facet vertices (can an own-facet vertex encroach), facets on the convex hull, and facets kept as separate 2D Delaunay triangulations, with sections cited | the user on [#2157], 3d: before the probes so no candidate breaks the termination argument the spec rests on; considered reading it after the probes | `agent_docs/knowledge/14-refinement-planar-walls-study.md`, `agent_docs/knowledge/07-references.md` | none (doc): the docs site build | [#2217] |
| [#2219] | Study 3, O3's solids (the user on [#2157], 3b): on `triplet_barrel` and Cooke Lens 1 (release, 900 s each), each boundary Steiner point classed by the rule that placed it and its encroacher (own-patch node, other-patch node, rejected circumcentre; multi- or single-triangle patch); is the hex prism's cascade theirs; scratch instrumentation, no code change | the user on [#2157], 3b: every M2 diagnosis since [#2104] ran on the prism, and O3 is the barrel and the Cooke; considered probing first | `agent_docs/knowledge/14-refinement-planar-walls-study.md` | none: the measurement in the study doc | [#2218] |
| [#2220] | Study 4, probes and conclusion (the user on [#2157], 3c and Output): candidates (i) own-patch nodes never encroach, (ii) (i) plus the wall pair moved onto the sliver's inner faces (CR [#2156] c), (iii) the store in a bounding box, (iv) separate 2D facet triangulations (cost only), each prototyped in scratch on the exact hex prism, `triplet_barrel` and Cooke Lens 1 with outcome and node count; the conclusion names one design in spec E4-08's words or none (none ending all three under their caps: recommend `keep gmsh`), returned as the study's CR draft | the user on [#2157], 3c and 4: one scratch prototype per candidate on all three inputs because each M2 fix chosen on the prism alone was refuted after landing; considered building the first candidate in production, which [#2157] item 2 forbids until the study's CR is decided | `agent_docs/knowledge/14-refinement-planar-walls-study.md` | none: the probe table in the study doc | [#2219] |
| [#1789] | Record O3's finding (CR [#2229], the user on [#2230]): `fixture_solids_refine` stays ignored, its reason naming [#2233] and the kill; the measured line (per solid: outcome, nodes against cap, seconds; host, date, release, from the study doc) and the kill in the crate README; Lens 1's all-subsegment surface in `agent_docs/knowledge/11-quirks.md` | the user on [#2230]: "Plan [#1772] ends: [#1789] records the finding"; the ignore names [#2233] because ADR-0011 wants the issue that removes it and the kill closes none in this plan; considered naming E4-15 ([#1878]), which is the prisms', not O3's solids | `crates/rumi-mesh-tet/tests/refinement.rs` (the ignore reason only), `crates/rumi-mesh-tet/README.md`, `agent_docs/knowledge/11-quirks.md` | none (doc and ignore reason): the bare-ignore check, rustdoc and the docs site build | [#1786], [#1787], [#1788], [#1851], [#1968], [#2110], [#2116], [#2220] |
| [#2243] | Kept sets after a same-tag diagonal swap (CR [#2238], review M2 round 1 finding 1): when `flatten` flipped after a boundary split, `Driver::committed` rebuilds `Complex::segs`, remaps `exc_segs` and recomputes `planes` for the patches a `swap_diagonal` (CR [#1950]) changed; the comment no longer says the flips keep every outline | CR [#2238], the orchestrator's: rebuild the bookkeeping because spec E4-08 step 1 allows the swap after each boundary split and only the kept sets go stale (measured once on Cooke Lens 2); considered forbidding the cross-patch swap during refinement, which changes what refinement may produce | `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/src/subdivide.rs` | `the_kept_sets_equal_a_rebuild_after_a_same_tag_diagonal_swap` | [#1789] |
| [#2244] | README and `TetError::NotDelaunay` rustdoc: `NotDelaunay` is for interior faces the restoring step cannot flip away; one README clause on the restoring step and `flatten` (CR [#2239], review M2 round 1 finding 2) | forced (CR [#2239]: stale doc from [#1787]); considered folding it into [#2243], which touches other files | `crates/rumi-mesh-tet/README.md`, `crates/rumi-mesh-tet/src/lib.rs` (rustdoc) | none (doc): rustdoc `-D warnings` and the docs site build | [#1789] |
| [#2245] | Hex prism tests' ignore reasons: `hex_prism_refines` ends in `NodeCap` 2001 after [#1787] and [#1851] (the sin/cos prism ends in `InvalidSurface`, corrected by [#2261]) (study [#2220], CR [#2229]; E4-15), still for [#1878] (CR [#2240], review M2 round 1 finding 3) | forced (CR [#2240]: stale reasons); only the reason strings, so no ADR-0011 approval; the issue stays [#1878] because ADR-0011 wants the one that removes the ignore | `crates/rumi-mesh-tet/tests/refinement.rs` (two `#[ignore]` strings) | none: the bare-`#[ignore]` check | [#1789] |
| [#2246] | `split_at` looks up the subfacet's patch once and passes its plane to `onto_input_plane` (review M2 round 1 finding 6, backlog pulled in); output unchanged | review finding 6: one lookup because every wall is in exactly one patch; considered leaving both scans | `crates/rumi-mesh-tet/src/subdivide.rs` | none (refactor): the crate's existing tests | [#2243] |
| [#2247] | Stale comments: `cooke_lens_1_is_restored` points at [#2233]; `subdivide.rs`'s module doc names `insert_on_walls_with` (review M2 round 1 finding 7, backlog pulled in) | forced (stale after [#1789]'s re-scope and [#2116]) | `crates/rumi-mesh-tet/tests/refinement.rs` (comment), `crates/rumi-mesh-tet/src/subdivide.rs` (module doc) | none (comments): rustdoc `-D warnings` | [#2245], [#2246] |
| [#2250] | Drop the unreachable `exc_segs` remap in `committed` (CR [#2248], review M2 round 2 finding 2): `rebuilt_after_flips` returns `()`, a one-line comment and a `debug_assert!` state that a same-tag swap never removes an exception subsegment; output unchanged | CR [#2248], the orchestrator's: drop it because the swap needs faces within `MESH_ANGLE` and an exception edge's faces meet below 90° (an assertion never fired); considered keeping it as a guard, unreachable and untestable | `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/src/subdivide.rs` | none new: `the_kept_sets_equal_a_rebuild_after_a_same_tag_diagonal_swap` and the crate's tests stay green | [#2243] |
| [#2251] | `subdivide.rs` field docs for `planes` and `segs` after [#2243] (review M2 round 2 finding 4, backlog pulled in) | forced (stale after [#2243]); after [#2250] because both edit `subdivide.rs` | `crates/rumi-mesh-tet/src/subdivide.rs` (field docs) | none (comments): rustdoc `-D warnings` | [#2250] |
| [#2261] | Sin/cos hex prism's ignore reason: it ends in `InvalidSurface` (bad interior tet [2, 8, 9, 13] left), not `NodeCap` 2001 (CR [#2240] still open after [#2245], review M2 round 2 finding 1) | forced (CR [#2240], the user on [#2257]): the reason names the failure the test ends in; only the reason string, so no ADR-0011 approval; considered one shared reason for both prisms, false for this one | `crates/rumi-mesh-tet/tests/refinement.rs` (one `#[ignore]` string) | none: the bare-`#[ignore]` check | [#2245] |
| [#2265] | Release builds compile: `committed`'s swap snapshot and its assertion carry one `#[cfg(debug_assertions)]` (CR [#2263], review M2 round 3 finding 1) | CR [#2263], the orchestrator's: one cfg on both because `debug_assert!` type-checks its body in release; considered dropping the cfg on the snapshot, a clone per flipping commit in release | `crates/rumi-mesh-tet/src/refine.rs` | `cargo check --release -p rumi-mesh-tet --all-targets` compiles (red today: E0425 on `kept`) | [#2261] |
| [#2266] | The new swap test's halves written `[[0, x], [4, x]]`, no second sort (review M2 round 3 finding 2, backlog pulled in) | forced (review finding 2: the sort does nothing, `x` > 4); after [#2265] because both edit `refine.rs` | `crates/rumi-mesh-tet/src/refine.rs` (test module) | none (test simplification): the test stays green | [#2265] |
| [#2268] | The bent prism queue test (`every_step_of_the_bent_prism_keeps_the_exception_inside_the_subsegments`) splits edge 0-4 first, so the run goes through the same-tag swap its oracle line names (CR [#2267], review M2 round 4 finding 1) | CR [#2267] option (b), the orchestrator's: cover the swap because it is the path [#2265] changed; considered rewording the oracle line (a), which leaves the swap covered by one split only | `crates/rumi-mesh-tet/src/refine.rs` (test module) | the changed test, the swap asserted before the queue run | [#2265] |
| [#2305] | Re-pin the Cooke `recover` counts after main's AG merge (CR [#2300], review M2 round 6 finding 1): on the catch-up merge, `cooke_lens_1_is_restored`'s node and face assertions, the `COOKE` table's node column and the oracle comment take the re-measured values; ADR-0046 records the changed assertions; the PR needs `tests-changed-approved` | CR [#2300], the user on [#2303]: re-pin because only the fixture mesh changed (plan [#2171]) and the behaviour CR [#1950] asked for holds; considered deriving the counts from `recover` at run time, which drops the check that the fixture is the one the test was written against | `crates/rumi-mesh-tet/tests/refinement.rs`, `agent_docs/adr/0046-cooke-counts-after-main-ag.md` | `cooke_lens_1_is_restored` (red on the merge: `solid order; left: 804, right: 795`) |  |
| [#2306] | Plan Baseline and spec E4-08 Facts note the post-merge Cooke counts (CR [#2301], review M2 round 6 finding 2): the measuring head, that main's AG moved the Cooke rows, and the re-measured values beside the 2026-11-06 ones | CR [#2301], the user on [#2304]: add beside, because the Baseline is a dated measurement; considered overwriting, which loses what the plan was scoped on | `agent_docs/plans/1772-delaunay-refinement.md` (Ground truth, Baseline), `agent_docs/specs/E4-08-delaunay-refinement.md` (Facts) | none (docs): rustdoc `-D warnings`, docs site build |  |
| [#2307] | Post-merge notes cite the merge 6d41af0, not ffb14ed (review M2 round 7 finding 1, backlog pulled in) | forced (the notes must cite the commit ADR-0046 names); considered citing both commits, which adds nothing since `recover` is the same at both | `agent_docs/plans/1772-delaunay-refinement.md` (Ground truth, Baseline note), `agent_docs/specs/E4-08-delaunay-refinement.md` (Facts note) | none (docs): rustdoc `-D warnings`, docs site build | [#2306] |

Left M2 on [#2157] (the user): [#2113] and [#2142] closed, superseded by the study [#2217]–[#2220]; [#1878] (both prism tests, still ignored for it) on the roadmap Backlog as E4-15, trigger: the study's CR. No fix item on the encroachment rule, the in-plane flips or the restoring step until that CR is decided. That CR, [#2229], was accepted on [#2230]: kill row AB / R6 fired, and the plan ends with [#1789] recording the finding.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| Curved faces are many one-triangle patches whose edges meet near 60°, under the spec's 90° | the exception exceeds 5% on a lens (the kill row AB / R6) | the spec item measures the exception per solid before the spec fixes it, so the user approves on the numbers (O1) |
| The lenses' 5.5 to 8.1 µm edges grade the refinement | the cap fires on a lens | the kill row (AB / R6); the cap is Gmsh's count on the solid alone |
| f64 encroachment misjudges a point at a ball's surface | a needless or a missed split, never an invalid mesh | the spec's recorded decision (Constraints) |
| The restoring flips cycle or stall on a Cooke solid | `NotDelaunay`, O3 red | the spec's flip cap; a CR on the restoring step is the kill row's first trigger |
| `recover` (23 s on lens1, release) and refinement in the debug gate | `--fast` on `rumi-mesh-tet` grows by minutes | the spec's gate-time budget; O3 recovers each solid once |
| Two bonded solids split a shared face differently | a non-conforming assembly | Non-goals: "Volume mesher", from the per-tag Steiner report |

## Change log

- 2026-11-06 headless: baseline measured at planning, not as the plan's first item, as plan [#1752] did, so the plan is
  scoped on measured facts (row: Choose, add or reorder rows).
- 2026-11-06 headless: the baseline shows the frozen boundary at `rumi-mesh-surf`'s density floors the boundary tets'
  radius-edge (8 of the bar's 12 triangles, 56 to 99% on three solids); the row's exit is the user's, escalated before
  the plan is finished.
- 2026-11-06 [#1774] (user): split
- 2026-11-06 headless: `split` scoped as Shewchuk's boundary splits on `recover`'s patches (ADR-0040) with each point
  reported as a `Steiner` with its tag; no new ADR number (an ADR-0038 amendment records [#1774]), no new predicate
  (encroachment chooses a point, not topology; the spec records it), no new tolerance (row: Choose, add or reorder rows).
- 2026-11-06 headless: plan critic (fable) findings applied: the cap is recorded in the spec's Facts from Gmsh on each
  solid alone, since `mesh_step`'s heal sidecar drops Cooke Lens 2 and the Image Plane and cuts the Barrel (1, 11, 14);
  Shewchuk's midpoint and concentric shells, not `split_point` (2, 18); the exception's own 90° test, not
  `acute_vertices`' 60° (3); the store is `recover`'s pre-carve `Triangulation`, kept in `Recovered` (4, 17); on-wall
  insertion by construction and in-plane Delaunay by `insphere` with an off-plane apex (5); the Steiner tag rule (6);
  `NotDelaunay` until the restoring step, and the flood checks cavity facets by `orient3d` (7, 8); ADR-0007's sentence
  cited and the f64 rule made the spec's decision (9); the roadmap row amended at publish (10); demo VTK and print lines
  (12, 21); the ADR-0038 amendment (13); Shewchuk 1998 in `07-references.md` (14d); the `Display` arm (15); the gate-time
  budget (16); restoring by Shewchuk's re-insertion named and ruled out (20); O2's unskip merged into the driver (22).
  Rejected: none (row: Choose, add or reorder rows).
- 2026-11-06 headless: plan approved, 11 work items in 2 milestones; no contested Approach cell (row: Choose, add or
  reorder rows).
- 2026-11-06 [#1801] (user): cap2x
- 2026-11-06 headless: `cap2x` read as the Options row `approve cap2x`, the only one naming it: spec E4-08 approved (O1)
  and O3's cap set to max(4 x Gmsh, 2 x `recover`'s nodes) in plan and spec. The rule also raises triplet lens3, 4520
  to 6774 (2 x 3387), which the escalation's "every other cap unchanged" missed; the rule as answered is applied
  (row: changing an oracle or acceptance test, the user's, answered on [#1801]).
- 2026-11-06 headless: [#1785]'s Files gain `crates/rumi-mesh-tet/src/recover.rs`, because its carve at the end needs
  `recover.rs`'s private `carve` made `pub(crate)` (found by [#1783]'s worker) (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-06 headless: CR [#1812] accepted: [#1784]'s Files gain `crates/rumi-mesh-tet/src/lib.rs` for the new
  module's `mod subdivide;` line (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-07 headless: CR [#1813] accepted: [#1784]'s Files gain `crates/rumi-mesh-tet/src/constrained.rs` for an
  on-wall insertion that floods both sides of the split wall (spec E4-08 steps 4-5), because `insert_walled` refuses a
  point on a wall and the worker's split-plus-flips could leave non-Delaunay faces (row: Split, CR triage, commit
  order, wave dispatch).
- 2026-11-07 headless: CR [#1820] accepted: [#1785]'s Files gain `crates/rumi-mesh-tet/src/lib.rs` for `mod refine;`,
  the re-exports and the two `TetError` variants (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-07 headless: review M1 round 1: 4 blocking filed as CRs [#1821], [#1823], [#1825], [#1827], each accepted
  (no Core path, every invariant kept), fixed by [#1822], [#1824], [#1826], [#1828] in that order (row: Split, CR triage, commit
  order, wave dispatch).
- 2026-11-07 headless: backlog [#1831], [#1832], [#1833], [#1834] into M1 (row: milestone acceptance within the plan); [#1829] (refine's
  quadratic rescans) and [#1830] (`NotDelaunay` read on `mesh`, not the store) stay plain issues for M2's [#1787] and [#1789].
- 2026-11-08 [#1836] (user): accept
- 2026-11-08 headless: CR [#1835] accepted through [#1836]: spec E4-08 step 5 amended in [#1824], re-scoped as the
  CR's Fix item (spec in its Files, the right-subfacet edge split, an inline test); [#1824] unblocked (row: approved
  spec is Core, the user's, answered on [#1836]).
- 2026-11-08 [#1848] (user): accept
- 2026-11-08 headless: CR [#1847] accepted through [#1848]. The answer gave no letter, so it is read as letter C, the one the `accept` Options row describes and recommends. [#1824] is re-scoped to an exactly representable hexagonal prism and unblocked. [#1826] also stops `split_facet`'s depth-1 `Blocked` branch splitting the walls `p` does not encroach. The sin/cos sliver becomes [#1851] in M2, before [#1787] and [#1789]: its worker measures the lenses and returns a CR for the user's A or B (row: changing an oracle or acceptance test, the user's, answered on [#1848]).
- 2026-11-08 headless: CR [#1859] rejected: no item or Core change needed. [#1824] is re-scoped so its new `hex_prism_refines` uses a cap of 2000, as `l_prism_refines` does, and its tests run in the foreground. The worker's other proposal, a `pkill` permission rule, is not taken (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-08 headless: CR [#1861] (`outline_crossing` loops when the ray crosses the outline at a node; spec E4-08 step 5 does not cover it) parks [#1824], escalated as [#1862] (row: approved spec is Core, the user's).
- 2026-11-09 [#1862] (user): accept
- 2026-11-09 headless: CR [#1861] accepted through [#1862]: [#1824] re-scoped as its fix item (`refine.rs` in its Files, spec E4-08 step 5 amended so a crossing at an outline node returns `None` and the facet is dropped, an inline test) and unblocked (row: approved spec is Core, the user's, answered on [#1862]).
- 2026-11-09 headless: CR [#1869] (`split_facet`'s `Elsewhere` arm halves a subsegment that is not an edge of a sliver subfacet, so the sliver never changes and `hex_prism_refines` hits `NodeCap`; also a non-star-shaped open set in `Complex::insert`) parks [#1824], escalated as [#1870] (row: approved spec is Core, the user's).
- 2026-11-09 [#1870] (user): accept
- 2026-11-09 headless: CR [#1869] accepted through [#1870]: [#1824] re-scoped as its fix item (a ray crossing a subsegment that is not an edge of the subfacet splits the subfacet's longest edge as an edge split; `Complex::insert` refuses a non-star-shaped open set with `Refused::Blocked`, moved in from [#1826]; spec E4-08 step 5 amended; inline tests in `refine.rs` and `constrained.rs`; Files unchanged) and unblocked. [#1826] keeps its depth-1 `Blocked` branch rule (row: approved spec is Core, the user's, answered on [#1870]).
- 2026-11-09 headless: CR [#1872] (`hex_prism_refines` still red after CR [#1869]: `split_facet`'s depth-0 `Blocked` arm splits every wall in the blocked set, 1780 of 1809 subfacet splits, to `NodeCap`; with encroached-only splits, 2 interior faces near off-plane circumcentres fail `constrained_delaunay`) parks [#1824], escalated as [#1873] (row: approved spec is Core, the user's).
- 2026-11-09 [#1873] (user): accept
- 2026-11-09 headless: CR [#1872] accepted through [#1873] (proposal B): [#1824] re-scoped as its fix item (the depth-0 `Blocked` arm splits only encroached walls; `insert_on_walls` matches fan faces by vertex membership and refuses a non-manifold fan; spec E4-08 step 5 amended; `hex_prism_refines` written ignored; inline tests in `refine.rs` and `constrained.rs`; Files unchanged) and unblocked; new M2 item [#1878] unskips `hex_prism_refines` After [#1824], [#1787], [#1851] (row: approved spec is Core, the user's, answered on [#1873]).
- 2026-11-09 headless: review M1 round 2 (range c5e03a2..b62febb): 5 blocking filed as CRs [#1895], [#1896], [#1897], [#1898], [#1899]. [#1895], [#1896], [#1897] and [#1899] accepted (no Core path, every invariant kept), fixed by [#1902], [#1903], [#1904] and [#1905]; row [#1878]'s "red today" now names the NodeCap (CR [#1899]). [#1898] (the final check's `InvalidSurface` in no doc) touches spec E4-08, so it goes to the user (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-09 headless: backlog [#1906] into M1 (row: milestone acceptance within the plan); [#1900] (the split edge recomputed on retry) and [#1901] (a full clone and scan per on-wall insertion) stay plain issues.
- 2026-11-10 [#1907] (user): accept
- 2026-11-10 headless: CR [#1898] accepted through [#1907]: fix item [#1909] in M1 (spec E4-08's Errors, `refine`'s rustdoc, `TetError::InvalidSurface`'s doc and the crate README name the final check's `InvalidSurface`) (row: approved spec is Core, the user's, answered on [#1907]).
- 2026-11-10 headless: review M1 round 3 (range b62febb..8366405): 2 blocking, both one defect: carried CR [#1895] is still open after [#1902] (its test's longest-edge split is refused into the crossed subsegment, so it cannot tell CR [#1869]'s rule from the old one). It is a dispute, the user's, escalated with no second CR (row: not listed, one level up: user).
- 2026-11-10 headless: backlog [#1910], [#1911] into M1 (row: milestone acceptance within the plan); [#1912] (the carve's `InvalidSurface` not named in `refine`'s rustdoc, README and spec E4-08; the spec part is Core) stays a plain issue.
- 2026-11-10 [#1913] (user): accept
- 2026-11-10 headless: dispute [#1913] applied: CR [#1895] stays `cr:accepted`, new M1 fix item [#1925] (a fixture whose longest-edge midpoint is outside the crossed subsegment's diametral ball), run with [#1910] and [#1911] before review round 4 (row: not listed, one level up: user, answered on [#1913]).
- 2026-11-10 headless: CR [#1926] ([#1910]'s ambiguous-arm mutant is equivalent to `fan_is_surface` on every input the worker searched) accepted, option 2: [#1910] re-scoped as its fix item, a comment at the arm and a quirk entry, no test; the arm stays (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-10 headless: CR [#1927] ([#1925]'s test cannot be built: on a planar Delaunay patch the sliver's longest-edge midpoint is always in the crossed subsegment's diametral ball) parks [#1925], escalated as [#1929] because it undoes the effect of the user's answer on [#1913] (row: not listed, one level up: user).
- 2026-11-10 [#1929] (user): accept
- 2026-11-10 headless: CR [#1927] accepted through [#1929] (option 1): [#1925] re-scoped as its fix item, a comment at `refine.rs:417` and a quirk entry, no test; CR [#1895] rests on [#1902]'s test plus this record (row: not listed, one level up: user, answered on [#1929]).
- 2026-11-10 headless: review M1 round 4 (range 8366405..1e47fe4): 0 blocking, 1 backlog; backlog [#1937] into M1 (row: milestone acceptance within the plan), so M1 is reviewed again after it lands, not ticked.
- 2026-11-10 headless: review M1 round 5 (range 1e47fe4..79faa5e): 0 blocking, nothing pulled in; M1 ticked. O1's oracle is `user`, so a demo request is escalated before M2 (row: milestone acceptance within the plan).
- 2026-11-10 [#1938] (user): go
- 2026-11-10 headless: M1 accepted on [#1938]'s go (row: milestone acceptance within the plan).
- 2026-11-10 headless: CR [#1939] ([#1851]'s measurement: the curved triplet lenses refuse 6 to 16 on-wall splits each on near-flat slivers with a rounding `orient3d` sign; the worker recommends letter A, which amends spec E4-08 steps 3 and 5; `sincos_hex_prism_refines` also needs [#1787]) parks [#1851], escalated as [#1940] (row: approved spec is Core, the user's).
- 2026-11-10 [#1940] (user): accept
- 2026-11-10 headless: CR [#1939] accepted through [#1940] (letter A): [#1851] re-scoped as its fix item (spec E4-08 steps 3 and 5 amended, the on-wall star by construction with no `orient3d` visibility test on the walled path, an inline sliver test, `sincos_hex_prism_refines` written ignored) and unblocked; [#1878] also unskips `sincos_hex_prism_refines`, after [#1787] (row: approved spec is Core, the user's, answered on [#1940]).
- 2026-11-11 [#1944] (user): accept
- 2026-11-11 headless: CR [#1943] accepted through [#1944] (option A): [#1787] re-scoped as its fix item (spec E4-08 step 1 amended so a 3-2 flip may replace a wall quad's diagonal within its patch; `restore` takes the patches and triangles `&mut` and `refine` passes them; Files gain the spec and `lib.rs`) and unblocked. The first CR on the restoring step: kill row AB / R6 is now armed (it fires if `refine` on a triplet or Cooke solid then stops at the cap, leaves a tet above the bound outside the exception, or the exception exceeds 5%). The existing assertion in `a_non_delaunay_pair_is_not_delaunay` stays immutable (ADR-0011): if the restoring step breaks it, the worker returns a CR (row: approved spec is Core, the user's, answered on [#1944]).
- 2026-11-11 headless: CR [#1950] ([#1787]'s re-dispatch under CR [#1943] option A: on Cooke Lens 1 the 9 faces' wall quads lie across two single-triangle patches of tag `brep:0`, not in one patch, so the amended rule makes 0 flips; the worker proposes a same-tag diagonal swap on a near-planar quad, which touches spec E4-08's boundary outputs) parks [#1787], escalated as [#1951] (row: approved spec is Core, the user's).
- 2026-11-11 [#1951] (user): accept
- 2026-11-11 headless: CR [#1950] accepted through [#1951]: [#1787] re-scoped again as its fix item (a 3-2 flip may also swap the diagonal of a near-planar wall quad whose two triangles are two single-triangle patches of one tag, bound by a named `rumi-core::tolerance` constant; spec E4-08 step 1 amended; Files gain `tests/refinement.rs` for the new `cooke_lens_1_is_restored`, no existing assertion changes; `boundary_refines` stays immutable, a failure there is a CR) and unblocked (row: approved spec is Core, the user's, answered on [#1951]).
- 2026-11-11 headless: CR [#1959] ([#1788]'s worker: spec E4-08's input-derived exception makes `regular_tet()` all-exception, so three existing inline tests in `refine.rs` fail; changing them needs an ADR, ADR-0011) parks [#1788], escalated at wave end (row: changing an oracle or acceptance test, the user's).
- 2026-11-11 headless: CR [#1960] accepted ([#1878]'s worker: both hex prisms still end at `NodeCap { nodes: 2001, max_nodes: 2000 }` after [#1787] and [#1851]); fix item [#1961] added to M2, [#1878] After it (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-11 headless: CR [#1964] ([#1961]'s worker: no refusal path stalls; the prisms run away through successful splits: off-plane circumcentre drift in `split_at`, exact duplicate nodes from cocircular neighbours, and a feature-size cascade from sliver walls that are not Delaunay in their plane) parks [#1961]; its cascade options amend spec E4-08, `rumi-core::tolerance` or an acceptance bound, escalated (row: approved spec is Core, the user's).
- 2026-11-11 [#1965] (user): accept
- 2026-11-11 [#1966] (user): accept
- 2026-11-11 headless: CR [#1959] accepted through [#1965] (option A): [#1788] re-scoped as its fix item (ADR-0042, Status accepted on the user's answer, records the three regular-tet assertions it changes; new box tests for the debug-hook and `NodeCap` cases; Files gain the ADR) and unblocked. The roadmap row's "no ADR" yields to the user's answer; ADR-0041 is on `main`, so 0042 collides with no open plan. The PR needs the human's `tests-changed-approved` label (ADR-0011) (row: changing an oracle or acceptance test, the user's, answered on [#1965]).
- 2026-11-11 headless: CR [#1964] accepted through [#1966] (option A): [#1961] re-scoped as defect 1's fix item (plane drift) and unblocked; new items [#1967] (defect 2, coincidence check) and [#1968] (defect 3, in-plane wall flips, spec E4-08 step 1 amended); [#1878] and [#1789] After them (row: approved spec is Core, the user's, answered on [#1966]).
- 2026-11-11 headless: CR [#1976] ([#1788]'s re-dispatch under CR [#1959] option A: the exception also breaks a fourth existing assertion, `the_final_check_refuses_a_result_with_a_bad_interior_tet`, which expects `finished()` to refuse the all-exception regular tet; the user approved three on [#1965]) parks [#1788], its changes discarded; escalated (row: changing an oracle or acceptance test, the user's).
- 2026-11-11 [#1977] (user): accept
- 2026-11-11 headless: CR [#1976] accepted through [#1977]: [#1788] re-scoped as its fix item too (ADR-0042 records four assertions; the fourth's refused case moves to `box_of(2., 2., 2.)`, the regular tet becomes `Ok`) and unblocked; the PR still needs `tests-changed-approved` (row: changing an oracle or acceptance test, the user's, answered on [#1977]).
- 2026-11-11 headless: [#1788]'s ADR is ADR-0043, not 0042 (0042 is taken on `main`, as the issue allowed); plan row and issue Files follow. CR [#1986] (stale doc, [#1788]'s worker: the crate README says `exception` is empty until M2) accepted, fix item [#1987] in M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-11 headless: CR [#1988] accepted ([#1961]'s worker: the hex prism plane test cannot run, the debug run panics at 89 nodes before any drift): [#1961]'s Test becomes a drifted bar wall, the prism plane claim moves to [#1878]; no acceptance test or existing assertion changes. CR [#1989] (that panic: `insphere` precondition from `constrained::conflicts`) accepted, fix item [#1990] after [#1968], [#1878] after it (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-11 headless: CR [#1991] accepted ([#1967]'s worker: one patch rebuilds as a star around the split node, so two cocircular triangles of one rectangle wall never leave a second wall to duplicate): [#1967]'s Test becomes two cocircular triangles in two patches across a subsegment, Files and fix unchanged; no acceptance test or existing assertion changes (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-12 [#1993] (user): accept
- 2026-11-12 headless: CR [#1992] accepted through [#1993] ([#1967]'s worker: CR [#1991]'s test cannot be built, cocircular walls never reach the duplicate): [#1967] re-scoped to measure first on both hex prisms, then fix a reduced fixture or close as not reproducible after [#1961]; Files unchanged; no acceptance test or existing assertion changes (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-12 headless: CR [#2006] accepted ([#1968]'s worker: `recover` leaves every patch Delaunay in its plane, so the
  flip before refinement changes nothing, and the flip after each split hangs `locate` on a store that already has
  [#1990]'s negative tet at node 42): option A, [#1990] runs first and [#1968] After it, Behaviour unchanged (the user's
  option A on [#1966]); the kill row AB / R6 is not fired (the prisms are not its solids). The partial diff is in
  `git stash` on MacMini2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-12 headless: CR [#2009] ([#1990]'s worker: the inverted tet starts at an on-wall split on a rounding-flat
  sliver, which `an_on_wall_split_on_a_sliver_is_accepted_whatever_the_rounding_sign` requires accepted; its diff only
  normalises orientation in `conflicts`, leaving inverted tets in the store) parks [#1990], its diff in `git stash` on
  MacMini2; escalated as [#2010] (row: changing an oracle or acceptance test, and approved spec is Core, the user's).
- 2026-11-12 [#2010] (user): accept
- 2026-11-12 headless: CR [#2009] accepted through [#2010]: [#1990] re-scoped to refuse and divert an on-wall split that would invert a tet, ADR-0044 for the changed sliver test, spec E4-08 steps 4-5; the PR needs `tests-changed-approved`; the parked mitigation stash is not landed (row: changing an oracle or acceptance test, the user's, on [#2010]).
- 2026-11-12 headless: CR [#2029] accepted, option (b) ([#1990]'s worker: the diversion keeps the prism all-positive to 120 nodes but the full run passes 1900): [#1990] lands the diversion with ADR-0044 and the spec amendment; termination stays with [#1878] After [#1968]; no new item, no acceptance test or existing assertion changes beyond ADR-0044's (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-13 headless: CR [#2030] ([#1968]'s worker: in-plane flips leave every patch Delaunay in its plane, yet both hex prisms still reach `NodeCap` 2001, the corner edge x=10, y=0 halved about 15 times to 3.05e-4 mm; `locate` cycles on a valid, non-Delaunay store, fixed by starting the walk on the wall) parks [#1968], its diff in `git stash` on MacMini2; escalated as [#2031] (row: CR triage is the orchestrator's, but the item's prism criterion and CR [#1964]'s options B and C are the user's).
- 2026-11-14 [#2031] (user): accept
- 2026-11-14 headless: CR [#2030] accepted (option A, the user on [#2031]); fix item [#2072] diagnoses the corner-edge cascade, added to [#1968]'s After, [#1968] unblocked; the B-or-C choice returns to the user with its measurement (row: CR triage).
- 2026-11-14 headless: [#2072] done, no code change: 224 of 251 splits on edge x=10, y=0 come from rejected facet circumcentres within about 1e-4 mm of the edge, 27 from `split_crossed`, 0 from an existing node; a cap of 6000 still runs away. CR [#2073] (CR [#1964] B, a ratio constant) parks [#1968]; escalated as [#2074] (row: CR triage is the orchestrator's, but a Core tolerance and CR [#1964]'s options B and C are the user's).
- 2026-11-14 [#2074] (user): accept
- 2026-11-14 headless: CR [#2073] accepted through [#2074] (CR [#1964] B, the user's): fix item [#2075] (the ratio constant, the spec amendment, the bound in `refine.rs`) added to [#1968]'s After, [#1968] unblocked; [#1968] then lands stash@{0}'s `flatten` and `locate` start (row: CR triage; a Core tolerance and plan scope, the user's, on [#2074]).
- 2026-11-15 [#2103] (user): accept
- 2026-11-15 headless: CR [#2102] accepted through [#2103] (option A, the user's): [#1968] re-scoped without the prism criterion (it lands stash@{0}'s `flatten`, the `committed` flatten and the `split_at` scan), unblocked; diagnosis item [#2104] runs after it and [#1878] runs after [#2104]; the fix item is placed after [#1968], not before it, because the answer lands [#1968] first (row: CR triage; changing an acceptance test, the user's, on [#2103]).
- 2026-11-15 headless: [#2104] done, no code change: 1582 of 1688 boundary Steiner points come from queued subfacet encroachment (`take_facet`); all 1576 recorded encroachers are wall nodes coplanar with the subfacet (relative height <= 3.6e-11) inside its in-plane circle, 990 the opposite vertex of an edge-adjacent wall triangle; plane drift ruled out (1.1e-15 mm); the sin/cos prism now ends `InvalidSurface` (bad interior tet) after 2 boundary splits. CR [#2108] (the encroachment rule flips a coplanar encroacher, not splits) parks [#1878]; escalated (row: CR triage is the orchestrator's, but an approved spec, a Core tolerance and the prisms' place in M2 are the user's).
- 2026-11-15 headless: CR [#2109] accepted ([#1789]'s worker: `fixture_solids_refine` never finishes on `triplet_barrel`, 28 min CPU-bound in `refine`, no `NodeCap`, no panic); diagnosis item [#2110] added to M2, [#1789] After it and unblocked; the fix item is scoped from its measurement (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-15 [#2112] (user): accept
- 2026-11-15 headless: CR [#2108] accepted through [#2112] (option A, the user's): fix item [#2113] (coplanar encroacher flips over its patch, then a recheck; spec E4-08 step 4) added to M2 before [#1878], [#1878] After it and unblocked (row: CR triage; an approved spec, a Core tolerance and M2 scope, the user's, on [#2112]).
- 2026-11-15 headless: [#2110] done, no code change: `triplet_barrel` is no livelock but grows without converging (13588 nodes at 900 s against Gmsh's 8672, ~10 nodes/s late) at O(mesh) cost per attempt (`insert_on_walls` ~55%, `Complex::subsegments` rebuilt per split ~20%); Cooke Lens 1 alone ends `NodeCap { nodes: 5329, max_nodes: 5328 }` in 17 s (release) and 312 s (debug), queues still full, no `orient3d` panic. Fix item [#2116] (local per-attempt cost) added to M2; [#1789] After [#2113] and [#2116] (row: Split, CR triage, commit order, wave dispatch). Lens 1 at the cap fires kill row AB / R6 (armed since CR [#1943]; CR [#2108] is a CR on the encroachment rule): escalated, the answer is the user's (row: deviating from this roadmap, the user's).
- 2026-11-16 [#2117] (user): continue
- 2026-11-16 headless: [#2116] done: the subsegment and wall sets are kept on `Complex` and `insert_on_walls_with` finds its tets by adjacency; `triplet_barrel` (release) reaches 8402 nodes at 30 s ([#2110]: ~150 s) and 16489 at 900 s ([#2110]: 13588), still growing, so the cascade remains, not the cost; the worker names whole-mesh scans still left (`flatten`'s `interior_edges`, `split_at`'s tet scan, the patch lookups) (row: wave dispatch, commit order).
- 2026-11-16 headless: [#2113]'s worker returned CR [#2119]: `recover` snaps wall nodes onto their plane, so a coplanar encroacher can only be a rounding-flat sliver, and on a convex hull wall `flatten` cannot flip it (0 flips on a pyramid fixture); proposed: classify [#2104]'s encroachers before the fix. [#2113] parked on it; escalated, because it reorders the user's option A on [#2112] (row: CR triage is the orchestrator's, but plan scope and an approved spec are the user's).
- 2026-11-16 [#2120] (user): accept
- 2026-11-16 headless: CR [#2119] accepted through [#2120] (option (c), the user's): diagnosis item [#2122] (classify the hex prism coplanar encroachers, no code change) added to M2; [#2113] After it and unblocked, re-scoped from its count (row: CR triage; plan scope and an approved spec, the user's, on [#2120]).
- 2026-11-16 headless: [#2122] done, no code change: of 1534 split encroachers on `hex_prism_refines` 0 are exactly coplanar (all rounding-flat, all own-patch nodes); 964 have a hull wall pair, where `flatten_edge` flips 0 (305 misjudged by a rounding-flat `off` node, 562 refused by `swap_edge`'s missing ring-3 branch, 56 skipped by a duplicate patch triangle `flatten` leaves); 570 have no wall pair. CR [#2134] (a duplicate-triangle fix, [#2113] re-scoped to the `off`-node and ring-3 hull flips, a diagnosis of the 570) parks [#2113]; escalated (row: CR triage is the orchestrator's, but plan scope and an approved spec are the user's).
- 2026-11-16 [#2135] (user): accept
- 2026-11-16 headless: CR [#2134] accepted through [#2135] (the user's): [#2141] (`flatten` refuses a non-convex quad) added to M2 before [#2113]; [#2113] re-scoped to the largest-absolute-`orient3d` `off` node, the ring-3 hull flip and flatten-then-retest, its coplanarity trigger dropped, and unblocked; [#2142] (diagnose the 570 encroachers with no wall pair) added after it and to [#1878]'s After (row: CR triage; plan scope and an approved spec, the user's, on [#2135]).
- 2026-11-16 [#2145] (user): accept
- 2026-11-16 headless: CR [#2144] accepted through [#2145] (option A, the user's): [#2141] re-scoped to a diagnosis with no code change (the first step that folds a patch fan before `flatten`) and unblocked; [#2113] stays After it (row: CR triage; plan scope, the user's, on [#2145]).
- 2026-11-17 headless: [#2141] done, no code change: the first reversed patch triangle on `hex_prism_refines` is written by `flatten` (`flatten_edge`'s `flip_diagonal`), not before it: at Steiner node 63 (degree 3, patch "side", from `split_subfacet`) it flips edge 60-63 to 37-61 across a quad reflex at 63 (63 inside triangle 60, 37, 61; the `off` node and the circle test pass, `swap_edge` accepts), writing `[61,63,37]` beside `[63,37,61]`; later nodes (395, 1034, 1595..1620) show non-positive patch triangles at `committed` entry from `insert` or `split_at`, not diagnosed. Fix item [#2154] (the convex quad guard, CR [#2134] item 1) added to M2 after [#2141] and to [#2113]'s After; its prism rerun measures the pre-`flatten` folds (row: CR triage, commit order; the guard is the fix the user accepted on [#2135], measured first on [#2145]).
- 2026-11-17 headless: CR [#2155] accepted: [#2154]'s test moves to `refine.rs`'s tests (Files gain `crates/rumi-mesh-tet/src/refine.rs`, tests only), because no inline `restore.rs` fixture goes red (about 40k randomised fans; `recover` splits non-coplanar fans, the 3D flip refuses reflex ones); the worker's test is red without the guard and green with it; [#2154] re-dispatched (row: CR triage; no invariant, ADR or acceptance test touched).
- 2026-11-17 headless: [#2113]'s worker returned CR [#2156]: the ring-3 hull branch of `swap_edge` (CR [#2134] item 2) always folds the convex hull, so `flip.rs`'s `hull_stays_convex` refuses it (two tests pin that), and with the guard waived the exact hex prism panics in `locate.rs:22`; the largest-\|orient3d\| `off` pick works. Proposed: (a) drop the ring-3 branch and keep the `off` fix and flatten-then-retest. [#2113] parked on it, no change kept; escalated as [#2157], because it narrows the user's acceptance on [#2135] (row: CR triage is the orchestrator's, but plan scope and an approved spec are the user's).
- 2026-11-18 [#2157] (user):

  reject d, with a study before any further fix.

  1. The prisms leave M2 (CR #2156 option d, CR #2134 option b). #2113 and #2142 close as superseded by the study below. #1878 goes to the roadmap Backlog, trigger: the study's CR; both prism tests stay ignored for #1878. #1789 no longer waits on #2113.

  2. No new fix or diagnosis item on the encroachment rule, the in-plane flips or the restoring step until the study's CR is decided. #1789 runs After the study.

  3. New M2 work: a study, as #1598 was for plan #1310 (a spike: no production code, scratch code outside the tree; split into items as needed). Question: how should `refine` represent walls whose nodes are coplanar only to rounding, so that a node of a subfacet's own patch never causes a split? Spec E4-08 step 1 assumes "a patch is exactly coplanar"; #2122 measured 0 of 4488 encroachers exactly coplanar, and all 4488 were nodes of the subfacet's own patch.
     - a. Ledger first: one table of every measurement and every refuted fix in M2 (#2072, #2104, #2110, #2116, #2119, #2122, #2141, #2154, #2156), so no later item proposes what is already ruled out. CR #2119 had recorded the hull fold that CR #2134 then proposed.
     - b. Measure O3's own solids, which no item has classified: on `triplet_barrel` and Cooke Lens 1 (release, each run bounded at 900 s), class each boundary Steiner point by the rule that placed it and by its encroacher (own-patch node, other-patch node, rejected circumcentre; planar multi-triangle patch or single-triangle patch). Say whether the hex prism's cascade is theirs.
     - c. Probe candidates in scratch on the exact hex prism, `triplet_barrel` and Cooke Lens 1, one prototype each, reporting each run's outcome and node count: (i) a node of the subfacet's own patch never encroaches it; (ii) (i) plus moving the wall pair onto the sliver's two inner faces, so the sliver is exterior and carved (CR #2156 option c: name the check it breaks, with the failing output); (iii) the store inside a bounding box, so no wall lies on the convex hull, to test whether the ring-3 case becomes an ordinary 3-2 flip; (iv) Shewchuk 1998's facet triangulations kept as separate 2D Delaunay triangulations (literature and cost only, if not prototyped). Another candidate may be added with its reason.
     - d. Literature: how Shewchuk 1998 and Cheng, Dey and Shewchuk 2012 ch. 8 treat coplanar facet vertices and facets on the convex hull, with sections cited.
     - Output: `agent_docs/knowledge/14-refinement-planar-walls-study.md`, indexed, and a `cr` naming one design worded as spec E4-08 would word it, with its scratch numbers on the three inputs, or stating that none was found.

  4. Bring the study's CR to me together with kill row AB / R6: the terms of #2117 are met (#2116 landed and the barrel still grows; #2113 cannot be built). If no candidate ends all three inputs under their caps in scratch, recommend `keep gmsh`.

- 2026-11-18 headless: [#2157] applied as CR [#2156] rejected (its first word `reject`): [#2156] labelled `cr:rejected`; [#2113] and [#2142] closed as superseded and out of the table and PR body; [#1878] off M2 and its `Closes` line, on the roadmap Backlog as E4-15 (trigger: the study's CR); the study split into [#2217] (ledger), [#2218] (literature), [#2219] (O3's solids), [#2220] (probes, conclusion, the study's CR draft), in that order; [#1789] After [#2220] instead of [#2113], and runs only once the study's CR is decided; [#2220]'s CR goes to the user with kill row AB / R6 ([#2117]'s terms met) (row: CR triage; the split is the user's study, item 3: "split into items as needed").
- 2026-11-18 [#2230] (user):
  accept

  1. The kill fires for boundary-splitting refinement ([#1774] split) on rumi-mesh-surf's current surface. It is not ADR-0005's verdict; ADR-0005 stays proposed.
  2. Plan [#1772] ends: [#1789] records the finding. [#2222] and E4-15 ([#1878]) stay in the Backlog.
  3. Next, through /roadmap: a scratch spike on a frozen boundary with a quality surface mesh (Gmsh 2D surfaces as input; hex prism, triplet_barrel, Cooke Lens 1, one triplet lens), with its kill criterion and an item cap fixed before the run.
- 2026-11-18 headless: CR [#2229] accepted through [#2230] (its first word `accept`): labelled `cr:accepted`, `Closes [#2229]` in the PR body; no fix item, so [#1789] is re-scoped to record the finding (the O3 test stays ignored, its reason naming [#2233], filed for it; the measured line and the kill in the README; Lens 1's surface as a quirk); CR [#2229]'s "also noticed" `take_tet` drop filed as backlog [#2234]; [#2222] and E4-15 stay in the Backlog; the next spike is `/roadmap`'s (row: CR triage; the plan's end and the kill, the user's, on [#2230]).
- 2026-11-18 headless: review M2 round 1 (code-reviewer, claude-opus-5-5; range b2fc8f6..826b339): 3 blocking, 4 backlog. CRs [#2238] (`committed` keeps stale subsegment sets and planes after `flatten`'s same-tag diagonal swap, measured on Cooke Lens 2), [#2239] (README and `NotDelaunay` rustdoc predate the restoring step) and [#2240] (the hex prism tests' ignore reasons) accepted by the orchestrator (row: Split, CR triage, commit order, wave dispatch): each keeps every invariant ([#2240] changes only `#[ignore]` reason strings); fix items [#2243], [#2244], [#2245]. Backlog [#2241] (`split_crossed`'s ratio: code or spec, a choice) and [#2242] (whole-mesh work per split) stay plain issues.
- 2026-11-18 headless: backlog [#2246] into M2 (row: milestone acceptance within the plan): review finding 6, one patch lookup in `split_at`, small and in a file M2 changed.
- 2026-11-18 headless: backlog [#2247] into M2 (row: milestone acceptance within the plan): review finding 7, two stale comments in files M2 changed.
- 2026-11-18 headless: review M2 round 2 (code-reviewer, claude-opus-5-5; range 826b339..704abc7): 3 blocking, 2 backlog. Finding 1: the sin/cos prism's new ignore reason says `NodeCap 2001` but it ends in `InvalidSurface`; CR [#2240] is still open after its fix, a dispute escalated to the user. Finding 2 filed as CR [#2248] (the `exc_segs` remap in `committed` is unreachable), accepted by the orchestrator (row: Split, CR triage, commit order, wave dispatch): it keeps every invariant; fix item [#2250]. Finding 3 is backlog [#2249] (the per-split patch clone, beside [#2242]).
- 2026-11-18 headless: backlog [#2251] into M2 (row: milestone acceptance within the plan): review finding 4, two stale field docs in `subdivide.rs`, a file M2 changed.
- 2026-11-19 [#2257] (user): accept
- 2026-11-19 CR [#2240] (user, [#2257]): accept. Fix item [#2261] in M2 (the sin/cos prism's ignore reason); plan row [#2245] corrected.
- 2026-11-19 headless: review M2 round 3 (code-reviewer, claude-opus-5-5; range 704abc7..7887f06): 1 blocking, 1 backlog; carried CRs resolved, [#2156] holds. Finding 1 filed as CR [#2263] (`debug_assert!` on a cfg'd snapshot breaks release builds), accepted by the orchestrator (row: Split, CR triage, commit order, wave dispatch): it keeps every invariant; fix item [#2265]. Its gate follow-up, a release build in `scripts/check.sh` (Core), is backlog [#2264].
- 2026-11-19 headless: backlog [#2266] into M2 (row: milestone acceptance within the plan): review finding 2, a no-op sort in the test [#2250] added to `refine.rs`.
- 2026-11-19 headless: [#2266] committed before [#2265] (row: Split, CR triage, commit order, wave dispatch): the pre-commit hook needs a new inline test beside [#2265]'s source fix, and no test can see a release compile error, so [#2265] adds a property test over every queue step on the bent prism.
- 2026-11-19 headless: review M2 round 4 (code-reviewer, claude-opus-5-5; range 7887f06..9dd69d0): 1 blocking, 0 backlog; carried CRs resolved, [#2156] holds. Finding 1 filed as CR [#2267] ([#2265]'s new test never reaches the swap its oracle line claims), accepted by the orchestrator (row: Split, CR triage, commit order, wave dispatch): it keeps every invariant; fix item [#2268].
- 2026-11-19 headless: review M2 round 5 (code-reviewer, claude-opus-5-5; range 9dd69d0..ac7a254): 0 blocking, nothing pulled in; M2 ticked.
- 2026-11-19 headless: M2 accepted (row: milestone acceptance within the plan): O3's oracles are machine (`property`, `fixture`); its test stays ignored for [#2233] by the user's kill decision on [#2230], and M2 records that finding.
- 2026-11-19 [#2274] (user): main
- 2026-11-19 headless: Plan end catch-up redone with the #2274 resolution (main's roadmap whole, quirks from both sides); `catchup.sh check` flagged the roadmap again and was overridden by that answer. Review M2 round 6 (code-reviewer, claude-opus-5-5; range ac7a254..124a19c, the local merge): 2 blocking, 1 backlog. The merge is red: main's AG (plan #2171) moved the Cooke `recover` counts (Lens 1 795 -> 804), so `cooke_lens_1_is_restored` fails. Finding 1 filed as CR #2300 (pinned counts, a test change) and finding 2 as CR #2301 (plan Baseline and spec E4-08 Facts), both escalated to the user (#2303, #2304). The merge was not pushed; it is held on MacMini2's local ref `catchup/1772-124a19c`.
- 2026-11-19 headless: backlog #2302 left out of M2 (row: milestone acceptance within the plan): its quirks line records a count that exists only after the merge CR #2300 waits on.
- 2026-11-19 [#2303] (user): accept
- 2026-11-19 [#2304] (user): accept
- 2026-11-19 CR [#2300] (user, [#2303]): accept. Fix item [#2305] in M2.
- 2026-11-19 CR [#2301] (user, [#2304]): accept. Fix item [#2306] in M2.
- 2026-11-19 headless: M2 unticked for [#2305] and [#2306], and both run on the catch-up merge of `origin/main` (the [#2274] resolution, redone on the plan head), pushed with them as one gate, since the merge alone is red (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-19 headless: review M2 round 7 (code-reviewer, claude-opus-5-5; range 124a19c..1d69860): 0 blocking, 1 backlog; carried CRs resolved, [#2156] holds.
- 2026-11-19 headless: backlog [#2307] into M2 (row: milestone acceptance within the plan): review finding 1, the post-merge notes cite ffb14ed instead of the merge 6d41af0, in files M2 changed.
- 2026-11-19 headless: review M2 round 8 (code-reviewer, claude-opus-5-5; range 1d69860..b899af9): 0 blocking, nothing pulled in; M2 ticked again.
- 2026-11-19 headless: M2 accepted (row: milestone acceptance within the plan): O3's oracles are machine; [#2305] and [#2306] changed only the Cooke pins and dated notes after main's AG merge. ADR-0046 is `proposed`; the PR needs `tests-changed-approved` for it (ADR-0011).
- 2026-11-20 [#2308] (user): retry
- 2026-11-20 course check M2 triggered (user, [#2310]): continue
- 2026-11-20 [#2311] (user): retry
- 2026-11-20 headless: CLAUDE.md commands re-verified on MacMini2 at 02405e9: full `scripts/check.sh` green on the clean tree; `core.hooksPath` is `.githooks`; cargo-deny 0.20.2, `uv` 0.13.4, the Gmsh venv (gmsh 4.15.2) and `tools/oracle-calculix/.conda/bin/ccx` present; `rumi tools` lists the tools with their schemas; the `rumi-mcp-mesh`, `rumi-mcp-thermal` and `rumi-mcp-structural` binaries exist; `setup.sh`, `push.sh`, `docs-only.sh`, `mass.py` and `docs/agent-guide.md` are where `CLAUDE.md` says; `.env` is gitignored.
- 2026-11-20 headless: course check M2 already ran (the `triggered` line above, logged after the tick); `course.sh due` prints nothing.
- 2026-11-20 headless: plan done; roadmap row AB marked done.
- 2026-11-20 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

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
[#1779]: https://github.com/ELEOptics/rumi/issues/1779
[#1780]: https://github.com/ELEOptics/rumi/issues/1780
[#1781]: https://github.com/ELEOptics/rumi/issues/1781
[#1782]: https://github.com/ELEOptics/rumi/issues/1782
[#1783]: https://github.com/ELEOptics/rumi/issues/1783
[#1784]: https://github.com/ELEOptics/rumi/issues/1784
[#1785]: https://github.com/ELEOptics/rumi/issues/1785
[#1786]: https://github.com/ELEOptics/rumi/issues/1786
[#1787]: https://github.com/ELEOptics/rumi/issues/1787
[#1788]: https://github.com/ELEOptics/rumi/issues/1788
[#1789]: https://github.com/ELEOptics/rumi/issues/1789
[#1801]: https://github.com/ELEOptics/rumi/issues/1801
[#1812]: https://github.com/ELEOptics/rumi/issues/1812
[#1813]: https://github.com/ELEOptics/rumi/issues/1813
[#1820]: https://github.com/ELEOptics/rumi/issues/1820
[#1821]: https://github.com/ELEOptics/rumi/issues/1821
[#1822]: https://github.com/ELEOptics/rumi/issues/1822
[#1823]: https://github.com/ELEOptics/rumi/issues/1823
[#1824]: https://github.com/ELEOptics/rumi/issues/1824
[#1825]: https://github.com/ELEOptics/rumi/issues/1825
[#1826]: https://github.com/ELEOptics/rumi/issues/1826
[#1827]: https://github.com/ELEOptics/rumi/issues/1827
[#1828]: https://github.com/ELEOptics/rumi/issues/1828
[#1829]: https://github.com/ELEOptics/rumi/issues/1829
[#1830]: https://github.com/ELEOptics/rumi/issues/1830
[#1831]: https://github.com/ELEOptics/rumi/issues/1831
[#1832]: https://github.com/ELEOptics/rumi/issues/1832
[#1833]: https://github.com/ELEOptics/rumi/issues/1833
[#1834]: https://github.com/ELEOptics/rumi/issues/1834
[#1835]: https://github.com/ELEOptics/rumi/issues/1835
[#1836]: https://github.com/ELEOptics/rumi/issues/1836
[#1847]: https://github.com/ELEOptics/rumi/issues/1847
[#1848]: https://github.com/ELEOptics/rumi/issues/1848
[#1851]: https://github.com/ELEOptics/rumi/issues/1851
[#1859]: https://github.com/ELEOptics/rumi/issues/1859
[#1861]: https://github.com/ELEOptics/rumi/issues/1861
[#1862]: https://github.com/ELEOptics/rumi/issues/1862
[#1869]: https://github.com/ELEOptics/rumi/issues/1869
[#1870]: https://github.com/ELEOptics/rumi/issues/1870
[#1872]: https://github.com/ELEOptics/rumi/issues/1872
[#1873]: https://github.com/ELEOptics/rumi/issues/1873
[#1878]: https://github.com/ELEOptics/rumi/issues/1878
[#1895]: https://github.com/ELEOptics/rumi/issues/1895
[#1896]: https://github.com/ELEOptics/rumi/issues/1896
[#1897]: https://github.com/ELEOptics/rumi/issues/1897
[#1898]: https://github.com/ELEOptics/rumi/issues/1898
[#1899]: https://github.com/ELEOptics/rumi/issues/1899
[#1900]: https://github.com/ELEOptics/rumi/issues/1900
[#1901]: https://github.com/ELEOptics/rumi/issues/1901
[#1902]: https://github.com/ELEOptics/rumi/issues/1902
[#1903]: https://github.com/ELEOptics/rumi/issues/1903
[#1904]: https://github.com/ELEOptics/rumi/issues/1904
[#1905]: https://github.com/ELEOptics/rumi/issues/1905
[#1906]: https://github.com/ELEOptics/rumi/issues/1906
[#1907]: https://github.com/ELEOptics/rumi/issues/1907
[#1909]: https://github.com/ELEOptics/rumi/issues/1909
[#1910]: https://github.com/ELEOptics/rumi/issues/1910
[#1911]: https://github.com/ELEOptics/rumi/issues/1911
[#1912]: https://github.com/ELEOptics/rumi/issues/1912
[#1913]: https://github.com/ELEOptics/rumi/issues/1913
[#1925]: https://github.com/ELEOptics/rumi/issues/1925
[#1926]: https://github.com/ELEOptics/rumi/issues/1926
[#1927]: https://github.com/ELEOptics/rumi/issues/1927
[#1929]: https://github.com/ELEOptics/rumi/issues/1929
[#1937]: https://github.com/ELEOptics/rumi/issues/1937
[#1938]: https://github.com/ELEOptics/rumi/issues/1938
[#1939]: https://github.com/ELEOptics/rumi/issues/1939
[#1940]: https://github.com/ELEOptics/rumi/issues/1940
[#1943]: https://github.com/ELEOptics/rumi/issues/1943
[#1944]: https://github.com/ELEOptics/rumi/issues/1944
[#1950]: https://github.com/ELEOptics/rumi/issues/1950
[#1951]: https://github.com/ELEOptics/rumi/issues/1951
[#1959]: https://github.com/ELEOptics/rumi/issues/1959
[#1960]: https://github.com/ELEOptics/rumi/issues/1960
[#1961]: https://github.com/ELEOptics/rumi/issues/1961
[#1964]: https://github.com/ELEOptics/rumi/issues/1964
[#1965]: https://github.com/ELEOptics/rumi/issues/1965
[#1966]: https://github.com/ELEOptics/rumi/issues/1966
[#1967]: https://github.com/ELEOptics/rumi/issues/1967
[#1968]: https://github.com/ELEOptics/rumi/issues/1968
[#1976]: https://github.com/ELEOptics/rumi/issues/1976
[#1977]: https://github.com/ELEOptics/rumi/issues/1977
[#1986]: https://github.com/ELEOptics/rumi/issues/1986
[#1987]: https://github.com/ELEOptics/rumi/issues/1987
[#1988]: https://github.com/ELEOptics/rumi/issues/1988
[#1989]: https://github.com/ELEOptics/rumi/issues/1989
[#1990]: https://github.com/ELEOptics/rumi/issues/1990
[#1991]: https://github.com/ELEOptics/rumi/issues/1991
[#1992]: https://github.com/ELEOptics/rumi/issues/1992
[#1993]: https://github.com/ELEOptics/rumi/issues/1993
[#2006]: https://github.com/ELEOptics/rumi/issues/2006
[#2009]: https://github.com/ELEOptics/rumi/issues/2009
[#2010]: https://github.com/ELEOptics/rumi/issues/2010
[#2029]: https://github.com/ELEOptics/rumi/issues/2029
[#2030]: https://github.com/ELEOptics/rumi/issues/2030
[#2031]: https://github.com/ELEOptics/rumi/issues/2031
[#2072]: https://github.com/ELEOptics/rumi/issues/2072
[#2073]: https://github.com/ELEOptics/rumi/issues/2073
[#2074]: https://github.com/ELEOptics/rumi/issues/2074
[#2075]: https://github.com/ELEOptics/rumi/issues/2075
[#2102]: https://github.com/ELEOptics/rumi/issues/2102
[#2103]: https://github.com/ELEOptics/rumi/issues/2103
[#2104]: https://github.com/ELEOptics/rumi/issues/2104
[#2108]: https://github.com/ELEOptics/rumi/issues/2108
[#2109]: https://github.com/ELEOptics/rumi/issues/2109
[#2110]: https://github.com/ELEOptics/rumi/issues/2110
[#2112]: https://github.com/ELEOptics/rumi/issues/2112
[#2113]: https://github.com/ELEOptics/rumi/issues/2113
[#2116]: https://github.com/ELEOptics/rumi/issues/2116
[#2117]: https://github.com/ELEOptics/rumi/issues/2117
[#2119]: https://github.com/ELEOptics/rumi/issues/2119
[#2120]: https://github.com/ELEOptics/rumi/issues/2120
[#2122]: https://github.com/ELEOptics/rumi/issues/2122
[#2134]: https://github.com/ELEOptics/rumi/issues/2134
[#2135]: https://github.com/ELEOptics/rumi/issues/2135
[#2141]: https://github.com/ELEOptics/rumi/issues/2141
[#2142]: https://github.com/ELEOptics/rumi/issues/2142
[#2144]: https://github.com/ELEOptics/rumi/issues/2144
[#2145]: https://github.com/ELEOptics/rumi/issues/2145
[#2154]: https://github.com/ELEOptics/rumi/issues/2154
[#2155]: https://github.com/ELEOptics/rumi/issues/2155
[#2156]: https://github.com/ELEOptics/rumi/issues/2156
[#2157]: https://github.com/ELEOptics/rumi/issues/2157
[#2171]: https://github.com/ELEOptics/rumi/issues/2171
[#2217]: https://github.com/ELEOptics/rumi/issues/2217
[#2218]: https://github.com/ELEOptics/rumi/issues/2218
[#2219]: https://github.com/ELEOptics/rumi/issues/2219
[#2220]: https://github.com/ELEOptics/rumi/issues/2220
[#2222]: https://github.com/ELEOptics/rumi/issues/2222
[#2229]: https://github.com/ELEOptics/rumi/issues/2229
[#2230]: https://github.com/ELEOptics/rumi/issues/2230
[#2233]: https://github.com/ELEOptics/rumi/issues/2233
[#2234]: https://github.com/ELEOptics/rumi/issues/2234
[#2238]: https://github.com/ELEOptics/rumi/issues/2238
[#2239]: https://github.com/ELEOptics/rumi/issues/2239
[#2240]: https://github.com/ELEOptics/rumi/issues/2240
[#2241]: https://github.com/ELEOptics/rumi/issues/2241
[#2242]: https://github.com/ELEOptics/rumi/issues/2242
[#2243]: https://github.com/ELEOptics/rumi/issues/2243
[#2244]: https://github.com/ELEOptics/rumi/issues/2244
[#2245]: https://github.com/ELEOptics/rumi/issues/2245
[#2246]: https://github.com/ELEOptics/rumi/issues/2246
[#2247]: https://github.com/ELEOptics/rumi/issues/2247
[#2248]: https://github.com/ELEOptics/rumi/issues/2248
[#2249]: https://github.com/ELEOptics/rumi/issues/2249
[#2250]: https://github.com/ELEOptics/rumi/issues/2250
[#2251]: https://github.com/ELEOptics/rumi/issues/2251
[#2257]: https://github.com/ELEOptics/rumi/issues/2257
[#2261]: https://github.com/ELEOptics/rumi/issues/2261
[#2263]: https://github.com/ELEOptics/rumi/issues/2263
[#2264]: https://github.com/ELEOptics/rumi/issues/2264
[#2265]: https://github.com/ELEOptics/rumi/issues/2265
[#2266]: https://github.com/ELEOptics/rumi/issues/2266
[#2267]: https://github.com/ELEOptics/rumi/issues/2267
[#2268]: https://github.com/ELEOptics/rumi/issues/2268
[#2274]: https://github.com/ELEOptics/rumi/issues/2274
[#2300]: https://github.com/ELEOptics/rumi/issues/2300
[#2301]: https://github.com/ELEOptics/rumi/issues/2301
[#2303]: https://github.com/ELEOptics/rumi/issues/2303
[#2304]: https://github.com/ELEOptics/rumi/issues/2304
[#2305]: https://github.com/ELEOptics/rumi/issues/2305
[#2306]: https://github.com/ELEOptics/rumi/issues/2306
[#2307]: https://github.com/ELEOptics/rumi/issues/2307
[#2308]: https://github.com/ELEOptics/rumi/issues/2308
[#2310]: https://github.com/ELEOptics/rumi/issues/2310
[#2311]: https://github.com/ELEOptics/rumi/issues/2311
