# ADR-0003: B-rep kernel: port the ON_Brep data model; NURBS in rumi-nurbs

Status: accepted; superseded in part by ADR-0028 (its clause "`rumi-step` on `ruststep`")
Date: 2026-09-24

Proposed until a walking skeleton tested the premise; accepted 2026-10-16 on the user's go at plan #774's M1 demo
(escalation #801).

## Context
Porting OpenCASCADE is intractable (millions of lines, LGPL). `truck` (Apache-2.0) is a Rust B-rep
kernel that stalled on boolean complexity; its data model is thin and its maintenance uncertain.
openNURBS (MIT) has the most battle-tested permissive B-rep data model (ON_Brep: vertices, edges, trims,
loops, faces, 2D pcurves, per-entity tolerances). `aurora` already has NURBS evaluation.

## Decision
Port the ON_Brep entity model and its invariants to `rumi-brep`, as a model port: entities, fields, kinds and the
`reversed` convention follow ON_Brep's public data members, and the code is written new in Rust, so no openNURBS file
is copied and no ADR-0013 notice is needed (spec E1-06, Port). `rumi-brep` holds vertices, edges, trims, loops,
faces, shells and solids in one arena per kind with typed ids, over `rumi-nurbs` curves and surfaces, built through
`BrepBuilder`. The NURBS half landed earlier, in plan #729: evaluation moved from aurora's `aurora_tools` into
`rumi-nurbs` (roadmap item E3-01; aurora re-exports it, ADR-0014), and plan #774 M1 removed its per-call net copies.
Tolerances follow ADR-0027 and the debug-build checker hook follows ADR-0026. `truck` and `foxtrot` served as reading
references. Scope excludes booleans, fillets, offsets.

## Alternatives
- Fork truck: thinner model, would inherit its unresolved design; kept as reference only.
- OCCT via FFI: LGPL boundary and C++ FFI pain; kept as subprocess oracle instead (ADR-0004).
- Commercial kernel (Parasolid, ACIS, C3D): cost, closed, and no way to own the kernel.

## Consequences
- We own topology and trims. Surface-surface intersection is out of scope. STEP import is our own
  (`rumi-step` on `ruststep`).
- Verified by: STEP round trip matches OCCT on fixtures and ≥90% of the corpus (roadmap row E3).

## Verdict
Go, given by the user at plan #774's M1 demo (escalation #801, 2026-10-16). The premise held: a box (8 vertices,
12 edges, 6 planar faces as degree-1 `rumi-nurbs` surfaces, 24 trims) and a seamed cylinder (one rational cylindrical
face with a seam edge used twice in its loop, two planar caps; V 2, E 3, F 3, L 3) are representable in the E1-06
entity set, and each trim carries a pcurve over its surface's knot range. `rumi-validate` passes both on
Euler-Poincare and loop closure (in 3D and in parameter space), and the box missing a face and the box with an open
loop fail them, each naming its check (`crates/rumi-validate/tests/brep.rs`). No entity or field had to leave the
spec, so the kill criterion (the box and cylinder not representable as ported) did not fire.

What the skeleton changed:
- Tolerances needed more than the entity set: `rumi-core` gained `DistTol::new` and `ParamTol::new` for runtime
  values, and the builder widens entity tolerances to the vertex-to-edge-end gap and derives each trim's `ParamTol`
  from the surface's partials (ADR-0027).
- Trim kinds are derived in `build()` (`Boundary`, `Mated`, `Seam`, `Singular`); a shared cap edge is `Mated`, not
  `Boundary`.
- B-rep checks live in their own list in `rumi-validate`, outside `Check::ALL` (ADR-0021).

Not yet tested, and left to plan #774's M2: the sense and tolerance checks, and the debug-build hook (ADR-0026).
