"""Sources of the review fixtures for PR #2298 (crates/rumi-step/tests/review_2298.rs). Not part of the corpus:
this folder is below fixtures/step, which the corpus tests list without recursing.

Run from this folder with the Gmsh venv's python (tools/oracle-gmsh/README.md): `python make.py`.

- wedge.step: a sphere of radius 5 mm with a 90 degree wedge removed (`addSphere` with a 3 pi / 2 sweep). Its
  spherical face is a lune of 270 degrees bounded by two meridians that meet at both poles.
- groove_above.step, groove_below.step: a cylinder of radius 10 mm with a ring groove of circular section (a torus of
  major radius 10.5 mm and minor radius 1 mm removed), so the groove is a torus face that straddles the tube angle
  pi, and a radial blind hole of radius 0.25 mm drilled into the groove 0.5 mm above or below its bottom at the
  angle 1 rad (off the seam), so the hole is an inner loop of the torus face wholly on one side of tube angle pi.
- oblique.step: a cylinder of radius 10 mm about z, cut by the plane through (0, 0, 20) whose normal is
  (cos 0.3, sin 0.3, 1) / sqrt(2): the cylinder face's upper rim is an ellipse whose height runs from 10 to 30 mm,
  its top at the angle 0.3 rad + pi, off the seam.
"""

import math
import re

import gmsh

STAMP = "2026-12-01T00:00:00"


def write(name):
    gmsh.model.occ.synchronize()
    volumes = gmsh.model.getEntities(3)
    if len(volumes) != 1:
        raise SystemExit(f"{name}: want 1 volume, found {len(volumes)}")
    raw = f"{name}.raw.step"
    gmsh.write(raw)
    text = open(raw).read()
    import os

    os.remove(raw)
    text = text.replace("'Open CASCADE STEP translator 7.8 1'", f"'{name}'")
    text = re.sub(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{name}.step','{STAMP}'", text)
    with open(f"{name}.step", "w", newline="") as f:
        f.write(text)
    gmsh.model.remove()


gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ

occ.addSphere(0, 0, 0, 5, 1, -math.pi / 2, math.pi / 2, 3 * math.pi / 2)
write("wedge")

for name, z in [("groove_above", 0.5), ("groove_below", -0.5)]:
    body = occ.addCylinder(0, 0, -5, 0, 0, 10, 10)
    ring = occ.addTorus(0, 0, 0, 10.5, 1)
    cut, _ = occ.cut([(3, body)], [(3, ring)])
    # A radial drill along +x from inside the wall out past the groove.
    drill = occ.addCylinder(8.5, 0, z, 3, 0, 0, 0.25)
    # Turned 1 rad about z, off the torus's seam at angle 0, so the hole is a loop of its own.
    occ.rotate([(3, drill)], 0, 0, 0, 0, 0, 1, 1.0)
    occ.cut(cut, [(3, drill)])
    write(name)

body = occ.addCylinder(0, 0, 0, 0, 0, 40, 10)
a = 0.3
n = (math.cos(a), math.sin(a), 1.0)
# A big box above the plane n . (p - (0, 0, 20)) = 0: built axis-aligned above z = 0, tilted, then moved.
box = occ.addBox(-100, -100, 0, 200, 200, 100)
tilt = math.pi / 4
# Rotate about the horizontal axis perpendicular to the normal's azimuth, so +z goes to n / |n|.
occ.rotate([(3, box)], 0, 0, 0, -math.sin(a), math.cos(a), 0, tilt)
occ.translate([(3, box)], 0, 0, 20)
occ.cut([(3, body)], [(3, box)])
write("oblique")

gmsh.finalize()
