# Part (a): the sized surface (scaling, edges bisected to h, spade's angle limit and area) on the four inputs, spade only
# and with the step-6 circumcentre candidate, one process each. The hex prism's STEP is built here in the scratch's
# output directory (the fixture item #2355 makes the committed one) from plan #2319's build_hex.
mkdir -p "$T/rumi-sz-out"
python - "$T/rumi-sz-out/hex_prism.step" <<'PY'
import sys
import gmsh
gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
outline = [(10.0, 0.0), (5.0, 8.75), (-5.0, 8.75), (-10.0, 0.0), (-5.0, -8.75), (5.0, -8.75)]
pts = [occ.addPoint(x, y, 0.0) for x, y in outline]
lines = [occ.addLine(pts[i], pts[(i + 1) % 6]) for i in range(6)]
surf = occ.addPlaneSurface([occ.addCurveLoop(lines)])
occ.extrude([(2, surf)], 0.0, 0.0, 10.0)
occ.synchronize()
gmsh.write(sys.argv[1])
gmsh.finalize()
PY
# `angle area`: spade only, no recover, at 1.5 and 3 times spade's maximum area (the node bar's reading).
if [ "${1:-}" = area ]; then
  for i in hex barrel lens1 cooke1; do
    for a in 1 1.5 3; do
      SZ_NOREC=1 SZ_AREA=$a SZ_INPUT=$i cargo test --release -p rumi-mesh-tet --test angle_probe -- --nocapture --exact sized_surface 2>&1 \
        | grep -E "^[a-z0-9]+ / spade[a-z ]* \(area|^[a-z0-9]+ / spade[a-z ]*: |panicked|^error" | cut -c1-420
    done
  done
  exit 0
fi
[ $# -eq 0 ] && set -- hex barrel lens1 cooke1
st=0
for i in "$@"; do
  for c in "" 1; do
    if [ -n "$c" ]; then export SZ_CIRC=1; else unset SZ_CIRC; fi
    out=$(SZ_INPUT=$i cargo test --release -p rumi-mesh-tet --test angle_probe -- --nocapture --exact sized_surface 2>&1) || st=1
    echo "$out" | grep -E " / spade|panicked|^error" || echo "$out" | tail -30
  done
done
exit $st
