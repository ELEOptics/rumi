# Plan [#2470]: Volume mesher

Status: done 2026-12-01
Branch: `plan/2470-volume-mesher` PR: [#2492] Depends on: plan [#2351] (done) Roadmap: `agent_docs/roadmap.md`, row AK
Course check: M1 — M1 holds the riskiest part, the coplanar overlay that bonds two solids (no run has tried it), and its record meshes every triplet solid on its overlaid surface before the merge and tag work. Switch signal: M1's record has a tet under 15° with a vertex on an overlay annulus, or an overlaid annulus with a triangle under 20°, or the overlay needs a change inside `rumi-mesh-surf` (a CR into plan [#2278]'s files)

## Problem

R6, the in-house tet mesh of the sample assembly, is the meshing epic's one open outcome (E4 exit, G4). The frozen-boundary
design meets its bars on four solids, but only in scratch code: plan [#2319]'s spike (`frozen.patch`, `fb_probe.rs`) on Gmsh's
surface and plan [#2351]'s rerun ([#2458]) on rumi's own surface. No tool reaches the in-house path (`mesh` and `thermal_steady`
run Gmsh only, review 2026-11-17 finding 12), so neither an agent nor phos-core can get an in-house mesh, and ADR-0005
(in-house meshers, Gmsh only as fallback) is still `proposed`.

## Ground truth

- **Volume driver.** `crates/rumi-mesh-tet` has the Delaunay core, `recover` and `refine` (spec E4-08, the boundary-splitting
  path, with CR [#2449]'s circumcentre rule and CR [#2455]'s convex wedge). The frozen driver (`refine_frozen`, rule v2: no size
  bound) and the improvement pass (`improve.rs`: smoothing, edge removal for rings of 3 to 7, 2-3 and 3-2 flips, interior
  insertion, boundary and exception untouched) exist only in `agent_docs/plans/2319-frozen-boundary-spike/frozen.patch` (1054
  added lines: `improve.rs` new, frozen branches in `refine.rs`), with inline constants ([#2341]) and the defects [#2342] and
  [#2330]. E4-09 (sliver handling) is a `[SPEC]` backlog item: its spec comes first (ADR-0012).

- **Surface source.** `rumi_mesh_surf::mesh(&Brep, SolidId, &Params)` sized (`max_edge` h, `min_angle` 20°), done on plan
  [#2351]; spec E4-05 and `rumi-mesh-surf` are AH's (plan [#2278], MacMini1) until it merges, so this plan edits neither.
  `crates/rumi-mesh-tet/tests/surface_source.rs` already chains `rumi_step::read` → `rumi_mesh_surf::mesh` → `recover`.

- **Measured, [#2458]** (doc 14, "rerun on the fixed head", 2026-11-25, release), rumi's surface, boundary frozen:

  | Input | Nodes (× Gmsh) | Exception | Min dihedral outside the exception | Min dihedral over the whole mesh | Gmsh's whole-mesh min | Wall |
  | -- | -- | -- | -- | -- | -- | -- |
  | hex (5 mm) | 68 (0.24×) | 0 of 148 | 28.2° | 28.2° | 15.0° | 0.0 s |
  | triplet barrel (1 mm) | 8962 (1.03×) | 1509 of 32710 (4.6%) | 18.6° | 17.9° | 11.1° | 84.3 s |
  | triplet lens 1 (1 mm) | 2369 (1.21×) | 0 of 9281 | 25.0° | 25.0° | 13.5° | 25.1 s |
  | Cooke Lens 1 (1 mm) | 1702 (1.28×) | 0 of 7010 | 25.0° | 25.0° | 12.8° | 65.3 s |

  Unmeasured: triplet lens 2 and lens 3, and the Cooke's other solids, each alone; any two solids meshed as one.

- **The sample assembly.** `fixtures/step/triplet.step` (ADR-0022, the v1 lens assembly: barrel and three lenses, products
  `barrel`, `lens1`, `lens2`, `lens3`). Each lens touches the barrel only on an overlap annulus where the lens's planar flat
  and the barrel's shoulder are coplanar; the rim never touches the bore (0.5 mm clearance). The concentric boundaries of the
  two faces do not cross. Gmsh bonds them by `fragment` (189, 87 and 140 shared triangles). The Cooke export needs
  `heal.json` (drops Lens 2 and Image Plane, cuts the barrel by Lens 1 and Lens 3): a Gmsh-only input, so it is not the
  in-house sample assembly; its solids are meshed one at a time.

- **Two solids.** `fixtures/step/two_slab.step`: `metal` (10 × 10 × 30) under `glass` (10 × 10 × 20), sharing the whole
  10 × 10 face at z = 30 mm. `rumi_step::read` returns one `Brep` per solid (`StepModel::solids`, `StepSolid::product`), so
  the shared face is two faces, meshed separately, with nothing making their triangles agree.

- **Face tags.** ADR-0032: an untagged face is `brep:<face index>` in its own `Brep`; `rumi-step` sets no tag. In an assembly
  every solid has a `brep:0`, so the tags collide; no ADR covers it. ADR-0023's `opt:<k>` tags come from the face map
  (`<stem>.faces.json`), a Gmsh-path input (roadmap, `### AK`, finding 10).

- **Tool boundary.** `MeshRequest` (`crates/rumi-mcp/src/tools.rs:74`, nested in `thermal_steady`) has `step_path`,
  `size_mm`, `order`, `boolean_tolerance_mm`, no `mesher`; spec E8-01 (approved, Core) and `docs/agent-guide.md` describe
  it. `mesh` calls `rumi_mesh_gmsh::mesh_step_spec`; `thermal_steady` calls `rumi_thermal::run_steady_meshed`, which meshes
  with Gmsh inside and hands the mesh to the private `steady_run_with`. `inspect` and `structural` reopen a Gmsh run
  (`existing_run(.., "gmsh", ..)`, `rumi_mesh_gmsh::open_mesh`). `rumi_core::Error::NotImplemented` maps to `not_implemented`.

- **Quality and oracles.** `rumi-validate`'s report has `min_dihedral()`; `fixtures/step/{hex_prism,triplet}.mass.json` hold
  each solid's exact area and volume (OCCT); `MESH_CHORD` is 0.01 mm. spade 2.15.1 (in `[workspace.dependencies]`, ADR-0031)
  has `add_constraint_and_split` and `RefinementParameters::keep_constraint_edges` (read in the registry source, 2026-11-26).

- **Gate cost.** The dev profile is opt-level 2 (CR [#2438]); a heavy gate test is timed in debug before it is committed.

- **Sizing history.** Plan [#2351] ran 31 items against 11 planned; the kill clause keeps a four-times bound.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `mesh` with `mesher: inhouse` returns an in-house tet mesh | given `fixtures/step/hex_prism.step` at 5 mm / when `mesh` runs with `"mesher": "inhouse"` / then it returns a run id written through `rumi-jobs` (tool `inhouse`), the mesh passes every `Check::ALL`, region `hex_prism`, faces `brep:0` to `brep:7`; with no `mesher` the request gives the Gmsh run it gave before (same run id) | `property` `rumi-validate` checkers; `fixture` hex_prism.py (eight planar faces) | `crates/rumi-mcp/tests/tools.rs::inhouse_mesh_of_the_hex_prism` |
| O2 | R6's bar on single solids | given the hex prism (5 mm) and Cooke Lens 1 (1 mm, `IMPORT_COOKE`) / when each is meshed in-house alone / then every tet's minimum dihedral is above 15° over the whole mesh, every `Check::ALL` passes, and the volume mesh's boundary is the surface mesh's triangles unchanged | `user` R6 as written, kept on [#2471] (2026-11-26); `property` `rumi-validate` | `crates/rumi-mesh-inhouse/tests/r6.rs::single_solids_meet_r6` |
| O3 | Interface conformity | given `two_slab.step` (5 mm) / when meshed in-house / then one mesh with regions `metal` and `glass`, the z = 30 face is interior (no boundary triangle on it), the triangles there are faces of one tet of each region over the same node ids, and every `Check::ALL` passes | `property` shared triangle sets equal; `rumi-validate` `Conformity` | `r6.rs::two_slabs_share_their_face` |
| O4 | R6 on the sample assembly | given `triplet.step` (1 mm) / when meshed in-house / then one mesh with regions `barrel`, `lens1`, `lens2`, `lens3`, each lens bonded to the barrel on its annulus (shared triangles, none on the boundary), every tet above 15° over the whole mesh, every `Check::ALL` passes, and every B-rep face with an exposed triangle has its tag (`brep:<k>:<i>`, the ADR of M2; a wholly bonded face has none) | `user` R6 as written ([#2471]); `property` `rumi-validate`; `fixture` ADR-0022 (bonded on the annuli) | `r6.rs::triplet_assembly_meets_r6` |
| O5 | Gmsh compared, each on its own surface | given the hex prism (5 mm) and the triplet (1 mm), both meshers live, and Cooke Lens 1 with Gmsh's recorded minimum / when both are measured per region / then a table prints min dihedral and volume side by side (the triplet's in-house mesh is O4's, shared through one `OnceLock`); the in-house minimum is at or above Gmsh's for every region, and the in-house volume is within (area × `MESH_CHORD`) of the exact volume; Gmsh's volume is printed, not bounded (its surface breaks the sag bound, [#2445]) | `reference` Gmsh 4.15.2 (live, and doc 14's 12.8° for Cooke Lens 1); `fixture` `mass.json` (OCCT) | `r6.rs::inhouse_against_gmsh` |
| O6 | Gmsh-only inputs refused | given `mesher: inhouse` / when the request has `boolean_tolerance_mm`, or `order: quadratic`, or the STEP has a `<stem>.faces.json` or `<stem>.heal.json` beside it, or a `thermal_steady` convection names a `gmsh:<id>` face / then the tool returns `invalid_request` naming the field or file and the accepted forms (`quadratic`: `not_implemented`), and no run is written | `property` typed errors (roadmap `### AK`, finding 10) | `tools.rs::inhouse_refuses_gmsh_only_inputs` |
| O7 | `thermal_steady` on the in-house mesh | given the hex prism (5 mm), `mesher: inhouse`, 300 K on z = 0 and 400 K on z = 10, no source / when `thermal_steady` runs / then every node's temperature is 300 + 10 z (K, z in mm), and the thermal run's upstream is the in-house mesh run | `closed-form` 1D conduction (a linear field is exact on Tet4) | `tools.rs::inhouse_thermal_of_the_hex_prism` |

## Non-goals

- The face map (`faces.json`, ADR-0023's `opt:<k>`) and `heal.json` on the in-house path: refused (O6) as the row says. So through the tool, `triplet.step` and `two_slab.step` (each with a face map beside it) are refused in-house; a copy without the map meshes, and `docs/agent-guide.md` says so (the refusals item). Named optical tags in-house come with E3-09 v2 (STEP face names, ADR-0032 Consequences) or a next plan.
- `inspect` and `structural` on an in-house mesh run: they reopen Gmsh runs only and refuse another tool's run (`run_not_found`) today; next plan. The in-house run writes `mesh.vtk`, with no reader.
- Bonding solids that touch other than on exactly coplanar planar faces (a rim on a bore, near-coplanar exports, boundaries that cross): crossing boundaries are `not_implemented`; other contact meshes unbonded, as the crate README says. Next plan.
- A continuous size penalty in the improvement pass (the user, 2026-11-21): rule v2 (no size bound, never a hard cap) is the measured design; M1's record prints the share of edges within 1/√2 to √2 of h, so a next plan has its baseline.
- `split` (E4-15, [#1878]) and its ignored tests stay as they are: the frozen driver sits beside `refine`, and removing tests needs an ADR no outcome asks for.
- E4-10 (Tet10), E4-11 (corpus scoreboard), E4-12 (minimizer), E4-13 (axisymmetric): not on the row (roadmap, Plans).
- Spec E4-05 and `rumi-mesh-surf` changes: AH's until plan [#2278] merges.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#2341] | absorb | M1, reused as the constants item |
| [#2342] | absorb | M1, the improvement pass item: an undone split keeps its ring's ids |
| [#2330] | absorb | M1, the frozen driver item: frozen branches folded into the merged bodies |
| [#2343] | supersede | the probe is not ported; production measures with `rumi-validate`'s `min_dihedral` |
| [#2335] | supersede | the probe is not ported, so its clippy lint never reaches a crate |
| [#2233] | related | `fixture_solids_refine` tests the splitting `refine`, which this plan leaves as it is |
| [#1878] | related | `split` stays (Non-goals) |
| [#2222], [#2234], [#2241], [#2242], [#2249] | related | defects of the splitting path, which the frozen driver does not run |
| [#1829], [#1830], [#1900], [#1901], [#1912] | related | `refine` and `constrained.rs` internals no outcome needs (the frozen barrel ran in 84 s) |
| [#2462] | related | the convex-wedge unit slip is negligible at the fixtures' scale; no outcome needs it |
| [#1294], [#1723] | related | `tetrahedralize`'s precondition assert, `recover`'s flat-face snap: no outcome needs them |
| [#2588] | supersede | M1, its spec sentence is [#2617] (CR [#2614]) |
| [#1290] | related (closed) | why O5 reads quality and volume, never tet sets |

## Constraints and assumptions

- Boundary frozen: the volume step never changes the surface (plan [#2319]'s go).
- Shape first, size never a hard edge cap (the user, 2026-11-21).
- R6 as written: minimum dihedral above 15° over every tet (the user on [#2471], `keep`).
- The triplet's lens flats and barrel shoulders are exactly coplanar in the STEP: each seat z is one decimal written in both
  solids (`triplet.step`, `triplet.py:76,102-106`; checked by the critic, 2026-11-26). A pair within the import tolerance but
  not exact is `NotImplemented` (Non-goals), never snapped. Amended
  by CR [#2529]: as read they are ulps apart (#2481's record), so axis-aligned faces within `COINCIDENT` are projected onto one plane.
- The debug-build `rumi-validate` hook runs once per public call (`refine.rs:830`, `recover.rs:166`,
  `rumi-mesh-surf/src/lib.rs:346`), so a gate test costs a small multiple of the release wall time; M1's record measures it in
  the dev profile before `r6.rs` is unskipped.
- Assumption: product names are unique in the two fixtures; a duplicate product in a multi-solid model is `NotImplemented`
  (regions are keyed by product, and `rumi-thermal`'s `k` by region).
- The acceptance tests' comparisons use named constants (`rumi-core::tolerance`, or the test's oracle bound with its source);
  a constant they need that does not exist goes into the [#2341] item.

## Decisions

- Spec E4-09 (new, `[SPEC]`, ADR-0012): the frozen driver, the improvement pass and the interface overlay (its inputs, the
  20° floor, its errors), approved by the human on its issue before the code items.
- ADR-0005: verdict at plan end (M3), not at M1's demo as `workflow.md`, Plans, has it: its premise is the E4 exit (R6, "in-house
  meshers, Gmsh only as fallback"), which only M2's bonded triplet and M3's comparison test. M1's demo reports O1 and O2 against it.
- New ADR (M2), written `proposed`, verdict at M2's demo: in a mesh of more than one solid, an untagged face `i` of solid `k`
  (its index in `StepModel::solids`) is `brep:<k>:<i>`; a one-solid mesh keeps ADR-0032's `brep:<i>`; a wholly bonded face has
  no tag, and the indices keep their gaps. It extends ADR-0032 (silent on several `Brep`s); it does not supersede it.
- Core changes, approved with the plan: `rumi-core::tolerance` ([#2341]'s constants, and any the tests need, in their own
  section beside AH's `POLE_TIE`); spec E8-01 (the `mesher` field, its refusals); `CONVENTIONS.md`, Meshes (one line for the
  assembly tag); `agent_docs/adr/` (the new ADR, ADR-0005's verdict); `Cargo.toml` `members` (the new crate; no new workspace
  dependency: spade and `rumi-predicates` are in the workspace already); `rumi-thermal`'s public API gains
  `run_steady_on_mesh` (additive, nothing phos-core uses changes).

## Milestones

### M1: In-house mesh of one solid, and the overlay measured ✅ done 2026-11-30 GitHub: `P2470 M1: In-house mesh of one solid`

Demo: `rumi mesh hex.json` with `{"step_path": "fixtures/step/hex_prism.step", "size_mm": 5.0, "mesher": "inhouse"}` prints
`{"run_id": "…", "nodes": …, "tets": …, "regions": ["hex_prism"], "faces": ["brep:0", …, "brep:7"]}` and the run's `mesh.vtk`
opens in ParaView; `cargo test -p rumi-mesh-inhouse --test r6 -- --nocapture` prints the hex prism's and Cooke Lens 1's
minimum dihedral; doc 14 has the record of every solid of the triplet (each on its overlaid surface) and of the Cooke export,
each alone, with the dev-profile wall times. Proves: O1, O2, O6

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2472] | Spec E4-09: the frozen volume mesher (rule v2 driver, improvement pass, the exception, the constants by name, the errors) and the interface overlay (identical loops copied, nested loops overlaid, the 20° floor, `NotImplemented` cases) | forced (ADR-0012: E4-09 is `[SPEC]`; the human approves it on the issue) | `agent_docs/specs/E4-09-frozen-volume-mesher.md` | none (spec) |  |
| [#2473] | `rumi-mesh-inhouse` scaffold: `mesh_step(&Path, &Spec, runs_root) -> Result<(Run, VolumeMesh), Error>`, `Error::NotImplemented` after reading the file; the layer diagram gains the crate | a new crate beside `rumi-mesh-gmsh` because the pipeline needs `rumi-step`, `rumi-mesh-surf` and `rumi-jobs`, which the Delaunay crate must not depend on, and `rumi-thermal` and phos-core must reach it without `rumi-mcp`; considered the pipeline inside `rumi-mcp/src/tools.rs` (no library caller reaches it) and inside `rumi-mesh-tet` (the STEP reader and provenance under the Delaunay core) | `Cargo.toml` (`members`), `crates/rumi-mesh-inhouse/Cargo.toml`, `crates/rumi-mesh-inhouse/src/lib.rs`, `crates/rumi-mesh-inhouse/README.md`, `README.md` | `lib.rs::tests::a_missing_step_is_io` |  |
| [#2474] | O1, O2, O6 acceptance tests, skipped | forced (`workflow.md`, TDD); after the scaffold because `r6.rs` calls its API to compile (the pipeline item adds `mesh_solids`; `r6.rs` names it, so this item adds its stub too) | `crates/rumi-mcp/tests/tools.rs`, `crates/rumi-mesh-inhouse/tests/r6.rs`, `crates/rumi-mesh-inhouse/src/lib.rs`, `crates/rumi-mesh-inhouse/Cargo.toml` (CR [#2497]) | the three tests, ignored citing this issue | [#2473] |
| [#2341] reuse | The spike's constants into `rumi-core::tolerance`, each with unit, kind and justification, in their own section; plus any constant the acceptance tests' comparisons need | forced (CLAUDE.md, tolerances in one place; [#2341]) | `crates/rumi-core/src/tolerance.rs` | `tolerance.rs` unit test: each constant's unit and range | [#2472] |
| [#2475] | `refine_frozen`: the spike's rule v2 driver (about 250 added lines in `refine.rs`), its frozen branches folded into `refine`'s bodies as flags ([#2330]) | a `frozen` flag on the one `Driver` because the spike measured exactly that driver and `refine`'s tests keep running on the shared code; considered a separate driver file (copies `push_around`, `seed` and `take_tet`, [#2330]'s finding) | `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/src/lib.rs` | `crates/rumi-mesh-tet/tests/frozen.rs::hex_prism_refines_frozen` (boundary unchanged, no tet outside the exception above the bound) | [#2472], [#2341] |
| [#2511] | `crates/rumi-mesh-tet/README.md` names `refine_frozen` and `Frozen` beside `refine` (CR [#2510], a stale doc from [#2475]) | forced ([#2475]'s Behaviour; the README was not in its Files) | `crates/rumi-mesh-tet/README.md` | none (docs) | [#2475] |
| [#2476] | The improvement pass: `improve(&Refined, max_nodes) -> Result<Improved, TetError>` (spec E4-09, CR [#2512]) (smoothing, edge removal, 2-3 and 3-2 flips, interior insertion; boundary and exception untouched); an undone split keeps its ring's ids ([#2342]) | every operation kind of the spike's `improve.rs` because [#2458]'s record was taken with all of them, and dropping one changes the measured design; considered porting only the kinds the records count most (unmeasured, so the 15° results would need a rerun first) | `crates/rumi-mesh-tet/src/improve.rs`, `crates/rumi-mesh-tet/README.md`, `crates/rumi-mesh-tet/src/lib.rs`, `crates/rumi-mesh-tet/tests/frozen.rs` (CR [#2512]) | `frozen.rs::improve_lifts_the_hex_prism` and `improve.rs::tests::an_undone_split_keeps_its_ring` | [#2475] |
| [#2477] | The one-solid pipeline: `mesh_solids(&StepModel, &Spec)` meshes the surface (`max_edge` h, `min_angle` 20°), `recover`, `refine_frozen`, `improve`, validates; `mesh_step` reads with the spec's import tolerance, refuses a `faces.json` or `heal.json` beside the STEP, writes `input.step`, `params.json` and `mesh.vtk` (`rumi_mesh::write_vtk`) through `rumi-jobs` (tool `inhouse`); more than one solid stays `NotImplemented` until M2 | the refusal of the beside-files in `mesh_step` because every library caller reads them, not only the tool; considered refusing in `tools.rs` only (a phos-core caller would get `brep:<i>` where it expects `opt:<k>`, silently) | `crates/rumi-mesh-inhouse/src/lib.rs`, `crates/rumi-mesh-inhouse/README.md`, `crates/rumi-mesh-inhouse/Cargo.toml` (CR [#2497]) | `lib.rs::tests::the_hex_prism_meshes` and `::a_face_map_beside_is_refused` | [#2473], [#2476] |
| [#2478] | The coplanar overlay: for planar faces of two solids that are exactly coplanar with opposite normals (`orient3d`, `rumi-predicates`) and overlap: identical loops (equal node sets) give the second face the first's triangles reversed; nested loops (one face's boundary inside the other, as on the triplet's annuli) get one spade CDT of both faces' boundary edges and nodes (`keep_constraint_edges`, 20° angle limit, h area bound), split back by region; a shared boundary edge with different node sets, crossing boundaries, or an overlaid triangle under 20° are typed errors (`NotImplemented`, `Error::Failed` naming the face) | copy-or-overlay in the pipeline crate because `rumi-mesh-surf` is AH's until it merges, copying needs no CDT where the loops agree, and spade is already the surface mesher's CDT (ADR-0031); considered one CDT for both cases (near-duplicate nodes on collinear constraints when two `Brep`s discretize a shared edge an ulp apart) and imprinting the B-rep faces (a new `rumi-brep` boolean) | `crates/rumi-mesh-inhouse/src/interface.rs`, `crates/rumi-mesh-inhouse/Cargo.toml`, `crates/rumi-mesh-inhouse/src/lib.rs`, `crates/rumi-mesh-inhouse/README.md` (CR [#2519]) | `interface.rs::tests::identical_faces_share_triangles` (two_slab), `::nested_annuli_cover_each_face_once`, `::a_shared_edge_with_different_nodes_is_not_implemented`, `::crossing_boundaries_are_not_implemented` | [#2477] |
| [#2526] | Spec E4-09's overlay as built: step 2's opposite-normals test reads "different signs", and the overlay's `NotImplemented` texts are static, the face names left to `Failed` (CR [#2520]) | forced (CR [#2520], the user's accept on [#2521]: `Error::NotImplemented { what }` is `&'static str`, and [#2478]'s code holds the geometrically correct rule) | `agent_docs/specs/E4-09-frozen-volume-mesher.md` | none (spec) |  |
| [#2479] | `mesher: gmsh \| inhouse` on `MeshRequest` (default `gmsh`), `mesh` dispatches; `thermal_steady` with `inhouse` is `not_implemented` until M3. `rumi mesh hex.json` (`{"step_path": "fixtures/step/hex_prism.step", "size_mm": 5.0, "mesher": "inhouse"}`) prints `{"run_id": "…", "nodes": …, "tets": …, "regions": ["hex_prism"], "faces": ["brep:0", …, "brep:7"]}`; with no `mesher`, the Gmsh run id it gave before. `stdio.rs` and `contract.rs` stay green unchanged | an enum on the shared DTO because `thermal_steady` nests `MeshRequest` and the row puts the field there; considered a separate `mesh_inhouse` tool (two schemas for one request, and `thermal_steady` could not choose) | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/Cargo.toml`, `agent_docs/specs/E8-01-mcp-tools.md`, `docs/agent-guide.md` | `tools.rs` unit test: no `mesher` parses to `gmsh`, an unknown value is `invalid_request` | [#2477] |
| [#2480] | Refusals under `inhouse` (O6): `boolean_tolerance_mm`, a beside-file (from `mesh_step`), `order: quadratic` (`not_implemented`), a `gmsh:<id>` convection face; each names the accepted forms (`brep:<i>`, `brep:<k>:<i>`, a face's own tag). The schema docs (`tools.rs` "A face name from the face map, or `gmsh:<id>`", the `step_path` sidecar line) and the guide's error table say which mesher reads what; the guide says a STEP with a face map beside it meshes in-house from a copy without it. `rumi mesh` with `"mesher": "inhouse", "boolean_tolerance_mm": 0.01` prints `{"kind": "invalid_request", "message": "boolean_tolerance_mm: Gmsh's fragment tolerance; mesher inhouse takes none"}` | checks in `MeshRequest::spec` and the convection parse because they are request fields, before any run is created; considered checking after meshing (a run directory for a refused request) | `crates/rumi-mcp/src/tools.rs`, `docs/agent-guide.md`, `crates/rumi-mcp/README.md` | O6's acceptance test; `tools.rs` unit tests per refusal | [#2479] |
| [#2481] | Record: every solid of `triplet.step` (each on its overlaid surface) and of the Cooke export, each alone at 1 mm, in release: end state, nodes, exception, minimum dihedral over the whole mesh, outside the exception and on the overlay annuli, the overlaid annuli's minimum triangle angle, edges within 1/√2 to √2 of h, wall; Cooke Lens 1 and the triplet barrel also in the dev profile; the kill check (AK / R6) and the course check's counts | an example run once because the Cooke's other solids are not gate inputs (its assembly is Gmsh-only); considered a gate test on all nine solids (about ten minutes in release). `cargo run --release -p rumi-mesh-inhouse --example solids -- fixtures/step/triplet.step 1.0` prints one line per solid, `<product>: Ok, nodes N, exception E of T, min dihedral D (outside the exception D', annuli A), annulus min angle G, size share S, wall W s`; `cargo run -p rumi-mesh-inhouse --example solids -- … --only "Lens 1"` gives the dev-profile wall | `crates/rumi-mesh-inhouse/examples/solids.rs`, `agent_docs/knowledge/14-refinement-planar-walls-study.md` | none (a measurement; examples are TDD-exempt, CR #38) | [#2478] |
| [#2530] | Record: Gmsh alone on lens2, lens3, Cooke Barrel and Lens 3 (whole-mesh minimum dihedral, nodes, tets under 15°), and which edges flag the barrels' and lens2's exceptions, with their angles ([#2527], ideas 1 and 2) | an example beside `solids.rs` because the exception's rule is private to `rumi-mesh-tet` and a record needs no API; considered exposing `input_exception` (a public API for one measurement) | `crates/rumi-mesh-inhouse/examples/exception.rs`, `agent_docs/knowledge/14-refinement-planar-walls-study.md` | none (a measurement; examples are TDD-exempt, CR #38) | [#2481] |
| [#2531] | Spike: `improve` over the exception tets, an acute limit under 90°, and both, surface fixed, on the seven solids ([#2527], ideas 3 and 4) | a patch and a record, no production code, because ideas 3 and 4 change approved spec E4-09 and the CR needs the measured variant; considered changing the spec first (a Core change on an unmeasured guess) | `agent_docs/plans/2470-exception-trial/trial.patch`, `agent_docs/knowledge/14-refinement-planar-walls-study.md` | none (spike) | [#2530] |
| [#2532] | Spec E4-09: axis-aligned faces within `COINCIDENT` of one plane are coplanar and projected onto it (CR [#2529]) | forced (CR [#2529], the user's `continue` on [#2527]: "the same overlay CR") | `agent_docs/specs/E4-09-frozen-volume-mesher.md` | none (spec) |  |
| [#2533] | `interface::overlay` projects and bonds near-coplanar axis-aligned faces; `triplet.step` bonds each lens to the barrel | projecting before the overlay because every later decision then stays an exact predicate; considered tolerant tests inside the overlay (a tolerance on each topological decision, ADR-0007) | `crates/rumi-mesh-inhouse/src/interface.rs`, `crates/rumi-mesh-inhouse/README.md` | `interface.rs::tests::near_coplanar_faces_bond` and a triplet check (three bonds) | [#2532] |
| [#2539] | Spec E4-09: `improve` locks the boundary only, the exception's tets are improved like any other (CR [#2535]) | forced (CR [#2535], the user's `accept` on [#2536]) | `agent_docs/specs/E4-09-frozen-volume-mesher.md` | none (spec) | [#2531] |
| [#2540] | `improve` works on the exception's tets, boundary nodes and triangles locked; `Improved.refined.exception` is empty (CR [#2535]) | dropping the lock in `improve` because the trial measured exactly that on seven solids and it does not depend on how the surface is faceted; considered the 85° acute limit (leaves the real 55° wedge unimproved at 19.3°) | `crates/rumi-mesh-tet/src/improve.rs`, `crates/rumi-mesh-tet/README.md`, `crates/rumi-mesh-tet/tests/frozen.rs` | `frozen.rs::improve_ignores_the_exception` | [#2539] |
| [#2541] | The record examples read `refine_frozen`'s exception, since `improve`'s is now empty | reading the frozen mesh's list because [#2534]'s columns would otherwise all print 0; considered dropping the columns (the record could not be compared with [#2481]'s) | `crates/rumi-mesh-inhouse/examples/solids.rs`, `crates/rumi-mesh-inhouse/examples/exception.rs` | none (examples are TDD-exempt, CR #38) | [#2540] |
| [#2543] | `IMPROVE_ROUND_GAIN`'s comment says the worst tet of the mesh (CR [#2542], a stale doc from [#2540]) | forced (spec E4-09's table, CR [#2535]) | `crates/rumi-core/src/tolerance.rs` (comment) | none (a comment) | [#2540] |
| [#2534] | Record again, as [#2481], on the bonded overlay: every solid, the annuli, the kill check and the course check's counts | [#2481]'s example rerun because its annulus columns had no value; considered only the triplet (the Cooke Barrel is a kill-row solid too) | `agent_docs/knowledge/14-refinement-planar-walls-study.md` | none (a measurement) | [#2533], [#2531], [#2541] |
| [#2482] | Unskip O1, O2, O6; O2's debug wall time printed and recorded on the issue | forced (`workflow.md`, TDD) | `crates/rumi-mcp/tests/tools.rs`, `crates/rumi-mesh-inhouse/tests/r6.rs` | the three tests | [#2474], [#2341], [#2475], [#2476], [#2477], [#2478], [#2479], [#2480], [#2481], [#2534] |
| [#2555] | The overlay skips coplanar faces that do not overlap (CR [#2546]) | overlap decided first, by exact loop winding, because step 4 says such a pair is not a bond and the later checks must see bonds only; considered catching the errors after the CDT (an error of a real bond would be swallowed) | `crates/rumi-mesh-inhouse/src/interface.rs` | `interface.rs::tests::a_face_in_the_others_hole_is_not_a_bond` (axis-aligned and tilted) and `::disjoint_loops_are_not_a_bond`: Ok, no bond, meshes unchanged |  |
| [#2556] | The overlay checks its result with Check::SURFACE (CR [#2547]) | `project`'s passed-before rule reused because the tests overlay open patches that never pass; considered an unconditional check (fails those tests) | `crates/rumi-mesh-inhouse/src/interface.rs` | an inline test that a mesh passing before and failing after gives `Failed` naming it | [#2555] |
| [#2557] | refine_frozen runs the debug validate hook (CR [#2548]) | `refine`'s hook shared because both public calls owe it; considered leaving it to `improve`'s hook (a caller of `refine_frozen` alone gets no check) | `crates/rumi-mesh-tet/src/refine.rs` | none new if the hook cannot be made to fire from a valid input (say so); `frozen.rs` and `refinement.rs` stay green in debug |  |
| [#2558] | thermal_steady in-house checks the mesh fields first (CR [#2549]) | `spec()` moved above the in-house block because E8-01 puts `invalid_request` first; considered a second copy of the checks | `crates/rumi-mcp/src/tools.rs` | `tools.rs` unit test: `thermal_steady` with `inhouse` and `boolean_tolerance_mm`, or `size_mm: -5.0`, is `invalid_request` |  |
| [#2559] | In-house failures get their error kinds (CR [#2550]) | the existing kinds because E8-01 already has them for these failures; considered a new kind for `step` (a schema change for one path) | `crates/rumi-mcp/src/tools.rs`, `agent_docs/specs/E8-01-mcp-tools.md`, `docs/agent-guide.md` | `tools.rs` unit test: `Failed "invalid mesh"` is `invalid_mesh`, `Failed "step"` is `invalid_request` | [#2558] |
| [#2560] | The mount's face schema text restored (CR [#2551]) | forced (the text is false: `structural_static` has no mesher) | `crates/rumi-mcp/src/tools.rs` | none (a doc comment in the schema); `contract.rs` and `stdio.rs` stay green unchanged | [#2559] |
| [#2561] | Spec E8-01 describes the in-house refusals (CR [#2552]) | forced (the plan's Decisions list spec E8-01's refusals) | `agent_docs/specs/E8-01-mcp-tools.md` | none (spec) | [#2559] |
| [#2562] | mesh_solids refuses a boundary that is not the surface mesh (review finding 10) | comparing the triangle sets because it holds whatever `recover` did; considered reading `steiner` and `flips` (two lists to keep in step with `recover`) | `crates/rumi-mesh-inhouse/src/lib.rs` | `lib.rs` inline test: a boundary differing from the surface is `Failed`, the hex prism passes |  |
| [#2563] | The scaling test of spec E4-09 (review finding 11) | forced (spec E4-09's test plan) | `crates/rumi-mesh-tet/tests/frozen.rs` | `frozen.rs`: the hex prism scaled by 2 gives nodes scaled by 2 (spec E4-09's metamorphic property). One that fails is a CR, not a changed spec |  |
| [#2564] | improve's add calls revive (review finding 12) | `add` calling `revive` because the two index loops are identical; considered a shared helper (one more function) | `crates/rumi-mesh-tet/src/improve.rs` | none (no behaviour change); `an_undone_split_keeps_its_ring` and `frozen.rs` stay green |  |
| [#2581] | Spec E4-09's `R6_MIN_DIHEDRAL` text as built (CR [#2553]) | forced (the user's accept on [#2570]: the bar is the acceptance test's, a mesh under it is returned) | `agent_docs/specs/E4-09-frozen-volume-mesher.md`, `crates/rumi-core/src/tolerance.rs` (comment) | none (texts) |  |
| [#2582] | Named bounds in the overlay tests and `close`, same values; ADR-0051 (CR [#2554]) | constants in `rumi-core::tolerance` because tolerances live in one place; considered `coincident() * SIDE_MM` (12 000 times looser, rejected on [#2571]) | `crates/rumi-core/src/tolerance.rs`, `crates/rumi-mesh-inhouse/src/interface.rs`, `agent_docs/adr/0051-overlay-test-bounds-named.md` | none (no behaviour change); the existing tests stay green | [#2581] |
| [#2589] | `mesh_solids` accepts `recover`'s snapped nodes (CR [#2585]) | `recovered.mesh.nodes` compared bit for bit because `recover` promises at most `PLANAR_SNAP` of move and the later merge needs its nodes; considered a `PLANAR_SNAP` band on the surface's nodes (the existing one-bit test would have to change) | `crates/rumi-mesh-inhouse/src/lib.rs` | `lib.rs` inline test: a triplet lens alone is Ok |  |
| [#2590] | `thermal_steady` in-house: `invalid_request` before `not_implemented` (CR [#2586]) | the convection checks moved above `not_implemented` because E8-01 puts `invalid_request` first; considered a second copy of them | `crates/rumi-mcp/src/tools.rs` | `tools.rs` unit test: quadratic with a `gmsh:` face, and a negative `h`, are `invalid_request` |  |
| [#2591] | README names `mesh_solids`' and `overlay`'s failures (review round 2, finding 5) | forced (CLAUDE.md: a crate's README follows its types) | `crates/rumi-mesh-inhouse/README.md` | none (docs) | [#2589] |
| [#2592] | `overlaps` skips triangle pairs with disjoint boxes (review round 2, finding 6) | a box test in the loop because it needs no new structure; considered a spatial index (no outcome needs it) | `crates/rumi-mesh-inhouse/src/interface.rs` | `interface.rs`: same answer as before for every pair |  |
| [#2604] | Spec E4-09: overlap is decided by separating edges of triangle pairs (CR [#2587]) | forced (the user's accept on [#2601]: the text follows the code, which also decides loops sharing every vertex) | `agent_docs/specs/E4-09-frozen-volume-mesher.md` | none (spec) |  |
| [#2605] | Spike: which boundary triangles change on Cooke Barrel, Lens 2 and Image Plane, at which step, and whether they are only diagonals in a flat face ([#2602], kill row AK / R6) | a patch and a record, no production code, because the fix, the acceptance or the refusal is the user's and needs the cause first; considered loosening `check_boundary` now (an unexplained change becomes accepted behaviour, rejected on [#2602]) | `agent_docs/plans/2470-boundary-trace/trace.patch`, `agent_docs/knowledge/14-refinement-planar-walls-study.md` | none (spike) | [#2604] |
| [#2617] | Spec E4-09: a wall quad may carry its other diagonal (CR [#2614], [#2588]) | forced (the user's accept on [#2615]) | `agent_docs/specs/E4-09-frozen-volume-mesher.md` | none (spec) | [#2605] |
| [#2618] | `check_boundary` accepts a quad's other diagonal and nothing else (CR [#2614]); Cooke Lens 2 meshes, Cooke Barrel measured in release | lost and gained triangles paired by node id because it accepts exactly the measured difference; considered comparing with `Frozen`'s `received` (accepts whatever the restoring step did) | `crates/rumi-mesh-inhouse/src/lib.rs`, `crates/rumi-mesh-inhouse/README.md`, `agent_docs/knowledge/14-refinement-planar-walls-study.md` | `lib.rs::tests::a_swapped_quad_is_accepted` and `::cooke_lens2_meshes` | [#2617] |
| [#2622] | `restore_flips`' doc and `frozen.rs`'s module doc name the wall swap (CR [#2620]) | forced (the text is false since [#2617]) | `crates/rumi-mesh-tet/src/refine.rs`, `crates/rumi-mesh-tet/tests/frozen.rs` | none (comments) | [#2617] |
| [#2623] | README: which touching faces are not a bond (CR [#2621]) | forced (the README contradicts spec E4-09 step 3) | `crates/rumi-mesh-inhouse/README.md` | none (docs) |  |
| [#2624] | A test holds the swapped-quad pairing unique (review round 3, finding 3) | literal triangle lists because they reach the ambiguous cases a solid does not; considered a fixture solid | `crates/rumi-mesh-inhouse/src/lib.rs` | `lib.rs::tests::the_quad_pairing_is_unique` | [#2618] |
| [#2625] | `overlaps`: box test before `flat`, literal test (review round 3, findings 4 and 6) | `prune` kept because removing it changes an existing assertion; considered dropping it (an ADR for no outcome) | `crates/rumi-mesh-inhouse/src/interface.rs` | `interface.rs`: the four literals of the interval overlap |  |
| [#2628] | `overlaps` without the flat check (CR [#2627]) | deleted because `separates` already covers it; considered `flat(s)` in the outer filter (still a check that decides nothing) | `crates/rumi-mesh-inhouse/src/interface.rs` | `interface.rs::tests::a_flat_triangle_overlaps_nothing` | [#2625] |
| [#2629] | The quad pairing's last check is one condition (review round 4, finding 2) | `used.len()` kept because it needs a set only; considered keeping the counts | `crates/rumi-mesh-inhouse/src/lib.rs` | `lib.rs::tests::the_quad_pairing_ignores_order`; the existing pairing tests unchanged | [#2624] |
| [#2631] | `a_flat_triangle_overlaps_nothing` sets no unread plane (review round 5, finding 1) | forced (nothing reads it) | `crates/rumi-mesh-inhouse/src/interface.rs` | none (a deleted setup line) | [#2628] |

### M2: The triplet as one bonded mesh ✅ done 2026-11-30 GitHub: `P2470 M2: The triplet as one bonded mesh`

Demo: `cargo test -p rumi-mesh-inhouse --test r6 -- --nocapture two_slabs triplet` prints each region's nodes, tets and
minimum dihedral and the shared triangles per lens; `target/inhouse/triplet.vtk` (cell data `region`) shows the four solids
in one mesh, bonded on the annuli; the new tag ADR gets its verdict. Proves: O3, O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2483] | O3, O4 acceptance tests, skipped (O4's triplet mesh in a `OnceLock` that O5 reuses) | forced (`workflow.md`, TDD) | `crates/rumi-mesh-inhouse/tests/r6.rs` | the two tests, ignored citing this issue | [#2482] |
| [#2484] | ADR, `proposed`: the assembly face tag `brep:<k>:<i>` (Decisions), a wholly bonded face untagged, a duplicate product refused; its line in `CONVENTIONS.md`, Meshes | solid index plus face index because both are fixed for one read and need no name; considered `<product>:brep:<i>` (products repeat across instances and may hold `:` or `/`) and renaming the one-solid tags too (changes ADR-0032's tags for no outcome) | `agent_docs/adr/<next>-assembly-face-tags.md`, `dev_docs/adr/<next>-assembly-face-tags.md` (symlink), `zensical.toml`, `CONVENTIONS.md` | none (ADR); the merge item's test asserts the tags |  |
| [#2485] | Assembly meshing: `mesh_solids` for more than one solid: the overlay, each solid frozen-meshed on its overlaid surface, nodes merged through the overlay's shared ids, shared triangles off the boundary, regions by product (a duplicate product `NotImplemented`), tags by the ADR | merge by the overlay's node identity because the frozen boundary keeps those nodes bit-identical; considered merging by coordinates (a float comparison standing in for a topological decision, ADR-0007) | `crates/rumi-mesh-inhouse/src/lib.rs`, `crates/rumi-mesh-inhouse/README.md` | `lib.rs::tests::two_solids_merge` and `::a_duplicate_product_is_not_implemented` | [#2484], [#2483] |
| [#2642] | CR [#2639]: O4's test, on a face no bond touches, wants the surface's triangles node for node but for E4-09's swapped quads; ADR-0053 records the changed assertion | the pairing rewritten in the test because an oracle that calls `same_but_swapped_quads` repeats its mistakes; considered making that function public (API for a test) | `crates/rumi-mesh-inhouse/tests/r6.rs`, `agent_docs/adr/0053-o4-wall-quad-diagonal-test-change.md` | `r6.rs::the_untouched_face_check_allows_only_swapped_quads` | [#2483], [#2485] |
| [#2486] | Unskip O3, O4; `r6.rs`'s debug wall time printed and recorded | forced (`workflow.md`, TDD) | `crates/rumi-mesh-inhouse/tests/r6.rs` | the two tests | [#2483], [#2485], [#2642] |
| [#2649] | O3 and O4 print each region's nodes, tets and minimum dihedral and the shared triangles, and O4 writes `target/inhouse/triplet.vtk`, as the Demo says | in the tests because the Demo names that command; considered an example (a second triplet mesh build) | `crates/rumi-mesh-inhouse/tests/r6.rs`, `crates/rumi-mesh-inhouse/README.md` | none (printing); the Demo command | [#2486] |
| [#2655] | The agent guide and spec E8-01 say `inhouse` meshes several solids (CR [#2653]) | forced (what [#2485] built; the plan's Decisions list E8-01's `mesher` field) | `docs/agent-guide.md`, `agent_docs/specs/E8-01-mcp-tools.md` | none (docs) | [#2649] |
| [#2656] | Tests of the assembly tags against literals (CR [#2654]) | an added test because editing an assertion needs an ADR; considered editing `two_solids_merge` | `crates/rumi-mesh-inhouse/src/lib.rs` | `lib.rs::tests::assembly_tags_are_solid_then_face`, `::two_slabs_tags_are_solid_then_face` | [#2649] |
| [#2657] | The oracle line of `two_slabs_tags_are_solid_then_face` names the fixture | forced (the ADR holds the rule, not the list) | `crates/rumi-mesh-inhouse/src/lib.rs` | none (a comment) | [#2656] |

### M3: Gmsh compared, thermal on the in-house mesh, ADR-0005's verdict ✅ done 2026-12-01 GitHub: `P2470 M3: Gmsh comparison, thermal, ADR-0005`

Demo: `cargo test -p rumi-mesh-inhouse --test r6 inhouse_against_gmsh -- --nocapture` prints the per-region table (min
dihedral, volume, exact volume, both meshers); `rumi thermal_steady` with `"mesh": {…, "mesher": "inhouse"}` on the hex prism
gives 300 K to 400 K linear in z; ADR-0005 reads `accepted` with its Verdict. Proves: O5, O7

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#2487] | O5, O7 acceptance tests, skipped | forced (`workflow.md`, TDD) | `crates/rumi-mesh-inhouse/tests/r6.rs`, `crates/rumi-mcp/tests/tools.rs`, `crates/rumi-mesh-inhouse/Cargo.toml`, `Cargo.lock` | the two tests, ignored citing this issue | [#2486] |
| [#2488] | `rumi_thermal::run_steady_on_mesh(&VolumeMesh, &RunId, fixed, convection, k, q, runs_root)`: the post-mesh half made public | the existing `steady_run_with` exposed because `rumi-thermal` then needs no mesher choice; considered a `mesher` in `MeshSpec` (a `rumi-mesh-gmsh` type, so `rumi-thermal` would depend on both meshers and dispatch as the tool does) | `crates/rumi-thermal/src/lib.rs`, `crates/rumi-thermal/README.md` | `lib.rs::tests::on_mesh_is_the_meshed_run` (same run id as `run_steady_meshed`'s second half) |  |
| [#2489] | `thermal_steady` with `mesher: inhouse`: meshes with `rumi_mesh_inhouse::mesh_step`, solves through `run_steady_on_mesh`. `rumi thermal_steady t.json` with `"mesh": {"step_path": "fixtures/step/hex_prism.step", "size_mm": 5.0, "mesher": "inhouse"}` prints the thermal run id, its upstream the in-house mesh run | forced (the row: `mesher` behind `mesh` and `thermal_steady`; M1's `not_implemented` placeholder) | `crates/rumi-mcp/src/tools.rs`, `docs/agent-guide.md` | O7's acceptance test | [#2488], [#2480] |
| [#2490] | ADR-0005: `accepted`, Decision rewritten to what was built (`rumi-mesh-inhouse` behind `mesher`, Gmsh the default and fallback, no `Mesher` trait), Verdict from O4's and O5's measured lines; `README.md`'s architecture text names both paths and the in-house tags | forced (`workflow.md`, Plans: the ADR the plan rests on gets its verdict; R6 names it) | `agent_docs/adr/0005-meshing-strategy.md`, `README.md` | none (ADR); reads `r6.rs` run with `--ignored` | [#2487] |
| [#2491] | Unskip O5, O7 | forced (`workflow.md`, TDD) | `crates/rumi-mesh-inhouse/tests/r6.rs`, `crates/rumi-mcp/tests/tools.rs` | the two tests | [#2487], [#2488], [#2489], [#2490] |
| [#2661] | Spec E8-01: `thermal_steady` takes `mesher: inhouse` (CR [#2660]) | forced (the spec describes the placeholder [#2489] replaced) | `agent_docs/specs/E8-01-mcp-tools.md` | none (spec) | [#2489] |
| [#2693] | `README.md`'s swappable-backends rule in the user's wording ([#2663]) | forced (the user's answer on [#2663], CR [#2662] rejected with that wording; the rule named traits no crate has) | `README.md` | none (docs) | [#2490] |
| [#2699] | The guide and spec E8-01 say what `thermal_steady` does with `mesher: inhouse` (CR [#2697]) | forced (the text is false since [#2489]) | `docs/agent-guide.md`, `agent_docs/specs/E8-01-mcp-tools.md` | none (docs) |  |
| [#2700] | The crate texts agree with ADR-0005 as accepted (CR [#2698]) | forced (the READMEs contradict the accepted ADR) | `crates/rumi-mesh-tet/README.md`, `crates/rumi-mesh-gmsh/README.md`, `crates/rumi-mesh-inhouse/README.md`, `crates/rumi-mesh-inhouse/Cargo.toml` | none (docs) |  |
| [#2701] | Spec E8-01: [#2661]'s reformatting reverted (review round 1, finding 6) | forced (CR [#2660] accepted one line of an approved spec) | `agent_docs/specs/E8-01-mcp-tools.md` | none (docs) | [#2699] |
| [#2702] | `structural_static` on an in-house run is `run_not_found` (review round 1, finding 3) | `inspect`'s tool check reused because it already gives the refusal the Non-goals state; considered a reader for the in-house run (a Non-goal) | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/tests/tools.rs` | `tools.rs::structural_on_an_inhouse_run_is_run_not_found` |  |
| [#2703] | A test reaches `thermal_steady`'s in-house arm (review round 1, finding 4) | an added test because the existing one is immutable; considered editing its input | `crates/rumi-mcp/src/tools.rs` | `tools.rs::inhouse_thermal_of_a_non_step_is_invalid_request` | [#2702] |
| [#2704] | `mesh`'s tool description no longer says "with Gmsh" (review round 1, finding 8) | forced (the schema beside it takes `inhouse`) | `crates/rumi-mcp/src/lib.rs`, `crates/rumi-mcp/tests/contract.rs` | `contract.rs::the_mesh_description_names_both_meshers` | [#2703] |
| [#2705] | `on_mesh_is_the_meshed_run` has its oracle line and asserts the upstream (review round 1, finding 5) | an added assertion because the existing ones stay; considered a new test (a second solve for one line) | `crates/rumi-thermal/src/lib.rs` | the added assertion |  |
| [#2709] | The guide and spec E8-01 describe the in-house error rows (CRs [#2706] and [#2707]) | forced (the rows are false since [#2489] and [#2702]) | `docs/agent-guide.md`, `agent_docs/specs/E8-01-mcp-tools.md` | none (docs) |  |
| [#2710] | `structural_static` opens the thermal run once (CR [#2708]) | `existing_run` returning the `Run` because it already opens it; considered keeping the tuple and a second open | `crates/rumi-mcp/src/tools.rs` | none (no behaviour change); the `rumi-mcp` tests green |  |
| [#2711] | A missing mesh run has a test (review round 2, finding 4) | an added test because the guard has one untested path; considered leaving it | `crates/rumi-mcp/src/tools.rs`, `crates/rumi-mcp/tests/tools.rs` | `tools.rs::structural_on_a_missing_mesh_run_is_run_not_found` | [#2710] |
| [#2712] | The schema text of `inspect` and `structural_static` says Gmsh runs (review round 2, finding 5) | forced (an MCP agent reads only the schema) | `crates/rumi-mcp/src/tools.rs` | none (doc comments) | [#2711] |
| [#2713] | The missing-mesh-run test pins its branch, and `inspect` uses the opened run's `dir` (review round 3, findings 1 and 2) | one item because the hook wants a test beside the code; considered two | `crates/rumi-mcp/tests/tools.rs`, `crates/rumi-mcp/src/tools.rs` | the added assertion |  |
| [#2716] | This plan's ADR-0052 becomes ADR-0054 ([#2715], user: renumber): its file, `dev_docs/adr/` link, `zensical.toml` nav line and every citation outside the Change log. Its Files list the roadmap for the catch-up merge's resolution | forced (the user's answer on [#2715]; 0054 is the next free number, 0051 and 0053 are this plan's) | `agent_docs/adr/0052-assembly-face-tags.md`, `agent_docs/adr/0054-assembly-face-tags.md`, `dev_docs/adr/0052-assembly-face-tags.md`, `dev_docs/adr/0054-assembly-face-tags.md`, `zensical.toml`, `CONVENTIONS.md`, `agent_docs/adr/0005-meshing-strategy.md`, `crates/rumi-mesh-inhouse/README.md`, `crates/rumi-mesh-inhouse/src/lib.rs`, `agent_docs/roadmap.md` | none (a renumbering); the docs site build and rustdoc |  |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| Triplet lens 2 or lens 3, or a Cooke solid kept by `heal.json` (Barrel, Lens 3), lands under 15° alone | O2/O4 fail | M1's record runs every solid before M2 starts; the kill row asks the user |
| The overlay's strips (0.5 to 0.7 mm wide at h = 1 mm) leave triangles under 20° despite spade's limit | O4 fails | the overlay returns a typed error under 20°; M1's record counts it; the course check at M1 |
| `r6.rs` in debug costs minutes in the gate (the barrel took 84 s in release) | slow gate | O5 reuses O4's mesh; M1's record measures the dev profile first; each unskip item measures it; over 600 s is a stop and a CR |
| Merging with AH: both edit `rumi-core/src/tolerance.rs` | merge conflict | [#2341]'s constants in their own section |
## Change log

- 2026-11-26 headless: draft published to ask OQ-13 (R6's 15° bar) before scoping, as the roadmap asks (row: not listed; changing an acceptance test is the user's).
- 2026-11-26 [#2471] (user): keep
- 2026-11-26 headless: the sample assembly is `triplet.step` (ADR-0022's lens assembly); the Cooke export needs `heal.json`, a Gmsh-only input, so its solids are recorded one at a time, and the kill check reads the ones `heal.json` keeps (Barrel, Lens 1, Lens 3) (row: Choose, add or reorder rows)
- 2026-11-26 headless: buckets as in Existing issues; `split` and [#2233] stay; [#2462] related (row: Choose, add or reorder rows)
- 2026-11-26 headless: no size penalty in this plan, rule v2 as measured; the face map and `heal.json` refused in-house as the row says (row: Choose, add or reorder rows)
- 2026-11-26 headless: 21 items over three milestones, above the 15-item guideline: one row, R6 needs all three slices (row: Choose, add or reorder rows)
- 2026-11-26 plan critic (claude-fable-5-1), 14 findings. Applied: the overlay moved into M1 and the course check to M1 (findings 7, 12); identical loops copied, a shared edge with different nodes refused (2, 11); a typed error under 20° on the overlay (3); O5 reuses O4's mesh and M1's record times the dev profile (4); a duplicate product refused (5); the tag ADR written `proposed` with its decision in the plan (6); O4 reads exposed faces (8); schema text, guide, `rumi-mcp` README and root README named in Files (9); named constants for the tests' comparisons (10); spec E4-09 covers the overlay (13); exact invocations in the user-facing cells (11). Rejected: ADR-0005's verdict at M1 (6): its premise is R6, which only M2 and M3 test, stated in Decisions; a tool-level triplet test from a copy without its face map (1): a second triplet mesh in the gate for a documented workaround; the record of the refusal in `11-quirks.md` (9): documented behaviour, not a quirk; the constants merge (14): no gain (row: Choose, add or reorder rows)
- 2026-11-26 headless: approved after the critique, acceptance tests and oracles as in Outcomes (row: Choose, add or reorder rows)
- 2026-11-26 [#2494] (user): accept
- 2026-11-26 headless: spec E4-09 set approved on [#2494]'s `accept` (the escalation's `approve`), [#2472] done (row: not listed; the user's answer applied)
- 2026-11-26 headless: CR [#2497] accepted: `crates/rumi-mesh-inhouse/Cargo.toml` into [#2474]'s and [#2477]'s Files (`rumi-step`, and `r6.rs`'s dev-dependencies) (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-26 headless: CR [#2510] accepted: the stale `rumi-mesh-tet` README entry [#2475]'s worker noticed, as work item [#2511] (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-26 headless: CR [#2512] accepted: `crates/rumi-mesh-tet/src/lib.rs` (the module line and re-export) and `tests/frozen.rs` into [#2476]'s Files, its signature `improve(&Refined, max_nodes)` as spec E4-09 has it (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-26 headless: CR [#2519] accepted: `crates/rumi-mesh-inhouse/src/lib.rs` (`pub mod interface;`) and its README into [#2478]'s Files (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-27 #2521 (user): accept
- 2026-11-27 CR [#2520] (user, [#2521]): accept, as work item [#2526]
- 2026-11-29 [#2527] (user): continue and work through the ideas given in the comment thread to develop the in house version further
- 2026-11-29 headless: not yet turned into work items: the thread's ideas are the numbered table in [#2527]'s answer (comment 7263962378; 1 to 3 are measurements or an improvement-pass trial, 3 and 4 and the overlay's `COINCIDENT` rule change spec E4-09, so each needs a CR), R6's 15° stays. The next run writes them before M2 starts (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-29 CR [#2529] (user, [#2527]): accept (`continue`'s row: "with the same overlay CR"), as work items [#2532] and [#2533]
- 2026-11-29 headless: [#2527]'s ideas into M1 before [#2482]: 1 and 2 as [#2530], 3 and 4 as the spike [#2531] (its record carries the evidence for a CR on spec E4-09, which is the user's), the record again as [#2534]; ideas 5 and 6 only if the spike falls short, and then the user's (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-29 #2536 (user): accept
- 2026-11-29 CR [#2535] (user, [#2536]): accept, as work items [#2539], [#2540] and [#2541]
- 2026-11-29 headless: CR [#2542] accepted: `IMPROVE_ROUND_GAIN`'s stale comment [#2540]'s worker noticed, as work item [#2543] (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-29 headless: review M1 round 1 CRs [#2546], [#2547], [#2548], [#2549], [#2550], [#2551], [#2552] accepted, as work items [#2555], [#2556], [#2557], [#2558], [#2559], [#2560], [#2561]; [#2553] and [#2554] are the user's, asked at wave end (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-29 headless: backlog [#2562] into M1 (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-29 headless: backlog [#2563] into M1 (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-29 headless: backlog [#2564] into M1 (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 #2570 (user): accept
- 2026-11-30 #2571 (user): accept
- 2026-11-30 CR [#2553] (user, [#2570]): accept, as work item [#2581]
- 2026-11-30 CR [#2554] (user, [#2571]): accept, as work item [#2582]
- 2026-11-30 headless: review M1 round 2 CRs [#2585] and [#2586] accepted, as work items [#2589] and [#2590]; [#2587] (an approved spec's text) is the user's, asked at wave end (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 headless: backlog [#2591] into M1 (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 headless: backlog [#2592] into M1 (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 #2601 (user): accept
- 2026-11-30 #2602 (user): Trace
- 2026-11-30 CR [#2587] (user, [#2601]): accept, as work item [#2604]
- 2026-11-30 headless: [#2602]'s `trace` as the spike [#2605] in M1, before review round 3; its record comes back as a CR, which is the user's, and [#2588] is decided with it (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 #2615 (user): accept
- 2026-11-30 CR [#2614] (user, [#2615]): accept, as work items [#2617] and [#2618]
- 2026-11-30 headless: [#2588] superseded by [#2617]; [#2485]'s Behaviour keeps bonded faces strict (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 headless: review M1 round 3 CRs [#2620] and [#2621] accepted, as work items [#2622] and [#2623] (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 headless: backlog [#2624] into M1 (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 headless: backlog [#2625] into M1 (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 headless: review M1 round 4 CR [#2627] accepted, as work item [#2628] (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 headless: backlog [#2629] into M1 (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 headless: backlog [#2631] into M1 (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 review M1 round 6 (code-reviewer): 0 blocking, nothing pulled in; M1 ticked. Backlog from M1's reviews left as a plain issue: #2626.
- 2026-11-30 headless: M1's record re-measured on 2db21486 (`examples/solids.rs`, release, each solid alone at 1 mm) for the course check: overlay annuli tets' minimum 22.9° (barrel), 25.3°, 22.7°, 25.7° (lens1 to lens3), annulus triangles' minimum 27.9°, 36.3°, 27.9°, 37.6°; whole-mesh minimum 22.7° to 25.2° on the triplet and 25.0° to 25.1° on Cooke Barrel and Lens 1 to 3; Cooke Image Plane, which `heal.json` drops, 5.3° (14560 tets under 15°); no file of `rumi-mesh-surf` differs from `main` (row: not listed; a measurement)
- 2026-11-30 course check M1 planned (user, #2634): continue
- 2026-11-30 #2640 (user): accept
- 2026-11-30 CR [#2639] (user, [#2640]): accept, as work item [#2642]
- 2026-11-30 noted: plan #2278's branch also has an ADR-0052; whichever branch merges second renumbers its own (precedent [#1751])
- 2026-11-30 headless: [#2649] into M2: the Demo's printed table and VTK were in no item (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 headless: review M2 round 1 CRs [#2653] and [#2654] accepted, as work items [#2655] and [#2656] (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 headless: backlog [#2657] into M2 (row: Split, CR triage, commit order, wave dispatch)
- 2026-11-30 review M2 round 3 (code-reviewer): 0 blocking, nothing pulled in; M2 ticked. Backlog from M2's reviews left as plain issues: #2651, #2652.
- 2026-12-01 [#2658] (user): go
- 2026-12-01 M2 accepted as built and ADR-0052 accepted (user, [#2658])
- 2026-12-01 headless: CR [#2659] accepted, [#2487]'s Files gain `crates/rumi-mesh-inhouse/Cargo.toml` (row: Split, CR triage, commit order, wave dispatch)
- 2026-12-01 headless: CR [#2660] accepted, as work item [#2661] (row: Split, CR triage, commit order, wave dispatch)
- 2026-12-01 #2663 (user): reject Backends are swappable at the mesh. every mesher returns a rumi-mesh VolumeMesh and a run id, and a solver depends on those, never on which mesher made them. MeshRequest.mesher picks the mesher (ADR-0005). Not yet met: structural_static and inspect read Gmsh runs only. A trait is added when a caller needs one.
- 2026-12-01 CR [#2662] (user, [#2663]): reject, the rule in the user's wording, as work item [#2693]
- 2026-12-01 headless: review M3 round 1 CRs [#2697] and [#2698] accepted, as work items [#2699] and [#2700] (row: Split, CR triage, commit order, wave dispatch)
- 2026-12-01 headless: backlog [#2701] into M3 (row: Split, CR triage, commit order, wave dispatch)
- 2026-12-01 headless: backlog [#2702] into M3 (row: Split, CR triage, commit order, wave dispatch)
- 2026-12-01 headless: backlog [#2703] into M3 (row: Split, CR triage, commit order, wave dispatch)
- 2026-12-01 headless: backlog [#2704] into M3 (row: Split, CR triage, commit order, wave dispatch)
- 2026-12-01 headless: backlog [#2705] into M3 (row: Split, CR triage, commit order, wave dispatch)
- 2026-12-01 headless: review M3 round 2 CRs [#2706], [#2707] and [#2708] accepted, as work items [#2709] and [#2710] (row: Split, CR triage, commit order, wave dispatch)
- 2026-12-01 headless: backlog [#2711] into M3 (row: Split, CR triage, commit order, wave dispatch)
- 2026-12-01 headless: backlog [#2712] into M3 (row: Split, CR triage, commit order, wave dispatch)
- 2026-12-01 headless: backlog [#2713] into M3 (row: Split, CR triage, commit order, wave dispatch)
- 2026-12-01 review M3 round 4 (code-reviewer): 0 blocking, nothing pulled in; M3 ticked. Backlog from M3's reviews left as a plain issue: #2696.
- 2026-12-01 course check M3 triggered (user, #2714): continue
- 2026-12-01 #2715 (user): renumber
- 2026-12-01 headless: [#2715]'s `renumber` as [#2716] in M3, a review round after; this plan's ADR-0052 is ADR-0054 from here on, and lines above this one keep the old number (row: Split, CR triage, commit order, wave dispatch)
- 2026-12-01 #2717 (user): handmerge
- 2026-12-01 headless: review M3 round 6 on the hand merge of `main` (41a60e1a): 0 blocking, nothing pulled in
- 2026-12-01 headless: `CLAUDE.md` commands re-verified on 4f50bac4: `scripts/setup.sh` (all ok), `scripts/check.sh` (green), `scripts/check.sh --fast` (nothing changed, exit 0), `rumi tools` (lists `mesh`, `inspect`, `thermal_steady`, `structural_static`), `rumi-mcp-mesh`, `rumi-mcp-thermal`, `rumi-mcp-structural` binaries present
- 2026-12-01 headless: Status done; roadmap row AK done (row: not listed; Plan end)
- 2026-12-01 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts)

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
[#2445]: https://github.com/ELEOptics/rumi/issues/2445
[#2449]: https://github.com/ELEOptics/rumi/issues/2449
[#2455]: https://github.com/ELEOptics/rumi/issues/2455
[#2458]: https://github.com/ELEOptics/rumi/issues/2458
[#2462]: https://github.com/ELEOptics/rumi/issues/2462
[#2470]: https://github.com/ELEOptics/rumi/issues/2470
[#2492]: https://github.com/ELEOptics/rumi/pull/2492
[#2497]: https://github.com/ELEOptics/rumi/issues/2497
[#2494]: https://github.com/ELEOptics/rumi/issues/2494
[#2471]: https://github.com/ELEOptics/rumi/issues/2471
[#38]: https://github.com/ELEOptics/rumi/issues/38
[#2472]: https://github.com/ELEOptics/rumi/issues/2472
[#2473]: https://github.com/ELEOptics/rumi/issues/2473
[#2474]: https://github.com/ELEOptics/rumi/issues/2474
[#2475]: https://github.com/ELEOptics/rumi/issues/2475
[#2476]: https://github.com/ELEOptics/rumi/issues/2476
[#2477]: https://github.com/ELEOptics/rumi/issues/2477
[#2478]: https://github.com/ELEOptics/rumi/issues/2478
[#2479]: https://github.com/ELEOptics/rumi/issues/2479
[#2480]: https://github.com/ELEOptics/rumi/issues/2480
[#2481]: https://github.com/ELEOptics/rumi/issues/2481
[#2482]: https://github.com/ELEOptics/rumi/issues/2482
[#2483]: https://github.com/ELEOptics/rumi/issues/2483
[#2484]: https://github.com/ELEOptics/rumi/issues/2484
[#2485]: https://github.com/ELEOptics/rumi/issues/2485
[#2486]: https://github.com/ELEOptics/rumi/issues/2486
[#2487]: https://github.com/ELEOptics/rumi/issues/2487
[#2488]: https://github.com/ELEOptics/rumi/issues/2488
[#2489]: https://github.com/ELEOptics/rumi/issues/2489
[#2490]: https://github.com/ELEOptics/rumi/issues/2490
[#2491]: https://github.com/ELEOptics/rumi/issues/2491
[#2510]: https://github.com/ELEOptics/rumi/issues/2510
[#2511]: https://github.com/ELEOptics/rumi/issues/2511
[#2512]: https://github.com/ELEOptics/rumi/issues/2512
[#2519]: https://github.com/ELEOptics/rumi/issues/2519
[#2520]: https://github.com/ELEOptics/rumi/issues/2520
[#2521]: https://github.com/ELEOptics/rumi/issues/2521
[#2526]: https://github.com/ELEOptics/rumi/issues/2526
[#2527]: https://github.com/ELEOptics/rumi/issues/2527
[#2529]: https://github.com/ELEOptics/rumi/issues/2529
[#2530]: https://github.com/ELEOptics/rumi/issues/2530
[#2531]: https://github.com/ELEOptics/rumi/issues/2531
[#2532]: https://github.com/ELEOptics/rumi/issues/2532
[#2533]: https://github.com/ELEOptics/rumi/issues/2533
[#2534]: https://github.com/ELEOptics/rumi/issues/2534
[#2535]: https://github.com/ELEOptics/rumi/issues/2535
[#2536]: https://github.com/ELEOptics/rumi/issues/2536
[#2539]: https://github.com/ELEOptics/rumi/issues/2539
[#2540]: https://github.com/ELEOptics/rumi/issues/2540
[#2541]: https://github.com/ELEOptics/rumi/issues/2541
[#2542]: https://github.com/ELEOptics/rumi/issues/2542
[#2543]: https://github.com/ELEOptics/rumi/issues/2543
[#2546]: https://github.com/ELEOptics/rumi/issues/2546
[#2547]: https://github.com/ELEOptics/rumi/issues/2547
[#2548]: https://github.com/ELEOptics/rumi/issues/2548
[#2549]: https://github.com/ELEOptics/rumi/issues/2549
[#2550]: https://github.com/ELEOptics/rumi/issues/2550
[#2551]: https://github.com/ELEOptics/rumi/issues/2551
[#2552]: https://github.com/ELEOptics/rumi/issues/2552
[#2553]: https://github.com/ELEOptics/rumi/issues/2553
[#2554]: https://github.com/ELEOptics/rumi/issues/2554
[#2555]: https://github.com/ELEOptics/rumi/issues/2555
[#2556]: https://github.com/ELEOptics/rumi/issues/2556
[#2557]: https://github.com/ELEOptics/rumi/issues/2557
[#2558]: https://github.com/ELEOptics/rumi/issues/2558
[#2559]: https://github.com/ELEOptics/rumi/issues/2559
[#2560]: https://github.com/ELEOptics/rumi/issues/2560
[#2561]: https://github.com/ELEOptics/rumi/issues/2561
[#2562]: https://github.com/ELEOptics/rumi/issues/2562
[#2563]: https://github.com/ELEOptics/rumi/issues/2563
[#2564]: https://github.com/ELEOptics/rumi/issues/2564
[#2545]: https://github.com/ELEOptics/rumi/issues/2545
[#2571]: https://github.com/ELEOptics/rumi/issues/2571
[#2581]: https://github.com/ELEOptics/rumi/issues/2581
[#2582]: https://github.com/ELEOptics/rumi/issues/2582
[#2585]: https://github.com/ELEOptics/rumi/issues/2585
[#2586]: https://github.com/ELEOptics/rumi/issues/2586
[#2587]: https://github.com/ELEOptics/rumi/issues/2587
[#2588]: https://github.com/ELEOptics/rumi/issues/2588
[#2589]: https://github.com/ELEOptics/rumi/issues/2589
[#2590]: https://github.com/ELEOptics/rumi/issues/2590
[#2591]: https://github.com/ELEOptics/rumi/issues/2591
[#2592]: https://github.com/ELEOptics/rumi/issues/2592
[#2601]: https://github.com/ELEOptics/rumi/issues/2601
[#2602]: https://github.com/ELEOptics/rumi/issues/2602
[#2604]: https://github.com/ELEOptics/rumi/issues/2604
[#2605]: https://github.com/ELEOptics/rumi/issues/2605
[#2614]: https://github.com/ELEOptics/rumi/issues/2614
[#2615]: https://github.com/ELEOptics/rumi/issues/2615
[#2617]: https://github.com/ELEOptics/rumi/issues/2617
[#2618]: https://github.com/ELEOptics/rumi/issues/2618
[#2620]: https://github.com/ELEOptics/rumi/issues/2620
[#2621]: https://github.com/ELEOptics/rumi/issues/2621
[#2622]: https://github.com/ELEOptics/rumi/issues/2622
[#2623]: https://github.com/ELEOptics/rumi/issues/2623
[#2624]: https://github.com/ELEOptics/rumi/issues/2624
[#2625]: https://github.com/ELEOptics/rumi/issues/2625
[#2627]: https://github.com/ELEOptics/rumi/issues/2627
[#2628]: https://github.com/ELEOptics/rumi/issues/2628
[#2629]: https://github.com/ELEOptics/rumi/issues/2629
[#2631]: https://github.com/ELEOptics/rumi/issues/2631
[#2642]: https://github.com/ELEOptics/rumi/issues/2642
[#2639]: https://github.com/ELEOptics/rumi/issues/2639
[#2640]: https://github.com/ELEOptics/rumi/issues/2640
[#1751]: https://github.com/ELEOptics/rumi/issues/1751
[#2649]: https://github.com/ELEOptics/rumi/issues/2649
[#2653]: https://github.com/ELEOptics/rumi/issues/2653
[#2654]: https://github.com/ELEOptics/rumi/issues/2654
[#2655]: https://github.com/ELEOptics/rumi/issues/2655
[#2656]: https://github.com/ELEOptics/rumi/issues/2656
[#2657]: https://github.com/ELEOptics/rumi/issues/2657
[#2658]: https://github.com/ELEOptics/rumi/issues/2658
[#2659]: https://github.com/ELEOptics/rumi/issues/2659
[#2660]: https://github.com/ELEOptics/rumi/issues/2660
[#2661]: https://github.com/ELEOptics/rumi/issues/2661
[#2662]: https://github.com/ELEOptics/rumi/issues/2662
[#2663]: https://github.com/ELEOptics/rumi/issues/2663
[#2693]: https://github.com/ELEOptics/rumi/issues/2693
[#2697]: https://github.com/ELEOptics/rumi/issues/2697
[#2698]: https://github.com/ELEOptics/rumi/issues/2698
[#2699]: https://github.com/ELEOptics/rumi/issues/2699
[#2700]: https://github.com/ELEOptics/rumi/issues/2700
[#2701]: https://github.com/ELEOptics/rumi/issues/2701
[#2702]: https://github.com/ELEOptics/rumi/issues/2702
[#2703]: https://github.com/ELEOptics/rumi/issues/2703
[#2704]: https://github.com/ELEOptics/rumi/issues/2704
[#2705]: https://github.com/ELEOptics/rumi/issues/2705
[#2706]: https://github.com/ELEOptics/rumi/issues/2706
[#2707]: https://github.com/ELEOptics/rumi/issues/2707
[#2708]: https://github.com/ELEOptics/rumi/issues/2708
[#2709]: https://github.com/ELEOptics/rumi/issues/2709
[#2710]: https://github.com/ELEOptics/rumi/issues/2710
[#2711]: https://github.com/ELEOptics/rumi/issues/2711
[#2712]: https://github.com/ELEOptics/rumi/issues/2712
[#2713]: https://github.com/ELEOptics/rumi/issues/2713
[#2715]: https://github.com/ELEOptics/rumi/issues/2715
[#2716]: https://github.com/ELEOptics/rumi/issues/2716
