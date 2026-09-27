# Gmsh mesher (tools/oracle-gmsh)

Temporary volume mesher (ADR-0005) until the in-house meshing row. Runs the pinned Gmsh
(`tools/oracle-gmsh/requirements.txt`, 4.15.2) as a separate process exchanging files. Client:
`rumi-mesh-gmsh`.

Protocol (v1), in a `rumi-jobs` run directory (tool `gmsh`, version = the pin):
1. `gmsh --version` must print the pin, or the client errors naming `requirements.txt`.
2. The client writes `input.step` (the caller's STEP bytes) and `mesh.geo`:
   ```
   Merge "input.step";
   Mesh.MeshSizeMax = <mesh size, mm>;
   Mesh.MshFileVersion = 4.1;
   Mesh.SaveAll = 1;
   ```
3. It runs `gmsh mesh.geo -3 -o mesh.msh` with the run directory as the working directory.
4. It reads `mesh.msh` (MSH 4.1 ASCII) with `rumi_mesh::read_msh`.

Units: Gmsh keeps the STEP's mm (the OpenCASCADE import does not rescale an mm STEP).
Face tags: `gmsh:<surface entity tag>`, from the `$Elements` block of each boundary triangle. They are
not stable across Gmsh versions or geometry edits; select faces by geometry (plane) until E3-09.
The run's input hashes cover `input.step` and `mesh.geo`, so the mesh size is part of the run id.
