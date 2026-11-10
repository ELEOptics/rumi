"""Source of closure_gap.step (plan #1752, O3, case C): a quarter cylinder (x, y >= 0; radius 5 mm, 10 mm tall) of five
faces whose cylinder face has the loop of NIST FTC 11 ap242-e2's refused face (4 edges): its two arcs are cubic
`B_SPLINE_CURVE_WITH_KNOTS` (the fitted path), lying up to 2.5e-3 mm outside the cylinder, which is above the
edge tolerance (1e-3 mm) and within the declared 5e-3 mm, and the bottom arc starts 2.79e-3 mm along the arc from
the vertex the vertical line ends at. The fitted loop therefore misses closing by 3.1e-3 mm (FTC 11's gap), and
`rumi_step::read` refuses it `LoopNotClosed` because `topology.rs` compares the gap with the edge tolerance, not
the ceiling. The solid is named `closure_gap`. Regenerate: fixtures/README.md.

The text is written directly, as gap.py does, with FILE_NAME pinned, so a regenerated file is identical byte for
byte. No Gmsh is needed to run this script.
"""

import math
import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "closure_gap.step"
R = 5.0  # radius, mm
H = 10.0  # height, mm
GAP = 2.79e-3  # how far the bottom arc starts from its vertex, along the arc, mm; the fit's closure gap comes out 3.1e-3 mm
LIFT = 4.5e-4  # the arc's inner control points are scaled by 1 + LIFT: the arcs lie up to 2.5e-3 mm outside the cylinder
P = {
    "A": (R, 0.0, 0.0),
    "B": (0.0, R, 0.0),
    "C": (0.0, R, H),
    "D": (R, 0.0, H),
    "O0": (0.0, 0.0, 0.0),
    "O1": (0.0, 0.0, H),
}


def arc(theta0, z):
    """Cubic Bezier (4 control points) from angle theta0 to a quarter turn on the radius R circle at height z, its
    inner control points pushed out by LIFT; the peak distance outside the circle is checked."""
    phi = math.pi / 2 - theta0
    k = 4.0 / 3.0 * math.tan(phi / 4.0)
    p0 = (R * math.cos(theta0), R * math.sin(theta0))
    c1 = ((1 + LIFT) * (p0[0] - k * R * math.sin(theta0)), (1 + LIFT) * (p0[1] + k * R * math.cos(theta0)))
    c2 = ((1 + LIFT) * k * R, (1 + LIFT) * R)
    ctl = [p0, c1, c2, (0.0, R)]
    peak = 0.0
    for i in range(201):
        t = i / 200
        w = [(1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t**3]
        x = sum(a * c[0] for a, c in zip(w, ctl))
        y = sum(a * c[1] for a, c in zip(w, ctl))
        peak = max(peak, math.hypot(x, y) - R)
    if not 2.0e-3 < peak < 3.0e-3:
        raise SystemExit(f"closure_gap.py: arc peak {peak} mm outside the cylinder, want 2.5e-3")
    return [(x, y, z) for x, y in ctl]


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
SURFACE = new(f"CYLINDRICAL_SURFACE('',#{frame((0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (1.0, 0.0, 0.0))},{num(R)})")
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
    edge(a, b, new(f"B_SPLINE_CURVE_WITH_KNOTS('',3,({cs}),.UNSPECIFIED.,.F.,.U.,({ms}),({ks}),.UNSPECIFIED.)"))


# The bottom arc runs from A' (GAP along the arc from A) to B; the top arc is built from D to C. B-spline edges end
# where their control points do, so A' leaves the vertical line (ending at the vertex A) GAP short of the arc (the
# fitted pcurves close 3.1e-3 mm apart, measured).
BOTTOM = arc(GAP / R, 0.0)
TOP = arc(0.0, H)
KNOTS = ([4, 4], [0.0, 1.0])

line("A", "D")
line("B", "C")
line("A", "O0")
line("B", "O0")
line("D", "O1")
line("C", "O1")
line("O0", "O1")
bspline("A", "B", BOTTOM, KNOTS)
bspline("D", "C", TOP, KNOTS)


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
        raise SystemExit(f"closure_gap.py: cycle {cycle} faces inward")
    return face(cycle, plane(a, normal, unit(sub(b, a))))


# The cylinder face counterclockwise seen from outside, starting at A as the loop closes there: the bottom arc, the line
# up at x = 0, the top arc back, the line down at y = 0.
faces = [
    face(["A", "B", "C", "D"], SURFACE),
    flat(["O0", "B", "A"], (0.0, 0.0, -1.0)),  # the bottom
    flat(["O1", "D", "C"], (0.0, 0.0, 1.0)),  # the top
    flat(["A", "D", "O1", "O0"], (0.0, -1.0, 0.0)),  # the wall y = 0
    flat(["B", "O0", "O1", "C"], (-1.0, 0.0, 0.0)),  # the wall x = 0
]
body = "\n".join(lines)
shell = ",".join(f"#{f}" for f in faces)

STEP = rf"""ISO-10303-21;
HEADER;
FILE_NAME('closure_gap','2026-11-06T00:00:00',('Author'),('Org'),'rumi','rumi','Unknown');
FILE_DESCRIPTION(('closure_gap'),'2;1');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));
ENDSEC;
DATA;
#1 = APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#2);
#2 = APPLICATION_CONTEXT('core data for automotive mechanical design processes');
#3 = SHAPE_DEFINITION_REPRESENTATION(#4,#10);
#4 = PRODUCT_DEFINITION_SHAPE('','',#5);
#5 = PRODUCT_DEFINITION('design','',#6,#9);
#6 = PRODUCT_DEFINITION_FORMATION('','',#7);
#7 = PRODUCT('closure_gap','closure_gap','',(#8));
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
#904 = UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.005),#901,'distance_accuracy_value','confusion accuracy');
ENDSEC;
END-ISO-10303-21;
"""

with open(OUT, "w", newline="") as f:
    f.write(STEP)
