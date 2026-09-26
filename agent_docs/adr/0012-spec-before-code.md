# 0012 — Spec before code for algorithm work items

- Status: accepted
- Date: 2026-09-24

## Decision
Any `[SPEC]` work item starts with `docs/specs/<wi>.md` from the template: source (paper, section), inputs, outputs, preconditions, postconditions, invariants checked, test plan. Human approves before implementation.

## Consequences
One extra round trip per algorithm; catches convention drift and wrong invariants early.
