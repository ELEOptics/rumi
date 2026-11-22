"""Plan #2319 M1: mesh one input alone as spec E4-08's count.py did, save it as MSH 4.1 ASCII, print its counts.

    python surf.py <hex|barrel|lens1|cooke1> <out.msh>

Run from the repo root (STEP paths are relative to it) with the repo's Gmsh venv on PATH. Exits 1 if Gmsh fails.
"""
import sys

import gmsh

# name -> (STEP file or None for the occ-built prism, entity name, Mesh.MeshSizeMax, Geometry.ToleranceBoolean)
INPUTS = {
    "hex": (None, None, 5.0, None),
    "barrel": ("fixtures/step/triplet.step", "Shapes/triplet/1/barrel", 1.0, 1e-3),
    "lens1": ("fixtures/step/triplet.step", "Shapes/triplet/2/lens1", 1.0, 1e-3),
    "cooke1": ("fixtures/step/Cooke Triplet Barrel Demo.step", "Shapes/Lens 1", 1.0, 2e-3),
}


def build_hex(occ):
    """Hexagonal prism, height 10 mm, vertices (+-10, 0) and (+-5, +-8.75) (#1878's solid)."""
    outline = [(10.0, 0.0), (5.0, 8.75), (-5.0, 8.75), (-10.0, 0.0), (-5.0, -8.75), (5.0, -8.75)]
    pts = [occ.addPoint(x, y, 0.0) for x, y in outline]
    lines = [occ.addLine(pts[i], pts[(i + 1) % 6]) for i in range(6)]
    surf = occ.addPlaneSurface([occ.addCurveLoop(lines)])
    occ.extrude([(2, surf)], 0.0, 0.0, 10.0)
    occ.synchronize()


def load_step(occ, step, name, tol):
    gmsh.merge(step)
    gmsh.option.setNumber("Geometry.ToleranceBoolean", tol)
    loose = [(1, t) for _, t in gmsh.model.getEntities(1) if not len(gmsh.model.getAdjacencies(1, t)[0])]
    occ.remove(loose)
    occ.synchronize()
    keep = [t for _, t in occ.getEntities(3) if gmsh.model.getEntityName(3, t) == name]
    assert len(keep) == 1, f"{name!r}: {len(keep)} volumes"
    occ.remove([(3, t) for _, t in occ.getEntities(3) if t != keep[0]], recursive=True)
    occ.synchronize()


def fresh(key):
    """A new model holding input `key` alone, as count.py loaded it."""
    step, name, size, tol = INPUTS[key]
    gmsh.initialize(["gmsh"], readConfigFiles=False)
    gmsh.option.setNumber("General.Terminal", 0)
    gmsh.option.setNumber("Mesh.MeshSizeMax", size)
    occ = gmsh.model.occ
    if step is None:
        build_hex(occ)
    else:
        load_step(occ, step, name, tol)


def main():
    key, out = sys.argv[1], sys.argv[2]
    size = INPUTS[key][2]
    # generate(2) first on its own model: running it before generate(3) on one model changes the volume mesh
    # (lens1: 1959 nodes, not count.py's 1963), so the saved mesh comes from a second model that runs generate(3) only.
    fresh(key)
    gmsh.model.mesh.generate(2)
    tris2 = len(gmsh.model.mesh.getElementsByType(2)[0])
    gmsh.finalize()
    fresh(key)
    try:
        gmsh.model.mesh.generate(3)
    except Exception as ex:
        print(f"{key}: FAILED {ex}")
        sys.exit(1)
    gmsh.model.mesh.removeDuplicateNodes()
    nodes = len(gmsh.model.mesh.getNodes()[0])
    tets = len(gmsh.model.mesh.getElementsByType(4)[0])
    tris3 = len(gmsh.model.mesh.getElementsByType(2)[0])
    gmsh.option.setNumber("Mesh.MshFileVersion", 4.1)
    gmsh.option.setNumber("Mesh.Binary", 0)
    gmsh.write(out)
    same = "same" if tris2 == tris3 else f"DIFFERS, {tris2} after generate(2) alone"
    print(f"{key}: size {size:g}, nodes {nodes}, tets {tets}, surface triangles {tris3} (generate(2): {same})")
    gmsh.finalize()


main()
