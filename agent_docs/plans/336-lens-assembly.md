# Plan #336: Lens assembly gate and face-map hardening

Status: done 2026-10-09
Branch: `plan/336-lens-assembly` PR: #343 Depends on: plan #252 Roadmap: `agent_docs/roadmap.md`, row G

## Problem

Row G was meant to run the thermal-structural chain on the Onshape lens assembly
(`fixtures/step/Cooke Triplet Barrel Demo.step`, E1-07) and hand the fields to phos-core. Two things block
that today. First, plan #252 left two gate scripts that fail open: `check-immutable.sh`
lets an edited expected value through (#327), and both it and `lint-predicates.sh` exit 0 when awk or grep
breaks (#333). `merge.sh` relies on those scripts. Second, the face-map path has gaps that only a real
assembly hits: a hand-typed point must match to 1e-6 mm (#91), and two solids whose names end alike merge
into one region (#93). This plan fixes both. The run itself moves to a new row, because the STEP as exported
cannot be meshed (Ground truth below). The user approved that split on #337 (Decisions).

## Ground truth (2026-10-09, headless)

Probed with the pinned Gmsh 4.15.2 Python API (`tools/oracle-gmsh/.venv`, `python3 -I`) on a copy of the STEP:

| Finding | Evidence |
| -- | -- |
| 5 volumes, named `Shapes/Lens 1`, `Shapes/Lens 3`, `Shapes/Image Plane`, `Shapes/Lens 2`, `Shapes/Barrel`; `region_name` gives `Lens 1` ... `Barrel` (spaces kept, no collision) | `getEntityName(3, t)` after `merge` and after `fragment` |
| The 40 `Curve N` products give no names: no entity of dim 0–2 is named. They come through as about 290 free curves (313 curves in all), which `Mesh.SaveAll = 1` would write as line elements | `getEntityName` on dims 0–2 empty; `getEntities(1)` |
| **Lens 2 does not mesh**, alone or with the others: `PLC Error: A segment and a facet intersect at point (4.99933, -0.00012, 8.69646)` (its rim edge, curve 11, against surface 12). It fails at `Mesh.MeshSizeMax` 2, 1, 0.3 and 0.2, with 2D algorithms 1, 2, 5, 6 and 8, with HXT 3D, with curvature sizing, with `Geometry.OCCFix*`, and with the free curves removed. `OCCSewFaces` gives 0 tets | per-part `mesh.generate(3)` trials |
| Barrel, Lens 1, Lens 3 and Image Plane each mesh alone (h = 1 mm: 29,690 / 3,581 / 2,200 / 7,651 tets) | same |
| **No lens shares a face with the barrel**: after `fragment` no surface has two volumes. Distances to the barrel are Lens 1 0.160 mm, Lens 3 0.0022 mm, Lens 2 0 (a line contact) | `occ.getDistance`, `getAdjacencies` |
| Image Plane is a 0.1 mm × r 18.2 mm disc at z = 60.2 mm, 41 mm beyond the barrel: an optical reference, not a part | bounding box |

So the file does not meet #132's ask ("the assembly as bonded solids"). With no bond, the lenses float: the
structural solve is singular without a mount on every lens, and no heat flows between lens and barrel. Lens 2
fails before any of that, also after `occ.healShapes()`. Fixing it is a re-export in Onshape (the human's), so this draft
proposes moving the run to a new row after this one (Decisions). The probe and its output are posted on #132.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `check-immutable.sh` fails an edited expected value whose assertion is unchanged | Given a scratch repo with `*.rs diff=rust` in `.gitattributes`, whose `crates/a/tests/w.rs` has `let want = 300.0;` above an unchanged `assert!((t - want).abs() <= TOL);`, and whose `crates/a/src/v.rs` test module has a multi-line `let want = "..."` read by an unchanged `assert_eq!`; when either literal is edited, then the script exits 1, naming `<file>:<line> expected value`; when the binding only moves, when a literal no assertion reads is edited, or when a non-literal `let` an assertion reads is rewritten (`let root = ...`, `let e = f().unwrap_err();`), then it exits 0 | `spec` ADR-0011 ("an existing ... expected value") and #327's scratch-repo evidence | `scripts/tests/check-immutable-expected.test.sh` |
| O2 | Both gate scripts fail closed when their text tools break | Given a stub `awk` first on `PATH` that exits 2, and an edited assertion; when `check-immutable.sh` runs, then it exits non-zero and prints the stub's error. Given a stub `grep` that exits 2; when `lint-predicates.sh` runs on a clean tree, then it exits non-zero | `spec` #333 (the failure it reproduced) | `scripts/tests/gate-fails-closed.test.sh` |
| O3 | A hand-typed face-map point names its face, and a re-opened run keeps its face names | Given a copy of `two_slab.step` with `{"glass:top": [5, 5, 50.0001]}` beside it; when `mesh_step` runs, then `boundary` has `glass:top` and every node of its triangles has z = 50 mm within `COINCIDENT`. With `[5, 5, 50.01]` it fails, naming `glass:top` and "0 surfaces". `open_mesh` on a `two_slab` run with its map gives `glass:top` and `metal:bottom` (#118) | `closed-form` the two-slab geometry (`fixtures/README.md`: the top face is z = 50 mm; 0.01 mm is beyond the new tolerance) | `crates/rumi-mesh-gmsh/tests/face_map_hardening.rs::typed_point_names_the_top_face` |
| O4 | Two solids whose names end alike are an error, not one merged region | Given a run directory holding a `two_slab` run's `mesh.msh` and a `names.json` that names its two volumes `Shapes/a/1/lens` and `Shapes/b/2/lens`; when `open_mesh` reads it, then it errors and the message holds both raw names | `spec` #93 (a silent merge gives both solids one material) | `crates/rumi-mesh-gmsh/tests/face_map_hardening.rs::regions_ending_alike_are_an_error_naming_both` |
| O5 | A broken Gmsh run names its cause | Given an empty directory; when `open_mesh` reads it, then the error names `mesh.msh` and the directory. Given a `python3` wrapper (the `python_in_locale` pattern, `crates/rumi-mesh-gmsh/src/lib.rs:745`) that runs `-c` from a directory holding a `gmsh.py` that prints `0.0.0`; when `mesh_step_with` meshes `bar.step` through it, then it succeeds (the pinned Gmsh is the one that ran) | `spec` #119, #108 | `face_map_hardening.rs::open_mesh_names_the_missing_file`, `crates/rumi-mesh-gmsh/src/lib.rs::tests::gmsh_py_beside_the_caller_does_not_shadow_the_pin` |
| O7 | The gate's parsers hold on the forms the #252 review reproduced | Given each scratch case: a test file path with a space or `é`, a `-- (` line inside a string literal, `diff.suppressBlankEmpty=true`, a `'"'` char literal inside a multi-line assertion; when the case's assertion is edited, then `check-immutable.sh` exits 1 naming the right line. Given a rustfmt-wrapped `orient(` call compared on its `) < 0.0` line, `lint-predicates.sh` exits 1. Given `pub fn` appended after `mod tests { }`, `check-tests-touched.sh` fails | `spec` #331, #332, #334, #328, #284 (each issue's scratch-repo evidence) | the new cases in `scripts/tests/check-immutable.test.sh`, `lint-predicates.test.sh`, `check-tests-touched-exempt.test.sh` |
| O6 | Tests leave no run directories in `$TMPDIR` | Given the tree; when the script test greps every `.rs` under `crates/`, then nothing calls `std::env::temp_dir()`. Unit tests root under `target/tmp` (`concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp")`) and integration tests under `CARGO_TARGET_TMPDIR`, both removed by `cargo clean` | `spec` #212 (5238 stale `rumi-mesh-gmsh-*` dirs counted) | `scripts/tests/no-temp-dir-roots.test.sh` |

## Non-goals

- The run on the Onshape STEP, E1-07's agent half (`<stem>.faces.json`, `fixtures/README.md` face-tag
  expectations), E0-05, phos-core reading the export, #130 and the #94 re-weigh: next plan, the new roadmap
  row "Lens assembly run". It waits on a re-export that meshes and bonds (Ground truth; asked on #132).
- `mesh.py` dropping free curves or a reference solid (`Image Plane`): the next row decides it on the
  re-exported file. The re-export may leave both out.
- Contact or gap bonding between lens and barrel: not in v1. ADR-0014 ends at bonded parts on one mesh.
- #324 (who set `tests-changed-approved`): the actor check needs a design (which login is the human's;
  the agent's `gh` is `agdevit`). Matching on label names alone is too small to be worth an item.
- #153, #154 (test-helper duplication, P3): no outcome needs them, and each rewrites existing test bodies (ADR-0011 review). They stay open for the next plan that touches those tests.
- #302 (the quadratic coincident-node check): it only matters once a lens mesh exists (next row).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #333 | absorb | M1, reused |
| #327 | absorb | M1, reused |
| #331 | absorb | M1, reused (with #332) |
| #332 | absorb | M1, in #331's item |
| #334 | absorb | M1, reused |
| #328 | absorb | M1, reused |
| #284 | absorb | M1, reused (with #285) |
| #285 | absorb | M1, in #284's item (the header sentence) |
| #91 | absorb | M2, reused |
| #93 | absorb | M2, reused |
| #108 | absorb | M2, reused |
| #119 | absorb | M2, reused (with #145) |
| #145 | absorb | M2, in #119's item (rustdoc sentence: defence in depth) |
| #114 | absorb | M2, reused (with #303) |
| #303 | absorb | M2, in #114's item |
| #212 | absorb | M2, its `rumi-thermal` and `rumi-jobs` half is a new item, and its `rumi-mesh-gmsh` half is #114's |
| #118 | absorb | M2, reused |
| #153, #154 | related | Non-goals |
| #132 | related | E1-07: the re-export; next row |
| #130, #94 | related | next row (phos-core reads the export) |
| #302 | related | next row (measured on the lens mesh) |
| #324 | related | Non-goals |
| #287 | related | cure's managed `workflow.md` |
| #44, #79, #81, #87, #223, #225, #226, #235, #236, #241, #242, #270, #275, #311, #35, #36, #37 | related | roadmap deferrals keep their conditions |

## Constraints and assumptions

- `scripts/`, `agent_docs/oracles/` and `rumi-core::tolerance` are Core: the items below list them, so they
  are approved with the plan.
- Tests are immutable (ADR-0011). Only #118's item and the temp-dir items touch existing tests. They add
  assertions and rewrite set-up lines (`let root = std::env::temp_dir()...`). O1 protects only a `let` whose right-hand side is a literal
  (number, string, raw or multi-line string, `true`/`false`, an array or tuple of literals), so those rewrites pass
  (critic finding 1: a name-only rule would trip `crates/rumi-mesh-gmsh/src/lib.rs:870-881` and `crates/rumi-jobs/src/lib.rs:131`). No assertion is removed.
- Without a diff driver, git's function context for an indented `fn` in a `src` test module runs from `mod tests {` to the
  end of the file. `*.rs diff=rust` in a new `.gitattributes` gives one function per hunk (critic finding 2).
- `xargs` exits 123 whenever any grep returns 1, so `lint-predicates.sh` cannot tell no-match from a broken grep
  through it. #333's fix drops `xargs` (critic finding 3).
- New Rust and shell test files carry their `oracle:` line from the Outcomes table, or `check-tests-touched.sh` refuses the commit.
- The skip and ignore reasons cite the milestone's unskip item, whose number exists once the issues are created.
- The new probe tolerance must stay below half the smallest gap between two faces a point could hit. On the
  Onshape STEP that is Lens 3 to the barrel, 0.0022 mm, so 1e-3 mm still tells them apart. The constant's
  justification records it.
- `python3 -I` keeps a venv's site-packages (it comes from `pyvenv.cfg`, not the environment), so the pin
  check still passes (#108).
- `check-tests-touched.sh` is this repo's copy. The `workflow.md` text about its exemptions is cure's (#287).

## Decisions

- Relies on ADR-0002, 0005, 0007, 0010, 0011, 0021. No new ADR. #327 extends `check-immutable.sh` to
  the kind ADR-0011 already names ("expected value"), and #93's rule (error, not a full-path fallback) is
  inside the protocol doc.
- Row split, decided by the user on #337 ("split"; it removes the third clause of row G's exit criterion: "deviating from this roadmap",
  Decision rights; critic finding 6). G keeps its first two milestones. The run, E1-07's agent half, E0-05,
  phos-core reading the export, #130 and #94 move to a new row "Lens assembly run" after G, with a kill criterion:
  if the re-export has not landed when G ends, ask the user. The plan's publish commit applies it to
  `agent_docs/roadmap.md` (row G's scope and exit criterion, the new row, the kill-criteria row, the Change log).
- Core changes, approved with the plan: `scripts/check-immutable.sh`, `scripts/lint-predicates.sh`,
  `scripts/check-tests-touched.sh` and their `scripts/tests/`, and a new `.gitattributes` (`*.rs diff=rust`, which drives the gate's
  function context). `tools/oracle-gmsh/README.md` (`python3 -I`). Also `crates/rumi-core/src/tolerance.rs` (a new
  `PROBE` distance constant) and `agent_docs/oracles/gmsh.md` (protocol v4: `params.json` key `probe_mm`,
  `python3 -I`, the region rule).

## Milestones

### M1: the gate fails closed ✅ done 2026-10-09 GitHub: `P336 M1: the gate fails closed`

Demo: `scripts/test-scripts.sh`. It shows `check-immutable-expected: pass` and `gate-fails-closed: pass`, and every
existing script test still passes. Proves: O1, O2, O7 (O7's cases print among `check-immutable`, `lint-predicates` and `check-tests-touched-exempt: pass`)

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #338 | O1, O2 acceptance tests, skipped (exit 77, `skip: #339: ...` unless `INCLUDE_IGNORED`) | forced (`workflow.md`, TDD: the first item writes them skipped; `scripts/test-scripts.sh` header gives the skip form) | `scripts/tests/check-immutable-expected.test.sh`, `scripts/tests/gate-fails-closed.test.sh` | both skip; both fail under `scripts/test-scripts.sh --include-ignored` | none |
| #333 reuse | Fail closed: `check-immutable.sh` writes each awk's output to its own file under `$tmp` and exits 1 on a non-zero status. `lint-predicates.sh` drops `xargs`: `find ... -exec grep ... {} +` per pass, and a status above 1 exits with it, stderr kept | per-stage status checks because POSIX `sh` has no `pipefail` (the scripts are `#!/usr/bin/env sh`) and `xargs` maps grep's 1 and 2 both to 123 (Constraints); considered `set -o pipefail`, ruled out because dash has it only from 0.5.11 and the scripts stay POSIX | `scripts/check-immutable.sh`, `scripts/lint-predicates.sh` | `gate-fails-closed.test.sh` with `INCLUDE_IGNORED=1` | first |
| #327 reuse | An expected value is protected: a removed `let <name> = <literal>` line (with its continuation lines to the closing `;`) fails when an assertion in the same function hunk reads `<name>` (identifier-bounded match). A move passes, as before. `.gitattributes` gets `*.rs diff=rust` so a hunk is one function | literal right-hand side and name match because ADR-0011 protects expected values, and `-W` already carries the assertion that reads them, while set-up `let`s stay free (Constraints); considered every removed line in `crates/*/tests/*.rs` (#327's option), ruled out because it fails this plan's set-up rewrites and misses `src` test modules (`crates/rumi-mesh/src/vtk.rs:87`); considered any `let` an assertion reads, ruled out by critic finding 1 | `scripts/check-immutable.sh`, `.gitattributes` (+ `agent_docs/testing/README.md`, Immutability: "a literal expected value an unchanged assertion reads") | `check-immutable-expected.test.sh` with `INCLUDE_IGNORED=1`; existing `check-immutable.test.sh` green | #333 |
| #331 reuse | Diff headers and paths: `git -c core.quotePath=false -c diff.suppressBlankEmpty=false diff`, strip a trailing tab from the name, and fail closed (report the hunk) on a name that still starts with `"`. `---`/`+++` count as headers only between `diff --git` and the first `@@` (#332) | git's own flags because they remove the quoting and blank-line forms at the source; considered unquoting C-escapes in awk, ruled out because `quotePath=false` makes git emit the raw bytes | `scripts/check-immutable.sh`, `scripts/tests/check-immutable.test.sh` (new cases: `my test.rs`, `é.rs`, a `-- (` string line, `suppressBlankEmpty=true`) | the four new cases in `check-immutable.test.sh` | #327 |
| #334 reuse | Strip char literals before string literals, so `'"'` no longer pairs with a real `"` | the two `gsub`s swapped, as #334 names it; considered a character-by-character lexer in awk, ruled out because the swap closes the reproduced case and no other form is known | `scripts/check-immutable.sh`, `scripts/tests/check-immutable.test.sh` (new `'"'` case) | `check-immutable.test.sh` `'"'` case | #331 |
| #328 reuse | `lint-predicates.sh` flags a rustfmt-wrapped call whose comparison is on its closing `) <op> <num or CONST>` line, when the call's opening line names an orientation quantity | one awk program run by `find -exec ... {} +` (status checked, as #333) because the opening and closing lines are separate; considered recording the limit in the header only, ruled out because the next `orient` call rustfmt wraps would pass the lint silently | `scripts/lint-predicates.sh`, `scripts/tests/lint-predicates.test.sh` (new wrapped case) | `lint-predicates.test.sh` wrapped case | #333 |
| #284 reuse | `check-tests-touched.sh`: a hunk counts as test-module code only between the module line and its closing column-0 `}`. The header says that the comment-only exemption is line-based and that a `//` line inside a multi-line string passes (#285, accepted) | the end bound because #284 reproduced production code after the module passing; considered tracking open strings for #285, ruled out because no such string exists and the header records the risk (#285's cheap option) | `scripts/check-tests-touched.sh`, `scripts/tests/check-tests-touched-exempt.test.sh` (case 7) | case 7 "fn appended after mod tests fails" | first |
| #339 | Unskip O1, O2 | forced (`workflow.md`, TDD: the last item unskips them) | the two acceptance test files | `scripts/test-scripts.sh` all pass | all above |
| #348 | (CR #347, review M1 round 1 finding 1) `lint-predicates.sh` runs the wrapped-call awk straight from `find -exec awk ... {} + || exit 2`, no `sh -c` wrapper | awk exits non-zero only on an error and `find -exec {} +` passes it on, so the wrapper adds nothing (reviewer's scratch run: tests green, stub awk exits 2); considered keeping it, ruled out because the Approach cell of #328 gives no reason for it | `scripts/lint-predicates.sh` | `lint-predicates.test.sh`, `gate-fails-closed.test.sh` stay green | none |
| #351 | (review M1 round 1 finding 2) `check-immutable.sh` passes `--text` to its `git diff -W`, so `*.rs -diff` in `.gitattributes` cannot hide an edit | `--text` because it forces git's text diff whatever the attributes say; considered refusing a `-diff` attribute, ruled out because `--text` is one flag and covers `binary` too | `scripts/check-immutable.sh`, `scripts/tests/check-immutable.test.sh` (new `*.rs -diff` case) | the new case | none |
| #352 | (review M1 round 1 finding 3) `islit` strips a trailing `// comment` after the `;`, so `let want = 300.0; // K` is protected | the finding's `sub` because it is the smallest change that closes the reproduced case; considered a general comment strip, ruled out because `letscan` already strips strings first | `scripts/check-immutable.sh`, `scripts/tests/check-immutable-expected.test.sh` (new case) | the new case | #351 |
| #353 | (review M1 round 1 finding 4) `letscan` strips char literals before string literals, as `track()` does since #334 | the same `gsub` as #334 because it is the same bug class; considered a shared awk function, ruled out because the two passes run in separate programs | `scripts/check-immutable.sh`, `scripts/tests/check-immutable-expected.test.sh` (new case) | the new case | #352 |
| #354 | (review M1 round 1 finding 7) `gate-fails-closed.test.sh` also stubs `awk` for `lint-predicates.sh` (the #328 pass) | a regression test because the behaviour holds today and nothing pins it | `scripts/tests/gate-fails-closed.test.sh` | the new case | #348 |
| #355 | (review M1 round 2 finding 1) `check-immutable.sh` passes `--no-textconv` next to `--text`, so a `diff.rust.textconv` in the local git config cannot hide an edit | `--no-textconv` because, like `--text` (#351), it removes the attribute route at git's own flag; considered refusing a configured textconv, ruled out because the flag is one word and covers every driver | `scripts/check-immutable.sh`, `scripts/tests/check-immutable.test.sh` (new textconv case) | the new case | none |
| #356 | (review M1 round 2 finding 2) `letscan` strips a trailing `// comment` after the string and char strips, so a `"` in a comment no longer leaves a `let` open | the finding's `sub` because it is #352's strip applied where #353's bug class still reaches; considered also stripping comments inside `islit`'s multi-line `let`s, ruled out because no such form exists in the tree (plain issue #358) | `scripts/check-immutable.sh`, `scripts/tests/check-immutable-expected.test.sh` (new case) | the new case | #355 |
| #357 | (review M1 round 2 finding 3) The comment at `lint-predicates.sh:40-42` says only the grep passes use the wrapper; awk runs directly since #348 | comment only because the code is right and the comment describes it as it was before #348; considered leaving it, ruled out because it is the only description of the fail-closed passes | `scripts/lint-predicates.sh` | `lint-predicates.test.sh`, `gate-fails-closed.test.sh` stay green | none |
| #359 | (review M1 round 3 finding 1) `check-immutable.sh` pins `diff.rust.xfuncname` with `-c` on its `git diff`, so a local `diff.rust.funcname`/`xfuncname` cannot shrink `-W`'s context | `-c` because git reads it after the local config, as `--no-textconv` (#355) closes the textconv route at the command line; considered refusing a configured funcname, ruled out because one `-c` covers both keys; the pattern is written from Rust's grammar, not copied from git (GPL, ADR-0002) | `scripts/check-immutable.sh`, `scripts/tests/check-immutable.test.sh` (new funcname case) | the new case | none |
| #360 | (review M1 round 3 finding 2) The raw-string strip at `check-immutable.sh:49,75` spans inner quotes: `r#"([^"]\|"[^#])*"#` then `r"[^"]*"` | the finding's two `gsub`s because they close the reproduced cases, including #356's fail-open one; considered a character lexer in awk, ruled out as for #334 | `scripts/check-immutable.sh`, `scripts/tests/check-immutable-expected.test.sh` (two new cases) | the new cases | #359 |
| #361 | (review M1 round 3 finding 3) `lint-predicates.sh`'s wrapped-call pass flags a closing `).signum()`, `).is_sign_*()` or `).abs() <` line, as the one-line pattern does | `cl` gains the one-line pattern's alternative because the two passes should catch the same forms; considered leaving it, ruled out because the next wrapped `.signum()` would pass silently | `scripts/lint-predicates.sh`, `scripts/tests/lint-predicates.test.sh` (new wrapped `.signum()` case) | the new case | none |

### M2: face-map hardening ✅ done 2026-10-09 GitHub: `P336 M2: face-map hardening`

Demo: `cargo test -p rumi-mesh-gmsh --test face_map_hardening -- --nocapture` passes and prints the `names.json names: [...]` line
(as `crates/rumi-mesh-gmsh/src/lib.rs:817` does), with `glass:top` from the typed `50.0001` point. The two `.../lens` volumes fail, naming both. `scripts/test-scripts.sh` shows
`no-temp-dir-roots: pass`. Proves: O3, O4, O5, O6

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #340 | O3–O6 acceptance tests, skipped (`#[ignore = "#342: ..."]`, the script exits 77) | forced (`workflow.md`, TDD) | `crates/rumi-mesh-gmsh/tests/face_map_hardening.rs`, `scripts/tests/no-temp-dir-roots.test.sh` (+ `agent_docs/knowledge/11-quirks.md`: the Onshape STEP probe, Ground truth) | all skipped; each fails under `--include-ignored` | M1 |
| #91 reuse | `rumi_core::tolerance::PROBE`: a distance of 1e-3 mm for a hand-entered face-map point. Its justification: typed decimals, and below half the 0.0022 mm lens-to-barrel gap. `mesh_step` passes it as `params.json` `probe_mm`, and `mesh.py` matches within it | a new constant because `COINCIDENT` is justified for Gmsh's 16-digit coordinates, not typed points (#91); considered raising `COINCIDENT`, ruled out because `rumi-validate`'s coincident-node check uses it | `crates/rumi-core/src/tolerance.rs`, `crates/rumi-mesh-gmsh/src/lib.rs` (+ `src/mesh.py` (its docstring: protocol v4, `probe_mm`), `agent_docs/oracles/gmsh.md` (protocol v4), `crates/rumi-mesh-gmsh/README.md`) | `typed_point_names_the_top_face` (still ignored, run with `--include-ignored`); a unit test that `PROBE` is under half of 0.0022 mm | first |
| #93 reuse | `open_mesh` errors when two different raw volume names give the same region, naming both. A new `Error::RegionName { detail }` (`#[non_exhaustive]`, so not breaking) | an error because a full-path fallback names regions by Onshape's per-export instance ids, so a materials map keyed by region would break silently on the next export; considered the fallback, ruled out for that reason (the real STEP has flat, distinct names, Ground truth) | `crates/rumi-mesh-gmsh/src/lib.rs` (+ `agent_docs/oracles/gmsh.md` step 5) | `regions_ending_alike_are_an_error_naming_both` (via `--include-ignored`); unit test on the region map | #91 |
| #108 reuse | `check_version` runs `python3 -I -c ...` and the run runs `python3 -I mesh.py` | `-I` because it drops the cwd and `PYTHON*` variables from `sys.path` and keeps the venv's site-packages (Constraints); considered `-P` (cwd only), ruled out because `PYTHONPATH` can shadow too | `crates/rumi-mesh-gmsh/src/lib.rs` (+ `agent_docs/oracles/gmsh.md` steps 1 and 3, `tools/oracle-gmsh/README.md`, `agent_docs/knowledge/11-quirks.md`: `-I` keeps a venv's site-packages) | unit `gmsh_py_beside_the_caller_does_not_shadow_the_pin`, through a `python3` wrapper as `python_in_locale` does (no process cwd change) | #93 |
| #119 reuse | `open_mesh`'s reads of `mesh.msh` and `names.json` name the path in their error. The rustdoc says the client-side `gmsh:<id>` check is defence in depth for a run directory this `mesh.py` did not write (#145) | the path wrapped into the `io::Error` text because `Error::Io` is shared with `mesh_step`'s writes, which already know their path; considered a new variant, ruled out because it adds API for a message | `crates/rumi-mesh-gmsh/src/lib.rs` | `open_mesh_names_the_missing_file` (via `--include-ignored`) | #108 |
| #114 reuse | `rumi-mesh-gmsh` unit tests root their runs under `target/tmp` (`concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp")`), and `tests/validated_meshes.rs` under `CARGO_TARGET_TMPDIR` (#303), so `cargo clean` removes them and `$TMPDIR` gets nothing | under `target/` because #114 and #212 name it and `CARGO_TARGET_TMPDIR` exists only for integration tests; considered a drop guard, ruled out because it still calls `temp_dir()` and needs a copy per crate (critic finding 4); considered `tempfile`, a new dependency (the user's) | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/tests/validated_meshes.rs` | `no-temp-dir-roots.test.sh` (via `INCLUDE_IGNORED=1`) passes for this crate; the crate's tests green | #119 |
| #341 | `rumi-thermal` and `rumi-jobs` unit tests root under `target/tmp` too (#212's other half) | the same one-line root as #114 because it is the same pattern; considered a shared helper crate, ruled out because the change is one expression per site | `crates/rumi-thermal/src/lib.rs`, `crates/rumi-jobs/src/lib.rs` | `no-temp-dir-roots.test.sh` (via `INCLUDE_IGNORED=1`) passes for the whole tree | #114 |
| #118 reuse | `open_mesh_reads_a_run_with_its_names` also asserts that `opened.boundary` holds `glass:top` and `metal:bottom` (the tautology stays, ADR-0011) | added assertions because removing one needs the ADR-0011 process; considered dropping the tautology, ruled out for that reason | `crates/rumi-mesh-gmsh/src/lib.rs` | the two new assertions | #114 |
| #342 | Unskip O3–O6. `typed_point_names_the_top_face`'s map also names `metal:bottom` at (5, 5, 0) mm (`fixtures/two_slab.faces.json`), so its re-open assertion (line 68) can hold | forced (`workflow.md`, TDD); the map gains the point because the test asserts `metal:bottom` survives a re-open (O3, #118) but its map named only `glass:top` (found by #91's worker); considered dropping the assertion, ruled out because O3 names both faces | the three acceptance test files | O3–O6 green in `scripts/check.sh` | all above |
| #372 | (CR #366, review M2 round 1 finding 1) The `mesh.py` docstring, the crate README's Key types and the `GmshFailed` and `mesh_step` rustdocs say `python3 -I mesh.py`, as #108 runs it | the finding's text at all four sites because #108 changed the command and protocol v4 names it; considered pointing the four at `agent_docs/oracles/gmsh.md`, ruled out because each states the command in a sentence that would then read wrong | `crates/rumi-mesh-gmsh/src/mesh.py`, `crates/rumi-mesh-gmsh/README.md`, `crates/rumi-mesh-gmsh/src/lib.rs` | `grep -rn 'python3 mesh.py' crates/rumi-mesh-gmsh` finds nothing; the crate's tests stay green | none |
| #371 | (review M2 round 1 finding 2) The `open_mesh` and `mesh_step` rustdocs and the README's `open_mesh` bullet say that two solids with different names whose last `/` component is equal are `Error::RegionName`, naming both | one sentence per site because `mesh_step` passes the error through unchanged and CLAUDE.md asks the README to follow a key-type change; considered documenting it on the variant only, ruled out because a caller reads the function's error list | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/README.md` | rustdoc `-D warnings` in `scripts/check.sh` stays green | #372 |
| #367 | (review M2 round 1 finding 6) `region_map` returns `Error::RegionName` for a named solid whose region starts with `gmsh:`, so it cannot merge with unnamed volume n | the finding's `starts_with("gmsh:")` check because unnamed volumes are named `gmsh:<n>` (#93's failure class); considered renaming unnamed volumes, ruled out because `gmsh:<id>` is the protocol's name for them | `crates/rumi-mesh-gmsh/src/lib.rs` | a unit case on `region_map` with a solid named `.../gmsh:2` | #371 |
| #375 | (review M2 round 2 finding 2) The `gmsh:` region error says the name is one "which rumi keeps for unnamed volumes (`gmsh:<volume tag>`)", not that Gmsh reserves it | the finding's wording because rumi's protocol forms `gmsh:<tag>` (gmsh.md step 5), not Gmsh; considered dropping the clause, ruled out because it tells the user why to rename the part | `crates/rumi-mesh-gmsh/src/lib.rs` | new unit test `region_map_gmsh_error_names_who_keeps_the_name` (see Change log) | #367 |
| #374 | (CR #373, review M2 round 2 finding 1) The `Error::RegionName` variant and field docs, the `mesh_step` and `open_mesh` rustdocs, the crate README's `open_mesh` bullet and `gmsh.md` protocol v4 step 5 also name #367's case: a named solid whose region starts with `gmsh:` | one clause per site because #367 added a second case to every list of when the variant is returned; considered one sentence on the variant only, ruled out as for #371 | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/README.md`, `agent_docs/oracles/gmsh.md` (Core, approved with the plan for the region rule) | rustdoc `-D warnings` in `scripts/check.sh` stays green | #375 |
| #376 | (review M2 round 3 finding 2) `region_map` returns `Error::RegionName` naming the volume and both regions when a dim-3 tag appears twice in `names.json` with different regions | the finding's `insert` check because the dim-2 loop already refuses a repeated tag (`FaceMap`) and `open_mesh`'s client checks are defence in depth (#145); considered leaving it to `mesh.py`, ruled out because a run directory this `mesh.py` did not write is the case the checks exist for | `crates/rumi-mesh-gmsh/src/lib.rs` | a new `region_map` unit test with a repeated dim-3 tag | #374 |
| #377 | (review M2 round 3 finding 1) `gmsh.md` protocol v4 step 5 and the `open_mesh` rustdoc say that solids with the same raw name (instances of one part, or distinct parts a flat export names alike) share one region | a sentence, not an error, because an error would also reject two instances of one part, which share a material legitimately (the finding); considered the error, ruled out for that reason | `agent_docs/oracles/gmsh.md` (Core, approved with the plan for the region rule), `crates/rumi-mesh-gmsh/src/lib.rs` | rustdoc `-D warnings` in `scripts/check.sh` stays green | #376 |
| #378 | (review M2 round 3 finding 3) The `Error::Io` variant doc also names `open_mesh`'s reads of `mesh.msh` and `names.json` | the finding's sentence because #119 made those reads `Io` with the file named; considered leaving the doc, ruled out because the variant doc is where a caller looks | `crates/rumi-mesh-gmsh/src/lib.rs` | rustdoc `-D warnings` in `scripts/check.sh` stays green | #377 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| O1's name match misses an expected value that an assertion reads through a helper (`check(want)`) | an edit passes | the test pins the two forms #327 found. A helper form becomes a backlog finding at review, not a guess |
| O1's rule fails a legitimate test refactor in this plan | an item stops for a label | Constraints: only literal `let`s are protected, and the M2 items rewrite none. A worker that hits one returns a CR |
| `python3 -I` breaks the pin check on a non-venv layout | Gmsh tests fail | Constraints. The full gate runs every Gmsh test |
| The re-export never lands | R3 stalls after G | the new row's kill criterion asks the user when G ends |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-09 headless: Gmsh probe of the Onshape STEP (Ground truth): Lens 2 does not mesh and no lens bonds to the barrel. Proposed: split row G, moving the run to a new row "Lens assembly run". That removes a clause of G's exit criterion, so it is escalated (row: Security triggers, superseding an ADR, deviating from this roadmap, ...: user). The probe is posted on #132.
- 2026-10-09 headless: #93's rule is an error, not a full-path fallback, picked on the real STEP's flat names (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-09 headless: #324 stays open: the actor check needs a design. #302 waits for a lens mesh (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-09 headless: critic (claude-fable-5-1) applied: finding 1 (O1 protects literal `let`s only), 2 (`.gitattributes` `*.rs diff=rust`, Core), 3 (`lint-predicates.sh` drops `xargs`), 4 (`target/tmp` roots, no guard), 5 (#108's test through a `python3` wrapper, no extra binary), 6 (the row split is the user's: escalated), 7 (probe posted on #132, `healShapes` tried: still fails), 8 (O7 for the parser hardening; #153, #154 cut to Non-goals), 9 (`tools/oracle-gmsh/README.md`, `mesh.py` docstring), 10 (`11-quirks.md`), 12 (oracle lines, skip reasons), 14 (M2 demo prints the names line). Rejected: finding 11 (a shared harness for the scratch repos), because it rewrites `check-immutable.test.sh`, an existing test, for a 36-line copy.
- 2026-10-09 #337 (user): split
- 2026-10-09 headless: approved with the critic's findings applied as logged above; no Approach cell contested. #324, #153, #154 and the `rumi-validate` temp-dir site, named in row G's scope, are cut to Non-goals or covered by #114's #303 half (row: Choose, add or reorder rows; milestone acceptance within the plan). Issues #338–#342 created; milestones P336 M1, P336 M2.
- 2026-10-09 #346 (user): accept
- 2026-10-09 headless: CR #345 accepted through #346: the CR grants #339's own edit (delete the 4-line skip guard in each acceptance test), so no new work item; #339 is unblocked and re-dispatched with CR #345 and its decision (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-09 headless: review M1 round 1 (1 blocking, 6 backlog). Finding 1 filed as CR #347 and accepted: it keeps every invariant and touches `scripts/lint-predicates.sh`, already approved with the plan; work item #348 (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-09 headless: backlog #351, #352, #353, #354 into M1 (review findings 2, 3, 4, 7: small, named, in files M1 changed) (row: Choose, add or reorder rows; scope inside the row). Findings 5 and 6 stay plain issues #349 and #350.
- 2026-10-09 headless: review M1 round 2 (0 blocking, 3 backlog). Backlog #355, #356, #357 into M1 (findings 1, 2, 3: small, named, in files M1 changed); the `islit` part of finding 2 stays plain issue #358 (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-09 headless: review M1 round 3 (0 blocking, 3 backlog). Backlog #359, #360, #361 into M1 (findings 1, 2, 3: small, named, in files M1 changed; finding 2 is a fail-open regression from #356) (row: Choose, add or reorder rows; scope inside the row). M1 is reviewed again once they land.
- 2026-10-09 headless: review M1 round 4: 0 blocking. Its four backlog findings came after round 3, so they stay plain issues: #362 (rustfmt's split `.signum()` chain), #363 (raw string ending in `"`), #364 (another diff driver for `*.rs`), #365 (nested `fn` ends the `-W` hunk) (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-09 headless: M1 accepted. The oracles of O1, O2 and O7 are all `spec`; their tests run unskipped and green; the full `scripts/check.sh` is green on d996f6d. No CI checks. M1 exercises no `proposed` ADR (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-09 headless: #91's worker found `face_map_hardening.rs:68` asserts `metal:bottom` after a re-open while the test's map names only `glass:top`. The fix (add the `metal:bottom` point to that map) goes into #342, which owns the file; the test was added on this branch, so no ADR-0011 change (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-09 headless: review M2 round 1 (1 blocking, 5 backlog). Finding 1 filed as CR #366 and accepted: it keeps every invariant and fixes docs in `crates/rumi-mesh-gmsh`, which M2 already changed; work item #372 (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-09 headless: backlog #371 and #367 into M2 (findings 2 and 6: small, named, in `crates/rumi-mesh-gmsh/src/lib.rs`, which M2 changed). Findings 3, 4 and 5 stay plain issues #368, #369 and #370 (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-09 headless: #372 gained a unit test pinning the `mesh.py` docstring to `python3 -I mesh.py`, because `check-tests-touched.sh` exempts only `//` comment lines and refused the docstring edit (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-09 headless: review M2 round 2 (1 blocking, 1 backlog). Finding 1 filed as CR #373 and accepted: the docs #367's new case left stale, including `gmsh.md`'s region rule, which the plan's Decisions approve; work item #374. Backlog #375 into M2 (finding 2: small, named, in `lib.rs`) (row: Choose, add or reorder rows; scope inside the row). M2 is reviewed again (round 3) once they land; a blocking finding there is escalated as a dispute.
- 2026-10-09 headless: #375's test is a new `#[test]` fn, not an assertion added to `region_map_rejects_a_solid_named_like_an_unnamed_volume`: `check-tests-touched.sh` refused the code change with only an added assertion (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-09 headless: review M2 round 3 (0 blocking, 3 backlog). Backlog #376, #377, #378 into M2 (findings 2, 1, 3: small, named, in `lib.rs` and the region rule M2 changed; round 3, as in M1) (row: Choose, add or reorder rows; scope inside the row). M2 is reviewed again once they land; that round's backlog stays plain issues.
- 2026-10-09 headless: review M2 round 4: 0 blocking. Its one backlog finding came after round 3, so it stays plain issue #379 (re-wrap two doc lines) (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-09 headless: M2 accepted. The oracles of O3–O6 are `closed-form` and `spec`; their tests run unskipped and green; the full `scripts/check.sh` is green on 7f51ea4. No CI checks. M2 exercises no `proposed` ADR (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-10-09 headless: `CLAUDE.md` commands re-verified on 66a7cca: `core.hooksPath` is `.githooks`, `cargo-deny` 0.20.2, `uv` and the Gmsh venv (4.15.2) present, edition 2024; the full `scripts/check.sh` (which runs `cargo test --workspace` and `scripts/test-scripts.sh`) runs in `scripts/push.sh` on this commit
- 2026-10-09 headless: plan done; roadmap row G marked done (row: Choose, add or reorder rows)
- 2026-10-09 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts)
