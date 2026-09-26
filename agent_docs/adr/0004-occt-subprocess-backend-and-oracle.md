# 0004 — OCCT via pythonocc subprocess as v1 backend and primary oracle

- Status: accepted
- Date: 2026-09-24

## Context
v1 needs robust STEP import, healing, and surface tessellation before `sk-brep`/`sk-mesh-surf` mature. OCCT is LGPL; linking creates obligations and C++ FFI pain. Rhino.Compute considered: per-core-hour, historically Windows-only, closed runtime; rejected for an all-public, Linux-first project. Onshape (Parasolid) available manually only.

## Decision
`sk-geom-occt` talks to `tools/oracle-occt` (Python, pythonocc) over a JSON file protocol. It serves as the v1 CAD backend behind `CadBackend` and as the oracle for `sk-step` and `sk-mesh-surf`. Version pinned. Never linked.

## Alternatives
- Rhino.Compute — see context.
- Onshape API — human chose manual only; used as second, manual oracle (E3-11).

## Consequences
Python + conda env required for oracle jobs in CI. Latency acceptable (meshing is not a hot loop).

## Verification
E3-08 oracle tests; G3.
