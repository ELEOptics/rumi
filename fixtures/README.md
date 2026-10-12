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
| `triplet.step` | barrel and three convex-spherical lenses, mm units; solids `barrel`, `lens1`, `lens2`, `lens3` by their `PRODUCT` lines. Each lens has its Cooke bbox's rim radius and z range, a planar annular flat on its seat side bonded to a coplanar barrel shoulder, and its rim 0.5 mm clear of the bore (O1, O2, plan #422) | `triplet.py` | Gmsh 4.15.2 Python API (`pip install gmsh==4.15.2`), 2026-10-11 |
| `triplet.faces.json` | face map for `triplet.step`: `opt:0` ... `opt:5`, phos-core's interface indices (ADR-0023), the optical faces in order along +Z, each at (0, a/2, z) mm, computed by `triplet.py` (off the OCC seam) | `triplet.py` | `python3 triplet.py`, 2026-10-12 |
| `Cooke Triplet Barrel Demo.step` | Onshape export of a Cooke triplet in its barrel (E1-07). Does not mesh: Lens 2's rim fails with `PLC Error`, Lens 1 and Lens 3 overlap the barrel, and no lens shares a face with it (`agent_docs/knowledge/12-cad-healing.md`, Defect table). Kept as is; healing is a later row (ADR-0022) | Onshape export, by hand | Onshape, before 2026-10 |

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

`triplet.step` and `triplet.faces.json`, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
python3 triplet.py
```

As `two_slab.py`: the script renames the `PRODUCT` lines and pins the `FILE_NAME` timestamp; it also writes the
face map. Committed `triplet.step`: SHA-256 `70564846dbefa789312d6420f29c1c90aaba23b32e4d96042e0d550555ccbb23`.
Committed `triplet.faces.json`: SHA-256 `8785ddabcc4964ddd9590bc6b0232b10d2e821febd0a72402556d94c983aa10e`.
