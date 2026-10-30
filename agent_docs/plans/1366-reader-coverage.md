# Plan [#1366]: Reader coverage: the torus and rational B-splines

Status: done 2026-10-30
Branch: `plan/1366-reader-coverage` PR: [#1379] Depends on: none Roadmap: `agent_docs/roadmap.md`, row Y

## Problem

R5 needs `rumi-step` to read 90% of a corpus, and X's premise check found that most real parts carry an entity class the
reader refuses: 22 of 33 NIST MBE PMI files (8 of 11 parts) have a `TOROIDAL_SURFACE` or a `RATIONAL_B_SPLINE_*`, both
`Error::Unsupported` today. The user answered `coverage` on \[#1363\]: extend the reader by these two classes before the
corpus row runs. This plan reads fillet tori, convex and concave, and rational B-spline curves and surfaces. Each is
proven on a scripted fixture against OCCT, and nothing else is added.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A filleted solid reads: convex and concave fillet tori (faces closed in `u` only) become `rumi-brep` faces on exact rational torus patches | Given `fixtures/step/boss.step` (a 20 × 20 × 5 mm plate fused with a boss R 5 mm, 10 mm high, its base and top rims filleted at 1 mm: 10 faces, two `TOROIDAL_SURFACE`s, the concave (6, 1) and the convex (4, 1), 19 edges in OCCT), when `rumi_step::read(.., IMPORT_BOOLEAN, BrepChecks)` runs, then the solid passes `validate()`, the summary's face and edge counts equal `boss.oracle.json`'s (no free curves), its box meets both tiers of the Cooke test (within `ORACLE_BBOX_TESS` of the tessellation box, inside the loose box by `ORACLE_BBOX`), and area, volume and centroid are within `MASS_OCCT_BSPLINE_REL` of `boss.mass.json`, and the volume of the closed form; the test prints rumi, OCCT and the closed form side by side | `reference` OCCT through `rumi_mesh_gmsh::step_import` (`boss.oracle.json`, `boss.mass.json`, ADR-0004); `closed-form` Pappus: V = 2000 + 760π/3 − π² mm³ (OCCT 2786.0005345083173, closed form 2786.000534508325, measured at planning). The torus patch's own exactness rests on `torus_patch_points_lie_on_the_torus` (the solid's tier is set by its planar faces: Constraints) | `crates/rumi-step/tests/coverage.rs::boss_matches_the_oracle` |
| O2 | A torus face the reader cannot map is refused with a typed error, never read wrong | Given a whole torus solid (one face closed in `u` and in `v`, as Gmsh's `occ.addTorus(0, 0, 0, 10, 2)` writes it, inlined as test text with its source named), when `rumi_step::read` runs, then it returns `Error::Unsupported { entity: "TOROIDAL_SURFACE", id }` with the surface's instance id | `spec` E3-06 as amended (the coverage table's torus row names the refused forms) | `crates/rumi-step/tests/coverage.rs::whole_torus_is_unsupported` |
| O3 | A solid with a rational B-spline face and a rational B-spline edge reads | Given `fixtures/step/rational.step` (a 10 mm box cut by a biquadratic patch with weights, lower half kept: 5 planes and one `RATIONAL_B_SPLINE_SURFACE`, its `y = 0` rim a `RATIONAL_B_SPLINE_CURVE`, 6 faces, 12 edges, one product), when `rumi_step::read` runs, then the solid passes `validate()`, the counts and both box tiers match `rational.oracle.json`, and area, volume and centroid are within `MASS_OCCT_BSPLINE_REL` of `rational.mass.json`; the test prints rumi and OCCT side by side | `reference` OCCT through `step_import` (`rational.oracle.json`, `rational.mass.json`, ADR-0004) | `crates/rumi-step/tests/coverage.rs::rational_matches_the_oracle` |

## Non-goals

- Ellipses, surfaces of revolution and extrusion, offsets, `BREP_WITH_VOIDS`: stay `Unsupported` (spec E3-06, Out of scope; row Y names only the two classes X measured).
- A whole torus (a face closed in `v` too): refused (O2), not read. Next plan if the corpus counts them.
- Reading the 33 NIST files: X's re-plan's first ground-truth step (row Y, review finding 5).
- Meshing a torus or rational face (`rumi-mesh-surf`, `rumi-mesh-tet`): "Volume mesher"'s and the surface mesher's (row Y, finding 4).
- Exact circle pcurves on planar faces, which would put a filleted solid in `MASS_OCCT_REL`'s class: ADR-0029's "revisit if `rumi-step` fits pcurves more tightly"; not this row (Constraints).
- Onshape `.props.json` for the two fixtures: `gap` has none; a later row asks the user for the parts if OCCT needs a tie-breaker (row Y, finding 3).
- Reading the rational pcurves the file carries: `rumi-step` computes every pcurve by inversion and fit (spec E3-06, "Pcurves"), so the file's 2D rational curves are never read.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#955] | related | the closed-in-u seam's second hint: the B-spline closed-in-`u` path, which a torus face never reaches (row Y, review finding 6); stays in Deferred |
| [#932] | related | a seamless full-turn bound of several arcs: the fixture's tori have seams; stays in Deferred |
| [#1353] | related | `read_healed`'s pre-pass and CIRCLE arcs: healing, not coverage; stays in Deferred |
| [#884], [#882], [#875] | related | the occurrence clone, the per-solid length unit, nested assemblies: X's scoreboard decides them; stay in Deferred |
| [#885] | related | one surface per `SURFACE` instance: a sharing change, not coverage |
| [#886] | related | evaluation errors read as inversion errors: the torus path keeps `topology.rs`'s existing `nurbs` mapping |
| [#1060] | related | `fixtures.rs` computes mass twice: this plan adds `coverage.rs` and leaves `fixtures.rs` alone |

## Constraints and assumptions

- Ground truth (planning, 2026-10-29, `d4c0935`). `geometry.rs`: `Geometry::quadric` maps `PLANE`, `CYLINDRICAL_SURFACE`,
  `CONICAL_SURFACE`, `SPHERICAL_SURFACE` to `Shape`, anything else `Unsupported`; `Quadric::coords`, `v_scale` and `patch`
  are the three places a shape is parameterised. `bspline_curve` and `bspline_surface` go through `bspline_params`, which
  refuses a part named `RATIONAL_B_SPLINE_*` and then reads the instance by `get` (`:41`), which takes a simple instance
  only. A complex instance (`(BOUNDED_CURVE() B_SPLINE_CURVE(..) B_SPLINE_CURVE_WITH_KNOTS(..) .. RATIONAL_B_SPLINE_CURVE((w..)) ..)`)
  spreads its parameters over the `B_SPLINE_*` part (degree, points, form, closed, self-intersect) and the
  `*_WITH_KNOTS` part (multiplicities, knots, spec), with no name, so reading it needs a by-name part accessor.
- `topology.rs`: a non-plane quadric face goes `synthesise_seam` (cylinder and cone only) → `periodic_surface` (seam angle
  `u0` from the seam end farther from the axis, `v` range from the edge samples' `coords`, sphere clamp) →
  `periodic_trims` (`classify`: `Horizontal` at one `v` within the import tolerance scaled by `v_scale`, `Vertical` at
  one `u`, else fitted), whose `LoopNotClosed` gap destructures `Cylinder | Cone | Sphere` (`unreachable!` otherwise).
  A fillet torus face has a seam in `u` (a tube arc at one angle) and two rim circles at fixed tube angles, so it fits
  `Horizontal` and `Vertical` once `coords` returns the tube angle and `v_scale` the minor radius.
- The tube angle has a cut, and a fixed one refuses concave fillets (critic finding 1). A concave fillet (the boss's base,
  `TOROIDAL_SURFACE(.., 6., 1.)`, axis −Z) has a rim at lateral = major − minor in the tube's plane: `atan2(0, −1)`, ±π by
  rounding. So the cut is chosen per face, as `u0` is: from the seam's tube arc (its midpoint's tube angle `vm`), the
  face's `v` lies in `(vm − π, vm + π]`. `Quadric` carries that cut once `face()` has found the seam, and `coords`
  unwraps into it, so `periodic_surface` and `classify` see one `v`. A face whose samples span 2π (closed in `v`) is
  refused.
- Gmsh's whole torus (`addTorus`) is one face whose loop is two `SEAM_CURVE`s, each used twice: the equator circle (r 12)
  and a tube circle (r 2) (critic finding 2). So `periodic_surface` finds a seam and its one-closed-edge check never runs:
  O2 is refused only by the new closed-in-`v` check.
- Planar faces' pcurves are always fitted (`plane_trims` → `pcurve::fit`, `topology.rs:1444`), so a solid with a plane
  bounded by a circle is in ADR-0029's "fitted pcurve" class and is compared at `MASS_OCCT_BSPLINE_REL` (1e-2), as
  `triplet` is. The boss's caps and plate are such planes, so the row's exit text, "`MASS_OCCT_REL` (torus)", cannot hold
  for it whatever the torus does. At 1e-2 the solid's mass is a gross-error check; the torus patch is held exactly by
  `torus_patch`'s own test (points on the implicit form and at closed-form `(u, v)`). `rumi_brep::mass` has no per-face
  area (`mass.rs:833`), so no face-level check exists to hold it tighter. The PR asks the user to accept the exit text's
  change (Change log).
- Fixtures checked at planning with the pinned venv (`tools/oracle-gmsh/.venv`, Gmsh 4.15.2, OCCT 7.8.1):
  - `boss`: `occ.addBox(-10,-10,0, 20,20,5)` fused with `occ.addCylinder(0,0,5, 0,0,10, 5)`, then `occ.fillet` of the fused
    volume on its two circles at z = 5 and z = 15 (the `Circle` curves whose centre of mass is at those heights) at 1.0.
    One `PRODUCT`, two `TOROIDAL_SURFACE`s (`6., 1.` concave, `4., 1.` convex); OCCT reads 10 faces, 19 edges, volume
    2786.0005345083173.
  - `rational`: a 3×3 biquadratic net on the 10 mm square at z = 10, the points at (5, 0) and (5, 5) lifted to z = 13,
    weights `[1,2,1, 1,2,1, 1,1,1]` (rows in `y`), `occ.addBSplineSurface(.., degreeU=2, degreeV=2, weights=..)`, then
    `occ.remove` of the nine net points (critic finding 3: kept, they become a second product with a
    `GEOMETRIC_CURVE_SET`), then `occ.fragment` of `occ.addBox(0,0,0, 10,10,15)` by the patch, keeping the lower volume.
    One `PRODUCT`, no `GEOMETRIC_CURVE_SET`, one `RATIONAL_B_SPLINE_SURFACE`, two `RATIONAL_B_SPLINE_CURVE` complex
    instances (the `y = 0` rim and its pcurve), 5 `PLANE`s; OCCT reads 6 faces, 12 edges, volume 1086.4861382547203.
    Two runs are identical apart from `FILE_NAME`. `addBSplineSurface` alone writes an `OPEN_SHELL`, and an extrusion
    writes `SURFACE_OF_LINEAR_EXTRUSION` sides, both refused.
- `rational_bspline_is_unsupported` (`geometry.rs:880`) feeds an empty control net `((),())` with a 2×2 weight net. Once
  rational instances read, the weight-shape check (before `Surface::new`) makes it `BadParameter`, so its expected value
  and its `// oracle:` comment (`:878`) change (ADR-0011: an ADR and the user's `tests-changed-approved` label on the
  PR). Its name stays: a rename is a removed test to `check-immutable.sh`. `toroidal_surface_is_unsupported` (`:737`)
  calls `face_plane`, which still refuses every non-plane, so it stands.
- New fixtures get a new test file (`crates/rumi-step/tests/coverage.rs`), not new stems in `fixtures.rs`'s `STEMS`:
  adding to an existing test's inputs is an edit ADR-0011 guards, as `gap` showed (`tests/gap.rs`,
  `rumi-mesh-gmsh/tests/step_import.rs`'s `gap_recorded_summary_and_mass_reproduce`).
- Assumption: `rumi_brep::mass::properties` evaluates any `rumi-nurbs` rational surface (the analytic patches are rational
  today), so no mass change is needed. If that is false, it becomes a CR.

## Decisions

- ADRs relied on: ADR-0002 (clean room: ISO 10303-42 and Piegl and Tiller only), ADR-0004 (OCCT through `step_import`
  as the reference), ADR-0007 (no new topological decision: `classify` and the tube cut are sampled coordinate tests, as
  today), ADR-0011, ADR-0012, ADR-0028 (own Part 21 reader), ADR-0029 (the B-spline mass tier).
- ADR written: ADR-0033 covers rational B-splines, which now read, so `rational_bspline_is_unsupported` expects
  `BadParameter` (ADR-0011's ADR for the one changed expected value). It is written `proposed` and accepted when the user
  applies `tests-changed-approved` on the PR.
- Core changes, approved with this plan: the E3-06 spec amendment (`agent_docs/specs/E3-06-step-reader.md`, approved by
  the user on its issue, ADR-0012); `agent_docs/adr/0033-*.md`; `rumi-nurbs`'s public API gains `torus_patch` (additive,
  nothing phos-core uses changes); `Geometry::bspline_curve` and `bspline_surface` return rational curves and surfaces
  instead of `Unsupported` (`rumi-step`'s public API; nothing outside rumi calls them).

## Milestones

### M1: The filleted boss reads ✅ done 2026-10-30 GitHub: `P1366 M1: The torus`

Demo: `cargo test -p rumi-step --test coverage -- --nocapture boss whole_torus` prints the boss's rumi, OCCT and
closed-form area, volume and centroid side by side, and the whole torus's `Unsupported` error. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1367] | O1 and O2 acceptance tests, skipped: `coverage.rs` reads `boss.step` (validate, counts, the Cooke test's two box tiers, OCCT mass at `MASS_OCCT_BSPLINE_REL` and the Pappus volume, printed side by side) and a whole torus from inline Part 21 text (Gmsh 4.15.2 `occ.addTorus(0, 0, 0, 10, 2)`, `FILE_NAME` pinned, the source in a comment), expecting `Unsupported` on the `TOROIDAL_SURFACE` id | forced (`workflow.md`, TDD: the first item writes them skipped); a new file because ADR-0011 guards `fixtures.rs`'s `STEMS` (Constraints) | `crates/rumi-step/tests/coverage.rs` | `boss_matches_the_oracle`, `whole_torus_is_unsupported` |  |
| [#1368] | [SPEC] E3-06 amendment. The coverage table gets a `TOROIDAL_SURFACE` row: `u` about the axis, `v` the tube angle as ISO 10303-42 parameterises it, cut per face opposite its seam's tube angle. A face closed in `v`, or a major radius ≤ the minor, is `Unsupported` naming the surface. It also gets a row for the `RATIONAL_B_SPLINE_CURVE` and `RATIONAL_B_SPLINE_SURFACE` complex instances: a weight per control point, and a weight list whose shape differs from the control net, or a weight ≤ 0, is `BadParameter`. The "everything else" row and Out of scope lose the two classes, and the Test plan names O1–O3. The user approves it on its issue | forced (`CLAUDE.md`, `[SPEC]` backlog item; ADR-0012; row Y) | `agent_docs/specs/E3-06-step-reader.md` | review: the user's approval on the issue |  |
| [#1369] | Fixture `boss`: `fixtures/step/boss.py` in `sphere.py`'s form (Gmsh `occ`, the product renamed `boss`, `FILE_NAME` pinned), the recipe in Constraints; `boss.step`; `boss.oracle.json` and `boss.mass.json` from `step_import` as `gap`'s were; `fixtures/README.md` rows (no count, as [#1281]'s answer asks); a re-run test in `step_import.rs` as `gap`'s; `11-quirks.md`: a concave fillet's rim lies on the tube angle ±π. Stop: the STEP has one `PRODUCT` and two `TOROIDAL_SURFACE`s | `sphere.py`'s script because it regenerates byte for byte and needs no new tool; considered a hand-written Part 21 file, which records no source OCCT agrees with; one item, not script and records apart, because the records are `step_import`'s output on the script's file and are wrong without it. `python3 boss.py` writes `boss.step` | `fixtures/step/boss.py`, `boss.step`, `boss.oracle.json`, `boss.mass.json`, `fixtures/README.md`, `agent_docs/knowledge/11-quirks.md` | `crates/rumi-mesh-gmsh/tests/step_import.rs::boss_recorded_summary_and_mass_reproduce` |  |
| [#1370] | `rumi_nurbs::torus_patch(frame, major, minor, angle, tube)`: `sphere_patch`'s net with the meridian arc moved out by `major` along the radial direction (`rho = major + minor·q[0]`), one private helper for both (`u` about `z_axis`, `v` the tube angle from the xy plane, sweep in `(0, 2π]` each); `major ≤ minor` or a non-positive radius is `Error`; README line | the sphere's A8.1 net moved out because a translated rational arc stays exact and the sphere's test already covers the helper; considered a degree-(2, 2) revolution of a general profile (A8.1 in full), which nothing else needs yet | `crates/rumi-nurbs/src/analytic.rs`, `crates/rumi-nurbs/src/lib.rs` (re-export), `crates/rumi-nurbs/README.md` | `torus_patch_points_lie_on_the_torus` (oracle: closed-form `(sqrt(x² + y²) − R)² + z² = r²` on a grid of `(u, v)`, including a tube range across ±π, and the point at each knot equals `((R + r cos v) cos u, (R + r cos v) sin u, r sin v)`) |  |
| [#1371] | `Shape::Torus(major, minor)` in `Geometry::quadric` (`TOROIDAL_SURFACE`: placement, major, minor); `Quadric` carries a tube cut (default π); `coords` gives `[angle, tube angle unwrapped into (cut − 2π, cut]]`, `v_scale` the minor radius, `patch` calls `torus_patch` | forced (row Y: "a `Shape::Torus` arm of the quadric path", the three places Constraints names); the cut in `Quadric` because `periodic_surface` and `classify` both read `coords` (Constraints); considered unwrapping in each caller, two copies of one rule | `crates/rumi-step/src/geometry.rs` | `toroidal_surface_reads_as_a_torus_quadric` (oracle: spec ISO 10303-42 `toroidal_surface` on a hand-written instance: coords of a point built at known `(u, v)` round-trip with the cut at π and at 0, and the patch evaluates there) | [#1368], [#1370] |
| [#1372] | Torus faces through the periodic path: `face()` sets the quadric's tube cut opposite the seam's tube-arc midpoint before `periodic_surface`; `periodic_surface` refuses a face whose `v` samples span 2π (closed in `v`) as `Unsupported` naming the surface; `periodic_trims`' `LoopNotClosed` gap uses the torus's radius at the rim (`major + minor cos v`) instead of `unreachable!` | the per-face cut because a concave fillet's rim sits on a fixed cut (Constraints); exact `Horizontal` and `Vertical` segments, as a cylinder's, because they are what ADR-0029's revisit (exact pcurves) builds on; considered routing torus bounds through the fitted `closed_seam_trims` (critic finding 11), smaller, which drops the gap edit but fits pcurves the patch's knots give exactly | `crates/rumi-step/src/topology.rs` | `concave_fillet_face_reads_across_the_tube_cut`, `torus_face_closed_in_v_is_unsupported` (oracle: spec E3-06 as amended; hand-written faces with `boss.step`'s concave torus numbers) | [#1371] |
| [#1396] | From CR [#1389] (accepted, the user on [#1392]; supersedes [#1387], whose per-face sense rule was shown wrong): a shell-wide edge-use repair pass before a shell's faces are built reverses a loop only when the shell has at least two edges used the same way twice, the loop holds all of them, reversing it leaves none, and it is the only such loop (CR [#1397]); anything else stays a typed error; `StepSolid` reports the reversed `FACE_BOUND`s; `11-quirks.md`: OCCT's concave fillet loop | shell-wide because the fault is in OCCT's file (loop #170 of face #168), not in any per-face flag rule, and no rule from the flags separates #168 from `triplet`'s correct `.F.` cylinders; considered a rule keyed on `Shape::Torus` and `!same_sense` (declined on [#1387]: it fits one file) and refusing the shell and refixturing (CR [#1389]'s option 2; the user's `accept` took option 1) | `crates/rumi-step/src/topology.rs`, `agent_docs/knowledge/11-quirks.md`, `crates/rumi-step/src/summary.rs` (CR [#1397]: the test `StepSolid` literal) | `boss_shell_repair_reverses_the_concave_fillet_loop`, `edge_use_repair_leaves_an_ambiguous_shell_refused` (oracle: spec ISO 10303-42 / E3-06, each edge of a closed shell used once in each direction; CR [#1389]'s count from the file) | [#1372] |
| [#1388] | Split from [#1384] (CR [#1383]): a torus face's `Run::Vertical` pcurves lie on their edges (today 1.1e-2 mm off: the patch's `v` is a rational quadratic, not uniform in angle), keeping the seam's `u` and its 2π wrap; `boss.step` builds and passes `BrepChecks` | in `periodic_trims`, so the patch and `rumi-nurbs` stay as they are; considered the fitted `Run::Other` route, which loses the seam's 2π wrap (tried on [#1384]), and a reparametrised `torus_patch`, which would be a CR on `rumi-nurbs` | `crates/rumi-step/src/topology.rs` | `boss_reads_and_validates` (oracle: spec E3-06, a pcurve lies on its edge within the import tolerance; OCCT's 10 faces, 19 edges in `boss.oracle.json`) | [#1396] |
| [#1373] | Unskip O1 and O2; `rumi-step` README: the torus line, and `StepSolid`'s `reversed_loops` (CR [#1398]) | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-step/tests/coverage.rs`, `crates/rumi-step/README.md` | `boss_matches_the_oracle`, `whole_torus_is_unsupported` | all above |
| [#1406] | From CR [#1399] (review M1 round 1): a `TOROIDAL_SURFACE` with major ≤ minor is `Unsupported` naming the surface, checked in `quadric`'s torus arm before `Shape::Torus` | forced (spec E3-06's torus row, [#1368]) | `crates/rumi-step/src/geometry.rs` | `toroidal_surface_with_major_not_above_minor_is_unsupported` (oracle: spec E3-06 as amended) |  |
| [#1407] | From CR [#1400] (review M1 round 1): a torus `Run::Vertical` pcurve through `pcurve::fit_from(.., Some(from))`, deleting `along` and `FIT_STEPS` | `fit_from` keeps the seam's 2π wrap with no new code, as the reviewer's scratch run showed (all tests green, mass unchanged); considered keeping [#1388]'s 64-step polyline, about 30 lines more | `crates/rumi-step/src/topology.rs` | the existing `boss_reads_and_validates`, `boss_matches_the_oracle` (oracle: spec E3-06; OCCT's mass) |  |
| [#1408] | From CR [#1402] (review M1 round 1): `rumi-step` README's Covered line names fillet tori | forced (the README contradicts itself) | `crates/rumi-step/README.md` | review: the site build in the gate |  |
| [#1403] | Review M1 round 1, backlog pulled in: `11-quirks.md` appends a line correcting [#1369]'s quirk, the concave fillet's plate edge at tube angle +π/2 | append-only file, so a correcting line; considered editing the line, which the append-only rule forbids | `agent_docs/knowledge/11-quirks.md` | review: the site build (oracle: `coords` of (6, 0, 5), atan2(1, 0) = π/2) |  |
| [#1405] | Review M1 round 1, backlog pulled in: a test that `read` fills `StepSolid::reversed_loops` with `[169]` on `boss.step` | a unit test beside the repair's own because it reads the shipped path end to end; considered asserting in `coverage.rs`, an acceptance file | `crates/rumi-step/src/topology.rs` (tests) | `read_reports_the_boss_reversed_loop` (oracle: CR [#1389]'s count from the file) |  |
| [#1410] | From CR [#1401] (review M1 round 1; accepted, the user on [#1409]): spec E3-06's `StepSolid` line gains `reversed_loops`, and its Topology section states the shell-wide edge-use repair rule ([#1396], CR [#1397]) | forced (the approved spec no longer matches the shipped API; Core, so the user's `accept`) | `agent_docs/specs/E3-06-step-reader.md` | review: the site build in the gate (oracle: the shipped rule in `topology.rs`, [#1396]) |  |

### M2: The rational patch reads ✅ done 2026-10-30 GitHub: `P1366 M2: Rational B-splines`

Demo: `cargo test -p rumi-step --test coverage -- --nocapture rational` prints the rational solid's rumi and OCCT
area, volume and centroid side by side. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1374] | O3 acceptance test, skipped: `coverage.rs` reads `rational.step` (validate, counts, both box tiers, OCCT mass at `MASS_OCCT_BSPLINE_REL`, printed side by side) | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-step/tests/coverage.rs` | `rational_matches_the_oracle` | [#1373] |
| [#1375] | ADR-0033: rational B-spline complex instances read; `rational_bspline_is_unsupported` keeps its name and input and expects `BadParameter` from the weight-shape check (its 2×2 weights against an empty net); written `proposed`, accepted when the user applies `tests-changed-approved` to the PR; `dev_docs/adr/` symlink and `zensical.toml` nav line | forced (ADR-0011: an existing expected value changes only with an ADR and the user's label) | `agent_docs/adr/0033-rational-bsplines-read.md`, `dev_docs/adr/0033-rational-bsplines-read.md` (symlink), `zensical.toml` | review: the site build (`zensical build --strict`) in the full gate | [#1373] |
| [#1376] | Fixture `rational`: `fixtures/step/rational.py` in `boss.py`'s form, the recipe in Constraints (the net's points removed); `rational.step`, `.oracle.json`, `.mass.json`; `fixtures/README.md` rows; a re-run test in `step_import.rs`; `11-quirks.md`: `addBSplineSurface` alone writes an `OPEN_SHELL`, and the net's points left in become a second product with a `GEOMETRIC_CURVE_SET`. Stop: the STEP has one `PRODUCT`, no `GEOMETRIC_CURVE_SET`, a `RATIONAL_B_SPLINE_SURFACE` and a `RATIONAL_B_SPLINE_CURVE` | as `boss` (a scripted fixture); considered a NIST file as the fixture, which the row keeps for its kill row only | `fixtures/step/rational.py`, `rational.step`, `rational.oracle.json`, `rational.mass.json`, `fixtures/README.md`, `agent_docs/knowledge/11-quirks.md` | `crates/rumi-mesh-gmsh/tests/step_import.rs::rational_recorded_summary_and_mass_reproduce` | [#1373] |
| [#1377] | Rational complex instances: a `part(id, name)` accessor beside `get` that finds a named part in a simple or complex instance (a complex part has no name parameter, so the offsets shift by one); `bspline_curve` and `bspline_surface` read the `B_SPLINE_*` part's degree and points, the `*_WITH_KNOTS` part's multiplicities and knots, and the `RATIONAL_*` part's weights, which they pass to `Curve3D::new` and `Surface::new`; simple instances as today; a weight list whose shape differs from the control net, or a weight ≤ 0, is `BadParameter`, checked before the constructor; `rational_bspline_is_unsupported` expects `BadParameter` and its oracle comment cites ADR-0033 | a by-name part accessor (critic finding 13) because the curve and surface then read their parts with no separate complex-instance reader; considered a flag on `bspline_params`, which cannot reach a complex instance's split parameters (Constraints) | `crates/rumi-step/src/geometry.rs` | `rational_quarter_circle_reads` (oracle: closed-form a degree-2 arc with weights (1, √2/2, 1) and points (1,0), (1,1), (0,1): its midpoint is (√2/2, √2/2)), `rational_surface_reads_its_weights` (oracle: closed-form a quarter-cylinder patch as a complex instance: points at r = 1), `rational_bspline_is_unsupported` changed | [#1375], [#1368]; the PR carries `tests-changed-approved` |
| [#1429] | Spec E3-06 (CR [#1424]): the `B_SPLINE_CURVE_WITH_KNOTS` and `B_SPLINE_SURFACE_WITH_KNOTS` rows say non-rational as a simple instance, a rational complex instance reads by the `RATIONAL_B_SPLINE_*` row | the CR's wording, one qualifier per row, because the `RATIONAL_B_SPLINE_*` row already states the reading; considered merging the rows, which rewrites approved text beyond the contradiction | `agent_docs/specs/E3-06-step-reader.md` | review: `grep -n "non-rational"` shows both rows qualified; the site build in the full gate | none |
| [#1378] | Unskip O3; `rumi-step` README: the rational lines (CR [#1423]: lines 7, 45 and 54 still call them unsupported) | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-step/tests/coverage.rs`, `crates/rumi-step/README.md` | `rational_matches_the_oracle` | all above |
| [#1436] | From CR [#1430] (review M2 round 1): `fixtures/README.md`'s `<stem>.props.json` row excepts `gap`, `boss` and `rational`, which have no Onshape part | the reviewer's wording, because it names the files as they are | `fixtures/README.md` | review: `ls fixtures/step/*.props.json` matches the row; the site build in the gate | none |
| [#1437] | From CR [#1431] (review M2 round 1): `optional_part(id, name)` returns the part's params with no `skip`; the curve and surface read the weights from `r.first()` | the reviewer's sketch, because it removes the 7/8 offsets that break `Fields`' contract and adds nothing; considered `skip` 5 and `get(6)`, which keeps the offsets | `crates/rumi-step/src/geometry.rs` | refactor under `rational_quarter_circle_reads`, `rational_surface_reads_its_weights`, `rational_bspline_is_unsupported`, `rational_matches_the_oracle` | none |
| [#1432] | Review M2 round 1, backlog pulled in: tests for a weight ≤ 0 and a curve weight-count mismatch, each matching `BadParameter`'s detail | tests in `geometry.rs`'s test module beside the rational tests; considered `coverage.rs`, which reads fixtures only | `crates/rumi-step/src/geometry.rs` | `rational_weight_not_positive_is_bad_parameter`, `rational_weight_count_mismatch_is_bad_parameter` | [#1437] |
| [#1433] | Review M2 round 1, backlog pulled in: a complex instance lacking the asked part is `BadParameter` naming the part, not `Dangling`; an absent id stays `Dangling` | `part()` tells the two cases apart, because it already has the instance; considered a new error variant, which changes `rumi-core`'s error type (Core) | `crates/rumi-step/src/geometry.rs` | `complex_instance_missing_a_part_is_bad_parameter` | [#1432] |
| [#1434] | Review M2 round 1, backlog pulled in: `rumi-step` README's Test section names `tests/coverage.rs` (O1–O3) | the reviewer's sentence | `crates/rumi-step/README.md` | review: the site build in the gate | none |
| [#1438] | Review M2 round 2, backlog pulled in (findings 1 and 3): a wrong-kind instance in `geometry.rs` (`get`, `part()`'s simple arm) is `Unsupported` naming its first part, as spec E3-06's error table and `topology.rs::entity` say; an absent id stays `Dangling`; `part()`'s leftover `dangling` binding goes | `topology.rs::entity`'s form, because the spec names it; considered `BadParameter`, which the spec keeps for a parameter outside its domain | `crates/rumi-step/src/geometry.rs` | `wrong_kind_instance_is_unsupported` | none |
| [#1439] | Review M2 round 2, backlog pulled in (finding 2): `complex_instance_missing_a_part_is_bad_parameter`'s `oracle:` line names #1433's Behaviour, not a spec rule E3-06 lacks | the reviewer's line | `crates/rumi-step/src/geometry.rs` (comment) | review: the line names #1433 | none |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The user's `tests-changed-approved` label is not on the PR when the rational-reader item lands | `scripts/check-immutable.sh` fails the gate on that item ("no PR counts as no label"); M2 stalls | the orchestrator asks the user for the label when M2 starts (one escalation, linking ADR-0033), and runs the rational-reader item only once the label is on; waves are serial (`Parallel waves: off`), so ADR-0033 lands first |
| The spec amendment waits on the user | every M1 implementing item after it waits | the acceptance tests, the boss fixture and `torus_patch` do not need it and run first |
| The boss's torus faces do not read after one CR on the quadric path's `v` range | O1 fails | kill row Y / R5: take a NIST file as the fixture, leave the class `Unsupported`, or continue |
| A fixture's area or volume misses OCCT beyond `MASS_OCCT_BSPLINE_REL` after one CR on the patch or the weights | O1 or O3 fails | kill row Y / R5, as written there; the closed form decides which side is wrong for the boss |
| A Gmsh pin change alters a fixture | the recorded oracle and the STEP drift | each fixture's re-run test in `step_import.rs` shows it as a diff, as `gap`'s does |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-29 headless: planned from row Y as written, the user's `coverage` on [#1363] (row: Choose, add or reorder rows).
- 2026-10-29 headless: the filleted solid is compared at `MASS_OCCT_BSPLINE_REL`, not the row's `MASS_OCCT_REL`. Its
  planar faces are bounded by circles whose pcurves `rumi-step` fits, ADR-0029's class (accepted, the user's on
  [#1019]). The torus patch is held by `torus_patch`'s closed-form test, and O1 adds the Pappus volume. The PR's Review
  guide asks the user to accept the row's exit text accordingly (row: Choose, add or reorder rows).
- 2026-10-29 headless: the torus fixture is a boss on a plate with both rims filleted (a convex and a concave torus), not a
  filleted cylinder: the critic's probe showed a concave fillet's rim on a fixed tube cut, so the cut is per face and
  the fixture carries both forms (critic finding 1; row: Choose, add or reorder rows).
- 2026-10-29 headless: the rational fixture is a box fragmented by a weighted patch with the net's points removed, not
  `addBSplineSurface` alone (an `OPEN_SHELL`, no solid), checked at planning (critic finding 3; row: Choose, add or
  reorder rows).
- 2026-10-29 headless, critique applied: findings 1, 2, 3, 4, 5, 6, 7 (Files listed; split rejected: the records are the
  script's output), 8, 13. Rejected: 11 (the fitted route drops the exact segments ADR-0029's revisit needs; kept as the
  considered alternative). 9, 10, 12, 14, 15 needed no change (row: Choose, add or reorder rows).
- 2026-10-29 #1380 (user): approve
- 2026-10-29 headless: CR [#1383] accepted, work item [#1384] added to M1 before [#1373] (unskipped, `boss_matches_the_oracle` fails `BrepChecks`' trim-sense check inside the reader) (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: [#1384] split into [#1387] (the `.F.` torus face's loop sense) and [#1388] (torus tube-direction pcurves off their edges), two defects behind one check; [#1373] after both (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 [#1392] (user): accept
- 2026-10-29 headless: CR [#1389] accepted through [#1392]'s answer, work item [#1396] (the shell-wide edge-use repair pass) added to M1 before [#1388]; [#1387] closed as wrong, its premise shown wrong by [#1389], its scope carried by [#1396] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: CR [#1397] accepted: [#1396] takes `summary.rs` (the test module's `StepSolid` literal gains the new field) and the tightened repair rule (one doubled edge alone stays refused, so `loop_not_closed_is_reported` stands); no new item (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: [#1396] done; stale-doc CR [#1398] (README's `StepSolid` line lacks `reversed_loops`) accepted into [#1373], which already lists the README (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: review M1 round 1, 4 blocking: CRs [#1399], [#1400], [#1402] accepted as work items [#1406], [#1407], [#1408] in M1; CR [#1401] (spec E3-06 lacks `reversed_loops` and the edge-use repair rule) is Core, escalated to the user (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: backlog [#1403] into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-29 headless: backlog [#1405] into M1 (row: Split, CR triage, commit order, wave dispatch); backlog [#1404] stays a plain issue (needs a fixture).
- 2026-10-30 [#1409] (user): accept
- 2026-10-30 headless: CR [#1401] accepted through [#1409]'s answer, work item [#1410] (spec E3-06: `reversed_loops` and the edge-use repair rule) added to M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 headless: review M1 round 2: 0 blocking, nothing pulled in; CRs [#1399]–[#1402] fixed by [#1406], [#1407], [#1410], [#1408].
- 2026-10-30 headless: M1 accepted, every acceptance test's oracle is a machine oracle (`reference` OCCT, `spec` E3-06) and no `proposed` ADR was exercised (row: milestone acceptance within the plan).
- 2026-10-30 [#1415] (user): go
- 2026-10-30 headless: [#1377] done; stale-doc CR [#1423] (README calls rational B-splines unsupported) accepted into [#1378], which already lists the README; stale-doc CR [#1424] (spec E3-06's B-spline rows say non-rational) is Core, escalated to the user (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 [#1428] (user): accept
- 2026-10-30 headless: CR [#1424] accepted through [#1428]'s answer, work item [#1429] (spec E3-06's B-spline rows name the rational complex instances) added to M2 before [#1378] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 headless: review M2 round 1, 2 blocking: CRs [#1430], [#1431] accepted as work items [#1436], [#1437] in M2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-30 headless: backlog [#1432], [#1433], [#1434] into M2 (row: Split, CR triage, commit order, wave dispatch); backlog [#1435] (spec E3-06 wording, Core) stays a plain issue.
- 2026-10-30 headless: review M2 round 2, 0 blocking; CRs [#1423], [#1424], [#1430], [#1431] fixed. Backlog findings 1 and 3 into M2 as [#1438], finding 2 as [#1439] (row: Split, CR triage, commit order, wave dispatch); M2 stays unticked until a round pulls nothing in.
- 2026-10-30 headless: review M2 round 3: 0 blocking, nothing pulled in; [#1438], [#1439] done.
- 2026-10-30 headless: M2 accepted, every acceptance test's oracle is a machine oracle (`reference` OCCT, `spec` E3-06) (row: milestone acceptance within the plan).
- 2026-10-30 headless: plan end. `CLAUDE.md` commands re-verified: `scripts/setup.sh`, `scripts/check.sh` (full gate green, and `--fast` exists), `scripts/push.sh`, `tools/oracle-gmsh/README.md`, `tools/oracle-onshape/mass.py`, `docs/agent-guide.md` exist, and `rumi tools` lists the tools; roadmap row Y marked done.
- 2026-10-30 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#1019]: https://github.com/ELEOptics/rumi/issues/1019
[#1060]: https://github.com/ELEOptics/rumi/issues/1060
[#1281]: https://github.com/ELEOptics/rumi/issues/1281
[#1353]: https://github.com/ELEOptics/rumi/issues/1353
[#1363]: https://github.com/ELEOptics/rumi/issues/1363
[#1367]: https://github.com/ELEOptics/rumi/issues/1367
[#1368]: https://github.com/ELEOptics/rumi/issues/1368
[#1369]: https://github.com/ELEOptics/rumi/issues/1369
[#1370]: https://github.com/ELEOptics/rumi/issues/1370
[#1371]: https://github.com/ELEOptics/rumi/issues/1371
[#1372]: https://github.com/ELEOptics/rumi/issues/1372
[#1373]: https://github.com/ELEOptics/rumi/issues/1373
[#1374]: https://github.com/ELEOptics/rumi/issues/1374
[#1375]: https://github.com/ELEOptics/rumi/issues/1375
[#1376]: https://github.com/ELEOptics/rumi/issues/1376
[#1377]: https://github.com/ELEOptics/rumi/issues/1377
[#1378]: https://github.com/ELEOptics/rumi/issues/1378
[#1379]: https://github.com/ELEOptics/rumi/pull/1379
[#1380]: https://github.com/ELEOptics/rumi/issues/1380
[#1383]: https://github.com/ELEOptics/rumi/issues/1383
[#1384]: https://github.com/ELEOptics/rumi/issues/1384
[#1387]: https://github.com/ELEOptics/rumi/issues/1387
[#1388]: https://github.com/ELEOptics/rumi/issues/1388
[#1392]: https://github.com/ELEOptics/rumi/issues/1392
[#1389]: https://github.com/ELEOptics/rumi/issues/1389
[#1396]: https://github.com/ELEOptics/rumi/issues/1396
[#1397]: https://github.com/ELEOptics/rumi/issues/1397
[#1398]: https://github.com/ELEOptics/rumi/issues/1398
[#875]: https://github.com/ELEOptics/rumi/issues/875
[#882]: https://github.com/ELEOptics/rumi/issues/882
[#884]: https://github.com/ELEOptics/rumi/issues/884
[#885]: https://github.com/ELEOptics/rumi/issues/885
[#886]: https://github.com/ELEOptics/rumi/issues/886
[#932]: https://github.com/ELEOptics/rumi/issues/932
[#955]: https://github.com/ELEOptics/rumi/issues/955
[#1399]: https://github.com/ELEOptics/rumi/issues/1399
[#1400]: https://github.com/ELEOptics/rumi/issues/1400
[#1401]: https://github.com/ELEOptics/rumi/issues/1401
[#1402]: https://github.com/ELEOptics/rumi/issues/1402
[#1403]: https://github.com/ELEOptics/rumi/issues/1403
[#1404]: https://github.com/ELEOptics/rumi/issues/1404
[#1405]: https://github.com/ELEOptics/rumi/issues/1405
[#1406]: https://github.com/ELEOptics/rumi/issues/1406
[#1407]: https://github.com/ELEOptics/rumi/issues/1407
[#1408]: https://github.com/ELEOptics/rumi/issues/1408
[#1409]: https://github.com/ELEOptics/rumi/issues/1409
[#1410]: https://github.com/ELEOptics/rumi/issues/1410
[#1415]: https://github.com/ELEOptics/rumi/issues/1415
[#1423]: https://github.com/ELEOptics/rumi/issues/1423
[#1424]: https://github.com/ELEOptics/rumi/issues/1424
[#1428]: https://github.com/ELEOptics/rumi/issues/1428
[#1429]: https://github.com/ELEOptics/rumi/issues/1429
[#1430]: https://github.com/ELEOptics/rumi/issues/1430
[#1431]: https://github.com/ELEOptics/rumi/issues/1431
[#1432]: https://github.com/ELEOptics/rumi/issues/1432
[#1433]: https://github.com/ELEOptics/rumi/issues/1433
[#1434]: https://github.com/ELEOptics/rumi/issues/1434
[#1435]: https://github.com/ELEOptics/rumi/issues/1435
[#1436]: https://github.com/ELEOptics/rumi/issues/1436
[#1437]: https://github.com/ELEOptics/rumi/issues/1437
[#1438]: https://github.com/ELEOptics/rumi/issues/1438
[#1439]: https://github.com/ELEOptics/rumi/issues/1439
