"""Source of cusp/cusp.step (the corner-fan CR, from #3362's sibling on NIST ctc_04 ap203): the box 20 x 10 x 5 mm at
the origin less a cylinder of radius 10 mm about the z-axis line through (0, 10), named `cusp`. The cylinder is tangent
to the box's y = 0 wall along the z-axis, so the top and bottom faces each have a 0-degree corner (a cusp) at the
origin's line, between the y = 0 edge and the quarter arc; their other three corners are 90 degrees.
Regenerate: fixtures/README.md. As apex.py otherwise.

Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so the solid is named
by rewriting its lone PRODUCT's id and name fields after `gmsh.write`. The FILE_NAME timestamp is pinned so the file
regenerates byte for byte.
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "cusp.step"
STAMP = "2026-12-17T00:00:00"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
box = occ.addBox(0, 0, 0, 20, 10, 5)
cyl = occ.addCylinder(0, 10, -1, 0, 0, 7, 10)
occ.cut([(3, box)], [(3, cyl)])  # cusp: the lone product 1
occ.synchronize()
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

pattern = "'Open CASCADE STEP translator 7.8 1'"
if pattern not in text:
    sys.exit(f"cusp.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
text = text.replace(pattern, "'cusp'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("cusp.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
