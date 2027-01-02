# `run.sh pretension`: the pretensioned bar (plan #3052, O3). One python call writes the bar as two 10 x 10 x 50 mm boxes
# (z 0..50 and 50..100) in one STEP into a fresh directory; Gmsh fragments them (one conformal Tet10 mesh with the cut plane z = 50
# as an interior surface). ar_probe's `pretension_table` duplicates the plane's nodes, solves with the prototype (gap dof g,
# generalized load on it) and with CalculiX (*EQUATION with g a reference node, and *PRE-TENSION SECTION), and prints O3's table; then it prints a `C3D8` row
# (`hex_bar_case`: a structured 2 x 2 x 20 hex bar, no Gmsh, `*PRE-TENSION SECTION`, `*EL PRINT` stresses).
B=$(mktemp -d "$T/rumi-pretension-bar.XXXXXX")
python3 -I -c '
import os, sys
import gmsh
gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
gmsh.model.add("bar")
gmsh.model.occ.addBox(0.0, 0.0, 0.0, 10.0, 10.0, 50.0)
gmsh.model.occ.addBox(0.0, 0.0, 50.0, 10.0, 10.0, 50.0)
gmsh.model.occ.synchronize()
gmsh.write(os.path.join(sys.argv[1], "bar.step"))
gmsh.finalize()
' "$B" || exit 1
PATH="$REPO/tools/oracle-calculix/.conda/bin:$PATH" PRETENSION_BAR="$B" cargo test --release -p rumi-ccx --test ar_probe pretension_table -- --exact --nocapture
