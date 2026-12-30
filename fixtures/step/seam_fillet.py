"""Source of seam_fillet.step (plan #1752, O3, case B, CR #1803): a solid of four faces whose cylinder face is the
fillet face #2953 of NIST FTC 7 ap242-e2, dimension for dimension (radius 0.06 mm, 4.5 mm long, the surface frame,
the vertices, the circles and the two degree 5 B-splines as the file gives them): a partial-turn
`CYLINDRICAL_SURFACE` face of 6 edges (two lines, two circles, two B-splines) with vertices AT `u = 0` mid-loop,
running from -22.5 to +22.5 degrees. The B-splines are longer than the vertices they join (v2 is not at the end of
the first) and put the face on the fitted path, where its loop, started at v2 as the file's is, runs off the start of
the knot range and `rumi_step::read` refuses it `LoopNotClosed`. The solid is the circular segment under the face:
its two flat caps and the plane of the chord are our own. The declared uncertainty is the file's 0.005 inch
(0.127 mm), which is what lets the edges, off their vertices by up to 0.023 mm, be read at all. The solid is
named `seam_fillet`. Regenerate: fixtures/README.md.

The text is written directly, as gap.py does, with FILE_NAME pinned, so a regenerated file is identical byte for
byte. No Gmsh is needed to run this script.
"""

import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "seam_fillet.step"

# vertices of the fillet face, as the file gives them: v1, v2, v6 at the far end (y = 0.5; u = +22.5, 0, -22.5
# degrees), v3, v4, v5 at the near end (y = -4.0410; u = +22.5, 0, -22.5)
P = {
    "v1": (4.6091255677, 0.5, 3.8839745962),
    "v2": (4.6320830807, 0.5, 3.8794080737),
    "v6": (4.6515455128, 0.5, 3.8664036796),
    "v3": (4.5762932309, -4.0410471444, 3.8047103235),
    "v4": (4.5992501399, -4.0411333913, 3.8001423429),
    "v5": (4.618713176, -4.0410471444, 3.7871394069),
}
ORIGIN = (4.608884713, 0.4677344832, 3.8234022598)  # the surface's placement
AXIS = (-0.0072288346, -0.9998215708, -0.0174519504)
REF = (0.3826151505, -0.018889855, 0.9237146854)
RADIUS = 0.06
# the file's two circles, both radius 0.06 mm about the near end's centre, each with its own frame (origin, axis, reference)
CENTRE = (4.5762932309, -4.04, 3.7447194618)
CIRCLE_AXIS = (0.0072288346, 0.9998215708, 0.0174519504)
CIRCLE_1_REF = (0.0, -0.0174524064, 0.9998476952)
CIRCLE_2_REF = REF
# the file's two B-spline edges: degree 5, longer than their vertices (v2 is not at the end of the first)
BS1 = [
    (4.6091255677, 0.5, 3.8839745962), (4.6166643866, 0.5, 3.8839745962), (4.6242030835, 0.5, 3.8827904404),
    (4.6314933333, 0.5, 3.8804217281), (4.6382883048, 0.5, 3.8769486047), (4.6443872589, 0.5, 3.8725174304),
]
BS1_KNOTS = ([6, 6], [0.0, 1.6583871758])
BS2 = [
    (4.6091255677, 0.5, 3.8839745962), (4.6166643866, 0.5, 3.8839745962), (4.6242030835, 0.5, 3.8827904404),
    (4.6314933333, 0.5, 3.8804217281), (4.6399864585, 0.5, 3.876080625), (4.6473922076, 0.5, 3.870242775),
    (4.648828769, 0.5, 3.8690158304), (4.6502132874, 0.5, 3.867735905), (4.6515455128, 0.5, 3.8664036796),
]
BS2_KNOTS = ([6, 3, 6], [0.0, 1.6583871758, 2.0728401896])

lines = []
n = [100]


def new(text):
    """Add an entity with the next id; returns its id."""
    n[0] += 1
    lines.append(f"#{n[0]} = {text};")
    return n[0]


def num(x):
    return repr(float(x))


def vec(d):
    return new(f"DIRECTION('',({num(d[0])},{num(d[1])},{num(d[2])}))")


def pt(p):
    return new(f"CARTESIAN_POINT('',({num(p[0])},{num(p[1])},{num(p[2])}))")


def frame(origin, axis, ref):
    return new(f"AXIS2_PLACEMENT_3D('',#{pt(origin)},#{vec(axis)},#{vec(ref)})")


pts = {k: pt(v) for k, v in P.items()}
verts = {k: new(f"VERTEX_POINT('',#{pts[k]})") for k in P}
SURFACE = new(f"CYLINDRICAL_SURFACE('',#{frame(ORIGIN, AXIS, REF)},{num(RADIUS)})")
edges = {}  # (start, end) -> EDGE_CURVE id


def edge(a, b, curve):
    edges[(a, b)] = new(f"EDGE_CURVE('',#{verts[a]},#{verts[b]},#{curve},.T.)")


def line(a, b):
    d = [q - p for p, q in zip(P[a], P[b])]
    length = sum(x * x for x in d) ** 0.5
    v = new(f"VECTOR('',#{vec([x / length for x in d])},1.)")
    edge(a, b, new(f"LINE('',#{pts[a]},#{v})"))


def bspline(a, b, controls, knots):
    cs = ",".join(f"#{pt(c)}" for c in controls)
    ms = ",".join(str(m) for m in knots[0])
    ks = ",".join(num(k) for k in knots[1])
    edge(a, b, new(f"B_SPLINE_CURVE_WITH_KNOTS('',5,({cs}),.UNSPECIFIED.,.F.,.U.,({ms}),({ks}),.UNSPECIFIED.)"))


# the fillet face's edges, as the file has them
line("v1", "v3")
edge("v3", "v4", new(f"CIRCLE('',#{frame(CENTRE, CIRCLE_AXIS, CIRCLE_1_REF)},{num(RADIUS)})"))
edge("v4", "v5", new(f"CIRCLE('',#{frame(CENTRE, CIRCLE_AXIS, CIRCLE_2_REF)},{num(RADIUS)})"))
line("v6", "v5")
bspline("v1", "v2", BS1, BS1_KNOTS)
bspline("v2", "v6", BS2, BS2_KNOTS)
# our own: the chords closing the segment under the face
for a, b in [("v3", "v5"), ("v6", "v1")]:
    line(a, b)


def loop(cycle):
    """EDGE_LOOP through the vertices in order; each edge is used in the direction the cycle walks it."""
    oriented = []
    for a, b in zip(cycle, cycle[1:] + cycle[:1]):
        if (a, b) in edges:
            oriented.append(new(f"ORIENTED_EDGE('',*,*,#{edges[(a, b)]},.T.)"))
        else:
            oriented.append(new(f"ORIENTED_EDGE('',*,*,#{edges[(b, a)]},.F.)"))
    return new("EDGE_LOOP('',(" + ",".join(f"#{o}" for o in oriented) + "))")


def face(cycle, surface):
    bound = new(f"FACE_OUTER_BOUND('',#{loop(cycle)},.T.)")
    return new(f"ADVANCED_FACE('',(#{bound}),#{surface},.T.)")


def plane(origin, normal, ref):
    return new(f"PLANE('',#{frame(origin, normal, ref)})")


def unit(d):
    length = sum(x * x for x in d) ** 0.5
    return tuple(x / length for x in d)


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def flat(cycle, outward):
    """A plane face through the cycle, its normal the cycle's (counterclockwise) normal, which must face `outward`."""
    a, b, c = (P[k] for k in cycle[:3])
    normal = unit(cross(sub(b, a), sub(c, b)))
    if sum(x * y for x, y in zip(normal, outward)) < 0:
        raise SystemExit(f"seam_fillet.py: cycle {cycle} faces inward")
    return face(cycle, plane(a, normal, unit(sub(b, a))))


# The cylinder face counterclockwise seen from outside, from v2 (u = 0) as the file's loop starts: the far B-splines
# with u rising, the line at +22.5 degrees, the near circles with u falling, the line at -22.5 degrees. Its first
# pcurve starts at +22.5 degrees and runs down through u = 0 to -22.5, off the knot range's start.
faces = [
    face(["v2", "v1", "v3", "v4", "v5", "v6"], SURFACE),
    flat(["v6", "v1", "v2"], (0.0, 1.0, 0.0)),  # the far cap, y = 0.5; v6-v1 is the chord
    flat(["v3", "v5", "v4"], (0.0, -1.0, 0.0)),  # the near cap
    flat(["v1", "v6", "v5", "v3"], (-0.7, 0.0, -0.7)),  # the chord plane, facing the axis' side of the arc
]
body = "\n".join(lines)
shell = ",".join(f"#{f}" for f in faces)

STEP = rf"""ISO-10303-21;
HEADER;
FILE_NAME('seam_fillet','2026-11-06T00:00:00',('Author'),('Org'),'rumi','rumi','Unknown');
FILE_DESCRIPTION(('seam_fillet'),'2;1');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));
ENDSEC;
DATA;
#1 = APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#2);
#2 = APPLICATION_CONTEXT('core data for automotive mechanical design processes');
#3 = SHAPE_DEFINITION_REPRESENTATION(#4,#10);
#4 = PRODUCT_DEFINITION_SHAPE('','',#5);
#5 = PRODUCT_DEFINITION('design','',#6,#9);
#6 = PRODUCT_DEFINITION_FORMATION('','',#7);
#7 = PRODUCT('seam_fillet','seam_fillet','',(#8));
#8 = PRODUCT_CONTEXT('',#2,'mechanical');
#9 = PRODUCT_DEFINITION_CONTEXT('part definition',#2,'design');
#10 = ADVANCED_BREP_SHAPE_REPRESENTATION('',(#15),#900);
#15 = MANIFOLD_SOLID_BREP('',#16);
#16 = CLOSED_SHELL('',({shell}));
{body}
#900 = ( GEOMETRIC_REPRESENTATION_CONTEXT(3) 
GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#904)) GLOBAL_UNIT_ASSIGNED_CONTEXT(
(#901,#902,#903)) REPRESENTATION_CONTEXT('Context #1',
  '3D Context with UNIT and UNCERTAINTY') );
#901 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );
#902 = ( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) );
#903 = ( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() );
#904 = UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.127),#901,'distance_accuracy_value','confusion accuracy');
ENDSEC;
END-ISO-10303-21;
"""

with open(OUT, "w", newline="") as f:
    f.write(STEP)
