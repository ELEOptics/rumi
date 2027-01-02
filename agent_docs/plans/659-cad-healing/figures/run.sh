#!/usr/bin/env sh
# Regenerates the plan #659 figures and the facts they show. Usage: run.sh <python> <out dir>
# <python> has gmsh 4.15.2, matplotlib and numpy (README.md). Run from the repo root, with the oracle Gmsh on PATH
# (`rumi mesh` needs it). Writes <out dir>/{m1-heal-map,m1-healed-mesh,lens2-why-no-mesh}.png.
set -eu
[ $# -eq 2 ] || { echo "usage: run.sh <python> <out dir>" >&2; exit 2; }
py=$1; out=$2; here=$(dirname "$0")
step="fixtures/step/Cooke Triplet Barrel Demo.step"
mkdir -p "$out/work"
cp "$step" "$out/work/cooke.step"
"$py" -I "$here/outline.py" "$out/work/cooke.step" "$out/work/outline.json"
"$py" -I "$here/rim_vs_bore.py" "$out/work/cooke.step" "$out/work/rim_vs_bore.json"
"$py" -I "$here/lens2_facts.py" "$out/work/cooke.step" "$out/work/lens2_surf.msh"
echo "{\"step_path\": \"$step\", \"size_mm\": 1}" > "$out/work/req.json"
cargo build -q -p rumi-cli
run=$(./target/debug/rumi mesh "$out/work/req.json" --runs "$out/work/runs" | tail -n 1)
echo "mesh run $run"
"$py" -I "$here/fig_heal_map.py" "$out/work/outline.json" "$out/m1-heal-map.png"
"$py" -I "$here/fig_healed_mesh.py" "$out/work/runs/$run" "$out/work/outline.json" "$out/m1-healed-mesh.png"
"$py" -I "$here/fig_lens2.py" "$out/work/cooke.step" "$out/work/outline.json" "$out/work/rim_vs_bore.json" \
  "$out/work/lens2_surf.msh" "$out/lens2-why-no-mesh.png"
