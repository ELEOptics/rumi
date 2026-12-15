"""Writes the two 10 x 10 x 50 mm blocks of plan #3052's `run.sh tie` as STEP files into the directory argv[1]:
block_a.step (z 0..50) and block_b.step (z 50..100). Each is meshed alone by the probe, so their faces at
z = 50 do not match. Gmsh's OCC kernel writes the STEP (mm).
Usage: python3 -I blocks.py <outdir>"""
import os
import sys

import gmsh

out = sys.argv[1]
os.makedirs(out, exist_ok=True)
for name, z0 in (("block_a", 0.0), ("block_b", 50.0)):
    gmsh.initialize()
    gmsh.option.setNumber("General.Terminal", 0)
    gmsh.model.add(name)
    gmsh.model.occ.addBox(0.0, 0.0, z0, 10.0, 10.0, 50.0)
    gmsh.model.occ.synchronize()
    gmsh.write(os.path.join(out, name + ".step"))
    gmsh.finalize()
print("wrote", out)
