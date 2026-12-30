# Plan #3464: The gate finds its own Gmsh

Status: done 2026-12-27
Branch: `plan/3464-gate-gmsh-path` PR: #3465 Depends on: none Roadmap: `agent_docs/roadmap.md`, row BB
Course check: none — one milestone of two small items. Switch signal: a run of `scripts/check.sh` in a clone that has the venv still fails with `No module named 'gmsh'` after #3460 lands

## Problem

The full gate goes red on finished work when the shell that starts it lacks the Gmsh venv on `PATH`: every Gmsh-backed test
fails with `No module named 'gmsh'`, though the code is fine (#3460). Each caller has to export the path by hand, in the same
command, and headless runs keep forgetting: the merge script refused finished PRs for it (#3063 for one), and
`~/code/papercuts.md` records it again and again since November.

## Ground truth

- `scripts/check.sh` never sets `PATH`. `scripts/push.sh`, the director's merge script and a worker's `--fast` all run it, so one
  place covers them.
- Gmsh-backed tests run `python3` from `PATH` (`crates/rumi-mesh-gmsh/src/lib.rs`); only the venv's imports `gmsh`. CalculiX needs
  nothing: `rumi-ccx` looks in the clone's `tools/oracle-calculix/.conda` first.
- Prototyped on 21f82a74 (2026-12-25, MacMini1) in a scratch repo with stub tools and another `python3` first on `PATH`: with
  today's script `cargo test` and the script tests get the caller's `python3` under `--full` and `--fast`; with #3460's two lines
  they get the venv's; with no `.venv`, `PATH` is the caller's, byte for byte.
- `no-temp-dir-roots.test.sh` and `test-dirs-fixed.test.sh` remove their scratch directory in `target/` on EXIT only. Under
  `/bin/dash`, a TERM during the run leaves it behind in both (same day); with the two traps of `release-check.test.sh` it goes. macOS's `/bin/sh` cleans up either way.

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | `scripts/check.sh` passes the Gmsh tests from a shell without the venv on `PATH` | given a scratch repo whose `tools/oracle-gmsh/.venv/bin/python3` is a stub, and another `python3` first on the caller's `PATH` / when `check.sh --full` and `check.sh --fast` run / then the `python3` that both `cargo test` and a script test start is the venv's; and given no `.venv`, then `cargo test` sees exactly the caller's `PATH`. And the push that carries #3460, in the same shell call as a failing `python3 -c 'import gmsh'` and with no export, shows no `GmshUnavailable` failure (output on #3460) | spec `agent_docs/roadmap.md` row BB, exit criterion | `scripts/tests/gate-gmsh-path.test.sh`; the push by hand |
| O2 | Stopping either of two script tests midway leaves no scratch directory in `target/` | given `/bin/dash` and a stub `find` and `grep` that sleep / when each test gets a TERM while it runs / then it exits 143 and `target/` holds no `tmp-guard-case.*` or `tmp-dirs-case.*` | spec #2277 | a check by hand, output on #2277; no committed test (row BB's note: two trap lines, "with no test of their own"). INT is not checked: its trap is the same line with another code |

## Non-goals

- A second work tree without its own `.venv`: a worktree worker's brief still puts the main checkout's tools on `PATH` (row BB's note).
- A plain `cargo test`, or `rumi` itself: they still need the export by hand.
- Failing early when `.venv` is missing: `scripts/setup.sh` owns the setup, and the tests already fail naming it.
- `setup.sh` installing pyvista (#1078), and a wider `test-dirs-fixed` lint (#2840).
- The time-budget test that goes red on a loaded Mac (#3461): plan #3390's, and a test change (ADR-0011).
- The same traps in the script tests that use the system temp directory: nothing is left in the repo.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #3460 | absorb | work item, reused |
| #2277 | absorb | work item, reused; `test-dirs-fixed.test.sh` added to it, same trap |
| #1078 | related | another venv, for rendering |
| #2840 | related | guards files that don't exist yet |
| #3461 | related | plan #3390's (hex lenses in the barrel) |

## Constraints and assumptions

- `director/merge.sh` refuses a diff that touches `scripts/check.sh` or `CLAUDE.md` (security triggers), so this PR ends "ready for
  review" and the user merges it.
- The headless hook refuses the words of a push in a Bash command, so a worker writes the test file with Write or Edit, not a heredoc. The test
  itself needs no remote: `git update-ref refs/remotes/origin/main HEAD` gives `check-immutable.sh` and `--fast` their base.
- Independent of plan #3390 (row AX): no shared file but `agent_docs/roadmap.md`, a row edit each.

## Decisions

No ADR, no new dependency. Core changes, approved with this plan: `scripts/check.sh`, `scripts/setup.sh` (one comment line), `scripts/tests/`,
`CLAUDE.md` (the Gmsh `PATH` bullet), `tools/oracle-gmsh/README.md` (the export line's comment).

## Milestones

### M1: The gate finds its own Gmsh ✅ done 2026-12-25 GitHub: `P3464 M1: The gate finds its own Gmsh`

Demo: from a shell where `python3 -c 'import gmsh'` fails, `scripts/push.sh` runs the full gate with no `GmshUnavailable` failure. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3460 reuse | `check.sh` puts the clone's Gmsh venv first on `PATH` when it exists. Its header says so; the three lines that ask for the export in "every shell that runs the tests" (`CLAUDE.md`, the oracle's README, `setup.sh`'s header) say it is for a plain `cargo test` or `rumi`, and that `check.sh` sets it itself | #3460's two lines right after the `cd`: `v=$PWD/tools/oracle-gmsh/.venv/bin` and `[ ! -d "$v" ] \|\| export PATH="$v:$PATH"`, because every caller goes through `check.sh`; considered exporting it in `push.sh` and the director, which leaves out `--fast` and runs by hand; considered `rumi-mesh-gmsh` finding the venv itself, as `rumi-ccx` finds `ccx`, which would also spare a plain `cargo test`, but changes a library crate's behaviour and the Gmsh oracle protocol (Core), where row BB asks for `check.sh`'s `PATH`. `scripts/check.sh` is invoked as before and prints nothing new | `scripts/check.sh`; one line each in `CLAUDE.md`, `tools/oracle-gmsh/README.md`, `scripts/setup.sh` | `scripts/tests/gate-gmsh-path.test.sh`, on the pattern of `docs-only.test.sh` (scratch repo, stub `cargo`, `uvx`, `gh`), which also copies `fast-plan.sh`; its uncommitted change is under `scripts/`, so `--fast` runs the script tests too. Red first against the old script: the caller's `python3` is found | none |
| #2277 reuse | An interrupted `no-temp-dir-roots` or `test-dirs-fixed` script test removes its scratch directory | `trap 'exit 130' INT` and `trap 'exit 143' TERM` after each EXIT trap, because `release-check.test.sh` already does it so and dash runs EXIT traps only on a normal exit; considered moving the directories to the system temp folder, which only moves what is left behind | `scripts/tests/no-temp-dir-roots.test.sh`, `scripts/tests/test-dirs-fixed.test.sh` | O2's check by hand, before and after; both script tests still pass | #3460 (a `scripts/` change makes `--fast` test the whole workspace, Gmsh included) |
| #3539 | `CONTRIBUTING.md`, new from `main`, says the Gmsh export is for a plain `cargo test` or `rumi`, and that `scripts/check.sh` finds Gmsh itself (CR #3538) | One sentence changes and the export block stays, because contributors who run a plain `cargo test` still need it; considered dropping the block, which leaves them without it | `CONTRIBUTING.md` | a check by hand (grep for the old sentence, before and after); prose, no committed test | none |

O1's acceptance test is written and passed in #3460's one commit, never committed skipped.

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| The venv's `python3` also runs the gate's own Python (`fast-plan.sh`, the `tools/` unit tests) | a script test that needs a package the venv lacks changes result | they use the standard library, except the render test, which skips without pyvista and is skipped today too; callers that export the path already run this way |
| The scratch test passes while a real gate still misses Gmsh | the gate stays red | the row's exit criterion: the plan's own push runs from a shell without the venv, with no export in the call (a docs-only push runs no Gmsh test and proves nothing) |
| The committed-tier time-budget test goes red on a loaded Mac (#3461) | a push stops for an unrelated reason | run the gate with no farm job on this Mac; it doesn't count against O1 |

## Change log

- 2026-12-25 headless: planned from row BB, one milestone of two items; #3460 and #2277 absorbed, #1078, #2840 and #3461 left open (row: Choose, add or reorder rows).
- 2026-12-25 headless: O1's and O2's oracles are the row's exit criterion and #2277, so no new oracle (row: Choose, add or reorder rows).
- 2026-12-25 critique on opus (You've hit your Fable limit · resets Dec 29 at 3pm (America/Phoenix)): findings 1 to 5 and 7 applied (#2277 after #3460, the real push in O1's test, `fast-plan.sh` in the scratch repo, the demo's wording and the time-budget risk, O2's INT limit, the crate-side alternative). Findings 6, 8 and 9 asked for no change.
- 2026-12-25 headless: plan approved, both acceptance tests and their oracles with it; no contested Approach cell (row: Choose, add or reorder rows).
- 2026-12-25 headless: #3460 done (a82b2316) and #2277 done (f3e364f6); both pushes ran the full gate green from a shell where `python3 -c 'import gmsh'` fails, with no export and no `GmshUnavailable`.
- 2026-12-25 review M1 round 1: 0 blocking, nothing filed or pulled in.
- 2026-12-25 headless: M1 accepted, both acceptance tests have a machine oracle and no `proposed` ADR is exercised (row: milestone acceptance within the plan).
- 2026-12-25 headless: nothing to catch up with (`catchup.sh`: clean, `origin/main` is an ancestor of the head).
- 2026-12-25 headless: `CLAUDE.md` commands re-verified: `rumi tools` lists the tools; the three `rumi-mcp-*` bins exist; `core.hooksPath` is `.githooks`; cargo-deny 0.20.2, `uvx`, the Gmsh venv (4.15.2) and the CalculiX `ccx` are present; the named scripts exist; the Gmsh `PATH` bullet now says it is for a plain `cargo test` or `rumi`.
- 2026-12-25 headless: Status done; roadmap row BB marked done.
- 2026-12-25 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts); it is expected to refuse, since the diff touches `scripts/check.sh` and `CLAUDE.md`, and the user merges.
- 2026-12-26 headless: catch-up with `main` (f0d64f77, the open-source change) stopped on a conflict in `CLAUDE.md` (Core; `scripts/setup.sh` conflicts too): merge aborted, Status back to approved, PR back to draft, the resolution escalated (row: not listed, one level up: user).
- 2026-12-27 #3511 (user): merge
- 2026-12-27 headless: catch-up with `main` (f8ef17a0) merged by hand as #3511 decided (7a3eb2a8). `main`'s "Needs" line in `scripts/setup.sh` had since gained "3.11 or later"; kept, since the answer takes `main`'s version of that line. The push ran the full gate green from a shell without the venv.
- 2026-12-27 review M1 round 2 (the merge): 1 blocking, CR #3538 (`CONTRIBUTING.md` still asks for the export), accepted as #3539, not Core; #3540 (a redundant `ci.yml` line, Core) left as backlog (row: milestone acceptance within the plan).
- 2026-12-27 review M1 round 3: 0 blocking; #3539 done (c939d762), CR #3538 resolved. M1 stays accepted: a machine oracle for both outcomes, no `proposed` ADR (row: milestone acceptance within the plan).
- 2026-12-27 headless: CI on 7a3eb2a8 failed without starting (GitHub: "The job was not acquired by Runner of type hosted"; other branches the same). Not the code, and that head is superseded; `main` has since moved CI to Linux (ADR-0103), merged here (e5f35d61, `catchup.sh`: clean).
- 2026-12-27 headless: `CLAUDE.md` commands re-verified: `rumi tools` lists the tools; the three `rumi-mcp-*` bins are in `crates/rumi-cli/src/bin`; `core.hooksPath` is `.githooks`; cargo-deny 0.20.2, `uvx`, gitleaks, the Gmsh venv (4.15.2) and `ccx` are present; the named scripts exist.
- 2026-12-27 headless: Status done; roadmap row BB already reads done.
- 2026-12-27 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts); it is expected to refuse, since the diff touches `scripts/check.sh` and `CLAUDE.md`, and the user merges.
