# `run.sh hextet`: CalculiX's own hex-to-tet tie against the all-Tet10 bar (plan #3052, O4). One python call writes two STEPs into a
# fresh directory: block_b.step (the tet block, z 50..100) and bar.step (two boxes z 0..50 and 50..100, which Gmsh fragments into one
# conformal Tet10 mesh with z = 50 an interior surface, so the thermal film on z >= 50 is exact). hextet_probe's `hextet_table` builds the
# hex brick, meshes both, runs the pinned ccx on every deck and prints O4's table.
B=$(mktemp -d "$T/rumi-hextet-steps.XXXXXX")
python3 -I -c '
import os, sys
import gmsh
def write(name, boxes):
    gmsh.initialize()
    gmsh.option.setNumber("General.Terminal", 0)
    gmsh.model.add(name)
    for z0 in boxes:
        gmsh.model.occ.addBox(0.0, 0.0, z0, 10.0, 10.0, 50.0)
    gmsh.model.occ.synchronize()
    gmsh.write(os.path.join(sys.argv[1], name + ".step"))
    gmsh.finalize()
write("block_b", [50.0])
write("bar", [0.0, 50.0])
' "$B" || exit 1
PATH="$REPO/tools/oracle-calculix/.conda/bin:$PATH" HEXTET_STEPS="$B" cargo test --release -p rumi-ccx --test hextet_probe hextet_table -- --exact --nocapture
