"""Source of boss.step (plan #1366, O1): a 20 x 20 x 5 mm plate with a cylindrical boss (R = 5 mm, 10 mm
tall) on its top face, the two circular edges filleted at 1 mm: a convex fillet at the boss top (z = 15) and
a concave one at its foot (z = 5). Both are toroidal surfaces. The solid is named `boss`. Regenerate:
fixtures/README.md.

As sphere.py: Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so the lone
PRODUCT's name is rewritten after `gmsh.write`, and the FILE_NAME timestamp is pinned so the file regenerates
byte for byte.
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "boss.step"
STAMP = "2026-10-29T00:00:00"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
plate = occ.addBox(-10, -10, 0, 20, 20, 5)
boss = occ.addCylinder(0, 0, 5, 0, 0, 10, 5)
fused, _ = occ.fuse([(3, plate)], [(3, boss)])
occ.synchronize()
volume = fused[0][1]
circles = []
for _, curve in gmsh.model.getEntities(1):
    if gmsh.model.getType(1, curve) == "Circle":
        z = gmsh.model.getBoundingBox(1, curve)[2]
        if abs(z - 5) < 1e-6 or abs(z - 15) < 1e-6:
            circles.append(curve)
if len(circles) != 2:
    sys.exit(f"boss.py: want 2 circles at z = 5 and z = 15, found {len(circles)}")
occ.fillet([volume], circles, [1.0])
occ.synchronize()
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

pattern = "'Open CASCADE STEP translator 7.8 1'"
if pattern not in text:
    sys.exit(f"boss.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
text = text.replace(pattern, "'boss'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("boss.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
