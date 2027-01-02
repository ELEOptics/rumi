# Plan [#1036]: Toolchain pin

Status: done 2026-10-24
Branch: `plan/1036-toolchain-pin` PR: #1040 Depends on: none Roadmap: `agent_docs/roadmap.md`, row R

## Problem

rustc 1.99.1 (stable since 2026-10-13) adds `clippy::chunks_exact_to_as_chunks`, so `scripts/check.sh`
(`-D warnings`) is red at `crates/rumi-fem/src/elastic.rs:291` on any machine that updates stable and green on
one that has not (the minis run 1.94.1). The user had to push `073323d` with a plain `git push` to get past it
([#1027]): the gate's verdict depends on which machine runs it. Pin one release so the laptop, the minis and the
director run the same lints, and a toolchain bump becomes a deliberate change.

## Outcomes

Oracle: where the expected values come from, `<kind> <source>` (`agent_docs/agents/workflow.md`, Oracles).

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | In a rumi clone, `rustc` and `cargo clippy` are the release `rust-toolchain.toml` pins (1.99.1), whatever the machine's default stable | given a clone whose rustup default is another stable (MacMini2: 1.94.1) / when `cargo test -p rumi-validate --test toolchain` runs / then `rustc --version` names the `channel` in `rust-toolchain.toml` (`rustc 1.99.1 (58cf8f9c3 2026-10-13)`), and `cargo clippy --version` is the same build: its `(<hash> <date>)` has rustc's date and one hash is a prefix of the other (clippy prints `clippy 0.1.99 (58cf8f9c35 2026-10-13)`, never `1.99.1`); a failure prints both version lines. `cargo +1.94.1 test -p rumi-validate --test toolchain` fails, naming 1.94.1 and 1.99.1 | `spec` `rust-toolchain.toml` (its `channel`; the release itself is the user's, [#1027] and roadmap row R) | `crates/rumi-validate/tests/toolchain.rs::rustc_and_clippy_are_the_pinned_release` |
| O2 | The full gate is green on the pinned release, on the Mac that runs the plan and on the laptop, and `elastic.rs` is on `as_chunks` | given the pin / when the full `scripts/check.sh` runs on the plan's Mac and on the laptop / then it exits 0 (clippy `-D warnings` included); the laptop's output is posted on the PR at the demo [HUMAN]. The displacement grouping keeps its behaviour: `[0, 1, 2, 3, 4, 5]` m gives two nodes `[0, 1, 2]`, `[3, 4, 5]` | `reference` clippy 1.99.1 (the lint set the gate runs); `closed-form` three DOFs per node in DOF order (`solve_elastic`'s doc) | `scripts/check.sh` (full); `rumi_fem::elastic::tests::per_node_groups_three_dofs_in_order` |

## Non-goals

- `CLAUDE.md` Setup line: "stable Rust" stays true and rustup reads the pin by itself (roadmap row R, review finding 2). The kill criterion R / R4 reopens it if a machine's `cargo` is not rustup's.
- `rust-version = "1.88"` in `Cargo.toml`: the MSRV phos-core builds against, a different fact from the gate's toolchain.
- `.github/workflows/ci.yml`: CI is off (`workflow_dispatch`), and rustup ranks `rust-toolchain.toml` above the stable `dtolnay/rust-toolchain@stable` installs.
- `scripts/`: no script names a toolchain; `cargo` reads the file through rustup. No Core change.
- The same `elastic.rs` hunk on plan [#965]'s branch: a CR on that plan, its orchestrator's or the user's (roadmap row R; the identical hunk merges cleanly at its catch-up).
- A bootstrap script that installs rustup: CR [#1028] (`scripts/setup.sh`) is the user's, on its own branch, and scopes the pin out.
- Automatic toolchain bumps (a bot, a scheduled check): next plan, if a manual bump proves to be forgotten.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#1027] | absorb | the plan is its two parts: M1's lint fix and pin; closes with the PR |
| [#1028] | related | the user's accepted CR for `scripts/setup.sh`; it names the pin out of scope, and this plan touches neither `scripts/` nor `CLAUDE.md` |
| [#81] | related | `ci.yml` installs no `uv`; CI stays off, and the pin needs no `ci.yml` change |

## Constraints and assumptions

- Measured 2026-10-24 on MacMini2 at `76cf88d` with `cargo +1.99.1` (separate target dir): `cargo clippy --workspace --all-targets` without `-D warnings` (so every crate compiles and is linted; `--keep-going` with `-D warnings` stops at `rumi-fem` and never lints its dependents) reports one hit, `elastic.rs:291`; `cargo fmt --all --check` and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` are clean. The plan critic ran `cargo +1.99.1 test --workspace --no-fail-fast` at `76cf88d` with the Gmsh venv on `PATH`: 473 passed, 0 failed, no warnings; `Cargo.lock` unchanged under cargo 1.99.1.
- 1.99.1 was installed on MacMini2 by hand while measuring, and the laptop already runs it ([#1027]), so only MacMini1 shows rustup's install on first use.
- Under rustup, the `cargo` proxy exports `RUSTUP_TOOLCHAIN` to the test process, so a child `rustc` or `cargo clippy` is the pinned build whatever its working directory; with `cargo +1.94.1` it is 1.94.1. On a non-rustup cargo, `cargo clippy` still finds rustup's proxy in `$CARGO_HOME/bin` first, so the rustc half is the one that catches it (plan critic's probes, 2026-10-24).
- `rust-toolchain.toml` needs its `[toolchain]` table: bare keys make rustup refuse the file (`missing field 'toolchain'`) and break every `cargo` call in the clone.
- Assumption: rustup 1.29 installs the pinned release, with the file's components, on the first `cargo` call in the clone (the minis run rustup 1.29.2). If not, kill criterion R / R4.
- `slice::as_chunks` is stable since 1.88, the workspace `rust-version`, so the fix builds on the MSRV and on 1.94.1.
- `scripts/check-tests-touched.sh` refuses a code hunk with no test touched, so the lint fix carries its own unit test.

## Decisions

- No ADR: the pin is a one-line, reversible config choice with no real alternative beyond "don't pin", which [#1027] rules out.
- Pinned release 1.99.1: the newest stable a machine of the user's runs ([#1027], roadmap row R).
- No Core change.

## Milestones

### M1: the gate runs one toolchain everywhere ✅ done 2026-10-24 GitHub: `P1036 M1: the gate runs one toolchain everywhere`

Demo: on MacMini2, `rustc --version` in the clone prints `rustc 1.99.1 (58cf8f9c3 2026-10-13)` while
`rustup default` is 1.94.1, and the full `scripts/check.sh` is green; [HUMAN] the user runs the same on the laptop
(which saw the red run on [#1027]) and posts the output on the PR. Proves: O1, O2

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1037] | O1 acceptance test, skipped | forced (`workflow.md`, TDD: the first item writes them skipped); a Rust test in `rumi-validate`, the harness crate (R4), that runs `rustc --version` and `cargo clippy --version` and compares them with the `channel` line it reads from `rust-toolchain.toml` (a line match, no TOML dependency), by O1's rule (rustc names the channel; clippy's hash and date match rustc's), because the row has no Core change; considered a `scripts/tests/toolchain.test.sh` under `scripts/test-scripts.sh` (no process spawning from Rust, no README edit), ruled out: `scripts/` is Core and roadmap row R has none; considered asserting `"1.99.1"` literally, ruled out: a deliberate bump would then change an expected value, which needs an ADR (ADR-0011). Appends to `11-quirks.md`: clippy's version line is `clippy 0.1.<minor>`, and rustup's `RUSTUP_TOOLCHAIN` reaches child processes of `cargo test` | `crates/rumi-validate/tests/toolchain.rs`, `crates/rumi-validate/README.md` (how to test gains the toolchain test), `agent_docs/knowledge/11-quirks.md` | `toolchain::rustc_and_clippy_are_the_pinned_release` (`#[ignore = "#1037: ..."]`) | none |
| [#1038] | `elastic.rs` groups displacements with `as_chunks::<3>()` | the per-node grouping moves to a private `per_node(u: Vec<f64>) -> Vec<[Length; 3]>` on `as_chunks::<3>().0`, because the commit needs a test of the changed lines (`check-tests-touched.sh`) and a unit test of the grouping is the direct one; considered keeping it inline and adding another `solve_elastic` patch test, ruled out: it would duplicate `uniform_strain_is_reproduced` and test the solver, not the grouping. The quirk (the new lint; `--keep-going` under `-D warnings` never lints a failing crate's dependents, so list hits without it) is appended to `11-quirks.md` | `crates/rumi-fem/src/elastic.rs`, `agent_docs/knowledge/11-quirks.md` | `elastic::tests::per_node_groups_three_dofs_in_order` | none |
| [#1039] | Pin 1.99.1 and unskip the O1 test | `rust-toolchain.toml` at the repo root, a comment (why it is pinned; a bump is its own PR that fixes the new lints) above `[toolchain]` with `channel = "1.99.1"`, `components = ["clippy", "rustfmt"]`, `profile = "minimal"`, because rustup reads it on every `cargo` and `rustc` call in the clone, so no script or doc changes; considered `channel = "stable"`, ruled out: that is the floating default [#1027] is about. The worker's gate is the full `scripts/check.sh`, not `--fast`: `--fast` falls through to the full gate only for `Cargo.toml` and `Cargo.lock`, so it would lint and test only `rumi-validate` on the new toolchain. Invocation: `rustc --version` in the clone prints `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo clippy --version` prints `clippy 0.1.99 (58cf8f9c35 2026-10-13)`. Stop: a test red on 1.99.1 that is green on 1.94.1 is a CR, not fixed in place | `rust-toolchain.toml`, `crates/rumi-validate/tests/toolchain.rs` | `toolchain::rustc_and_clippy_are_the_pinned_release` (unskipped), full `scripts/check.sh` | [#1037], [#1038] |
| [#1045] | rumi-validate README: the toolchain test runs by default (CR [#1043]) | from review M1 round 1 finding 1: the Test section drops the "skipped, `#1037`" parenthetical and says the test runs by default and fails naming both releases under an override, because [#1039] unskipped it and its Files missed the README; considered dropping the sentence, ruled out: the README's how-to-test should name the test | `crates/rumi-validate/README.md` | none new (doc only); `toolchain::rustc_and_clippy_are_the_pinned_release` runs without `--include-ignored` | none |
| [#1044] | `pinned_channel` ignores a trailing TOML comment | from review M1 round 1 finding 2 (backlog, pulled in): cut the `channel` value at `#` before trimming, in a pure helper over the file's text so a unit test needs no file, because an inline comment would turn the test red for a parse reason; considered a TOML dependency, ruled out by [#1037]'s Approach (a line match) | `crates/rumi-validate/tests/toolchain.rs` | `toolchain::channel_ignores_a_trailing_comment` | none |
| [#1046] | `channel_in` reads a single-quoted channel | from review M1 round 2 finding 1 (backlog, pulled in): strip `'` as well as `"` from the value, because a TOML literal string would turn the test red for a parse reason; considered a TOML dependency, ruled out by [#1037]'s Approach (a line match) | `crates/rumi-validate/tests/toolchain.rs` | `toolchain::channel_reads_a_literal_string` | none |
| [#1062] | Restore `elastic.rs` test dropped by the catch-up merge (CR [#1061]) | from review M1 round 4 finding 1: copy `displacement_is_one_triple_per_node_in_node_order` verbatim from `origin/main` back between `uniform_temperature_rise_with_rollers_expands_freely` and `stacked_cubes_expand_by_their_own_alpha`, because the merge `48c2d5d` took the plan's side for the whole file and ADR-0011 forbids deleting a test; considered amending the merge commit, ruled out: review round 4 names `48c2d5d` | `crates/rumi-fem/src/elastic.rs` | `elastic::tests::displacement_is_one_triple_per_node_in_node_order` (restored) | none |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A machine's `cargo` is not rustup's (Homebrew Rust), or rustup cannot fetch 1.99.1 there | that machine's gate still runs its own stable | O1's test fails there, naming both versions; kill criterion R / R4 asks the user |
| Tests behave differently on 1.99.1 | low: measured green at `76cf88d` (Constraints); a plan that lands on `main` first can still bring one | the pin item's stop condition: a CR, not a fix in place |
| `RUSTUP_TOOLCHAIN` or `cargo +<other>` overrides the file | the gate runs another release | the test compares with the file's channel, so an override to another release fails it |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-24 headless: scope as roadmap row R; pinned release 1.99.1; three items in one milestone; no Core; [#1027] absorbed, [#1028] and [#81] related (row: Choose, add or reorder rows).
- 2026-10-24 headless: O1 reads the row's "`cargo clippy --version` names the pinned release" as "clippy is the same build as the pinned rustc" (hash and date), because clippy prints `clippy 0.1.99`, never `1.99.1` (critic finding 2) (row: Choose, add or reorder rows).
- 2026-10-24 headless: critic findings applied: `[toolchain]` table spelled out (1), O1's clippy rule (2), the test's working directory dropped and the rustup inheritance recorded (3), the pin item's worker gate is the full `check.sh` (4a), Constraints corrected and the 1.99.1 test run recorded (5, 6), the quirks line in item 1 (8), the `scripts/tests` alternative named and ruled out by no Core (10). Rejected: adding `rust-toolchain.toml` to `check.sh --fast`'s fall-through (4b), `scripts/` is Core and row R has none (a follow-up CR if a bump hurts); asserting `RUSTUP_TOOLCHAIN_SOURCE == "toolchain-file"` (3), rustup-internal, and the rustc half already fails on a non-rustup cargo or an override. No contested Approach cell (row: Choose, add or reorder rows).
- 2026-10-24 headless: plan approved (row: Choose, add or reorder rows).
- 2026-10-24 headless: review M1 round 1: CR [#1043] (stale `rumi-validate` README line, non-Core doc) accepted as item [#1045] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: backlog [#1044] into M1 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: backlog [#1046] into M1, review M1 round 2 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: review M1 round 3: 0 blocking, nothing pulled in; rounds 1/2/3 counted 2/1/0 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: M1 not accepted headless: O2's laptop run is [HUMAN], so a demo request goes to the user (row: milestone acceptance within the plan).
- 2026-10-24 [#1047] (user): go
- 2026-10-24 headless: catch-up merge `48c2d5d` (conflict in `elastic.rs`); review M1 round 4: CR [#1061] (merge dropped main's test, blocking) accepted as item [#1062]; backlog [#1063] (`check-immutable.sh` gap, Core) stays a plain issue (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: review M1 round 5: 0 blocking, nothing pulled in; CR [#1061] resolved by [#1062] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: `CLAUDE.md` commands re-verified on MacMini2 after the catch-up: full `scripts/check.sh` and `scripts/check.sh --fast` green (Gmsh venv on `PATH`), `rumi tools` lists the tools, `rumi-mcp-mesh`, `rumi-mcp-thermal`, `rumi-mcp-structural` are `rumi-mcp`'s bins, `docs/agent-guide.md` exists; `scripts/setup.sh` (from `main`) parses and is executable, not run (it installs tools; every tool it installs is present, since the gate is green).
- 2026-10-24 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
- 2026-10-24: Status done.

[#1027]: https://github.com/ELEOptics/rumi/issues/1027
[#1028]: https://github.com/ELEOptics/rumi/issues/1028
[#1036]: https://github.com/ELEOptics/rumi/issues/1036
[#1037]: https://github.com/ELEOptics/rumi/issues/1037
[#1038]: https://github.com/ELEOptics/rumi/issues/1038
[#1039]: https://github.com/ELEOptics/rumi/issues/1039
[#1043]: https://github.com/ELEOptics/rumi/issues/1043
[#1044]: https://github.com/ELEOptics/rumi/issues/1044
[#1045]: https://github.com/ELEOptics/rumi/issues/1045
[#1046]: https://github.com/ELEOptics/rumi/issues/1046
[#1047]: https://github.com/ELEOptics/rumi/issues/1047
[#81]: https://github.com/ELEOptics/rumi/issues/81
[#965]: https://github.com/ELEOptics/rumi/issues/965
[#1061]: https://github.com/ELEOptics/rumi/issues/1061
[#1062]: https://github.com/ELEOptics/rumi/issues/1062
[#1063]: https://github.com/ELEOptics/rumi/issues/1063
