# 0003 — B-rep kernel: port the ON_Brep data model; NURBS evaluation from aurora-nurbs

- Status: accepted
- Date: 2026-09-24

## Context
Porting OpenCASCADE is intractable (millions of lines, LGPL). `truck` (Apache-2.0) is a Rust B-rep kernel that stalled on boolean complexity; data model is thin; maintenance uncertain. openNURBS (MIT) has the most battle-tested permissive B-rep data model (ON_Brep: vertices, edges, trims, loops, faces, 2D pcurves, per-entity tolerances). `aurora` already has NURBS evaluation.

## Decision
Port the ON_Brep entity model and its invariants to `sk-brep`. Extract NURBS evaluation from `aurora` into `aurora-nurbs` and depend on it. Use `truck` and `foxtrot` as reading references. Scope excludes booleans, fillets, offsets.

## Alternatives
- Fork truck — thinner model, would inherit its unresolved design; kept as reference only.
- OCCT via FFI — LGPL boundary and C++ FFI pain; kept as subprocess oracle instead (ADR 0004).
- Commercial kernel (Parasolid, ACIS, C3D) — cost, closed, contradicts public strategy.

## Consequences
We own topology and trims. Surface-surface intersection is out of scope. STEP import is our own (`sk-step` on `ruststep`).

## Verification
G3: STEP round trip matches OCCT on fixtures and ≥90% of corpus.
