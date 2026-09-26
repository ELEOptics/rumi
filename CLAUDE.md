# CLAUDE.md — stopkit

You are working in an agent-driven Rust workspace for STOP (Structural-Thermal-Optical
Performance) analysis. Read in this order before any task:
1. This file.
2. `PLAN.md` §0 (open questions), §1 (decisions), §4 (workflow), and the work item you were given.
3. `CONVENTIONS.md`.
4. `docs/knowledge/README.md` and every knowledge doc linked from your work item.
5. The crate README for each crate you will touch.

## Hard rules (violations fail review)

- **Clean room.** Never read, fetch, vendor, or paraphrase GPL, AGPL, or LGPL source
  (Gmsh, TetGen, CalculiX, Code_Aster, OpenCASCADE source, Netgen, deal.II, FEniCS).
  Permissive sources are allowed and encouraged: openNURBS (MIT), truck (Apache-2.0),
  foxtrot (Apache-2.0), ruststep (MIT/Apache), MFEM (BSD-3), published papers, textbooks.
  If you are stuck and want to "see how X does it", stop and ask the human.
- **Subprocess boundary.** OCCT and Gmsh run only as separate processes exchanging files
  (`tools/oracle-occt`, `tools/oracle-gmsh`). Never add them as link dependencies.
- **Tests are immutable.** You may add tests. You may not edit an existing assertion,
  tolerance, expected value, or add `#[ignore]` without an ADR and explicit human approval
  in the PR. CI checks this.
- **Exact predicates.** Any topological decision (orientation, in-sphere, in-circle,
  intersection side) goes through `sk-predicates`. No raw `f64` comparisons for these.
  CI greps for it.
- **Tolerances live in one place.** `sk-core::tolerance`. Every constant has a unit, a
  type (distance / angle / parametric), and a justification comment. No inline epsilons.
- **Spec before code** for any work item tagged `[SPEC]`. Write `docs/specs/<wi>.md` from
  the template, stop, and wait for approval. Then implement on a new branch.
- **ADR before cross-crate change** or for any `[ADR]` work item. Use `docs/adr/0000-template.md`.
- **No fake numbers.** Unimplemented paths return `Error::NotImplemented`. Never stub a
  solver to return plausible output. Never report a benchmark you did not run.
- **Units and types at boundaries.** No bare `f64` in a public function signature. Use the
  `sk-core` newtypes.
- **Provenance.** Any tool that produces a result writes it through `sk-jobs`.
- **Capture learning.** If you discovered something a future agent would otherwise
  rediscover (a crate quirk, a degenerate case, a paper's unstated assumption), add it to
  the right file in `docs/knowledge/` in the same PR.

## Build and test

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo doc --workspace --no-deps
just gate            # runs all of the above + predicate lint + license scan + ignore-diff
just oracle          # runs OCCT oracle comparisons (needs tools/oracle-occt env)
just corpus          # runs corpus scoreboard on the fetched ABC subset
```

Debug builds auto-run `sk-validate` checkers after every mutating operation. Keep it that way.

## How to work a work item

1. Confirm deps in `PLAN.md` are merged. If not, code against the approved spec and say so in the PR.
2. Branch: `wi/<id>-<slug>`.
3. Write or update the spec if tagged. Wait for approval.
4. Implement smallest vertical slice. Add: unit tests, property tests with the adversarial
   generators in `sk-validate::gen`, oracle test if tagged, checker calls.
5. Run `just gate`. Fix everything. Do not weaken anything.
6. Update crate README and knowledge base. Open PR in the stack. Post the gate summary
   (done / verified / open questions).

## Conventions summary (full text in CONVENTIONS.md)

Right-handed frames. Outward face normals. Lengths in millimetres, temperatures in kelvin,
angles in radians, stress in pascals internally. Surface parameter domain is the knot
range, not [0,1]. Optical axis is +Z in the optical frame. Element node ordering follows
VTK. Mesh face tags are strings from `sk-brep` face tags; never renumber them.

## Phase status

| Epic | Gate | Status |
|---|---|---|
| E0 Foundation | G0 | not started |
| E1 Research | G1 | not started |
| E2 Core | G2 | not started |
| E3 Kernel | G3 | not started |
| E4 Meshing | G4 | not started |
| E5 FEM+Thermal | G5 | not started |
| E6 Structural | G6 | not started |
| E7 STOP | G7 | not started |
| E8 MCP+CLI | G8 | not started |
| E9 UI spec | G9 | not started |
