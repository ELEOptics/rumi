# The heat load phos-core writes for rumi

Roadmap R96 (phos-core's row `system-models`, plan 4): phos-core writes the power a lens absorbs as a versioned
document whose `power` and `heat_source` go unchanged into rumi's `thermal_steady` request (phos-core ADR-0034,
`agent_docs/adr/0034-heat-load-document.md` in phos-core). Held by `crates/rumi-cli/tests/heat_load.rs`.

| File | What | Source | Made with |
| -- | -- | -- | -- |
| `heat_load.json` | phos-core's hand-worked version-1 document: a 2 mm glass slab (z = 0 to 2 mm, `alpha = ln 2` per mm), 1 W along z at (0.25, 0.25) mm, 0.2 W on its front face `opt:0` and 0.6 W in its bulk on a grid from (-0.5, -0.5, 0) mm at 1 mm spacing, 2 × 2 × 3 points; its `source` record holds the balance (input 1 W = faces 0.2 + bulk 0.6 + transmitted 0.2 W) | phos-core `agent_docs/adr/0034-heat-load/heat_load.json`, copied byte for byte at phos-core commit `6fe9acac` (the file last changed in `d09cf133`); never edited here | by hand in phos-core (ADR-0034's worked slab), 2026-12-08 |
| `slab.step` | the slab cut to the grid's box: x and y from -0.5 to 0.5 mm, z from 0 to 2 mm, mm units, one `PRODUCT` named `glass`; 6 plane faces, no face map (the in-house mesher names them by geometry) | `slab.py` | Gmsh 4.15.2 Python API (`pip install gmsh==4.15.2`), 2026-12-09 |

Committed `heat_load.json`: SHA-256 `f6b6a28a592143ab9ffa931378de60ce6ca0cbba3e5678e948a91de2091c586e`, the same as
phos-core's. When phos-core changes the document, copy it again and update the commit here and in the test's
`oracle:` line; a change to its form is a new version of the document, agreed with phos-core first.

Regenerate `slab.step`, from `fixtures/heat_load/` with the Gmsh venv's `bin` on `PATH`: `python3 slab.py`. The script
names the `PRODUCT` and pins the `FILE_NAME` timestamp, so the file regenerates byte for byte (checked twice).
Committed `slab.step`: SHA-256 `c3e932fccfcc732ae21be92a59c4af80301551c6e31b26b7c140863688703f17`.

## The case

The request is the document's `power` and `heat_source` as they stand, on `slab.step` meshed in-house at 0.1 mm with
the face z = 0 named `opt:0` and the face z = 2 mm named `back` and held at 300 K; k = 1 W/(m·K). The grid's box is
the slab, so every node is inside the grid. The heat out through `back` is the face power plus the Tet4 consistent
load of `q` at the nodes (the steady balance, to round-off), and that load is the document's `grid_bulk_w` within
the Tet4 interpolation error of the trilinear field, bounded in the test from the document's values and the mesh's
longest edge. The document's grid total is itself the exact integral of rumi's trilinear reading of `q` over the box:
ADR-0034's cell rule (each point owns half a spacing either side, cut at the grid's faces) is the trapezoid rule.
