# ADR-0012: Spec before code for algorithm work items

Status: accepted
Date: 2026-09-24

## Context
Algorithms here come clean-room from papers. Wrong invariants and convention drift are cheapest to catch
before code exists.

## Decision
An algorithm (`[SPEC]` in the roadmap backlog) gets its own work item that writes
`agent_docs/specs/<id>-<slug>.md` from `agent_docs/specs/TEMPLATE.md`: source (paper, section), inputs, outputs,
preconditions, postconditions, invariants checked, test plan. Like a spike, it has no production code and
no test. It is done when the human approves the spec on the issue; the orchestrator asks at the end of the
wave. The implementing items run `After` it.

## Consequences
- One extra round trip per algorithm; catches convention drift and wrong invariants early.
- If implementation shows the spec was wrong, the same work item updates the spec and says so in its
  commit body.
