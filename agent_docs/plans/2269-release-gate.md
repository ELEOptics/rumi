# Plan #2269: Release gate

Status: done 2026-11-19
Branch: `plan/2269-release-gate` PR: #2273 Depends on: none Roadmap: `agent_docs/roadmap.md`, row AJ
Course check: none — one milestone. Switch signal: the kill row AJ (the full gate's wall time rises by more than 5 minutes, or a crate compiles in release only with a change outside `scripts/`)

## Problem

`scripts/check.sh` builds only `rumi-validate` in release (`cargo test --release -p rumi-validate --test brep_hook`), so a
release-only compile error in any other crate passes the gate. It did at 7887f06 (plan #1772, #2250's `debug_assert!`
reading a `#[cfg(debug_assertions)]` binding, CR #2263, fixed by #2265 in 0dac0b6). The README's and the studies'
`--release` commands then break with the gate green: a gate that fails open (#2264).

## Outcomes

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | The full gate runs one release check of the whole workspace; the `--fast` block adds none (its `Cargo.toml`/`Cargo.lock` fall-through runs the full gate's, as today) | given `scripts/check.sh`; when the test reads its `--fast` block and its full section, and runs the full section's release line on a scratch package with CR #2263's defect (a `#[cfg(debug_assertions)] let` read by `debug_assert!`), then on the same package with #2265's fix (one `#[cfg(debug_assertions)]` on the assertion); then the full section has exactly one `cargo check --release --workspace --all-targets` line, the `--fast` block has no `--release`, the defect run exits non-zero printing `E0425`, the fixed run exits 0 | fixture CR #2263 (its recorded `error[E0425]` and #2265's one-`cfg` fix) | `scripts/tests/release-check.test.sh` |
| O2 | The new line refuses the real defect and passes its fix, at a cost under the kill row's 5 minutes, with no other gate step changed | given `git worktree`s at 7887f06 and 0dac0b6, each with its own target dir (never the main tree's: a shared one gives false passes and false fails, critic finding 1); when the gate's release line runs in each; then 7887f06 fails with `error[E0425]: cannot find value \`kept\`` at `crates/rumi-mesh-tet/src/refine.rs:385` and 0dac0b6 passes; the release line alone is timed cold and warm; `scripts/check.sh --full`'s wall time on this host, before (item 1) and after (item 3), each the second of two runs (warm), rises by less than 5 minutes; `git diff origin/main -- scripts/check.sh` shows one added command line and its header comment, and `scripts/check-immutable.sh` is green. All recorded on the unskip item's issue and quoted in the PR | fixture CR #2263 (the error and line it recorded at 7887f06) and measurement (the times, this host) | demo record by the row's exit criterion (row AJ: the real defect, recorded in the PR): the unskip item's issue comment |

## Non-goals

- A release check in the `--fast` block: `--fast` promises seconds per work item, and the full gate runs before every push (roadmap review 2026-11-19 finding 3).
- `cargo build --release` instead of `cargo check --release`: codegen and linking catch nothing CR #2263's class needs, and cost more; a link-only release failure is not a known defect.
- CI (`ci.yml` stays `workflow_dispatch`; #79, #81, #87): not this row's.
- `check-immutable` lexer gaps (OQ-12), #1078 (`setup.sh` and pyvista), #362 (`lint-predicates.sh` split chain): same Core area, no outcome here needs them; left to their Deferred conditions.
- Replacing `cargo test --release -p rumi-validate --test brep_hook`: it runs a release-only test (`release_build_skips_the_checker`), which a check does not.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| #2264 | absorb | item 2, reused: the release line in the full gate |
| #2263 | related | plan #1772's CR, fixed there by #2265; this plan only reads its commits as the oracle |
| #1078 | related | `setup.sh`'s pyvista; no outcome here |
| #362 | related | `lint-predicates.sh`; no outcome here |
| #79, #81, #87 | related | CI; not this row's |

## Constraints and assumptions

- `main` passes `cargo check --release --workspace --all-targets`: run 2026-11-19 on MacMini1 at 635cbe2, 134 crates checked in 9.16 s (warm dependency cache), 0.08 s with nothing changed. The new line does not turn `main`'s gate red.
- The oracle holds at workspace scope (the plan critic, 2026-11-19, on `git archive` copies with a fresh target dir each): 0dac0b6 passes the release line in 10.58 s cold; 7887f06 fails with `E0425` `kept` at `refine.rs:385:17`. Run in one shared target dir, the results were wrong both ways (a false pass from stale artefacts, a false fail `E0432` from main's `rumi-core`): each worktree gets its own target dir.
- 7887f06 and 0dac0b6 are on `origin/plan/1772-delaunay-refinement`; the repo merges with merge commits (93f705c), so both stay reachable by SHA after plan #1772 merges. Once #1772 is on `main`, its catch-up runs the new line, which #2265 already satisfies.
- `cargo check` type-checks the `debug_assert!` body in release (it expands to `if cfg!(debug_assertions) { .. }`): CR #2263's own evidence is `cargo check --release`.
- `rust-toolchain.toml` pins the toolchain by directory: the scratch package lives under the repo's `target/` (precedent `scripts/tests/no-temp-dir-roots.test.sh`), with an empty `[workspace]` table so cargo does not attach it to the rumi workspace, and no dependencies (no network).
- `scripts/test-scripts.sh` runs every `scripts/tests/*.test.sh` in the full gate and in `--fast` when `scripts/` changed; exit 77 with `skip: #<issue>: why` is a skip, run anyway under `--include-ignored`. `check-tests-touched` does not match `.sh` (`SRC_RE`), so item 2 commits without a paired test file.

## Decisions

- No new ADR: the choice (`check` in the full gate only) has its alternatives named in the row and Non-goals; it constrains nothing beyond this script.
- ADR-0011 (skipped tests cite their issue), ADR-0003 (headless).
- Core changes approved with the plan: `scripts/check.sh` (one line and its header comment), `scripts/tests/release-check.test.sh` (new), `CLAUDE.md` (the Commands line listing the full gate's steps gains the release check).

## Milestones

### M1: The full gate refuses a release-only compile error ✅ done 2026-11-19 GitHub: `P2269 M1: The full gate refuses a release-only compile error`

Demo: `sh scripts/test-scripts.sh` prints `release-check: pass`; the unskip item's issue shows 7887f06 failing the release line with E0425 at `refine.rs:385`, 0dac0b6 passing it, the line's cold and warm time, and the full gate's wall time before and after. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #2271 | O1 acceptance test, skipped; record the full gate's wall time before (`time sh scripts/check.sh --full`, second of two runs, on the base, on the issue) | forced (`workflow.md`, TDD: the first item writes them skipped; ADR-0011's `skip: #<issue>: why` form for script tests). The test runs the line extracted from `check.sh` on a scratch package because that is the one gate step that runs alone (row AJ) and it is the only regression test that outlives the O2 worktrees; considered asserting `check.sh`'s text only, ruled out: a line that ran but missed the defect class (`-p`, no `--all-targets`, a debug profile) would pass it; considered running the whole `check.sh` on a scratch crate, ruled out: the full gate runs `cargo deny`, `rumi-validate` and `test-scripts.sh` itself (row AJ, finding 2) | `scripts/tests/release-check.test.sh` | `release-check` (skipped, exit 77; red under `--include-ignored`: no release line yet) | |
| #2264 reuse | The full gate runs `cargo check --release --workspace --all-targets` right after clippy; the `--fast` block unchanged; the header and `CLAUDE.md`'s Commands line name it | `cargo check` because it catches CR #2263's class without codegen (9.16 s on `main`); considered `cargo build --release --workspace --all-targets`, ruled out: codegen and link time for no known defect class (row AJ leaves it the planner's call); considered per-crate in `--fast`, ruled out by the row (finding 3). After clippy because a release-only error then fails in seconds, not after the whole test run; considered beside the `brep_hook` line, ruled out: check artefacts are not shared with that build, so nothing is gained. Invocation: `scripts/check.sh` prints cargo's `Finished \`release\` profile [optimized] target(s) in …` between clippy and `cargo test --workspace` | `scripts/check.sh`, `CLAUDE.md` | `release-check` under `sh scripts/test-scripts.sh --include-ignored`: green | 1 |
| #2272 | Unskip O1; run O2's record: worktrees at 7887f06 and 0dac0b6 (each its own target dir), the release line from this branch's `check.sh`, the line timed cold and warm, the full gate's wall time after (second of two runs), the `check.sh` diff and `check-immutable.sh`; post on the issue; `git worktree remove` both | forced (`workflow.md`, TDD: the last item unskips them; row AJ: the real defect is the oracle, recorded in the PR with wall time before and after). Own target dirs because a shared one gave a false pass and a false fail (critic finding 1); considered the main tree's `target/` for speed, ruled out by that, and cold is 10.6 s | `scripts/tests/release-check.test.sh` | `release-check: pass` in `sh scripts/test-scripts.sh`; the issue comment | 1, 2 |
| #2275 | Review M1 round 1 finding 1: the scratch package drops its `rust-toolchain.toml` copy | delete the copy because the scratch dir is under the repo's `target/` and rustup finds the repo's toolchain by directory lookup, while `2>/dev/null \|\| true` hid a failed copy; considered keeping the copy without `\|\| true`, ruled out: it matters only for a `target/` symlinked outside the repo | `scripts/tests/release-check.test.sh` | `release-check: pass` in `sh scripts/test-scripts.sh` | 3 |
| #2276 | Review M1 round 1 finding 2: an interrupted run (INT, TERM) removes its scratch package | INT and TERM handlers that `exit` (130, 143) because the EXIT trap then runs the cleanup once; considered `rm` in each handler, ruled out: two copies of the cleanup | `scripts/tests/release-check.test.sh` | `release-check: pass` in `sh scripts/test-scripts.sh`; by hand, a TERM mid-run leaves no `target/release-check.*` | 4 |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A crate on `main` compiles in release only with a change outside `scripts/` by the time item 2 lands | the gate goes red on `main` | measured 2026-11-19: `main` passes; item 2's full gate shows it again; the kill row AJ fires if it does not |
| Gate wall time is noisier than the line's cost (seconds against minutes) | the kill row misfires or is masked | both runs the second of two (warm); the line itself timed cold and warm, the number the kill row asks about |

## Change log

- 2026-11-19 headless: row AJ planned from its roadmap row, its row note (`roadmap-history.md`, `### AJ`), its kill row, #2264 and CR #2263; one milestone, three items (row: Choose, add or reorder rows).
- 2026-11-19 headless: plan critic (fable), 1 blocking, 8 minor, all applied: own target dir per worktree (finding 1, blocking), the oracle's workspace-scope run in Constraints (2), the scratch package under `target/` with an empty `[workspace]` (3), O1's `--fast` wording (4), warm second-of-two timing and the line timed alone (5), the diff and `check-immutable.sh` in O2 (6), O2's cell cites the row's exit criterion and item 3 removes its worktrees (8), the release line after clippy (9). Finding 7 (cut the scratch half) rejected: it is the only regression test that outlives the worktrees, and a text-only test passes a line that misses the defect class; reason in item 1's Approach (row: Choose, add or reorder rows).
- 2026-11-19 headless: the approval is the user's, as row AJ says ("the user approves the plan (Core: `scripts/`)"): draft published and the approval escalated (row: not listed, one level up: user).
- 2026-11-19 #2270 (user): approve
- 2026-11-19 published: milestone P2269 M1, items #2271, #2264 (reuse), #2272.
- 2026-11-19 headless: backlog #2275 into M1 (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-11-19 headless: backlog #2276 into M1 (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-11-19 headless: review M1 round 2, 0 blocking, nothing pulled in (backlog #2277 left out: Core, outside the approved Core changes); M1 ticked (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-11-19 headless: M1 accepted: both oracles are machine (fixture CR #2263, measurement on #2272) and M1 exercised no `proposed` ADR (row: Choose, add or reorder rows, milestone acceptance within the plan).
- 2026-11-19 headless: CLAUDE.md commands re-verified on MacMini1 at the M1 head: `scripts/check.sh` green (full and `--fast`), its step list matches the script in run order, `rumi tools` lists the tools, the `rumi-mcp-mesh`, `rumi-mcp-thermal` and `rumi-mcp-structural` binaries exist, and `setup.sh`, `push.sh`, `docs-only.sh`, the Gmsh venv, `mass.py` and `docs/agent-guide.md` are where the section says.
- 2026-11-19 headless: plan done; roadmap row AJ marked done.
- 2026-11-19 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
