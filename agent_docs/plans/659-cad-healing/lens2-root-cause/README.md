# Why Lens 2 does not mesh: the root-cause probes

Out-of-tree style probes, kept here so the facts in `12-cad-healing.md` ("Lens 2 root cause") and the two images one
level up (`lens2-root-cause.png`, `lens2-rebuilt-mesh.png`, on #384) can be re-run. Not run by any gate. Same Python
as `../figures/` (its README has the venv command); run from the repo root with the oracle Gmsh on `PATH`:

```sh
agent_docs/plans/659-cad-healing/lens2-root-cause/run.sh /tmp/fig/bin/python /tmp/lens2-out
```

| Script | Shows |
| -- | -- |
| `stepdump.py` | from the STEP text alone: Lens 1 and Lens 3 rims are B-spline surfaces, Lens 2's is a `CYLINDRICAL_SURFACE` |
| `consistency.py` | per lens, how far each rim edge curve lies from the rim face it bounds, and each vertex |
| `exp_concave.py` | an exact biconcave lens of Lens 2's shape meshes alone and bonds to the real barrel |
| `rebuild_lens2.py` | Lens 2 rebuilt from its exported NURBS optical surfaces and an exact coaxial cylinder; meshes alone |
| `exp_full.py` | the whole assembly with the rebuilt Lens 2 (rim radius and `TOLB` as arguments), with mesh checks |
| `fig_root.py` | the root-cause figure; its numbers are typed in from the runs above, so re-check them before re-rendering |

A prototype, not a heal rumi has: `mesh.py` has no rebuild operation and no boolean tolerance (ADR-0025).
