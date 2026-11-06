"""Source of apex.step (plan #1569, O2): a solid cone, radius 0 at the origin (its placement, the apex) growing to 5 mm
at z = 10 mm, named `apex`. Regenerate: fixtures/README.md.

Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so the solid is named
by rewriting its lone PRODUCT's id and name fields after `gmsh.write`. The FILE_NAME timestamp is pinned so the file
regenerates byte for byte. Gmsh writes a `CONICAL_SURFACE` of radius 0 at the placement.
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "apex.step"
STAMP = "2026-10-06T00:00:00"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
occ.addCone(0, 0, 0, 0, 0, 10, 0, 5)  # apex: the lone product 1
occ.synchronize()
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

pattern = "'Open CASCADE STEP translator 7.8 1'"
if pattern not in text:
    sys.exit(f"apex.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
text = text.replace(pattern, "'apex'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("apex.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
