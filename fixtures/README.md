# Fixtures

Every fixture records its source and how it was made (`agent_docs/testing/README.md`, Fixture layout).

## `step/`
| File | What | Source | Made with |
|---|---|---|---|
| `bar.step` | box 10 × 10 × 100 mm at the origin, mm units, 6 faces (O1, plan #4) | `bar.geo` | Gmsh 4.15.2 (`pip install gmsh==4.15.2`), 2026-09-26 |
| `two_slab.step` | 10 × 10 × 30 mm solid `metal` under 10 × 10 × 20 mm solid `glass`, touching on z = 30 mm, mm units; solids named by their `PRODUCT` lines, faces unnamed (O1, plan #60) | `two_slab.py` | Gmsh 4.15.2 Python API (`pip install gmsh==4.15.2`), 2026-10-05 |
| `two_slab.faces.json` | face map for `two_slab.step` (`crates/rumi-mesh-gmsh/README.md`): `glass:top` at (5, 5, 50) mm, `metal:bottom` at (5, 5, 0) mm | the slab geometry above | by hand, 2026-10-05 |
| `sphere.step` | solid sphere of R = 10 mm centred at the origin, mm units, one face; the solid named `sphere` by its `PRODUCT` line (O3, plan #133) | `sphere.py` | Gmsh 4.15.2 Python API (`pip install gmsh==4.15.2`), 2026-10-06 |
| `sphere.faces.json` | face map for `sphere.step`: `sphere:outer` at (0, 10, 0) mm, off the OCC seam (y = 0, x > 0) and the poles (±z) | the sphere geometry above | by hand, 2026-10-06 |

Regenerate, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
gmsh bar.geo -0 -o bar.step -format step
```

The STEP header carries a timestamp, so a regenerated file differs in its `FILE_NAME` line only.
Committed `bar.step`: SHA-256 `431f3117501a11df3034dbf89c481f7382e7aa768819c782e016450c276de946`.

`two_slab.step`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 two_slab.py
```

Gmsh writes no entity names to STEP (spike #62), so the script renames the `PRODUCT` lines after
`gmsh.write` and pins the `FILE_NAME` timestamp: a regenerated file is identical byte for byte.
Committed `two_slab.step`: SHA-256 `b5dc4abc0a40cc7837f37a312b8fa4bedcf437b8084359944190c296716d41ad`.

`sphere.step`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 sphere.py
```

As `two_slab.py`: the script renames the lone `PRODUCT` to `sphere` and pins the `FILE_NAME` timestamp.
Committed `sphere.step`: SHA-256 `47635a6b3679cb51530f45233f3648459513b3a33aa0866f952312479214bcda`.
