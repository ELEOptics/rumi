# ADR-0004: Gmsh's occ kernel (OCCT) as the STEP oracle; no v1 CAD backend

Status: accepted
Date: 2026-09-24

Proposed until a walking skeleton tested the premise; accepted at plan #834's M1 (see Verdict). The title and Decision
were edited to what M1 tested, with the user's approval on #835 (answer `gmsh`).

## Context
v1 needs robust STEP import, healing and surface tessellation before `rumi-brep`/`rumi-mesh-surf` mature.
OCCT is LGPL; linking creates obligations and C++ FFI pain. Rhino.Compute: per-core-hour, historically
Windows-only, closed runtime; rejected for a Linux-first project that must own its toolchain. Onshape (Parasolid) is
available manually only.

## Decision
Gmsh 4.15.2's `occ` kernel (OCCT, run as a separate process) is the reference for `rumi-step`, reached through
`step_import` in `rumi-mesh-gmsh` (`agent_docs/oracles/gmsh.md`). Version pinned. Never linked. There is no v1
`CadBackend`: v1 shipped on the Gmsh path without one. `heal` and `tessellate` are not built; each waits for a
consumer. The pythonocc env (`tools/oracle-occt`) and the `rumi-geom-occt` client are not built.

## Alternatives
- Rhino.Compute: see Context.
- Onshape API: the human chose manual only; used as a second, manual oracle (E3-11).

## Consequences
- No second Python/conda env and no second spawn, pin and run-directory code: the oracle is the Gmsh already pinned.
- Gmsh's wheel carries OCCT 7.8.1, not the 8.0.1 ADR-0016 names for pythonocc. Revisit if a consumer needs `heal` or
  `tessellate` beyond what Gmsh exposes, or the Gmsh pin moves OCCT.
- Verified by: `cargo test -p rumi-mesh-gmsh --test step_import` (#836).

## Verdict

Go (plan #834, M1). `step_import` ran Gmsh 4.15.2 (OCCT 7.8.1) on the seven `fixtures/step` files, each recorded as
`<stem>.oracle.json` and re-run by `crates/rumi-mesh-gmsh/tests/step_import.rs`. The probe's counts (faces, distinct
edges per volume; the recorded `free_curves` is 0 for every file, and Gmsh drops the Cooke's 40
`GEOMETRIC_CURVE_SET` sketch curves, which O5 counts on rumi's side):

- `bar`: 1 volume, 6 faces, 12 edges. `sphere`: 1 volume, 1 face, 3 edges.
- `two_slab`: 2 volumes, each 6 faces, 12 edges. `cutters`, `overlap3`: 3 volumes, each 6 faces, 12 edges.
- `triplet`: 4 volumes (14 faces, 21 edges; then 4 faces, 8 edges three times).
- `Cooke Triplet Barrel Demo`: 5 volumes (3 faces, 3 edges three times; 3 faces, 4 edges; 14 faces, 21 edges).

What changed in the Decision: the pythonocc env, the `rumi-geom-occt` client and `CadBackend` were dropped, and the
oracle became Gmsh's `occ` kernel through `rumi-mesh-gmsh`; `heal` and `tessellate` were deferred to their consumers.
