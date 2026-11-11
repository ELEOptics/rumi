"""Source of band_skew.step (plan #1914, O3, case G, CR #1941), a copy of band.py (plan #1752, O3, case D, CR #1803) with
the skew lines: the band surface is 14 mm tall (rows at z = -2 and 12, so both rims lie inside it in the ruled
direction) and the rims' vertices sit at 0.6 and 1.2 rad round the closed direction, neither at its end. The solid is named `band_skew`, and `rumi_step::read` reads it since case G (#1843). The rest of this
docstring is band.py's own, and describes band.step, not this file (its name, and that `rumi_step::read` refuses it).
Source of band.step: a cylinder of radius 5 mm and about 10 mm tall as a solid of
three faces, modelled on the bands of NIST CTC 2 ap203 (face #1169): a rational `B_SPLINE_SURFACE_WITH_KNOTS` band
(degree 1 x 2 here, 1 x 3 there; closed in v, the 17 control points of a full circle in eight arcs) bounded by two
`FACE_BOUND`s, each one closed edge, neither a `FACE_OUTER_BOUND`, with no seam edge. Closed in v, not u, the band
is not the form `synthesise_closed_seam` takes (the Cooke's); so `rumi_step::read` needs the outer bound by the
winding of each loop's pcurve, and refuses `OuterBound` when neither winds the right way, as it does CTC 2 ap203.
That takes rims that are not iso-curves of the surface: both caps tilt by atan(0.05 / 5) about y (ellipse rims, on
the cylinder still), so each loop's pcurve winds slightly backwards. The solid is named `band`. Regenerate:
fixtures/README.md.

The text is written directly, as gap.py does, with FILE_NAME pinned, so a regenerated file is identical byte for
byte. No Gmsh is needed to run this script.
"""

import math
import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "band_skew.step"
R = 5.0  # radius, mm
H = 10.0  # height, mm
ARCS = 8  # arcs of the circle; with the minimum four, OCCT's mass of the band is off 6.9e-2 mm in the centroid
HALF = math.pi / ARCS  # half of one arc's angle
W = math.cos(HALF)  # the weight of an arc's middle control point
SURF_Z = (12.0, -2.0)  # the surface's rows, top first; the rims stay on the planes H and 0 above and below
A_VERTEX = 0.6  # rad, rim a's (the bottom rim's) vertex round the closed direction
B_VERTEX = 1.2  # rad, rim b's (the top rim's)
EPS = 0.05  # how far the caps tilt: the bottom rim's z falls from 2 EPS at x = -R to 0 at x = R, the top rim's rises
TILT = math.atan(EPS / R)
SIN, COS = math.sin(TILT), math.cos(TILT)

# The 2 * ARCS + 1 control points of a full circle of radius R in the xy plane, from (R, 0) counterclockwise: on the
# circle at each arc's end, on the tangents' intersection (radius R / W) at its middle.
RING = []
WEIGHTS = []
for k in range(2 * ARCS + 1):
    on_circle = k % 2 == 0
    r = R if on_circle else R / W
    t = k * HALF
    RING.append((r * math.cos(t) if k < 2 * ARCS else R, r * math.sin(t) if k < 2 * ARCS else 0.0))
    WEIGHTS.append(1.0 if on_circle else W)

# The control net is [u][v]: u runs down the height (two rows, the top ring first so that the surface normal points
# outward), v round the circle, closed in v as NIST CTC 2 ap203's bands are (degree 1 x 2 here, 1 x 3 there).
points = []
net = []
for z in SURF_Z:
    row = []
    for i, (x, y) in enumerate(RING):
        points.append(f"#{120 + len(points)} = CARTESIAN_POINT('',({x!r},{y!r},{z!r}));")
        row.append(f"#{119 + len(points)}")
    net.append("(" + ",".join(row) + ")")
weights = "(" + ",".join(repr(w) for w in WEIGHTS) + ")"
KNOT_MULTS = ",".join(["3"] + ["2"] * (ARCS - 1) + ["3"])
KNOTS = ",".join(repr(k / ARCS) for k in range(ARCS + 1))
surface = (
    "#162 = ( BOUNDED_SURFACE() B_SPLINE_SURFACE(1,2,(" + ",".join(net) + "),.UNSPECIFIED.,.F.,.T.,.F.) "
    f"B_SPLINE_SURFACE_WITH_KNOTS((2,2),({KNOT_MULTS}),(0.,10.),({KNOTS}),.UNSPECIFIED.) "
    f"GEOMETRIC_REPRESENTATION_ITEM() RATIONAL_B_SPLINE_SURFACE(({weights},{weights})) REPRESENTATION_ITEM('') SURFACE() );"
)
# The vertices, on the tilted planes: bottom z = EPS - x EPS / R, top z = H - EPS + x EPS / R.
XA, YA = R * math.cos(A_VERTEX), R * math.sin(A_VERTEX)
XB, YB = R * math.cos(B_VERTEX), R * math.sin(B_VERTEX)
ZA = EPS - XA * EPS / R
ZB = H - EPS + XB * EPS / R
ring_points = "\n".join(points)

STEP = rf"""ISO-10303-21;
HEADER;
FILE_NAME('band_skew','2026-11-06T00:00:00',('Author'),('Org'),'rumi','rumi','Unknown');
FILE_DESCRIPTION(('band_skew'),'2;1');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));
ENDSEC;
DATA;
#1 = APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#2);
#2 = APPLICATION_CONTEXT('core data for automotive mechanical design processes');
#3 = SHAPE_DEFINITION_REPRESENTATION(#4,#10);
#4 = PRODUCT_DEFINITION_SHAPE('','',#5);
#5 = PRODUCT_DEFINITION('design','',#6,#9);
#6 = PRODUCT_DEFINITION_FORMATION('','',#7);
#7 = PRODUCT('band_skew','band_skew','',(#8));
#8 = PRODUCT_CONTEXT('',#2,'mechanical');
#9 = PRODUCT_DEFINITION_CONTEXT('part definition',#2,'design');
#10 = ADVANCED_BREP_SHAPE_REPRESENTATION('',(#15),#900);
#15 = MANIFOLD_SOLID_BREP('',#16);
#16 = CLOSED_SHELL('',(#163,#172,#181));
#22 = CARTESIAN_POINT('',({XA!r},{YA!r},{ZA!r}));
#23 = CARTESIAN_POINT('',(0.,0.,{H - EPS!r}));
#24 = CARTESIAN_POINT('',({XB!r},{YB!r},{ZB!r}));
#25 = CARTESIAN_POINT('',(0.,0.,{EPS!r}));
#31 = VERTEX_POINT('',#22);
#32 = VERTEX_POINT('',#24);
#41 = DIRECTION('',({COS!r},0.,{-SIN!r}));
#42 = DIRECTION('',({SIN!r},0.,{COS!r}));
#43 = DIRECTION('',({COS!r},0.,{SIN!r}));
#44 = DIRECTION('',({-SIN!r},0.,{COS!r}));
#45 = DIRECTION('',({-SIN!r},0.,{-COS!r}));
#50 = AXIS2_PLACEMENT_3D('',#25,#42,#41);
#51 = AXIS2_PLACEMENT_3D('',#23,#44,#43);
#60 = ELLIPSE('',#50,{R / COS!r},{R!r});
#61 = ELLIPSE('',#51,{R / COS!r},{R!r});
#70 = EDGE_CURVE('',#31,#31,#60,.T.);
#71 = EDGE_CURVE('',#32,#32,#61,.T.);
#80 = ORIENTED_EDGE('',*,*,#70,.T.);
#81 = EDGE_LOOP('',(#80));
#82 = FACE_BOUND('',#81,.T.);
#83 = ORIENTED_EDGE('',*,*,#71,.F.);
#84 = EDGE_LOOP('',(#83));
#85 = FACE_BOUND('',#84,.T.);
{ring_points}
{surface}
#163 = ADVANCED_FACE('',(#82,#85),#162,.T.);
#164 = ORIENTED_EDGE('',*,*,#70,.F.);
#165 = EDGE_LOOP('',(#164));
#169 = FACE_OUTER_BOUND('',#165,.T.);
#170 = AXIS2_PLACEMENT_3D('',#22,#45,#41);
#171 = PLANE('',#170);
#172 = ADVANCED_FACE('',(#169),#171,.T.);
#173 = ORIENTED_EDGE('',*,*,#71,.T.);
#177 = EDGE_LOOP('',(#173));
#178 = FACE_OUTER_BOUND('',#177,.T.);
#179 = AXIS2_PLACEMENT_3D('',#24,#44,#43);
#180 = PLANE('',#179);
#181 = ADVANCED_FACE('',(#178),#180,.T.);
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
