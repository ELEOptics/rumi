# Testing harness

Layers, bottom to top. Every WI must say which layers it adds to.

1. **Unit tests** in each crate.
2. **Property tests** (`proptest`) with named adversarial generators in `sk-validate::gen`.
3. **Invariant checkers** (`sk-validate`), auto-run in debug after mutating ops; also
   called explicitly in tests.
4. **Reference implementations**: brute-force O(n^4) empty-sphere for small n;
   arbitrary-precision NURBS evaluator (`rug`); analytic benchmarks (docs in each solver crate).
5. **Oracles** (subprocess): OCCT via `tools/oracle-occt`; external FEM solver chosen in
   E1-01 for E6-06; Onshape manual references stored as hashed goldens (ADR-guarded).
6. **Corpus scoreboard**: ABC subset; per-model metrics JSON; CI artifact; regression gate.
7. **Mutation testing**: `cargo-mutants` weekly; score recorded in `docs/testing/mutation-log.md`.
8. **Fuzzing**: `cargo-fuzz` on `sk-step` parser and mesh IO.
9. **Contract tests**: every MCP tool schema round-trips; scripted end-to-end session in CI.

## Immutability
CI job `test-immutability` fails a PR that modifies an existing `assert`, a value in
`sk-core::tolerance`, an expected file under `fixtures/`, or adds `#[ignore]`, unless the
PR links an accepted ADR and carries the `tests-changed-approved` label set by the human.

## Tolerances in tests
Every numeric tolerance in a test is a named constant from `sk-core::tolerance` or from the
crate's `tests/tolerances.rs` with a justification comment. No inline numbers.

## Corpus policy
- In repo: fixtures < 5 MB total.
- Fetched: ABC subset (200 models) by checksum manifest in `fixtures/corpus.toml`.
- Nightly `corpus.yml` runs the full subset; PR CI runs a 20-model smoke subset.
