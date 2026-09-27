# rumi-mesh-gmsh

STEP to a Tet4 `VolumeMesh` through the pinned Gmsh, run as a subprocess (ADR-0005, protocol
`agent_docs/oracles/gmsh.md`). Temporary: the in-house mesher replaces it.

## Key types
- `mesh_step(step, mesh_size, runs_root) -> Result<(Run, VolumeMesh), Error>`: makes a `rumi-jobs` run
  (tool `gmsh`, version `GMSH_VERSION`) holding `input.step`, `mesh.geo` and `mesh.msh`, and returns the
  mesh. Face tags are `gmsh:<surface id>`.
- `GMSH_VERSION`: the pin, `4.15.2`; any other `gmsh` is refused.
- `Error::GmshUnavailable`: `gmsh` missing, broken or the wrong version; the message names
  `tools/oracle-gmsh/requirements.txt`.

## Test
Set up Gmsh (`tools/oracle-gmsh/README.md`), then `cargo test -p rumi-mesh-gmsh`. Without `gmsh` on
`PATH` the bar test fails with that setup hint; it never skips.
