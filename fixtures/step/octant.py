"""Source of octant.step (plan #1752, O2, case A): the sphere octant x, y, z >= 0 of radius 5 mm centred at the origin
(`addSphere` latitude 0 to pi/2, longitude 0 to pi/2), named `octant`. Its three planar quarter-disc faces meet the
spherical patch, whose pole (0, 0, 5) is a vertex of the patch. Regenerate: fixtures/README.md.

Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so the solid is named
by rewriting its lone PRODUCT's id and name fields after `gmsh.write`. The FILE_NAME timestamp is pinned so the file
regenerates byte for byte.
"""

import math
import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "octant.step"
STAMP = "2026-10-06T00:00:00"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
occ.addSphere(0, 0, 0, 5, 1, 0, math.pi / 2, math.pi / 2)  # octant: lone product 1
occ.synchronize()
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

pattern = "'Open CASCADE STEP translator 7.8 1'"
if pattern not in text:
    sys.exit(f"octant.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
text = text.replace(pattern, "'octant'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("octant.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
