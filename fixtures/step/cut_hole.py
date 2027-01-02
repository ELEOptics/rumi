"""Source of cut_hole.step (plan #2664, O6): two cylinders R = 10 mm, 10 mm tall (z = 0 to 10), each with a radial
through hole of radius 2 mm at z = 5. `over_seam` (axis at the origin) has its hole along x, so the hole crosses
the cylinder face's seam angle (0 rad, +x); `clear` (axis at x = 40) has its hole along y, a quarter turn from the
seam. OCCT splits the seam and the hole's edges itself. Regenerate: fixtures/README.md.

As two_slab.py: Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so the solids
are named by rewriting each PRODUCT's name field after `gmsh.write`, and the FILE_NAME timestamp is pinned so the
file regenerates byte for byte.
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "cut_hole.step"
STAMP = "2026-12-03T00:00:00"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
over = occ.addCylinder(0, 0, 0, 0, 0, 10, 10)
over_hole = occ.addCylinder(-15, 0, 5, 30, 0, 0, 2)
occ.cut([(3, over)], [(3, over_hole)])  # product 1.1
clear = occ.addCylinder(40, 0, 0, 0, 0, 10, 10)
clear_hole = occ.addCylinder(40, -15, 5, 0, 30, 0, 2)
occ.cut([(3, clear)], [(3, clear_hole)])  # product 1.2
occ.synchronize()
volumes = gmsh.model.getEntities(3)
if len(volumes) != 2:
    sys.exit(f"cut_hole.py: want 2 volumes, found {len(volumes)}")
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

translator = "Open CASCADE STEP translator 7.8"
for old, new in (("1.1", "over_seam"), ("1.2", "clear"), ("1", "cut_hole")):
    pattern = f"'{translator} {old}'"
    if pattern not in text:
        sys.exit(f"cut_hole.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
    text = text.replace(pattern, f"'{new}'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("cut_hole.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
