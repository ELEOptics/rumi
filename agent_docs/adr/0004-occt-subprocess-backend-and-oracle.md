# ADR-0004: OCCT via pythonocc subprocess as v1 backend and primary oracle

Status: proposed
Date: 2026-09-24

Proposed until a walking skeleton tests the premise (the first plan's M1 verdict).

## Context
v1 needs robust STEP import, healing and surface tessellation before `rumi-brep`/`rumi-mesh-surf` mature.
OCCT is LGPL; linking creates obligations and C++ FFI pain. Rhino.Compute: per-core-hour, historically
Windows-only, closed runtime; rejected for a Linux-first project that must own its toolchain. Onshape (Parasolid) is
available manually only.

## Decision
`rumi-geom-occt` talks to `tools/oracle-occt` (Python, pythonocc) over a JSON file protocol
(`agent_docs/oracles/occt.md`). It serves as the v1 CAD backend behind `CadBackend` and as the oracle for
`rumi-step` and `rumi-mesh-surf`. Version pinned. Never linked.

## Alternatives
- Rhino.Compute: see Context.
- Onshape API: the human chose manual only; used as a second, manual oracle (E3-11).

## Consequences
- Python + conda env required for oracle jobs in CI. Latency acceptable (meshing is not a hot loop).
- Verified by: E3-08 oracle tests; roadmap row E3 exit criterion.
