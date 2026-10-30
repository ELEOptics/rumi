"""Source of rational.step (plan #1366, O3): a 10 x 10 x 10 mm box (z = 0..10) topped by a rational biquadratic patch
over the 10 mm square, the net's points at (5, 0) and (5, 5) lifted to z = 13, weights [1,2,1, 1,2,1, 1,1,1] (rows in
y). The solid is named `rational`; its top face is a `RATIONAL_B_SPLINE_SURFACE` and its rim edges include a
`RATIONAL_B_SPLINE_CURVE`. Regenerate: fixtures/README.md.

The patch is built with `addBSplineSurface`, whose net points are removed, then a box taller than the patch is
fragmented by it and the upper volume is removed (agent_docs/knowledge/11-quirks.md: the surface alone writes an
OPEN_SHELL, and net points left in write a second product).

As sphere.py: Gmsh writes no entity names to STEP (spike #62), so the lone PRODUCT's name is rewritten after
`gmsh.write`, and the FILE_NAME timestamp is pinned so the file regenerates byte for byte.
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "rational.step"
STAMP = "2026-10-30T00:00:00"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
points = []
for j in range(3):
    for i in range(3):
        z = 13.0 if (i == 1 and j in (0, 1)) else 10.0
        points.append(occ.addPoint(5.0 * i, 5.0 * j, z))
weights = [1, 2, 1, 1, 2, 1, 1, 1, 1]
patch = occ.addBSplineSurface(
    points, 3, degreeU=2, degreeV=2, weights=weights, knotsU=[0, 1], knotsV=[0, 1], multiplicitiesU=[3, 3], multiplicitiesV=[3, 3]
)
occ.synchronize()
occ.remove([(0, p) for p in points])
box = occ.addBox(0, 0, 0, 10, 10, 15)
out, _ = occ.fragment([(3, box)], [(2, patch)])
occ.synchronize()
upper = [e for e in gmsh.model.getEntities(3) if gmsh.model.occ.getCenterOfMass(*e)[2] > 11]
if len(upper) != 1:
    sys.exit(f"rational.py: want 1 volume above the patch, found {len(upper)}")
occ.remove(upper, recursive=True)
occ.synchronize()
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

pattern = "'Open CASCADE STEP translator 7.8 1'"
if pattern not in text:
    sys.exit(f"rational.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
text = text.replace(pattern, "'rational'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("rational.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
