# Roadmap: <title>

Status: active | done YYYY-MM-DD
Issue: #<r> (label `roadmap`)
Goal: one or two sentences, in the user's words.
ADRs: the decisions every plan on this roadmap inherits.

A living document: the only agent_docs artifact edited as work lands. The planner scopes the next plan
from it; the orchestrator ticks the plan's row at plan end.

## Plans
In order. A row becomes a plan (`agent_docs/plans/<n>-<slug>.md`) only when it is next.

| Plan | Scope | Exit criterion | Status |
|---|---|---|---|
| #<n> | | | done YYYY-MM-DD / active / next / later |

## Shared tables
Anything several plans draw from and that changes as they land (a hook list, a unit order, a catalog
coverage table). Each row names the plan that delivers it.

## Change log
YYYY-MM-DD: what changed and why (a plan finished, a CR re-ordered the rows).
