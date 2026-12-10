"""Source of slab.step (phos-core's heat load, R96 plan 4): the 2 mm glass slab of phos-core ADR-0034's worked
heat-load document, cut to the box its grid spans, x and y from -0.5 to 0.5 mm and z from 0 to 2 mm, the solid
named `glass`. The grid of `heat_load.json` covers every point of it, its faces on the grid's outer planes.
Regenerate: fixtures/heat_load/README.md.

As fixtures/step/sphere.py: Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md),
so the lone PRODUCT's name is rewritten after `gmsh.write`, and the FILE_NAME timestamp is pinned so the file
regenerates byte for byte. No face map: the in-house mesher names the faces by geometry (`mesh`'s `faces`).
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "slab.step"
STAMP = "2026-12-09T00:00:00"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
occ.addBox(-0.5, -0.5, 0.0, 1.0, 1.0, 2.0)  # glass: the lone product 1
occ.synchronize()
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

pattern = "'Open CASCADE STEP translator 7.8 1'"
if pattern not in text:
    sys.exit(f"slab.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
text = text.replace(pattern, "'glass'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("slab.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
