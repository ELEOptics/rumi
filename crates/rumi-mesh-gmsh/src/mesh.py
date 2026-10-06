"""rumi-mesh-gmsh's Gmsh driver (protocol v2, agent_docs/oracles/gmsh.md). Run as `python3 mesh.py` in a
rumi-jobs run directory holding `input.step` and `params.json`; writes `mesh.msh` and `names.json`.

Every solid is fragmented against the others, so bonded parts share one conformal mesh and their touching
faces become one interior surface. `names.json` lists every named volume and surface after fragmenting,
as Gmsh's raw `getEntityName` (the Rust reader turns it into a region).
"""

import json

import gmsh

with open("params.json") as f:
    params = json.load(f)

gmsh.initialize()
try:
    gmsh.option.setNumber("General.Terminal", 0)
    gmsh.option.setNumber("Mesh.MeshSizeMax", params["mesh_size_mm"])
    gmsh.option.setNumber("Mesh.MshFileVersion", 4.1)
    gmsh.option.setNumber("Mesh.SaveAll", 1)
    gmsh.merge("input.step")
    occ = gmsh.model.occ
    volumes = occ.getEntities(3)
    if len(volumes) > 1:
        occ.fragment(volumes[:1], volumes[1:])
        occ.synchronize()
    gmsh.model.mesh.generate(3)
    gmsh.write("mesh.msh")
    names = [
        {"dim": dim, "tag": tag, "name": name}
        for dim in (2, 3)
        for _, tag in gmsh.model.getEntities(dim)
        if (name := gmsh.model.getEntityName(dim, tag))
    ]
    with open("names.json", "w") as f:
        json.dump(names, f, indent=1)
        f.write("\n")
finally:
    gmsh.finalize()
