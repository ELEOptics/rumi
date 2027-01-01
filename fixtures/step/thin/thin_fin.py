"""Source of thin_fin.step (row graded-surface, the thin-wall cap on a bonded pair): a 10 x 10 x 10 mm solid named
`block` on x = -10 to 0, touching on x = 0 a solid named `finned`: a 5 x 10 x 10 mm slab with a fin 0.5 mm thick and
20 mm long at its foot. The fin is a thin wall next to the two solids' shared edge x = z = 0; `block` has none.
Regenerate: fixtures/README.md.

The solids are named and the FILE_NAME timestamp is pinned as in ../two_slab.py.
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "thin_fin.step"
STAMP = "2026-12-22T00:00:00"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
occ.addBox(-10, 0, 0, 10, 10, 10)  # block: product 1.1
slab = occ.addBox(0, 0, 0, 5, 10, 10)
fin = occ.addBox(5, 0, 0, 20, 10, 0.5)
occ.fuse([(3, slab)], [(3, fin)])  # finned: product 1.2
occ.synchronize()
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

translator = "Open CASCADE STEP translator 7.8"
for old, new in (("1.1", "block"), ("1.2", "finned"), ("1", "thin_fin")):
    pattern = f"'{translator} {old}'"
    if pattern not in text:
        sys.exit(f"thin_fin.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
    text = text.replace(pattern, f"'{new}'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("thin_fin.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
