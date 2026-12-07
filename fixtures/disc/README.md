# The disc in diametral compression

R13's disc (roadmap rows `export-fields` and `loads-by-face`): a disc pressed across a diameter, its stress read
back from the field export (ADR-0062). The stress difference σ_x − σ_y at the centre is what a photoelastic
fringe count reads, so this is the case an optical reader of `sigma_Pa` can check itself against. Its files are
held by `crates/rumi-cli/tests/disc_fixture.rs` and change only as `agent_docs/testing/README.md`, Immutability,
allows.

## The part

| File | What | Source | Made with |
| -- | -- | -- | -- |
| `disc.step` | a disc of diameter D = 100 mm and thickness t = 10 mm in the xy plane, its axis along z through the origin, mm units, one `PRODUCT` named `disc`, with two flats w = 6 mm wide on the planes y = ±49.909919 mm (the diameter x = 0); 8 faces: the planes z = 0 and z = 10, the two flats, four rim arcs | `disc.py` | Gmsh 4.15.2 Python API (`pip install gmsh==4.15.2`), 2026-12-07 |
| `disc.faces.json` | the face map (`crates/rumi-mesh-gmsh/README.md`): `disc:front` (z = 0), `disc:back` (z = 10), `disc:top` and `disc:bottom` (the flats on y > 0 and y < 0), `disc:rim0` to `disc:rim3` (clockwise from the top flat seen from +z; the arcs meet at the vertices (±50, 0, z)) | `disc.py` | the same run |

Regenerate, from `fixtures/disc/` with the Gmsh venv's `bin` on `PATH`: `python3 disc.py`. The script names the
`PRODUCT` and pins the `FILE_NAME` timestamp, so the file regenerates byte for byte. Committed `disc.step`:
SHA-256 `3aededd52119b453244f0f730d689c7521548a94c6d6b1bcff96ccb1b703f293`.

## The case

Constants by value (fused-silica-like, as the mirror's): E = 73 GPa, ν = 0.17, α = 0.55e-6 /K; the disc is at its
stress-free 293.15 K throughout. Tet10 at 5 mm on the Gmsh path (7,878 nodes, 4,265 cells).

- Load: the pressure p = 10 MPa on `disc:top`, pushing into the disc along −y: P = p w t = 600 N.
- Held: `disc:bottom` in y. The rim vertex (50, 0, 0) in x and z and the rim vertex (−50, 0, 0) in z take out
  the three motions that leaves free (along x, along z, about y); the load has no such resultant, so they carry
  nothing.

Closed form (Timoshenko and Goodier, *Theory of Elasticity*, 3rd ed., art. 41: a disc compressed by two opposite
point loads P on its diameter, plane stress), with the loads at (0, ±R), r1² = x² + (R − y)², r2² = x² + (R + y)²:

- σ_x = −(2P / (π t)) (x² (R − y) / r1⁴ + x² (R + y) / r2⁴ − 1 / D)
- σ_y = −(2P / (π t)) ((R − y)³ / r1⁴ + (R + y)³ / r2⁴ − 1 / D)

| Quantity | Value |
| -- | -- |
| σ_x − σ_y at the centre | 8P / (π D t) = 1.5279 MPa |
| σ_x at the centre, and along the loaded diameter | 2P / (π D t) = 0.3820 MPa (tension) |
| σ_y at the centre | −6P / (π D t) = −1.1459 MPa |
| the held flat's reaction, `reactions[0]` | +600 N along y |
| the two rim vertices' reactions, `reactions[1]` and `reactions[2]` | zero |

The flats spread the load over w, so the run is not the point-load disc exactly: the centre's difference is
lower by about 2 (w / D)² / 3 = 0.24% (Hondros 1959, for a pressure over an arc), and the stress within a few
widths of a flat is not the closed form's at all. The tests compare within 10 mm of the axis.

## The files

| File | What |
| -- | -- |
| `requests/thermal.json` | the `thermal_steady` request: both flat faces at 293.15 K |
| `requests/structural.json` | the `structural_static` request, with `pressure` and `"export": "stress"`; it takes `thermal_run_id` from the thermal call |
| `export/structural.stress.json` | the structural run's `export.json`: per face its corner `nodes`, `xyz_mm`, `u_mm`, `T_K`, `region` and `sigma_Pa`; the region `disc`'s `peak_tensile_Pa` and `peak_tensile_node`; and `reactions` |

Recorded on 2026-12-07 (rumi at the commit that added this file, Gmsh 4.15.2, macOS arm64), from the repository
root with Gmsh on `PATH`:

```sh
T=$(rumi thermal_steady fixtures/disc/requests/thermal.json --runs runs)
S=$(sed "s/^{/{\"thermal_run_id\": \"$T\",/" fixtures/disc/requests/structural.json | rumi structural_static - --runs runs)
cp runs/$S/export.json fixtures/disc/export/structural.stress.json
```

The `run` and `upstream` ids are those of the recording; a later build gives other ids and the same fields.
`disc_fixture.rs` runs the requests again and compares the fields. The comparison expects the same node ids as
the recording; Gmsh's determinism is measured on macOS only (roadmap row AM).

`sigma_Pa` at a node is the volume-weighted mean of the centroid stresses of the node's elements
(`rumi_fem::nodal_stress`). Here the stress does not vary through the thickness, so that mean is the stress at
the node to the mesh's accuracy; under bending it is not (`agent_docs/knowledge/11-quirks.md`, 2026-12-07).

## Measured

On 2026-12-07 (Gmsh 4.15.2, macOS arm64), with `crates/rumi-structural/tests/disc_compression.rs` and
`crates/rumi-cli/tests/disc_fixture.rs` and `--nocapture`:

| What | Mesh | Result | Tolerance |
| -- | -- | -- | -- |
| largest error of σ_xx − σ_yy over the 34 nodes of `disc:front` and `disc:back` within 10 mm of the axis, as a fraction of 8P / (π D t) | 5 mm, 7,878 nodes (the committed export) | 2.10e-2 | 3e-2 (`DISC_STRESS_REL`) |
| σ_xx − σ_yy at the node nearest the axis (r = 1.27 mm), as a fraction of 8P / (π D t) | 5 mm | 0.9937 |  |
| the held flat's reaction against P = 600 N | 5 mm | 600.0000000000248 N | 1e-6 (`DISC_LOAD_REL`) |
| largest error of σ_xx − σ_yy within 10 mm of the axis (130 nodes), by hand (the thermal request with `"size_mm": 2.5`) | 2.5 mm, 44,671 nodes | 1.04e-2 | |
| σ_xx − σ_yy at the node nearest the axis (r = 0.72 mm), by hand | 2.5 mm | 0.9969 | |

Halving the mesh halves the largest error, so at 5 mm it is the mesh's; at 2.5 mm the node nearest the axis is
0.31% under 8P / (π D t), near the 0.24% the flats take. The region's `peak_tensile_Pa` is not held: in the
committed export it is 379,556 Pa at node 3443, on the loaded diameter 3.4 mm from the axis, 0.6% under the
closed form's 2P / (π D t) = 381,972 Pa; at 2.5 mm the largest tension is 588,460 Pa on the rim 2 mm beside the
top flat, where the pressure ends and the closed form does not apply.
