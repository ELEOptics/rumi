"""Source of bond_disc.step and bond_disc.faces.json (roadmap row `interface-layers`, R14's bonded layer): a
thin disc of radius A and thickness T, the solid named `elastomer`, to be compressed between rigid plates (its two
flats held) and compared with Gent and Lindley's apparent modulus. Regenerate: fixtures/bond/README.md.

The disc's axis is z through the origin: `elastomer:bottom` is the plane z = 0, `elastomer:top` the plane z = T,
`elastomer:rim` the cylinder r = A. S = A / (2 T) = 2.

As fixtures/disc/disc.py: Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so
the lone PRODUCT's name is rewritten after `gmsh.write`, and the FILE_NAME timestamp is pinned so the file
regenerates byte for byte.
"""

import json
import math
import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "bond_disc.step"
FACES_OUT = os.path.splitext(OUT)[0] + ".faces.json"
STAMP = "2026-12-07T00:00:00"

A = 10.0  # mm, radius
T = 2.5  # mm, thickness: S = A / (2 T) = 2

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
occ.addCylinder(0, 0, 0, 0, 0, T, A)
occ.synchronize()
vols = gmsh.model.getEntities(3)
if len(vols) != 1:
    sys.exit(f"bond_disc.py: want 1 volume, got {vols}")
faces = gmsh.model.getBoundary(vols, oriented=False)
if len(faces) != 3:
    sys.exit(f"bond_disc.py: want 3 faces (bottom, top, rim), got {len(faces)}")
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

pattern = "'Open CASCADE STEP translator 7.8 1'"
if text.count(pattern) != 2:
    sys.exit(f"bond_disc.py: want {pattern} twice (one PRODUCT) in Gmsh's STEP; the Gmsh version changed")
text = text.replace(pattern, "'elastomer'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("bond_disc.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)

# One point on each face, off every edge; the rim's at 1 rad, off the OCC seam (y = 0, x > 0).
names = {
    "elastomer:bottom": [3.0, 2.0, 0.0],
    "elastomer:top": [3.0, 2.0, T],
    "elastomer:rim": [round(A * math.cos(1.0), 6), round(A * math.sin(1.0), 6), T / 2],
}
with open(FACES_OUT, "w", newline="") as f:
    json.dump(names, f)
    f.write("\n")
