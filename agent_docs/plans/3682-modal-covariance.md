# Plan #3682: Modal covariance

Status: approved 2027-01-01
Branch: `plan/3682-modal-covariance` PR: pending. Depends on: none. Roadmap: none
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

### M1: Modal covariance

Demo: run the two-mode acceptance test. Proves O1.

| Issue | Work item | Approach | Files | Test | After |
| -- | -- | -- | -- | -- | -- |
| #3684 | Read one covariance | Read stored entries because reconstruction loses precision | shake.rs | RMS projection | #3683 |

## Risks and spikes

Check metre versus millimetre scaling and invalid indices.

## Change log

- 2027-01-01 Isolated branch based on consumer revision d25bac81.

- 2027-01-01 Automated M1 demo passed. The two-mode test reproduces the single-mode and mixed RMS projections from the signed entries and rejects invalid indices. Review found one documentation omission. #3685 updated the response summary and the second review returned zero findings. The solver and RMS implementation are unchanged.

- 2027-01-01 #3687 (user): merge
