# Plan #2351 item 2 (#2371): the pole spike, on #2352's angle.patch (pole.deps), triplet lens 1 and the other inputs.
#   run.sh <BASE> pole <variant> [hex barrel lens1 cooke1 ...]     (default: lens1)
# variants: limit-off   scaled uv, edges at h, spade's angle limit off (area only)             [cause (i)]
#           limit-on    the same with the limit on (#2352's reading)                           [cause (ii)]
#           chart       candidate A: a face with a pole is triangulated in the tangent plane at the pole
#           collapse    candidate B: the pole's uv segment is one CDT point (step 6 runs as in angle)
#           collapse-nostep6   B with the step-6 chord/angle loop skipped (spade's own result)
# Environment the caller may set: SZ_AREA (spade's maximum area, as a factor of (sqrt 3 / 4) h^2; default 1),
# SZ_NOREC=1 (skip `recover`). Output: per face (PERFACE), the chart's own chord and angle read (CHART, variant
# chart only), then one line per input and its `recover`.
mkdir -p "$T/rumi-sz-out"
if [ ! -f "$T/rumi-sz-out/hex_prism.step" ]; then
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
fi
variant=${1:?variant: limit-off limit-on chart collapse collapse-nostep6}
shift
case $variant in
  limit-off) export SZ_NOANG=1 ;;
  limit-on) ;;
  chart) export SZ_POLE=chart ;;
  collapse) export SZ_POLE=collapse ;;
  collapse-nostep6) export SZ_POLE=collapse SZ_NOSTEP6=1 ;;
  *) echo "pole.cmd: unknown variant $variant" >&2; exit 2 ;;
esac
[ $# -eq 0 ] && set -- lens1
st=0
for i in "$@"; do
  out=$(SZ_INPUT=$i cargo test --release -p rumi-mesh-tet --test angle_probe -- --nocapture --exact sized_surface 2>&1) || st=1
  lines=$(echo "$out" | grep -E "PERFACE|CHART| / spade|panicked|^error" | cut -c1-700 || true)
  if [ -n "$lines" ]; then echo "$lines"; else echo "$out" | tail -30; fi
done
exit $st
