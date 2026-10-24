# Plan #1066: Immutable-test gate

Status: done 2026-10-24
Branch: `plan/1066-immutable-test-gate` PR: #1069 Depends on: none Roadmap: `agent_docs/roadmap.md`, row S

## Problem

`scripts/check-immutable.sh`, the gate ADR-0011 rests on, flags only a removed assertion-macro line, a
removed tolerance `const` and a removed literal `let`. At `48c2d5d` (plan [#1036]'s catch-up merge) the diff
deleted the whole `#[test] fn displacement_is_one_triple_per_node_in_node_order`, whose one check is a
helper call (`assert_field(...)`), and the script exited 0 ([#1063], CR [#1061], restored by [#1062]): the
check passes the change it exists to refuse. A second, smaller gap: no test pins that a longer label name
(`tests-changed-approved-later`) does not count as approval ([#452]).

## Outcomes

What is observably true when this plan is done. Each one has an acceptance test.

| ID | Outcome | Acceptance test (given / when / then) | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | A deleted `#[test]` fails the gate, whatever its body, unless the PR carries `tests-changed-approved` | Given a scratch repo in `48c2d5d`'s shape (base: `#[test] fn a` whose only check is a helper call `check(...)`, and `#[test] fn b`; the work branch deletes `a` whole and adds `#[test] fn c` with the same helper call), when `scripts/check-immutable.sh` runs with a stub `gh` reporting no PR, then it exits 1 and prints `crates/a/src/lib.rs:<line> removed test a`; with the stub reporting `tests-changed-approved`, it exits 0. Also: a renamed test exits 1 (a rename is a labelled change, row S); a test moved to another file exits 0; a deleted test with `#[should_panic]`, `#[ignore = "..."]` or a doc comment between `#[test]` and `fn` exits 1; deleting one of two same-named tests in different files exits 1; deleting a whole test file (an unstaged `rm`, what `check.sh --fast` sees before a commit) exits 1; a base whose `crates/` has no `#[test]` and an unchanged tree each exit 0 without calling `gh` | spec ADR-0011 (Decision: changing an existing test needs the human's approval), [#1063] and roadmap row S (exit criterion; the fix keys on test names) | `scripts/tests/check-immutable-deleted.test.sh` |
| O2 | A label whose name only starts with `tests-changed-approved` does not excuse a hit | Given the label test's scratch repo with an edited expected value, when the stub `gh`'s only label is `{"name":"tests-changed-approved-later"}`, then `scripts/check-immutable.sh` exits 1 | spec [#452] (the label counts only as the exact `"name"` value, the script's header) | `scripts/tests/check-immutable-label.test.sh` (new case) |
| O3 | The name check is not noise: it fires on no PR that deletes no test | Given this plan's own branch and the head of every open plan PR ([#980] today), when the name check runs on each against its merge base with `origin/main` (recipe in M1's Demo), then the number of PRs on which it reports a name while the PR deletes no test (renames and moves included, as the kill row counts them) is 0; and on `b09ff85` (base) against `48c2d5d` (head) it names `displacement_is_one_triple_per_node_in_node_order` and nothing else | measurement (roadmap Kill criteria, row S; measured by the planner on 2026-10-24: 0 names lost on [#980]'s branch, head 9dccf01 against 3a9df3d; 1 on `48c2d5d`; the critic got the same) | M1 demo (below), logged in the Change log |

## Non-goals

- The five awk-lexer gaps ([#358], [#363], [#365], [#350], [#448]): OQ-12's default stands (patch only what fails open on a form the tree has; none has a form in `crates/` an assertion reads today). The name check adds no lexer rule. ast-grep (OQ-12's alternative) is a new dependency, the user's: not taken.
- A removed-`#[test]`-line rule: the move excuse ("each added line excuses one removed copy") lets any added `#[test]` line excuse a removed one, so it passes `48c2d5d` (row S, review 2026-10-24 finding 7). [#1063]'s other suggestion, a removed `fn <name>()` line inside a test module, misses tests in `crates/*/tests/*.rs` (no `mod tests` there) and goes through the same line-diff and move excuse; the name multiset answers both.
- A `CLAUDE.md` clause naming a removed test beside "an existing assertion, tolerance or expected value": row S lists `CLAUDE.md` as not in the row, and plan [#965]'s catch-up is blocked on a `CLAUDE.md` conflict ([#1065]). Deleting a test is changing it under the existing wording; the rule's details live in the script's header and `agent_docs/testing/README.md`.
- libtest `cargo test -- --list` on a built base tree: exact, but builds the base tree in a second worktree on every gate run (minutes) and needs every crate to compile at base.
- Detecting a test whose body was hollowed out but whose name stays (the assertion, tolerance and literal rules cover what they cover; the rest waits for a case).
- [#324] (who set the label: needs a design), [#364] (deliberate local tampering), [#362] (`lint-predicates.sh`), [#1057] (Python tool tests, `test-scripts.sh`): Deferred rows, unchanged.
- Tests outside `crates/` (`tools/`, `scripts/tests/`): the script's scope is `crates/`, as today.

## Existing issues

| Issue | Bucket (absorb / supersede / related) | Where or why |
| -- | -- | -- |
| [#1063] | absorb | M1, the name check ([#1068]) and its test ([#1067]) |
| [#452] | absorb | M1, [#1067]: one new case in `check-immutable-label.test.sh` |
| [#324] | related | Deferred: the actor check needs a design |
| [#350], [#358], [#363], [#365], [#448] | related | OQ-12: the default (wait) stands; Deferred |
| [#364] | related | Deferred: deliberate local tampering |
| [#362] | related | `lint-predicates.sh`, not this script |
| [#1057] | related | Deferred to PR [#980] merged or the next plan listing `scripts/test-scripts.sh` |
| [#44] | related | an ADR-0011 history question for the human (a replaced test, 3508a3b); the name check would flag that shape from now on, but the issue asks about the past change |

## Constraints and assumptions

- The script's other side is the working tree, not `HEAD`: `git diff "$base" -- crates` and the untracked
  `crates/*.rs` files are what it checks today (the gate runs before the commit, `check.sh --fast`). The name
  set on that side is `git grep --untracked --no-recurse-submodules` over the working tree; the base side is
  `git grep <base>`; both on the pathspec `'crates/*.rs'` (the script's scope, line 25's form), so a README
  code sample cannot enter the set. (Row S says "at `HEAD`"; the working tree is the same at a push and also
  covers the pre-commit run.) An unstaged `rm` and a staged `git rm` of a tracked file both drop its names; a
  `.gitignore`d `.rs` is not read (critic, verified in a scratch repo).
- `~/.gitconfig` on this Mac sets `submodule.recurse = true`, and `git grep --untracked` under it is fatal
  (`--untracked not supported with --recurse-submodules`, rc 128, git 2.56.0): `--no-recurse-submodules` is
  required. The script tests run under the user's global config, so they catch a regression.
- `git grep -A3` on a tree prints `<sha>:<path>:<n>:<text>` for a match and `<sha>:<path>-<n>-<text>` for a
  context line, with `--` between groups; paths contain `-` (`rumi-fem`), so the awk keys on the `:<n>:` and
  `-<n>-` fields, not on `:` alone.
- No existing script-test scratch tree deletes or renames a `#[test]` fn (`check-immutable-expected.test.sh:74`
  builds `#[test] fn names()` and keeps it in every case), so no existing script test changes verdict.
- No script test uses exit 77 yet: [#1067]'s is the first skip.
- Test forms in `crates/` (measured 2026-10-24, 475 `#[test]` lines): the `fn` follows `#[test]` on the next
  line in 467, two lines later in 5, three in 3 (`#[should_panic(...)]`, doc comments, `// oracle:` lines,
  a blank line between). `#[test]` inside `proptest! { ... }` is followed by a plain `fn name(`. No
  `#[tokio::test]`, `rstest` or macro-generated test `fn`. Test names repeat across files
  (`derivative_eval`, `export_matches_nodal`), so the set is a multiset (a count per name).
- `git grep`'s `-E` is POSIX ERE: `\s` does not match whitespace there (`^\s*#\[test\]` finds 121 of the 475);
  use `[[:space:]]`.
- `git grep` exits 1 on no match and above 1 on an error. POSIX `sh` has no `pipefail`: each stage writes its
  own file and its status is checked, as the script already does, so a broken `git` fails the gate.
- The name hits join the existing `$tmp/hits` (`<file>:<line>\t<kind>`), so the message format, the
  `tests-changed-approved` label lookup and "`gh` only after a hit" stay one code path.
- Script tests are written with the Write tool, never a Bash heredoc (CR [#344], CR [#444]: the headless hook
  refuses a heredoc whose scratch-repo lines name a push).
- A skipped script test exits 77 and prints `skip: #<issue>: why` unless `INCLUDE_IGNORED=1`
  (`scripts/test-scripts.sh`).

## Decisions

- ADR-0011 (tests are immutable): relied on; the name check is its "CI diffs test files" for a deleted test.
  No new ADR: the check enforces the accepted decision, with no new alternative to record.
- OQ-12 raised at scoping, as row S says: the default stands (patch only what fails open on a form the tree
  has); ast-grep is not taken. The user can still pick it, as a CR on this plan or a later row.
- Core changes, approved with the plan (`scripts/` is Core, `CLAUDE.md`):
  - `scripts/check-immutable.sh`: the name check (M1, [#1068]) and its header.
  - `scripts/tests/check-immutable-deleted.test.sh`: new (M1, [#1067]; unskipped by [#1068]).
  - `scripts/tests/check-immutable-label.test.sh`: one appended case (M1, [#1067]; an added test, ADR-0011).

## Milestones

### M1: a deleted test fails the gate ✅ done 2026-10-24 GitHub: `P1066 M1: a deleted test fails the gate`

Demo: `sh scripts/test-scripts.sh` shows `check-immutable-deleted: pass` and `check-immutable-label: pass`
with every other script test passing; the full `scripts/check.sh` is green on the pushed head. O3: for the
plan's own branch and each open plan PR head `<h>` (`gh pr list --state open`), with `<b>` its merge base with
`origin/main`, the orchestrator lists the names lost,
`comm -23 <(names <b>) <(names <h>)` where `names <ref>` is the script's own `git grep -n -A3 -E
'^[[:space:]]*#\[test\]' <ref> -- 'crates/*.rs'` and awk, sorted; then does the same for `b09ff85` against
`48c2d5d`. It logs per PR the names lost and whether the PR deletes a test, in the Change log. Proves: O1, O2, O3

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| [#1067] | O1 acceptance test, skipped; O2's label case | forced (`workflow.md`, TDD: the first item writes the acceptance tests skipped). O1: a new script test in `check-immutable-wrapped.test.sh`'s shape (bare origin, `main`, `work` branch, stub `gh` on `PATH`, one `run <name> <want-exit> <pattern>` per case, reset between cases), skipped with exit 77 and `skip: #1066: unskipped by M1's last item` unless `INCLUDE_IGNORED=1` (the first exit-77 skip among the script tests, matching `test-scripts.sh`'s `^skip: #[0-9]+: .*[^ ]$`), because row S asks for a new `scripts/tests/check-immutable-*.test.sh` for this case; considered appending to `check-immutable.test.sh` (row S: no existing script test is edited for it). O2: one block appended after the last `fi` of `check-immutable-label.test.sh`, a stub whose only label is `{"name":"tests-changed-approved-later"}`, exit 1 wanted, reusing the first case's `301.0` edit with no reset (a reset would empty the hits), because row S and [#452] ask for a new case in that file; considered a new file (a second copy of the same scratch setup). O2 passes today (the code is right, [#452]): its red is shown on a scratch copy of the script with the closing quote of the label `grep` deleted, recorded on the issue | `scripts/tests/check-immutable-deleted.test.sh` (new), `scripts/tests/check-immutable-label.test.sh` | `sh scripts/tests/check-immutable-deleted.test.sh` prints `skip: #1066: ...`, exit 77; `INCLUDE_IGNORED=1 sh scripts/tests/check-immutable-deleted.test.sh` fails its delete, rename, attribute-between, doc-comment-between, duplicate-name and whole-file cases on today's script, each exiting 0 (the red; the move, no-test base and unchanged-tree cases pass today); `sh scripts/tests/check-immutable-label.test.sh` exit 0 | none |
| [#1068] | The name check; unskip O1 | A multiset of `#[test]` `fn` names, base tree against working tree: `git grep -n -A3 -E '^[[:space:]]*#\[test\]' "$base" -- 'crates/*.rs'` and `git grep --untracked --no-recurse-submodules -n -A3 ... -- 'crates/*.rs'` (exit 1 = no names, above 1 fails the gate), read by one awk that keys on the `:<n>:` match and `-<n>-` context fields, and after a `#[test]` line skips attribute, comment and blank lines and takes the identifier after `fn`; a name whose count falls prints `<base file>:<fn line>\ttest <name>` into `$tmp/hits` for each base occurrence beyond the working tree's count, because it keys on what disappears, not on which lines changed (identical `#[test]` lines excuse each other under the move rule, row S), needs no build, and reuses the hits loop and the label lookup; considered libtest `--list` on a built base tree (minutes per gate run, Non-goals), a (file, name) set (flags every test moved to another file: the false positive the row's kill criterion counts), and tracked-only `git grep` plus the script's untracked list from line 25 (that list is concatenated contents with no file names, so a hit could not name its file; `--no-recurse-submodules` is the smaller diff). The message loop gives it `removed test <name>`: `check-immutable: crates/rumi-fem/src/elastic.rs:621 removed test displacement_is_one_triple_per_node_in_node_order; needs an ADR and the tests-changed-approved label (ADR-0011)`, exit 1. Unskip: an Edit whose old text is the exact skip guard (`workflow.md`, TDD). Docs (four files: the script, its test, and two doc lines the rule's owners need, kept in this item so they never describe a rule not yet enforced): the script's header gains the rule with its semantics (a multiset of names, `crates/*.rs`, the working tree with untracked files; a rename is a hit, a move to another file passes); `agent_docs/testing/README.md`, Immutability, gains "a removed `#[test]` function (by name: a rename counts, a move to another file does not)"; `agent_docs/knowledge/11-quirks.md` gains two lines: `\s` in `git grep -E` matches no whitespace, and `submodule.recurse=true` makes `git grep --untracked` fatal | `scripts/check-immutable.sh`, `scripts/tests/check-immutable-deleted.test.sh`, `agent_docs/testing/README.md`, `agent_docs/knowledge/11-quirks.md` | `sh scripts/tests/check-immutable-deleted.test.sh` exit 0 (unskipped); `sh scripts/test-scripts.sh` all pass; `sh scripts/check-immutable.sh` exit 0 on the plan branch | [#1067] |
| [#1071] | CR [#1070]: the name check ignores git colour config | `--no-color` on both `git grep` calls, because the awk reads git grep's plain `<path>:<n>:` / `<path>-<n>-` fields and the script already turns colour off on `git diff` and `gh`; considered `-c color.ui=never` per call (two keys, `color.ui` and `color.grep`, where one flag covers both). One added case deletes `a` under `color.ui=always` (env `GIT_CONFIG_*`, that run only), wants exit 1, placed before the no-test-base block, because a case after it has no test to delete; considered a new test file (a second scratch setup) | `scripts/check-immutable.sh`, `scripts/tests/check-immutable-deleted.test.sh` | the new case: exit 0 on today's script (red), exit 1 after; `sh scripts/tests/check-immutable-deleted.test.sh` exit 0 | none |
| [#1072] | Drop the no-op `--exclude-standard` (review M1 round 1, finding 2) | Remove the flag and its comment clause, because `git grep --untracked` already skips ignored files (the flag matters only with `--no-index`); considered keeping it with a corrected comment (a no-op flag invites reliance). One added case: a `.gitignore`d `.rs` holding a deleted test's copy does not excuse the deletion (exit 1); red on a scratch copy with `--no-exclude-standard` | `scripts/check-immutable.sh`, `scripts/tests/check-immutable-deleted.test.sh` | `sh scripts/tests/check-immutable-deleted.test.sh` exit 0 | [#1071] |
| [#1073] | Testing README: the removed-test clause fits its sentence (review M1 round 1, finding 3) | "or removes a `#[test]` function (by name, in any file under `crates/`: ...), unless a removed line is added elsewhere (a move)", because it is the reviewer's stated fix and keeps the list's verb form; considered a separate sentence (longer, same content) | `agent_docs/testing/README.md` | docs only; `scripts/check.sh --fast` green | none |
| [#1074] | Colour case's config leaks past its run under bash `sh` (review M1 round 2, finding 1) | `unset GIT_CONFIG_COUNT GIT_CONFIG_KEY_0 GIT_CONFIG_VALUE_0` after the colour case's `run`, because assignments before a function call persist in bash POSIX mode (macOS `/bin/sh`) and it keeps `run`'s `fail=1` in the parent shell; considered a subshell (loses `fail=1`) | `scripts/tests/check-immutable-deleted.test.sh` | on a scratch script without `--no-color`, only the colour case fails (red: the ignored-file case fails too); `sh scripts/tests/check-immutable-deleted.test.sh` exit 0 | none |

## Risks and spikes

| Risk | Impact | Spike or mitigation |
| -- | -- | -- |
| A rename or a move is flagged on PRs that delete no test (row S's kill criterion) | the label is put on by habit and stops meaning approval | a move across files passes (multiset by name); a rename fails by design (row S). O3 measures it on the open plan PRs at the demo; the kill row fires on a second false positive |
| `git grep` with no match exits 1, read as an error, or an error read as no match | the gate fails on a tree with no tests, or fails open | exit 1 is "no names", above 1 fails the gate; a case in [#1067]'s test runs a base whose `crates/` has no `#[test]` |
| Row S's Scope cell makes a rename a hit by design, while its kill row counts a flagged rename as a false positive | the kill row fires on a deliberate behaviour | O3 counts the kill row's signal as written (renames included); rewording the kill row is a roadmap change, left to `/roadmap` and logged here, not made by this plan |
| A `#[test]` more than three lines above its `fn` | its name is missed on both sides, so its deletion passes | `-A3` covers every form in the tree today (Constraints); the awk keeps looking until a `fn` line or the end of the context, and a missed name is symmetric (missed at base and head alike) |

## Change log

One bullet per entry (bare lines render as one paragraph).

- 2026-10-24 headless: S planned from the row; [#1063] and [#452] absorbed as the row says; the lexer gaps, [#324], [#364], [#362] and [#1057] related (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-24 headless: OQ-12 raised at scoping: the default stands (no ast-grep; the name check adds no lexer rule); not escalated, because the default adds no dependency and the row says it stands unless the user picks ast-grep (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-24 headless: the name check's other side is the working tree (tracked and untracked), not `HEAD` as the row words it, because the script already checks the working tree and runs before the commit (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-24 headless: names as a multiset, not a (file, name) set, so a move to another file passes and a duplicate name's deletion fails (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-24 headless: O3 added (the kill criterion's measurement at the demo), measured by the planner first: 0 names lost on [#980]'s branch, 1 (`displacement_is_one_triple_per_node_in_node_order`) on `b09ff85` against `48c2d5d` (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-24 headless: plan critic (claude-fable-5-1) applied: finding 1 (blocking: `git grep --untracked` is fatal under the user's `submodule.recurse=true`; `--no-recurse-submodules` added, verified rc 1 against rc 128), 2 (the unstaged `rm` case), 3 (pathspec `'crates/*.rs'`), 5 (the `:<n>:`/`-<n>-` fields), 6 (O3 states the kill row's signal and a demo recipe; the rename/kill-row conflict is a Risks row, not a roadmap edit), 7 ([#1063]'s `fn`-line suggestion answered in Non-goals), 9 (four files in item 2, said so), 10 (the header's semantics, two quirk lines), 11 (no existing script test changes verdict, in Constraints), 12 (both test choices cite row S), 13 (the untracked-list alternative named and ruled out), 14 (the label case reuses the first edit, no reset); 4 confirmed the measurements. Rejected: 8 (a `CLAUDE.md` clause), because row S puts `CLAUDE.md` out of the row and plan [#965]'s catch-up is blocked on a `CLAUDE.md` conflict ([#1065]); Non-goals says so (row: Choose, add or reorder rows; scope inside the row).
- 2026-10-24 headless: approved: 3 outcomes, 1 milestone, 2 work items; oracles `spec` (O1: ADR-0011, [#1063], row S; O2: [#452]) and `measurement` (O3: the kill row); Core changes `scripts/check-immutable.sh` and two `scripts/tests/` files approved with the plan as rows F, G, I and N listed theirs; no Approach cell contested (row: Choose, add or reorder rows; milestone acceptance within the plan).
- 2026-10-24 headless: Review M1 round 1 (code-reviewer): 1 blocking, 2 backlog. Finding 1 filed as CR [#1070], accepted by the orchestrator (keeps every invariant; `scripts/check-immutable.sh` is approved with the plan), fix item [#1071] (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: backlog [#1072] into M1 (row: milestone acceptance within the plan).
- 2026-10-24 headless: backlog [#1073] into M1 (row: milestone acceptance within the plan).
- 2026-10-24 correction: [#1068]'s commit (1375a0b) says `--exclude-standard` keeps ignored files out of `git grep --untracked`; it is a no-op there (git already skips them, checked in a scratch repo). [#1072] removes it.
- 2026-10-24 headless: Review M1 round 2 (code-reviewer): 0 blocking, 1 backlog; CR [#1070] resolved. Backlog [#1074] into M1 (row: milestone acceptance within the plan).
- 2026-10-24 headless: review M1 round 3: 0 blocking, nothing pulled in; rounds 1/2/3 counted 3/1/0 (row: Split, CR triage, commit order, wave dispatch).
- 2026-10-24 headless: O3 measured with the script's own `git grep` and awk (cut from `scripts/check-immutable.sh` at 6e663e7): this plan's branch (64add66..6e663e7) 475 names at both ends, 0 lost, deletes no test; [#980] (3a9df3d..9dccf01) 470 to 504 names, 0 lost, deletes no test; `b09ff85`..`48c2d5d` 471 to 474, 1 lost: `displacement_is_one_triple_per_node_in_node_order`. False positives: 0. The extractor reads 475 names from 475 `#[test]` lines at 6e663e7.
- 2026-10-24 headless: M1 accepted: every acceptance test has a machine oracle (O1, O2: script tests green; O3: measurement above), and M1 exercised no `proposed` ADR (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-24 headless: `CLAUDE.md` commands re-verified: `scripts/setup.sh`, the Gmsh venv `PATH`, `scripts/check.sh` (full, green on every push), `scripts/check.sh --fast`, `rumi tools` (lists `mesh`, `inspect`, ...), and the `rumi-mcp-mesh`, `rumi-mcp-thermal`, `rumi-mcp-structural` binaries all exist and run; no command changed.
- 2026-10-24 headless: plan done; roadmap row S marked done (row: Choose, add or reorder rows (`/roadmap next`), milestone acceptance within the plan).
- 2026-10-24 headless: merge through merge.sh (row: Merge a plan PR that `director/merge.sh` accepts).
