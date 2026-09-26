# ADR-0011: Tests are immutable; an ignored test states why

Status: accepted
Date: 2026-09-24

## Context
Known agent failure mode: loosening tolerances, adding `#[ignore]`, special-casing inputs, freezing bugs
as golden output. The agent workflow also starts each milestone's acceptance tests skipped and unskips
them in its last item.

## Decision
Agents may add tests. Changing an existing assertion, tolerance or expected value requires an ADR and
explicit human approval in the PR. `#[ignore]` always carries its reason: `#[ignore = "#<issue>: why"]`.
A bare `#[ignore]` fails CI. The reason names the issue that removes it (for an acceptance test, the
milestone's last work item). CI diffs test files and the tolerance registry. `cargo-mutants` runs weekly.

## Consequences
- Every skipped test is traceable to an open issue; a skip with a closed issue is a defect.
- Verified by: the CI immutability check (roadmap item E0-02); weekly mutation score.
