"""Source of ring.step (the reviewer's backlog of the seam-free step, the user's choice of 2026-12-09): a ring of
inner radius 9 mm, outer radius 12 mm and length 2.5 mm about +z, from z = 0 to 2.5, the `rumi_parts::Ring` of
`crates/rumi-parts/tests/seam_free.rs` (`ring()`), so a test can set the generated ring's B-rep beside the STEP
reader's. OCC's cylinders carry a seam edge; `rumi_step::read` gives each as a full-turn face without one. One
`PRODUCT`, named `ring`. Regenerate: fixtures/README.md.

As hex_prism.py: Gmsh writes no entity names to STEP (spike #62, agent_docs/knowledge/11-quirks.md), so the lone
PRODUCT's name is rewritten after `gmsh.write`, and the FILE_NAME timestamp is pinned so the file regenerates
byte for byte.
"""

import os
import re
import sys
import tempfile

import gmsh

OUT = sys.argv[1] if len(sys.argv) > 1 else "ring.step"
STAMP = "2026-12-09T00:00:00"
INNER, OUTER, LENGTH = 9.0, 12.0, 2.5

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
outer = occ.addCylinder(0.0, 0.0, 0.0, 0.0, 0.0, LENGTH, OUTER)
inner = occ.addCylinder(0.0, 0.0, 0.0, 0.0, 0.0, LENGTH, INNER)
occ.cut([(3, outer)], [(3, inner)])
occ.synchronize()
if len(gmsh.model.getEntities(3)) != 1:
    sys.exit("ring.py: want one volume")
with tempfile.TemporaryDirectory() as tmp:
    raw = os.path.join(tmp, "raw.step")
    gmsh.write(raw)
    text = open(raw).read()
gmsh.finalize()

pattern = "'Open CASCADE STEP translator 7.8 1'"
if pattern not in text:
    sys.exit(f"ring.py: {pattern} not in Gmsh's STEP; the Gmsh version changed")
text = text.replace(pattern, "'ring'")
text, n = re.subn(r"FILE_NAME\('([^']*)','[^']*'", lambda m: f"FILE_NAME('{m.group(1)}','{STAMP}'", text)
if n != 1:
    sys.exit("ring.py: no single FILE_NAME line to pin")
with open(OUT, "w", newline="") as f:
    f.write(text)
