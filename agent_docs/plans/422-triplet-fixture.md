# Plan [#422]: Triplet fixture

Status: done 2026-10-11
Branch: `plan/422-triplet-fixture` PR: [#434] Depends on: plan [#381] Roadmap: `agent_docs/roadmap.md`, row I

## Problem

"Lens assembly run" needs a lens assembly that meshes and bonds on the Gmsh path, and the Onshape export
(`fixtures/step/Cooke Triplet Barrel Demo.step`, E1-07) does neither: Lens 2's rim fails `PLC Error`, Lens 1 and
Lens 3 overlap the barrel, and no lens shares a face with it (`agent_docs/knowledge/12-cad-healing.md`, Defect
table). H's ADR-0022 picked a scripted triplet now and healing as a later row. This plan builds that fixture,
shows it meshes as one conformal, valid mesh with each optical face at its closed-form area, and closes the one
gate gap plan [#336] left that fails open on a form the tree has ([#349]).

## Ground truth (2026-10-11, headless)

| Fact | Evidence |
| -- | -- |
| A fixture STEP is scripted with Gmsh `occ`, solids named by rewriting each `PRODUCT` name after `gmsh.write`, `FILE_NAME` pinned so it regenerates byte for byte | `fixtures/step/two_slab.py`, `sphere.py`; `fixtures/README.md` |
| `mesh_step` fragments every volume, so coplanar touching faces become one interior surface (the `two_slab` case); a STEP solid's last `/` name component is its region | `crates/rumi-mesh-gmsh/README.md`; `agent_docs/oracles/gmsh.md` protocol v4 |
| `open_mesh` (which `mesh_step` calls) runs every `rumi-validate` check and refuses a failing mesh as `Error::InvalidMesh`; conformity includes "no two nodes coincide" | `crates/rumi-mesh-gmsh/src/lib.rs:218`; `crates/rumi-validate/src/lib.rs:24` |
| A face map `<stem>.faces.json` names a face by a point within `PROBE` (1e-3 mm) of it, off the OCC sphere seam (y = 0, x > 0) | `fixtures/step/sphere.faces.json`; `crates/rumi-core/src/tolerance.rs:26` |
| Optical faces are tagged `opt:<surface_id>`, `surface_id` matching phos-core's | `CONVENTIONS.md:55` |
| Cooke solid bboxes, as exported (mm): Lens 1 r 12.43, z -0.091..4.279; Lens 2 r 6.526, z 8.202..11.507; Lens 3 r 9.81, z 14.789..18.037; Barrel r 12.033, z -1.914..17.390 | `12-cad-healing.md`, Defect table |
| `fragment` did not unify Lens 2's rim with the coincident bore (r 4.999, distance 1e-15); a 0.005 mm gap gave `overlapping facets` | `12-cad-healing.md`, Lens 2 rows |
| `rumi-core::tolerance` has distance tolerances only (`DistTol`: `COINCIDENT`, `PROBE`) | `crates/rumi-core/src/tolerance.rs` |
| `check-immutable.sh`'s `islit` protects plain literals and arrays or tuples of them; `vec![(0, Axis::Z, Length::new(0.5)), ...]` (`crates/rumi-structural/src/mount.rs:198`) is not one, so an edit to it exits 0 | `scripts/check-immutable.sh:61-77`; [#349] |
| The label check greps the whole `gh pr view --json labels` output, so a label whose description holds `"tests-changed-approved"` passes | `scripts/check-immutable.sh` last lines; [#324] |
| The script tests' `gh` stub prints `{"labels":[{"name":"tests-changed-approved"}]}` whatever its arguments | `scripts/tests/check-immutable.test.sh:35-40` |
| Test run dirs are named with `std::process::id()`, so every run adds a copy: `target/tmp` holds 147 MB in 1961 dirs today. Sites: `rumi-mesh-gmsh` `src/lib.rs` (17), `tests/validated_meshes.rs` (4), `tests/face_map_hardening.rs` (1), `rumi-thermal` `src/lib.rs` (14), `rumi-jobs` `src/lib.rs` (1), all in tests | `grep -rn 'process::id()' crates`; `du -sh target/tmp` |
| Script acceptance tests skip by exiting 77 with `skip: #<issue>: why`; `scripts/test-scripts.sh --include-ignored` runs them | `scripts/test-scripts.sh` header; plan [#336] M1 |

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The scripted triplet meshes as one conformal, valid mesh, each lens bonded to the barrel | Given `fixtures/step/triplet.step` and its `triplet.faces.json`; when `mesh_step` meshes it at 1 mm; then the regions are `barrel`, `lens1`, `lens2`, `lens3`, every `rumi-validate` check ran with no violation (conformity covers coincident nodes), and for each lens some triangle is a face of both a lens tet and a barrel tet | `fixture` `fixtures/step/triplet.py` (ADR-0022; R3's Oracle column) with its face-tag expectations; `property` `rumi-validate` checks (R4) | `crates/rumi-mesh-gmsh/tests/triplet.rs::triplet_meshes_bonded_and_valid` |
| O2 | Each optical face is named and meshed at its spherical cap's area | Given the same run; when the triangles of each `opt:1` ... `opt:6` are summed to A; then, with R the face's radius, a its aperture and s = R − √(R² − a²) its sag (all from `triplet.py`), and L the face's longest meshed edge: first L²/(8R) ≤ `FACET_SAG` (the precondition, naming the face), then 2πRs − B ≤ A ≤ 2πRs, where B = 2πRs·`FACET_SAG`/R (facets inside the sphere) + (π/6)·L²/√(1 − (a/R)²) (the aperture polygon's missing circular segments, ≈ πc²/6 for chord c, independent of a) | `closed-form` 2πRs (spherical cap area) from `triplet.py`'s radii and apertures (R3's Oracle column); B derived in the test's oracle comment (inscribed facets on a convex surface never exceed the cap, so the upper bound is exact) | `triplet.rs::triplet_optical_faces_have_their_cap_areas` |
| O3 | A test run adds no run directory that the previous run left | Given the tree; when the script test greps every `.rs` under `crates/`; then none names a path with `std::process::id()` | `spec` [#370] (536 dirs, 12–14 per-pid copies of each test root) | `scripts/tests/test-dirs-fixed.test.sh` |
| O4 | `check-immutable.sh` fails an edited wrapped expected value, and only a label named `tests-changed-approved` excuses a hit | Given a scratch repo whose test has `let want = vec![(0, Axis::Z, Length::new(0.5))];` above an unchanged `assert_eq!(got, want);`; when `0.5` becomes `0.6`, then the script exits 1 naming `<file>:<line> expected value`, and the same holds for `&[...]` and `Length::new(<literal>)`; when the binding only moves, or when a `let dir = scratch("x");` an assertion reads is renamed (a snake_case call is not a literal), it exits 0. Given a hit and a stub `gh` whose only label is `other` with description `tests-changed-approved`, it exits 1 | `spec` [#349] (scratch repo shaped like `mount.rs:198`, exit 0 today), [#324] (the whole-JSON grep) | `scripts/tests/check-immutable-wrapped.test.sh`, `scripts/tests/check-immutable-label.test.sh` |

## Non-goals

- Healing the Onshape STEP: "CAD healing" row (ADR-0022). The STEP gets a `fixtures/README.md` row saying it does not mesh and why.
- The thermal-structural run and phos-core reading the export: "Lens assembly run".
- Spacers, a retaining ring, `Image Plane`: OQ-8's full assembly is not needed to bond three lenses; next plan if the run needs them.
- A real Cooke prescription: the curvature radii are `triplet.py`'s own, inside the Cooke bboxes; the oracle is the script's parameters.
- [#324]'s actor check (who set the label): needs a design (which login, how configured), as plan [#336] found.
- The other `check-immutable.sh` lexer gaps ([#350], [#358], [#363], [#365]) and [#364]: OQ-12.
- [#302] (coincident-node check quadratic): "Lens assembly run" takes it if the triplet test is the slowest.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#349] | absorb | M3, reused as the `islit` item |
| [#370] | absorb | M2, O3 (three items, by file) |
| [#153] | absorb | M2, the `rumi-mesh-gmsh` `lib.rs` item: `faces_map_run` helper, in the lines [#370] rewrites |
| [#368] | absorb | M2, the same item: the unit test goes, its `Error::Io` assertion moves verbatim into O5's test |
| [#379] | absorb | M2, reused: re-wrap `lib.rs:216` and `gmsh.md:35` |
| [#405] | absorb | M1, reused: one appended `11-quirks.md` entry |
| [#324] | related | M3 does its label-name match; the actor check keeps it open (Non-goals) |
| [#132] | related | E1-07: "Lens assembly run" settles it; this plan adds the Cooke STEP's `fixtures/README.md` row |
| [#302] | related | "Lens assembly run" |
| [#350], [#358], [#363], [#364], [#365], [#362] | related | OQ-12 and gate parsers outside [#349]'s lines |
| [#369] | related | `no-temp-dir-roots` guard breadth; O3's test is a new file, not that guard |
| [#94], [#130], [#154] | related | "Lens assembly run" |

## Constraints and assumptions

- Clean room: Gmsh's Python API and reference manual only (ADR-0002); the fixture is made by the pinned Gmsh 4.15.2 as a subprocess tool, never linked.
- Geometry (the kill criterion tests it; the critic built it in a throwaway Gmsh 4.15.2 spike: 4 volumes after `fragment`, one shared planar annulus per lens, 45k tets at 1 mm in 1.8 s): each lens k has the rim radius and z range of its Cooke bbox (`12-cad-healing.md`, Defect table: Lens 1 r 12.43, z -0.091..4.279; Lens 2 r 6.526, z 8.202..11.507; Lens 3 r 9.81, z 14.789..18.037). Both optical faces are convex spheres. The seat-side (−z) face has aperture a_k < rim, ringed by a planar annular flat from a_k to the rim; the other face runs to the rim (aperture = rim radius). The barrel has a stepped bore: per lens a bore of the rim radius plus a radial clearance of at least 0.5 mm (well above `PROBE`, unlike the Cooke's coincident rim, and wide of the 0.005 mm gap that failed), and a shoulder whose plane is the lens flat's, inner radius above a_k (the convex seat-side face protrudes below the seat plane into the shoulder hole) and below the rim. `fragment` then bonds each lens on the overlap annulus only, the `two_slab` coplanar case with partial overlap. `triplet.py` records R, a and z per face: the one source for the O1 and O2 constants.
- The barrel's outer radius and z range are `triplet.py`'s own (Lens 1's rim, 12.43 mm, exceeds the Cooke barrel's 12.033).
- Gmsh treats `Mesh.MeshSizeMax` as a target, not a cap: the spike's longest optical-face edges at 1 mm were 1.25–1.61 mm. `FACET_SAG` is justified from (2h)²/(8 R_min) at h = 1 mm, the 2× headroom citing that overshoot, which the [#405] item records in `11-quirks.md`. It sits above `PROBE` and below the smallest optical sag s.
- Face names: `opt:1` ... `opt:6`, the optical faces in order along +Z. Assumption: phos-core numbers the triplet's surfaces that way; if not, "Lens assembly run" renames them in the one JSON file.
- Face-map points are computed by `triplet.py` (it writes `triplet.faces.json`), on each face at (0, a/2, z) off the OCC seam, so no decimal is typed by hand.
- The O1 and O2 tests hold R, a and the face order as constants citing `triplet.py`, as the `two_slab` tests cite `fixtures/README.md`.
- O3: in the files M2 rewrites, a test's run dir has a fixed name and is removed (not created) at the test's start, so `target/tmp` holds at most one copy per test and a failed test's dir stays until its next run. Removing, not creating, keeps `crates/rumi-mesh-gmsh/src/lib.rs:1091`'s `!root.exists()` ("no run is made without gmsh") true. `Run::create` overwrites an existing run dir (`crates/rumi-jobs/src/lib.rs:88-96`), and the other crates' integration tests already use fixed names. Two `cargo test` runs in one tree at once would race; the director never runs two sessions in one tree. The grep is O3's test; "removed at start" is checked by the M2 demo.
- ADR-0011: [#368] moves its three assertion lines verbatim (each added line excuses one removed copy), and [#153] rewrites set-up lines only. An item that cannot keep an assertion line verbatim stops and returns a CR.

## Decisions

- ADR-0022 (`proposed`): M1 exercises its premise (a scripted triplet bonds through `fragment`), so it stays `proposed` until M1's last item, which accepts it with its Decision rewritten to what was built (a planar seat annulus that overlaps, not coincident faces; 0.5 mm radial clearance) and a Verdict section (shared faces per lens, meshed areas against 2πRs, tets, seconds) (`workflow.md`, Plans). Roadmap row I's "accepts ADR-0022 at its start" becomes "at M1's verdict". If bonding fails, the I/R3 kill criterion fires and the ADR stays `proposed` for the user.
- ADR-0011 (immutable tests), ADR-0002 (clean room), ADR-0005 (Gmsh as temporary mesher), ADR-0021 (validate check list).
- Core changes, approved with the plan:
  - `crates/rumi-core/src/tolerance.rs`: a new distance constant `FACET_SAG` (M1).
  - `agent_docs/adr/0022-cad-healing-v1.md`: status `accepted` (M1).
  - `scripts/check-immutable.sh` (M3) and the new `scripts/tests/test-dirs-fixed.test.sh`, `check-immutable-wrapped.test.sh`, `check-immutable-label.test.sh` and `check-immutable-color.test.sh` (M2, M3; the last added by [#450], review M3 round 2).
  - `agent_docs/oracles/gmsh.md`: [#379]'s re-wrap, no word changed (M2).

## Milestones

### M1: the triplet meshes and bonds ✅ done 2026-10-11 GitHub: `P422 M1: the triplet meshes and bonds`

Demo: `cargo test -p rumi-mesh-gmsh --test triplet -- --nocapture` passes and prints, per lens, its shared
triangle count with the barrel, and per `opt:k` its meshed area A, 2πRs and the bound B. `python3 triplet.py` in
`fixtures/step/` (Gmsh venv on `PATH`) regenerates `triplet.step` and `triplet.faces.json` with the SHA-256 in
`fixtures/README.md`. ADR-0022 reads `accepted` with its Verdict. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#423] | O1, O2 acceptance tests, skipped (`#[ignore = "#unskip: ..."]`), and `FACET_SAG` (distance, mm): above `PROBE`, below the triplet's smallest optical sag, justified from (2h)²/(8 R_min) at h = 1 mm with the 2× headroom citing Gmsh's measured edge overshoot (Constraints). O2's bound as in Outcomes, its derivation (πc²/6 per aperture polygon) in the test's oracle comment | forced (`workflow.md`, TDD) for the tests; a Core constant is forced by row I's exit criterion ("within a `rumi-core::tolerance` constant"); a distance constant because `tolerance.rs` has distance kinds only and `CLAUDE.md` lists distance, angle and parametric; considered a relative-area constant, ruled out because it adds a fourth kind to a Core type | `crates/rumi-mesh-gmsh/tests/triplet.rs`, `crates/rumi-core/src/tolerance.rs` | both skipped; both fail under `--include-ignored` (no `triplet.step`); a `tolerance.rs` unit test pins `PROBE` < `FACET_SAG` < 1 mm | none |
| [#424] | `fixtures/step/triplet.py` writes `triplet.step` (barrel and three lenses per Constraints, solids `barrel`, `lens1`–`lens3` by their `PRODUCT` lines, `FILE_NAME` pinned) and `triplet.faces.json` (`opt:1`–`opt:6` along +Z, a point per face at (0, a/2, z)); `fixtures/README.md` gains their rows, the regenerate command and SHA-256, and a row for `Cooke Triplet Barrel Demo.step` recording that it does not mesh (`12-cad-healing.md` Defect table, ADR-0022) | the `two_slab.py` shape because the repo's fixtures are made that way and it regenerates byte for byte; considered a hand-written `.geo` like `bar.geo`, ruled out because `.geo` cannot rename the `PRODUCT` lines ([#62]) | `fixtures/step/triplet.py` (+ its outputs `triplet.step`, `triplet.faces.json`), `fixtures/README.md` | O1, O2 green under `cargo test -p rumi-mesh-gmsh --test triplet -- --include-ignored`. Stop: a lens that shares no surface with the barrel after `fragment` stops the item (kill criterion I/R3) | [#423] |
| [#405] reuse | Append two dated `11-quirks.md` entries: [#405]'s (`removeTool=True` and `Mesh.MeshOnlyVisible` among the orphan-removal attempts), and Gmsh's edge overshoot (`Mesh.MeshSizeMax` 1 mm gives optical-face edges up to the length the fixture item measures) | forced (`11-quirks.md` is append-only and [#381]'s PR has merged, as [#405] says; `CLAUDE.md`, Workflow: a crate quirk goes in `11-quirks.md` in the item that meets it) | `agent_docs/knowledge/11-quirks.md` | none (docs) | [#424] |
| [#425] | Unskip O1, O2 | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-mesh-gmsh/tests/triplet.rs` | O1, O2 green in `cargo test -p rumi-mesh-gmsh` | [#423], [#424], [#405] |
| [#426] | ADR-0022 accepted at M1's verdict: Status `accepted`, Decision rewritten to what was built (Constraints geometry; "CAD healing prototype" named as row I, "Triplet fixture"), a Verdict section with what O1 and O2 measured; the roadmap's header ADR line and row I's "at its start" updated | forced (`workflow.md`, Plans: an ADR whose premise M1 tests is accepted at the M1 verdict, Decision rewritten, with a Verdict) | `agent_docs/adr/0022-cad-healing-v1.md`, `agent_docs/roadmap.md` (header ADR line, row I's Scope sentence) | none (docs; the site build in `scripts/check.sh` renders the ADR) | [#425] |
| [#439] | `FACET_SAG`'s justification says edges "up to about 1.7 mm", as `11-quirks.md` and [#424]'s measurement say (CR [#435], review M1 round 1, finding 1) | forced (CR [#435]: the comment contradicted its cited source; comment only, the value and its test unchanged) | `crates/rumi-core/src/tolerance.rs` | none (comment); `cargo test -p rumi-core` green | [#426] |
| [#436] | O1 also checks that each lens bonds on its seat annulus only: every node of its triangles shared with the barrel lies on its seat plane within `PROBE` (review M1 round 1, finding 2) | added assertions, none changed (ADR-0011 allows adding), because the 0.5 mm rim clearance is what ADR-0022's Decision rests on and nothing checked it; seat z from `triplet.py` as `OPTICAL` is; considered a separate fixture with a fused rim, ruled out as larger than the property needs | `crates/rumi-mesh-gmsh/tests/triplet.rs` | the new assertions green in `cargo test -p rumi-mesh-gmsh --test triplet` | [#426] |
| [#438] | Append a dated `11-quirks.md` correction: the [#405] entry's "lines 166-167" of `12-cad-healing.md` are 167-168, cited by section name (review M1 round 1, finding 4) | forced (`11-quirks.md` is append-only) | `agent_docs/knowledge/11-quirks.md` | none (docs) | [#426] |

### M2: test runs keep one dir per test ✅ done 2026-10-11 GitHub: `P422 M2: test runs keep one dir per test`

Demo: `scripts/test-scripts.sh` shows `test-dirs-fixed: pass`; `ls target/tmp | wc -l` is the same after a second
`cargo test --workspace` as after the first. Proves: O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#427] | O3 acceptance test, skipped (exit 77, `skip: #unskip: ...` unless `INCLUDE_IGNORED`) | forced (`workflow.md`, TDD; `scripts/test-scripts.sh` header gives the skip form) | `scripts/tests/test-dirs-fixed.test.sh` | skips; fails under `--include-ignored` (37 `process::id()` sites) | M1 ([#426]) |
| [#370] reuse | `rumi-mesh-gmsh`: each test's run dir has a fixed name and is removed (not created) at its start; `faces_map_error` splits into `faces_map_run(dir_name, faces)` that the own-tag test also calls ([#153]); `open_mesh_io_error_names_the_file` goes, its three assertion lines (`assert!(matches!(e, Error::Io(_)), "{e}");`, `assert!(text.contains("mesh.msh"), "{text}");`, `assert!(text.contains(&dir.display().to_string()), "{text}");`) moved verbatim into `face_map_hardening.rs::open_mesh_names_the_missing_file` as a block before its existing one (`let e = match open_mesh(&dir) { ..., Err(e) => e };`, `let text = e.to_string();`, the three lines; the existing `let e = ... e.to_string()` then shadows it; `use rumi_mesh_gmsh::Error`) ([#368]) | a fixed name removed at start because it bounds `target/tmp` at one copy per test, keeps a failed test's dir for debugging and keeps `lib.rs:1091`'s `!root.exists()` true; considered `remove_dir_all` at each test's end, ruled out because a failing test still leaves its copy and a passing one loses its run; the moves are verbatim because ADR-0011 counts any other edit of an assertion line | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/tests/face_map_hardening.rs` | `cargo test -p rumi-mesh-gmsh` green; `scripts/check-immutable.sh` exits 0 on the diff; no `process::id()` left in these files | [#427] |
| [#428] | The same fix in `validated_meshes.rs` and `rumi-jobs`'s test | the `#370` item's shape because one rule should name every test root; considered one item for all 37 sites, ruled out by the two-file rule (`workflow.md`, Work items) | `crates/rumi-mesh-gmsh/tests/validated_meshes.rs`, `crates/rumi-jobs/src/lib.rs` | `cargo test -p rumi-mesh-gmsh -p rumi-jobs` green; no `process::id()` left in these files | [#370] |
| [#429] | The same fix in `rumi-thermal`'s tests | the `#370` item's shape, as above; its 14 sites are one file | `crates/rumi-thermal/src/lib.rs` | `cargo test -p rumi-thermal` green; no `process::id()` left | [#370] |
| [#379] reuse | Re-wrap `open_mesh`'s rustdoc (`lib.rs:216`, 161 columns) and `gmsh.md` step 5 (line 35, 191 columns) to the files' ~100–110 columns, no word changed | forced ([#379]'s fix; after the `#370` item, which edits the same file) | `crates/rumi-mesh-gmsh/src/lib.rs`, `agent_docs/oracles/gmsh.md` | `git diff --word-diff` shows no word change; `cargo doc` green | [#370] |
| [#430] | Unskip O3 | forced (`workflow.md`, TDD) | `scripts/tests/test-dirs-fixed.test.sh` | `scripts/test-scripts.sh` all pass | [#427], [#370], [#428], [#429], [#379] |
| [#442] | `test-dirs-fixed.test.sh`'s oracle line claims only what its grep checks (no `.rs` under `crates/` names a path with `std::process::id()`); "removed at start" stays the M2 demo's (review M2 round 1, finding 1) | narrow the comment because the plan leaves "removed at start" to the demo (Constraints); considered widening the grep to `id()` spellings, ruled out because no such site exists and it would match unrelated `id()` calls | `scripts/tests/test-dirs-fixed.test.sh` | none (comment); `scripts/test-scripts.sh` shows `test-dirs-fixed: pass` | [#430] |

### M3: wrapped expected values are protected ✅ done 2026-10-11 GitHub: `P422 M3: wrapped expected values are protected`

Demo: `scripts/test-scripts.sh` shows `check-immutable-wrapped: pass` and `check-immutable-label: pass`, with
`check-immutable`, `check-immutable-expected` and `check-immutable-color` passing. Proves: O4

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#431] | O4 acceptance tests, skipped | forced (`workflow.md`, TDD) | `scripts/tests/check-immutable-wrapped.test.sh`, `scripts/tests/check-immutable-label.test.sh` | both skip; both fail under `--include-ignored` | M2 ([#430]) |
| [#349] reuse | `islit` also accepts `vec![...]`, `&[...]`, `<Path>::new(...)`, `<Path>::from(...)`, a CamelCase tuple-struct `Name(...)` and `Path::Variant` around literals, so `mount.rs:198`'s `want` is a literal `let`; a snake_case call (`scratch("x")`, `fixture(...)`) stays free; `agent_docs/testing/README.md` (the owner of the expected-value rule) names the forms | widen `islit` because the hit rule (a literal `let` an assertion in the hunk reads) stays the one [#327] tested; considered protecting every `let` an assertion reads, ruled out because it fails legitimate rewrites of computed values and set-up (plan [#336], Risks; `face_map_hardening.rs:101`'s `let dir = scratch("empty")`) | `scripts/check-immutable.sh`, `agent_docs/testing/README.md` | `check-immutable-wrapped.test.sh` under `--include-ignored` (`vec!`, `&`, newtype cases exit 1; move and snake_case rename exit 0); `check-immutable.test.sh` and `check-immutable-expected.test.sh` still pass | [#431] |
| [#432] | The label check matches the name key, `"name": *"tests-changed-approved"`, not the whole JSON ([#324]'s first half) | a name-keyed grep of `--json labels` because the existing tests' `gh` stub prints that JSON whatever its arguments, and a description holding the string is JSON-escaped so cannot match `"name"`; considered `--jq '.labels[].name'` with `grep -qx`, ruled out because the stub ignores `--jq`, so `check-immutable.test.sh`'s label case would need its stub edited (ADR-0011) | `scripts/check-immutable.sh` | `check-immutable-label.test.sh` under `--include-ignored`; `check-immutable.test.sh` still passes | [#349] |
| [#433] | Unskip O4 | forced (`workflow.md`, TDD) | the two acceptance test files | `scripts/test-scripts.sh` all pass | [#431], [#349], [#432] |
| [#447] | The README sentence and `islit`'s comment also name a path constant (`tolerance::DISTANCE`) as a literal, as line 73 treats it (review M3 round 1, finding 2) | widen the docs, not narrow the code, because protecting a tolerance constant is ADR-0011's intent; considered restricting line 73 to enum variants, ruled out because it would let an edited constant expected value through | `agent_docs/testing/README.md`, `scripts/check-immutable.sh` (comment only) | none (docs and a comment); `scripts/test-scripts.sh` all pass | [#433] |
| [#449] | The path-constant example reads `tolerance::COINCIDENT`, a constant that exists, in the README and `islit`'s comment (review M3 round 2, finding 2) | forced (the [#447] example names no constant; `COINCIDENT` because it is `tolerance.rs`'s first) | `agent_docs/testing/README.md`, `scripts/check-immutable.sh` (comment only) | none (docs and a comment); `scripts/test-scripts.sh` all pass | [#447] |
| [#450] | The label check runs `NO_COLOR=1 gh pr view --json labels`, so `GH_FORCE_TTY`'s colour codes cannot split `"name"` from its value (review M3 round 2, finding 1) | `NO_COLOR` because it keeps [#432]'s name-keyed grep and the existing stubs unchanged; considered stripping escape codes with `sed`, ruled out as larger and tied to one colour format | `scripts/check-immutable.sh` (the label line), `scripts/tests/check-immutable-color.test.sh` | the new test (a stub `gh` colouring unless `NO_COLOR`) red before, green after; the other `check-immutable*` tests pass | [#449] |
| [#451] | The label check also sets `CLICOLOR_FORCE=0`, which gh lets override `NO_COLOR` (review M3 round 3, finding 1) | the variable gh lets override `NO_COLOR`, because it keeps the [#450] shape; considered stripping escape codes, ruled out as in [#450] | `scripts/check-immutable.sh` (the label line), `scripts/tests/check-immutable-color.test.sh` (an added case) | the added case (`CLICOLOR_FORCE=1`) red before, green after; the existing case passes | [#450] |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A planar-seat lens does not bond through `fragment` (kill criterion I/R3) | O1 fails; the run waits | the critic's spike bonded all three (Constraints); the fixture item stops on it if not, and the orchestrator escalates the kill criterion's ask (cut the run to the lenses that bond, or continue) |
| Gmsh's edges exceed `Mesh.MeshSizeMax` beyond the 2× headroom, so a facet's sag exceeds `FACET_SAG` | O2 fails though the mesh is right | O2's precondition L²/(8R) ≤ `FACET_SAG` fails first, naming the face |
| Coincident-node check is quadratic on axis-aligned planes ([#302]); the triplet's seats are such planes | slow gate | the spike's mesh is 45k tets; if the triplet test becomes the slowest test in the gate, the fixture item reports it and "Lens assembly run" takes [#302], as its row says |
| A seam or a pole of the OCC sphere lies under a face-map point | the face map names the wrong face or none | points at (0, a/2, z), off the seam (y = 0, x > 0), as `sphere.faces.json`; the poles are on the axis, outside a/2 |
| [#368]'s move or [#153]'s helper changes an assertion line | the gate needs the human's label | verbatim moves; an item that cannot stops with a CR (Constraints) |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-11 headless: I planned from the row; [#370], [#153], [#368], [#379], [#405] and [#349] absorbed as the row says; [#324]'s label-name half done, the issue stays open for its actor check (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-11 headless: ADR-0022 stays `proposed` until M1's verdict, not at the plan's start as row I says, because M1 tests its premise (`workflow.md`, Plans); the row's sentence is updated by M1's last item (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-11 headless: `FACET_SAG` as a distance constant, not a new relative kind (Core: listed) (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-11 headless: [#370]'s fix spans every `process::id()` test site (rumi-thermal and rumi-jobs too), so its issue closes; O3 added for it (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-11 headless: plan critic (claude-fable-5-1) applied: finding 1 (O2's aperture term was not conservative: πc²/6 per aperture polygon, measured on a spike; bound now one-sided), 2 (`FACET_SAG` above `PROBE`, 2× headroom for Gmsh's edge overshoot, recorded in `11-quirks.md`), 3 (ADR-0022 accepted at M1's verdict with Decision rewritten and a Verdict), 4 ([#368]'s three lines and the shadowing shape named), 5 (`islit` accepts CamelCase constructors only; `agent_docs/testing/README.md` in Files; a snake_case rename case in O4), 6 (O3 is the grep; "removed at start" is a Constraint, kept clear of `lib.rs:1091`), 7 (per-lens geometry: Cooke rim and z, convex faces, seat-side aperture), 8 (Approach cells; the label case gets its own test file), 9 ([#302] threshold is the gate's slowest test). None rejected (row: Choose, add or reorder rows).
- 2026-10-11 headless: approved: 4 outcomes, 3 milestones, 15 work items; oracles `fixture`/`property` (O1) and `closed-form` (O2) from R3's and R4's Oracle column, `spec` (O3, O4) as plan [#336]'s gate outcomes; no Approach cell contested (row: Choose, add or reorder rows; milestone acceptance within the plan).
- 2026-10-11 headless: review M1 round 1: CR [#435] (stale `FACET_SAG` justification, comment only, keeps every invariant) accepted as [#439] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-11 headless: backlog [#436] into M1 (row: Choose, add or reorder rows; milestone acceptance within the plan).
- 2026-10-11 headless: backlog [#438] into M1 (row: Choose, add or reorder rows; milestone acceptance within the plan). [#437] stays backlog (not smaller; the plan names two tests).
- 2026-10-11 headless: review M1 round 2: 0 blocking. Its one backlog finding stays a plain issue, [#440] (`SEATS` duplicates `OPTICAL`'s seat-side R and a; not strictly smaller), because the reviewer named no small fix (row: Choose, add or reorder rows; milestone acceptance within the plan).
- 2026-10-11 headless: M1 ticked. The full `scripts/check.sh` is green on 0c5b61e and there are no CI checks. M1 exercised ADR-0022, `proposed` at the plan's start, so the demo and the ADR's acceptance go to the user as an escalation (row: not listed (one level up: user)).
- 2026-10-11 [#441] (user): go
- 2026-10-11 headless: review M2 round 1: 0 blocking. Backlog [#442] into M2 (oracle comment, one file the milestone changed); [#443] (old per-pid dirs, no code change) stays a plain issue (row: Choose, add or reorder rows; milestone acceptance within the plan).
- 2026-10-11 headless: review M2 round 2: 0 blocking, nothing pulled in. M2 accepted: O3's oracle is `spec` (machine), and M2 exercised no `proposed` ADR. The full `scripts/check.sh` is green on cb2b1f3, there are no CI checks, and the demo was run: 3320 entries in `target/tmp` after one `cargo test --workspace` and 3320 after a second (row: milestone acceptance within the plan).
- 2026-10-11 headless: CR [#444] (the headless hook refused [#431]'s heredoc, whose scratch-repo lines name a push) rejected as a scope change, taken as its option 1: [#431] re-dispatched writing its files with the Write tool; no hook or Core change (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-11 [#446] (user): accept
- 2026-10-11 headless: CR [#445] accepted through [#446]: [#433] re-dispatched to delete the two skip guards; no new work item, because the CR's change is [#433]'s own planned edit, whose Core path (`scripts/tests/`) the plan already approves (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-11 headless: review M3 round 1: 0 blocking. Backlog [#447] into M3 (docs and a comment in two files the milestone changed); [#448] (`islit` misses `vec![x; n]`, `Path::from_m(...)` and struct literals; nothing fails open today) stays a plain issue for OQ-12 (row: Choose, add or reorder rows; milestone acceptance within the plan).
- 2026-10-11 headless: review M3 round 2: 0 blocking. Backlog [#449] (an example names no existing constant) and [#450] (`NO_COLOR` on the label check) into M3: each touches `scripts/check-immutable.sh`, which M3 changes under the plan's approved Core change, and [#450]'s new script test only adds a test (row: Choose, add or reorder rows; milestone acceptance within the plan).
- 2026-10-11 headless: review M3 round 3: 0 blocking. Backlog [#451] (`CLICOLOR_FORCE` overrides `NO_COLOR`) into M3. Finding 2 (the Decisions and Demo lines missed `check-immutable-color.test.sh`) is fixed in this commit, since the plan is the orchestrator's. A finding of round 4 or later stays a plain issue (row: Choose, add or reorder rows; milestone acceptance within the plan).
- 2026-10-11 headless: review M3 round 4: 0 blocking, nothing pulled in; its one backlog finding stays a plain issue, [#452] (no test pins the label's full-name match), because it came in round 4 (row: Choose, add or reorder rows; milestone acceptance within the plan).
- 2026-10-11 headless: M3 accepted: O4's oracle is `spec` (machine), and M3 exercised no `proposed` ADR. The full `scripts/check.sh` is green on c2a2526 and there are no CI checks. The demo was run: `scripts/test-scripts.sh` shows `check-immutable-wrapped: pass`, `check-immutable-label: pass` and `check-immutable-color: pass`, with `check-immutable` and `check-immutable-expected` passing (row: milestone acceptance within the plan).
- 2026-10-11 headless: `CLAUDE.md` commands re-verified: `core.hooksPath` is `.githooks`, `cargo-deny 0.20.2` and `uv` installed, the Gmsh venv's `gmsh` runs, and `scripts/push.sh` runs the full `scripts/check.sh` (`cargo test --workspace` within it) on the plan-end head (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-11 headless: plan done; roadmap row I marked done (row: Choose, add or reorder rows).
- 2026-10-11 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).

[#130]: https://github.com/ELEOptics/rumi/issues/130
[#132]: https://github.com/ELEOptics/rumi/issues/132
[#153]: https://github.com/ELEOptics/rumi/issues/153
[#154]: https://github.com/ELEOptics/rumi/issues/154
[#302]: https://github.com/ELEOptics/rumi/issues/302
[#324]: https://github.com/ELEOptics/rumi/issues/324
[#327]: https://github.com/ELEOptics/rumi/issues/327
[#336]: https://github.com/ELEOptics/rumi/issues/336
[#349]: https://github.com/ELEOptics/rumi/issues/349
[#350]: https://github.com/ELEOptics/rumi/issues/350
[#358]: https://github.com/ELEOptics/rumi/issues/358
[#362]: https://github.com/ELEOptics/rumi/issues/362
[#363]: https://github.com/ELEOptics/rumi/issues/363
[#364]: https://github.com/ELEOptics/rumi/issues/364
[#365]: https://github.com/ELEOptics/rumi/issues/365
[#368]: https://github.com/ELEOptics/rumi/issues/368
[#369]: https://github.com/ELEOptics/rumi/issues/369
[#370]: https://github.com/ELEOptics/rumi/issues/370
[#379]: https://github.com/ELEOptics/rumi/issues/379
[#381]: https://github.com/ELEOptics/rumi/issues/381
[#405]: https://github.com/ELEOptics/rumi/issues/405
[#422]: https://github.com/ELEOptics/rumi/issues/422
[#423]: https://github.com/ELEOptics/rumi/issues/423
[#424]: https://github.com/ELEOptics/rumi/issues/424
[#425]: https://github.com/ELEOptics/rumi/issues/425
[#426]: https://github.com/ELEOptics/rumi/issues/426
[#427]: https://github.com/ELEOptics/rumi/issues/427
[#428]: https://github.com/ELEOptics/rumi/issues/428
[#429]: https://github.com/ELEOptics/rumi/issues/429
[#430]: https://github.com/ELEOptics/rumi/issues/430
[#431]: https://github.com/ELEOptics/rumi/issues/431
[#432]: https://github.com/ELEOptics/rumi/issues/432
[#433]: https://github.com/ELEOptics/rumi/issues/433
[#434]: https://github.com/ELEOptics/rumi/issues/434
[#435]: https://github.com/ELEOptics/rumi/issues/435
[#436]: https://github.com/ELEOptics/rumi/issues/436
[#437]: https://github.com/ELEOptics/rumi/issues/437
[#438]: https://github.com/ELEOptics/rumi/issues/438
[#439]: https://github.com/ELEOptics/rumi/issues/439
[#440]: https://github.com/ELEOptics/rumi/issues/440
[#441]: https://github.com/ELEOptics/rumi/issues/441
[#442]: https://github.com/ELEOptics/rumi/issues/442
[#443]: https://github.com/ELEOptics/rumi/issues/443
[#444]: https://github.com/ELEOptics/rumi/issues/444
[#445]: https://github.com/ELEOptics/rumi/issues/445
[#446]: https://github.com/ELEOptics/rumi/issues/446
[#447]: https://github.com/ELEOptics/rumi/issues/447
[#448]: https://github.com/ELEOptics/rumi/issues/448
[#449]: https://github.com/ELEOptics/rumi/issues/449
[#450]: https://github.com/ELEOptics/rumi/issues/450
[#451]: https://github.com/ELEOptics/rumi/issues/451
[#452]: https://github.com/ELEOptics/rumi/issues/452
[#62]: https://github.com/ELEOptics/rumi/issues/62
[#94]: https://github.com/ELEOptics/rumi/issues/94
