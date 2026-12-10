# ADR-0068: `mesh` takes `order: quadratic` in-house from a STEP of one solid, so the test that pins its refusal changes

Status: accepted (2026-12-08, by the user); amended by ADR-0070 (2026-12-08: several solids now give Tet10)
Date: 2026-12-08

Branch `engines/followups` of the engines programme (rumi v1.2, roadmap rows `own-meshers` and `step-faces`, R17).
Builds on ADR-0011 (tests are immutable), ADR-0064 (in-house Tet10 mid-edge nodes) and spec E3-09 v2. Changing
an existing assertion needs this ADR and the user's `tests-changed-approved` label on the pull request that carries
the change (`scripts/check-immutable.sh` passes only with it); the user approved the change on 2026-12-08 and adds
the label.

## Context

ADR-0064 made Tet10 in-house for parts built from parameters (`mesh_parts_run`) and, as a library call, for a Tet4
mesh of one STEP solid (`rumi_mesh_inhouse::promote_solids`, row `step-faces`): every face of a copy of the solid
carries its mesh tag (a tag given by value in `faces`, or the generated `brep:<i>`), and `promote`'s rules put each
mid-edge node on its face or edge. The `mesh` request did not follow: `order: quadratic` with `mesher: inhouse` and
a `step_path` is refused as `not_implemented` when the request is checked, before the STEP is read, and the unit
test `inhouse_spec_refuses_boolean_tolerance_and_quadratic` (`crates/rumi-mcp/src/tools.rs`, `mod tests`) asserts
that refusal. ADR-0064 left lifting it to the user, because the test is immutable.

## Decision

The `mesh` request takes `order: quadratic` with `mesher: inhouse` and a `step_path`: a STEP of one solid gives a
Tet10 mesh (the in-house Tet4 mesh promoted by `promote_solids`, then validated), and a STEP of more than one solid
stayed `not_implemented` (a mid-edge node where two solids meet on a curved edge was not put on the edge yet, as for
parts; ADR-0064) until ADR-0070 (2026-12-08), since which it gives Tet10 too. The solid count is known only once
the STEP is read, so the refusal moved from the request check to the run, before anything is meshed or written.
The run keeps `"order": "quadratic"` in its `params.json` only when quadratic, so a linear run of a STEP keeps its
bytes and its id.

**The assertion that changes.** In `inhouse_spec_refuses_boolean_tolerance_and_quadratic`, the second block (a
`step_path` request with `mesher: inhouse` and `order: quadratic`) asserts

```text
let e = r.spec().unwrap_err();
assert_eq!(e.kind, "not_implemented");
assert!(e.detail.contains("Tet4"), "{}", e.detail);
```

These three lines go: the request check now accepts that request, so the block asserts that `spec()` succeeds with
the order quadratic instead. The test is renamed `inhouse_spec_refuses_boolean_tolerance_and_takes_quadratic`,
because the old name would say the opposite of what it checks (as ADR-0055 reasoned); the rename is itself a test
removal for the check, under the same label. Its first block (`boolean_tolerance_mm` refused with `mesher: inhouse`)
and its third (Gmsh takes both) stay as they are.

**A second assertion that changes** (the user, 2026-12-08, when it was found while building this): the
integration test `inhouse_refuses_gmsh_only_inputs` (`crates/rumi-mcp/tests/tools.rs`) sends `hex_prism.step`
(one solid) with `mesher: inhouse` and `order: quadratic` and asserts `expect_err("quadratic")` and
`assert_eq!(err.kind, "not_implemented")`. That block and the doc comment's words on `quadratic` go; the test
keeps its name and its other refusals. The same request is the new one-solid success case
(`crates/rumi-mcp/tests/inhouse_quadratic_step.rs`).

The refusal's case is held, as two cases, by new tests (`crates/rumi-mcp/tests/inhouse_quadratic_step.rs`):
`hex_prism.step` (one solid) gives a Tet10 mesh run that passes every mesh check; `two_slab.step` (two solids) is
`not_implemented`, no run written.

## Alternatives

- Keep the refusal: the library has had the promotion since row `step-faces`, and Phos's `cad-import` of a lens
  needs Tet10 for R17's mirror-grade fields on an imported part.
- Refuse more than one solid in the request check by reading the STEP there: the check would read files, which it
  does nowhere else; the run reads the STEP once anyway.
- Edit the test's assertions to another refusal (two solids) under the old name: the request in the block names
  `a.step`, a file that is never read, so no solid count can be asserted there.

## Consequences

- One request that was `not_implemented` is now a run: a caller that relied on the refusal gets a Tet10 mesh.
- A STEP of more than one solid with `order: quadratic` in-house was still `not_implemented`, from the run (with
  the same detail as for more than one part) rather than from the request check; amended by ADR-0070 (2026-12-08):
  it gives Tet10.
- A linear in-house STEP run's id does not change; a quadratic one is a new run (its `params.json` differs).
- Spec E8-01's `order` line, the agent guide, `rumi-mcp`'s and `rumi-mesh-inhouse`'s READMEs say so with the
  change.
- Revisit when an assembly gets Tet10 in-house (ADR-0064's revisit): the more-than-one refusal goes then (done:
  ADR-0070, 2026-12-08).
