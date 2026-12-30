"""Source of overlap3.step (plan #659, CR #672): solids `a` and `b` overlap uncut (10 mm cubes, b shifted 5 mm
in x) and solid `c` stands apart with the highest tag. A heal map that drops `c` must not bring its name back
on the a/b fragment piece. Regenerate: fixtures/README.md.

Solids are named by rewriting each PRODUCT's name field after `gmsh.write`, as `two_slab.py` does; the
FILE_NAME timestamp is pinned so the file regenerates byte for byte.
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "overlap3.step"
STAMP = "2026-10-14T00:00:00"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
occ.addBox(0, 0, 0, 10, 10, 10)  # a: product 1.1
occ.addBox(5, 0, 0, 10, 10, 10)  # b: product 1.2, overlaps a
occ.addBox(50, 0, 0, 10, 10, 10)  # c: product 1.3, apart
occ.synchronize()
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

translator = "Open CASCADE STEP translator 7.8"
for old, new in (("1.1", "a"), ("1.2", "b"), ("1.3", "c"), ("1", "overlap3")):
    pattern = f"'{translator} {old}'"
    if pattern not in text:
        sys.exit(f"overlap3.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
    text = text.replace(pattern, f"'{new}'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("overlap3.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
