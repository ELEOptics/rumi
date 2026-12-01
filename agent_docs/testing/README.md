# Testing harness

Layers, bottom to top. Every work item says which layers it adds to.

1. **Unit tests** in each crate.
2. **Property tests** (`proptest`) with named adversarial generators in `rumi-validate::gen`.
3. **Invariant checkers** (`rumi-validate`), auto-run in debug after mutating ops; also
   called explicitly in tests.
4. **Reference implementations**: brute-force O(n^4) empty-sphere for small n;
   an exact or arbitrary-precision reference (OQ-11 chose `num-rational` for predicates, [#1221]); analytic benchmarks (docs in each solver crate).
5. **Oracles** (subprocess): OCCT as Gmsh's `occ` kernel through `rumi_mesh_gmsh::step_import` (`agent_docs/oracles/gmsh.md`, "step_import"; ADR-0004); CalculiX 2.23 via `tools/oracle-calculix`
   and `rumi-ccx` (ADR-0016, E6-06); Onshape manual references stored as hashed goldens (ADR-guarded).
6. **Corpus scoreboard**: NIST MBE PMI, committed and fetched tiers (ADR-0034); `crates/rumi-step/tests/corpus.rs` prints the totals and writes `corpus-scoreboard.json`; the committed tier in the default `cargo test`, the fetched tier by hand (see Corpus policy).
7. **Mutation testing**: `cargo-mutants` weekly; score recorded in `agent_docs/testing/mutation-log.md` (created by the first run).
8. **Fuzzing**: `cargo-fuzz` on `rumi-step` parser and mesh IO.
9. **Contract tests**: every MCP tool schema round-trips; scripted end-to-end session in CI.

## Immutability (ADR-0011)

The local gate (`scripts/check.sh` runs `scripts/check-immutable.sh`) fails a change that removes an
assertion line under `crates/` (any removed assertion counts, not only a modified one), a `const` line in
`rumi-core::tolerance` or a `tests/tolerances.rs`, a literal expected value an unchanged assertion reads
(a removed `let <name> = <literal>` an assertion in the same function reads; a literal may be wrapped in
`vec![...]`, `&[...]`, `<Path>::new(...)`, `<Path>::from(...)`, a CamelCase tuple-struct `Name(...)`,
`Path::Variant` or a path constant such as `tolerance::COINCIDENT`, while a snake_case call such as
`scratch("x")` is not a literal; `.gitattributes` sets `*.rs diff=rust` so a hunk is one function;
helper-call reads are not seen), or modifies or deletes an expected file under `fixtures/`
(`.md` files excepted), or removes a `#[test]` function (by name, in any file under `crates/`: a rename counts,
a move to another file does not), unless a removed line is added elsewhere (a move) or the PR links an accepted ADR and
carries the `tests-changed-approved` label set by the human. It also fails on a bare `#[ignore]`: every
ignore states why and names the issue that removes it, `#[ignore = "#<issue>: why"]`. Acceptance tests
start that way and are unskipped by their milestone's last work item (`agent_docs/agents/workflow.md`).

## Shell script tests

Each gate script under `scripts/` is tested by `scripts/tests/<name>.test.sh` (plain `sh`), run by
`scripts/test-scripts.sh`, which `scripts/check.sh` runs in the full gate and under `--fast` when the change
touches `scripts/`. Each test carries `# oracle: <kind> <source>`. Exit 0 = pass, 77 = skip, anything else = fail.
A skip prints `skip: #<issue>: why` (ADR-0011's form); the runner fails a skip without it. Output is one line per
test: `<name>: pass`, `<name>: skip (#<n>: why)` or `<name>: FAIL`. An acceptance test starts skipped and runs
anyway under `sh scripts/test-scripts.sh --include-ignored`, as `cargo test -- --include-ignored` does; the
milestone's last work item removes the skip.

## Tolerances in tests

Every numeric tolerance in a test is a named constant from `rumi-core::tolerance` or from the
crate's `tests/tolerances.rs` with a justification comment. No inline numbers.

## Corpus policy

Two tiers of NIST MBE PMI STEP files (ADR-0034). CI is off, so the fetched tier runs by hand.

- Committed: 8 geometry-only files in `fixtures/step/nist/` with their recorded oracles; fixtures stay < 5 MB
  total. The default `cargo test` scores them, no network.
- Fetched: the whole archive (33 files) by the checksum manifest `fixtures/corpus.toml`, into the gitignored
  `fixtures/fetched/`. Fetch, record the OCCT oracle, then score with `RUMI_CORPUS`:
  `python3 tools/corpus/fetch.py`, then
  `cargo run -p rumi-mesh-gmsh --example record_oracle -- fixtures/fetched/nist`, then
  `RUMI_CORPUS=$PWD/fixtures/fetched/nist cargo test -p rumi-step --test corpus -- --nocapture`, from the repo
  root: the path must be absolute because `cargo test` runs the test from `crates/rumi-step`.
  Under `RUMI_CORPUS` only `scoreboard_is_the_committed_tier` fails, because it asserts the committed tier's file
  list; `committed_tier_scores` fails only when a fetched file is mismatched. The printed scoreboard is the measurement.
  See `tools/corpus/README.md`.

## Fixture layout

- `fixtures/step/`: sample assembly (E1-07) and small adversarial parts (cylinder, torus, thin fin, sliver face).
  Face-tag expectations for the sample assembly in `fixtures/step/sample-assembly.tags.toml`.
- `fixtures/msh/`: reference meshes and Onshape/OCCT tessellations.
- `fixtures/optics/`: sample optical prescription for the assembly (format per phos-core).
- `fixtures/repro/`: auto-minimized failure cases (E4-12); never deleted; each has a README line.
- `fixtures/corpus.toml`: checksum manifest of the NIST corpus, both tiers (ADR-0034).
- `fixtures/fetched/`: the fetched tier (gitignored).

[#1221]: https://github.com/ELEOptics/rumi/issues/1221
