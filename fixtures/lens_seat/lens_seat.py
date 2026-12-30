"""Source of lens_seat.step (the user's choice of 2026-12-09: a smaller default for `rumi-mesh-inhouse`'s
lens-on-barrel Tet10 test): lens 1 of `fixtures/step/triplet.py` on the lower section of its barrel, from the
barrel's bottom to `CEIL1`, the shoulder above lens 1's bore. Every value is `triplet.py`'s, so lens 1, its seat
annulus and the barrel's hole, bore and outer cylinder there are the triplet's own, and the two circles where the
solids meet are the same. Two `PRODUCT`s, `barrel` and `lens1`. Regenerate: fixtures/README.md.

As triplet.py: Gmsh writes no entity names to STEP (spike #62), so each PRODUCT's name is rewritten after
`gmsh.write`, and the FILE_NAME timestamp is pinned so the file regenerates byte for byte.
"""

import math
import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "lens_seat.step"
STAMP = "2026-12-09T00:00:00"

# triplet.py's values.
CLEARANCE = 0.5
OUTER = 14.5
Z0 = -1.914
RIM, ZB, ZT, RB, AB, RT = 12.43, -0.091, 4.279, 60.0, 11.0, 40.0
CEIL1 = 6.0


def sag(radius, aperture):
    return radius - math.sqrt(radius**2 - aperture**2)


gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ


def revolve(points, arcs):
    """triplet.py's revolve: a closed (r, z) profile, straight sides except arcs about (0, arcs[i])."""
    pts = [occ.addPoint(r, 0, z) for r, z in points]
    lines = []
    for i, p in enumerate(pts):
        q = pts[(i + 1) % len(pts)]
        if i in arcs:
            c = occ.addPoint(0, 0, arcs[i])
            lines.append(occ.addCircleArc(p, c, q))
        else:
            lines.append(occ.addLine(p, q))
    surf = occ.addPlaneSurface([occ.addCurveLoop(lines)])
    out = occ.revolve([(2, surf)], 0, 0, 0, 0, 0, 1, 2 * math.pi)
    (vol,) = [t for d, t in out if d == 3]
    return vol


seat = ZB + sag(RB, AB)
hole = (AB + RIM) / 2
bore = RIM + CLEARANCE
revolve([(hole, Z0), (OUTER, Z0), (OUTER, CEIL1), (bore, CEIL1), (bore, seat), (hole, seat)], {})
edge = ZT - sag(RT, RIM)
revolve([(0, ZB), (AB, seat), (RIM, seat), (RIM, edge), (0, ZT)], {0: ZB + RB, 3: ZT - RT})
occ.synchronize()

owned = set(gmsh.model.getBoundary(gmsh.model.getEntities(3), combined=False, oriented=False, recursive=True))
owned |= set(gmsh.model.getEntities(3))
for dim in (2, 1, 0):
    occ.remove([e for e in gmsh.model.getEntities(dim) if e not in owned])
occ.synchronize()

vols = [t for _, t in gmsh.model.getEntities(3)]
if vols != sorted(vols) or len(vols) != 2:
    sys.exit(f"lens_seat.py: expected 2 volumes in creation order, got {vols}")
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

translator = "Open CASCADE STEP translator 7.8"
for old, new in [("1.1", "barrel"), ("1.2", "lens1"), ("1", "lens_seat")]:
    pattern = f"'{translator} {old}'"
    if pattern not in text:
        sys.exit(f"lens_seat.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
    text = text.replace(pattern, f"'{new}'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("lens_seat.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
