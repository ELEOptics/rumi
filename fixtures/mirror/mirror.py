"""Source of mirror.step and mirror.faces.json (roadmap row `mirror-under-load`, R12): a flat solid mirror,
a disc of radius A and thickness H, the solid named `mirror`. Regenerate: fixtures/mirror/README.md.

The optical face is the plane z = 0 (outward normal -Z), tagged `opt:0`; the back is the plane z = H. The rim
is four quarter cylinders, `mirror:rim0` to `mirror:rim3` (rim k spans 90 k to 90 (k + 1) degrees from +X), so
the mesh has nodes at the rim's eight vertices (+-A, 0, z) and (0, +-A, z), z = 0 and H: the points a
kinematic mount holds. Three pads, `mirror:pad0` to `mirror:pad2`, are discs of radius PAD_R cut into the
back face, centred at radius PAD_AT and 90, 210 and 330 degrees from +X; the rest of the back is
`mirror:back`.

As fixtures/step/boss.py: Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md),
so the lone PRODUCT's name is rewritten after `gmsh.write`, and the FILE_NAME timestamp is pinned so the file
regenerates byte for byte.
"""

import json
import math
import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "mirror.step"
FACES_OUT = os.path.splitext(OUT)[0] + ".faces.json"
STAMP = "2026-12-07T00:00:00"

A = 100.0  # mm, radius: diameter 200 mm
H = 10.0  # mm, thickness: diameter-to-thickness ratio 20
PAD_AT = 64.5  # mm, radius of the three pads' centres
PAD_R = 3.0  # mm, pad radius
PAD_DEG = (90.0, 210.0, 330.0)

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ

centre = occ.addPoint(0, 0, 0)
corners = [occ.addPoint(A * math.cos(k * math.pi / 2), A * math.sin(k * math.pi / 2), 0) for k in range(4)]
arcs = [occ.addCircleArc(corners[k], centre, corners[(k + 1) % 4]) for k in range(4)]
front = occ.addPlaneSurface([occ.addCurveLoop(arcs)])
out = occ.extrude([(2, front)], 0, 0, H)
(volume,) = [t for d, t in out if d == 3]
pads = []
for deg in PAD_DEG:
    t = math.radians(deg)
    pads.append((PAD_AT * math.cos(t), PAD_AT * math.sin(t)))
discs = [(2, occ.addDisk(x, y, H, PAD_R, PAD_R)) for x, y in pads]
occ.fragment([(3, volume)], discs)
occ.remove([(0, centre)])
occ.synchronize()
vols = gmsh.model.getEntities(3)
if len(vols) != 1:
    sys.exit(f"mirror.py: want 1 volume, got {vols}")
faces = gmsh.model.getBoundary(vols, oriented=False)
if len(faces) != 9:
    sys.exit(f"mirror.py: want 9 faces (front, back, 3 pads, 4 rim quarters), got {len(faces)}")
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

pattern = "'Open CASCADE STEP translator 7.8 1'"
if text.count(pattern) != 2:
    sys.exit(f"mirror.py: want {pattern} twice (one PRODUCT) in Gmsh's STEP; the Gmsh version changed")
text = text.replace(pattern, "'mirror'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("mirror.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)

# One point on each face, off every edge: (30, 20) is inside the disc and outside every pad.
names = {"opt:0": [30.0, 20.0, 0.0], "mirror:back": [30.0, 20.0, H]}
for k, (x, y) in enumerate(pads):
    names[f"mirror:pad{k}"] = [round(x, 6), round(y, 6), H]
for k in range(4):
    t = math.radians(45 + 90 * k)
    names[f"mirror:rim{k}"] = [round(A * math.cos(t), 6), round(A * math.sin(t), 6), H / 2]
with open(FACES_OUT, "w", newline="") as f:
    json.dump(names, f)
    f.write("\n")
