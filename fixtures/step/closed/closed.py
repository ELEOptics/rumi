"""Source of closed/loft.step, pipe.step, dome.step, loft_hole.step (#3560) and ellipsoid_hole.step (#3601): solids
whose curved side is one B-spline face that closes on itself, with a seam edge OpenCASCADE writes into the file.
`loft` runs through circles of radius 10 mm at the origin and 6 mm at (4, 0, 10). `pipe` is a disk of radius 2 mm at
the origin swept along the quadratic Bezier (0, 0, 0), (0, 0, 10), (0, 10, 20). `dome` is a half ball of radius 10 mm
scaled by 0.7 in y and 0.5 in z. `loft_hole` is `loft` less a cylinder of radius 1 mm from (0, 0, 5) along +x, across
the seam. `ellipsoid_hole` is a ball of radius 10 mm scaled as the dome is, less a cylinder of radius 1 mm from the
origin along +x, across the seam; its read is refused.
Regenerate: fixtures/README.md. The optional argument is the output directory (default: the current one).
`loft_hole`'s volume, which has no closed form, is printed as OpenCASCADE gives it.

Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so each solid is named by
rewriting its lone PRODUCT's id and name fields after `gmsh.write`. Gmsh numbers its default product name per
process, so any number matches. The FILE_NAME timestamp is pinned so each file regenerates byte for byte.
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "."
STAMP = "2026-12-28T00:00:00"


def loft(occ):
    wires = [occ.addWire([occ.addCircle(x, 0, z, r)]) for x, z, r in ((0, 0, 10), (4, 10, 6))]
    occ.addThruSections(wires)


def pipe(occ):
    disk = occ.addDisk(0, 0, 0, 2, 2)
    points = [occ.addPoint(0, y, z) for y, z in ((0, 0), (0, 10), (10, 20))]
    occ.addPipe([(2, disk)], occ.addWire([occ.addBezier(points)]))


def dome(occ):
    ball = occ.addSphere(0, 0, 0, 10, -1, 0)
    occ.dilate([(3, ball)], 0, 0, 0, 1, 0.7, 0.5)


def loft_hole(occ):
    loft(occ)
    occ.synchronize()
    hole = occ.addCylinder(0, 0, 5, 20, 0, 0, 1)
    occ.cut(occ.getEntities(3)[:1], [(3, hole)])


def ellipsoid_hole(occ):
    ball = occ.addSphere(0, 0, 0, 10)
    occ.dilate([(3, ball)], 0, 0, 0, 1, 0.7, 0.5)
    hole = occ.addCylinder(0, 0, 0, 20, 0, 0, 1)
    occ.cut([(3, ball)], [(3, hole)])


def write(name, make):
    gmsh.initialize()
    gmsh.option.setNumber("General.Terminal", 0)
    make(gmsh.model.occ)
    gmsh.model.occ.synchronize()
    # The sweep's profile and spine are left beside the solid: only the solid is written.
    solids = gmsh.model.getEntities(3)
    if len(solids) != 1:
        sys.exit(f"closed.py: {name} has {len(solids)} solids")
    gmsh.model.occ.remove([e for d in (2, 1, 0) for e in gmsh.model.getEntities(d)], recursive=False)
    gmsh.model.occ.synchronize()
    if name == "loft_hole":
        print(f"{name}: volume {gmsh.model.occ.getMass(*solids[0]):.4f} mm^3")
    with tempfile.TemporaryDirectory() as tmp:
        raw = os.path.join(tmp, "raw.step")
        gmsh.write(raw)
        text = open(raw).read()
    gmsh.finalize()

    if len(re.findall(r"=\s*PRODUCT\(", text)) != 1:
        sys.exit(f"closed.py: {name} has no single PRODUCT")
    text, n = re.subn(r"'Open CASCADE STEP translator 7\.8 \d+'", f"'{name}'", text)
    if n == 0:
        sys.exit("closed.py: no translator 7.8 product name in Gmsh's STEP; the Gmsh version changed")
    text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
    if n != 1:
        sys.exit("closed.py: no single FILE_NAME line to pin")
    with open(os.path.join(OUT, f"{name}.step"), "w", newline="") as f:
        f.write(text)


for make in (loft, pipe, dome, loft_hole, ellipsoid_hole):
    write(make.__name__, make)
