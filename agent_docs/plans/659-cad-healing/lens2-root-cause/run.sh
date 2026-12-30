#!/usr/bin/env sh
# Re-runs the Lens 2 root-cause probes and renders lens2-root-cause.png and lens2-rebuilt-mesh.png into <out dir>.
# Usage: run.sh <python> <out dir>   (<python>: gmsh 4.15.2, matplotlib, numpy; see ../figures/README.md). Repo root.
set -eu
[ $# -eq 2 ] || { echo "usage: run.sh <python> <out dir>" >&2; exit 2; }
py=$1; out=$2; here=$(dirname "$0")
mkdir -p "$out/work"; cp "fixtures/step/Cooke Triplet Barrel Demo.step" "$out/work/cooke.step"; s="$out/work/cooke.step"
echo "== stepdump (lenses)"; "$py" -I "$here/stepdump.py" "$s" | sed -n '/Lens 1/,/Lens 2/p;/Lens 2/,/face 251/p'
echo "== consistency"; "$py" -I "$here/consistency.py" "$s"
echo "== exp_concave"; "$py" -I "$here/exp_concave.py" "$s" 2>&1 | grep -v '^Info\|^Warning'
echo "== rebuild_lens2"; "$py" -I "$here/rebuild_lens2.py" "$s" 2>&1 | grep -v '^Info\|^Warning'
echo "== exp_full r 5.0"; "$py" -I "$here/exp_full.py" "$s" 5.0 --nomesh 2>&1 | grep -v '^Info\|^Warning'
echo "== exp_full r bore"; "$py" -I "$here/exp_full.py" "$s" 4.99916112969963 2>&1 | grep -v '^Info\|^Warning\|^   '
for t in 1e-4 1e-3; do echo "== exp_full r bore, ToleranceBoolean $t"
  TOLB=$t "$py" -I "$here/exp_full.py" "$s" 4.99916112969963 "$out/work/full_$t" 2>&1 | grep -v '^Info\|^Warning\|^   '; done
echo "== the 1 um default (the user's, 2026-10-14)"
for cfg in "KEEP_L2=1 TOLB=1e-3" "KEEP_L2=1 TOLB=1e-3 GTOL=1e-3" "KEEP_L2=1 TOLB=1e-4" "KEEP_L2=0 TOLB=1e-3"; do echo "-- $cfg"
  # shellcheck disable=SC2086
  env $cfg "$py" -I "$here/exp_full.py" "$s" 4.99916112969963 2>&1 | grep -E '^Lens [123]: vol|^barrel vol|generate|coincident|shared triangles|minDetJac'; done
"$py" -I "$here/fig_root.py" "$out/lens2-root-cause.png"
"$py" -I "$here/../figures/outline.py" "$s" "$out/work/outline.json" >/dev/null
FIG_TITLE="Prototype (not in rumi): Lens 2 rebuilt from its exported NURBS faces, rim at the bore radius, ToleranceBoolean 0.1 µm" \
  "$py" -I "$here/../figures/fig_healed_mesh.py" "$out/work/full_1e-4" "$out/work/outline.json" "$out/lens2-rebuilt-mesh.png"
