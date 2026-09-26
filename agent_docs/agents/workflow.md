# Agent workflow

The same in every repo. Source: `itrumper/agents`, `workflow/`. Installed and updated by
`~/code/agents/workflow/adopt.sh <repo>` (or `--all --pr` for every repo). Updates are 3-way merged, so a local
edit survives, but a rule that differs per repo belongs in `CLAUDE.md`, not here.

## The chain
Goal → plan → milestone → work item (issue) → test → commit. Each link names its parent: a work-item
commit cites its issue, an issue its plan milestone or CR, a plan item its outcome.

## Roles
| Role | Runs as | Does | Never |
|---|---|---|---|
| You | the human | state the goal, answer the interview, approve the plan, demo each milestone, decide scope and invariant CRs, merge | |
| Planner | `/plan` in the main session | interview, write the plan, create issues, milestones, branch and draft PR | writes code |
| Orchestrator | `/orchestrate` in the main session | dispatch workers, verify, commit, triage CRs, keep plan status | writes feature code, merges |
| Worker | `worker` subagent | one issue: failing test, minimum code, gate green | commits, touches files outside its issue, changes scope |

## Artifacts (same paths everywhere)
| What | Where |
|---|---|
| Plan | `agent_docs/plans/<plan-issue>-<slug>.md`, from `agent_docs/plans/0000-template.md`. A plan that predates adoption keeps a date id, `YYYY-MM-DD-<slug>.md`, and has no plan issue |
| Roadmap | `agent_docs/roadmaps/<slug>.md`, from `agent_docs/roadmaps/0000-template.md`: a goal bigger than one plan, as an ordered list of plans plus the tables they share. Living: edited as plans land |
| Roadmap issue | GitHub issue, label `roadmap`, body a link to the roadmap file. Plan issues and issues parked for a later row are its sub-issues (`gh issue create --parent <r>`), so GitHub shows its progress |
| Plan issue | GitHub issue, label `plan`. Its number is the plan id `<n>` |
| Work item | GitHub issue, label `work-item`, template `work-item.md`, GitHub milestone `P<n> M<k>: <title>` |
| Change request | GitHub issue, label `cr`, template `cr.md` |
| ADR | `agent_docs/adr/NNNN-slug.md`, from `0000-template.md` |
| Gate | `scripts/check.sh`: everything CI runs. `scripts/check.sh --fast`: only what the uncommitted change affects. Both repo-specific |
| Agent entry | `CLAUDE.md`: commands, invariants, core paths |

## Flow
1. `/plan <goal>`: the interview leads to an approved plan. It is committed on branch `plan/<n>-<slug>`,
   the issues and milestones are created, and a draft PR is opened.
2. `/orchestrate`: work items in waves (below), one commit per issue, the full gate and a push after each wave.
3. End of each milestone: acceptance tests green, you demo, you say go.
4. End of plan: when every work item is done and CI is green, the orchestrator takes the PR out of
   draft and marks it ready for review. You review and merge it with a merge commit or a rebase. Never
   squash: that erases the issue-to-commit trail.

Resume at any time with `/orchestrate`. State lives in the plan file and the issues, not in a session.

## Speed
- **Parallel plans first.** Independent plans run at the same time, each in its own session, clone or
  Mac, with nothing to merge inside a plan. The planner says which plans are independent.
- **Fast gate per item, full gate per wave.** Workers and the orchestrator's per-item check run
  `check.sh --fast`. The orchestrator runs the full `check.sh` after each wave, before pushing.
- **Waves.** A wave is the items of a milestone not yet `done` whose `After` items are all `done`. By default a wave
  runs one item at a time in the main tree. Items run in parallel, each in an isolated worktree, only
  when `CLAUDE.md` says `Parallel waves: max <N>` (N ≤ 3) and the items' files and tests are pairwise
  disjoint. Turn it on only where builds are cheap: every worktree builds cold, parallel builds share
  the CPU, and a clash appears only after integration.

## Plans
- One plan = one branch = one PR. At most 4 milestones and 15 work items. Bigger means sequential plans,
  ordered in a roadmap. A plan on a roadmap names it in its header; the planner scopes only the next row.
- Milestones are vertical slices: each can be demoed end to end. Nothing horizontal ("the storage layer") ships alone.
- M1 is the walking skeleton: the thinnest end-to-end slice, in production code, gate green. An ADR the plan
  rests on whose premise the code has not tested yet stays `proposed`, and M1 exercises it once. The M1 demo
  gives each such ADR a verdict. Go: the ADR is accepted, its Decision rewritten to what was built and a
  Verdict section saying what the skeleton measured and changed. No-go: a CR revises the plan. A spike
  answers a question without production code; a skeleton answers it with the code the plan keeps.
- Every outcome has an acceptance test. Every work item serves an outcome. Cut items land in Non-goals, not in the void.
- Before scoping, the planner checks open issues, plans in progress and rejected CRs. Each related issue is
  absorbed (the plan delivers it), superseded (the plan makes it moot) or left open, and the user confirms
  which. Absorbed and superseded issues close with the plan's PR.
- Core changes listed in the approved plan are approved with it. After approval, scope changes only
  through a CR you accept, and each is recorded in the plan's Change log.

## Work items
- One or two source files plus their tests, one behaviour, one stop condition. Bigger means split.
- Spike: timeboxed, answers a question, output is an issue comment or an ADR, no production code. The only TDD exemption.

## TDD
1. Write the failing test first and run it. Its failure goes into the issue comment.
2. Write the minimum code that passes.
3. Run `scripts/check.sh --fast`. Green or not done. The full gate runs at the end of the wave.
- Acceptance tests: the first item of each milestone writes them skipped, citing the issue
  (`#[ignore = "#14"]`, `it.skip`). The last item unskips them. A milestone with a skipped acceptance test is not done.
- Enforced by `scripts/check-tests-touched.sh` (pre-commit hook, and in CI for each commit). Source
  paths are in `scripts/workflow.env`. Never `--no-verify`.

## Commits
- One commit per work item. Subject: `M<k> #<issue>: <what changed>`. Body: why, in one or two lines.
  Plan and status commits: `Plan #<n>: <what>`. Other commits need no issue. Never start a subject with
  `#`: git strips it as a comment.
- Only the orchestrator commits. Push after each wave, once the full gate is green.
- Issues close when the PR merges, and only through the PR body: GitHub links and closes issues listed
  there (`Closes #<n>`), not ones named in commit messages. The PR body has one `Closes #<n>` line for
  the plan issue, every work item, and every absorbed or superseded issue. The orchestrator keeps that list current. A
  committed item is labelled `done`; it stays open until the merge.

## Core, CRs, ADRs
- Core = the paths under "Core" in `CLAUDE.md`, plus `CLAUDE.md`, `agent_docs/adr/`, and the scope of an approved plan.
- A core change the plan did not list needs a CR issue. A worker that needs one stops and returns a CR
  draft. Never implement it in the item that found the need. A core path listed in an issue's Files is
  allowed: the approved plan or an accepted CR put it there.
- A CR parks its item, not the plan. The orchestrator discards the item's partial changes, labels it
  `blocked`, and carries on with other ready items. The accepted core change becomes a work item that
  the parked item runs `After`. CRs that need you are asked together at the end of the wave.
- Who decides: the orchestrator decides CRs that keep every invariant. You decide CRs that change an
  invariant, an ADR, or plan scope. A decision is a comment, a label (`cr:accepted` or `cr:rejected`)
  and a reason. An accepted CR becomes work items in the current milestone. Rejected CRs stay, so the
  question is not asked twice.
- ADR: for a decision that constrains future work and had a real alternative. Written `proposed`; accepted
  when the plan is approved, or at the M1 verdict if the skeleton tests it. Once accepted it is
  never edited. Supersede it with a new ADR.

## Done
- Work item: its test was red, then green. `check.sh --fast` is green. Only its files changed. Committed, labelled `done`, the red and green output on the issue, and listed in the PR body.
- Wave: its items committed, full `check.sh` green, pushed.
- Milestone: all its items `done`, acceptance tests unskipped and green, CI green, demoed.
- Plan: every milestone done, docs updated where behaviour changed, `CLAUDE.md` commands re-verified
  with a dated heading, Status: done, `Closes #<n>` in the PR body for the plan issue and every work item, PR ready.

## Anti-patterns that fail review
- "While I was here" changes. A `TODO` without an issue. Commented-out code.
- A test that asserts on a fixture made in the same item without a recorded source.
- Counts or measurements in `CLAUDE.md`. They rot.
- Parallel workers in one working tree.
