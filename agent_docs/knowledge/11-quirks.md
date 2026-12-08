# Quirks and gotchas (append-only; date + work item + one paragraph)

- 2026-09-24 (plan) — Rhino's public openNURBS lacks meshing/intersection; those functions
  exist only in Rhino's private build; do not expect `ON_Brep::CreateMesh` in the public source.
- 2026-09-24 (plan) — Gmsh has a stable C API (`gmshc.h`); FFI would be easy, but GPL makes
  linking impossible for us. Subprocess only.
- 2026-09-24 (plan) — truck-meshalgo already uses `spade` for parametric-space CDT; useful
  reading for E4-05.
- 2026-09-26 (#11) — The pip `gmsh` wheel's `bin/gmsh` is a Python launcher with shebang
  `#!/usr/bin/env python`, not a rewritten venv shebang. Called by path with the venv not on `PATH`, it runs
  the system Python and fails with `ModuleNotFoundError: No module named 'gmsh'`. Put the venv's `bin` on
  `PATH`. On Linux its `libgmsh.so` needs `libGLU`, `libGL`, `libXrender`, `libXcursor`, `libXfixes`,
  `libXext`, `libXft`, `libfontconfig`, `libXinerama`, `libX11`, `libgomp` (from `objdump -p`), even headless.
  `gmsh --version` prints the bare version on stdout.
- 2026-09-27 (#26) — faer 0.24.4 `matrix_free::conjugate_gradient` with `InitialGuessStatus::Zero` never
  writes b into its residual buffer: it returns `NonPositiveDefiniteOperator` or false convergence (true
  ‖Ax−b‖/‖b‖ = 1). Zero x and pass `MaybeNonZero`. `Diag` as `Precond` multiplies, so Jacobi is the
  inverse diagonal.
- 2026-10-05 (#62) — Gmsh 4.15.2 (pip wheel, OCCT 7.8) and STEP names. (1) `setEntityName` and named physical
  groups do not reach `gmsh.write("x.step")`: every `PRODUCT` is `'Open CASCADE STEP translator 7.8 1.<n>'`
  and every `ADVANCED_FACE` label is `''`. (2) On `gmsh.merge` (`Geometry.OCCImportLabels` = 1, default) a
  solid's `getEntityName` is the assembly path `Shapes/<root PRODUCT>/<NAUO id>/<part PRODUCT>`, built from
  `PRODUCT`'s second field (name), not the first (id): hand-editing `PRODUCT('metal','metal',...)` gives
  `Shapes/two_slab/1/metal`, so take the last `/` component. Face labels (`ADVANCED_FACE('top',...)`) are
  not read: every surface name is `''`, Gmsh-written or hand-edited. (3) `occ.fragment` of two touching boxes
  keeps volume tags and names; the two coincident interface surfaces become one (the first part's, (2,6)),
  and surfaces after the dropped tag shift down (glass top (2,12) becomes (2,11)), so build any tag map
  after fragmenting, never from the import tags. (4) With the venv's `bin` first on `PATH`, `python3`
  resolves to `.venv/bin/python3` (a symlink to the base interpreter; `pyvenv.cfg` makes `import gmsh`
  work, also from a child process and under `env -i PATH=...`). Script and output: issue #62.
- 2026-10-06 (#136) — Gmsh 4.15.2's OCC sphere (`occ.addSphere(0, 0, 0, R)`, `fixtures/step/sphere.py`) is
  one surface with parameters (u, v) in [0, 2π] × [−π/2, π/2]: u is the longitude from +x towards +y, v the
  latitude. Its seam is the half meridian u = 0 = 2π (y = 0, x > 0) and its poles are v = ±π/2 (±z), where
  the parametrization is two-valued or degenerate (not tested there); keep a face-map point off both, e.g.
  (0, R, 0) at (u, v) = (π/2, 0). Gmsh writes the lone solid's `PRODUCT` as
  `'Open CASCADE STEP translator 7.8 1'` (no `.1` suffix, unlike an assembly's parts) in both its id and name
  fields; after renaming, `getEntityName(3, 1)` on merge is `Shapes/sphere`.
- 2026-10-09 (#340) — The Onshape lens assembly (`fixtures/step/Cooke Triplet Barrel Demo.step`) probed with
  the pinned Gmsh 4.15.2 Python API (`python3 -I`, plan #336 Ground truth). (1) Five volumes, named
  `Shapes/Lens 1`, `Shapes/Lens 3`, `Shapes/Image Plane`, `Shapes/Lens 2`, `Shapes/Barrel`; `region_name`
  gives `Lens 1` ... `Barrel` (spaces kept, no collision). (2) The 40 `Curve N` products name no entity of
  dim 0 to 2 and come through as about 290 free curves (313 curves in all), which `Mesh.SaveAll = 1` would
  write as line elements. (3) Lens 2 does not mesh, alone or with the others: `PLC Error: A segment and a
  facet intersect at point (4.99933, -0.00012, 8.69646)` (rim edge, curve 11, against surface 12). It fails
  at `Mesh.MeshSizeMax` 2, 1, 0.3 and 0.2, with 2D algorithms 1, 2, 5, 6 and 8, with HXT, with curvature
  sizing, with `Geometry.OCCFix*`, with the free curves removed, and after `occ.healShapes()`; `OCCSewFaces`
  gives 0 tets. Barrel, Lens 1, Lens 3 and Image Plane each mesh alone (h = 1 mm: 29,690 / 3,581 / 2,200 /
  7,651 tets). (4) No lens shares a face with the barrel: after `fragment` no surface has two volumes.
  `occ.getDistance` to the barrel: Lens 1 0.160 mm, Lens 3 0.0022 mm, Lens 2 0 (a line contact). (5) `Image
  Plane` is a 0.1 mm thick, r 18.2 mm disc at z = 60.2 mm, 41 mm beyond the barrel: an optical reference,
  not a part.
- 2026-10-09 (#108) — `python3 -c` puts the cwd first on `sys.path` and `PYTHONPATH` follows, so a `gmsh.py`
  in either shadows the pinned Gmsh. `rumi-mesh-gmsh` runs `python3 -I` for the version check and `mesh.py`.
  `-I` (isolated) keeps a venv's site-packages: they come from `pyvenv.cfg`, not the environment, so the pin
  check still passes. `-P` alone would drop only the cwd, not `PYTHONPATH`.
- 2026-10-11 (#390) — Gmsh 4.15.2: after `occ.cut([barrel], [lens], removeTool=False)` with Lens 2 trimmed to a
  rim of r 4.995 (`12-cad-healing.md`, `probe4.py`) and `occ.remove([(3, lens)], recursive=True)`, two faces of
  the lens (a BSpline optical face, a r 4.995 cylinder) stay in the model bounding no volume
  (`gmsh.model.getAdjacencies(2, tag)[0]` empty), and `generate(3)` meshes them: `Invalid boundary mesh
  (overlapping facets)` against the bore. The orphan-flow block of `probe4.py` prints the case: Lens 1 and Lens
  3 removed first, the barrel cut by the trimmed Lens 2 alone. There the barrel is mass 5376.267 and 14 faces
  before and after (it did not change), the orphans are 29 and 44, the cut's output volume lists faces 30 to 43
  in `getBoundary` (with or without `combined=False`: the orphans are not in it), and the failure names 44
  against 43, the bore. This is not the `only Lens 2` row of that probe (barrel cut by all three lenses, Lens 2
  the only lens kept): its `fragment` consumes the orphan, so it prints `orphans=0`; the rows `only Lens 1` and
  `only Lens 3` print `orphans=2` at glue 0 and `orphans=3` at glue 1, a count with no tags. `occ.remove` and `gmsh.model.removeEntities` of the
  orphans, with or without `recursive`, leave them (printed), and `occ.copy` of the cut volume still carries 14
  faces and adds two new orphans, 59 and 60 (printed). Ad hoc, not in `probe4.py`: that the new orphans are a
  BSpline surface and a cylinder, and that `occ.healShapes(..., makeSolids)` rebuilds the barrel without the
  orphans but renumbers volumes and broke the fragment that followed (one whole-model `healShapes` call in the
  probe's flow emptied the model instead, so that run is not reproduced). A cut by Lens 1 or Lens 3 leaves none
  (the `L1+L3 cut` row prints `orphans=0`). After a cut, list the surfaces with no adjacent volume before
  trusting a `generate(3)` failure to the geometry.
- 2026-10-11 (#405) — Gmsh 4.15.2, addition to the #390 entry above (orphan faces left by `occ.cut`;
  `12-cad-healing.md` lines 166-167 hold the same two attempts). Ad hoc, not in `probe4.py`: `removeTool=True`
  on the cut also leaves the orphans, and `Mesh.MeshOnlyVisible` hiding them fails with `PLC Error`.
- 2026-10-11 (#424) — Gmsh 4.15.2: `Mesh.MeshSizeMax` is a target, not a cap. With it at 1 mm, the triplet
  fixture's optical-face edges (`fixtures/step/triplet.step`, six faces `opt:1` to `opt:6`) run from 1.271 mm
  (opt:2) up to 1.724 mm (opt:6), the longest edge L of each face back-solved from the printed bound with
  `FACET_SAG` 0.04 mm (#424's issue comment has the table). Budget for up to about 1.7x the size
  when a bound depends on edge length; `FACET_SAG` takes 2x headroom over (2h)^2/(8 R_min) for this.
- 2026-10-11 (#438) — correction to the #405 entry above: its "`12-cad-healing.md` lines 166-167" are lines
  167-168 (`removeTool=True` on 167, `Mesh.MeshOnlyVisible` on 168). Read them in the `Defect table` section of
  `12-cad-healing.md`, which holds the same two attempts; lines move, the section name does not.
- 2026-10-12 (#456) — correction to the #424 entry above: its face names `opt:1` to `opt:6` are phos-core
  interface indices plus one. Under ADR-0023 the faces are `opt:0` to `opt:5`, so `opt:k` there is `opt:k-1` now
  (opt:2 is `opt:1`, opt:6 is `opt:5`).
- 2026-10-12 (#476) — Gmsh MSH 4.1 second-order node order (Gmsh reference manual, "Node ordering"), against
  VTK. Type 11 (10-node tet): nodes 0 to 3 are the corners; nodes 4 to 9 are the mid-edge nodes of edges 0-1,
  1-2, 2-0, 3-0, 3-2, 3-1. VTK_QUADRATIC_TETRA has 0-1, 1-2, 2-0, 0-3, 1-3, 2-3. So Gmsh's nodes 8 and 9 swap
  into VTK's 9 and 8 (`tet_mids = [n4, n5, n6, n7, n9, n8]`); 7 is the same edge in both. Type 9 (6-node
  triangle): nodes 3 to 5 are the mid-edge nodes of edges 0-1, 1-2, 2-0, the same as `boundary_mids`. Type 8
  is the 3-node line (corners, then mid), skipped like type 1. From the manual and VTK's cell documentation,
  and pinned by `msh::tests::reads_one_tet10_msh41`; not checked against a real second-order Gmsh file until
  #477.
- 2026-10-12 (#236) — MIL-HDBK-5J stores its figure-page text (axis labels) as encoded glyphs, so text
  extraction cannot read it. Figure values can still be read from the PDF's vector paths with PyMuPDF
  `page.get_drawings()`, calibrated against the major grid lines. Figure 3.6.2.0 (6061) is on PDF page index 574
  (p. 3-273); there 0 °F sits at x = 291.14 pt with 30.0 pt per 200 °F, the y major grid lines are 40.645 pt
  apart, and K = 0 / C = 0 is at y = 578.57. Table 3.6.2.0(b1) is on PDF page index 565 (p. 3-264) and its text
  extracts normally. The copy used is on everyspec.com: MIL_HDBK_5J.139.pdf, 67 MB.
- 2026-10-12 (#548) — CalculiX ccx 2.23 reads at most 20 characters per data field. A wider field fails its card
  (`*ERROR reading *NODE`), and ccx then drops that node and every element and set that names it. That shows as
  the `> nk` warnings and the `*ERROR reading *FILM` of CR #547, far from the cause. `rumi-ccx`'s `inp::num`
  keeps every value within `FIELD_WIDTH` (20). Found by bisecting a deck against the binary. When a deck loses
  nodes or a later card fails, check for a field wider than 20 characters first.
- 2026-10-13 (#575) — `rmcp` 3.5.1 (read from `cargo info rmcp@3.5.1`, rust-version 1.88): `default` is
  `base64`, `macros` and `server`; `transport-io` (stdio server transport) is not a default, so `rumi-mcp` names
  it. `server` pulls in `schemars` (rmcp's own re-export, `rmcp::schemars`), so request DTOs need no direct
  `schemars` dependency. Its MSRV 1.88 raised the workspace `rust-version` from 1.85, and at 1.88 edition 2024
  turns on clippy's `collapsible_if` (let-chains), as #588 fixed in `rumi-mesh-gmsh`. A client needs `client`
  and `transport-child-process`, which `rumi-mcp` takes as dev-dependencies only.
- 2026-10-13 (#580) — `rmcp` 3.5.1 server without the macros: implement `ServerHandler` (`get_info` returns
  `ServerConfig`, `list_tools`, `call_tool`) and `.serve(rmcp::transport::stdio())` (`ServiceExt`). `call_tool`
  returns `CallToolResponse` (`CallToolResult::structured(..).into()`), not `CallToolResult`; `structured` also
  fills `content[0].text` with the JSON, which a plain client reads. `Tool::new` takes the schema as
  `Arc<serde_json::Map>`. Stdio is newline-delimited JSON-RPC. A tool error is a result with `isError: true`,
  not a JSON-RPC error. `spawn_blocking` works on a `current_thread` runtime with only tokio's `rt`.
- 2026-10-14 (#674) — After `cut`, `cut` (`removeTool=False`) and `fragment` on the Cooke STEP, 262 vertex pairs on the
  y=0 seam lie within 1e-6 mm, and Gmsh meshes each copy. `rumi-validate` `conformity` then reported 264 coincident
  nodes (CR #669). `removeDuplicateNodes()` after `generate(3)`, with `heal.json` present, took 9857 nodes to 9610 (247
  fewer): 247 node pairs lie within 1e-5 mm and none between 1e-5 and 1e-3 mm, so the merge touches only the seam
  copies. After it both Cooke tests pass (a6459c5, #671). Without a heal map the call is not made and the run is
  unchanged. Found by CR #669; decision in ADR-0025.
- 2026-10-15 (#735) — truck-geometry 0.5 `NurbsCurve<V>` stores homogeneous control points: `NurbsCurve<Vector4>`
  holds `(w x, w y, w z, w)`, so the 2D form is `NurbsCurve<Vector3>` with `(w x, w y, w)`. Build it from a
  `BSplineCurve` of the pre-multiplied points; passing plain `(x, y, z, w)` gives a wrong curve with no error. Its
  `subs` returns the projected point (divided by `w`) and `der`, `der2` the derivatives of the projected curve.
  `rumi-nurbs`'s tests against truck multiply by `w` first (`tests/oracle.rs`, `homogeneous4`).
- 2026-10-15 (#762, CR #760) — truck-geometry 0.5 `NurbsSurface::uuder` and `vvder` are wrong for rational surfaces
  of degree 3 in the differentiated direction. Minimal input: degrees (3, 1), one nonzero corner control point
  z = -3.3164, all weights 0.5, so z = -3.3164 u^3 v and S_uu = -19.898 u at v = 1; at (0.9, 1) truck gives -8.954
  (correct -17.908), at (1, 1) it gives -9.949 (correct -19.898), the same as its `uder`. Degree 2 is right, `uvder`,
  `uder`, `vder` and `subs` are right. `rumi-nurbs`'s oracle compares S_uu and S_vv against a central difference of
  `uder` and `vder` instead (`NURBS_FD_STEP`, `NURBS_FD_ORACLE`).
- 2026-10-15 (#766, review M3 round 1) — correction to the #762 line above: truck-geometry 0.5's `uuder`/`vvder` bug
  also hits non-rational `BSplineSurface` at degree 3, not only rational surfaces. Evidence: degrees (2, 3),
  kv = [0,0,0,0,2,2,2,2]. At (0.2, 0.7) truck's `vvder` z is -1.171875, while rumi and a central difference of S_v
  give -2.34375; at (0.7, 1.3) the sign flips. truck is off by a factor of 2.
- 2026-10-15 (#772, #604) — correction to the 2026-10-13 (#575) `rmcp` line above ("`rumi-mcp` takes [`client` and `transport-child-process`] as dev-dependencies only"): `crates/rumi-mcp/Cargo.toml` has no `[dev-dependencies]` and does not name those features; it takes only `server`, `macros` and `transport-io`.
- 2026-10-24 (#1037) — `cargo clippy --version` prints `clippy 0.1.<minor> (<hash> <date>)` (`clippy 0.1.99`, never `1.99.1`), so compare clippy with rustc by the `(<hash> <date>)` build, not the release number. rustup's `RUSTUP_TOOLCHAIN` reaches the child processes of `cargo test`, so a child `rustc` is the build cargo runs, and `rust-toolchain.toml` decides it.
- 2026-10-24 (#1038) — clippy 1.99 adds `chunks_exact_to_as_chunks` (`chunks_exact(3)` becomes `as_chunks::<3>().0`, stable since 1.88). `cargo clippy --keep-going -- -D warnings` never lints the dependents of a crate that fails, so list every hit without `-D warnings`.
- 2026-10-24 (#1068) — `\s` in `git grep -E` matches no whitespace (the ERE engine has no `\s`); use `[[:space:]]`. With `submodule.recurse=true` in `~/.gitconfig`, `git grep --untracked` dies (rc 128); pass `--no-recurse-submodules`.
- 2026-10-26 (#1094) — Onshape's OpenAPI document (`https://cad.onshape.com/api/openapi`, 1.222, servers `/api/v17`) types `getPartStudioFaces` (`.../partstudios/d/{did}/{wvm}/{wvmid}/e/{eid}/tessellatedfaces`) as an object `BTExportTessellatedFacesResponse` with `bodies`, not a list; the faces are only on the subtype `BTExportTessellatedFacesBody` (`id`, `name`, `bodyType` "SOLID", `faces[].facets[]`) that the base `BTExportTessellatedBody` hides. Vertices are `BTVector3d` objects `{x, y, z}` in m, not triples. `bodyType` is upper case there (`solid` in the parts listing). The reply has no top-level `microversionId`, so `tess.py` reads it from `massproperties`. The document does not say what a body `id` is or when a facet carries `indices` (`outputIndexTable`) rather than `vertices`.
- 2026-10-26 (#1095) — first live run of `tess.py` (API v9 on `tessellatedfaces`, chord and angle from `MESH_CHORD`/`MESH_ANGLE`) confirmed every open point of the #1094 line above with no code change: the reply is an object with `bodies`, a body `id` is the part id (the sphere's is `JFD`), facets carry three `vertices` (no `indices`), the sphere check passed, and all seven goldens are under 0.6 MB. `python3 -I tools/oracle-onshape/tess.py` fails (`-I` drops the script directory, so `import mass` fails); run it as `python3 tools/oracle-onshape/tess.py`.
- 2026-10-26 (#1190, #1198) — `tess.py` now loads `mass.py` by path (`_load_mass()`), so `python3 -I tools/oracle-onshape/tess.py` runs; this supersedes the #1095 line above, whose advice to drop `-I` no longer applies.
- 2026-10-29 (#1290) — Gmsh 4.15.2's `gmsh.algorithm.tetrahedralize` returns a strict subset of a point set's Delaunay tets and adds no Steiner point: it leaves out tets near the hull instead of filling the convex hull (200 points: 1048 tets against rumi-mesh-tet's 1131; 10^4 points: 65357 against 66410). The 83 extra tets at 200 points are real volume (0.108 to 388.96 mm³, 5444.26 mm³ in all), not slivers. Check `theirs <= mine`, never equal sets; Gmsh is no reference for tet sets or counts (roadmap, Facts for later rows).
- 2026-10-29 (#1369) — A concave fillet's rim lies on the tube angle ±π. In `boss.step` the fillet at the boss's foot is a `TOROIDAL_SURFACE` of major 6, minor 1 whose tube centre is at radius 6, z = 6, so its edge with the boss cylinder (radius 5, z = 6) is at tube angle π (direction −radial) and its edge with the plate (radius 6, z = 5) at −π/2; a tube angle taken in (−π, π] puts the cylinder rim exactly on the cut. A convex fillet (major 4, minor 1) has its rims at 0 and π/2. Read the tube angle with a cut chosen per face, not fixed at π.
- 2026-10-29 (#1396, CR #1389) — OCCT 7.8.1 (Gmsh 4.15.2) writes a concave fillet torus's loop with the same direction as its neighbours on two edges: in `boss.step`, loop #170 of torus #168 runs the same way as the neighbours over `EDGE_CURVE` #21 (plane #17) and #196 (cylinder #423). A use's direction is the `ORIENTED_EDGE` flag against the `FACE_BOUND` flag; `same_sense` plays no part. `rumi-step` repairs it shell-wide (`topology::edge_use_repair`): it reverses a loop only when two or more edges are used the same way twice, that loop holds all of them, and reversing it leaves none used the same way twice. One doubled edge alone is not repaired (it does not say which of its two loops is wrong); `StepSolid::reversed_loops` lists the `FACE_BOUND` ids reversed.
- 2026-10-30 (#1403, corrects #1369) — The concave fillet's edge with the plate is at tube angle +π/2, not −π/2. The torus axis in `boss.step` is −Z (#44–#47), so local z at world z = 5 is +1: `coords` of (6, 0, 5) gives atan2(1, 0) = π/2. The cylinder rim at π is unchanged.
- 2026-10-30 (#1376) — Gmsh 4.15.2 `occ.addBSplineSurface` alone writes an `OPEN_SHELL`, not a solid; `fixtures/step/rational.py` fragments a box by the patch and removes the upper volume (recursive). The nine net points `addBSplineSurface` was given stay as entities: left in, they become a second product with a `GEOMETRIC_CURVE_SET`, so the script `occ.remove`s them first. The result has one `PRODUCT`, a `RATIONAL_B_SPLINE_SURFACE` and a `RATIONAL_B_SPLINE_CURVE`; OCCT reads 6 faces, 12 edges, volume 1086.4861382547203.
- 2026-11-10 (#1910, CR #1926) — `insert_on_walls`' `ambiguous` arm (an edge of two open walls that stays an edge) was searched for an input that sets it with a surface fan, so that a test could tell `if ambiguous || !fan_is_surface` from `if !fan_is_surface`. Searched: open sets of three walls with p at barycentric points, the 3x3 grid box, and about 150 jittered grid boxes. None found: when the shared edge survives, the other wall's own edges put a spoke in 3 or more fan faces, so `fan_is_surface` already refuses. The mutant is believed equivalent, not proved; the arm stays as defence in depth (comment at the arm).
- 2026-11-10 (#1925, CR #1927) — In `refine.rs`, the mutant `any = self.split_crossed(f, s)?;` -> `any = self.split_seg(s)?;` (the `Refused::Elsewhere` arm) passes every test and is believed equivalent on planar Delaunay patches, not proved. Argument: ball(s) contains the disc about X of radius at least R - |Og| + |gX| (R the circumradius of the sliver f, O its circumcentre, g its centroid, X the point where the ray g->O crosses s, h the cap sliver's height), so the longest-edge midpoint M escapes it only if |Mg| >= R - |Og|; for a cap sliver |Mg| = h/3 < 2h/3, so `split_edge` is refused into s and ends in the same split of s. Search: chords through X on g->O with both ends on the circle cut through f; a far s makes `outline_crossing` return None; a near s is flipped away by `recover`. The call differs only where f's circumcircle is not an in-plane emptiness condition (a curved patch). It stays, with a comment at the call.
- 2026-11-10 (#1937, corrects #1925) — The #1925 line's "for a cap sliver |Mg| = h/3" holds only when the apex is directly above M, the longest edge's midpoint. In general M - g = (A+B)/2 - (A+B+C)/3 = (M - C)/3, so |Mg| = |MC|/3, which is at least h/3 and equals it only when C projects onto M. The argument shows the bound for that case only; the recorded search backs the rest, so the mutant stays believed equivalent, not proved.
- 2026-11-10 (#1917) — `widen_loop_closure` hides a missing `Singular` trim at a collapsed row: a loop whose trims leave a gap at a pole (the row of a B-spline net whose control points coincide) still closes once the closure tolerance is widened to the gap, so the face reads with no error and no `Singular` trim. Look for the missing trim, not an error. `pcurve::poles` finds a collapsed row at a `u` end as well as a `v` end, and `topology.rs` must insert the trim from it (plan 1914, case F).
- 2026-11-17 (#2177) — On an analytic surface `u` and `v` are the angle and the height themselves, so a `Horizontal` circle or a `Vertical` seam written as a straight uv segment leaves the edge wherever the edge's parameter is not uniform in angle (boss.step's cylinder #423 rim: 4e-2 mm at the first of 64 samples). `topology::periodic_trims` fits every segment trim of an analytic surface with `pcurve::fit_from`, as for the torus; a patch keeps its segments. The fit checks its gap at 17 samples only, so at 64 samples the same rim is still 1.3e-2 mm from its edge (a straight segment: 7.9e-2; both by the direct gap, 13 and 79 times the import tolerance); `build()` widens that edge. A fit may also end an ulp past the knot range (`6.283185307179587` against `..586`): evaluate after wrapping.
- 2026-11-17 (#2209, CR #2207) — spade 2.15.1 `insert` returns `InsertionError::TooSmall` for a nonzero coordinate whose magnitude is under `spade::MIN_ALLOWED_VALUE` (about 1.8e-43); an exact 0 is fine. A fitted pcurve along a domain edge evaluates to such a residue where the exact coordinate is 0: with `pcurve::fit_from` checking 65 samples, triplet solid 0's face 5 (edge 7, sample 88) evaluated to uv `(1.2920420609627106, 1.1916896226341108e-58)`, so `cdt.insert` failed as "face 5: insert: TooSmall". No sample the fit inverts is that small; the residue is the cubic's value between samples. `rumi-mesh-surf` `face.rs` `insert_uv` snaps a coordinate under the minimum to 0. `refine.rs` inserts a centroid unsnapped.
- 2026-11-17 (#2202, corrects #2177) — #2177's line above says "`build()` widens that edge": it does not. `build()` widens an edge only from `PcurveOnEdge`'s 8 samples (`crates/rumi-brep/src/builder.rs:201`), which the fitted rim passes. `pcurve::fit_from` now checks its gap to the edge at 65 samples (`2 * CHECK_SAMPLES + 1`, `CHECK_SAMPLES = 32`; spec E3-06 step 4, CR #2204), not 17, and doubles until the fit is within the trim's tolerance there, so boss.step's cylinder rim (1.3e-2 mm at 65 samples before) lies within `IMPORT_BOOLEAN` at all 65 (`a_cylinder_rim_on_an_angle_surface_lies_on_its_edge`).
- 2026-11-17 (#2212) — `insert_uv` (the `MIN_ALLOWED_VALUE` snap above) now lives in `rumi-mesh-surf` `refine.rs` beside `Cdt`, and both `face.rs` and the refinement loop insert through it; the "`refine.rs` inserts a centroid unsnapped" line above no longer holds.
- 2026-11-21 (#2287, CR #2337) — A cylinder's trims are now lifted (`pcurve::lift_loop`), not fitted: the fit of #2177 and #2202 no longer runs on a cylinder, and `a_cylinder_rim_on_an_angle_surface_lies_on_its_edge` is removed (ADR-0047). The face's box is the fixed turn `(u0, u0 + tau)` in `u` and grows only in `v`. A flipped `ORIENTED_EDGE` (nist_ftc_11's `#81`) now reads as `LoopNotClosed`, not `BadParameter` on `#80`: the lift turns the loop's closure gap into the error first.
- 2026-11-22 (#2365, CR #2349) — The Cooke Triplet Barrel Demo's one fitted cylinder trim set was Lens 2's barrel face (solid 0's face 0): two whole rims that are fitted B-splines, not circles, with a synthesised seam at each end. `synthesised_off_analytic` sent it to `closed_seam_trims`, which fits, so #2287's lift in `periodic_trims` never saw it. A cylinder now takes `lifted_trims` there; a `LoopNotClosed` from it is `Unsupported` naming the cylinder, as the fitted path refused rims that do not meet on the seam. The docs' "a cylinder trim is lifted" holds for every file. Lifting it raised `Cooke Triplet Barrel Demo#3`'s mass residual from 1.2335e-4 to 1.2760e-4 (base 1.234e-4), so `no_mass_residual_rises` now fails there too, before `nist_ftc_07_asme1_rd#0` (#2366).
- 2026-11-23 (#2368, CR #2374) — A lifted trim can raise a solid's mass residual against OCCT: `Cooke Triplet Barrel Demo#3`'s rose from 1.2335e-4 to 1.2760e-4 after #2365, and `nist_ftc_07_asme1_rd#0`'s from 1.603e-6 to 1.605e-6 after #2287. The old fitted pcurve's error is gone, so the residual now shows the rest of the model's error; the lift is not wrong. `BASE_RESIDUAL` holds both re-measured figures (ADR-0047).
- 2026-11-25 (#2293, CR #2441) — A cone, torus and sphere face's trims are lifted too, and its box is rebuilt from the lifted pcurves with `quadric.patch` (a torus's `v` seeded empty; not rebuilt when a `closed_seam_trims` bound is present), its `v` ends snapped onto the quadric's pole rows within `COINCIDENT` so `Surface::poles` finds them. `lift_loop` keeps `u` continuous across a pole, so a loop round an apex ends a whole turn from where it started: `lifted_trims` lifts the trims after the first pole again a turn back and `insert_pole_trims` adds the `Singular` trim. A hemisphere's two meridians are a half turn apart at the pole, a tie for continuity (`POLE_TIE`; `lift_loop` rounds it to `+pi`): the side that gives the loop the sign its face wants (counter-clockwise, clockwise on a reversed face) is taken (NIST FTC 6's sphere #351). An edge end a rounding below an apex has `v < 0`, which the apex patch does not evaluate: `face` moves the apex down to the lowest sample within `COINCIDENT`. A lifted pcurve is the closed-form inversion onto the unbounded surface, not a fit clamped to the box, so an off-surface rim's gap is its perpendicular distance (ADR-0047).
- 2026-11-26 (#2426, CR #2453, #2459) — A `BASE_RESIDUAL` figure below `MASS_OCCT_REL` (1e-10) is a rounding floor, not a measurement to hold: `no_mass_residual_rises` bounds each solid by `figure.max(MASS_OCCT_REL)`, so `MASS_OCCT_REL` holds it and the figure does not. Three entries moved by noise at the M2 head (8905680), quadrature converged (`EXTRA_POINTS` 8/16/32 give figures that wander both ways) and the figure at `746581c` the same: `Cooke Triplet Barrel Demo#2` 7.974e-14 → 1.398e-13, `sphere#0` 4.303e-16 → 5.428e-16, `triplet#1` 2.002e-13 → 2.0039e-13 (all 3+ decades under the floor; table on #2426's comment 7158571906). They are not removed fit error. No figure was edited (the user answered `accept` on #2459, rejecting CR #2453 on #2454).
- 2026-11-18 (#1789, CR #2229) — Cooke Lens 1's surface from rumi-mesh-surf is 1586 single-triangle patches with angles from 4.89 to 163.6 degrees, so every edge of it is a subsegment. `refine` on it cascades through subsegment splits (4533 of 4533 new nodes, all `NodeCap` at 5329), and no wall rule changes that: candidates (i), (ii), (iii) leave the 4533 untouched. See `agent_docs/knowledge/14-refinement-planar-walls-study.md` (#2219, #2220).
- 2026-11-21 (#2302, #2325) — main's AG merge (plan #2171) moved Cooke Lens 1's `rumi-mesh-surf` surface: it now recovers with 804 nodes and 1604 triangles (`recover` 5 flips, 0 Steiner points, 10 triangles differ, smallest angle 4.2°, edges 0.12 to 5.84 mm; measured at `BASE` 36b771d, plan #2319), so the 2026-11-18 (#1789, CR #2229) line's "1586 single-triangle patches" and doc 14's 1586, 4533 and 5329 figures were measured on the pre-merge branch. Gmsh's surface of the same solid has 836 nodes and 1668 triangles (smallest angle 38.7°).
- 2026-11-23 (#2386, found by #2358) — spade 2.15.1 never splits a constraint edge: with `keep_constraint_edges()` its refinement leaves a triangle whose circumcentre lies in the diametral circle of a boundary piece, so its area bound leaves a triangle whose circumcentre encroaches a piece and `refinement_complete` is still `true` (spade has no "encroached segment" failure). The triangle stays under the angle floor. `rumi-mesh-surf` step 6 therefore splits the piece itself (`refine::choose_piece`, shared by both faces of the edge through `EdgeCache::split_piece`) and triangulates the faces again.
- 2026-12-01 (#2721) — serde_json's default float parse is not guaranteed to round-trip an `f64` exactly (its `float_roundtrip` feature does, a `[workspace.dependencies]` change), whereas Rust's `{}` writes the shortest round-trip form and `str::parse::<f64>` reads it back correctly rounded. An in-house run's coordinates therefore stay in `mesh.vtk` (read by `rumi_mesh::vtk::read_vtk`) and `tags.json` holds integers and strings only.
- 2026-12-02 (#2753, plan #2746, ADR-0056) — A Steiner point is rounded to `f64`, so it is not exactly in its patch's plane: ADR-0040's definition (exactly coplanar, `orient3d` = 0), recomputed every round, then splits the patch in two, its chords become segments, and they split again without end (`NoProgress` on Cooke solid 4's cone at chords 0.01, 0.0105, 0.011). A patch is now computed once and keeps its seed triangle's input nodes as its plane. Rotated copies of the STEP still fail where a split point falls on an existing node (rot4 4 to 0, rot6 9 to 5 of 11; backlog #2766).
- 2026-12-02 (#2753, plan #2746) — `represent`'s witness (the facet a triangle belongs to) came from `HashMap` iteration order, so a triangle on the edge of two candidate facets got whichever the hasher gave first and a winding or facet choice could differ from run to run. Step 6.3 now takes the nearest facet with a tie-break (dfce9639, spec E4-07); do not rely on iteration order of a `HashMap` for any decision in `rumi-mesh-tet`.
- 2026-12-05 (#2689, plan #2664) - Seam-free faces (row AI): a cap's rim and its one-trim pole loop are joined into one ring with a cut, so the pole point appears twice in the ring; the sized chart's per-ring `singular` count then refused the face as "more than one pole" (#2683). Count distinct poles (`poles.len() != 1`), never ring entries. A cap's area deficit is dominated by the rim polygon, so its test bound is `2 * chord / (R cos lat0)`, not `MESH_OCCT_REL` (1.7% observed). A face with no seam edge still needs its pole and apex vertices to be the file's own (`cap_face` reuses a `VERTEX_LOOP` or seam end) or the `edges + turns` count sees a second vertex. A torus band's tube range must come from the rims' turn direction, not a circular mean, which flips for two rims (#1734). An in-place test rename hides its `#[test]` from `check-tests-touched.sh`; add the renamed test beside the old one (#2686).
- 2026-12-05 (#2928, #2927) — After `occ.cut` Gmsh keeps orphan surfaces (no adjacent volume) and meshes them, so on `fixtures/step/Cooke Triplet Barrel Demo.step` (`mesher: gmsh`) about 311 of 3402 nodes are in no tet; their conduction rows are zero and `thermal_steady` fails `system is singular (NonPositivePivot { index: 0 })`. `rumi_mesh_gmsh::read_run` now drops those nodes (renumbering the rest in order) and the boundary triangles on them; `rumi_mesh::read_msh` still keeps them.
- 2026-12-06 (#3010, CR #3003 rejected, plan #2980) — Legacy VTK_WEDGE (13) takes rumi's wedge order as written: nodes 0-1-2 counter-clockwise seen from 3-4-5 (CONVENTIONS), so `write_vtk` swaps nothing. Probe (`vtk` PyPI wheel under `uv run --with vtk`; one wedge on (0,0,0), (1,0,0), (1,1,0) with the same triangle at z = 1): order `0 1 2 3 4 5` gives `vtkCellSizeFilter` volume +0.5, `vtkMeshQuality` wedge volume +0.5 and `vtkCellValidator` state 0 (valid); the swapped order `0 2 1 3 5 4` gives -0.5, -0.5 and state 32 (wrong face orientation). The vtkWedge class doc's "normal points outward" sentence is easy to read the other way; trust the probe, not that reading. A swap would turn every wedge in a written file inside out.
- 2026-12-07 (#2997, plan #2980) — CalculiX 2.23 `C3D6` takes VTK_WEDGE's node order as written, so `write_model` swaps nothing; `C3D8` likewise takes VTK_HEXAHEDRON's. A probe of the pinned `ccx` on one unit wedge: the VTK order ran, nodes 2/3 and 5/6 swapped gave `nonpositive jacobian` (the same for `C3D8` with nodes 2 and 4 swapped). A swap is easy to expect because the vtkWedge doc text reads opposite to VTK_WEDGE's actual winding (the #3010 entry above); only the probe settled the `C3D6` order. Quadrature differs: `C3D6` is documented as 2 integration points, rumi's `Wedge6` uses 6, so the two agree only on a constant integrand (O3's wedge leg is a uniform dT on a determinate bar; |du| 4.5e-14). `C3D8` is fully integrated like rumi's Hex8 (cantilever |du| 1.3e-7, under `XCHECK_U_REL`). Details: `agent_docs/oracles/calculix.md`.
- 2026-12-08 (toolchain bump to 1.100.1) — clippy 1.100 widens `needless_range_loop` to a loop index used only on a nested place, `for j in 0..4 { if t.tets[n].adj[j] == x { t.tets[n].adj[j] = y } }`, which 1.99 passed; `rumi-mesh-tet`'s four copies became `Tet::replace_adj`. Cargo 1.100 also warns `unused workspace dependency` for a `[workspace.dependencies]` entry no member uses (`nalgebra`); a warning only. Cargo 1.100 also moves to a new build-dir layout: a build script's stdout is `target/<profile>/build/<pkg>/<hash>/run/stdout` beside `out/` (`OUT_DIR`), no longer `build/<pkg>-<hash>/output`, so `rumi-jobs/tests/build_script.rs` reads it through `build_output()`, which tries both.
