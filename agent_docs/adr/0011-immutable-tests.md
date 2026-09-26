# 0011 — Tests are immutable without an ADR and human approval

- Status: accepted
- Date: 2026-09-24

## Context
Known agent failure mode: loosening tolerances, adding #[ignore], special-casing inputs, freezing bugs as golden output.

## Decision
Agents may add tests. Changing an assertion, tolerance, expected value, or adding `#[ignore]` requires an ADR and explicit human approval in the PR. CI diffs test files and the tolerance registry. `cargo-mutants` runs weekly.

## Verification
CI check; weekly mutation score tracked in docs/testing/.
