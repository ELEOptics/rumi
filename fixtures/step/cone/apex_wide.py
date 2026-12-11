"""Source of cone/apex_wide.step (row pole-face): a solid cone, radius 0 at the origin (its placement, the apex) growing
to 10 tan(60 degrees) mm at z = 10 mm, named `apex_wide`, so its half-angle is 60 degrees and its outward normals tilt 30
degrees from the axis, inside E4-05 step 4's 45-degree chart limit: a cone's apex that reaches the sized chart.
Regenerate: fixtures/README.md. As apex.py otherwise.

Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so the solid is named
by rewriting its lone PRODUCT's id and name fields after `gmsh.write`. The FILE_NAME timestamp is pinned so the file
regenerates byte for byte. Gmsh writes a `CONICAL_SURFACE` of radius 0 at the placement.
"""

import os
import re
import sys
import tempfile

import math

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "apex_wide.step"
STAMP = "2026-10-06T00:00:00"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
occ.addCone(0, 0, 0, 0, 0, 10, 0, 10 * math.tan(math.radians(60)))  # apex_wide: the lone product 1
occ.synchronize()
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

pattern = "'Open CASCADE STEP translator 7.8 1'"
if pattern not in text:
    sys.exit(f"apex_wide.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
text = text.replace(pattern, "'apex_wide'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("apex_wide.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
