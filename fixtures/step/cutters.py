"""Source of cutters.step (plan #659, #676): solid `bar` (30 x 10 x 10 mm), solid `knife` (a slab through the
middle of `bar`, 10 mm long in x and larger than its section) and solid `core`, a small box inside `knife`.
`cut core by knife` consumes `core`; `cut bar by knife` splits `bar` into two volumes. Regenerate:
fixtures/README.md.

Solids are named by rewriting each PRODUCT's name field after `gmsh.write`, as `two_slab.py` does; the
FILE_NAME timestamp is pinned so the file regenerates byte for byte.
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "cutters.step"
STAMP = "2026-10-14T00:00:00"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
occ.addBox(0, 0, 0, 30, 10, 10)  # bar: product 1.1
occ.addBox(10, -1, -1, 10, 12, 12)  # knife: product 1.2, spans bar's section
occ.addBox(12, 4, 4, 2, 2, 2)  # core: product 1.3, inside knife
occ.synchronize()
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

translator = "Open CASCADE STEP translator 7.8"
for old, new in (("1.1", "bar"), ("1.2", "knife"), ("1.3", "core"), ("1", "cutters")):
    pattern = f"'{translator} {old}'"
    if pattern not in text:
        sys.exit(f"cutters.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
    text = text.replace(pattern, f"'{new}'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("cutters.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
