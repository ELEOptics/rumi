# The mirror under load

The first run of the STOP chain (roadmap row `mirror-under-load`, R12; ADR-0060): a flat solid mirror on an edge
support and on three pads, under its own weight and a front-to-back gradient. phos-core's reader and Phos's
chain test read this directory at a pinned revision, so its files are held by tests
(`crates/rumi-cli/tests/mirror_fixture.rs`) and change only as `agent_docs/testing/README.md`, Immutability, allows.

## The part

| File | What | Source | Made with |
| -- | -- | -- | -- |
| `mirror.step` | a disc of radius 100 mm and thickness 10 mm (diameter-to-thickness ratio 20), mm units, one `PRODUCT` named `mirror`, 9 faces: the optical face on z = 0 (outward normal −Z), the back on z = 10 with three pads of radius 3 mm cut into it (centres at radius 64.5 mm, 90°, 210° and 330° from +X), and the rim as four quarter cylinders, so the mesh has nodes at (±100, 0, z) and (0, ±100, z), z = 0 and 10 | `mirror.py` | `python3 mirror.py`, Gmsh 4.15.2 Python API, 2026-12-07 |
| `mirror.faces.json` | the face map (`crates/rumi-mesh-gmsh/README.md`): `opt:0` (the optical face; phos-core's interface index, ADR-0023), `mirror:back`, `mirror:pad0` to `mirror:pad2`, `mirror:rim0` to `mirror:rim3` (rim k spans 90 k to 90 (k + 1) degrees) | `mirror.py` | the same run |

Regenerate, from `fixtures/mirror/` with the Gmsh venv's `bin` on `PATH`: `python3 mirror.py`. The script names
the `PRODUCT` and pins the `FILE_NAME` timestamp, so the file regenerates byte for byte. Committed `mirror.step`:
SHA-256 `fdd59b80c0a4e0619ddba16ee563985923aea8368a397c8b090ed11b2adc4b7a`.

## The cases

Constants by value (fused-silica-like): E = 73 GPa, ν = 0.17, α = 0.55e-6 /K, k = 1.38 W/(m·K), ρ|g| = 2200 kg/m³
× 9.81 m/s² = 21,582 N/m³ along −Z; the stress-free temperature is 293.15 K. Tet10 on the Gmsh path.

| Case | Thermal request | Structural request | Held by | Checked against |
| -- | -- | -- | -- | -- |
| `edge-gravity` | `requests/thermal.uniform.json` (293.15 K on both planes) | `requests/structural.edge-gravity.json` | the rim (`mirror:rim0` to `rim3`) in z: the support line is the cylinder r = 100 mm; three rim vertices hold x, y and the rotation about z | a simply supported plate under its own weight with the shear term: centre sag 2.4046e-4 mm (Timoshenko and Woinowsky-Krieger 1959, arts. 16 and 20) |
| `free-gradient` | `requests/thermal.gradient.json` (the front at 293.15 K, the back 1 K warmer) | `requests/structural.free-gradient.json` | 3-2-1 on three rim vertices of the front | a stress-free spherical bow of curvature α ΔT / h = 5.5e-8 /mm: the centre 2.75e-4 mm toward the back |
| `pads` | `requests/thermal.gradient.json` | `requests/structural.pads.json` (gravity and the gradient) | the three pads in z, every node of each 3 mm disc, so a pad also resists the local tilt of the back: three small faces, not three kinematic points; the same three rim vertices | CalculiX 2.23 on the same mesh (`crates/rumi-ccx/tests/mirror.rs`) |

The closed forms are tested at 5 mm, two elements through the thickness
(`crates/rumi-structural/tests/mirror_under_load.rs`, which also records the change under two mesh halvings). The
requests here mesh at 10 mm, one Tet10 through the thickness, to keep the committed exports small: the edge case
is then 0.47% of the sag off the closed form, against 0.37% at 5 mm.

## Running a case

From the repository root, with Gmsh on `PATH`. `thermal_steady` meshes the STEP (a mesh run) and prints the
thermal run's id; the structural request takes that id as `thermal_run_id`:

```sh
T=$(rumi thermal_steady fixtures/mirror/requests/thermal.gradient.json --runs runs)
S=$(sed "s/^{/{\"thermal_run_id\": \"$T\",/" fixtures/mirror/requests/structural.pads.json | rumi structural_static - --runs runs)
ls runs/$S/export.json
```

## The recorded exports

`export/<case>.json` is the `export.json` (ADR-0018, `version` 1) of each case's structural run, and
`export/thermal-gradient.json` that of the gradient's thermal run (`T_K` per face), recorded with the commands
above on 2026-12-07 (rumi at the commit that added this file, Gmsh 4.15.2, macOS arm64). Each holds every
boundary face by name with its `nodes`, `xyz_mm` and `u_mm` (or `T_K`), in the STEP's frame. The `run` and
`upstream` ids are those of the recording; a later build gives other ids and the same fields.
`mirror_fixture.rs` runs the requests again and compares the fields.

`export/pads.stress.json` is the `pads` case again with `"export": "stress"` added to both requests (roadmap row
`export-fields`, ADR-0062; recorded the same day at the commit that last changed it): each face also carries its
`region`, `T_K` and `sigma_Pa`, the region `mirror` its `peak_tensile_Pa` and `peak_tensile_node`, and
`reactions` the force on each of the six mounts: the three pads carry 2.260, 2.263 and 2.256 N along z, which
sum to the mirror's weight ρ g π a² h = 6.780 N (`crates/rumi-cli/tests/export_fixture.rs`). A version 1 reader
reads it as it reads `pads.json`. A region's full fields (`"export": "regions"`) are 8 MB for this mesh, so
that form's recorded example is the small bar of `fixtures/bar/`.

The comparison expects the same node ids as the recording. Gmsh's determinism is measured on macOS only (roadmap
row AM), so on another platform the replay test may fail on node ids while the closed-form test still holds.

## Measured

On 2026-12-07 (Gmsh 4.15.2, CalculiX 2.23, macOS arm64), with the tests named above and `--nocapture`:

| What | Mesh | Result | Tolerance |
| -- | -- | -- | -- |
| `edge-gravity`: largest error of u_z on `opt:0` against the plate, as a fraction of the centre sag | 10 mm, 13,023 nodes | 4.72e-3 | 1e-2 (`MIRROR_SAG_REL`) |
| the same | 5 mm, 39,916 nodes | 3.67e-3 | 1e-2 |
| the same, by hand (`RUMI_MIRROR_SIZES=2.5`) | 2.5 mm, 161,205 nodes | 3.49e-3 | the row's kill criterion, 2e-2 |
| `free-gradient`: largest error of u_z on `opt:0` against the bow, as a fraction of the bow | 5 mm | 3.8e-6 | 1e-3 (`MIRROR_BOW_REL`) |
| the same | 10 mm (the committed export) | 1.9e-5 | 1e-3 |
| `free-gradient`: largest stress component, as a fraction of E α ΔT | 5 mm | 7.1e-3 | 2e-2 (`MIRROR_BOW_STRESS_REL`) |
| `pads`: rumi against CalculiX, relative L2 of u over all nodes | 5 mm | 1.9e-6 | 1e-5 (`XCHECK_U_REL`) |

Under the two halvings the edge case changes by 1.0e-3 and then 1.8e-4 of the sag, and settles 0.35% under the
closed form, whose shear factor (3/2, the shear strain at the middle surface) is the larger of the two in use.
