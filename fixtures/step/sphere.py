"""Source of sphere.step (plan #133, O3): a solid sphere of R = 10 mm centred at the origin, named
`sphere`. Regenerate: fixtures/README.md.

Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so the solid is named
by rewriting its lone PRODUCT's id and name fields after `gmsh.write`. The FILE_NAME timestamp is pinned so the file
regenerates byte for byte. The one face stays unnamed in the STEP; the face map `sphere.faces.json` names it
`outer` by the point (0, 10, 0) mm, off the OCC seam (y = 0, x > 0) and the poles (+-z).
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "sphere.step"
STAMP = "2026-10-06T00:00:00"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
occ.addSphere(0, 0, 0, 10)  # sphere: the lone product 1
occ.synchronize()
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

pattern = "'Open CASCADE STEP translator 7.8 1'"
if pattern not in text:
    sys.exit(f"sphere.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
text = text.replace(pattern, "'sphere'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("sphere.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
