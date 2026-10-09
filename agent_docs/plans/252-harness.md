# Plan #252: Harness: mesh checkers in the gate, predicate lint, test immutability diff

Status: done 2026-10-09
Branch: `plan/252-harness`   PR: #266   Depends on: plan #186   Roadmap: `agent_docs/roadmap.md`, row F

## Problem

rumi's gate checks style, licenses, bare `#[ignore]`s and tests, but none of the invariants the harness
promises (R4). A Gmsh mesh is checked only for positive tets (`read_msh`); nothing checks that its boundary
triangles point outward (`CONVENTIONS.md`), that it is conforming and manifold, or that its tagged boundary
is the whole skin, so a broken mesh reaches the solvers. ADR-0007's "CI lints for raw comparisons" and
ADR-0011's "CI diffs test files and the tolerance registry" were never built (E0-02), so a loosened
tolerance or a hand-rolled orientation sign passes the gate. F builds them on the Gmsh path now, because
"Lens assembly" waits on the Onshape STEP (#132) and this row needs nothing from the human.

## Outcomes

Oracle: where the expected values come from (`agent_docs/agents/workflow.md`, Oracles). R4's roadmap oracle
for this row is `property` mesh checker invariants (Euler, conformity, orientation); the predicate half of R4
(the `rug`/OQ-11 reference) is on "Volume mesher".

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | Every mesh `open_mesh` returns has positively oriented tets and outward boundary triangles; a wrongly wound one is refused, named | Given `fixtures/step/bar.step`, `sphere.step` and `two_slab.step` (with its `two_slab.faces.json`) meshed by `mesh_step` at 5 mm; when `rumi_validate::Validate::validate` runs on each mesh; then the report says orientation ran with no violation. Given a run directory the test writes (one Tet4, its four faces as tagged boundary triangles, one wound inward, plus `names.json` = `[]`); when `open_mesh` reads it; then it returns `Error::InvalidMesh` whose message names the orientation check, the face tag and the triangle's index | `property` `CONVENTIONS.md` Meshes: signed volume > 0 for every tet, surface triangles wound with the outward normal, decided by `rumi_predicates::orient3d` (ADR-0007) | `crates/rumi-mesh-gmsh/tests/validated_meshes.rs::fixtures_pass_orientation`, `::open_mesh_refuses_an_inward_triangle` |
| O2 | The Gmsh meshes pass the conformity, manifoldness, watertightness and Euler checks, and a mesh built in a test that breaks one fails it, named | Given the three fixture meshes of O1; when `validate` runs; then every check in `Check::ALL` ran with no violation. Given meshes built in the test, each with every one of its skin faces tagged in `boundary` unless stated: (a) two tets that touch along a face through three duplicated, coincident nodes (all eight faces tagged); (b) two tets that share only a vertex; (c) two that share only an edge; (d) two tets sharing a face, with one skin triangle left out of `boundary`; when `validate` runs; then the violations include: (a) conformity, naming the three coincident node pairs, and the topology checks did not run (a conformity failure stops them, as an index failure stops every check); (b) manifoldness at the shared vertex, and Euler (2χ(M) = 2 ≠ χ(∂M) = 3); (c) manifoldness at the shared edge, and Euler (2 ≠ 3); (d) watertightness, naming the untagged face's nodes, and no Euler violation | `property` conformity: no two nodes within `rumi_core::tolerance::COINCIDENT`, no repeated tet, no face in more than two tets (Frey and George, *Mesh Generation*, 2nd ed., ch. 1, conforming mesh); skin ∂M: the faces in exactly one tet, tag-independent; manifoldness: the tets around each edge and each vertex are connected through shared faces; watertightness: the tagged boundary triangles, as node sets, are exactly the skin; Euler: 2χ(M) = χ(∂M) in integers for a compact 3-manifold with boundary (V − E + F − T of the tets against V − E + F of the skin; Hatcher, *Algebraic Topology*, §3.3, Poincaré duality corollary) | `crates/rumi-mesh-gmsh/tests/validated_meshes.rs::fixtures_pass_every_check`, `crates/rumi-validate/tests/broken_meshes.rs::coincident_nodes_fail_conformity`, `::shared_vertex_fails_manifoldness_and_euler`, `::shared_edge_fails_manifoldness_and_euler`, `::untagged_face_fails_watertightness` |
| O3 | The report gives the dihedral-angle histogram and the minimum and maximum dihedral of a mesh | Given a regular tet and the corner tet (0,0,0), (1,0,0), (0,1,0), (0,0,1); when `validate` runs; then the regular tet's six dihedrals are arccos(1/3) = 70.5288° (all in the 70–80° bin) and the corner tet's are three 90° and three arccos(1/√3) = 54.7356°, min and max (a `rumi_validate::Dihedral` newtype in radians) within `ANGLE_RAD` (`crates/rumi-validate/tests/tolerances.rs`, round-off); and on each fixture mesh the histogram's counts sum to 6 × the tet count | `closed-form` dihedral angles of the regular and the trirectangular tetrahedron; `property` six dihedrals per tet | `crates/rumi-validate/tests/quality.rs::dihedrals_of_regular_and_corner_tets` |
| O4 | The gate fails a raw float sign test of an orientation, in-circle or in-sphere quantity outside `rumi-predicates`, naming file and line | Given a scratch copy of `crates/` with one planted line each: `if signed_volume(t) < 0.0 {`, `0.0 > orient_raw(a, b, c, d)`, `if insphere_det.abs() < EPS {`, `orient_raw(a, b, c, d).signum()`, `robust::orient3d(` and `use robust::orient3d;` in `rumi-mesh`, and `robust = "1"` in `rumi-mesh`'s `Cargo.toml`; when `scripts/lint-predicates.sh <root>` runs; then it exits 1 with one line per plant, `<file>:<line>: raw float sign test of an orientation quantity; call rumi_predicates (ADR-0007)`. On the current tree, with `orient3d(..) != Orientation::Positive` comparisons and doc comments saying "robust", it exits 0 | `spec` ADR-0007 (all topological decisions call `rumi-predicates`; CI lints for raw comparisons), CLAUDE.md Exact predicates invariant | `scripts/tests/lint-predicates.test.sh` |
| O5 | The gate fails a change to an existing assertion, a tolerance value or an existing fixture, unless the PR carries `tests-changed-approved` | Given a scratch git repo with a bare `origin` whose `main` holds a test file with `assert_eq!(x, 1.0);`, `crates/rumi-core/src/tolerance.rs` with one constant, a `crates/a/tests/tolerances.rs` with one constant, `fixtures/a.json` and `fixtures/README.md`; when a branch edits the assertion, or a constant's value, or `fixtures/a.json`, and `scripts/check-immutable.sh` runs; then it exits 1 with `check-immutable: <file>:<line> removed <assertion\|tolerance\|fixture>; needs an ADR and the tests-changed-approved label (ADR-0011)`. A branch that adds a test and an assertion, moves an assertion unchanged to another file, adds a fixture or edits `fixtures/README.md` exits 0 without calling `gh`; the editing branch exits 0 when a stub `gh` first on `PATH` reports the label, and 1 when the stub has no PR for the branch (exit 1, as `gh pr view` does on `main`); a repo with no `origin/main` exits 1 naming the missing base | `spec` ADR-0011 and `agent_docs/testing/README.md`, Immutability (the label, the three protected kinds) | `scripts/tests/check-immutable.test.sh` |
| O6 | `check-tests-touched.sh a..` checks a test file as committed at HEAD, as `git diff a..` lists it (#125, #128) | Given a scratch repo where commit `a`'s child adds a test file with an `oracle:` line and a staged edit removes that line; when `check-tests-touched.sh a..` runs; then it exits 0 (HEAD's copy has the line); with `a..HEAD` it agrees | `spec` gitrevisions(7): `a..` is `a..HEAD` | `scripts/tests/check-tests-touched.test.sh` |

## Non-goals

- The debug-build auto-run hook (E2-05's third part): nothing in v1 mutates a mesh; it lands with "B-rep core",
  its first mutating consumer (roadmap row F).
- The Delaunay check of E4-02 and E2-06 (incircle, insphere and their exact reference, OQ-11): "Volume mesher",
  whose mesher is the only one that must keep the Delaunay property (roadmap).
- T-junction (hanging node) detection: it needs a coplanar overlap test, i.e. `orient2d` in `rumi-predicates`
  (a Core API change) and a reference for it; Gmsh's fragment-then-mesh output has none, and the in-house
  "Volume mesher" is the mesher that could make them. Conformity here is coincident nodes, repeated tets and
  faces in more than two tets. Next: "Volume mesher".
- Quality fields as VTK cell data and the `inspect_mesh` report (E4-03): "Agents" (roadmap).
- Quality thresholds (min dihedral > 15°): the E4 exit criterion of the in-house mesher; the Gmsh meshes get
  the histogram only.
- `cargo-mutants` weekly (ADR-0011): not in the row; needs a scheduled runner, which CI-off rules out.
- The immutability diff and lint in CI (`ci.yml`): CI is off (CLAUDE.md); turning it on needs full history and
  a token for the label (#81, #87).
- Relaxing `check-tests-touched.sh` for a source diff with no added `#[test]` (PR #203's note): the hook enforces
  `workflow.md`'s TDD rule as written; a doc-comment-only exemption is a workflow-level change for cure's
  `workflow/repo/` copy, not one repo's fork. Reversed in part by the user on #281 (`hook`): #283 exempts comment-only and
  test-module-only diffs here; cure's copy is the user's follow-up.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #125 | absorb | `#125 reuse` in M3 (one fix in `blob()`), with #128 |
| #128 | supersede | the same bug and fix as #125; closes as fixed by it |
| #44 | related | the human's ADR-0011 verdict on a past change; O5 guards future ones |
| #79, #81, #87 | related | CI off and workflow-level (roadmap deferral stands) |
| #132 | related | E1-07; the orchestrator checks `fixtures/step/` at each milestone acceptance and notes it there (roadmap row F) |
| #118, #119, #145, #153 | related | "Lens assembly" rewrites `open_mesh`'s tests and errors; F adds one call and one variant |
| #235 | related | the next `rumi-fem` plan (roadmap) |

## Constraints and assumptions

- `VolumeMesh` (`crates/rumi-mesh/src/lib.rs:21`): `boundary` holds exterior triangles only; interior surfaces
  between regions are not in it. So the single-tet faces of a conformal Gmsh mesh are exactly its tagged
  boundary.
- Measured 2026-10-06 (Gmsh 4.15.2, `mesh.py`, 5 mm): every boundary triangle of bar, sphere and two_slab is
  wound outward against its tet (bar 372, sphere 310, two_slab 236; two_slab's surface 6 is interior). If a
  later Gmsh version winds one inward, O1 fails loudly; the fix is in `read_msh`, by CR.
- `rumi-validate` may depend on any data crate; no data crate depends on it except in `dev-dependencies`
  (`README.md`, Rules). `rumi-mesh-gmsh` is a mesher, not a data crate, so it may call it.
- `open_mesh` validates in every build, not only debug: a mesh from a subprocess is an input boundary, and the
  checks are near-linear against a sparse solve.
- `rumi-mesh-gmsh::Error` is `#[non_exhaustive]`: a new variant breaks no caller (phos-core does not use it yet).
- `rumi-predicates` exposes only `orient3d`; every topological decision here uses it or the `COINCIDENT`
  tolerance. No new predicate.
- Shell test convention: `scripts/tests/<name>.test.sh`, run by `scripts/test-scripts.sh` (outside
  `scripts/tests/`: `TEST_RE` matches every path under a `tests/` directory and the pre-commit hook demands an
  `oracle:` line in each added file there, which a runner is not). Each `.test.sh` carries
  `# oracle: spec <source>`. Exit 0 pass, 77 skip (automake's convention), anything else fail. A skipped test
  prints `skip: #<issue>: why` (ADR-0011's form) and the runner fails a skip without it. A skipped acceptance
  test runs anyway under `--include-ignored`, as `cargo test` does. Runner output: one line per test,
  `<name>: pass`, `<name>: skip (#252: why)` or `<name>: FAIL`.
- `scripts/` is outside `SRC_RE` (`scripts/workflow.env`), so the hook does not demand a test with a script
  edit; the M3 items' red-then-green is the plan's rule, recorded on each issue.
- The O1 and O2 fixture tests mesh with Gmsh: like every meshing test they fail, never skip, without the venv
  on `PATH` (CLAUDE.md Commands).
- `rumi-mesh-gmsh::Error` derives only `Debug`, so `InvalidMesh(Report)` needs `Report: Debug` and nothing more.
- Any removed `assert!`-family line under `crates/`, test or not, needs the label: the diff cannot tell a
  `#[cfg(test)]` module's lines from production code by grep, and failing closed is ADR-0011's side.
  `agent_docs/testing/README.md` says so.
- The orchestrator checks `fixtures/step/` for the E1-07 STEP at each milestone acceptance and notes it on #132.
- `CLAUDE.md`, `Cargo.toml` and `.github/workflows/` are `merge.sh` security triggers: the user merges F's PR.

## Decisions

Relies on ADR-0007 (exact predicates; the lint), ADR-0009 (no bare `f64` in public signatures: dihedrals are a
`rumi-validate` newtype, `Dihedral`, in radians; no `rumi-core` `Angle` exists and adding one is a Core change no
outcome needs), ADR-0010 (no new tool output: `validate` writes no run), ADR-0011 (the immutability diff
and the skip form), ADR-0014 (no ELEO dependency). No new ADR: the checkers, the lint and the diff carry out
accepted ADRs.

Core changes, approved with the plan:

- `scripts/check.sh`: run `scripts/test-scripts.sh`, `scripts/lint-predicates.sh` and `scripts/check-immutable.sh`
  (items in M3). New `scripts/test-scripts.sh`, `scripts/lint-predicates.sh`, `scripts/check-immutable.sh` and
  `scripts/tests/*.test.sh`.
- `scripts/check-tests-touched.sh` `blob()` (#125).
- `CLAUDE.md` Commands: the full gate's list gains the predicate lint, the immutability diff and the script tests.
- `.github/workflows/ci.yml:1` comment ("roadmap E0-02 adds predicate lint, test immutability"): now in check.sh.
- `Cargo.toml` `members`: `crates/rumi-validate` (not `[workspace.dependencies]`).
- `rumi-mesh-gmsh`'s public API: `open_mesh` and `mesh_step` refuse a mesh that fails a check
  (`Error::InvalidMesh`).

## Milestones

### M1: open_mesh refuses a wrongly wound mesh ✅ done 2026-10-08   GitHub: `P252 M1: open_mesh refuses a wrongly wound mesh`

Demo: `cargo test -p rumi-mesh-gmsh --test validated_meshes`: the three fixtures pass orientation, and the
hand-written run directory fails with `invalid mesh: orientation: face "gmsh:1" triangle 0 is wound inward`.
Proves: O1

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #253 | `rumi-validate` scaffold and O1 acceptance tests, skipped: `Check` enum, `Report` (the checks that ran, their violations, each naming the check, the element or face and why), `trait Validate { fn validate(&self) -> Report; }` implemented for `VolumeMesh` running no check yet; crate `README.md`; `rumi-mesh-gmsh` dev-depends on it | `Report` records the checks that ran because a report from no check must not read as a pass (No fake numbers); considered `Result<(), Vec<Violation>>`, which cannot say what was checked | `crates/rumi-validate/src/lib.rs`, `crates/rumi-mesh-gmsh/tests/validated_meshes.rs` (+ `Cargo.toml` members, `crates/rumi-validate/Cargo.toml`, `README.md`, `crates/rumi-mesh-gmsh/Cargo.toml`) | `lib.rs::tests::empty_report_ran_no_check`; `validated_meshes.rs::fixtures_pass_orientation`, `::open_mesh_refuses_an_inward_triangle`, `#[ignore = "#256: M1 acceptance"]` | none |
| #254 | Index and orientation checks: every tet and triangle index within `nodes`, `regions` parallel to `tets` (a failure stops the other checks, which would index out of range); every tet `orient3d` `Positive`; every boundary triangle wound outward, i.e. its owning tet's fourth node `Negative` against it. Builds the face map (sorted node triple → its tets) that finds the owning tet; M2's face-incidence checks reuse it. A tagged triangle with no owning tet is left to watertightness (M2) | `orient3d` on the triangle and the opposite node because the outward test is a topological decision (ADR-0007, forced); considered comparing the triangle normal with the tet centroid direction in `f64`, a raw sign test the lint forbids. Refusing because a wrongly wound triangle breaks `CONVENTIONS.md` and should be seen; considered normalising the winding in `read_msh` (critic finding 13), which hides a Gmsh change in a data crate's reader and alters `export.json` triangle order, for a case measured absent on all three fixtures | `crates/rumi-validate/src/mesh.rs` (+ `lib.rs`, `Cargo.toml` (CR #267), `README.md`) | `mesh.rs::tests::inward_triangle_and_inverted_tet_fail_orientation`, `::out_of_range_index_stops_checks` | first |
| #255 | `open_mesh` runs `validate` and returns `Error::InvalidMesh(Report)` on any violation, `Display` naming each; `mesh_step` passes it through; `rumi-mesh-gmsh` `README.md` gains the error | `open_mesh` because `mesh_step` and every later reader go through it (roadmap row F: "run once after `open_mesh`"); considered checking in each solver, three call sites and a mesh read twice | `crates/rumi-mesh-gmsh/src/lib.rs` (+ `Cargo.toml`, `README.md`) | `lib.rs::tests::invalid_mesh_display_names_check_and_face` | second |
| #256 | Unskip the O1 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-mesh-gmsh/tests/validated_meshes.rs` | O1 tests green | all above |
| #268 | Review M1 finding 1: when `regions` outnumber `tets`, the index check's parallel-arrays violation is sited at the last tet (`tets - 1`), not at one past the end; `why` keeps both counts | site at an existing tet because a caller indexes `tets` by the site; considered a new `Site::Region`, a variant for one message | `crates/rumi-validate/src/mesh.rs` | `mesh.rs::tests::extra_region_is_sited_at_last_tet` | none |
| #269 | Review M1 finding 2: `Display` for `Error::InvalidMesh` shows the first 10 violations and appends `; and <k> more` | a cap because one Gmsh winding change flips every triangle into one ~20 KB line that the solvers copy into `Failed { detail }`; considered one violation per line, still unbounded | `crates/rumi-mesh-gmsh/src/lib.rs` | `lib.rs::tests::invalid_mesh_display_caps_at_ten` | none |
| #272 | CR #271 (stale doc from #269): the `Error::InvalidMesh` bullet in `rumi-mesh-gmsh` `README.md` says the message shows the first 10 violations, then `; and <k> more`, and the `Report` keeps them all | the README because it is where a caller reads the error (forced, `/plan` Work items: user-visible behaviour lists its doc); considered the rustdoc only, which #269 already updated | `crates/rumi-mesh-gmsh/README.md` | none (doc); `lib.rs::tests::invalid_mesh_display_caps_at_ten` pins it | #269 |
| #273 | Review M1 round 2 finding 1: `open_mesh` refuses a report that is not a pass (`!is_pass()`), so a mesh on which no check ran (no tets) returns `Error::InvalidMesh`, displayed `invalid mesh: no check ran`; the README bullet says so | `is_pass` because `rumi-validate`'s rule is that a report from no check is not a pass (No fake numbers); considered a tet-count guard in `read_msh`, a second place for the same rule | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/tests/validated_meshes.rs` (+ `README.md`) | `validated_meshes.rs::open_mesh_refuses_a_mesh_with_no_tets` | none |
| #274 | Review M1 round 2 finding 2: the `index` comment drops its unreachable no-tets case (the guard in `validate` makes `tets` at least 1) | forced (the comment misleads; no code change) | `crates/rumi-validate/src/mesh.rs` | none (comment); `mesh.rs::tests::extra_region_is_sited_at_last_tet` pins it | none |
| #277 | Review M1 round 3 finding 2: the `rumi-validate` README shows a passing report as `ran index, orientation; no violation` | forced (the literal is one check short; no code change) | `crates/rumi-validate/README.md` | none (doc); `outward_corner_tet_passes` pins it | none |
| #278 | Review M1 round 3 finding 3: `mesh_step`'s rustdoc says `Error::InvalidMesh` also when no check ran | forced (matches the `InvalidMesh` and `open_mesh` rustdocs since #273; no code change) | `crates/rumi-mesh-gmsh/src/lib.rs` | none (rustdoc); `validated_meshes.rs::open_mesh_refuses_a_mesh_with_no_tets` pins it | #283 |
| #280 | CR #276 (review M1 round 3 finding 1): `invalid_mesh_display_names_check_and_face` reaches `InvalidMesh`'s `Display` through a `VolumeMesh` literal, not a hand-written MSH run directory; `TWO_INWARD_MSH` and the `println!` go, the assertions stay verbatim | a `VolumeMesh` literal because `invalid_mesh_display_caps_at_ten` already does it in the same module and `open_mesh_refuses_an_inward_triangle` covers `open_mesh`; considered keeping the MSH, a duplicated fixture and a temp-dir write | `crates/rumi-mesh-gmsh/src/lib.rs` | `lib.rs::tests::invalid_mesh_display_names_check_and_face` green, assertions unchanged | #278, #283 |
| #283 | #281 (user: `hook`): `check-tests-touched.sh` also passes a source file whose changed lines (`git diff -U0`) are all blank or `//` comments, or all lie after its first column-0 `#[cfg(test)]` followed by `mod <name> {` | the user's choice on #281 because #278 (rustdoc only) and #280 (a rewrite inside `mod tests`) cannot commit otherwise; considered `--no-verify` per commit, rejected by the user. The test module is found as the code after the first `#[cfg(test)]` + `mod` because Rust convention puts `mod tests` last; considered parsing brace depth in `sh`, more code for the same files | `scripts/check-tests-touched.sh`, `scripts/tests/check-tests-touched-exempt.test.sh` | `scripts/tests/check-tests-touched-exempt.test.sh` red, then green (output on the issue) | none |

### M2: conformity, manifoldness, watertightness, Euler and dihedrals ✅ done 2026-10-09   GitHub: `P252 M2: every mesh check on the Gmsh meshes`

Demo: `cargo test -p rumi-validate -p rumi-mesh-gmsh`: the fixtures pass every check, each broken mesh fails
its named check, and the regular and corner tets give their closed-form dihedrals. Proves: O2, O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #257 | O2 and O3 acceptance tests, skipped (`Check::ALL` lists the M2 checks; `Report` gains the dihedral histogram and the `Dihedral` newtype, empty until computed) | forced (`workflow.md`, TDD: the first item writes them skipped) | `crates/rumi-validate/tests/broken_meshes.rs`, `crates/rumi-validate/tests/quality.rs` (+ `tests/tolerances.rs`, `validated_meshes.rs`, `lib.rs`) | the O2 and O3 tests, `#[ignore = "#261: M2 acceptance"]` | M1 |
| #258 | Face incidence: conformity (no two nodes within `COINCIDENT`, found by sorting on x and comparing each node with the following ones while their x differ by at most `COINCIDENT`, so the window is exact; no repeated tet; no face in more than two tets; a failure stops the topology checks) and watertightness (the tagged triangles, as node sets, equal the skin, the faces in exactly one tet; a triangle tagged twice fails). Runs the three fixtures first and returns a CR naming the element if one fails | M1's face map feeds both checks because both read face incidence; considered a spatial hash for coincident nodes, more code for meshes of thousands of nodes | `crates/rumi-validate/src/mesh.rs` (+ `Cargo.toml` (CR #289); the two M1 tests' `ran()` lists and the inward test's tags, ADR-0021; the setup of `rumi-mesh-gmsh`'s `invalid_mesh_display_caps_at_ten`, ADR-0021 as amended by #294) | `mesh.rs::tests::face_in_three_tets_fails_conformity`, `::repeated_tet_fails_conformity`, `::tagged_interior_face_fails_watertightness` | first, #291, #294 |
| #259 | Manifoldness and Euler: the tets around each edge and around each vertex are connected through shared faces; 2·(V − E + F − T) of the tets equals V − E + F of the skin, in integers; the crate `README.md` states both criteria and their sources, and its Key types list the types #257 added (CR #288) | a union-find over each vertex's and edge's tets because it is linear and needs no geometry; considered link-surface construction, which also gives the link's topology no check here reads | `crates/rumi-validate/src/topology.rs` (+ `lib.rs`, `README.md`; the two M1 `mesh.rs` tests' `ran()` lists, ADR-0021) | `topology.rs::tests::two_tets_sharing_a_face_are_manifold_with_euler_1` | first, #291 |
| #260 | Dihedral histogram: the six dihedrals of each tet, 10° bins over 0–180°, min and max, as `Dihedral` (radians) | interior angle between face normals from `f64` cross products because a quality measure is not a topological decision (ADR-0007 covers orientation, in-circle, in-sphere, intersection side); considered aspect ratio too, which no outcome reads (E4-03, "Agents") | `crates/rumi-validate/src/quality.rs` (+ `lib.rs`) | `quality.rs::tests::right_angle_dihedral_bin` | first |
| #291 | CR #289 part 2 (user: `update`, #290): ADR-0021 records that the two M1 `mesh.rs` tests' `ran()` lists become the full check list in check order and the inward test tags tet 1's faces outward, its `sites` unchanged; the edits land in #258 and #259, and PR #266 carries `tests-changed-approved` | an ADR because ADR-0011 requires one for an existing assertion's change (forced); considered `separate` and `contains`, rejected by the user on #290 | `agent_docs/adr/0021-validate-check-list-grows.md` | none (ADR); #258's and #259's tests pin the edits | none |
| #294 | CR #292 (user: `setup`, #293): ADR-0021 amended to cover `rumi-mesh-gmsh`'s `invalid_mesh_display_caps_at_ten`: its setup becomes twelve disjoint inverted tets, each on its own nodes with its four faces tagged and wound outward, so orientation alone fails and its assertions (`12`, `; and 2 more`) keep their values; the edit lands in #258 | an amendment to ADR-0021 because ADR-0011 requires an ADR for an existing test's change and 0021 already rules on the M2 check list (forced); considered `count` and `separate`, rejected by the user on #293 | `agent_docs/adr/0021-validate-check-list-grows.md` | none (ADR); #258's run of the test pins the edit | none |
| #297 | CR #295 (user: `setup`, #296): ADR-0021 amended a second time to cover `rumi-validate`'s O3 test `tests/quality.rs` `dihedrals_of_regular_and_corner_tets`: its helper `mesh_of` tags the lone tet's four faces, wound outward, under one tag, so every check passes and every assertion keeps its value; the edit lands in #261 | an amendment to ADR-0021 because ADR-0011 requires an ADR for an existing test's change and 0021 already rules on the M2 check list (forced); considered `rule` and `weaken`, rejected by the user on #296 | `agent_docs/adr/0021-validate-check-list-grows.md` | none (ADR); #261's unskipped run of the test pins the edit | none |
| #261 | Unskip the O2 and O3 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them) | `crates/rumi-validate/tests/broken_meshes.rs`, `crates/rumi-validate/tests/quality.rs` (+ `validated_meshes.rs`; `quality.rs` `mesh_of`'s setup, ADR-0021 as amended by #297) | O2, O3 tests green | all above |
| #304 | CR #301 and #298 (review M2 round 1, findings 4 and 1): `mesh::validate` calls `quality::dihedrals` after `face_map`, so the dihedrals run exactly when the index check passed; `Validate::validate` becomes `mesh::validate(self)` and its rustdoc gives the full check order | dihedrals in `mesh::validate` because the index check's result is in scope there; considered keeping the `lib.rs` gate on `ran()`, a proxy tied only by call order | `crates/rumi-validate/src/mesh.rs`, `crates/rumi-validate/src/lib.rs` | `mesh.rs::tests::out_of_range_index_skips_dihedrals` | none |
| #305 | CR #299 (review M2 round 1, finding 2): the `Error::InvalidMesh` bullet in `rumi-mesh-gmsh` `README.md` says the mesh fails any check in `rumi_validate::Check::ALL` | forced (the README is where a caller reads the error) | `crates/rumi-mesh-gmsh/README.md` | none (doc); `validated_meshes.rs::fixtures_pass_every_check` pins it | none |
| #309 | CR #307 (review M2 round 2, finding 1): the dihedral bullet in `rumi-validate` `README.md` leaves the ordered check list and says the histogram and range are filled whenever index passed, whatever orientation or conformity found | forced (the README is where a caller reads the check order; it must match `mesh::validate` since #304) | `crates/rumi-validate/README.md` | none (doc); `mesh.rs::tests::out_of_range_index_skips_dihedrals` pins it | none |
| #308 | Review M2 round 2 finding 2: the `oracle:` comment of `out_of_range_index_skips_dihedrals` cites the `quality.rs` `dihedrals` precondition and the `Validate` rustdoc, not ADR-0021 | forced (the citation is wrong; no code change) | `crates/rumi-validate/src/mesh.rs` | none (comment); `mesh.rs::tests::out_of_range_index_skips_dihedrals` stays green | none |
| #310 | Review M2 round 3 finding 2: the `rumi-validate` `README.md` dihedral paragraph and the `Validate` rustdoc say the histogram and range come from every tet whose faces all have area; a degenerate tet (already an orientation violation) is left out | forced (both docs promise more than `quality::dihedrals` delivers; its private doc already states the skip) | `crates/rumi-validate/README.md`, `crates/rumi-validate/src/lib.rs` | none (doc); optionally a new test where a collinear-face tet leaves the histogram empty | none |

### M3: the gate lints predicates and diffs tests ✅ done 2026-10-09   GitHub: `P252 M3: predicate lint and test immutability in the gate`

Demo: `sh scripts/test-scripts.sh`: `lint-predicates: pass`, `check-immutable: pass`, `check-tests-touched: pass`; then plant
`if signed_volume(t) < 0.0 {` in a scratch copy and run `scripts/lint-predicates.sh <copy>`:
`crates/rumi-mesh/src/lib.rs:12: raw float sign test of an orientation quantity; call rumi_predicates (ADR-0007)`.
Proves: O4, O5, O6

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #262 | Script test runner and O4–O6 acceptance tests, skipped: `scripts/test-scripts.sh` runs each `scripts/tests/*.test.sh`, 77 = skip (must print `skip: #252: why`), one output line per test (Constraints); `scripts/check.sh` runs it in the full gate, and under `--fast` when the change touches `scripts/`; `agent_docs/testing/README.md` gains the shell convention | plain `sh` tests because the gate scripts are `sh` and need nothing new; considered `bats`, a new dependency (the user's) for a handful of cases | `scripts/test-scripts.sh`, `scripts/check.sh` (+ the three `.test.sh` files, `agent_docs/testing/README.md`) | O4–O6 tests skipped; `test-scripts.sh` red on a planted bare `exit 77` (`<name>: FAIL (skip without #<issue>: why)`), then green (output on the issue) | M2 |
| #263 | Predicate lint: `scripts/lint-predicates.sh [root]` greps `crates/*/src` outside `rumi-predicates` for an identifier containing `orient`, `incircle`, `insphere`, `in_circle`, `in_sphere`, `signed_volume` or `signed_area` that is compared with `<`, `>`, `<=`, `>=`, `==` or `!=` against a numeric literal or an upper-case constant (either side), or that takes `.signum()`, `.is_sign_positive()`, `.is_sign_negative()` or `.abs() <`; and for `robust::`, `use robust` or a `robust =` dependency outside `rumi-predicates` (never the bare word); `scripts/check.sh` runs it; `CLAUDE.md` Commands gains it | a grep like the bare-`#[ignore]` check because the roadmap names one and the failure is textual; considered clippy `disallowed-methods` for `robust::*`, which catches aliased calls but not a hand-rolled determinant sign, so the grep is needed anyway, and `robust` in another crate's `Cargo.toml` is already a textual signal | `scripts/lint-predicates.sh`, `scripts/check.sh` (+ `CLAUDE.md`) | `scripts/tests/lint-predicates.test.sh` red, then green with `--include-ignored` (output on the issue) | first |
| #264 | Immutability diff: `scripts/check-immutable.sh` diffs the working tree against `git merge-base HEAD origin/<default>` (no such ref: exit 1 naming it); fails on a removed line that matches `\b(prop_)?assert(_eq\|_ne)?!\|assert_(relative\|abs_diff)_eq!` under `crates/`, a removed `const` line in `crates/rumi-core/src/tolerance.rs` or `crates/*/tests/tolerances.rs`, or a modified or deleted non-`.md` file under `fixtures/`, unless the same trimmed line is added elsewhere in the diff (a move); only then does it run `gh pr view --json labels`, passing when `tests-changed-approved` is listed and failing when it is not or there is no PR (on `main` an empty or unprotected diff never calls `gh`); output as O5; `scripts/check.sh` runs it; `agent_docs/testing/README.md` Immutability says the local gate runs it and that any removed assertion under `crates/` counts, `CLAUDE.md` Commands gains it, `ci.yml:1`'s comment loses "adds" | the label read through `gh` because the label is the approval CLAUDE.md names; considered an env var override, which an agent could set; `\b` excludes `debug_assert!` | `scripts/check-immutable.sh`, `scripts/check.sh` (+ `agent_docs/testing/README.md`, `CLAUDE.md`, `.github/workflows/ci.yml`) | `scripts/tests/check-immutable.test.sh` red, then green with `--include-ignored` (output on the issue) | first |
| #125 reuse | `blob()` reads an open-ended range's end as `HEAD`: `*..*) end=${range##*..}; git show "${end:-HEAD}:$1" ;;` | forced (#125 and #128 name this fix) | `scripts/check-tests-touched.sh` | `scripts/tests/check-tests-touched.test.sh` red, then green with `--include-ignored` | first |
| #265 | Unskip the O4–O6 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them) | the three `scripts/tests/*.test.sh` | `sh scripts/test-scripts.sh` green | all above |
| #317 | CR #314 (review M3 round 1, finding 1): `check-immutable.sh` fails an edit to any line inside a multi-line assertion macro, not only the line that opens it | diff with `-W` and track the old side's bracket depth from an assertion line until the macro closes because rustfmt puts the tolerance on a continuation line; considered matching tolerance identifiers on any removed line, which misses a changed literal | `scripts/check-immutable.sh` (+ `scripts/tests/check-immutable.test.sh`) | a new multi-line case red (exit 0), then green | none |
| #318 | CR #316 (review M3 round 1, finding 3): `lint-predicates.sh` captures its findings in a variable, no temp file | the `check.sh:10-11` pattern because the temp file and `trap` add nothing; considered keeping them, which no reason supports | `scripts/lint-predicates.sh` | `scripts/tests/lint-predicates.test.sh` green before and after | none |
| #319 | CR #315 (review M3 round 1, finding 2): `CLAUDE.md` Commands names `scripts/test-scripts.sh`; its `--fast` line and the `check.sh:3` comment say `--fast` runs the script tests when `scripts/` changed | forced (the plan's Decisions list the script tests) | `CLAUDE.md`, `scripts/check.sh` (comment) | none (doc) | none |
| #320 | Review M3 round 1, finding 4: `check-immutable.sh` reads moves from untracked `crates/*.rs` only | forced (the finding names the pathspec); a stray `.bak` excuses a deletion today | `scripts/check-immutable.sh` (+ its test) | a new case red, then green | #317 |
| #321 | Review M3 round 1, finding 5: each added line excuses one removed copy | count copies (`added[k]++`, decrement on match) because a set lets one added line excuse any number; considered matching per file, which breaks cross-file moves | `scripts/check-immutable.sh` (+ its test) | a new case red, then green | #320 |
| #322 | Review M3 round 1, finding 7: the lint flags one level of nested call parentheses, path-qualified constants and `robust.workspace = true` | forced (the finding names the three regexes) | `scripts/lint-predicates.sh` (+ its test) | new cases red, then green | #318 |
| #323 | Review M3 round 1, finding 8: the gate scripts' `xargs` calls read `</dev/null` | `-r` because GNU runs the command once on empty input and macOS xargs accepts it; considered `</dev/null`, which replaces the pipe, so xargs reads no file list | `scripts/check-immutable.sh`, `scripts/lint-predicates.sh` | none runnable on macOS; `sh scripts/test-scripts.sh` green | #321, #322 |
| #325 | Review M3 round 2, finding 1: `check-immutable.sh` reads paths whatever the user's `diff.noprefix` | forced (the finding names `--src-prefix=a/ --dst-prefix=b/`) | `scripts/check-immutable.sh` (+ its test) | a new case red, then green | none |
| #326 | Review M3 round 2, finding 4: the depth tracker ignores brackets inside string and char literals | strip literals in `track` before counting because the finding names the two `gsub`s; considered a full Rust tokenizer, which is more than the gate needs | `scripts/check-immutable.sh` (+ its test) | a new case red, then green | #325 |
| #329 | Review M3 round 3, finding 1: `lint-predicates.sh` flags a comparison against a negated upper-case constant (`< -EPS`) | forced (the finding names `-?` before `$cst`) | `scripts/lint-predicates.sh` (+ its test) | new `bad2` lines red, then green | none |
| #330 | Review M3 round 3, finding 5: a test case for the string-literal strip in `track` | forced (the finding names the case) | `scripts/tests/check-immutable.test.sh` | the new case green; red by hand without the `gsub` | none |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A Gmsh mesh trips a check (duplicate coincident nodes, a non-manifold seam on the sphere) | O1/O2 red on a fixture; every test that meshes fails through `open_mesh` | Orientation measured clean on all three; the face-incidence item runs the fixtures first and returns a CR with the offending element if one fails |
| The immutability diff flags a legitimate edit (a renamed helper inside an assertion, a reflow) | a wave stops for the label | intended by ADR-0011; moves pass; the orchestrator asks the human for the label at the end of the wave |
| `open_mesh` validation slows the MMS refinement tests | gate time | near-linear checks; the face-incidence item records the full `cargo test --workspace` time before and after on its issue |

## Change log

- 2026-10-06 headless: F planned from roadmap row F; scope as the row states it, the Delaunay check and E2-06 on "Volume mesher", E4-03 on "Agents" (row: Choose, add or reorder rows)
- 2026-10-06 headless: PR #203's note weighed; `check-tests-touched.sh`'s refusal of a source diff with no added test stays (Non-goals) (row: Choose, add or reorder rows)
- 2026-10-06 headless: conformity is coincident nodes, repeated tets and faces in more than two tets; T-junctions wait for `orient2d` on "Volume mesher" (row: Choose, add or reorder rows)
- 2026-10-06 headless: #125 absorbed (reuse), #128 superseded by it (row: Choose, add or reorder rows)
- 2026-10-06 critic (Fable): applied findings 1 (`Dihedral` newtype in `rumi-validate`, no `rumi-core` `Angle`), 2 (runner moved out of `scripts/tests/`, oracle lines), 3 (fixtures `.md` excluded, `gh` only after a hit, no PR fails, no base fails), 4 (skin = single-tet faces, integer Euler, conformity stops topology, per-mesh boundaries), 5 (face map built in M1), 6, 7 (`repeated_tet_fails_conformity`), 8 (lint covers `.abs() <`, `signum`, constants; `robust` by path), 9 (any removed assertion under `crates/` counts, documented), 11, 14 (exact window), 15 (exact outputs). Rejected 10's knowledge entry (the crate README carries the criteria) and `dev_docs/index.md` (it describes the site build only); 12 and 16 need no change
- 2026-10-06 headless: contested Approach cell, M1 orientation item: refuse an inward triangle (kept) over normalising it in `read_msh` (critic finding 13): normalising hides a Gmsh change in a data crate's reader and alters `export.json` triangle order, for a case measured absent (row: Choose, add or reorder rows)
- 2026-10-06 headless: plan approved (row: Choose, add or reorder rows)
- 2026-10-06 headless: CR #267 accepted: `rumi-validate` depends on `rumi-predicates` (path, downward, no new external crate) so #254 calls `orient3d`; #254's Files gain its `Cargo.toml` and `README.md`, no new item (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-07 headless: backlog #268 into M1 (review M1 round 1, finding 1) (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-07 headless: backlog #269 into M1 (review M1 round 1, finding 2) (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-07 headless: CR #271 accepted (stale `rumi-mesh-gmsh` README after #269, not Core): work item #272 in M1 (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-07 headless: backlog #273 into M1 (review M1 round 2, finding 1) (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-07 headless: backlog #274 into M1 (review M1 round 2, finding 2) (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-07 headless: backlog #277 into M1 (review M1 round 3, finding 2) (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-07 headless: backlog #278 into M1 (review M1 round 3, finding 3) (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-07 headless: CR #276 (review M1 round 3, blocking) escalated: still blocking after round 2 (row: Security triggers, ..., disputes after two rounds)
- 2026-10-07 #279 (user): accept
- 2026-10-07 headless: CR #276 accepted (#279): work item #280 in M1, then review M1 round 4 (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-07 headless: #278 and #280 verified green but refused by the tests-touched pre-commit hook (rustdoc-only; test edited in `mod tests`); patch kept on #281, escalated (row: Security triggers, ..., Core `scripts/`)
- 2026-10-08 #281 (user): hook
- 2026-10-08 headless: #281 `hook` applied: work item #283 in M1 (Core `scripts/check-tests-touched.sh`, accepted by the user); #278 and #280 unblocked, After #283; their verified patch on #281 is re-applied after #283 (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-08 headless: review M1 round 4: 0 blocking. Its four backlog findings came after round 3, so they stay plain issues: #284 (test-module region has no end), #285 (`//` inside multi-line strings), #286 (no gate runs `scripts/tests/` until M3 #262), #287 (`workflow.md` TDD text; cure follow-up, the user's) (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-08 headless: M1 accepted. O1's oracle is `property`; its tests run unskipped and green; the full `scripts/check.sh` is green on 510a70d. No CI checks. M1 exercises only accepted ADRs (0007, 0009, 0010, 0011, 0014). `fixtures/step/` still has no E1-07 STEP (#132) (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-08 headless: CR #288 accepted (stale `rumi-validate` README Key types after #257, not Core): folded into #259, whose Files already list the README; no new item (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-08 headless: CR #289 (from #258), part 1 accepted: `rumi-validate` depends on `rumi-core` (path, downward, no new external crate, as CR #267) so #258 names `tolerance::COINCIDENT`; #258's Files gain `crates/rumi-validate/Cargo.toml` once part 2 is decided (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-08 headless: CR #289 part 2 escalated: wiring the M2 checks into `validate` changes the `ran()` and `sites` assertions of two M1 `mesh.rs` tests (ADR-0011) (row: Security triggers, ..., changing an oracle or acceptance test)
- 2026-10-08 #290 (user): update
- 2026-10-08 headless: #290 `update` applied: work item #291 (ADR-0021) in M2; #258 and #259 After #291, their Files gain the two M1 `mesh.rs` tests' edits and #258 `Cargo.toml` (CR #289 part 1); #258 unblocked. The user adds `tests-changed-approved` to PR #266 (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-08 headless: #291 and #260 done (1b3010d, 877bd73). #258's re-dispatch broke `rumi-mesh-gmsh` `invalid_mesh_display_caps_at_ten` (#269; twelve repeated tets now also fail conformity: 27 violations, not 12), outside ADR-0021: CR #292 escalated, #258 parked with its patch on #292; #259 waits, as it edits the same lists after #258 (row: Security triggers, ..., changing an oracle or acceptance test)
- 2026-10-08 #293 (user): setup
- 2026-10-08 headless: #293 `setup` applied: CR #292 accepted, work item #294 (ADR-0021 amendment) in M2; #258 After #294, its Files gain the setup of `rumi-mesh-gmsh`'s `invalid_mesh_display_caps_at_ten`; #258 unblocked, its patch on #292 re-applied (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-08 headless: #294, #258 and #259 done (da6af16, dd05c40, 4f3e0f0); `cargo test --workspace` 12 s before and after #258. #261 unskipped O2 green, O3 red: `quality.rs` `mesh_of`'s lone tet has untagged skin faces, which #258's watertightness reports. CR #295 escalated, #261 parked (row: Security triggers, ..., changing an oracle or acceptance test)
- 2026-10-08 #296 (user): setup
- 2026-10-08 headless: #296 `setup` applied: CR #295 accepted, work item #297 (ADR-0021 second amendment) in M2; #261 After #297, its Files gain `quality.rs` `mesh_of`'s setup; #261 unblocked (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-08 headless: #297 and #261 done (da13d13, bbf4296); review M2 round 1: 4 blocking, 2 backlog. CRs #298, #299, #301 accepted (stale docs and a proxy gate, no invariant): work items #304 (#301, #298) and #305 (#299) in M2. CR #300 (PR #266 lacks `tests-changed-approved`) is the user's, asked at wave end. Backlog #302 (coincident-node window quadratic on a plane; two fixes, not named) and #303 (temp dir; folds into #114/#212) stay plain issues (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-08 headless: #304 and #305 done (5b85749, 4ff0d54). CR #300 (PR #266 lacks `tests-changed-approved`) escalated as #306; review M2 round 2 waits on it (row: Security triggers, ..., changing an oracle or acceptance test)
- 2026-10-09 #306 (user): accept
- 2026-10-09 headless: CR #300 accepted (#306): no work item, the fix is the user's label on PR #266, which still reads `[]`; review M2 round 2 runs (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-09 headless: review M2 round 2: 1 blocking, 1 backlog. CR #307 accepted (stale `rumi-validate` README on when dihedrals run, not Core): work item #309 in M2 (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-09 headless: backlog #308 into M2 (review M2 round 2, finding 2) (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-09 headless: #309 and #308 done (b66db25, 14c8d05); review M2 round 3: 1 blocking (PR #266 still lacks `tests-changed-approved`, CR #300, not refiled), 2 backlog. Backlog #310 into M2; #311 (`Dihedral::degrees()` uncalled; drop or test, two fixes) stays a plain issue (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-09 headless: the label finding is still blocking after round 2: escalated as a dispute; M2 not ticked (row: Security triggers, ..., disputes after two rounds)
- 2026-10-09 #313 (user): labelled
- 2026-10-09 headless: #313 `labelled` applied: PR #266 carries `tests-changed-approved`; #310 done (02cd55b); review M2 round 4: 0 blocking, 0 backlog, 2 dropped in verification (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-09 headless: M2 accepted. O2's oracle is `property` and O3's is `closed-form` and `property`; their tests run unskipped and green; the full `scripts/check.sh` is green on 02cd55b. No CI checks (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-09 headless: #265 done (4382f95); review M3 round 1: 3 blocking, 5 backlog. CRs #314, #315, #316 accepted (inside M3's approved Files, no invariant): work items #317, #319, #318 in M3 (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-09 headless: backlog #320, #321, #322, #323 into M3 (review M3 round 1, findings 4, 5, 7, 8); #324 (who set `tests-changed-approved`; the actor check needs a design) stays a plain issue (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-09 headless: #317-#323 done (7db6d08, 8254da6, 2041843, 54a7a9f, 7f717a3, 0b71e89, dbb7bfe); #323 uses `xargs -r`, not `</dev/null`, which would replace the pipe (its Fix names both); Approach cell updated (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-09 headless: review M3 round 2: 0 blocking, 4 backlog. Backlog #325, #326 into M3 (findings 1, 4: small and named, in `check-immutable.sh`); #327 (expected values outside assertions; needs a design) and #328 (wrapped calls in the lint; fix unclear) stay plain issues (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-09 headless: #325, #326 done (8f2c244, 44fec86); review M3 round 3: 0 blocking, 5 backlog. Backlog #329, #330 into M3 (findings 1, 5: small and named); #331, #332, #333 (parser and fail-open hardening, multi-part) stay plain issues. #286 closes with the PR: the runner picks up `check-tests-touched-exempt.test.sh` (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-09 headless: #329, #330 done (19c45cb, 8d18509); review M3 round 4: 0 blocking, 1 backlog, nothing pulled in (after round 3): #334 stays a plain issue (row: Split, CR triage, commit order, wave dispatch)
- 2026-10-09 headless: M3 accepted. O4, O5 and O6's oracles are `spec`; `sh scripts/test-scripts.sh` runs their tests unskipped and green; the full `scripts/check.sh` is green. No CI checks. `fixtures/step/` has no E1-07 STEP yet, noted on #132 (row: Choose, add or reorder rows, milestone acceptance within the plan)
- 2026-10-09 headless: `CLAUDE.md` commands re-verified on 6b1088c: `core.hooksPath` is `.githooks`, `cargo-deny` 0.20.2, `uv` and the Gmsh venv present, `scripts/check.sh --fast` and the full `scripts/check.sh` (which runs `cargo test --workspace` and `scripts/test-scripts.sh`) green
- 2026-10-09 headless: plan done; roadmap row F marked done (row: Choose, add or reorder rows)
- 2026-10-09 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts)
