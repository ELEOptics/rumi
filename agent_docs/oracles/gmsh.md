# Gmsh mesher (tools/oracle-gmsh)

Temporary volume mesher (ADR-0005) until the in-house meshing row. Runs the pinned Gmsh
(`tools/oracle-gmsh/requirements.txt`, 4.15.2) as a separate process exchanging files. Client:
`rumi-mesh-gmsh`.

Protocol (v2), in a `rumi-jobs` run directory (tool `gmsh`, version = the pin):
1. `python3 -c "import gmsh; print(gmsh.__version__)"` must print the pin, or the client errors naming
   `requirements.txt`. `python3` is the venv's when its `bin` is first on `PATH` (`11-quirks.md`, #62).
2. The client writes `input.step` (the caller's STEP bytes), `params.json` (`{"mesh_size_mm": <mesh size>}`)
   and `mesh.py` (`crates/rumi-mesh-gmsh/src/mesh.py`, embedded in the client).
3. It runs `python3 mesh.py` with the run directory as the working directory. `mesh.py`, on Gmsh's Python
   API: sets `Mesh.MeshSizeMax`, `Mesh.MshFileVersion = 4.1` and `Mesh.SaveAll = 1`; merges `input.step`;
   fragments every volume against the others (`occ.fragment`, the API form of
   `BooleanFragments{ Volume{:}; Delete; }{}`), so bonded parts share one conformal mesh and each pair of
   touching faces becomes one interior surface; meshes in 3D; writes `mesh.msh` and `names.json`.
4. `names.json` is a list of `{"dim", "tag", "name"}`, one per volume or surface with a non-empty
   `getEntityName` after fragmenting (raw Gmsh names, e.g. `Shapes/two_slab/2/glass`).
5. The client reads `mesh.msh` (MSH 4.1 ASCII) with `rumi_mesh::read_msh`, then applies the names: a
   volume's region is the last `/` component of its name (`glass`). A volume with no name, or one OCCT
   named itself (`Open CASCADE STEP translator 7.8 1`, which Gmsh 4.15.2 gives `bar.step`'s solid), keeps
   region `gmsh:<volume tag>`.

Units: Gmsh keeps the STEP's mm (the OpenCASCADE import does not rescale an mm STEP).
Face tags: `gmsh:<surface entity tag>` after fragmenting, from the `$Elements` block of each boundary
triangle; no STEP face name reaches Gmsh (#62). They are not stable across Gmsh versions, geometry edits or
fragmenting; select faces by geometry (plane) until E3-09.
The run's input hashes cover `input.step`, `params.json` and `mesh.py`, so the mesh size and the driver are
part of the run id.
