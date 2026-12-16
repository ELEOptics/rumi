"""Source of block_a.step and block_b.step, the two 10 x 10 x 50 mm blocks of the tied bar (plan #3227, from plan
#3052's `run.sh tie`): block_a.step (z 0..50) and block_b.step (z 50..100), written into the directory argv[1].
Each is meshed alone, so their faces at z = 50 do not match. Gmsh's OCC kernel writes the STEP (mm); the
FILE_NAME timestamp is pinned so a regenerated file is identical byte for byte. Regenerate: fixtures/README.md.
Usage: tools/oracle-gmsh/.venv/bin/python3 -I fixtures/tie/blocks.py fixtures/tie"""

import os
import re
import sys
import tempfile

import gmsh

STAMP = "2026-12-14T00:00:00"

out = sys.argv[1]
os.makedirs(out, exist_ok=True)
for name, z0 in (("block_a", 0.0), ("block_b", 50.0)):
    gmsh.initialize()
    gmsh.option.setNumber("General.Terminal", 0)
    gmsh.model.add(name)
    gmsh.model.occ.addBox(0.0, 0.0, z0, 10.0, 10.0, 50.0)
    gmsh.model.occ.synchronize()
    with tempfile.TemporaryDirectory() as tmp:
        raw = os.path.join(tmp, "raw.step")
        gmsh.write(raw)
        text = open(raw).read()
    gmsh.finalize()
    text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
    if n != 1:
        sys.exit("blocks.py: no single FILE_NAME line to pin")
    with open(os.path.join(out, name + ".step"), "w", newline="") as f:
        f.write(text)
print("wrote", out)
