"""Source of triplet.step and triplet.faces.json (plan #422, ADR-0022): a barrel and three lenses
(`barrel`, `lens1`, `lens2`, `lens3`), each lens seated on a planar shoulder of the barrel. Regenerate:
fixtures/README.md.

Each lens has the rim radius and z range of its Cooke bbox (agent_docs/knowledge/12-cad-healing.md, Defect
table). Both optical faces are convex spheres. The seat-side (-z) face has aperture a < rim and is ringed by
a planar annular flat from a to the rim, at z = apex + sag; the other face runs to the rim. The barrel has a
stepped bore: per lens a bore of the rim radius plus CLEARANCE (well above PROBE), and a shoulder whose
plane is the lens flat's, with inner radius between a and the rim. `fragment` (in mesh_step) bonds each
lens to the barrel on the overlap annulus only.

OPTICAL below is the one source for the radii R and apertures a that
crates/rumi-mesh-gmsh/tests/triplet.rs holds as constants. Face points are computed, at (0, a/2, z), off the
OCC seam (y = 0, x > 0).

Gmsh writes no entity names to STEP (spike #62), so the solids are named by rewriting each PRODUCT's name
after `gmsh.write`, and the FILE_NAME timestamp is pinned: a regenerated file is identical byte for byte.
"""

import json
import math
import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "triplet.step"
FACES_OUT = os.path.splitext(OUT)[0] + ".faces.json"
STAMP = "2026-10-11T00:00:00"

CLEARANCE = 0.5  # mm, radial, between a lens rim and the bore
OUTER = 14.5  # mm, barrel outer radius
BARREL_Z = (-1.914, 19.5)  # mm
# (rim, z_bottom_apex, z_top_apex, R_bottom, a_bottom, R_top) per lens, mm; a_top = rim.
LENSES = [
    (12.43, -0.091, 4.279, 60.0, 11.0, 40.0),
    (6.526, 8.202, 11.507, 25.0, 5.5, 25.0),
    (9.81, 14.789, 18.037, 50.0, 8.5, 50.0),
]
# Ceilings between lens spaces: where the bore narrows to the next shoulder hole, and the top of lens 2's bore.
CEIL1 = 6.0
CEIL2 = 12.5


def sag(radius, aperture):
    return radius - math.sqrt(radius**2 - aperture**2)


gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ


def revolve(points, arcs):
    """Closed (r, z) polygon in the y = 0 plane; `arcs` maps a segment start index to its arc centre."""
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


# Barrel profile: shoulder planes are the lens flats'.
seats, holes, bores = [], [], []
for rim, zb, zt, rb, ab, rt in LENSES:
    seats.append(zb + sag(rb, ab))
    holes.append((ab + rim) / 2)
    bores.append(rim + CLEARANCE)
z0, z1 = BARREL_Z
barrel = revolve(
    [
        (holes[0], z0),
        (OUTER, z0),
        (OUTER, z1),
        (bores[2], z1),
        (bores[2], seats[2]),
        (holes[2], seats[2]),
        (holes[2], CEIL2),
        (bores[1], CEIL2),
        (bores[1], seats[1]),
        (holes[1], seats[1]),
        (holes[1], CEIL1),
        (bores[0], CEIL1),
        (bores[0], seats[0]),
        (holes[0], seats[0]),
    ],
    {},
)

lens_vols = []
optical = []  # (R, a, z of the face point)
for (rim, zb, zt, rb, ab, rt), seat in zip(LENSES, seats):
    edge = zt - sag(rt, rim)
    lens_vols.append(
        revolve(
            [(0, zb), (ab, seat), (rim, seat), (rim, edge), (0, zt)],
            {0: zb + rb, 3: zt - rt},
        )
    )
    optical.append((rb, ab, zb + rb - math.sqrt(rb**2 - (ab / 2) ** 2)))
    optical.append((rt, rim, zt - rt + math.sqrt(rt**2 - (rim / 2) ** 2)))
occ.synchronize()

# The profile curves, points and surfaces stay in the model beside the solids and would be exported as
# products: remove everything that is not part of a volume.
owned = set(gmsh.model.getBoundary(gmsh.model.getEntities(3), combined=False, oriented=False, recursive=True))
owned |= set(gmsh.model.getEntities(3))
for dim in (2, 1, 0):
    occ.remove([e for e in gmsh.model.getEntities(dim) if e not in owned])
occ.synchronize()

vols = [t for _, t in gmsh.model.getEntities(3)]
if vols != sorted(vols) or len(vols) != 4:
    sys.exit(f"triplet.py: expected 4 volumes in creation order, got {vols}")
names = ["barrel", "lens1", "lens2", "lens3"]
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

translator = "Open CASCADE STEP translator 7.8"
for old, new in [(f"1.{i + 1}", n) for i, n in enumerate(names)] + [("1", "triplet")]:
    pattern = f"'{translator} {old}'"
    if pattern not in text:
        sys.exit(f"triplet.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
    text = text.replace(pattern, f"'{new}'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("triplet.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)

faces = {f"opt:{i + 1}": [0, a / 2, round(z, 6)] for i, (_, a, z) in enumerate(optical)}
with open(FACES_OUT, "w", newline="") as f:
    json.dump(faces, f)
    f.write("\n")
