# ADR-0003: B-rep kernel: port the ON_Brep data model; NURBS in rumi-nurbs

Status: proposed
Date: 2026-09-24

Proposed until a walking skeleton tests the premise (the first plan's M1 verdict).

## Context
Porting OpenCASCADE is intractable (millions of lines, LGPL). `truck` (Apache-2.0) is a Rust B-rep
kernel that stalled on boolean complexity; its data model is thin and its maintenance uncertain.
openNURBS (MIT) has the most battle-tested permissive B-rep data model (ON_Brep: vertices, edges, trims,
loops, faces, 2D pcurves, per-entity tolerances). `aurora` already has NURBS evaluation.

## Decision
Port the ON_Brep entity model and its invariants to `rumi-brep`. NURBS evaluation moves from aurora's
`aurora_tools` into rumi's `rumi-nurbs` (roadmap item E3-01; aurora re-exports it, ADR-0014). Use `truck` and `foxtrot` as reading
references. Scope excludes booleans, fillets, offsets.

## Alternatives
- Fork truck: thinner model, would inherit its unresolved design; kept as reference only.
- OCCT via FFI: LGPL boundary and C++ FFI pain; kept as subprocess oracle instead (ADR-0004).
- Commercial kernel (Parasolid, ACIS, C3D): cost, closed, and no way to own the kernel.

## Consequences
- We own topology and trims. Surface-surface intersection is out of scope. STEP import is our own
  (`rumi-step` on `ruststep`).
- Verified by: STEP round trip matches OCCT on fixtures and ≥90% of the corpus (roadmap row E3).
