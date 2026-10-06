"""Source of two_slab.step (plan #60, O1): a 10 x 10 x 30 mm solid named `metal` under a 10 x 10 x 20 mm
solid named `glass`, touching on z = 30 mm. Regenerate: fixtures/README.md.

Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so the solids are named
by rewriting each PRODUCT's name field after `gmsh.write`. The FILE_NAME timestamp is pinned so the file
regenerates byte for byte. Faces stay unnamed: no STEP face label reaches Gmsh (#62); they are named by the
face map (#76).
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "two_slab.step"
STAMP = "2026-10-05T00:00:00"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
occ.addBox(0, 0, 0, 10, 10, 30)  # metal: product 1.1
occ.addBox(0, 0, 30, 10, 10, 20)  # glass: product 1.2
occ.synchronize()
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

translator = "Open CASCADE STEP translator 7.8"
for old, new in (("1.1", "metal"), ("1.2", "glass"), ("1", "two_slab")):
    pattern = f"'{translator} {old}'"
    if pattern not in text:
        sys.exit(f"two_slab.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
    text = text.replace(pattern, f"'{new}'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("two_slab.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
