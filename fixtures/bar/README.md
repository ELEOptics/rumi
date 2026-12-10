# The constrained bar, with its regions in the export

A small recorded example of the field export's optional keys (roadmap row `export-fields`, R13; ADR-0062), for
phos-core's reader and Phos's chain test at a pinned revision. Its files are held by
`crates/rumi-cli/tests/export_fixture.rs` and change only as `agent_docs/testing/README.md`, Immutability, allows.

## The case

`fixtures/step/bar.step` (a 10 × 10 × 100 mm box, one region `gmsh:1`), Tet10 at 10 mm on the Gmsh path. Both
ends at 313.15 K, so the bar is uniformly 20 K above its stress-free 293.15 K. Rollers hold z on both ends, x on
x = 0 and y on y = 0. E = 69 GPa, ν = 0.33, α = 23e-6 /K.

Closed form (Timoshenko and Goodier, thermal stress; the uniaxially constrained bar), which the test reads back
from the committed export:

| Quantity | Value |
| -- | -- |
| stress at every node of the region, `sigma_Pa` | (0, 0, −E α ΔT, 0, 0, 0), E α ΔT = 31.74 MPa |
| displacement, `u_mm` | ((1 + ν) α ΔT x, (1 + ν) α ΔT y, 0) |
| the end rollers' reactions, `reactions[0]` and `reactions[1]` | +3174 N and −3174 N along z (E α ΔT over the 100 mm² section) |
| the lateral rollers' reactions, `reactions[2]` and `reactions[3]` | zero |
| the peak tensile stress, `peak_tensile_Pa` | zero (round-off; the node it names is arbitrary) |

## The files

| File | What |
| -- | -- |
| `requests/thermal.json` | the `thermal_steady` request, `"export": "regions"` |
| `requests/structural.json` | the `structural_static` request, `"export": "regions"`; it takes `thermal_run_id` from the thermal call |
| `export/thermal.regions.json` | the thermal run's `export.json`: per face `T_K` and `region`; the region's `nodes` (481, mid-edge nodes included), `xyz_mm`, `cells` (`tet10`, 218 cells) and `T_K` |
| `export/structural.regions.json` | the structural run's `export.json`: per face `u_mm`, `T_K`, `region` and `sigma_Pa`; the region's `nodes`, `xyz_mm`, `cells`, `T_K`, `u_mm`, `sigma_Pa`, `peak_tensile_Pa`, `peak_tensile_node`; and `reactions` |

Recorded on 2026-12-07 (rumi at the commit that last changed the export files, Gmsh 4.15.2, macOS arm64), from the repository
root with Gmsh on `PATH`:

```sh
T=$(rumi thermal_steady fixtures/bar/requests/thermal.json --runs runs)
S=$(sed "s/^{/{\"thermal_run_id\": \"$T\",/" fixtures/bar/requests/structural.json | rumi structural_static - --runs runs)
cp runs/$T/export.json fixtures/bar/export/thermal.regions.json
cp runs/$S/export.json fixtures/bar/export/structural.regions.json
```

Both files have `version` 1 and read with a version 1 reader, which sees the faces' `T_K` or `u_mm` and ignores
the rest. The `run` and `upstream` ids are those of the recording. As for the mirror's exports, the replay
expects Gmsh's node ids as recorded, which is measured on macOS only (roadmap row AM).
