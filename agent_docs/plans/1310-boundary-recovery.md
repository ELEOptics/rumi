# Plan [#1310]: Boundary recovery

Status: approved 2026-10-29
Branch: `plan/1310-boundary-recovery` PR: [#1323] Depends on: none Roadmap: `agent_docs/roadmap.md`, row W

## Problem

The in-house volume mesher (R6, ADR-0005) has its two ends but not the middle. `rumi_mesh_surf::mesh` gives a closed,
outward surface per solid (plan [#1077]), and `rumi_mesh_tet::tetrahedralize` gives the Delaunay tetrahedralization of
a point set (plan [#1220]), but nothing turns one into a volume mesh of the other. The Delaunay tets of a surface's nodes
fill the convex hull and can miss surface edges and triangles. This row recovers every surface triangle (by flips,
and by Steiner points where the policy allows them), carves away the tets outside the surface, and tags the boundary.
"Volume mesher" then has a conforming tet mesh of each fixture solid to refine (E4-07).

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The E4-07 spec, with its Steiner policy, is approved | given `agent_docs/specs/E4-07-boundary-recovery.md` / when the user reads it on its issue / then the user approves it (ADR-0012) | `user` approval on the spec's issue | the spec issue's approval comment |
| O2 | The bar recovers with no Steiner point | given `bar.step` read at `IMPORT_BOOLEAN` and meshed by `rumi_mesh_surf::mesh` with `Params::default()` / when `rumi_mesh_tet::recover` / then the `VolumeMesh` passes every check in `Check::ALL`, its `boundary` equals the surface's `boundary` (same tags, same triangles as node-index sets, the surface's nodes kept at their indices), and the Steiner list is empty | `property` the definition of a tetrahedralization of a closed surface (Cheng, Dey and Shewchuk 2012, ch. 5: positively oriented, conforming tets whose skin is exactly the surface fill its volume) with `rumi-validate`'s checkers (watertightness: the skin is exactly the tagged boundary); `fixture` `fixtures/step/bar.step` (`bar.geo`) | `crates/rumi-mesh-tet/tests/recovery.rs::bar_recovers_without_steiner_points` |
| O3 | Every `triplet.step` solid and every Cooke solid recovers under the policy | given each solid of `triplet.step` (`IMPORT_BOOLEAN`) and of `Cooke Triplet Barrel Demo.step` (`IMPORT_COOKE`), meshed as in O2, with the `brep:<i>` key of the face nearest each `faces.json` probe (by `rumi_brep::query::closest_point`, over every solid of the model) renamed to its `opt:<k>`, and every `opt:` tag protected / when `recover` / then the mesh passes `Check::ALL`; its `boundary` equals the input surface refined by the reported Steiner points, replayed in report order (each input triangle either kept, or replaced under the same tag by the triangles the test helper's closed-form split at the reported points gives); every reported Steiner point is a mesh node at the chord midpoint of an input edge (or of an edge already split), under the tag it reports, on a protected tag only as the last resort (ADR-0033, CR [#1443]) | `property` as O2; `fixture` `fixtures/step/triplet.faces.json` and `Cooke Triplet Barrel Demo.faces.json` (recorded probe points, ADR-0023) for the `opt:` faces | `crates/rumi-mesh-tet/tests/recovery.rs::{triplet_solids_recover_under_the_policy, cooke_solids_recover_under_the_policy}` |

## Non-goals

- Refinement, sizing, sliver removal, Tet10, min dihedral > 15°, the corpus and ADR-0005's verdict (E4-08–E4-12, E1-08): row "Volume mesher", next plan.
- Cross-solid conformity at the assembly's interfaces (mirroring a Steiner point onto the neighbouring solid): row "Volume mesher" (review 2026-10-29 finding 10). W recovers one solid at a time and reports each point with its coordinates and tag so that row can.
- Projecting a Steiner point onto the true surface: E4-10 (review 2026-10-29 finding 11). W puts it at the chord midpoint, on the surface mesh, within `MESH_CHORD` of the B-rep.
- Steiner points inside the volume (no tag), as a conforming Delaunay would add: the kill row's alternative (roadmap, W / R6), not W's policy.
- A Gmsh or OCCT comparison of the volume meshes: R6's `reference` is "Volume mesher"'s, read by quality and volume, never tet sets ([#1290]); the surface's volume against OCCT is T's.
- A `Mesher` implementation, a `rumi` tool or an MCP tool: no outcome needs one before refinement.
- `opt:` tags from `rumi-step` (E3-09 v2, STEP names): the tests give the `opt:` tags from `faces.json`, as the Gmsh path's tests do.
- A new `rumi-core::tolerance` constant, or the 1e9 mm coordinate bound ([#1294]): coincidence stays `COINCIDENT`, and `tolerance.rs` is plan [#1208]'s ([#1213]) until it lands (row W).
- Changing `Triangulation::insert`, so no [#1280]: a Steiner point goes in by a located split beside it.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#1290] | absorb | M1, reused as the work item: the `rumi-mesh-tet` README's Gmsh recipe checks a subset, its two "not yet measured" lines take plan [#1220]'s measured values, and `11-quirks.md` gains the entry (row W) |
| [#1294] | related | Deferred in the roadmap: needs a Core constant in `tolerance.rs`, which plan [#1208] edits |
| [#1280] | related | Deferred in the roadmap: needs the user's `tests-changed-approved` label, and W does not change `insert` |
| [#1254] | related | Deferred in the roadmap: a spec E4-06 contract change no consumer needs for speed |
| [#1122] | related | `SurfaceOrientation` refuses an inner void shell; no fixture solid has a void |
| [#94] | related | `VolumeMesh::regions` stays a per-tet `String`; W's one region changes nothing there |
| [#1208] | related | plan U (B-rep healing), on MacMini1; shares no file with this plan (its files are in `rumi-brep`, `rumi-step`, `rumi-core::tolerance`, `rumi-mesh-surf/tests/*`, `fixtures/`) |

## Constraints and assumptions

- Input: the `SurfaceMesh` `rumi_mesh_surf::mesh` returns for one solid (closed, outward, one node set across its
  faces, passing `Check::SURFACE`). No B-rep in `rumi-mesh-tet`'s API. `rumi-step`, `rumi-mesh-surf` and `rumi-brep`
  enter `crates/rumi-mesh-tet/Cargo.toml` as path dev-dependencies, for the fixtures only: no new external
  dependency, and the crate's `Cargo.toml` is not Core. The item that adds them changes `Cargo.lock`, so its
  `check.sh --fast` runs the full gate.
- Output: a `VolumeMesh` with one region, whose `boundary` carries the surface's tags. Node `i < surface.nodes.len()`
  is the surface's node `i`; Steiner points come after them, in report order.
- Steiner policy (the spec's one bundled decision, row W; amended by ADR-0033 on [#1444]): none inside the volume; on a
  protected tag only when no missing item can be split on an unprotected one; on an
  edge whose tags are all unprotected, at its chord midpoint, not projected; a missing triangle whose edges are all
  present splits one of its unprotected edges (the spec names which); each point reported with its coordinates and
  tag, in insertion order. The caller names the protected tags, and the tests protect every `opt:` tag.
- A Steiner point goes in by a located split (1-4, 2-6 or n-2n, located by `locate`) that keeps every other facet,
  never by Bowyer–Watson `insert`, whose cavity would remove recovered facets.
- `rumi-step` sets no face tags and `Brep` has no tag setter, so the surface tags are `brep:<i>` (ADR-0032). The tests
  rename the key of the face nearest each `faces.json` probe to its `opt:<k>` after meshing. The Cooke's
  `faces.json` has `opt:0`, `opt:1`, `opt:4` and `opt:5` only (Lens 2 dropped on the Gmsh path, [#696]), so Lens 2's
  optical faces stay `brep:<i>` and unprotected. That follows the fixture's oracle; it is not a gap in the policy.
- Every topological decision goes through `rumi-predicates` (ADR-0007): a segment against a facet, a flip's validity
  and a ghost tet's validity (its facet `Negative` against the live vertex across it) are `orient3d` signs. A new
  predicate, if the spec needs one, is an additive Core change by CR (row W).
- No new tolerance constant: coincidence is `COINCIDENT` (row W).
- The bar's eight corners are cospherical and on the hull, so its Delaunay face diagonals are `insphere_sos`'s choice
  and need not match the surface mesher's: the bar exercises hull flips (a 4-4 with two ghost tets) and no Steiner point.
- Sizing: rows of V's shape ran about four times their planned items (roadmap, Facts for later rows); 12 items are
  planned, about 40 issues budgeted, and milestones split before the row does.

## Decisions

- Relies on ADR-0002 (clean room: Si 2015, the paper only, since TetGen is AGPL), ADR-0005 (`proposed`; its verdict stays
  with "Volume mesher"), ADR-0007 (exact predicates), ADR-0009 (no bare `f64` in public signatures), ADR-0012 (spec
  E4-07 approved on its issue before the recovery items), ADR-0014 (rumi knows no optics: the protected tags are the
  caller's, and the crate matches no `opt:` prefix), ADR-0023 (the `opt:` tags), ADR-0026 (the debug hook once per call),
  ADR-0032 (`brep:<i>` tags).
- No new ADR: the Steiner policy is the spec's bundled decision (row W), approved with it. Amended: ADR-0033 (CR [#1443],
  the user on [#1444], option b) makes a protected tag the Steiner step's last resort.
- Core changes (approved with this plan):
  - `agent_docs/specs/E4-07-boundary-recovery.md`, new; the user approves it on its issue.
  - Nothing else. A new predicate the spec cannot do without comes by CR (row W).

## Milestones

### M1: Spec and walking skeleton: the bar ✅ done 2026-10-29 GitHub: `P1310 M1: Spec and the bar`

Demo: the approved spec on its issue; `cargo test -p rumi-mesh-tet --test recovery bar_recovers_without_steiner_points`
green: the bar's surface tetrahedralized, every face recovered by flips, the outside carved, six tags on the boundary,
no Steiner point. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1311] | [SPEC] E4-07: `agent_docs/specs/E4-07-boundary-recovery.md` from `TEMPLATE.md` (Si 2015; Cheng, Dey and Shewchuk 2012 ch. 5): build the Delaunay store of the surface nodes (`tetrahedralize`'s refusals, seed and insertion, kept as a `Triangulation`); recover each surface edge, then each surface triangle, by flips (2-3, 3-2, 4-4; the validity rule for ghost tets); Steiner points under the policy (Constraints), inserted by a located split; carve the tets outside the recovered surface from the ghost shell; map each boundary facet to its tag; report the Steiner points in insertion order. It names the entry point, its error variants (an unrecoverable edge or triangle names its tag), the flip bound, the node order and the debug hook (once per call); `07-references.md`'s Cheng, Dey and Shewchuk and Si 2015 lines gain the sections the spec's steps cite | forced (`CLAUDE.md`, Workflow: a `[SPEC]` item writes the spec first; the user approves it on its issue, ADR-0012) | `agent_docs/specs/E4-07-boundary-recovery.md`, `agent_docs/knowledge/07-references.md` | `user` approval on the issue; the site build |  |
| [#1290] reuse | The `rumi-mesh-tet` README: the Gmsh recipe checks that Gmsh's set is a subset of rumi's (`theirs <= mine`) and says why (Gmsh leaves out hull tets); the "Measured line" and "Gmsh comparison result" lines take plan [#1220]'s measured values with their date (roadmap Facts: 5.4e7 tets/min on 10^5 points, MacMini2; 1048 of 1131 at 200 points, 65357 of 66410 at 10^4); `11-quirks.md` gains the Gmsh `tetrahedralize` entry | the subset check because it keeps the recipe useful as a regression cross-check; considered deleting the recipe for the Facts line, which loses the one external check on the tet set; [#1290]'s hull-volume half is dropped because Gmsh is no reference for tet sets or counts (roadmap Facts) | `crates/rumi-mesh-tet/README.md`, `agent_docs/knowledge/11-quirks.md` | none (the site build; the snippet run by hand at the demo) | none |
| [#1312] | `recover(surface: &SurfaceMesh, protected: &[&str]) -> Result<Recovered, TetError>` as the spec names it, returning `TetError::NotImplemented`; `Recovered { mesh: VolumeMesh, steiner: Vec<Steiner> }`, `Steiner { at: Point3, tag: String }`, the spec's new `TetError` variants (the enum is `#[non_exhaustive]`); `tetrahedralize` split into crate-private `delaunay(points) -> Result<Triangulation, TetError>` and `to_mesh`, so `recover` reuses the store and the hook runs once; a `recover` module; the README gains the entry point | the protected tags as a slice because tags are opaque to the crate (ADR-0014, ADR-0032) and a data list can be named in the error and the docs; considered matching the `opt:` prefix inside `rumi-mesh-tet`, which writes an optical convention into the mesher, and a `Fn(&str) -> bool` predicate (critic finding 15), which the error and report cannot show | `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/README.md` | `recover.rs` unit: a box's 8-node, 12-triangle surface returns `NotImplemented`; the existing `tetrahedralize` tests stay green | [#1311] |
| [#1313] | O2 acceptance test, skipped, and its fixture helper: dev-dependencies `rumi-step`, `rumi-mesh-surf`, `rumi-brep`; `tests/surface/mod.rs` reads a named fixture as `rumi-mesh-surf/tests/fixtures.rs` does (`IMPORT_COOKE` for the Cooke, `IMPORT_BOOLEAN` otherwise; `Params::default()`) and returns each solid's `SurfaceMesh` with the model; the boundary check (equal tag maps as node-index sets, Steiner list empty). Changes `Cargo.lock`, so the item's gate is the full gate | forced (`workflow.md`, TDD: the first item writes them skipped); a helper of W's own because plan [#1208] lists `rumi-mesh-surf/tests/*` and `gap.step` is refused by `read` (row W); considered globbing `fixtures/step/*.step`, which reaches `gap.step` | `crates/rumi-mesh-tet/Cargo.toml`, `crates/rumi-mesh-tet/tests/surface/mod.rs`, `crates/rumi-mesh-tet/tests/recovery.rs` | `bar_recovers_without_steiner_points` (ignored); helper test: the bar reads as one solid with six tags, 8 nodes and 12 triangles, every node in a triangle | [#1312] |
| [#1314] | Flips on the tet store: 2-3, 3-2 and 4-4, ghost tets included, each keeping adjacency two-sided, every finite tet `Positive` and every ghost facet `Negative` against its live vertex; `#[allow(dead_code)] mod flip;` until the carve item calls it | a 4-4 of its own because the bar's coplanar hull quad makes the composite 2-3-then-3-2's middle tet flat (`Zero`, refused); flips on the existing store because the ghost tets make hull flips ordinary; considered rebuilding a local Delaunay patch per missing edge, which needs a second store | `crates/rumi-mesh-tet/src/flip.rs`, `crates/rumi-mesh-tet/src/lib.rs` (module declaration) | `flip.rs` unit: a 2-3 on a bipyramid gives three tets around the apex edge and a 3-2 undoes it (closed form); a 4-4 on an octahedron swaps its diagonal; on the cube's 8 corners a 4-4 with two ghost tets swaps a hull face's diagonal, `is_closed()` holds and every ghost facet is `Negative` against its live vertex | [#1311] |
| [#1315] | Edge recovery: each surface edge missing from the triangulation is recovered by flipping away the facets its segment crosses (crossing by `orient3d` signs); an edge flips cannot recover is returned as missing; `dead_code` allowed until the carve item | flips first because the policy puts no Steiner point on a protected edge, so flips are the only means there; considered splitting every missing edge, which breaks the policy on protected faces | `crates/rumi-mesh-tet/src/recover.rs` | `recover.rs` unit: a five-point bipyramid whose apex edge is missing gets it by one 2-3 flip; a box's 8 corners with a fixed face triangulation have all 18 surface edges after | [#1314], [#1312] |
| [#1316] | Facet recovery: each surface triangle whose three edges are present but which is not a facet is recovered by flipping away the edges that cross it; one that flips cannot recover is returned as missing | edges then facets because Si 2015 orders them so: a missing edge leaves its facets unrecoverable by flips; considered recovering facets directly, which fails on those | `crates/rumi-mesh-tet/src/recover.rs` | `recover.rs` unit: a surface triangle crossed by one tet edge is recovered by a 3-2 flip (closed form) | [#1315] |
| [#1317] | Carve and tag: flood from the ghost shell across every facet that is not a recovered surface triangle; the tets left are the volume; `to_mesh` keeps the surface's nodes, one region, the boundary by the surface's tags, and the debug hook runs once per call; the `dead_code` allowances go; unskip O2 | a flood from the ghost shell because the recovered surface separates inside from outside and the shell is already outside; considered a point-in-solid test per tet, a ray cast per tet and a second geometric decision | `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/tests/recovery.rs` | `bar_recovers_without_steiner_points` unskipped | [#1316], [#1313] |
| [#1331] | CR \[#1330\]: the `rumi-mesh-tet` README's `recover` line says what is built (flips, carve, region `"solid"`, typed errors on a protected tag, `NotImplemented` for a Steiner point until [#1319]); the `dead_code` allowance on `mod flip;` goes | the README in its own item because [#1317]'s Files left it out; the `lib.rs` line with it because the plan's [#1317] drops every `dead_code` allowance; considered leaving both to M2's items, which leaves the README wrong at the M1 demo | `crates/rumi-mesh-tet/README.md`, `crates/rumi-mesh-tet/src/lib.rs` | none (clippy `-D warnings`, the site build) | [#1317] |
| [#1335] | CR [#1334] (review M1 round 1, finding 2): `recover.rs` calls `flip.rs`'s `orientation` and `facet`, made `pub(crate)`; `side`, `facet_of` and the inline facet extraction in `crossings` go | the `flip.rs` helpers because they came first and the flips own the store's geometry; considered moving them to `triangulation.rs`, which is outside the milestone's Files | `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/src/flip.rs` | none new: the existing unit tests and O2 stay green | [#1331] |
| [#1336] | Review M1 round 1, finding 3: `recover` refuses a surface that is not one shell (`InvalidSurface`, spec E4-07 step 1) | a `shells.len()` check before the edge count because the spec's Errors name it; considered relying on the carve, which meshes two disjoint boxes | `crates/rumi-mesh-tet/src/recover.rs` | `recover.rs` unit: two disjoint boxes, two shells, `InvalidSurface` | [#1331] |
| [#1337] | Review M1 round 1, finding 7: the edge-use count is a `BTreeMap`, so `InvalidSurface` names the least bad edge | a `BTreeMap` because the spec's step 1 names it and the error is then reproducible; considered sorting the bad edges after a `HashMap` count | `crates/rumi-mesh-tet/src/recover.rs` | `recover.rs` unit: a box with two triangles removed names the least bad edge | [#1331] |
| [#1338] | Review M1 round 1, finding 5: a `flip.rs` test that reaches the flat-or-inverted refusal (a 2-3 on an off-axis bipyramid returns false, store unchanged); the old test renamed to what it checks | a new test because the old one returns at `edge_ring == None`; considered dropping the old test, which loses the absent-edge case | `crates/rumi-mesh-tet/src/flip.rs` | `flip.rs` unit: the off-axis 2-3 is refused | [#1331] |
| [#1339] | Review M1 round 1, findings 6 and 10: the `NotImplemented` message names `recover (Steiner points)`; the crate doc, `TetError`'s doc and the README's opening and Status name `recover` | one item because both are the crate's own descriptions of E4-07; considered two items, the same two files | `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/README.md` | none (docs and a message) | [#1331] |
| [#1345] | CR [#1333] (review M1 round 1, findings 1 and 8): spec E4-07's `NotImplemented` line says `recover` returns it for a Steiner point until [#1319]; its 1e9 mm coordinate-bound line defers the assertion to [#1294] | wording only, because the user accepted the CR as two stale lines ([#1342]); considered implementing the bound, which needs a Core tolerance constant and is a Non-goal | `agent_docs/specs/E4-07-boundary-recovery.md` | none (the site build) | [#1331] |
| [#1346] | Review M1 round 2, finding 1: the comment in `flip.rs`'s `a_23_whose_apex_segment_misses_the_shared_triangle_is_refused` says node 0 is interior, so the store is four tets around it and a 2-3 on any facet they share is refused | the comment, not the test, because every shared facet of that star is refused, so the test already proves the refusal; considered selecting facet 012 explicitly, which changes a test for no stronger check | `crates/rumi-mesh-tet/src/flip.rs` | none (a comment; the test stays green) | [#1338] |

### M2: Steiner points: the triplet and the Cooke GitHub: `P1310 M2: Steiner points, triplet and Cooke`

Demo: `cargo test -p rumi-mesh-tet --test recovery -- --nocapture` all green (bar, triplet, Cooke): each solid
recovered, its Steiner points printed with coordinates and tag, none on an `opt:` face. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1318] | O3 acceptance tests, skipped: the helper renames the `brep:<i>` key of the face nearest each `faces.json` probe (by `rumi_brep::query::closest_point`, over every solid of the model) to its `opt:<k>`; the boundary check replays the reported Steiner points in order, splitting each input triangle by closed form, and compares tag maps; each test prints every solid's Steiner list | forced (`workflow.md`, TDD: the first item writes them skipped); the split in the test because an oracle is never the code under test; considered comparing triangle counts, which passes a wrong split | `crates/rumi-mesh-tet/Cargo.toml` (CR [#1358]: dev-dependency `serde_json`, so the full gate), `crates/rumi-mesh-tet/tests/surface/mod.rs`, `crates/rumi-mesh-tet/tests/recovery.rs` | `triplet_solids_recover_under_the_policy`, `cooke_solids_recover_under_the_policy` (ignored); helper test: the triplet's six probes rename six distinct keys, the Cooke's four rename four | [#1317] |
| [#1319] | Steiner points: a missing edge whose tags are all unprotected gets a node at its chord midpoint, put in by a located split (1-4, 2-6 or n-2n) that keeps every other facet, splitting the surface triangles on both sides (the halves then recovered as any other edge); a missing triangle splits the edge the spec names; a missing edge or triangle needing a point on a protected tag is the spec's typed error naming the tag; every point reported in insertion order | at the chord midpoint because the policy fixes it and it lies on the surface mesh (row W, finding 11); a located split because Bowyer–Watson's cavity would remove recovered facets; considered projecting onto the B-rep, which is E4-10's and needs the B-rep in the API | `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/src/flip.rs` | `recover.rs` unit: Schönhardt's twisted prism with every tag protected returns the typed error (closed form: no tetrahedralization without a Steiner point; Cheng, Dey and Shewchuk ch. 5); a constructed surface whose one unprotected edge no flip recovers gets one Steiner point at its midpoint, reported with its tag | [#1318] |
| [#1362] | CR [#1360], [#1361] (stale docs, from [#1319]'s worker): the `rumi-mesh-tet` README's `recover` line and `TetError::NotImplemented`'s doc say what is built: Steiner points at chord midpoints on unprotected edges by a located split, reported in insertion order; the typed errors when only protected edges are left; `NotImplemented` only past the `4 * triangles` point cap, for a missing facet | one item for both because they describe the same change; considered two items, which split one sentence across two commits | `crates/rumi-mesh-tet/README.md`, `crates/rumi-mesh-tet/src/lib.rs` | none (clippy `-D warnings`, rustdoc, the site build) | [#1319] |
| [#1365] | CR [#1364] (from [#1320]'s worker): `recover` places the chord-midpoint Steiner point of a hull chord that `place` refuses today (triplet solid 0, chord 64-319, "outside the hull"); a unit test reproduces the refusal first, then the fix follows the cause (an `f64` midpoint past a hull facet, or `place`/`locate` on a hull facet or edge), through `rumi-predicates`, no inline epsilon | reproduce first because the cause is unconfirmed and the triplet test takes 8 minutes in debug; considered fixing against the triplet directly, which leaves no fast regression test | `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/src/flip.rs`, `crates/rumi-mesh-tet/src/locate.rs` | `recover.rs` (or `flip.rs`) unit: a small surface with a missing hull edge whose chord midpoint `place` refuses today recovers with one Steiner point at that midpoint | [#1319] |
| [#1382] | CR [#1381] (from [#1320]'s second run): `recover` returns on triplet solid 0 in a debug build in minutes (today 45+ CPU minutes in `recover_edges` without returning); measure first in release with counters (outer iterations, Steiner points, flips, passes), then fix the cause: a cycle by a guard or another flip choice within the spec's bounds, slowness by an index in place of the full-tet scans and rechecking only the edges a split touched | measure first because a cycle and slowness need different fixes and the sample cannot tell them apart; considered an index straight away, which may hide a cycle behind speed | `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/src/flip.rs`, `crates/rumi-mesh-tet/src/triangulation.rs` | for a cycle, a unit on the smallest cycling surface; for slowness, none new (units and O2 green) and triplet solid 0's measured time before and after | [#1365] |
| [#1393] | CR [#1390] (from [#1386]'s diagnosis, accepted by the user on [#1391]): spec E4-07 gains `PLANAR_SNAP` (1e-9 mm), a planarize step after the surface check (per tag in string order, per axis, nodes within `PLANAR_SNAP` set to the majority value, ties to the least; indices kept), and the backstop `NoProgress { a, b, tag }` for a Steiner point within `COINCIDENT` of a node, in step 6c, Outputs and the degenerate table | the spec first because it is approved and Core, and the two code items implement its words (ADR-0012); axis-aligned only because a tilted plane has no exactly coplanar `f64` node set in general; considered snapping to a fitted plane, which reaches exact coplanarity only on axis planes anyway | `agent_docs/specs/E4-07-boundary-recovery.md` | none (the docs site build) |  |
| [#1394] | CR [#1390]: `PLANAR_SNAP` in `rumi-core::tolerance` and `recover`'s planarize step, as spec E4-07 step 1 says; the README's `recover` line | in `recover`, not the surface mesher, because the surface mesh is the input `recover` is specified on and the tests feed it as is; considered snapping in `rumi-mesh-surf` against the B-rep plane, which fixes no other surface source | `crates/rumi-core/src/tolerance.rs` (Core, accepted on [#1390]), `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/README.md` | `recover.rs` unit: an axis-aligned needle-fan face whose z values are a few ulps apart, red today, recovered with one exact z after; triplet solid 0's result with its Steiner count and time | [#1393] |
| [#1395] | CR [#1390]: a Steiner point within `COINCIDENT` of a node returns `TetError::NoProgress { a, b, tag }`, not `InvalidSurface` (spec E4-07 step 6c); `TetError`'s docs and the README | a new variant because `InvalidSurface` misnames a valid input and `TetError` is `#[non_exhaustive]`; considered a `detail` string on `InvalidSurface`, which callers cannot match | `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/README.md` | `recover.rs` unit: a tilted ulp-flat face (or collinear nodes on one edge) returns `NoProgress` naming the edge, red today | [#1394] |
| [#1416] | CR [#1413] (from [#1412]'s diagnosis, accepted by the user on [#1414], option a): spec E4-07 step 3 gains edge removal (Shewchuk 2002: the `n` tets around an interior edge become `2n - 4` over a triangulation of its link), with its ring bound, interior edges only, step 3's validity rule and a deterministic link triangulation; steps 4 and 5 remove a crossing edge by it first, then 4-4, then the Steiner point; the degenerate table gains the in-plane crossing on a planar face | the spec first because it is approved and Core, and the two code items implement its words (ADR-0012); edge removal because every failure on triplet solid 0 is an in-plane crossing edge with a ring of 5 or 6, which 3-2 and 4-4 cannot remove; considered a Steiner point at the in-plane crossing (CR option b), which contradicts Decision 1 | `agent_docs/specs/E4-07-boundary-recovery.md` | none (the docs site build) |  |
| [#1417] | CR [#1413]: edge removal in `flip.rs` as spec E4-07 step 3 says, refusing a ghost ring, a ring past the bound, a ring with no valid triangulation and a recovered edge, the store unchanged | one move in `flip.rs` beside 2-3, 3-2 and 4-4 because it shares their validity rule and adjacency upkeep; considered generalising 3-2 in place, which changes a tested move | `crates/rumi-mesh-tet/src/flip.rs` | `flip.rs` units: interior rings of 5 and 6 become `2n - 4` `Positive` tets with the store closed, red today; a ring with no valid triangulation and a recovered edge are refused | [#1416] |
| [#1418] | CR [#1413]: `recover`'s edge and facet recovery remove a crossing edge by edge removal first, then 4-4, then the Steiner point; the README's `recover` line | at the crossing-edge call site only, because the policy and the Steiner step stay as written (CR option a); considered running edge removal as a mesh-wide pass first, which flips edges no missing item crosses | `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/README.md` | `recover.rs` unit: an exactly planar face whose missing in-plane edge crosses a ring-5 edge, red today, recovered with no Steiner point; triplet solid 0's result with its Steiner count and time | [#1417] |
| [#1421] | CR [#1420] (stale comment, from [#1418]'s worker): `flip.rs`'s `remove_edge` loses its `#[allow(dead_code)] // called by recover in #1418` | drop the attribute because `recover` calls it since [#1418]; considered keeping it with a new comment, which allows dead code that is not dead | `crates/rumi-mesh-tet/src/flip.rs` | none (clippy `-D warnings`; the units stay green) | [#1418] |
| [#1425] | CR [#1419] (from [#1418]'s triplet run, accepted by the user on [#1422], option a): spec E4-07 step 3's edge removal applies to hull edges: the ghost tets join the ring, the link holds the infinite vertex, its triangles through it give ghost tets, valid by step 3's rule (finite tets `Positive`, ghost facets `Negative`); steps 4 and 5 and the degenerate table follow | the spec first because it is approved and Core, and the two code items implement its words (ADR-0012); hull edges because 817 of 851 stuck crossings on triplet solid 0 are hull rings of 5; considered option b (only when the hull stays convex), which step 3's validity rule already demands | `agent_docs/specs/E4-07-boundary-recovery.md` | none (the docs site build) |  |
| [#1426] | CR [#1419]: `flip.rs`'s `remove_edge` accepts a ring holding a ghost, as spec E4-07 step 3 now says, still refusing a ring past the bound, one with no valid triangulation and a recovered edge | in `remove_edge` because the move and its validity rule are the same with ghosts in the ring; considered a separate hull move, which duplicates the link enumeration | `crates/rumi-mesh-tet/src/flip.rs` | `flip.rs` units: a hull ring of 5 becomes `2n - 4` tets with the store closed, red today; a hull ring whose triangulations would make the hull non-convex is refused | [#1425] |
| [#1427] | CR [#1419]: `recover` removes a crossing hull edge by edge removal before 4-4 and the Steiner point; the README's `recover` line | at the crossing-edge call site as in [#1418], the policy unchanged; considered nothing else, since `recover` already calls `remove_edge` first | `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/README.md` | `recover.rs` unit: an exactly planar hull face whose missing in-plane edge crosses a hull ring-5 edge, red today, recovered with no Steiner point; triplet solid 0's result with its Steiner count, time and stuck-event table | [#1426] |
| [#1445] | [ADR] CR [#1443] (from [#1442]'s diagnosis, accepted by the user on [#1444], option b): ADR-0033, a protected tag is the Steiner step's last resort: unprotected splits first; then the chord midpoint of a missing protected edge (on the surface mesh, not projected: E4-10), reported with its tag; the consequences for `opt:` face meshes (ADR-0023), O3 and the Schönhardt unit (ADR-0011) | an ADR because the user's choice changes the plan's bundled Steiner policy and two immutable tests (`CLAUDE.md`, Invariants); recorded `accepted` because the user decided it on [#1444]; considered option a (facet-then-edge flips), which [#1442]'s experiment stalled at 46 crossings | `agent_docs/adr/0033-steiner-points-on-protected-tags.md` | none (the docs site build) |  |
| [#1446] | CR [#1443]: spec E4-07 step 6 follows ADR-0033: (a) and (b) on unprotected tags first; then a missing protected edge at its chord midpoint, a missing triangle with no unprotected edge at its longest edge; `UnrecoverableEdge`/`Facet` only past the point cap; Outputs and the degenerate table (Schönhardt, the facet-only `opt:` crossing) | the spec first because it is approved and Core, and the code item implements its words (ADR-0012); last resort because it keeps every protected face unsplit wherever an unprotected split suffices; considered a Steiner point near the stuck segment, which needs a placement rule the spec has no oracle for | `agent_docs/specs/E4-07-boundary-recovery.md` | none (the docs site build) | [#1445] |
| [#1447] | CR [#1443]: `recover`'s Steiner step as spec E4-07 step 6 now says; `TetError`'s docs and the README's `recover` line; the Schönhardt unit's typed-error expectation replaced (needs `tests-changed-approved` on [#1323]) | in the existing step-6 loop, after the unprotected candidates, because the split and the report are unchanged; considered an opt-in list of last-resort tags, which changes `recover`'s signature and still changes O3 | `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/README.md` | `recover.rs` unit: Schönhardt's prism with every tag protected recovers with one Steiner point at a diagonal's midpoint, reported with its tag, red today; triplet solid 1's result in release | [#1446] |
| [#1448] | CR [#1443]: O3's policy check: the no-Steiner-node-on-`opt:` loop goes; each Steiner point's tag is that of a boundary triangle it is a node of; the count on `opt:` tags printed; the module doc (needs `tests-changed-approved` on [#1323]) | the check ADR-0033 leaves, because the replay already checks placement; considered keeping a bound on `opt:` points, which has no oracle | `crates/rumi-mesh-tet/tests/recovery.rs` | none new red (ignored); the triplet's result in release | [#1447] |
| [#1484] | [ADR] CR [#1482] (from [#1472]'s diagnosis, accepted by the user on [#1483], option d): ADR-0034, `recover` pre-flips a same-tag surface edge to its quad's other diagonal when the two triangles lie on the convex hull's wrong side of it, over the same nodes, before `delaunay`; the consequences: the boundary is the surface after the flips, the geometry moves by a quad's sag, `Recovered` reports the flips, ADR-0033's surface contract and O3's replay (ADR-0011) | an ADR because the user's choice changes the approved spec's output contract and an immutable test; recorded `accepted` because the user decided it on [#1483]; considered option e (`rumi-mesh-surf` emits the hull diagonal), which fixes only this surface source | `agent_docs/adr/0034-recover-pre-flips-surface-diagonals.md` | none (the docs site build) |  |
| [#1485] | CR [#1482]: spec E4-07 step 1 gains the pre-flip after planarize (same tag, wrong side of the hull by `orient3d`, the new edge not already an edge, repeat to a bounded fixed point); Outputs: `Recovered` reports the flips, `boundary` is the surface after the flips then the splits; the degenerate table (a coplanar quad: no flip); the Test plan | the spec first because it is approved and Core, and the code item implements its words (ADR-0012); flips before `delaunay` because no step 3 move can change a hull edge ([#1472]); considered flipping after `delaunay`, which needs a hull-folding move | `agent_docs/specs/E4-07-boundary-recovery.md` | none (the docs site build) | [#1484] |
| [#1532] | CR [#1490] (from [#1486]'s worker, accepted by the user on [#1491], option a): ADR-0034's Consequences and spec E4-07's Schönhardt row and Test plan say the pre-flip turns single-tag Schönhardt side quads into the hull (so step 6's oracle is a prism with one tag per triangle) and, being local, also flips a valley edge of a nonconvex solid; units that assert input edges survive check the surface after the flips | the ADR and spec first because they are Core and the code and test items implement their words (ADR-0012); keep the local rule because the user chose option a; considered narrowing to hull edges (option b), which still flips Schönhardt | `agent_docs/adr/0034-recover-pre-flips-surface-diagonals.md`, `agent_docs/specs/E4-07-boundary-recovery.md` | none (the docs site build) |  |
| [#1533] | CR [#1490]: the `schoenhardt()` fixture gives each side-quad triangle its own tag, so the pre-flip leaves it as step 6's oracle; the two Schönhardt units keep their expectations, the first's protected list naming every tag but quad 2's (`tests-changed-approved` on [#1323]) | a tag per triangle because a same-tag pre-flip never crosses tags and the geometry stays Schönhardt's; considered a different non-flippable polyhedron, which loses the closed-form oracle | `crates/rumi-mesh-tet/src/recover.rs` (test module) | none new red (both units green before and after, and with [#1490]'s patch) | [#1532] |
| [#1486] | CR [#1482]: `recover` pre-flips the working surface as spec E4-07 step 1 says and reports the flips in `Recovered`; its docs and the README's `recover` line | in step 1, on the working surface, because steps 4 to 8 then run unchanged on it; considered a separate public pass, which leaves `recover`'s boundary unexplained to its caller | `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/README.md` | `recover.rs` unit: a near-flat protected cap whose surface diagonals are not the hull's recovers with no Steiner point, its flips reported, red today; triplet solid 1's missing edges before any Steiner point and its result in release; `lobed_box`'s unit checks the surface after `flips` (CR [#1490], `tests-changed-approved`) | [#1485], [#1532], [#1533] |
| [#1487] | CR [#1482]: O3's replay applies and checks `Recovered`'s flips (surface edge, same tag, the quad's other diagonal, the hull's side) before the Steiner splits; flip counts printed; the module doc (`tests-changed-approved` on [#1323]) | in the helper beside `refine`, because the replay is the oracle and each flip is checked rather than trusted; considered comparing boundaries as surfaces up to diagonals, which accepts any wrong diagonal | `crates/rumi-mesh-tet/tests/recovery.rs`, `crates/rumi-mesh-tet/tests/surface/mod.rs` | none new red (ignored); the triplet's result in release | [#1486] |
| [#1539] | CR [#1537] (from [#1536]'s measurement, accepted by the user on [#1538]): ADR-0034's Decision narrows the pre-flip to edges whose two triangles carry one tag named in `protected`, its Consequences carry [#1536]'s table (both geometric narrowings leave solids 1 to 3 unrecovered; the tag rule keeps solids 1 to 3 and puts solid 0 back at 47 Steiner points on `brep:` tags) and say a valley inside an unprotected tag is left to steps 3 to 6; spec E4-07 step 1 and its lines naming the pre-flip say the same | the ADR and spec first because they are Core and the code item implements their words (ADR-0012); a tag rule because [#1536] measured it alone recovering all four solids; considered a geometric test (hull or Delaunay edge), which loses the cap flips solids 1 to 3 need | `agent_docs/adr/0034-recover-pre-flips-surface-diagonals.md`, `agent_docs/specs/E4-07-boundary-recovery.md` | none (the docs site build) |  |
| [#1540] | CR [#1537]: `recover`'s pre-flip considers only edges inside one protected tag; its rustdoc, the README's `recover` line and the `tests/recovery.rs` module doc (prose only) say so; triplet solids 0 to 3 measured in release | gate on `protected` because that is the argument the spec's policy already names; considered `starts_with("opt:")` as [#1536] ran it, which hard-codes the triplet's tag names | `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/README.md`, `crates/rumi-mesh-tet/tests/recovery.rs` (module doc only) | `recover.rs` units on a box with a V-valley top face: unprotected tag reports no flips (red today), protected tag reports the one flip; triplet solids 0 to 3 in release | [#1539] |
| [#1468] | CR [#1467] (from [#1320]'s sixth run, after [#1447]: `recover` does not return on triplet solid 1 in 12 to 26+ release CPU minutes): `recover` returns on solid 1 in release within minutes; measure first with counters (outer iterations, Steiner points and their tags, flips, passes, crossings left per iteration), then fix the cause: a cycle by a guard or another choice within the spec's bounds, slowness by an index and rechecking only what a split touched; a last-resort Steiner step that never converges returns as a CR | measure first because a cycle and slowness need different fixes, as in [#1382]; considered bounding the last-resort Steiner points, which changes spec E4-07 and ADR-0033 | `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/src/flip.rs`, `crates/rumi-mesh-tet/src/triangulation.rs` | for a cycle, a unit on the smallest cycling surface; for slowness, none new (units and O2 green) and triplet solid 1's measured release time before and after | [#1448], [#1486], [#1540] |
| [#1320] | Unskip O3 triplet | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-mesh-tet/tests/recovery.rs` | `triplet_solids_recover_under_the_policy` | [#1319], [#1365], [#1382], [#1394], [#1395], [#1418], [#1427], [#1448], [#1468], [#1487] |
| [#1542] | CR [#1541] (from [#1321]'s first run, after [#1540]: Cooke solids 0 and 1 recover with no Steiner point, and `recover` does not return on solid 2 in 5+ release CPU minutes): `recover` returns on Cooke solid 2 in release within minutes. Measure first with counters (outer iterations, Steiner points and their tags, flips, passes, crossings left per iteration, and why `NoProgress` did not fire), then fix the cause: a cycle with a guard or another choice within the spec's bounds, slowness with an index and by rechecking only what a split touched. A last-resort Steiner step that never converges returns as a CR | measure first, because a cycle and slowness need different fixes, as in [#1468]; considered bounding the last-resort Steiner points, which changes spec E4-07 and ADR-0033 | `crates/rumi-mesh-tet/src/recover.rs`, `crates/rumi-mesh-tet/src/flip.rs`, `crates/rumi-mesh-tet/src/triangulation.rs` | for a cycle, a unit on the smallest cycling surface; for slowness, none new (units, O2 and the triplet green) and Cooke solid 2's measured release time before and after | [#1540] |
| [#1321] | Unskip O3 Cooke | forced (`workflow.md`, TDD: the last item unskips them); its own item so a Cooke failure leaves the triplet green | `crates/rumi-mesh-tet/tests/recovery.rs` | `cooke_solids_recover_under_the_policy` | [#1320], [#1542] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A surface triangle of the triplet or the Cooke stays unrecovered under the policy (a Schönhardt-like configuration on an `opt:` face) | O3 fails | Kill criterion W / R6: after one CR on the Steiner policy or the recovery order, escalate (Steiner points on optical faces, a conforming Delaunay, keep `rumi-mesh-gmsh`, or continue) |
| Flip recovery cycles (a flip undoes an earlier one) on curved faces with thin triangles | recovery does not terminate | The spec bounds the flips and names the error; a cycle is a work-item bug, found by the triplet test |
| The Cooke's surfaces are large (B-spline faces at `MESH_CHORD`) | the test runs long in debug | Throughput is no constraint (roadmap Facts: 5.4e7 tets/min); a slow debug run is a CR |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-29 headless: plan critic (fable) findings 1–14 applied: `tetrahedralize` split so `recover` reuses the store (1); ghost validity and a hull 4-4 test (2, 13); Steiner points by a located split in `flip.rs`, not `insert` (3); missing triangles split a named edge, report in insertion order (4); `opt:` keys renamed after meshing over every solid (5); no interior Steiner point (6); `dead_code` allowances and the full gate for the `Cargo.lock` item (7); Steiner lists printed (8); [#1290] moved to M1 and the Cooke folded into M2, two milestones (9); Schönhardt as the refusal oracle (10); the reference lines' sections (11); every node in a triangle (12); the [#1290] choice stated (14) (row: Choose, add or reorder rows).
- 2026-10-29 headless: contested Approach cell, the protected tags: kept a `&[&str]` slice over the critic's `Fn(&str) -> bool` (finding 15), because the typed error and the docs name the protected tags from data (row: Choose, add or reorder rows).
- 2026-10-29 headless: plan approved; acceptance tests and oracles O1–O3 as above (row: Choose, add or reorder rows).
- 2026-10-29 [#1324] (user): approve
- 2026-10-29 CR [#1330] (stale doc, from [#1317]'s worker): accepted as [#1331] in M1, not Core.
- 2026-10-29 review M1 round 1: 2 blocking. CR [#1333] (findings 1 and 8, spec E4-07 is Core) goes to the user; CR [#1334] (finding 2) accepted as [#1335]; findings 4 and 9 are backlog [#1340], [#1341] for [#1319].
- 2026-10-29 headless: backlog [#1336], [#1337], [#1338], [#1339] into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 [#1342] (user): accept
- 2026-10-29 CR [#1333] accepted on [#1342] as [#1345] in M1 (spec E4-07 is Core; wording only).
- 2026-10-29 review M1 round 2: 0 blocking; carried CRs [#1330], [#1333], [#1334] fixed; finding 1 (backlog) is [#1346].
- 2026-10-29 headless: backlog [#1346] into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: review M1 round 3: 0 blocking, nothing pulled in.
- 2026-10-29 [#1347] (user): go
- 2026-10-29 M1 accepted on [#1347] (demo go; ADR-0005 verdict left to the "Volume mesher" row, per Constraints).
- 2026-10-29 headless: CR [#1358] (from [#1318]'s worker: a JSON reader for `faces.json`) accepted by re-scoping [#1318]'s Files to add `crates/rumi-mesh-tet/Cargo.toml` (dev-dependency `serde_json`, already a workspace dependency); considered a one-line item of its own (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: CR [#1360], [#1361] (stale docs, from [#1319]'s worker) accepted as [#1362] in M2, not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: CR [#1364] (from [#1320]'s worker: the unskipped triplet test fails, a chord-midpoint Steiner point "outside the hull") accepted as [#1365] in M2, before [#1320]; a defect in [#1319]'s placement, not a CR on the Steiner policy or the recovery order, so not the kill criterion W / R6 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: [#1365]'s first fix moved the Steiner point one ulp inward until the hull held it; sent back, because spec E4-07 step 6a (approved, Core) names the rounded midpoint on the surface mesh and no point inside the volume; it now inserts the rounded midpoint by a hull split (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: CR [#1381] (from [#1320]'s second run: `recover` does not return on triplet solid 0 in 45+ CPU minutes) accepted as [#1382] in M2, before [#1320]; Risks names it (a cycle is a work-item bug; a slow debug run is a CR), not the kill criterion W / R6 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: CR [#1385] (from [#1382]'s worker: triplet solid 0 now returns, in 202 s debug, but `InvalidSurface` at Steiner chord 37-1912, a node at its midpoint) accepted as [#1386] in M2, before [#1320]: a diagnosis that fixes a defect or returns a policy gap as a CR for the user; not yet a CR on the Steiner policy, so not yet the kill criterion W / R6 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: CR [#1390] (from [#1386]'s diagnosis: triplet solid 0's z = -1.914 flat face is coplanar only to about 9e-16 mm, so exact predicates see sliver tets no flip removes and the chord-midpoint splits converge without end; a policy gap of spec E4-07, not a defect) is the kill criterion W / R6 and Core: escalated to the user as [#1391]; [#1386] parked, [#1320] waits on it.
- 2026-10-29 [#1391] (user): accept
- 2026-10-29 CR [#1390] accepted on [#1391] (user) as [#1393] (spec E4-07, Core), [#1394] (`PLANAR_SNAP`, Core, and planarize) and [#1395] (the `NoProgress` backstop) in M2, before [#1320]; [#1386] closed as split into them, its diagnosis delivered as [#1390].
- 2026-10-29 headless: [#1386] split rather than re-dispatched after the fix items, because its stop (a diagnosis or a `cr`) is met and a re-run would have no red test (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 headless: CR [#1411] (from [#1320]'s third run: triplet solid 0 now ends in `NoProgress` at Steiner edge 3228-3533, brep:8, after 53 s debug) accepted as diagnosis item [#1412] in M2, before [#1320], as [#1386] for [#1385]: a defect is fixed there, a policy gap or a test change returns as a CR for the user; undiagnosed, so not yet a second CR on the Steiner policy and not yet the kill criterion W / R6 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 [#1414] (user): accept
- 2026-10-30 CR [#1413] (from [#1412]'s diagnosis: flips cannot remove in-plane crossing edges with rings of 5 or 6 on exactly planar faces, so chord-midpoint bisection ends in `NoProgress`; the second CR on the Steiner policy, kill criterion W / R6) accepted on [#1414] (user, option a: edge removal) as [#1416] (spec E4-07, Core), [#1417] (`flip.rs`) and [#1418] (`recover`) in M2, before [#1320].
- 2026-10-30 headless: [#1412] split into [#1416], [#1417], [#1418] rather than unparked, because its stop (a diagnosis or a `cr`) is met, as [#1386] was (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 headless: CR [#1420] (stale comment, from [#1418]'s worker) accepted as [#1421] in M2, not Core (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 CR [#1419] (from [#1418]: triplet solid 0 still ends in `NoProgress`, now at Steiner edge 2132-2133, brep:2, after 1.5 s release; 817 of 851 stuck crossings are hull edges whose ring holds a ghost, which spec E4-07 step 3 keeps from edge removal; the third CR on the Steiner policy or the recovery order, kill criterion W / R6, and Core) escalated to the user; [#1320] waits on it.
- 2026-10-30 [#1422] (user): accept
- 2026-10-30 CR [#1419] (from [#1418]: hull rings of 5 left with no move on triplet solid 0, the third CR on the Steiner policy or the recovery order, kill criterion W / R6) accepted on [#1422] (user, option a: edge removal on hull edges) as [#1425] (spec E4-07, Core), [#1426] (`flip.rs`) and [#1427] (`recover`) in M2, before [#1320].
- 2026-10-30 headless: [#1425] keeps 4-4's hull scope in steps 3, 4 and 5 and the new degenerate row ("hull rings of 4 included") where its Behaviour said to drop "and hull edges", because step 3's 4-4 bullet keeps hull flips with two ghost tets, the bar needs them, and CR [#1419] widens edge removal without narrowing 4-4; considered the issue's wording, which reads as taking hull rings of 4 from 4-4 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 [#1441] (user): accept
- 2026-10-30 CR [#1440] (from [#1320]'s fifth run, after [#1427]: triplet solid 0 now passes, solid 1 ends in `ProtectedEdge` at edge (0, 5), `opt:0`) accepted on [#1441] (user) as diagnosis item [#1442] in M2, before [#1320], as [#1412] for [#1411]: a defect is fixed there, a policy gap or a test change returns as a CR for the user.
- 2026-10-30 [#1444] (user): accept b
- 2026-10-30 CR [#1443] (from [#1442]'s diagnosis: triplet solid 1's `opt:0` edge (0, 5) crosses 68 facets and no edge, no flip clears it and no unprotected edge is left; the fifth CR on the Steiner policy, kill criterion W / R6) accepted on [#1444] (user, option b: Steiner points on protected tags) as [#1445] (ADR-0033), [#1446] (spec E4-07, Core), [#1447] (`recover`) and [#1448] (O3's check) in M2, before [#1320]; O3, Constraints and Decisions amended. [#1447] and [#1448] change existing assertions, so they need the user's `tests-changed-approved` label on [#1323] (ADR-0011).
- 2026-10-30 headless: [#1442] split into [#1445]–[#1448] rather than unparked, because its stop (a diagnosis or a `cr`) is met, as [#1412] was; ADR-0033 recorded `accepted` on [#1444]'s answer, since the user chose it there (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 [#1451] (user): labelled
- 2026-10-30 headless: [#1447]'s worker's `stale doc: crates/rumi-mesh-tet/tests/recovery.rs:7` (the O3 module doc's "no Steiner node on an `opt:` triangle") filed as no CR, because [#1448] already lists that file and its module doc; its other note, triplet solid 1 not finishing in release after 9 CPU minutes (solid 0: 47 Steiner points), goes to [#1448]'s triplet run (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 headless: [#1448] done; its triplet run in release: solid 0 recovered with 47 Steiner points (0 on `opt:` tags, 47 on brep:8 and brep:12); solid 1 did not finish within about 26 CPU minutes (killed), so solids 2 and up never ran; [#1320] (unskip the triplet) runs next and meets it (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 headless: CR [#1467] (from [#1320]'s sixth run, after [#1447] and [#1448]: triplet solid 0 recovers with 47 Steiner points, solid 1 does not return in 12 to 26+ release CPU minutes) accepted as [#1468] in M2, before [#1320], as [#1381] for solid 0: a cycle or slowness is a defect fixed there; a last-resort Steiner step that never converges returns as a CR for the user (kill criterion W / R6) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 [#1471] (user): accept
- 2026-10-30 headless: CR [#1470] (from [#1468]'s measurement: on triplet solid 1 the last-resort Steiner step diverges, missing edges rising by about one per point from 5101 of 12717 before any point) accepted on [#1471]'s answer as [#1472] in M2, a diagnosis of the 5101 missing edges within the current spec; [#1468] now runs after it; a spec, ADR or oracle change returns as its own question with that evidence (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 [#1483] (user): accept d
- 2026-10-30 headless: CR [#1482] (from [#1472]'s diagnosis: triplet solid 1's 5101 missing edges are same-tag cap diagonals opposite the convex hull's, under a hull layer no E4-07 step 3 move changes; a pre-flip over the same nodes leaves 1, 3 and 2 on solids 1 to 3) accepted on [#1483]'s answer (option d) as [#1484] (ADR-0034), [#1485] (spec E4-07, Core), [#1486] (`recover`) and [#1487] (O3's replay, `tests-changed-approved`) in M2; [#1472] split into them, as [#1442] was; [#1468] now runs after [#1486] and [#1320] after [#1487]; solid 0's 47 crossing-edge cases stay [#1468]'s (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-31 [#1491] (user): accept
- 2026-10-31 headless: CR [#1490] (from [#1486]'s worker: ADR-0034's pre-flip, built as written, flips Schönhardt's single-tag side quads to the hull and `lobed_box`'s edge 2-7, breaking three existing `recover` units) accepted on [#1491]'s answer (option a: keep the rule) as [#1532] (ADR-0034 and spec E4-07, Core) and [#1533] (the Schönhardt fixture, `tests-changed-approved`) in M2; [#1486] runs after them and checks `lobed_box` against the surface after the flips (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-31 headless: [#1486] done; triplet in release, every `opt:` tag protected: solid 1 flips 9464 of 12717 surface edges, 1 edge missing before any Steiner point, recovered with 1 Steiner point in 90 ms; solid 2 4541 flips, 3 missing, 3 points, 35 ms; solid 3 8357 flips, 2 missing, 2 points, 67 ms; solid 0 and the Cooke not measured. About three edges in four flip on solid 1, so [#1487]'s replay checks each flip and prints flip counts per tag for the milestone review (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-01 [#1535] (user): accept
- 2026-11-01 headless: CR [#1534] (from [#1468]'s measurement: ADR-0034's pre-flip makes 2427 flips on triplet solid 0's six non-hull faces, 1147 of whose diagonals no flip recovers, so `recover` does not return; with it off, 47 Steiner points in 208 ms) accepted on [#1535]'s answer (option a: narrow the rule) as [#1536] in M2, an experiment that measures the candidate tests on all four triplet solids; the ADR-0034 and spec E4-07 amendment and the `preflip` change are filed from its winner, and no winner returns as a question; [#1468] now runs after [#1536] (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-01 [#1538] (user): accept
- 2026-11-01 headless: CR [#1537] (from [#1536]'s measurement: neither geometric narrowing of ADR-0034's pre-flip recovers all four triplet solids; pre-flipping only inside protected tags recovers solids 0 to 3 with 47, 1, 3 and 2 Steiner points, each under 200 ms) accepted on [#1538]'s answer as [#1539] (ADR-0034 and spec E4-07, Core) and [#1540] (`recover`) in M2; [#1536] split into them, as [#1472] was; [#1468] now runs after [#1540] (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-01 headless: [#1320] done (fb7c00e): the triplet recovers with 47, 1, 3 and 2 Steiner points, in 2.78 s in release. CR [#1541] (from [#1321]'s first run: Cooke solids 0 and 1 recover with 4 and 3 flips and no Steiner point; `recover` does not return on solid 2 in 5+ release CPU minutes) accepted as [#1542] in M2, before [#1321], as [#1467] was: a cycle or slowness is a defect fixed there; a last-resort Steiner step that never converges returns as a CR for the user (kill criterion W / R6) (row: Split, CR triage, commit order, wave dispatch).
- 2026-11-01 [#1544] (user): accept

[#1077]: https://github.com/ELEOptics/rumi/issues/1077
[#1122]: https://github.com/ELEOptics/rumi/issues/1122
[#1208]: https://github.com/ELEOptics/rumi/issues/1208
[#1213]: https://github.com/ELEOptics/rumi/issues/1213
[#1220]: https://github.com/ELEOptics/rumi/issues/1220
[#1254]: https://github.com/ELEOptics/rumi/issues/1254
[#1280]: https://github.com/ELEOptics/rumi/issues/1280
[#1290]: https://github.com/ELEOptics/rumi/issues/1290
[#1294]: https://github.com/ELEOptics/rumi/issues/1294
[#1310]: https://github.com/ELEOptics/rumi/issues/1310
[#1311]: https://github.com/ELEOptics/rumi/issues/1311
[#1312]: https://github.com/ELEOptics/rumi/issues/1312
[#1313]: https://github.com/ELEOptics/rumi/issues/1313
[#1314]: https://github.com/ELEOptics/rumi/issues/1314
[#1315]: https://github.com/ELEOptics/rumi/issues/1315
[#1316]: https://github.com/ELEOptics/rumi/issues/1316
[#1317]: https://github.com/ELEOptics/rumi/issues/1317
[#1318]: https://github.com/ELEOptics/rumi/issues/1318
[#1319]: https://github.com/ELEOptics/rumi/issues/1319
[#1320]: https://github.com/ELEOptics/rumi/issues/1320
[#1321]: https://github.com/ELEOptics/rumi/issues/1321
[#1323]: https://github.com/ELEOptics/rumi/pull/1323
[#1324]: https://github.com/ELEOptics/rumi/issues/1324
[#1330]: https://github.com/ELEOptics/rumi/issues/1330
[#1331]: https://github.com/ELEOptics/rumi/issues/1331
[#1333]: https://github.com/ELEOptics/rumi/issues/1333
[#1334]: https://github.com/ELEOptics/rumi/issues/1334
[#1335]: https://github.com/ELEOptics/rumi/issues/1335
[#1336]: https://github.com/ELEOptics/rumi/issues/1336
[#1337]: https://github.com/ELEOptics/rumi/issues/1337
[#1338]: https://github.com/ELEOptics/rumi/issues/1338
[#1339]: https://github.com/ELEOptics/rumi/issues/1339
[#1340]: https://github.com/ELEOptics/rumi/issues/1340
[#1341]: https://github.com/ELEOptics/rumi/issues/1341
[#1342]: https://github.com/ELEOptics/rumi/issues/1342
[#1345]: https://github.com/ELEOptics/rumi/issues/1345
[#1346]: https://github.com/ELEOptics/rumi/issues/1346
[#1347]: https://github.com/ELEOptics/rumi/issues/1347
[#1358]: https://github.com/ELEOptics/rumi/issues/1358
[#1360]: https://github.com/ELEOptics/rumi/issues/1360
[#1361]: https://github.com/ELEOptics/rumi/issues/1361
[#1362]: https://github.com/ELEOptics/rumi/issues/1362
[#1364]: https://github.com/ELEOptics/rumi/issues/1364
[#1365]: https://github.com/ELEOptics/rumi/issues/1365
[#1381]: https://github.com/ELEOptics/rumi/issues/1381
[#1382]: https://github.com/ELEOptics/rumi/issues/1382
[#1385]: https://github.com/ELEOptics/rumi/issues/1385
[#1386]: https://github.com/ELEOptics/rumi/issues/1386
[#1390]: https://github.com/ELEOptics/rumi/issues/1390
[#1391]: https://github.com/ELEOptics/rumi/issues/1391
[#1393]: https://github.com/ELEOptics/rumi/issues/1393
[#1394]: https://github.com/ELEOptics/rumi/issues/1394
[#1395]: https://github.com/ELEOptics/rumi/issues/1395
[#1411]: https://github.com/ELEOptics/rumi/issues/1411
[#1412]: https://github.com/ELEOptics/rumi/issues/1412
[#1413]: https://github.com/ELEOptics/rumi/issues/1413
[#1414]: https://github.com/ELEOptics/rumi/issues/1414
[#1416]: https://github.com/ELEOptics/rumi/issues/1416
[#1417]: https://github.com/ELEOptics/rumi/issues/1417
[#1418]: https://github.com/ELEOptics/rumi/issues/1418
[#1419]: https://github.com/ELEOptics/rumi/issues/1419
[#1420]: https://github.com/ELEOptics/rumi/issues/1420
[#1421]: https://github.com/ELEOptics/rumi/issues/1421
[#1422]: https://github.com/ELEOptics/rumi/issues/1422
[#1425]: https://github.com/ELEOptics/rumi/issues/1425
[#1426]: https://github.com/ELEOptics/rumi/issues/1426
[#1427]: https://github.com/ELEOptics/rumi/issues/1427
[#1440]: https://github.com/ELEOptics/rumi/issues/1440
[#1441]: https://github.com/ELEOptics/rumi/issues/1441
[#1442]: https://github.com/ELEOptics/rumi/issues/1442
[#1443]: https://github.com/ELEOptics/rumi/issues/1443
[#1444]: https://github.com/ELEOptics/rumi/issues/1444
[#1445]: https://github.com/ELEOptics/rumi/issues/1445
[#1446]: https://github.com/ELEOptics/rumi/issues/1446
[#1447]: https://github.com/ELEOptics/rumi/issues/1447
[#1448]: https://github.com/ELEOptics/rumi/issues/1448
[#1451]: https://github.com/ELEOptics/rumi/issues/1451
[#1467]: https://github.com/ELEOptics/rumi/issues/1467
[#1468]: https://github.com/ELEOptics/rumi/issues/1468
[#696]: https://github.com/ELEOptics/rumi/issues/696
[#94]: https://github.com/ELEOptics/rumi/issues/94
[#1471]: https://github.com/ELEOptics/rumi/issues/1471
[#1470]: https://github.com/ELEOptics/rumi/issues/1470
[#1472]: https://github.com/ELEOptics/rumi/issues/1472
[#1483]: https://github.com/ELEOptics/rumi/issues/1483
[#1482]: https://github.com/ELEOptics/rumi/issues/1482
[#1484]: https://github.com/ELEOptics/rumi/issues/1484
[#1485]: https://github.com/ELEOptics/rumi/issues/1485
[#1486]: https://github.com/ELEOptics/rumi/issues/1486
[#1487]: https://github.com/ELEOptics/rumi/issues/1487
[#1491]: https://github.com/ELEOptics/rumi/issues/1491
[#1490]: https://github.com/ELEOptics/rumi/issues/1490
[#1532]: https://github.com/ELEOptics/rumi/issues/1532
[#1533]: https://github.com/ELEOptics/rumi/issues/1533
[#1535]: https://github.com/ELEOptics/rumi/issues/1535
[#1534]: https://github.com/ELEOptics/rumi/issues/1534
[#1536]: https://github.com/ELEOptics/rumi/issues/1536
[#1538]: https://github.com/ELEOptics/rumi/issues/1538
[#1539]: https://github.com/ELEOptics/rumi/issues/1539
[#1540]: https://github.com/ELEOptics/rumi/issues/1540
[#1541]: https://github.com/ELEOptics/rumi/issues/1541
[#1542]: https://github.com/ELEOptics/rumi/issues/1542
[#1544]: https://github.com/ELEOptics/rumi/issues/1544
