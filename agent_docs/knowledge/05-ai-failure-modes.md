# AI agent failure modes on kernel/mesh/solver code, and the defense for each

Last updated: 2026-09-24. Append new observed failures with date and work item.

| # | Failure | What it looks like | Defense (where implemented) |
|---|---|---|---|
| 1 | Silent float degeneracy | `if det > 0.0` for orientation; invented epsilons (`1e-9`) with no unit; mixing absolute/relative/parametric tolerances | `rumi-predicates` everywhere; CI predicate lint; single tolerance registry with typed tolerances (ADR 0007, 0009) |
| 2 | Plausible-but-wrong invariants | Euler check passes, orientation flipped; twins wrong but renders; NURBS derivative off by knot-span factor | `rumi-validate` checkers auto-run in debug; an exact or arbitrary-precision reference (OQ-11 chose `num-rational` for predicates, #1221); oracle comparisons |
| 3 | Test gaming | loosens tolerance, adds `#[ignore]`, special-cases the input, freezes bug as golden | Immutable tests (ADR 0011); CI diff on test files and tolerance registry; `cargo-mutants` weekly; golden hashes need ADR |
| 4 | Local fix, global break | Steiner point fixes one face, breaks Delaunay elsewhere | Whole-mesh checkers after every op; corpus scoreboard must not regress |
| 5 | Convention drift | re-derives parameter domain, normal direction, units per session | `CONVENTIONS.md` read-first rule; newtypes; spec template records conventions |
| 6 | Cannot see the mesh | wall of numbers, guesses | `inspect_mesh`: worst-10 report + histograms + PNG render (agents read images) |
| 7 | Reaches for GPL source | "check how TetGen does it" | Clean-room invariant in CLAUDE.md; container has no GPL repos; `cargo-deny`; papers provided as files |
| 8 | Hallucinated APIs | uses crate functions or versions that do not exist | Pin versions at E0-01; `cargo doc` open in context; verify before use |
| 9 | Naive complexity | O(n²) point location "works" on demos | Scoreboard records time; perf budget per work item |
| 10 | Fake progress | stub returns plausible numbers | `NotImplemented` typed error; "no fake numbers" rule; benchmark must be run to be reported |

## Harness principles
- Oracles, not golden files. Brute-force checks for small n; arbitrary precision for
  NURBS; OCCT subprocess for STEP/tessellation; Onshape manual references for fixtures.
- Adversarial generators are named strategies in `rumi-validate::gen`: random cloud,
  cospherical, cocircular, lattice, collinear, near-duplicate, scale 1e-9..1e9, near-flat tets.
- Metamorphic tests: rotation/translation/uniform-scale invariance; insertion-order permutation.
- Every failure gets auto-minimized and stored in `fixtures/repro/`.
- Spec before code for every algorithm (ADR 0012).
