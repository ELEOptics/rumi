"""Source of hex_prism.step (plan #2351, M1): the hexagonal prism of `surf.py`'s `build_hex` (plan #2319's folder):
the hexagon (+-10, 0), (+-5, +-8.75) mm extruded 10 mm tall (z = 0 to 10), eight planar faces. One `PRODUCT`,
named `hex_prism`. Regenerate: fixtures/README.md.

As boss.py: Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so the lone
PRODUCT's name is rewritten after `gmsh.write`, and the FILE_NAME timestamp is pinned so the file regenerates
byte for byte.
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "hex_prism.step"
STAMP = "2026-11-22T00:00:00"
HEIGHT = 10.0
RING = [(10.0, 0.0), (5.0, 8.75), (-5.0, 8.75), (-10.0, 0.0), (-5.0, -8.75), (5.0, -8.75)]

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
points = [occ.addPoint(x, y, 0.0) for x, y in RING]
lines = [occ.addLine(points[i], points[(i + 1) % len(points)]) for i in range(len(points))]
base = occ.addPlaneSurface([occ.addCurveLoop(lines)])
occ.extrude([(2, base)], 0, 0, HEIGHT)
occ.synchronize()
if len(gmsh.model.getEntities(3)) != 1:
    sys.exit("hex_prism.py: want one volume")
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

pattern = "'Open CASCADE STEP translator 7.8 1'"
if pattern not in text:
    sys.exit(f"hex_prism.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
text = text.replace(pattern, "'hex_prism'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("hex_prism.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
