"""rumi-mesh-gmsh's STEP summary driver (`step_import`, agent_docs/oracles/gmsh.md). Run as
`python3 -I step_import.py` in a rumi-jobs run directory holding `input.step` and `params.json`
(`{"degenerate_mm": <rumi_core::tolerance::COINCIDENT>}`); writes `summary.json`.

Imports `input.step` with `occ.importShapes` and reports, per volume (ascending tag): the faces bounding it,
the distinct edges of those faces, the edges among them no longer than `degenerate_mm` or with no 3D curve (OCCT's degenerate
edges at a sphere's poles, and its inserted wire-closing edges), and the bounding box twice: Gmsh's default, and with
`Geometry.OCCBoundsUseStl` on (the box of the tessellation, tight on B-splines where the default is loose).
Also the free curves (no surface adjacent) and the Gmsh and OCCT versions. Writes `mass.json` too: per volume
its `area` (the sum of `occ.getMass(2, f)` over its faces), `volume` (`occ.getMass(3, tag)`) and `centroid`
(`occ.getCenterOfMass(3, tag)`).
"""

import json
import re

import gmsh

with open("params.json", encoding="utf-8") as f:
    params = json.load(f)

# argv[0] is the program name; readConfigFiles=False keeps ~/.gmsh-options out of the oracle.
gmsh.initialize(["gmsh"], readConfigFiles=False)
gmsh.option.setNumber("General.Terminal", 0)
gmsh.model.occ.importShapes("input.step")
gmsh.model.occ.synchronize()

occt = re.search(r"OCC version: ([^;]+);", gmsh.option.getString("General.BuildInfo"))
volumes = [tag for _, tag in sorted(gmsh.model.getEntities(3))]


def bbox(tag):
    x0, y0, z0, x1, y1, z1 = gmsh.model.getBoundingBox(3, tag)
    return {"min": [x0, y0, z0], "max": [x1, y1, z1]}


summary = []
masses = []
for tag in volumes:
    faces = sorted({t for _, t in gmsh.model.getBoundary([(3, tag)], False, False, False)})
    edges = sorted({abs(t) for _, t in gmsh.model.getBoundary([(2, f) for f in faces], False, False, False)})
    # An edge with no 3D curve (type "Unknown": OCCT's inserted wire-closing edge) counts as degenerate too.
    degenerate = [
        e
        for e in edges
        if gmsh.model.occ.getMass(1, e) <= params["degenerate_mm"] or gmsh.model.getType(1, e) == "Unknown"
    ]
    masses.append(
        {
            "tag": tag,
            "area": sum(gmsh.model.occ.getMass(2, f) for f in faces),
            "volume": gmsh.model.occ.getMass(3, tag),
            "centroid": list(gmsh.model.occ.getCenterOfMass(3, tag)),
        }
    )
    summary.append(
        {
            "tag": tag,
            "faces": len(faces),
            "edges": len(edges),
            "degenerate_edges": len(degenerate),
            "bbox": bbox(tag),
        }
    )
# OCCT's default angular deflection (0.3 rad) leaves a polyline sag of 0.126 mm on a 279.4 mm arc; 0.02 rad keeps
# the box within 4e-3 mm of the exact one there, in about ten seconds (0.01 rad: 9e-4 mm, a hundred seconds).
gmsh.option.setNumber("Mesh.StlAngularDeflection", 0.02)
gmsh.option.setNumber("Geometry.OCCBoundsUseStl", 1)
for entry in summary:
    entry["tessellation_bbox"] = bbox(entry["tag"])

free = [t for _, t in gmsh.model.getEntities(1) if len(gmsh.model.getAdjacencies(1, t)[0]) == 0]
out = {
    "gmsh_version": gmsh.__version__,
    "occt_version": occt.group(1) if occt else "",
    "free_curves": len(free),
    "volumes": summary,
}
with open("summary.json", "w", encoding="utf-8") as f:
    json.dump(out, f, indent=2)
    f.write("\n")
with open("mass.json", "w", encoding="utf-8") as f:
    json.dump({"volumes": masses}, f, indent=2)
    f.write("\n")
gmsh.finalize()
