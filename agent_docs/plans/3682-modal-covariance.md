# Plan #3682: Modal covariance

Status: done 2027-01-01
Branch: `plan/3682-modal-covariance` PR: #3686. Depends on: none. Roadmap: none
Course check: none — one additive readout. Switch signal: changes to existing RMS or unit behavior.

## Problem

Consumers need signed modal cross terms. Recovering each by subtracting squared RMS combinations is expensive and loses precision.

## Outcomes

| ID | Outcome | Acceptance test | Oracle | Test |
| -- | -- | -- | -- | -- |
| O1 | Read one pair by index | Reproduce each component and a mixed projection | property of a quadratic form in mm² | rumi-fem shake |

## Non-goals

No solver or unit changes. No client policy.

## Existing issues

CR #3683 covers the additive public surface.

## Constraints and assumptions

Use existing area units. Preserve signed cross terms and the current RMS path.

## Decisions

Expose individual checked entries to avoid exposing matrix storage or inventing a new unit type.

## Milestones

### M1: Modal covariance ✅ done 2027-01-01

Demo: run the two-mode acceptance test. Proves O1.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3684 | Read one covariance | Read stored entries because reconstruction loses precision | `crates/rumi-fem/src/shake.rs`, `crates/rumi-fem/tests/base_shake.rs` | RMS projection | #3683 |
| #3685 | Document the accessor in the response summary | State the unit, mode order and missing entries because review round 1 found them omitted | `crates/rumi-fem/README.md` | none: documentation | #3684 |

## Risks and spikes

Check metre versus millimetre scaling and invalid indices.

## Change log

- 2027-01-01 Isolated branch based on consumer revision d25bac81.

- 2027-01-01 Automated M1 demo passed. The two-mode test reproduces the single-mode and mixed RMS projections from the signed entries and rejects invalid indices. Review found one documentation omission. #3685 updated the response summary and the second review returned zero findings. The solver and RMS implementation are unchanged.

- 2027-01-01 #3687 (user): merge

- 2027-01-01 headless: review M1 round 2 (d25bac81..d7d44515, the whole range, since round 1's comment names none), 0 blocking, nothing pulled in. CR #3683 resolved. Its one backlog finding, this file's missing PR number and #3685 row, is fixed in this commit (row: milestone acceptance within the plan).

- 2027-01-01 headless: M1 accepted; O1 rests on the variance identity, a machine oracle (row: milestone acceptance within the plan).

- 2027-01-01 headless: caught up with `origin/main` (498a3e2d) by merge 2c7c60ce, no conflicts. Every step of the full `scripts/check.sh` was green on it, run side by side. `CLAUDE.md` commands re-verified: `rumi tools` lists the tools, the workspace's bins build, and the named scripts and docs exist; `scripts/setup.sh` and the Onshape script were not run.

- 2027-01-01 headless: Status done; the plan has no roadmap row to mark (row: milestone acceptance within the plan).

- 2027-01-01 headless: merge through merge.sh, as the user answered on #3687 (row: Merge a plan PR that `director/merge.sh` accepts).
