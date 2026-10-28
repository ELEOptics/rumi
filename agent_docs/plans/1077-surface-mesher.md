# Plan [#1077]: Surface mesher

Status: done 2026-10-26
Branch: `plan/1077-surface-mesher` PR: [#1096] Depends on: plan [#965] Roadmap: `agent_docs/roadmap.md`, row T

## Problem

rumi reads every fixture into `rumi-brep` (plan [#834]) and can query it (plan [#965]), but it cannot mesh one: the
only surface mesh comes from Gmsh, a GPL subprocess (ADR-0005). The volume mesher (R6) needs a watertight surface mesh
of each solid whose triangles carry the B-rep face tags, made in-house. Plan [#965] also left a fail-closed bug in the
loop walk of the mass integration ([#1058]), the same walk the mesher does in parameter space, and the Onshape oracle
tool's tests run in no gate ([#1057]).

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A trim loop that crosses a closed surface's domain end is a valid B-rep and integrates | given a 1 rad pie-slice prism (r 5 mm, h 10 mm) whose cylindrical face lies on a `[0, 2π]` patch with pcurves at u in `[-0.5, 0.5]` and no seam, built through `BrepBuilder::new(BrepChecks)`, when it is built and `mass::properties` runs, then `build()` passes every `Check::BREP` check and volume is 125 mm³ and area 175 mm² within `MASS_OCCT_REL` (today: `PcurveOnEdge` fails, "the surface does not evaluate at the pcurve", and `mass` returns `Failed`, "a loop leaves the surface domain") | `closed-form` ½r²θh and rθh + 2rh + r²θ | `crates/rumi-validate/tests/mass_periodic.rs::sector_across_the_domain_end_integrates` |
| O2 | `rumi-mesh-surf` meshes a planar solid watertight from its B-rep (walking skeleton) | given `bar.step` read by `rumi-step`, when `rumi_mesh_surf::mesh` runs on its solid, then the `SurfaceMesh` passes every `Check::SURFACE` check, it has six face tags, one per B-rep face, and its enclosed volume and area are 10000 mm³ and 4200 mm² within `MASS_OCCT_REL`. The E4-05 spec is approved | `closed-form` `fixtures/step/bar.geo`; `user` the E4-05 spec (ADR-0012) | `crates/rumi-mesh-surf/tests/fixtures.rs::bar_is_watertight_and_exact` |
| O3 | Every fixture solid meshes watertight within the chord tolerance, matched to OCCT | given each `fixtures/step/*.step` (bar, two_slab, cutters, overlap3, sphere, triplet, the Cooke) and its `<stem>.mass.json`, paired with `rumi-step`'s solids as `crates/rumi-step/tests/fixtures.rs` pairs them, when every solid is meshed at the spec's default chord and angle tolerance, then each mesh passes `Check::SURFACE`; every node lies on its face within the face's tolerance and every triangle's centroid within the chord tolerance (`query::closest_point`); each solid's mesh area and enclosed volume match its OCCT record within the spec's chord-derived bound (a new `rumi-core::tolerance` constant), or within `MASS_OCCT_BSPLINE_REL` where it is larger for a solid with a B-spline face (routed as `fixtures.rs`'s `has_bspline` routes, ADR-0029); every face's insertion loop ends within its budget (the Cooke row's kill signal: a face that does not meet the chord without a point on a trim boundary) | `reference` OCCT `occ.getMass` through `step_import` (`<stem>.mass.json`, ADR-0004); `property` the surface checks and the sag bound | `crates/rumi-mesh-surf/tests/fixtures.rs::every_fixture_meshes_watertight_within_chord` |
| O4 | The same meshes match Onshape's tessellation, and the gate runs the Onshape tool's tests | given `fixtures/step/<stem>.tess.json` (Onshape `tessellatedfaces` at the same chord and angle tolerance, per part by STEP product name), when each solid's rumi mesh is compared with its part's Onshape facets, then the symmetric vertex-to-triangle distance is within twice the chord tolerance (both lie within it of the true surface) and the areas agree within O3's bound (B-spline solids at `MASS_OCCT_BSPLINE_REL`, as ADR-0030 routes Onshape); and `scripts/test-scripts.sh` runs `tools/oracle-onshape`'s unittest suite | `fixture` Onshape `GET /api/v<k>/partstudios/d/{did}/m/{mid}/e/{eid}/tessellatedfaces` through `tools/oracle-onshape/tess.py` (E3-11), the document and microversion ids in each file | `crates/rumi-mesh-surf/tests/onshape.rs::meshes_match_onshape_tessellation` |

## Non-goals

- E3-10 healing (sew faces within tolerance, fix trim gaps, report what changed) and the row's "a fixture with a gap
  sews and reports what changed": moved to a new row "B-rep healing" after T, which carries that exit (headless,
  Change log). It needs its own `[SPEC]` and its own gap fixture, and no fixture here needs it: each shared edge is
  sampled once, so a 3D gap between two faces' surfaces within the edge tolerance cannot open the mesh.
- OCCT's or Gmsh's tessellation as a second mesh oracle (E3-07's `tessellate`): OCCT's mass properties (O3) and Onshape's
  tessellation (O4) are R5's and R6's references here; `tessellate` waits for a consumer that needs a mesh-to-mesh diff.
- A `rumi` CLI or MCP tool, and the volume mesher consuming the mesh: "Volume mesher" (it adds the tool with its
  `rumi-jobs` run, ADR-0010). The demo writes VTK from an example, not a tool.
- Quality (min angle) targets on the surface mesh: R6's thresholds are the tet mesh's; spade's angle limit is a spec
  parameter, not an outcome.
- [#987] (the Cooke's `bbox` in about 4 s): the mesher classifies inside/outside by the CDT's constraint edges
  (`refine`'s `exclude_outer_faces`), not `bbox`'s winding, so its Deferred condition ("the per-face loop needs the
  summary well under a second") does not hold here. Stays deferred.
- The `query.rs` nits [#1003], [#1004], [#1005], [#1007], [#1012], [#1013], [#989]: T edits `query.rs` only to make
  its period helper public (M1), not the lines they name.
- `scripts/check.sh --fast` running the Python suites on a `tools/` change: the trigger is in `check.sh`, a file
  `director/merge.sh` refuses to merge headless; the full gate (`scripts/push.sh`) runs them.
- Face tags from STEP names (E3-09 v2): an untagged face gets ADR-0032's id tag.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#1058] | absorb | M1, reused as its fix item |
| [#1059] | related | in part in [#1058]'s item (b96369c): `mass.rs` takes the period from `query::surface_periods`; its `xyz` and `SAMPLES_PER_SPAN` copies stay (`TODO #1059`) until the next change to either file with behaviour (Change log) |
| [#1057] | absorb | M4, reused as its gate item (T edits `tools/oracle-onshape`) |
| [#987] | related | Non-goals |
| [#1003], [#1004], [#1005], [#1007], [#1012], [#1013], [#989] | related | Non-goals |
| [#1006], [#1060] | related | `rumi-step` test files T does not edit |
| [#302] | related | the surface checks get their own coincident-node check (a spatial hash from the start); the volume check stays |
| [#94], [#711], [#859] | related | Gmsh path and `VolumeMesh`; T adds a type beside it |

## Constraints and assumptions

- Clean room (ADR-0002): parametric CDT and refinement from papers (Chew 1989, Ruppert 1995, Shewchuk 2002) and
  spade's own docs and source (MIT OR Apache-2.0); truck-meshalgo (Apache-2.0) and ogeom-mesh may be read as design
  references. No Gmsh, OCCT (BRepMesh) or Netgen source.
- spade 2.15.1 (crates.io, 2026-10-24: MIT OR Apache-2.0, no `rust-version`; deps hashbrown, num-traits, robust 1.2,
  smallvec) is already the workspace's `spade = "2"` and the "Depend" row of `06-licenses.md` and `10-solver-options.md`:
  not a new dependency, but no crate uses it yet, so `Cargo.lock` changes (full gate). Read from its source
  (`delaunay_core/refinement.rs`, `cdt.rs`): `refine(RefinementParameters)` with `keep_constraint_edges()` never splits
  a constraint; `exclude_outer_faces(true)` marks faces outside the constraints by odd winding (holes too) in
  `RefinementResult::excluded_faces`, and is the only public route to that classification (`calculate_outer_faces` is
  private), so the CDT item calls `refine` with `with_max_additional_vertices(0)`; a plain `insert` on a constraint
  edge splits it silently, so every interior insertion first `locate`s and skips an `OnEdge` hit; refinement is by uv
  area and angle only, so curvature sizing is rumi's own insertion loop.
- spade decides orientation and in-circle internally (through `robust`, the crate `rumi-predicates` wraps), not through
  `rumi-predicates` (ADR-0007): ADR-0031 records that, `proposed` until M2 exercises it.
- `rumi-validate`'s `PcurveOnEdge` evaluates the surface at the raw pcurve `uv` (`crates/rumi-validate/src/brep/tolerance.rs:78-80`),
  and `rumi_nurbs::Surface::evaluate` refuses a parameter past its knot range, so no checked B-rep can have a loop
  across a closed surface's domain end today: [#1058] is unreachable until the checker evaluates a closed direction at
  `u mod P`, which M1 adds (spec E1-06's `PcurveOnEdge` row gains the sentence).
- `rumi-step` sets no face tags (`Face::tag` is `None` on every fixture). ADR-0032 names the mesh tag of an untagged
  face (proposed: `brep:<face index>`, stable for one read) and `CONVENTIONS.md`, Meshes, gains the line; tagged faces
  keep theirs.
- Onshape (verified from `https://cad.onshape.com/api/openapi`, version 1.222, 2026-10-24): `GET /partstudios/d/{did}/{wvm}/{wvmid}/e/{eid}/tessellatedfaces` (`getPartStudioFaces`, "Coordinates are in meters"),
  query `chordTolerance`, `angleTolerance`, `maxFacetWidth` (numbers, no unit or default documented), `partId`,
  `faceId`, `outputIndexTable`, `outputVertexNormals`, `outputFacetNormals` (default true), `outputErrorFaces`;
  response `bodies[]` with faces whose `facets[]` carry `vertices`, `indices`, `normal`. The tolerances' units and the
  path's version are unverified: `tess.py` pins them from the live run and refuses unless the sphere's facet vertices
  lie on r = 10 mm and its facets' sag stays within the requested chord, as `mass.py` checks its closed forms.
- The Onshape keys are in this clone's `.env` (ignored, checked 2026-10-24): an agent runs `tess.py`, as Q's masses.
  A host without them escalates at M4's goldens item. Each run leaves seven scratch documents, as `mass.py` does.
- Golden size: a fixture under 5 MB (E0-05's policy). The spec picks a chord tolerance at which the Cooke's goldens
  fit; `fixtures/` files are added, never modified (`scripts/check-immutable.sh`), so git is their hash guard.
- `rumi-mesh-surf` depends on `rumi-brep`, `rumi-mesh`, `rumi-core`, `rumi-validate` (debug-build checks, as
  `rumi-step` and `rumi-mesh-gmsh` already depend on it) and spade; `rumi-step` as a dev-dependency (tests, example).
  `rumi-validate` already depends on `rumi-mesh`, so `SurfaceMesh` adds no edge.
- Size: P ran 66 items against 16 planned (Facts for later rows); expect review and CR items on top of these 19.

## Decisions

- Relies on: ADR-0002, ADR-0005 (`proposed`: T exercises its surface half; the verdict stays with "Volume mesher", R6),
  ADR-0007, ADR-0009, ADR-0011, ADR-0012, ADR-0014 (output ends at fields on tagged faces), ADR-0021, ADR-0026,
  ADR-0027, ADR-0029, ADR-0030.
- Writes (M2's design item, both `proposed`, verdict at M2's demo):
  - ADR-0031: spade's internal exact predicates make the per-face CDT's orientation and in-circle decisions; rumi's own
    decisions (inside a trim, node on an edge) go through `rumi-predicates`. Alternative: an own CDT on
    `rumi-predicates` (Triangle is off limits, ADR-0016).
  - ADR-0032: the mesh tag of an untagged B-rep face. Alternative: refuse an untagged face (`NotImplemented`), which
    meshes no fixture until E3-09 v2.
- Core changes, approved with the plan:
  - `Cargo.toml`: `members` gains `crates/rumi-mesh-surf`; `[workspace.dependencies]`' `spade` line gains its verified
    comment (`2.15.1`), no version change.
  - `rumi-core::tolerance`: the mesher's default chord and angle tolerances and O3's area and volume bound (each with
    unit, kind and justification), added, none changed.
  - Approved spec E1-06: `PcurveOnEdge` evaluates a closed direction at `u mod P` (M1).
  - `CONVENTIONS.md`, Meshes: the untagged face's tag (ADR-0032).
  - `agent_docs/oracles/onshape-manual.md`: the tessellation step (E3-11).
  - `scripts/tests/oracle-onshape.test.sh` and `scripts/tests/render.test.sh` (new, under `scripts/`, [#1057]).
  - Public API phos-core may consume: `rumi_mesh::SurfaceMesh`, `rumi_brep::query`'s period helper made public, and
    `rumi_validate::Check`'s new variants (additive; `Check` is `#[non_exhaustive]`, `Check::ALL` unchanged, so
    ADR-0021's pinned lists do not move).

## Milestones

### M1: Periodic loops integrate ✅ done 2026-10-24 GitHub: `P1077 M1: Periodic loops integrate`

Demo: `cargo test -p rumi-validate --test mass_periodic` (the base's two failures quoted, then green). Proves: O1

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1079] | O1 acceptance test, skipped: the pie-slice prism built through `BrepBuilder::new(BrepChecks)`, its expected values from the closed form | forced (`workflow.md`, TDD: the first item writes them skipped); in `rumi-validate`'s tests because `BrepChecks` checks the hand-built B-rep there ([#1003]: `rumi-brep`'s own tests cannot); considered `rumi-brep/tests` with `NoChecker`, which leaves the fixture unchecked | `crates/rumi-validate/tests/mass_periodic.rs` | `sector_across_the_domain_end_integrates` (ignored) |  |
| [#1080] | `PcurveOnEdge` evaluates a closed direction at `u mod P`, through `rumi_brep::query`'s period helper made public (`surface_periods` and a wrap into the domain); spec E1-06's row says so | the one helper `query.rs` already has because the mass fix and the mesher's lift need the same wrap; considered a copy in `rumi-validate`, a third period computation beside [#1059]'s two | `crates/rumi-brep/src/query.rs`, `crates/rumi-validate/src/brep/tolerance.rs`, `agent_docs/specs/E1-06-onbrep-port.md` | `tolerance.rs` unit: a cylinder trim with pcurves at u in `[-0.5, 0.5]` passes; the same at v past an open direction's end still fails | above |
| [#1058] reuse | Extend `F` periodically in a closed direction instead of clamping: `F(u + kP, v) = F(u, v) + k·F(u1, v)` with the surface evaluated at `u mod P`; `mass.rs` takes its period and per-span sampling from `query.rs`'s helpers ([#1059]); unskip O1 | the issue's fix because the antiderivative is exact under a whole-period shift, so no loop is cut at the seam; considered splitting the loop at the domain end, which adds seam trims the B-rep does not have | `crates/rumi-brep/src/mass.rs`, `crates/rumi-validate/tests/mass_periodic.rs` | `sector_across_the_domain_end_integrates`; `mass.rs` unit: a loop shifted by a whole period gives the same integral | above |
| [#1099] (CR [#1097]) | `rumi-brep` README and `mass::properties`' doc comment: `Failed` only off an open direction's domain; the README lists `query::surface_periods` and `query::wrap_period` | the review's fix because both docs contradict b96369c and the README lists every public `query::` function; considered folding in spec E3-05's text, which is Core (CR [#1098], the user's) | `crates/rumi-brep/README.md`, `crates/rumi-brep/src/mass.rs` (doc comment) | none (docs; comment-only hunks; the gate's rustdoc) | [#1058] |
| [#1100] | `mass.rs` unit test on a surface closed in `v` (a cylinder with `u` and `v` swapped), a loop across the `v` domain end, against the closed form | review finding 3 pulled in because the `v` wrap, `lines` for axis 1 and `clamp`'s closed-`v` skip have no test; considered a torus, whose closed form needs both directions at once | `crates/rumi-brep/src/mass.rs` (test module) | `mass.rs` unit: ½r²θh and rθh on the `v`-closed cylinder | [#1058] |
| [#1104] (CR [#1098]) | Spec E3-05 Algorithm 4 steps 1 to 3: no clamp or `Failed` in a closed direction, `F` extended by whole periods, the domain ends and period-repeated knots as cut lines | the review's fix because the approved spec contradicts b96369c and the user accepted the Core edit ([#1103]); considered leaving the spec to the next E3-05 change, which keeps a wrong approved spec | `agent_docs/specs/E3-05-brep-queries.md` (Algorithm 4) | none (docs; the site build in the full gate; O1 covers the behaviour) | [#1058] |
| [#1105] | `rumi-brep` README: the period helpers' bullet names each one's callers (`surface_periods`: `mass::properties` and `PcurveOnEdge`; `wrap_period`: `PcurveOnEdge`) | review M1 round 2 finding 1 pulled in because it is one sentence in a file M1 changed; considered leaving it a plain issue, which ships a wrong caller list | `crates/rumi-brep/README.md` | none (docs; the gate) | [#1099] |

### M2: Walking skeleton: the bar ✅ done 2026-10-25 GitHub: `P1077 M2: Walking skeleton: the bar`

Demo: `cargo run -p rumi-mesh-surf --example mesh_fixture -- fixtures/step/bar.step target/bar-surf.vtk` prints
`bar: 1 solid, 6 faces, 8 nodes, 12 triangles, surface checks pass`; then
`python3 tools/render/render.py target/bar-surf.vtk --cell face target/bar-surf.png` draws it coloured by face (image
on the PR). Proves: O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1081] | E4-05 spec `agent_docs/specs/E4-05-surface-mesher.md` from `TEMPLATE.md` (inputs: a solid, chord and angle tolerance; edge-first sampling; uv pull-back; spade CDT and the `refine` classification; the insertion loop and its budget; seams and singular trims; orientation by `Face::reversed`; the default tolerances and O3's bound from the chord; the Onshape tolerance mapping and golden chord; `Error::NotImplemented` for anything unsupported), ADR-0031 and ADR-0032 `proposed` with their `dev_docs/adr/` symlinks and `zensical.toml` nav lines, and `CONVENTIONS.md`'s tag line. The user approves the spec on the issue | forced (ADR-0012: an `[SPEC]` item writes its spec before code; the roadmap's E4-05 is `[SPEC] [ORACLE]`; `workflow.md`, Docs: each ADR has its symlink and nav line) | `agent_docs/specs/E4-05-surface-mesher.md`, `agent_docs/adr/0031-spade-cdt-predicates.md`, `agent_docs/adr/0032-untagged-face-tags.md`, `dev_docs/adr/0031-*.md`, `dev_docs/adr/0032-*.md`, `zensical.toml`, `CONVENTIONS.md` | none (docs; `user` approval on the issue; the site build in the full gate) | M1 |
| [#1082] | `rumi_mesh::SurfaceMesh` (nodes; triangles by face tag, outward, the same `BTreeMap<String, Vec<[usize; 3]>>` shape as `VolumeMesh::boundary`; shells) and a legacy VTK writer for it (Tri3, cell data `face` = tag index) | `VolumeMesh::boundary`'s shape because `face_nodes` and the VTK cell writer then generalise; considered a `VolumeMesh` with empty `tets`, which fails `Euler` and `Watertightness` by construction | `crates/rumi-mesh/src/lib.rs`, `crates/rumi-mesh/src/vtk.rs` | `vtk.rs` unit: a tetrahedron's four triangles write the expected legacy VTK text (`oracle: spec` VTK file formats, Tri3 = 5) | above |
| [#1083] | `render.py --cell <field>` colours by a cell-data field | an option on the repo's renderer because every demo image comes from it; considered pyvista inline in the demo, a script no test covers | `tools/render/render.py`, `tools/render/test_render.py` | `test_render.py`: a two-cell mesh with `face` cell data renders two colours | above |
| [#1084] | Surface checks in `rumi-validate`: `Check::{ClosedManifold, SurfaceOrientation, SurfaceCoincident, SurfaceEuler}`, `Check::SURFACE`, `Validate for SurfaceMesh`: each undirected edge in exactly two triangles of opposite direction, no coincident node (spatial hash at `COINCIDENT`), signed volume > 0 per shell (`rumi-predicates`), V − E + F = 2 per shell; reuses `mesh.rs`'s skin edge pairing and `Site::Triangle` | a separate check list because ADR-0021 pins `Check::ALL` in tests and a surface mesh has no tets; considered extending `Check::ALL`, which edits ADR-0021's assertions (`tests-changed-approved`) for no gain | `crates/rumi-validate/src/surface.rs`, `crates/rumi-validate/src/lib.rs` | `tests/surface.rs` (new, `oracle: closed-form` a tetrahedron, an octahedron, one flipped triangle, one missing triangle, a duplicated node) | above |
| [#1085] | Crate `rumi-mesh-surf` (README, `Params { chord, angle }`, `mesh(&Brep, SolidId, &Params) -> Result<SurfaceMesh, Error>` returning `NotImplemented`), workspace member, spade's verified comment, the `mesh_fixture` example; O2 acceptance test skipped | forced (CLAUDE.md, Commands: each plan adds its crates to `members`; `workflow.md`, TDD: the first item writes them skipped); its own crate because the README's layer diagram names `rumi-mesh-surf`; considered a module in `rumi-mesh`, which would make the data crate depend on `rumi-brep` and spade | `Cargo.toml`, `crates/rumi-core/src/tolerance.rs` (`AngTol`, [#1106]), `crates/rumi-mesh-surf/{Cargo.toml,README.md,src/lib.rs,examples/mesh_fixture.rs}`, `crates/rumi-mesh-surf/tests/fixtures.rs` | `bar_is_watertight_and_exact` (ignored) | above |
| [#1086] | Edge sampling: each B-rep edge sampled once to the chord and angle tolerance (the sag of each chord on `Curve3D`, a node at each vertex), cached by `EdgeId` | edge-first because one sample list per edge is what makes adjacent faces conform (ADR-0005; roadmap Risks: edge-first meshing); considered per-face boundary sampling then snapping, which the Risks table names only as the fallback | `crates/rumi-mesh-surf/src/edges.rs`, `crates/rumi-mesh-surf/src/lib.rs` (`pub mod edges;`, CR [#1113]), `crates/rumi-mesh-surf/Cargo.toml` (`rumi-nurbs` dev-dependency, CR [#1113]) | unit: a straight edge is two nodes; a circle of r 10 at chord 0.01 mm has every chord's sag ≤ 0.01 (closed-form r(1 − cos θ/2)) | above |
| [#1087] | Per-face CDT: map each loop's edge samples into uv through its trim by the linear trim-to-edge parameter map `PcurveOnEdge` validates (inversion only for a sample that misses by more than the edge tolerance), constrain them in a spade CDT, classify with `refine(exclude_outer_faces(true), keep_constraint_edges(), with_max_additional_vertices(0))`, lift to 3D, orient by `Face::reversed` | the checked parameter map because `PcurveOnEdge` already bounds it to the edge tolerance; considered inversion for every sample, a Newton solve per node for nothing; spade's CDT because it is the workspace dependency E4-05 names; considered ear clipping, which cannot take the interior points of M3 | `crates/rumi-mesh-surf/src/face.rs`, `crates/rumi-mesh-surf/src/lib.rs` (`pub mod face;`, CR [#1114]), `crates/rumi-mesh-surf/Cargo.toml` (`spade`, CR [#1114]), `Cargo.lock` (CR [#1114]), `deny.toml` (`Zlib`, CR [#1115]) | unit: a planar square face with a square hole gives triangles whose area is outer − hole | above |
| [#1108] (CR [#1107]) | `rumi-mesh` README: `SurfaceMesh` under Key types and `write_vtk_surface` beside `write_vtk` | the stale doc [#1082]'s worker reported, because the README lists every public type and writer; considered folding it into [#1088], whose Files are `rumi-mesh-surf`'s | `crates/rumi-mesh/README.md` | none (docs; the gate) | [#1082] |
| [#1110] (CR [#1109]) | `render` README: `--cell NAME` under Use, and surface meshes in the intro | the stale doc [#1083]'s worker reported, because the README is the tool's usage reference; considered leaving the option to `render.py`'s header, which a reader of the README never sees | `tools/render/README.md` | none (docs; the gate) | [#1083] |
| [#1112] (CR [#1111]) | `rumi-validate` README: the four surface checks, `Check::SURFACE` and `Validate for SurfaceMesh` | the stale doc [#1084]'s worker reported, because the README lists every public type and check; considered folding it into [#1088], whose Files are `rumi-mesh-surf`'s | `crates/rumi-validate/README.md` | none (docs; the gate) | [#1084] |
| [#1088] | Assemble a solid: faces' triangles over shared edge nodes into one `SurfaceMesh`, tags per face (ADR-0032), the surface checks in debug builds; unskip O2 | node identity from the edge cache because a coordinate merge could weld nodes of different edges; considered a coincident-node merge (the Gmsh path's, [#711]'s hazard) | `crates/rumi-mesh-surf/src/lib.rs`, `crates/rumi-mesh-surf/tests/fixtures.rs` | `bar_is_watertight_and_exact` | above |
| [#1118] (CR [#1117]) | `rumi-mesh-surf` README: `mesh` implemented (Status line, tags and the debug-build check under Key types, O2 no longer ignored) | the stale doc [#1088]'s worker reported, because the crate README states its status and key types; considered leaving it to M3, which ships a README that says `NotImplemented` at M2's demo | `crates/rumi-mesh-surf/README.md` | none (docs; the gate) | [#1088] |
| [#1128] (CR [#1119]) | `SurfaceMesh` carries each shell's genus (`genus: Vec<u32>`, parallel to `shells`), `mesh()` fills it from the B-rep shell, `SurfaceEuler` wants V − E + F = 2(1 − g) | the review's fix because approved spec E4-05 (Outputs) reads the shell's declared genus and debug `mesh()` fails both genus-1 barrels; considered skipping the Euler check off genus 0, which drops the check where it matters | `crates/rumi-mesh/src/lib.rs`, `crates/rumi-mesh/src/vtk.rs` (test literal), `crates/rumi-mesh/README.md`, `crates/rumi-validate/src/surface.rs`, `crates/rumi-validate/README.md`, `crates/rumi-validate/tests/surface.rs` (construction only; new test), `crates/rumi-mesh-surf/src/lib.rs` | `tests/surface.rs`: a closed genus-1 torus passes with genus 1 (closed form V − E + F = 0) | [#1118] |
| [#1129] (CR [#1120]) | `face.rs`: a sample off by more than `max(edge.tolerance, BREP_DEFAULT)` is inverted and is `Error::Failed` when still off | the review's fix because spec E4-05 step 3 forbids a silent snap; considered the inversion's uv unchecked, today's code | `crates/rumi-mesh-surf/src/face.rs` | `face.rs` unit: a sample off the face beyond the tolerance gives `Failed` | [#1118] |
| [#1130] (CR [#1121]) | `mesh_fixture` prints the plan's demo line after `validate()` and exits non-zero on a mesh or check error | the review's fix because the M2 demo line is the milestone's stop condition; considered rewording the plan's demo to the example's output, which drops the face, triangle and check counts | `crates/rumi-mesh-surf/examples/mesh_fixture.rs`, `crates/rumi-mesh-surf/README.md` | none (example; the demo output in the done comment) | [#1118] |
| [#1123] | `face.rs`: two different nodes at one uv are `Error::Failed`, not dropped | review M2 round 1 finding 5 pulled in because spec E4-05 step 4 says so and `face.rs` changed in M2; considered leaving it a plain issue, which ships a silent wrong node in release | `crates/rumi-mesh-surf/src/face.rs` | `face.rs` unit: two node ids at one uv give `Failed` | [#1129] |
| [#1124] | `mesh()` refuses a chord or angle that is not finite and above zero (`Failed`) and a slit loop or trim (`NotImplemented`) | review M2 round 1 finding 6 pulled in because spec E4-05 names both refusals and `lib.rs` changed in M2; considered leaving it a plain issue, which lets a NaN chord mesh coarse silently | `crates/rumi-mesh-surf/src/lib.rs` | `lib.rs` unit: a NaN chord and a zero angle give `Failed` | [#1128] |
| [#1126] | `mesh()` builds the generated-tag collision set from untagged faces only | review M2 round 1 finding 8 pulled in because ADR-0032 generates a tag only for an untagged face; considered keeping the stricter set, which refuses a valid tag | `crates/rumi-mesh-surf/src/lib.rs` | `lib.rs` unit: a tagged face carrying a `brep:<i>` no face generates meshes; a collision with a generated tag still fails | [#1124] |
| [#1132] (CR [#1131]) | `Check::SurfaceEuler`'s doc comment: V − E + F = 2(1 − genus) per shell | the stale doc [#1128]'s worker reported, because the variant's doc is the public statement of the check; considered folding it into [#1128], whose Files omit `lib.rs` | `crates/rumi-validate/src/lib.rs` (doc comment) | none (comment-only; the gate's rustdoc) | [#1128] |
| [#1134] | `rumi-mesh-surf` README: the `mesh` bullet names the `Params` refusal (`Failed`) and the slit refusal (`NotImplemented`) | review M2 round 2 finding 2 pulled in because it is one clause in a file M2 changed; considered leaving it a plain issue, which ships a README silent on [#1124] | `crates/rumi-mesh-surf/README.md` | none (docs; the gate) | [#1124] |

### M3: Every fixture within the chord ✅ done 2026-10-26 GitHub: `P1077 M3: Every fixture within the chord`

Demo: `mesh_fixture` and `render.py --cell face` on `sphere.step`, `triplet.step` and the Cooke (the Cooke's lens caps
close up), and O3's per-solid table (nodes, triangles, area and volume against OCCT, worst centroid sag) on the PR.
Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1089] | O3 acceptance test skipped, and the spec's remaining tolerance constants in `rumi-core::tolerance` (O3's area and volume bound, each justified by the spec's derivation; `MESH_CHORD` and `MESH_ANGLE` landed in [#1085]) | forced (`workflow.md`, TDD; CLAUDE.md, Invariants: tolerances live in one place) | `crates/rumi-core/src/tolerance.rs`, `crates/rumi-mesh-surf/tests/fixtures.rs`, `crates/rumi-mesh-surf/Cargo.toml` (`serde`, `serde_json` dev-dependencies, CR [#1137]), `Cargo.lock` (CR [#1137]) | `every_fixture_meshes_watertight_within_chord` (ignored) | M2 |
| [#1090] | Curvature insertion: where a triangle's lifted centroid misses the surface by more than the chord, or its corner normals differ by more than the angle, `locate` its uv centroid and `insert` it unless it is `OnEdge` of a constraint; repeat to the spec's budget, then classify again; a face over budget is `Error::Failed` naming it | rumi's loop on spade's `insert` because spade refines by uv area and angle only, blind to 3D sag; considered `with_max_allowed_area` alone, which over-refines flat regions and misses stretched patches | `crates/rumi-mesh-surf/src/refine.rs`, `crates/rumi-mesh-surf/src/lib.rs` (`mod refine;`, CR [#1138]), `crates/rumi-mesh-surf/src/face.rs` (the call after the CDT, CR [#1138]), `crates/rumi-mesh-surf/src/edges.rs` (`EdgeCache::add_node`, CR [#1139]) | unit: a sphere octant patch meets the chord at every centroid (closed-form sag on r 10); a point on a constraint edge is skipped | above |
| [#1141] (CR [#1140]) | `rumi-mesh-surf` README: the Status line names point insertion (`refine`, to the chord and angle within `max_points_per_face`, else `Failed` naming the face); seams and poles with [#1091] | the stale doc [#1090]'s worker reported, because the README states what `mesh` does; considered folding it into [#1091], whose Files omit the README | `crates/rumi-mesh-surf/README.md` | none (docs; the gate) | [#1090] |
| [#1091] | Closed and degenerate faces: a seam edge (one edge, two trims of one face, at both domain ends) and a singular trim (a pole, `TrimKind::Singular`) in uv; one node per pole | its own item because the sphere's faces need it and the bar's do not; considered folding it into the CDT item, which then has two behaviours | `crates/rumi-mesh-surf/src/face.rs` | unit: `sphere.step`'s faces mesh with one node per pole and the seam's nodes shared | above |
| [#1143] (CR [#1142]) | `rumi-mesh-surf` README: the Status line names seams (two trims over one edge's nodes) and singular trims (one node per pole, slivers dropped) | the stale doc [#1091]'s worker reported, because the README states what `mesh` does; considered folding it into [#1092], whose Files omit the README | `crates/rumi-mesh-surf/README.md` | none (docs; the gate) | [#1091] |
| [#1146] (CR [#1144]) | Diagnose `triplet`'s face 0 edge 1 sample 17.8 µm off its face: dense-sample the surface against `closest_point`'s answer; fix the inversion if it stops at a local minimum, else return a CR with the measurement | the user's accept on [#1145] (CR [#1144] option 1) because a mesher inversion bug is in scope and the cheapest cause to rule out; considered healing the fixture (E3-10, the row "B-rep healing") and relaxing spec E4-05's 1 µm rule, both the user's | `crates/rumi-brep/src/query.rs` (`closest_point`), `crates/rumi-mesh-surf/src/face.rs` (only if the call changes), `crates/rumi-mesh-surf/tests/fixtures.rs` (new test only) | `fixtures.rs`: `triplet_edge_samples_lie_on_their_faces`; `query.rs` unit: the local minimum on a surface with a closed-form closest point | [#1091] |
| [#1148] (CR [#1147]) | `closest_point` brings a uv from `Surface::invert` into the knot domain before evaluating it (clamped in an open direction, wrapped in a closed one), and a candidate it still cannot evaluate drops out instead of failing the query | [#1092]'s worker found the Cooke aborts on [#1146]'s fallback evaluating u at -1e-7; the fix in the query because every caller shares it; considered catching the error in `face.rs`, which leaves the other callers exposed | `crates/rumi-brep/src/query.rs` | `query.rs` unit: an `invert` landing just outside the domain returns `Ok` with a uv inside it | [#1146] |
| [#1150] (CR [#1149]) | `face.rs` clamps each edge sample's pcurve uv into the knot domain in an open direction before evaluating or inserting it; a closed direction is left alone (seams, [#1091]) | [#1092]'s worker found the Cooke's face 0 aborts at u = 1 + 5.8e-8 in `face.rs`, which [#1148]'s query fix does not reach; in the mesher because the CDT vertices and `refine.rs`'s lifts come from that uv; considered clamping in `rumi-nurbs`' `evaluate`, which hides out-of-domain calls everywhere | `crates/rumi-mesh-surf/src/face.rs` | `face.rs` unit: a pcurve ending just past an open direction's domain meshes, every CDT uv inside it | [#1148] |
| [#1152] (CR [#1151]) | Diagnose the Cooke's solid 3 face 0 edge 0 sample 1.063 µm off its face (1 µm edge tolerance): dense-sample the true gap against `closest_point`'s answer and a clamped boundary; fix the mesher if wrong, else return a CR with the measurement | diagnose first, as the user chose on [#1145], because a 6% overshoot after a fresh clamp ([#1150]) may be the mesher's; considered escalating the spec rule at once, an approved spec changed on an unmeasured gap | `crates/rumi-brep/src/query.rs` (only for a fix), `crates/rumi-mesh-surf/src/face.rs` (only for a fix), `crates/rumi-mesh-surf/tests/fixtures.rs` (new test only) | `fixtures.rs`: `cooke_edge_samples_lie_on_their_faces` | [#1156], [#1157] |
| [#1156] (CR [#1153], [#1158], [#1160]) | `build()` widens an edge's tolerance to its edge-to-face gap (the largest distance from its 3D curve to each face using it), never tightening; above the ceiling `ToleranceAboveCeiling` | the user's accept on [#1155] because the edge tolerance then states the export's real gap and spec E4-05 step 3 stays as written; considered a fixed bound in step 3 (spec edit) and dropping the Cooke's solid 3 from O3, which weakens O3 on the main fixture | `crates/rumi-brep/src/builder.rs`, `crates/rumi-brep/README.md`, `crates/rumi-brep/src/mass.rs` (the `add_face` test helper's 3D curves only, CR [#1158]), tests only as CR [#1160] states: `crates/rumi-step/src/topology.rs` and `crates/rumi-step/tests/fixtures.rs` (the Cooke at `IMPORT_COOKE`), `crates/rumi-mesh-surf/src/edges.rs` (fixture 3D curves), `crates/rumi-mesh-surf/src/face.rs` (the off-face test refused by `build()`), `crates/rumi-validate/src/brep/tolerance.rs` (one fixture) | `builder.rs` unit: an edge 1.2 µm off its face is widened to its gap under a 2 µm ceiling and refused under 1 µm | [#1150] |
| [#1157] (CR [#1153]) | A named 2 µm import ceiling for the Cooke in `rumi-core::tolerance` (justified by [#1152]'s 1.253 µm), and O3 reads the Cooke at it; other fixtures keep `IMPORT_BOOLEAN` | the user's accept on [#1155] because the Cooke export's real gap is 1.253 µm; considered raising `IMPORT_BOOLEAN` for every fixture, which loosens the clean exports | `crates/rumi-core/src/tolerance.rs`, `crates/rumi-mesh-surf/tests/fixtures.rs` (O3's Cooke ceiling only) | `tolerance.rs` unit: `IMPORT_BOOLEAN` < `IMPORT_COOKE` < `FACET_SAG`, above the measured 1.253 µm (`PROBE` equals `IMPORT_BOOLEAN`) | [#1150] |
| [#1092] | Unskip O3 on all seven fixtures | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-mesh-surf/tests/fixtures.rs` | `every_fixture_meshes_watertight_within_chord` | [#1152] |
| [#1164] (CR [#1163]) | The workspace `Cargo.toml` builds `rumi-nurbs`, `rumi-brep` and `rumi-mesh-surf` at `opt-level = 2` in the dev profile, so the full gate with O3 unskipped fits a headless run's 1800 s | the user's `accept opt-level` on [#1162] because O3's `closest_point` loop runs about 10x slower unoptimised and the gate keeps its debug assertions; considered sampling O3 more sparsely, a test change (ADR-0011) that weakens the oracle | `Cargo.toml` (`[profile.dev.package.*]`, CR [#1163]) | none (build config): O3's debug wall time before and after, and the full gate under 1800 s | [#1092] |
| [#1170] (CR [#1165]) | `mesh_fixture` reads a `Cooke*` stem at `IMPORT_COOKE` and writes every solid; the README's example line matches | the review's fix because the M3 demo command fails on the Cooke since [#1156]; considered dropping the Cooke from the demo, which drops the main fixture | `crates/rumi-mesh-surf/examples/mesh_fixture.rs`, `crates/rumi-mesh-surf/README.md` (example line) | none (example; the Cooke demo command exits 0 in the done comment) | [#1092] |
| [#1171] (CR [#1166]) | O3 prints one row per solid (nodes, triangles, area and volume against OCCT, worst centroid distance) under `--nocapture`; no assertion changes | the review's fix because the M3 demo's table has no producer; considered a separate example, a second copy of O3's OCCT matching | `crates/rumi-mesh-surf/tests/fixtures.rs` (printing only) | none (output; the table in the done comment) | [#1092] |
| [#1172] (CR [#1167]) | Spec E4-05 steps 3 and 6b: trims shifted by whole periods within a loop, the CDT on unwrapped uv, the surface and normal evaluated at `query::wrap_period`; README Status line | the review's fix because a loop across a closed direction's end (M1's O1 prism) fails out-of-domain; considered `NotImplemented` for such loops, which refuses a solid M1 made valid | `crates/rumi-mesh-surf/src/face.rs`, `crates/rumi-mesh-surf/src/refine.rs`, `crates/rumi-mesh-surf/tests/periodic.rs` (new), `crates/rumi-mesh-surf/README.md` (Status line) | `periodic.rs`: `sector_across_the_domain_end_meshes` (O1's prism watertight, area and volume against 175 mm², 125 mm³) | [#1170] |
| [#1173] (CR [#1168]) | `builder.rs`'s `ToleranceAboveCeiling` and `Widened` docs and the `build()` comment name the edge-to-face gap | the review's fix because the docs contradict [#1156]; considered folding in spec E1-06, which is Core (CR [#1169], the user's) | `crates/rumi-brep/src/builder.rs` (comments only) | none (comment-only; the gate's rustdoc) | [#1156] |
| [#1180] (CR [#1169]) | Spec E1-06 Propagation: `build()` also widens each edge to its edge-to-face gap, never tightening; above the ceiling `ToleranceAboveCeiling` | the user's accept on [#1179] because the approved spec contradicts [#1156]; considered leaving it to the next E1-06 change, which keeps a wrong approved spec | `agent_docs/specs/E1-06-onbrep-port.md` (Propagation bullet) | none (docs; the site build in the full gate; [#1156]'s `builder.rs` unit covers the behaviour) | [#1173] |
| [#1174] | `normals_differ` skips only a corner whose normal fails and compares the other pairs | review M3 round 1 finding 6 pulled in because `refine.rs` changed in M3 and its doc says so; considered leaving it a plain issue, which leaves pole fans unchecked for angle | `crates/rumi-mesh-surf/src/refine.rs` | `refine.rs` unit: one failing corner and two diverging normals is bad | [#1172] |
| [#1175] | A new test: every triplet and Cooke solid meshes `Ok` | review M3 round 1 finding 8 pulled in because the two edge-sample tests pass on unrelated failures; considered editing them, an ADR-0011 change | `crates/rumi-mesh-surf/tests/fixtures.rs` (new test only) | `fixtures.rs`: `triplet_and_cooke_solids_mesh` | [#1171] |
| [#1176] | `build()` returns `Mismatch` when no sample of an edge on a face evaluates, instead of gap 0 | review M3 round 1 finding 9 pulled in because `builder.rs` changed in M3 and `NoChecker` builds miss it; considered leaving it to `PcurveOnEdge`, absent under `NoChecker` | `crates/rumi-brep/src/builder.rs` | `builder.rs` unit: an unevaluable trim gives `Mismatch` under `NoChecker` | [#1173] |
| [#1181] | `widened()`'s doc says it is empty when an edge's face gap is unmeasurable; the `rumi-brep` README names `build()`'s `Mismatch` for it | review M3 round 2 finding 2 pulled in because it is two doc lines in files M3 changed; considered `widened()` returning `Result`, a public signature change for a P3 | `crates/rumi-brep/src/builder.rs` (doc comment only), `crates/rumi-brep/README.md` | none (docs; the gate's rustdoc) | [#1176] |
| [#1184] (CR [#1167], round 2) | `face.rs` shifts each hole loop by whole periods to the copy nearest the outer ring's unwrapped (u, v) bounding-box centre (spec E4-05 step 3), so a hole across a closed direction's end is cut out | the user's accept on [#1183] because a hole one period from its outer ring gives a wrong mesh with no error; considered `NotImplemented` for such holes, which leaves step 3 partly unbuilt | `crates/rumi-mesh-surf/src/face.rs`, `crates/rumi-mesh-surf/tests/periodic.rs` | `periodic.rs`: a closed-direction face whose outer loop crosses the domain end, with a hole one period away, meshes watertight with the hole cut out | [#1172] |
| [#1186] (CR [#1185]) | `rumi-mesh-surf` README: the Status line names the hole-loop shift (by whole periods to the copy nearest the outer ring's (u, v) bounding-box centre) | the stale doc [#1184]'s worker reported, because the README states what `mesh` does; considered folding it into [#1184], whose Files omit the README | `crates/rumi-mesh-surf/README.md` (Status line) | none (docs; the gate) | [#1184] |

### M4: Matched to Onshape ✅ done 2026-10-26 GitHub: `P1077 M4: Matched to Onshape`

Demo: `python3 -I tools/oracle-onshape/tess.py --out "$(mktemp -d)"` (exit 0, one `<stem>.tess.json` per fixture with its document and
microversion ids, the sphere's facet radii within the chord), then `cargo test -p rumi-mesh-surf --test onshape` with
its per-part distance and area table on the PR, and `sh scripts/test-scripts.sh` printing `oracle-onshape: pass` and
`render: pass` (or `render: skip ([#1078]: ...)` where pyvista is missing). Proves: O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1093] | O4 acceptance test skipped: read `<stem>.tess.json`, compare per part (by product name) with the rumi mesh of that solid, symmetric vertex-to-triangle distance and area | forced (`workflow.md`, TDD); per part, not per face, because Onshape's face ids do not map to `rumi-brep` faces; considered a face map, which needs E3-09 v2 | `crates/rumi-mesh-surf/tests/onshape.rs` | `meshes_match_onshape_tessellation` (ignored) | M3 |
| [#1057] reuse | `scripts/tests/oracle-onshape.test.sh` and `scripts/tests/render.test.sh` run `python3 -I -m unittest discover -s tools/<dir> -p 'test_*.py'`; `render` exits 77 with `skip: [#1078]: setup.sh does not install pyvista` when `import pyvista` fails | one test file per suite because `scripts/test-scripts.sh` runs every `scripts/tests/*.test.sh` and reads exit 77 as a skip (its header); considered editing `test-scripts.sh`, which would special-case two suites in the runner | `scripts/tests/oracle-onshape.test.sh`, `scripts/tests/render.test.sh` | both pass under `sh scripts/test-scripts.sh`; a canned failing `test_*.py` in a temp dir turns `oracle-onshape` red | above |
| [#1094] | `tools/oracle-onshape/tess.py`: for each fixture, `mass.py`'s scratch import (imported helpers, not copied), then `tessellatedfaces` at the spec's chord and angle, written as `fixtures/step/<stem>.tess.json` (mm, per part: vertices, triangles; ids for provenance); refuses on the sphere's radius or sag check; README (scratch documents stay) and `onshape-manual.md` gain the step | `mass.py`'s import and auth reused because the protocol is the same and they are verified live; considered a manual export from the Onshape UI, which loses the ids and the fixed tolerances (E3-11) | `tools/oracle-onshape/tess.py`, `tools/oracle-onshape/test_tess.py`, `tools/oracle-onshape/README.md`, `agent_docs/oracles/onshape-manual.md` | `test_tess.py` (offline: request fields, m to mm on a canned reply, the sphere refusal) | above |
| [#1095] | Run `tess.py` live, commit the seven `<stem>.tess.json`, unskip O4 | forced (`workflow.md`, TDD: the last item unskips; E3-11: goldens are recorded, not computed) | `fixtures/step/*.tess.json`, `crates/rumi-mesh-surf/tests/onshape.rs` | `meshes_match_onshape_tessellation` | above |
| [#1190] (CR [#1188], [#1189]) | `tess.py` loads `mass.py` from its own directory so M4's `python3 -I` demo command runs; its docstring and README state the reply layout [#1095] confirmed live | the stale docs [#1095]'s worker reported, because `-I` leaves the script's directory off `sys.path` and the demo uses it; considered dropping `-I` from the docs and the demo, which drops the isolation every oracle tool runs under | `tools/oracle-onshape/tess.py`, `tools/oracle-onshape/test_tess.py`, `tools/oracle-onshape/README.md` | `test_tess.py`: `runpy` of `tess.py` under `python3 -I` exits 0 (no live call) | [#1095] |
| [#1198] (CR [#1191]) | `11-quirks.md` gains a line: since [#1190] `python3 -I tools/oracle-onshape/tess.py` runs, superseding [#1095]'s line | review M4 round 1 finding 1, because the quirk now gives the opposite instruction; considered editing [#1095]'s line, which the append-only rule forbids | `agent_docs/knowledge/11-quirks.md` (append only) | none (docs; the gate) | [#1190] |
| [#1199] (CR [#1192]) | `tess.py` reads `reply["bodies"]` only; a bare list or a reply without `bodies` is `Refusal` | review M4 round 1 finding 2, because [#1095]'s live run showed the object and the list branch is untested; considered a test for the list branch, which keeps a path no reply takes | `tools/oracle-onshape/tess.py`, `tools/oracle-onshape/test_tess.py` | `test_tess.py`: a bare-list reply is refused | [#1198] |
| [#1194] | `tess.py`'s sphere check: docstring says 1.5 chords, `COINCIDENT` parsed from `tolerance.rs`, refused when no `sphere` record was checked | review M4 round 1 findings 4, 7, 8 pulled in because they are one function of a file M4 created; considered leaving them a plain issue, which ships a copied tolerance and a unit check that can be skipped | `tools/oracle-onshape/tess.py`, `tools/oracle-onshape/test_tess.py` | `test_tess.py`: `COINCIDENT` read as 1e-6; a run without `sphere` is refused (fake client) | [#1199] |
| [#1193] | `tess.py` takes only `--out <dir>` (default `fixtures/step`), exits 2 on any other argument and refuses an existing target, all before any Onshape call; the docs and the M4 demo write to a temp directory | review M4 round 1 finding 3 pulled in because `--help` ran live in the review and the documented command dirties the immutable goldens; considered `--overwrite`, which still lets the documented command dirty them | `tools/oracle-onshape/tess.py`, `tools/oracle-onshape/test_tess.py`, `tools/oracle-onshape/README.md`, `agent_docs/oracles/onshape-manual.md` | `test_tess.py`: `--help` and an unknown argument exit 2, an existing target is refused, no client call | [#1194] |
| [#1197] | The `rumi-mesh-surf` README's Test section names `tests/onshape.rs` and its goldens; the `oracle-onshape` README's Offline list names the tess tests | review M4 round 1 finding 9 pulled in because it is one clause in each of two files M4 changed; considered leaving it a plain issue | `crates/rumi-mesh-surf/README.md`, `tools/oracle-onshape/README.md` | none (docs; the gate) | [#1193] |
| [#1204] (CR [#1200]) | `tess.py`'s docstring names the `--out` write path; the README and `onshape-manual.md` name the no-`sphere.step` refusal | review M4 round 2 finding 1 (blocking) and finding 5 in one item because all three are doc lines on one behaviour; considered two items, two dispatches for three lines | `tools/oracle-onshape/tess.py` (docstring only), `tools/oracle-onshape/README.md`, `agent_docs/oracles/onshape-manual.md` | none (docs; the gate) | [#1197] |
| [#1201] | `tess.py` refuses an `--out` that exists and is not a directory, before the client is built | review M4 round 2 finding 2 pulled in because it is one check in a file M4 created and it otherwise spends a live run; considered moving the `mkdir` up, which creates the directory on a run that then refuses | `tools/oracle-onshape/tess.py`, `tools/oracle-onshape/test_tess.py` (new test only) | `test_tess.py`: `--out` naming a file is refused, no client built | [#1204] |
| [#1202] | `mass.py` refuses any argument (usage, exit 2) before any Onshape call | review M4 round 2 finding 3 pulled in because it is the hazard [#1193] closed in `tess.py`, small and named; considered leaving it a plain issue, which leaves `mass.py --help` creating seven Onshape documents | `tools/oracle-onshape/mass.py`, `tools/oracle-onshape/test_mass.py` (new test only), `tools/oracle-onshape/README.md` | `test_mass.py`: `--help` and an unknown argument return 2, no client built | [#1201] |
| [#1205] | `tess.py` refuses an `--out` that is a dangling symlink or sits under a non-directory, before the client is built | review M4 round 3 finding 1 pulled in because it is the rest of [#1201]'s check in a file M4 created; considered leaving it a plain issue, which keeps two paths that spend a live run and crash | `tools/oracle-onshape/tess.py`, `tools/oracle-onshape/test_tess.py` (new tests only) | `test_tess.py`: `--out <file>/sub` and a dangling symlink are refused, no client built | [#1202] |
| [#1206] | The `oracle-onshape` README and `tess.py`'s docstring name [#1201]'s and [#1202]'s refusals | review M4 round 3 finding 2 pulled in because it is two doc clauses in files M4 changed; considered leaving it a plain issue | `tools/oracle-onshape/README.md`, `tools/oracle-onshape/tess.py` (docstring only) | none (docs; the gate) | [#1205] |
| [#1207] | `tess.py` drops [#1201]'s `--out` check, which [#1205]'s nearest-ancestor check subsumes | review M4 round 4 finding 1 pulled in because it is two lines in a file M4 created; considered keeping both checks, two branches for one refusal | `tools/oracle-onshape/tess.py` | none new: [#1201]'s test still covers it | [#1206] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A trimmed B-spline face of the Cooke does not meet the chord without a point on a trim boundary (kill row T / R6) | the Cooke fails O3 (a face over its insertion budget) | the orchestrator escalates the kill question at once (edge-first is already the shape; next: Gmsh's `tessellate` as v2's surface mesh, or continue) |
| Edge and pcurve parameters disagree beyond the edge tolerance (fitted pcurves, ADR-0029's cubic fit) | uv samples off the 3D samples | inversion fallback per sample; O3's node-on-face and centroid checks catch it |
| Onshape's chord unit or semantics differ from rumi's | O4 compares different meshes | `tess.py`'s sphere sag check refuses before any golden is written |
| The Cooke's goldens over 5 MB | E0-05's fixture policy | the spec picks the golden chord from the Cooke's area; the item stops and returns a CR if a file is over |
| Stretched uv patches make the insertion loop long | slow tests | the spec's budget per face; `Error::Failed` past it, never a silent coarse face |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-24 headless: row T split; E3-10 healing and the exit "a fixture with a gap sews and reports what changed"
  move to a new row "B-rep healing" after T, which keeps them whole (T as written was two specs, two `[SPEC]`
  approvals and about 30 items; P's 4x overrun). T's exit becomes "Watertight surface meshes of the fixtures,
  matched to OCCT and Onshape" (row: Choose, add or reorder rows).
- 2026-10-24 headless: "matched to OCCT" is OCCT's mass properties (`<stem>.mass.json`, R5's existing oracle), not
  OCCT's tessellation; `tessellate` stays unbuilt (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-24 headless: [#987], which the row absorbs, is related: its condition does not hold for a CDT mesher
  (Non-goals) (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-24 headless: spade is not a new dependency (`[workspace.dependencies]` since fdfa5b4; "Depend" in
  `06-licenses.md`; E4-05 names it), so no user decision (row: Choose, add or reorder rows).
- 2026-10-24 critic (claude-fable-5-1), applied: 1 (O1's prism fails `PcurveOnEdge` today: M1 gains the checker
  wrap item and spec E1-06's line); 2 ([#1057]'s Files are `scripts/tests/*.test.sh`, the skip cites an issue);
  3 (classification only through `refine`); 4 (`locate` before `insert`); 5 (`render.py --cell`, a new item);
  7 (the kill signal is the insertion budget, not a node count that `keep_constraint_edges` makes tautological);
  8 (O4 names the gate); 9 (B-spline solids routed at `MASS_OCCT_BSPLINE_REL`, pairing as `fixtures.rs`); 10 (ADR
  symlinks and nav lines); 11 (the untagged tag is ADR-0032 and a `CONVENTIONS.md` line); 12 (dependencies stated);
  13 (README notes the scratch documents); Approach: the linear trim-to-edge map with inversion as fallback,
  `mesh.rs`'s edge pairing reused, `SurfaceMesh` in `VolumeMesh::boundary`'s shape.
- 2026-10-24 critic, rejected: 2's `check.sh:27` trigger (`check.sh` is a security trigger for `director/merge.sh`,
  so the plan PR would not merge headless; the full gate runs the suites; Non-goals); 6's `(user)` on the split (the
  roadmap's Decision rights give adding and reordering rows to the director, as P's split from "STEP reader and
  OCCT oracle" was; the exit criterion moves whole to the new row, nothing is dropped).
- 2026-10-24 headless: approved, 4 milestones, 19 work items, no contested Approach cell (row: Choose, add or
  reorder rows).
- 2026-10-24 headless: [#1059] from absorb to related: [#1058]'s item removed the `periods` copy, but the
  `xyz` and `SAMPLES_PER_SPAN` copies need `query.rs` edits with no behaviour to test, which
  `scripts/check-tests-touched.sh` refuses alone (the issue says so); they wait for the next change to either file,
  and the PR body drops `Closes #1059` (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: Review M1 round 1 (1 blocking, 3 backlog). Finding 1 filed as two CRs: [#1097] (README and
  `mass.rs` doc, not Core) accepted, item [#1099]; [#1098] (approved spec E3-05's Algorithm 4, Core) escalated to the user
  (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: backlog [#1100] into M1 (row: Split, CR triage, commit order, wave dispatch); [#1101] and
  [#1102] stay plain issues (roadmap table, rewritten by `/roadmap next`; a caching nit with no behaviour to test).
- 2026-10-24 [#1103] (user): accept
- 2026-10-24 headless: CR [#1098] accepted through [#1103]; its item [#1104] in M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: Review M1 round 2 (0 blocking, 1 backlog); backlog [#1105] into M1 (row: Split, CR triage,
  commit order, wave dispatch).
- 2026-10-24 headless: review M1 round 3: 0 blocking, nothing pulled in; rounds 1/2/3 counted 2/1/0 (blocking plus
  pulled in) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: M1 accepted: O1 has a machine oracle (closed-form; `sector_across_the_domain_end_integrates`
  green), and M1 exercised no `proposed` ADR (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-24 headless: M2's demo line reads `8 nodes, 12 triangles` (the spec's count for the bar: six planar faces of two
  triangles over its eight corners), not the placeholder `1077 nodes, <m> triangles`; the E4-05 spec's approval and
  `AngTol` (Core `rumi-core::tolerance`, outside [#1085]'s Files) go to the user on [#1081]'s escalation (row: Split, CR
  triage, commit order, wave dispatch).
- 2026-10-24 [#1106] (user): approve
- 2026-10-24 headless: [#1106]'s `approve` applied: spec E4-05 Status approved; [#1085]'s Files gain
  `crates/rumi-core/src/tolerance.rs` for `AngTol` (rad, checked constructor, accessor) beside `DistTol` (row: Split, CR
  triage, commit order, wave dispatch).
- 2026-10-24 headless: [#1082]'s worker reported `crates/rumi-mesh/README.md` stale; CR [#1107] (not Core) accepted,
  item [#1108] in M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: [#1083]'s worker reported `tools/render/README.md` stale; CR [#1109] (not Core) accepted,
  item [#1110] in M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: [#1084]'s worker reported `crates/rumi-validate/README.md` stale; CR [#1111] (not Core) accepted,
  item [#1112] in M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: `MESH_CHORD`, `MESH_ANGLE`, `DEFAULT_FACE_BUDGET` and `Params::default()` move from [#1089] to
  [#1085], inside its Files, because O2's test and `mesh_fixture` need them and an inline tolerance breaks the
  invariant (row: Split, CR triage, commit order, wave dispatch).

* 2026-10-24 headless: CR [#1113] accepted (row: Split, CR triage): [#1086]'s Files gain `rumi-mesh-surf`'s `lib.rs`
  module line and `rumi-nurbs` as a dev-dependency (a workspace path crate already below it through `rumi-brep`, so
  no new dependency); no new work item

- 2026-10-24 headless: CR [#1114] accepted (row: Split, CR triage): [#1087]'s Files gain `rumi-mesh-surf`'s `lib.rs`
  module line, `spade` in its manifest (already a workspace dependency, ADR-0031) and `Cargo.lock`; no new work item
- 2026-10-24 [#1116] (user): accept
- 2026-10-24 headless: CR [#1115] accepted through [#1116] (row: adding a dependency, the user's): [#1087]'s Files
  gain `deny.toml`'s `"Zlib"` allow line (foldhash 0.2.0, via spade's hashbrown); no new work item
- 2026-10-24 headless: [#1088]'s worker reported `crates/rumi-mesh-surf/README.md` stale; CR [#1117] (not Core) accepted,
  item [#1118] in M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-25 headless: review M2 round 1, 3 blocking: CRs [#1119], [#1120], [#1121] accepted (code to approved spec
  E4-05 and the plan's demo line), items [#1128], [#1129], [#1130] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-25 headless: backlog [#1123], [#1124], [#1126], [#1127] into M2 (row: Split, CR triage, commit order, wave
  dispatch); [#1122] (a Core spec edit) and [#1125] (M3 scope) stay plain issues.
- 2026-10-25 headless: [#1128]'s worker reported `crates/rumi-validate/src/lib.rs:60` stale; CR [#1131] (not Core)
  accepted, item [#1132] in M2 (row: Split, CR triage, commit order, wave dispatch). Its report of spec E4-05:49
  dropped: the line already reads the shell's declared genus.
- 2026-10-25 headless: [#1127] back to the backlog, out of M2 (row: Split, CR triage, commit order, wave dispatch):
  `check-tests-touched.sh` refuses a code-only hunk with no test, and a dropped `.clone()` has none to write; it rides
  with [#1125], M3's `face.rs` change that has its own test.
- 2026-10-25 headless: review M2 round 2, 0 blocking; backlog [#1134] into M2 (row: Split, CR triage, commit order,
  wave dispatch); [#1133] stays a plain issue (`AngTol::new` refuses the input its test would need).
- 2026-10-25 headless: review M2 round 3, 0 blocking, nothing pulled in; M2 ticked. Acceptance escalated as a demo
  request: O2 lists a `user` oracle and ADR-0031 and ADR-0032 (`proposed`) take their verdict at M2's demo (row: user).
- 2026-10-25 [#1135] (user): go
- 2026-10-25 headless: M2 accepted through [#1135]; ADR-0031 and ADR-0032 accepted (Decision as built, plus a Verdict).
- 2026-10-25 headless: CR [#1137] accepted (row: Split, CR triage, commit order, wave dispatch): [#1089]'s Files gain
  `rumi-mesh-surf`'s `serde` and `serde_json` dev-dependencies (already workspace dependencies, as `rumi-step` uses them)
  and `Cargo.lock`, so O3's test reads `<stem>.mass.json`; no new work item
- 2026-10-25 headless: CR [#1138] accepted (row: Split, CR triage, commit order, wave dispatch): [#1090]'s Files gain
  `rumi-mesh-surf`'s `lib.rs` (`mod refine;`) and `face.rs` (the call after the CDT, so the loop runs inside `mesh()`;
  no later M3 item wires it in); no new work item
- 2026-10-25 headless: CR [#1139] accepted (row: Split, CR triage, commit order, wave dispatch): [#1090]'s Files gain
  `rumi-mesh-surf`'s `edges.rs` (`EdgeCache::add_node`, so an inserted point gets a node id from the cache's one
  counter, spec E4-05 step 6d); no new work item
- 2026-10-25 headless: [#1090]'s worker reported `crates/rumi-mesh-surf/README.md` stale; CR [#1140] (not Core)
  accepted, item [#1141] in M3 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-25 headless: [#1091]'s worker reported `crates/rumi-mesh-surf/README.md` stale; CR [#1142] (not Core)
  accepted, item [#1143] in M3 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-25 [#1145] (user): accept
- 2026-10-25 headless: CR [#1144] accepted through [#1145] as option 1: item [#1146] in M3 before [#1092], whose
  After gains [#1146].
- 2026-10-25 headless: CR [#1147] accepted (row: Split, CR triage, commit order, wave dispatch): [#1092]'s worker found O3
  aborts on the Cooke in `closest_point` (an inverted uv 1e-7 outside the knot domain); item [#1148] in M3 before [#1092].
- 2026-10-25 headless: CR [#1149] accepted (row: Split, CR triage, commit order, wave dispatch): [#1092]'s worker found O3
  aborts on the Cooke's face 0 in `face.rs` (a pcurve uv 5.8e-8 past the knot domain); item [#1150] in M3 before [#1092].
  Fixtures before the Cooke pass.
- 2026-10-25 headless: CR [#1151] accepted (row: Split, CR triage, commit order, wave dispatch): O3 now reaches the
  Cooke's solid 3 and fails on an edge sample 1.063 µm off face 0 (1 µm tolerance); diagnosis item [#1152] in M3 before
  [#1092]. A real gap comes back as a CR for the user (spec E4-05 step 3, the import tolerance).
- 2026-10-25 [#1155] (user): accept
- 2026-10-25 CR [#1153] accepted ([#1155], user): the Cooke's solid 3 edge 0 really lies 1.253 µm off its face; items
  [#1156] (the builder widens an edge to its edge-to-face gap) and [#1157] (O3 reads the Cooke at a 2 µm ceiling) in M3
  before [#1152]. Risk noted on [#1156]: rumi-step's existing tests read the Cooke at 1 µm; a failure there returns a CR.
- 2026-10-25 headless: [#1157]'s test bounds `IMPORT_COOKE` by `FACET_SAG`, not `PROBE`, which equals `IMPORT_BOOLEAN`
  (row: Split, CR triage, commit order, wave dispatch). CR [#1158] from [#1156]: six existing `rumi-brep` test fixtures
  have 3D edge curves off their faces; editing them is ADR-0011's, escalated to the user.
- 2026-10-25 [#1159] (user): accept
- 2026-10-25 CR [#1158] accepted ([#1159], user): [#1156] may move the 3D curves of six existing `rumi-brep` test
  fixtures (`builder::tests::domain_round_off_on_a_long_curve_builds` and `mass.rs`'s `add_face` helper) onto their
  faces, inputs only; no assertion, tolerance or expected value changes. [#1156]'s Files gain `mass.rs`; it is unblocked.
  The PR's `tests-changed-approved` label stays the user's to apply (ADR-0011).
- 2026-10-25 [#1161] (user): accept
- 2026-10-25 CR [#1160] accepted ([#1161], user): [#1156] may edit 12 more existing tests as the CR states: the
  seven `rumi-step` Cooke tests read it at `IMPORT_COOKE` (call argument), the `rumi-mesh-surf` `edges.rs` and
  `rumi-validate` `tolerance.rs` fixtures get 3D curves on their faces (inputs), and `face.rs`'s off-face test is
  rewritten so `build()` refuses the edge (an assertion). [#1156]'s Files gain those files; it is unblocked. The PR's
  `tests-changed-approved` label stays the user's to apply (ADR-0011).
- 2026-10-26 [#1162] (user): accept opt-level
- 2026-10-26 CR [#1163] accepted ([#1162], user): the full gate with O3 unskipped ran past 1800 s (O3 1503 s in
  debug, 314 s in release); item [#1164] in M3 after [#1092] sets `opt-level = 2` for `rumi-nurbs`, `rumi-brep` and
  `rumi-mesh-surf` in the dev profile. Landed in this run, before the push, because no full gate can pass without it.
- 2026-10-26 headless: review M3 round 1: 4 blocking. CRs [#1165], [#1166], [#1167], [#1168] accepted (row: Split, CR
  triage, commit order, wave dispatch) as items [#1170], [#1171], [#1172], [#1173]; CR [#1169] (spec E1-06, Core) is the
  user's.
- 2026-10-26 headless: backlog [#1174], [#1175], [#1176], [#1177] into M3 (row: Split, CR triage, commit order, wave
  dispatch); [#1178] stays a plain issue; finding 7 folded into [#1059].
- 2026-10-26 [#1179] (user): accept
- 2026-10-26 headless: CR [#1169] accepted through [#1179]; its item [#1180] in M3 after [#1173] (row: Split, CR triage,
  commit order, wave dispatch).
- 2026-10-26 headless: [#1177] back to a plain issue, out of M3: `scripts/check-tests-touched.sh` refuses its
  visibility-only change without a test, and `edges.rs`'s `add_node` numbering test already exists, so a new one
  would be padding; it waits for the next change to `edges.rs` with behaviour, as [#1059] does (row: Split, CR
  triage, commit order, wave dispatch).
- 2026-10-26 headless: review M3 round 2: 1 blocking, the hole-loop shift of spec E4-05 step 3, which leaves CR [#1167]
  open after [#1172]: a dispute, escalated to the user. Backlog [#1181] into M3 (row: Split, CR triage, commit order,
  wave dispatch); [#1182] stays a plain issue (the reviewer recommends no change).
- 2026-10-26 [#1183] (user): accept
- 2026-10-26 headless: CR [#1167] dispute [#1183] accepted: work item [#1184] in M3 after [#1172], then review M3 round 3 (row: Split, CR
  triage, commit order, wave dispatch).
- 2026-10-26 headless: CR [#1185] (stale doc from [#1184]) accepted; its item [#1186] in M3 after [#1184] (row: Split, CR
  triage, commit order, wave dispatch).
- 2026-10-26 headless: review M3 round 3: 0 blocking, nothing pulled in; CR [#1167] resolved by [#1184]. Backlog [#1187]
  stays a plain issue: no behaviour change, so `scripts/check-tests-touched.sh` refuses it without a test, as for [#1177]
  (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-26 headless: M3 accepted: O3 has machine oracles (`reference` OCCT `occ.getMass`, `property` the surface
  checks and the sag bound), `every_fixture_meshes_watertight_within_chord` green in the full gate (row: Choose, add or
  reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-26 headless: CRs [#1188], [#1189] (stale docs from [#1095]) accepted; their item [#1190] in M4 after [#1095]
  (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-26 headless: review M4 round 1: 2 blocking. CRs [#1191], [#1192] accepted, items [#1198], [#1199] (row: Split, CR
  triage, commit order, wave dispatch). Backlog [#1193], [#1194], [#1197] into M4; [#1195], [#1196] stay plain issues
  (an ADR-0011 test change, and a Core spec choice). The reviewer ran `tess.py --help` live: seven extra Onshape
  scratch documents, goldens restored; [#1193] closes that path. The M4 demo writes to a temp directory
  (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-26 headless: review M4 round 2: 1 blocking (CR [#1200], accepted, item [#1204]); backlog [#1201], [#1202],
  [#1204] (finding 5) into M4; [#1203] stays a plain issue (an ADR-0011 test change). Counts: round 1 2+3, round 2
  1+3 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-26 headless: review M4 round 3: 0 blocking; CRs [#1188], [#1189], [#1191], [#1192], [#1200] resolved. Backlog
  [#1205], [#1206] into M4, so M4 is not ticked; round 4 follows. Counts: 2+3, 1+3, 0+2 (row: Split, CR triage, commit
  order, wave dispatch).
- 2026-10-26 headless: review M4 round 4: 0 blocking; carried CRs resolved. Backlog [#1207] into M4, so round 5
  follows. Counts: 2+3, 1+3, 0+2, 0+1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-26 headless: review M4 round 5: 0 blocking, nothing pulled in. M4 accepted: O4 has a machine oracle
  (`fixture` Onshape `tessellatedfaces` goldens recorded live by `tess.py` in [#1095]), `meshes_match_onshape_tessellation`
  green in the full gate and `scripts/test-scripts.sh` printing `oracle-onshape: pass` (row: Choose, add or reorder rows
  (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-26 headless: catch-up merge of `origin/main` (2837ef8, a workflow update): `catchup.sh` clean, full gate green.
- 2026-10-26 headless: `CLAUDE.md` commands re-verified: `scripts/setup.sh`, the Gmsh venv `PATH`, `scripts/check.sh` (full,
  green on the merged head), `scripts/check.sh --fast`, `rumi tools` (lists `mesh`, `inspect`, `thermal_steady`, ...),
  `tools/oracle-onshape/mass.py`, `docs/agent-guide.md`, and the `rumi-mcp-mesh`, `rumi-mcp-thermal`,
  `rumi-mcp-structural` binaries all exist; no command changed.
- 2026-10-26 headless: plan done; roadmap row T marked done (row: Choose, add or reorder rows (`/roadmap next`),
  milestone acceptance within the plan).
- 2026-10-26 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#1003]: https://github.com/ELEOptics/rumi/issues/1003
[#1004]: https://github.com/ELEOptics/rumi/issues/1004
[#1005]: https://github.com/ELEOptics/rumi/issues/1005
[#1006]: https://github.com/ELEOptics/rumi/issues/1006
[#1007]: https://github.com/ELEOptics/rumi/issues/1007
[#1012]: https://github.com/ELEOptics/rumi/issues/1012
[#1013]: https://github.com/ELEOptics/rumi/issues/1013
[#1057]: https://github.com/ELEOptics/rumi/issues/1057
[#1058]: https://github.com/ELEOptics/rumi/issues/1058
[#1059]: https://github.com/ELEOptics/rumi/issues/1059
[#1060]: https://github.com/ELEOptics/rumi/issues/1060
[#1077]: https://github.com/ELEOptics/rumi/issues/1077
[#1079]: https://github.com/ELEOptics/rumi/issues/1079
[#1080]: https://github.com/ELEOptics/rumi/issues/1080
[#1081]: https://github.com/ELEOptics/rumi/issues/1081
[#1082]: https://github.com/ELEOptics/rumi/issues/1082
[#1083]: https://github.com/ELEOptics/rumi/issues/1083
[#1084]: https://github.com/ELEOptics/rumi/issues/1084
[#1085]: https://github.com/ELEOptics/rumi/issues/1085
[#1086]: https://github.com/ELEOptics/rumi/issues/1086
[#1087]: https://github.com/ELEOptics/rumi/issues/1087
[#1088]: https://github.com/ELEOptics/rumi/issues/1088
[#1089]: https://github.com/ELEOptics/rumi/issues/1089
[#1090]: https://github.com/ELEOptics/rumi/issues/1090
[#1091]: https://github.com/ELEOptics/rumi/issues/1091
[#1092]: https://github.com/ELEOptics/rumi/issues/1092
[#1093]: https://github.com/ELEOptics/rumi/issues/1093
[#1094]: https://github.com/ELEOptics/rumi/issues/1094
[#1095]: https://github.com/ELEOptics/rumi/issues/1095
[#1096]: https://github.com/ELEOptics/rumi/issues/1096
[#1097]: https://github.com/ELEOptics/rumi/issues/1097
[#1098]: https://github.com/ELEOptics/rumi/issues/1098
[#1099]: https://github.com/ELEOptics/rumi/issues/1099
[#1100]: https://github.com/ELEOptics/rumi/issues/1100
[#1101]: https://github.com/ELEOptics/rumi/issues/1101
[#1102]: https://github.com/ELEOptics/rumi/issues/1102
[#1103]: https://github.com/ELEOptics/rumi/issues/1103
[#1104]: https://github.com/ELEOptics/rumi/issues/1104
[#1105]: https://github.com/ELEOptics/rumi/issues/1105
[#1106]: https://github.com/ELEOptics/rumi/issues/1106
[#1107]: https://github.com/ELEOptics/rumi/issues/1107
[#1108]: https://github.com/ELEOptics/rumi/issues/1108
[#1109]: https://github.com/ELEOptics/rumi/issues/1109
[#1110]: https://github.com/ELEOptics/rumi/issues/1110
[#1111]: https://github.com/ELEOptics/rumi/issues/1111
[#1112]: https://github.com/ELEOptics/rumi/issues/1112
[#1113]: https://github.com/ELEOptics/rumi/issues/1113
[#1114]: https://github.com/ELEOptics/rumi/issues/1114
[#1115]: https://github.com/ELEOptics/rumi/issues/1115
[#1116]: https://github.com/ELEOptics/rumi/issues/1116
[#1117]: https://github.com/ELEOptics/rumi/issues/1117
[#1118]: https://github.com/ELEOptics/rumi/issues/1118
[#1119]: https://github.com/ELEOptics/rumi/issues/1119
[#1120]: https://github.com/ELEOptics/rumi/issues/1120
[#1121]: https://github.com/ELEOptics/rumi/issues/1121
[#1122]: https://github.com/ELEOptics/rumi/issues/1122
[#1123]: https://github.com/ELEOptics/rumi/issues/1123
[#1124]: https://github.com/ELEOptics/rumi/issues/1124
[#1125]: https://github.com/ELEOptics/rumi/issues/1125
[#1126]: https://github.com/ELEOptics/rumi/issues/1126
[#1127]: https://github.com/ELEOptics/rumi/issues/1127
[#1128]: https://github.com/ELEOptics/rumi/issues/1128
[#1129]: https://github.com/ELEOptics/rumi/issues/1129
[#1130]: https://github.com/ELEOptics/rumi/issues/1130
[#1131]: https://github.com/ELEOptics/rumi/issues/1131
[#1132]: https://github.com/ELEOptics/rumi/issues/1132
[#1133]: https://github.com/ELEOptics/rumi/issues/1133
[#1134]: https://github.com/ELEOptics/rumi/issues/1134
[#1135]: https://github.com/ELEOptics/rumi/issues/1135
[#1137]: https://github.com/ELEOptics/rumi/issues/1137
[#1138]: https://github.com/ELEOptics/rumi/issues/1138
[#1139]: https://github.com/ELEOptics/rumi/issues/1139
[#1140]: https://github.com/ELEOptics/rumi/issues/1140
[#1141]: https://github.com/ELEOptics/rumi/issues/1141
[#1142]: https://github.com/ELEOptics/rumi/issues/1142
[#1143]: https://github.com/ELEOptics/rumi/issues/1143
[#1144]: https://github.com/ELEOptics/rumi/issues/1144
[#1145]: https://github.com/ELEOptics/rumi/issues/1145
[#1146]: https://github.com/ELEOptics/rumi/issues/1146
[#1147]: https://github.com/ELEOptics/rumi/issues/1147
[#1148]: https://github.com/ELEOptics/rumi/issues/1148
[#1149]: https://github.com/ELEOptics/rumi/issues/1149
[#1150]: https://github.com/ELEOptics/rumi/issues/1150
[#1151]: https://github.com/ELEOptics/rumi/issues/1151
[#1152]: https://github.com/ELEOptics/rumi/issues/1152
[#1153]: https://github.com/ELEOptics/rumi/issues/1153
[#1155]: https://github.com/ELEOptics/rumi/issues/1155
[#1156]: https://github.com/ELEOptics/rumi/issues/1156
[#1157]: https://github.com/ELEOptics/rumi/issues/1157
[#1158]: https://github.com/ELEOptics/rumi/issues/1158
[#1159]: https://github.com/ELEOptics/rumi/issues/1159
[#1160]: https://github.com/ELEOptics/rumi/issues/1160
[#1161]: https://github.com/ELEOptics/rumi/issues/1161
[#302]: https://github.com/ELEOptics/rumi/issues/302
[#711]: https://github.com/ELEOptics/rumi/issues/711
[#834]: https://github.com/ELEOptics/rumi/issues/834
[#859]: https://github.com/ELEOptics/rumi/issues/859
[#94]: https://github.com/ELEOptics/rumi/issues/94
[#965]: https://github.com/ELEOptics/rumi/issues/965
[#987]: https://github.com/ELEOptics/rumi/issues/987
[#989]: https://github.com/ELEOptics/rumi/issues/989
[#1162]: https://github.com/ELEOptics/rumi/issues/1162
[#1163]: https://github.com/ELEOptics/rumi/issues/1163
[#1164]: https://github.com/ELEOptics/rumi/issues/1164
[#1165]: https://github.com/ELEOptics/rumi/issues/1165
[#1166]: https://github.com/ELEOptics/rumi/issues/1166
[#1167]: https://github.com/ELEOptics/rumi/issues/1167
[#1168]: https://github.com/ELEOptics/rumi/issues/1168
[#1169]: https://github.com/ELEOptics/rumi/issues/1169
[#1170]: https://github.com/ELEOptics/rumi/issues/1170
[#1171]: https://github.com/ELEOptics/rumi/issues/1171
[#1172]: https://github.com/ELEOptics/rumi/issues/1172
[#1173]: https://github.com/ELEOptics/rumi/issues/1173
[#1174]: https://github.com/ELEOptics/rumi/issues/1174
[#1175]: https://github.com/ELEOptics/rumi/issues/1175
[#1176]: https://github.com/ELEOptics/rumi/issues/1176
[#1177]: https://github.com/ELEOptics/rumi/issues/1177
[#1178]: https://github.com/ELEOptics/rumi/issues/1178
[#1179]: https://github.com/ELEOptics/rumi/issues/1179
[#1180]: https://github.com/ELEOptics/rumi/issues/1180
[#1181]: https://github.com/ELEOptics/rumi/issues/1181
[#1182]: https://github.com/ELEOptics/rumi/issues/1182
[#1183]: https://github.com/ELEOptics/rumi/issues/1183
[#1184]: https://github.com/ELEOptics/rumi/issues/1184
[#1185]: https://github.com/ELEOptics/rumi/issues/1185
[#1186]: https://github.com/ELEOptics/rumi/issues/1186
[#1187]: https://github.com/ELEOptics/rumi/issues/1187
[#1188]: https://github.com/ELEOptics/rumi/issues/1188
[#1189]: https://github.com/ELEOptics/rumi/issues/1189
[#1190]: https://github.com/ELEOptics/rumi/issues/1190
[#1191]: https://github.com/ELEOptics/rumi/issues/1191
[#1192]: https://github.com/ELEOptics/rumi/issues/1192
[#1193]: https://github.com/ELEOptics/rumi/issues/1193
[#1194]: https://github.com/ELEOptics/rumi/issues/1194
[#1195]: https://github.com/ELEOptics/rumi/issues/1195
[#1196]: https://github.com/ELEOptics/rumi/issues/1196
[#1197]: https://github.com/ELEOptics/rumi/issues/1197
[#1198]: https://github.com/ELEOptics/rumi/issues/1198
[#1199]: https://github.com/ELEOptics/rumi/issues/1199
[#1200]: https://github.com/ELEOptics/rumi/issues/1200
[#1201]: https://github.com/ELEOptics/rumi/issues/1201
[#1202]: https://github.com/ELEOptics/rumi/issues/1202
[#1203]: https://github.com/ELEOptics/rumi/issues/1203
[#1204]: https://github.com/ELEOptics/rumi/issues/1204
[#1205]: https://github.com/ELEOptics/rumi/issues/1205
[#1206]: https://github.com/ELEOptics/rumi/issues/1206
[#1207]: https://github.com/ELEOptics/rumi/issues/1207
