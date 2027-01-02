# Plan #659 figures

The three PNGs one level up, and the facts they show, rendered from `fixtures/step/Cooke Triplet Barrel Demo.step`
and the `rumi mesh` run of it at 1 mm (run `281f5668…` at 2ed9273). Shown on #685 (M1 decision) and #384 (Lens 2).
Not run by any gate: re-run by hand, and check the printed facts still match `12-cad-healing.md`, "Lens 2 at the
micrometre scale".

```sh
uv venv /tmp/fig && uv pip install --python /tmp/fig/bin/python gmsh==4.15.2 matplotlib==3.10.9 numpy
export PATH="$PWD/tools/oracle-gmsh/.venv/bin:$PATH"
agent_docs/plans/659-cad-healing/figures/run.sh /tmp/fig/bin/python /tmp/fig-out
```

| Script | Writes |
| -- | -- |
| `outline.py` | the y = 0 section outline of each solid (JSON) |
| `rim_vs_bore.py` | rim minus bore radius at 360 angles per lens (JSON; prints min, max, mean) |
| `lens2_facts.py` | prints Lens 2's curves, vertices and rim radius; meshes Lens 2 alone (2D `.msh`; prints the 3D PLC Error) |
| `fig_heal_map.py`, `fig_healed_mesh.py`, `fig_lens2.py` | the PNGs; `loadmesh.py` reads a run's `mesh.msh` and `names.json` |

Entity tags (faces, curves, vertices) are those `importShapes` gives on this STEP with Gmsh 4.15.2; another version
may renumber them. The Python here is not under `tools/`, so it is not source to `check-tests-touched.sh`, and its
gmsh is a separate venv, not the oracle's (which has no matplotlib).
