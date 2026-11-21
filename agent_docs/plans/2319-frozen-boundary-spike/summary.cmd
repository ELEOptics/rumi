# Rule v2 summary: the four records `run.sh frozen hex lens1 barrel cooke1` wrote, M1's v1 (size on) records of the
# hex prism and lens 1 as M1 printed them, then go, no-go or mixed on v2.
cat <<'V1'
== v1 (size on), M1's records, kept as printed ==
v1 (size on) hex / frozen: Isaacs-MacBook-Pro.local, 0.0 s, Ok, nodes 280 (450 s -, 900 s -; Gmsh 280, 1.00x, cap 1120), restore flips 0, boundary differs 0 triangles, min angle 44.9°, exception 0 of 935 tets (0.0%: 0 radius-edge, 0 size only; 0 boundary face, 0 boundary node, 0 neither), worst rho 0.0, validate pass, CD pass, min dihedral 2.0° (Gmsh 15.0°), longest boundary edge 2.8 mm, boundary = driver's: yes; meets go
v1 (size on) lens1 / frozen: Isaacs-MacBook-Pro.local, 45.3 s, Ok, nodes 6450 (450 s -, 900 s -; Gmsh 1963, 3.29x, cap 7852), restore flips 1, boundary differs 2 triangles, min angle 34.8°, exception 6662 of 36383 tets (18.3%: 0 radius-edge, 6662 size only; 1343 boundary face, 5161 boundary node, 158 neither), worst rho 1.3, validate pass, CD pass, min dihedral 0.1° (Gmsh 13.5°), longest boundary edge 1.3 mm, boundary = driver's: yes; does not meet go: exception 18.31% > 5%
V1
echo "== v2 (no size bound) =="
meet=0
total=0
for i in hex lens1 barrel cooke1; do
  f="$T/rumi-fb-out/$i-frozen.txt"
  total=$((total + 1))
  if [ -f "$f" ]; then
    cat "$f"
    grep -q "; meets go$" "$f" && meet=$((meet + 1))
  else
    echo "$i / frozen: no record (run.sh frozen $i first); does not meet go"
  fi
done
if [ "$meet" -eq "$total" ]; then v=go; elif [ "$meet" -eq 0 ]; then v=no-go; else v=mixed; fi
echo "frozen v2: $meet of $total meet go: $v"
