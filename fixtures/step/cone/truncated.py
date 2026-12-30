"""Source of cone/frustum.step and cone/countersunk.step (#3526): cones cut off before their apex, whose face
OpenCASCADE closes with a seam edge used twice. `frustum` is a solid cone of radius 10 mm at z = 0 and 5 mm at
z = 10 mm. `countersunk` is a 30 x 30 x 8 mm plate (x, y in -15..15, z in 0..8) with a through hole of radius 3 mm
and a countersink that widens from radius 3 mm at z = 4 mm to 7 mm at z = 8 mm.
Regenerate: fixtures/README.md. The optional argument is the output directory (default: the current one).

Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so each solid is named by
rewriting its lone PRODUCT's id and name fields after `gmsh.write`. Gmsh numbers its default product name per
process, so any number matches. The FILE_NAME timestamp is pinned so each file regenerates byte for byte.
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "."
STAMP = "2026-12-28T00:00:00"


def frustum(occ):
    occ.addCone(0, 0, 0, 0, 0, 10, 10, 5)


def countersunk(occ):
    plate = occ.addBox(-15, -15, 0, 30, 30, 8)
    hole = occ.addCylinder(0, 0, -1, 0, 0, 10, 3)
    sink = occ.addCone(0, 0, 4, 0, 0, 4, 3, 7)
    occ.cut([(3, plate)], [(3, hole), (3, sink)])


def write(name, make):
    gmsh.initialize()
    gmsh.option.setNumber("General.Terminal", 0)
    make(gmsh.model.occ)
    gmsh.model.occ.synchronize()
    with tempfile.TemporaryDirectory() as tmp:
        raw = os.path.join(tmp, "raw.step")
        gmsh.write(raw)
        text = open(raw).read()
    gmsh.finalize()

    if len(re.findall(r"=\s*PRODUCT\(", text)) != 1:
        sys.exit(f"truncated.py: {name} has no single PRODUCT")
    text, n = re.subn(r"'Open CASCADE STEP translator 7\.8 \d+'", f"'{name}'", text)
    if n == 0:
        sys.exit("truncated.py: no translator 7.8 product name in Gmsh's STEP; the Gmsh version changed")
    text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
    if n != 1:
        sys.exit("truncated.py: no single FILE_NAME line to pin")
    with open(os.path.join(OUT, f"{name}.step"), "w", newline="") as f:
        f.write(text)


write("frustum", frustum)
write("countersunk", countersunk)
