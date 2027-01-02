"""Source of disc.step and disc.faces.json (roadmap row `loads-by-face`, R13's disc in diametral compression):
a disc of diameter D and thickness T with two small flats, the solid named `disc`. Regenerate:
fixtures/disc/README.md.

The disc lies in the xy plane, its axis along z through the origin: `disc:front` is the plane z = 0 and
`disc:back` the plane z = T. The flats are the planes y = +-YF, each W wide, `disc:top` and `disc:bottom`: the
load goes in on one and the other is held, along the diameter x = 0. The rim is four arcs, `disc:rim0` to
`disc:rim3`, clockwise from the top flat seen from +z (rim0 from the top flat to (R, 0), rim1 on to the bottom
flat, rim2 from the bottom flat to (-R, 0), rim3 back to the top flat), so the mesh has nodes at the vertices
(+-R, 0, z), z = 0 and T: the points that hold x and z without carrying load.

As fixtures/mirror/mirror.py: Gmsh writes no entity names to STEP (spike #62,
agent_docs/knowledge/11-quirks.md), so the lone PRODUCT's name is rewritten after `gmsh.write`, and the
FILE_NAME timestamp is pinned so the file regenerates byte for byte.
"""

import json
import math
import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "disc.step"
FACES_OUT = os.path.splitext(OUT)[0] + ".faces.json"
STAMP = "2026-12-07T00:00:00"

D = 100.0  # mm, diameter
T = 10.0  # mm, thickness
W = 6.0  # mm, width of each flat: W / D = 0.06
R = D / 2
YF = math.sqrt(R * R - (W / 2) ** 2)  # mm, the flats' distance from the axis: 49.909919...

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ

centre = occ.addPoint(0, 0, 0)
top_right = occ.addPoint(W / 2, YF, 0)
right = occ.addPoint(R, 0, 0)
bottom_right = occ.addPoint(W / 2, -YF, 0)
bottom_left = occ.addPoint(-W / 2, -YF, 0)
left = occ.addPoint(-R, 0, 0)
top_left = occ.addPoint(-W / 2, YF, 0)
outline = [
    occ.addCircleArc(top_right, centre, right),
    occ.addCircleArc(right, centre, bottom_right),
    occ.addLine(bottom_right, bottom_left),
    occ.addCircleArc(bottom_left, centre, left),
    occ.addCircleArc(left, centre, top_left),
    occ.addLine(top_left, top_right),
]
front = occ.addPlaneSurface([occ.addCurveLoop(outline)])
out = occ.extrude([(2, front)], 0, 0, T)
occ.remove([(0, centre)])
occ.synchronize()
vols = gmsh.model.getEntities(3)
if len(vols) != 1:
    sys.exit(f"disc.py: want 1 volume, got {vols}")
faces = gmsh.model.getBoundary(vols, oriented=False)
if len(faces) != 8:
    sys.exit(f"disc.py: want 8 faces (front, back, 2 flats, 4 rim arcs), got {len(faces)}")
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

pattern = "'Open CASCADE STEP translator 7.8 1'"
if text.count(pattern) != 2:
    sys.exit(f"disc.py: want {pattern} twice (one PRODUCT) in Gmsh's STEP; the Gmsh version changed")
text = text.replace(pattern, "'disc'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("disc.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)

# One point on each face, off every edge: (20, 10) is inside the outline; a rim arc's point is at its middle
# angle; a flat's is its centre.
names = {
    "disc:front": [20.0, 10.0, 0.0],
    "disc:back": [20.0, 10.0, T],
    "disc:top": [0.0, round(YF, 6), T / 2],
    "disc:bottom": [0.0, round(-YF, 6), T / 2],
}
flat = math.atan2(YF, W / 2)  # the angle of the top flat's right end from +x
for k, mid in enumerate((flat / 2, -flat / 2, math.pi + flat / 2, math.pi - flat / 2)):
    names[f"disc:rim{k}"] = [round(R * math.cos(mid), 6), round(R * math.sin(mid), 6), T / 2]
with open(FACES_OUT, "w", newline="") as f:
    json.dump(names, f)
    f.write("\n")
