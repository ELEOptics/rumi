# rumi-mesh-gmsh

STEP to a Tet4 `VolumeMesh` through the pinned Gmsh, run as a subprocess (ADR-0005, protocol
`agent_docs/oracles/gmsh.md`). Temporary: the in-house mesher replaces it.

## Key types
- `mesh_step(step, mesh_size, runs_root) -> Result<(Run, VolumeMesh), Error>`: makes a `rumi-jobs` run
  (tool `gmsh`, version `GMSH_VERSION`) holding `input.step`, `params.json` and `mesh.py`, runs
  `python3 mesh.py` there (Gmsh's Python API, a subprocess), and returns the mesh read from `mesh.msh`
  with the names from `names.json` applied. `mesh.py` fragments the solids, so bonded parts share one
  conformal mesh. A solid named in the STEP gives its tets that region (`glass`); an unnamed one stays
  `gmsh:<volume tag>`. Face tags are `gmsh:<surface id>`.
- `GMSH_VERSION`: the pin, `4.15.2`; any other `gmsh` module is refused.
- `Error::GmshUnavailable`: `python3` missing, `gmsh` not importable, or the wrong version; the message
  names `tools/oracle-gmsh/requirements.txt`.

## Test
Set up Gmsh (`tools/oracle-gmsh/README.md`), then `cargo test -p rumi-mesh-gmsh`. Without the venv's
`python3` first on `PATH` the meshing tests fail with that setup hint; they never skip.
