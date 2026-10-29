"""Source of gap.step (plan #1208, #1212): a 10 mm cube whose top face is a bicubic B_SPLINE_SURFACE_WITH_KNOTS and
whose top rim edges are B_SPLINE_CURVE_WITH_KNOTS (the shape of `bspline_cap_step` in
crates/rumi-step/src/topology.rs), with the point of the VERTEX_POINT at (0, 0, 10) moved 10 um in +z. Edges that
are B-splines end where their control points do, so the moved vertex leaves a 10 um gap to the two top edges that
meet there (a LINE edge is built through its vertices by rumi-step and would hide it). rumi-step refuses the file
at its import ceilings; OCCT reads it. Regenerate: fixtures/README.md.

The text is written directly, with FILE_NAME pinned, so a regenerated file is identical byte for byte. No Gmsh
is needed to run this script.
"""

import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "gap.step"
MOVED_MM = 0.01  # 10 um

STEP = r"""ISO-10303-21;
HEADER;
FILE_NAME('cap','2026-10-16T00:00:00',('Author'),('Org'),'rumi','rumi','Unknown');
FILE_DESCRIPTION(('cap'),'2;1');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));
ENDSEC;
DATA;
#1 = APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#2);
#2 = APPLICATION_CONTEXT('core data for automotive mechanical design processes');
#3 = SHAPE_DEFINITION_REPRESENTATION(#4,#10);
#4 = PRODUCT_DEFINITION_SHAPE('','',#5);
#5 = PRODUCT_DEFINITION('design','',#6,#9);
#6 = PRODUCT_DEFINITION_FORMATION('','',#7);
#7 = PRODUCT('cap','cap','',(#8));
#8 = PRODUCT_CONTEXT('',#2,'mechanical');
#9 = PRODUCT_DEFINITION_CONTEXT('part definition',#2,'design');
#10 = ADVANCED_BREP_SHAPE_REPRESENTATION('',(#15),#900);
#15 = MANIFOLD_SOLID_BREP('',#16);
#16 = CLOSED_SHELL('',(#163,#172,#181,#190,#199,#208));
#21 = CARTESIAN_POINT('',(0.,0.,10.));
#31 = VERTEX_POINT('',#21);
#22 = CARTESIAN_POINT('',(10.,0.,10.));
#32 = VERTEX_POINT('',#22);
#23 = CARTESIAN_POINT('',(10.,10.,10.));
#33 = VERTEX_POINT('',#23);
#24 = CARTESIAN_POINT('',(0.,10.,10.));
#34 = VERTEX_POINT('',#24);
#25 = CARTESIAN_POINT('',(0.,0.,0.));
#35 = VERTEX_POINT('',#25);
#26 = CARTESIAN_POINT('',(10.,0.,0.));
#36 = VERTEX_POINT('',#26);
#27 = CARTESIAN_POINT('',(10.,10.,0.));
#37 = VERTEX_POINT('',#27);
#28 = CARTESIAN_POINT('',(0.,10.,0.));
#38 = VERTEX_POINT('',#28);
#40 = DIRECTION('',(1.,0.,0.));
#41 = DIRECTION('',(0.,1.,0.));
#42 = DIRECTION('',(0.,0.,1.));
#43 = DIRECTION('',(-1.,0.,0.));
#44 = DIRECTION('',(0.,-1.,0.));
#45 = DIRECTION('',(0.,0.,-1.));
#50 = VECTOR('',#40,1.);
#102 = CARTESIAN_POINT('',(0,0,10));
#103 = CARTESIAN_POINT('',(3.33333333333,0,10));
#104 = CARTESIAN_POINT('',(6.66666666667,0,10));
#105 = CARTESIAN_POINT('',(10,0,10));
#100 = B_SPLINE_CURVE_WITH_KNOTS('',3,(#102,#103,#104,#105),.UNSPECIFIED.,.F.,.F.,(4,4),(0.,1.),.UNSPECIFIED.);
#101 = EDGE_CURVE('',#31,#32,#100,.T.);
#108 = CARTESIAN_POINT('',(10,0,10));
#109 = CARTESIAN_POINT('',(10,3.33333333333,10));
#110 = CARTESIAN_POINT('',(10,6.66666666667,10));
#111 = CARTESIAN_POINT('',(10,10,10));
#106 = B_SPLINE_CURVE_WITH_KNOTS('',3,(#108,#109,#110,#111),.UNSPECIFIED.,.F.,.F.,(4,4),(0.,1.),.UNSPECIFIED.);
#107 = EDGE_CURVE('',#32,#33,#106,.T.);
#114 = CARTESIAN_POINT('',(10,10,10));
#115 = CARTESIAN_POINT('',(6.66666666667,10,10));
#116 = CARTESIAN_POINT('',(3.33333333333,10,10));
#117 = CARTESIAN_POINT('',(0,10,10));
#112 = B_SPLINE_CURVE_WITH_KNOTS('',3,(#114,#115,#116,#117),.UNSPECIFIED.,.F.,.F.,(4,4),(0.,1.),.UNSPECIFIED.);
#113 = EDGE_CURVE('',#33,#34,#112,.T.);
#120 = CARTESIAN_POINT('',(0,10,10));
#121 = CARTESIAN_POINT('',(0,6.66666666667,10));
#122 = CARTESIAN_POINT('',(0,3.33333333333,10));
#123 = CARTESIAN_POINT('',(0,0,10));
#118 = B_SPLINE_CURVE_WITH_KNOTS('',3,(#120,#121,#122,#123),.UNSPECIFIED.,.F.,.F.,(4,4),(0.,1.),.UNSPECIFIED.);
#119 = EDGE_CURVE('',#34,#31,#118,.T.);
#124 = LINE('',#21,#50);
#125 = EDGE_CURVE('',#31,#35,#124,.T.);
#126 = LINE('',#22,#50);
#127 = EDGE_CURVE('',#32,#36,#126,.T.);
#128 = LINE('',#23,#50);
#129 = EDGE_CURVE('',#33,#37,#128,.T.);
#130 = LINE('',#24,#50);
#131 = EDGE_CURVE('',#34,#38,#130,.T.);
#132 = LINE('',#25,#50);
#133 = EDGE_CURVE('',#35,#36,#132,.T.);
#134 = LINE('',#26,#50);
#135 = EDGE_CURVE('',#36,#37,#134,.T.);
#136 = LINE('',#27,#50);
#137 = EDGE_CURVE('',#37,#38,#136,.T.);
#138 = LINE('',#28,#50);
#139 = EDGE_CURVE('',#38,#35,#138,.T.);
#140 = ORIENTED_EDGE('',*,*,#101,.T.);
#141 = ORIENTED_EDGE('',*,*,#107,.T.);
#142 = ORIENTED_EDGE('',*,*,#113,.T.);
#143 = ORIENTED_EDGE('',*,*,#119,.T.);
#144 = EDGE_LOOP('',(#140,#141,#142,#143));
#145 = FACE_OUTER_BOUND('',#144,.T.);
#146 = CARTESIAN_POINT('',(0,0,10.));
#147 = CARTESIAN_POINT('',(0,3.33333333333,10.));
#148 = CARTESIAN_POINT('',(0,6.66666666667,10.));
#149 = CARTESIAN_POINT('',(0,10,10.));
#150 = CARTESIAN_POINT('',(3.33333333333,0,10.));
#151 = CARTESIAN_POINT('',(3.33333333333,3.33333333333,10.));
#152 = CARTESIAN_POINT('',(3.33333333333,6.66666666667,10.));
#153 = CARTESIAN_POINT('',(3.33333333333,10,10.));
#154 = CARTESIAN_POINT('',(6.66666666667,0,10.));
#155 = CARTESIAN_POINT('',(6.66666666667,3.33333333333,10.));
#156 = CARTESIAN_POINT('',(6.66666666667,6.66666666667,10.));
#157 = CARTESIAN_POINT('',(6.66666666667,10,10.));
#158 = CARTESIAN_POINT('',(10,0,10.));
#159 = CARTESIAN_POINT('',(10,3.33333333333,10.));
#160 = CARTESIAN_POINT('',(10,6.66666666667,10.));
#161 = CARTESIAN_POINT('',(10,10,10.));
#162 = B_SPLINE_SURFACE_WITH_KNOTS('',3,3,((#146,#147,#148,#149),(#150,#151,#152,#153),(#154,#155,#156,#157),(#158,#159,#160,#161)),.UNSPECIFIED.,.F.,.F.,.F.,(4,4),(4,4),(0.,1.),(0.,1.),.UNSPECIFIED.);
#163 = ADVANCED_FACE('',(#145),#162,.T.);
#164 = ORIENTED_EDGE('',*,*,#139,.F.);
#165 = ORIENTED_EDGE('',*,*,#137,.F.);
#166 = ORIENTED_EDGE('',*,*,#135,.F.);
#167 = ORIENTED_EDGE('',*,*,#133,.F.);
#168 = EDGE_LOOP('',(#164,#165,#166,#167));
#169 = FACE_OUTER_BOUND('',#168,.T.);
#170 = AXIS2_PLACEMENT_3D('',#25,#45,#40);
#171 = PLANE('',#170);
#172 = ADVANCED_FACE('',(#169),#171,.T.);
#173 = ORIENTED_EDGE('',*,*,#133,.T.);
#174 = ORIENTED_EDGE('',*,*,#127,.F.);
#175 = ORIENTED_EDGE('',*,*,#101,.F.);
#176 = ORIENTED_EDGE('',*,*,#125,.T.);
#177 = EDGE_LOOP('',(#173,#174,#175,#176));
#178 = FACE_OUTER_BOUND('',#177,.T.);
#179 = AXIS2_PLACEMENT_3D('',#25,#44,#40);
#180 = PLANE('',#179);
#181 = ADVANCED_FACE('',(#178),#180,.T.);
#182 = ORIENTED_EDGE('',*,*,#135,.T.);
#183 = ORIENTED_EDGE('',*,*,#129,.F.);
#184 = ORIENTED_EDGE('',*,*,#107,.F.);
#185 = ORIENTED_EDGE('',*,*,#127,.T.);
#186 = EDGE_LOOP('',(#182,#183,#184,#185));
#187 = FACE_OUTER_BOUND('',#186,.T.);
#188 = AXIS2_PLACEMENT_3D('',#26,#40,#41);
#189 = PLANE('',#188);
#190 = ADVANCED_FACE('',(#187),#189,.T.);
#191 = ORIENTED_EDGE('',*,*,#137,.T.);
#192 = ORIENTED_EDGE('',*,*,#131,.F.);
#193 = ORIENTED_EDGE('',*,*,#113,.F.);
#194 = ORIENTED_EDGE('',*,*,#129,.T.);
#195 = EDGE_LOOP('',(#191,#192,#193,#194));
#196 = FACE_OUTER_BOUND('',#195,.T.);
#197 = AXIS2_PLACEMENT_3D('',#27,#41,#40);
#198 = PLANE('',#197);
#199 = ADVANCED_FACE('',(#196),#198,.T.);
#200 = ORIENTED_EDGE('',*,*,#139,.T.);
#201 = ORIENTED_EDGE('',*,*,#125,.F.);
#202 = ORIENTED_EDGE('',*,*,#119,.F.);
#203 = ORIENTED_EDGE('',*,*,#131,.T.);
#204 = EDGE_LOOP('',(#200,#201,#202,#203));
#205 = FACE_OUTER_BOUND('',#204,.T.);
#206 = AXIS2_PLACEMENT_3D('',#28,#43,#41);
#207 = PLANE('',#206);
#208 = ADVANCED_FACE('',(#205),#207,.T.);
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

old = "#21 = CARTESIAN_POINT('',(0.,0.,10.));"
if STEP.count(old) != 1:
    sys.exit("gap.py: the vertex point to move is not in the template")
text = STEP.replace(old, f"#21 = CARTESIAN_POINT('',(0.,0.,{10.0 + MOVED_MM!r}));")
text = text.replace("FILE_NAME('cap','2026-10-16T00:00:00'", "FILE_NAME('gap','2026-10-29T00:00:00'")
text = text.replace("PRODUCT('cap','cap'", "PRODUCT('gap','gap'").replace("FILE_DESCRIPTION(('cap')", "FILE_DESCRIPTION(('gap')")
with open(OUT, "w", newline="") as f:
    f.write(text.lstrip("\n"))
