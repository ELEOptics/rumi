# Agent workflow with the /prompt orchestrator

The human's `/prompt` skill: orchestrator asks model/effort once, spawns parallel
subagent workers on separate branches, gates on plan approval and green tests, ends in a
`gh stack` PR stack.

Mapping to this repo:
- Input to `/prompt`: one or more WI ids from PLAN.md §5. The orchestrator expands each
  into a worker brief: WI row + linked knowledge docs + CONVENTIONS.md + crate READMEs.
- Plan-approval gate = spec approval for `[SPEC]` WIs, ADR approval for `[ADR]` WIs.
- Green-tests gate = `just gate` locally, then CI.
- Branch naming: `wi/<id>-<slug>`. One WI per branch. Stack in dependency order.
- After merge: orchestrator updates PLAN.md §7 status table and CLAUDE.md phase status.
- Parallelism guide: E2 crates are independent; E3-02/03 serial; E3-06 and E3-07 parallel;
  E4-05 and E4-06 parallel after E4-02; E5 and E4-06.. parallel after E4-01.
