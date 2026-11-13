"""Source of pole_row.step (plan #1914, O2, case F): a square pyramid (base 10 x 10 mm at z = 0, apex (0, 0, 10) mm,
333.3 mm³), modelled on NIST CTC 2 ap242-e2 face #2891. Each of the four sides is a degree 1 x 2
`B_SPLINE_SURFACE_WITH_KNOTS` whose middle control column is collinear (the surface is flat, but `fit_from` classes
only a degree 1 x 1 surface as a plane), and whose `u = 0` row is collapsed onto the apex: all three control points
there are the apex. One apex edge is a cubic `B_SPLINE_CURVE_WITH_KNOTS` (a straight line, its control points a third
apart), so that a pcurve is fitted by the 8-sample loop, not the two-sample branch. The base is a plane. The solid is
named `pole_row`. Regenerate: fixtures/README.md.

The sides carry a RATIONAL_B_SPLINE_SURFACE part with unit weights: OCCT 7.8 drops a surface of this form without it.
OCCT writes a pyramid's sides as planes, so the text is written directly, as band.py does, with FILE_NAME pinned:
a regenerated file is identical byte for byte. No Gmsh is needed to run this script.
"""

import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "pole_row.step"
A = 5.0  # half the base side, mm
H = 10.0  # height, mm
CORNERS = [(-A, -A, 0.0), (A, -A, 0.0), (A, A, 0.0), (-A, A, 0.0)]
APEX = (0.0, 0.0, H)

lines = []


def add(n, text):
    lines.append(f"#{n} = {text};")


def pt(n, p):
    add(n, f"CARTESIAN_POINT('',({p[0]!r},{p[1]!r},{p[2]!r}))")


def mid(p, q, t=0.5):
    return tuple(a + (b - a) * t for a, b in zip(p, q))


def vec(n, d):
    add(n, f"DIRECTION('',({d[0]!r},{d[1]!r},{d[2]!r}))")


# Points #20.. corners, #24 apex; vertices #30..; lines' points and directions; edges #50 (base) and #60 (apex).
for i, c in enumerate(CORNERS):
    pt(20 + i, c)
    add(30 + i, f"VERTEX_POINT('',#{20 + i})")
pt(24, APEX)
add(34, "VERTEX_POINT('',#24)")

# Base edges Bi: Ci -> C(i+1), straight lines; #40 + i the line, #50 + i the edge.
for i in range(4):
    p, q = CORNERS[i], CORNERS[(i + 1) % 4]
    vec(70 + i, tuple((b - a) / 2 / A for a, b in zip(p, q)))
    add(80 + i, f"VECTOR('',#{70 + i},1.)")
    add(40 + i, f"LINE('',#{20 + i},#{80 + i})")
    add(50 + i, f"EDGE_CURVE('',#{30 + i},#{30 + (i + 1) % 4},#{40 + i},.T.)")

# Apex edges Ei: Ci -> apex. E0 is a cubic B-spline; the others are lines. #60 + i the edge.
third = [mid(CORNERS[0], APEX, t) for t in (0.0, 1 / 3, 2 / 3, 1.0)]
for k, p in enumerate(third):
    pt(90 + k, p)
add(100, "B_SPLINE_CURVE_WITH_KNOTS('',3,(#90,#91,#92,#93),.UNSPECIFIED.,.F.,.F.,(4,4),(0.,1.),.UNSPECIFIED.)")
add(60, "EDGE_CURVE('',#30,#34,#100,.T.)")
for i in range(1, 4):
    p = CORNERS[i]
    d = tuple((b - a) for a, b in zip(p, APEX))
    n = sum(x * x for x in d) ** 0.5
    vec(110 + i, tuple(x / n for x in d))
    add(120 + i, f"VECTOR('',#{110 + i},{n!r})")
    add(130 + i, f"LINE('',#{20 + i},#{120 + i})")
    add(60 + i, f"EDGE_CURVE('',#{30 + i},#34,#{130 + i},.T.)")

# Side i: ring Ci -> C(i+1) -> apex, outward normal. Net [u][v]: u = 0 the apex x 3, u = 1 the base edge with its
# midpoint in the middle. Control points #200 + 10 i + 0..5, surface #200 + 10 i + 6.
side_ids = []
for i in range(4):
    p, q = CORNERS[i], CORNERS[(i + 1) % 4]
    base = 200 + 10 * i
    for k, c in enumerate([APEX, APEX, APEX, p, mid(p, q), q]):
        pt(base + k, c)
    add(
        base + 6,
        f"( BOUNDED_SURFACE() B_SPLINE_SURFACE(1,2,((#{base},#{base + 1},#{base + 2}),(#{base + 3},#{base + 4},#{base + 5})),"
        ".UNSPECIFIED.,.F.,.F.,.F.) B_SPLINE_SURFACE_WITH_KNOTS((2,2),(3,3),(0.,1.),(0.,1.),.UNSPECIFIED.) "
        "GEOMETRIC_REPRESENTATION_ITEM() RATIONAL_B_SPLINE_SURFACE(((1.,1.,1.),(1.,1.,1.))) REPRESENTATION_ITEM('') SURFACE() )",
    )
    nxt = (i + 1) % 4
    add(base + 7, f"ORIENTED_EDGE('',*,*,#{50 + i},.T.)")
    add(base + 8, f"ORIENTED_EDGE('',*,*,#{60 + nxt},.T.)")
    add(base + 9, f"ORIENTED_EDGE('',*,*,#{60 + i},.F.)")
    add(300 + 10 * i, f"EDGE_LOOP('',(#{base + 7},#{base + 8},#{base + 9}))")
    add(301 + 10 * i, f"FACE_OUTER_BOUND('',#{300 + 10 * i},.T.)")
    add(302 + 10 * i, f"ADVANCED_FACE('',(#{301 + 10 * i}),#{base + 6},.T.)")
    side_ids.append(302 + 10 * i)

# Base: outward normal -z, so its loop runs C0 -> C3 -> C2 -> C1.
for k, i in enumerate((3, 2, 1, 0)):
    add(400 + k, f"ORIENTED_EDGE('',*,*,#{50 + i},.F.)")
add(405, "EDGE_LOOP('',(#400,#401,#402,#403))")
add(406, "FACE_OUTER_BOUND('',#405,.T.)")
vec(407, (0.0, 0.0, -1.0))
vec(408, (1.0, 0.0, 0.0))
add(409, "AXIS2_PLACEMENT_3D('',#20,#407,#408)")
add(410, "PLANE('',#409)")
add(411, "ADVANCED_FACE('',(#406),#410,.T.)")
shell = ",".join(f"#{n}" for n in side_ids + [411])
body = "\n".join(lines)

STEP = rf"""ISO-10303-21;
HEADER;
FILE_NAME('pole_row','2026-11-10T00:00:00',('Author'),('Org'),'rumi','rumi','Unknown');
FILE_DESCRIPTION(('pole_row'),'2;1');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));
ENDSEC;
DATA;
#1 = APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#2);
#2 = APPLICATION_CONTEXT('core data for automotive mechanical design processes');
#3 = SHAPE_DEFINITION_REPRESENTATION(#4,#10);
#4 = PRODUCT_DEFINITION_SHAPE('','',#5);
#5 = PRODUCT_DEFINITION('design','',#6,#9);
#6 = PRODUCT_DEFINITION_FORMATION('','',#7);
#7 = PRODUCT('pole_row','pole_row','',(#8));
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
#904 = UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#901,'distance_accuracy_value','confusion accuracy');
ENDSEC;
END-ISO-10303-21;
"""

with open(OUT, "w", newline="") as f:
    f.write(STEP)
