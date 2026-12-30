# Plan #2921: rumi-jobs hardening

Status: done 2026-12-06
Branch: `plan/2921-rumi-jobs-hardening` PR: #<pr> Depends on: none Roadmap: `agent_docs/roadmap.md`, row AO
Course check: none — one milestone. Switch signals: the spike (#2903) measures 1% or over, or #2923's O1 test is red for a reason other than the missing fix (a rename onto a non-empty directory succeeded), or M1's review finds a path that leaves a `<id>.old-` or loses the earlier run in one or more blocking findings

## Problem

Three leftovers of row AM (plan #2794, reproducible runs) that its review sent to backlog, which the user asked to
close as a row on 2026-12-05. When `Run::finish` replaces a run of another build and its second rename fails, the
runs root keeps an `<id>.old-<pid>-2921` directory nobody removes, and when nothing else took `<id>` the earlier run
is gone from it (#2844). In a clone with reflogs off, a commit does not rerun `rumi-jobs`' build script, so a run's
manifest names a stale commit (#2845). `structural_static` hashes the mesh run's files up to three times per call,
unmeasured (#2903): measure it first, fix it only if it matters.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | After a failed second rename, `finish` leaves no `<id>.old-` in the runs root, whether or not another job published in between, and spec E2-04's step 5 says so | given a runs root whose `<id>` holds an incomplete run, and a private test seam in `publish` that runs between the two renames; when the seam plants a complete run of this build at `<id>` (another job won), then `finish` returns `Ok` with the planted run's manifest and no `<id>.old-*` is left (the lone-failure arm, nothing at `<id>`, is #2844's own test `tests::a_lone_failed_second_rename_restores_the_old_run`) | `spec` E2-04 step 5 as amended by this plan (rename the old run back; if that fails, delete it) | `rumi-jobs` `src/lib.rs` `tests::a_failed_second_rename_leaves_no_old_run` |
| O2 | `rumi-jobs`' build script watches the `refs/heads` directory, so a commit reruns it with reflogs off | given the build script's recorded output (`OUT_DIR/../output`); when the test reads its `cargo:rerun-if-changed` lines; then one of them is `<toplevel>/<git rev-parse --git-path refs/heads>`, and it is a directory | `url` https://doc.rust-lang.org/cargo/reference/build-scripts.html#rerun-if-changed (a directory is scanned whole for a changed mtime) | `rumi-jobs` `tests/build_script.rs` `watches_refs_heads` |
| O3 | #2903's cost is a measured figure: the time `structural_static`'s hash passes take, as a share of one release `structural_static` call on the Cooke, on the Gmsh path (three passes) (#2930: `gmsh-only`; the in-house path, which never finished meshing the whole Cooke, is backlog #2964) | given a release build and a Cooke `mesh` (`mesher: gmsh`, after #2928) and `thermal_steady` run; when the call is timed as a miss on a fresh copy of the runs root (median of 5) and `rumi_jobs::check_upstream` on its thermal run is timed (median of 5, times the path's passes); then #2903 carries a comment with both figures and the share, the machine and the commit, and the branch taken, decided on the Gmsh path's share: under 1% closes #2903 with no code; 1% or over, the orchestrator files the CR in Decisions (one `open_thermal` shared by `run_static_with` and `run_static_on_mesh`) | `measurement` release timing on the Cooke, this plan's spike (#2903) | #2903's measurement comment |

## Non-goals

- `hit` on `thermal_steady` and `structural_static` results: specs E2-04 (line 127) and E8-01 (lines 90-91) put it out of scope; a CR on both first (roadmap row AO, Out).
- #2904, one `Run` helper for the miss cleanup the five writers repeat: its helper fits three of the five miss arms (review 2026-12-05 finding 1; roadmap Deferred).
- Cleaning leftover `.tmp-*` and `.old-*` that a crash (not a failed rename) leaves: still the caller's `rm -r` (spec E2-04 step 6, Out of scope).
- Watching the current branch's loose ref file (#2845's suggested fix): `refs/heads` exists after `git pack-refs` too, the file may not (roadmap row note AO); a missing watched path makes Cargo rerun every build.
- The shared `open_thermal` refactor up front: only if O3 measures 1% or over (row AO's exit criterion).

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #2844 | absorb | M1, reused as the fix item |
| #2845 | absorb | M1, reused as the fix item |
| #2903 | absorb | M1, reused as the measurement spike; closes with the figure, or with the CR's item when 1% or over |
| #2904 | related | Non-goals (Deferred on the roadmap) |
| #2664 | related | plan for row AI, independent: its diff touches `rumi-step`, `rumi-brep`, `rumi-mesh-surf`, `rumi-validate` and specs E1-06, E3-05, E3-06, E3-10, E4-05, none of this plan's files |

## Constraints and assumptions

- `rename` of a directory onto a non-empty directory fails (ENOTEMPTY on macOS and Linux), so a complete run
  planted at `<id>` makes the second rename fail without any other fault injection.
- Cargo's `rerun-if-changed` on a directory reruns when any file under it has a newer mtime than the last build
  script run (Cargo reference, build scripts); a commit rewrites `refs/heads/<branch>` (or a file under a nested
  `refs/heads/plan/...`), so it reruns. In a linked worktree `--git-path refs/heads` names the common directory's.
- `refs/heads` exists in every non-bare repo (git creates it on `init`; `pack-refs` leaves the directory).
  If a reftable repo has none, the `exists` guard already in `build.rs` skips it, as for `packed-refs`.
- The seam is `#[cfg(test)]`-only and private: no new public item in `rumi-jobs` (kill criterion AO).
- No test runs the Cooke through `mesh` → `thermal_steady` → `structural_static` today; the spike runs the chain once
  first and stops (escalation) if it fails.
- Watching `refs/heads` also reruns the build script on any local branch create or update; `logs/HEAD` already
  reruns it on each commit and checkout, so the added rebuilds are rare (spec E2-04's incremental-build line).

## Decisions

- ADRs relied on: ADR-0010 (provenance through `rumi-jobs`), ADR-0011 (tests immutable: no existing test changes;
  every new test is an addition), ADR-0012 (spec before code; an implementation that shows the spec wrong amends it).
- No new ADR: each fix has one shape the issue already names.
- Core changes, approved with this plan: approved spec E2-04 (`agent_docs/specs/E2-04-run-cache.md`), step 5,
  gains the failed-second-rename rule, and its Tests section the two new tests (#2922). This is the row's "amended by CR": the plan's Core list is how a core
  change is approved with a plan (`workflow.md`, Core, CRs, ADRs); no separate CR issue.
- Conditional, not planned as an item: if O3 measures 1% or over, the orchestrator files one CR adding an item in
  `crates/rumi-structural/src/lib.rs`: a private `static_on_thermal(mesh, &Run, input, runs_root)` that both
  `run_static_with` and `run_static_on_mesh` call after one `open_thermal`, public signatures unchanged (Gmsh path:
  three hash passes to two). It keeps every invariant and is inside row AO's exit criterion, so the orchestrator
  decides it.

## Milestones

### M1: no leftover `.old-`, a commit reruns the build script, #2903 measured ✅ done 2026-12-06 GitHub: `P2921 M1: rumi-jobs hardening`

Demo: `cargo test -p rumi-jobs` passes `tests::a_failed_second_rename_leaves_no_old_run`, `tests::a_lone_failed_second_rename_restores_the_old_run`, `watches_refs_heads` and `refs_heads_is_watched_once`;
`grep refs/heads target/debug/build/rumi-jobs-*/output` shows the watched directory; #2903 shows the measured
figures (Gmsh path; #2930) and the branch taken; `read_run_drops_nodes_in_no_tet` passes. Proves: O1, O2, O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2903 reuse | Spike, timebox 2 h: time `structural_static`'s hash passes against one release miss call on the Cooke, Gmsh path (3 passes) and in-house path (2 passes) | per path (#2927: `fix and inhouse`; the Gmsh path runs on #2928's fix, the in-house one with `mesher: inhouse`), first run the chain once (`target/release/rumi mesh`, `thermal_steady`, `structural_static`, requests in a `mktemp -d` outside the tree: `fixtures/step/Cooke Triplet Barrel Demo.step`, `mesher: gmsh`, a material for every region, mounts, Gmsh venv on `PATH`); then time `target/release/rumi structural_static <req.json> --runs <copy>` 5 times, each on a fresh copy of the runs root holding only the mesh and thermal runs, so every call is a miss (a hit returns before the solve), and time `rumi_jobs::check_upstream` on the thermal run 5 times from a scratch crate outside the tree (path dependency on `rumi-jobs`, `--release`), warm page cache for both; share = passes × median hash / median call, per path; the branch is decided on the Gmsh share. Scratch crate because the orchestrator's tree must stay clean between commits; considered an uncommitted `crates/rumi-jobs/examples/` file, which leaves the tree dirty and stops the director. Output: the comment O3 names (figures, share, machine, commit, branch taken). Stop: the chain fails at any step on either path, or the timebox runs out: report what ran and stop (escalation); no other model's figure is substituted | none (issue comment) | none (spike, `workflow.md`, Work items) | #2928 |
| #2928 | `rumi_mesh_gmsh::read_run` drops the nodes no volume element uses (renumbering the rest in order) and the boundary triangles that touch them; a tag left empty is removed. The Cooke's Gmsh mesh keeps about 311 such nodes on `occ.cut` orphan surfaces, which make `thermal_steady` singular (#2927) | filter in `read_run` after `rumi_mesh::read_msh`, because the orphans are a Gmsh `occ.cut` quirk and the reader is format-generic; considered `mesh.py` removing the orphan surfaces, which the quirk log shows fails (#390, #405), and `rumi-thermal` skipping zero rows, which hides the defect from every other consumer. Renumbering is safe for cached runs: a run's identity includes its build. Append the finding to `11-quirks.md` | `crates/rumi-mesh-gmsh/src/lib.rs`, `crates/rumi-mesh-gmsh/README.md`, `agent_docs/knowledge/11-quirks.md` | `tests::read_run_drops_nodes_in_no_tet` (new, red then green; hand-written MSH 4.1 run, no Gmsh) | |
| #2922 | Spec E2-04 step 5: when the second rename fails, the old run is renamed back to `<id>`; if that rename fails too (another job's run is there, or any other error), the old run is deleted; then the winner rule applies. Its Tests section names the two new `rumi-jobs` tests | amend step 5's bullet and the Tests list because the spec is the O1 oracle and ADR-0012 puts the rule there before the code; considered amending it in the fix's commit, which makes the oracle and the code under test one change | `agent_docs/specs/E2-04-run-cache.md` | none (spec; ADR-0012) | |
| #2923 | O1 and O2 acceptance tests, skipped, and `publish`'s private test seam | forced (`workflow.md`, TDD: the first item writes them skipped); the seam is a `#[cfg(test)]` thread-local hook `publish` calls between its two renames, `take()`n before the call, the `.and_then(...).inspect(...)` chain opened up with no change in a non-test build; the O1 test plants the winner with a nested `Run::start` + `finish` inside the hook (the plain-rename arm, no recursion); considered a `publish_with(between)` parameter, which every non-test call would carry as a no-op. Both tests `#[ignore = "#<this issue>: ..."]` | `crates/rumi-jobs/src/lib.rs`, `crates/rumi-jobs/tests/build_script.rs` | `tests::a_failed_second_rename_leaves_no_old_run`, `watches_refs_heads` (both skipped, compiling) | #2922 |
| #2844 reuse | `publish`: a failed second rename renames the old run back to `<id>`, and deletes it when that fails; `finish`'s doc and the README lose the #2844 caveat | rename back unconditionally and delete on any error, because the rename's own ENOTEMPTY is the race-free "another job is there" test; considered checking `target.exists()` first, which races a job publishing between the check and the rename (critic finding 3). Its own test is the lone-failure arm: the seam removes the temporary directory, `finish` returns `Err`, `<id>` holds the earlier run byte for byte, no `.old-*` | `crates/rumi-jobs/src/lib.rs`, `crates/rumi-jobs/README.md` | `tests::a_lone_failed_second_rename_restores_the_old_run` (new, red then green) | #2923 |
| #2845 reuse | `build.rs` watches `refs/heads` | add `"refs/heads"` to the `--git-path` list `build.rs` already guards with `exists`, because the directory survives `pack-refs` and the loop handles a missing path; considered #2845's `symbolic-ref` file, which is absent after `pack-refs` (Non-goals). The header comment names the watched paths. Its own test asserts the `refs/heads` line appears exactly once | `crates/rumi-jobs/build.rs`, `crates/rumi-jobs/tests/build_script.rs` | `refs_heads_is_watched_once` (new, red then green) | #2923 |
| #2973 | `finish`'s doc and the README say the replaced run is removed when renaming it back fails for any reason (review M1 round 1, finding 4) | reword both to "when that fails too (for example a complete run is already there), it is removed", because the code and spec E2-04 step 5 delete on any error; considered narrowing the code to ENOTEMPTY, which the spec does not say | `crates/rumi-jobs/src/lib.rs`, `crates/rumi-jobs/README.md` | none (doc comment and README) | #2844 |
| #2977 | Step 5 of the Gmsh oracle protocol's client read says `read_run` drops the nodes no tet uses (the rest in order), the boundary triangles on them, and any tag left empty (CR #2970, review M1 round 1) | one sentence in step 5 citing #2928, because the protocol is the doc of what the client returns and #2928 changed it; considered a note in `rumi-mesh-gmsh`'s README alone, which leaves the Core protocol wrong | `agent_docs/oracles/gmsh.md` | none (protocol doc; `read_run_drops_nodes_in_no_tet` already tests it) | #2928 |
| #2924 | Unskip O1 and O2 acceptance tests | forced (`workflow.md`, TDD: the last item unskips them; Edit on the exact `#[ignore = ...]` guard) | `crates/rumi-jobs/src/lib.rs`, `crates/rumi-jobs/tests/build_script.rs` | both acceptance tests green | all above |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| `rename` onto a non-empty directory succeeds on some filesystem | the planted run would be overwritten, the test passes vacuously | the test asserts the returned run's manifest is the planted one, which an overwrite would fail |
| #2903 measures 1% or over | +1 item (rumi-structural), via the CR in Decisions | the measurement comes first; the CR is pre-scoped |
| The Cooke structural chain does not run on the Gmsh path (Gmsh failure, region materials) | O3 has no figure | the spike runs first and runs the chain before timing; its stop is an escalation with what ran; no figure from another model is substituted without the user |
| A hit call measured as the denominator | the share is inflated, the 1% branch wrong | every timed call runs on a fresh runs-root copy (a miss) |

## Change log

- 2026-12-05 headless: planned row AO from its exit criterion with one milestone, six items, three issues reused (#2844, #2845, #2903) (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-12-05 headless: spec E2-04 step 5's amendment is a Core change listed in this plan, not a separate CR issue (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-12-05 headless: the 1%-or-over fix of #2903 is a pre-scoped CR the orchestrator files after the spike, not a planned item (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-12-05 plan critic (fable): applied findings 1 (items 4 and 5 get their own new tests: the pre-commit hook refuses a source change with no test), 2 (timed calls are misses), 3 (rename back unconditionally, delete on failure), 4 (the spike runs the Cooke chain first; no doc showed it runs), 5 (spike first, spec before the tests; earlier switch signals), 6, 7 (spec Tests list), 10 (rebuild note). Rejected: the uncommitted `examples/` timer (finding 9), because an uncommitted file leaves the tree dirty and the director skips a dirty tree; the test recomputing `git rev-parse --git-path` stays (finding 9) because a linked worktree's path is not under the toplevel. Finding 8: the Core-list substitution for the row's "by CR" is shown in the plan PR's Summary.
- 2026-12-05 headless: approved after the critique; spec E2-04 step 5 listed as a Core change in place of a separate CR issue, said in the PR Summary (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-12-05 #2927 (user): fix and inhouse
- 2026-12-05 headless: applied #2927's `fix and inhouse`: new item #2928 (`read_run` drops nodes in no tet), the #2903 spike runs after it and measures both the Gmsh and in-house paths, O3 amended to match, the branch decided on the Gmsh share (row: changing an oracle or acceptance test, decided by the user on #2927).
- 2026-12-06 #2930 (user): gmsh-only
- 2026-12-06 headless: applied #2930's `gmsh-only`: O3 and M1's demo line measure the Gmsh path alone; #2903's comment (0.59%, under 1%) meets it, so #2903 is done with no code and no CR; the in-house whole-Cooke mesh that never finishes is backlog #2964 (row: changing an oracle or acceptance test, decided by the user on #2930).
- 2026-12-06 headless: backlog #2973 into M1 (review M1 round 1 finding 4: finish doc and README wording) (row: milestone acceptance within the plan).
- 2026-12-06 headless: review M1 round 1 finding 5 (#2974, `mut mids`) stays backlog, not pulled in: a code change with no behaviour has no red test, which the pre-commit hook needs (row: Split, CR triage, commit order, wave dispatch).
- 2026-12-06 #2976 (user): accept
- 2026-12-06 CR #2970 (user, #2976): accept; fix item #2977 in M1 (`agent_docs/oracles/gmsh.md` step 5).
- 2026-12-06 headless: review M1 round 2: 0 blocking, nothing pulled in, carried CR #2970 resolved; M1 ticked.
- 2026-12-06 headless: M1 accepted: every acceptance test has a machine oracle (O1 spec E2-04, O2 Cargo reference url, O3 measurement on #2903), no `proposed` ADR exercised (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-12-06 headless: plan end: caught up with `origin/main` (`catchup.sh`: roadmap resolved by rule, 389c3305), full gate green; re-verified the `CLAUDE.md` commands (the scripts and paths they name exist, `rumi tools` lists the tools, the three MCP servers build, `DOCS_RE` is in `scripts/workflow.env`, `scripts/check.sh` green); Status done; roadmap row AO done.
- 2026-12-06 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
