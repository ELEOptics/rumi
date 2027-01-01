"""Source of bolted_joint.step (plan #3304, #3309): two 40 x 40 x 10 mm plates, `plate_bottom` (z 0 to 10) under
`plate_top` (z 10 to 20), each with a 5 mm radius clearance hole about (20, 20), clamped by one bolt of 4 mm
shank radius. The bolt is two solids meeting on the plane z = 5 across the shank, inside the bottom plate's hole
and away from the plates' interface (z = 10): `bolt_head` (head, 8 mm radius, z 20 to 24, and the shank from
z = 5 up) and `bolt_nut` (the shank to z = 5 and the nut, 8 mm radius, z -4 to 0). The clearance hole keeps the
cut's rim to the two bolt regions. Regenerate: fixtures/README.md.

Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so the solids are named by
rewriting each PRODUCT's name field after `gmsh.write`, and the FILE_NAME timestamp is pinned so the file
regenerates byte for byte. Faces are named by bolted_joint.faces.json (#76).
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "bolted_joint.step"
STAMP = "2026-12-16T00:00:00"
CX = CY = 20.0
R_HOLE, R_SHANK, R_HEAD = 5.0, 4.0, 8.0

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ


def cyl(z0, z1, r):
    return (3, occ.addCylinder(CX, CY, z0, 0, 0, z1 - z0, r))


def plate(z0):
    box = (3, occ.addBox(0, 0, z0, 40, 40, 10))
    occ.cut([box], [cyl(z0 - 1, z0 + 11, R_HOLE)])


plate(0)  # plate_bottom: product 1.1
plate(10)  # plate_top: product 1.2
occ.fuse([cyl(5, 24, R_SHANK)], [cyl(20, 24, R_HEAD)])  # bolt_head: product 1.3
occ.fuse([cyl(-4, 5, R_SHANK)], [cyl(-4, 0, R_HEAD)])  # bolt_nut: product 1.4
occ.synchronize()
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

translator = "Open CASCADE STEP translator 7.8"
for old, new in (
    ("1.1", "plate_bottom"),
    ("1.2", "plate_top"),
    ("1.3", "bolt_head"),
    ("1.4", "bolt_nut"),
    ("1", "bolted_joint"),
):
    pattern = f"'{translator} {old}'"
    if pattern not in text:
        sys.exit(f"bolted_joint.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
    text = text.replace(pattern, f"'{new}'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("bolted_joint.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
