# Fixtures

Every fixture records its source and how it was made (`agent_docs/testing/README.md`, Fixture layout).

## `step/`
| File | What | Source | Made with |
|---|---|---|---|
| `bar.step` | box 10 × 10 × 100 mm at the origin, mm units, 6 faces (O1, plan #4) | `bar.geo` | Gmsh 4.15.2 (`pip install gmsh==4.15.2`), 2026-09-26 |

Regenerate, from `fixtures/step/` with the Gmsh venv's `bin` on `PATH`:

```sh
gmsh bar.geo -0 -o bar.step -format step
```

The STEP header carries a timestamp, so a regenerated file differs in its `FILE_NAME` line only.
Committed `bar.step`: SHA-256 `431f3117501a11df3034dbf89c481f7382e7aa768819c782e016450c276de946`.
