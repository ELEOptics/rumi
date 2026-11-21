# Summary: M1's v1 (size on) records of the hex prism and lens 1 and #2323's v2 (no size bound) records of the four inputs,
# each as printed (a later `frozen` run overwrites the record files), then the four records `run.sh frozen hex lens1
# barrel cooke1` wrote (v2 with the improvement pass, #2336), then go, no-go or mixed on those.
cat <<'V1'
== v1 (size on), M1's records, kept as printed ==
v1 (size on) hex / frozen: Isaacs-MacBook-Pro.local, 0.0 s, Ok, nodes 280 (450 s -, 900 s -; Gmsh 280, 1.00x, cap 1120), restore flips 0, boundary differs 0 triangles, min angle 44.9°, exception 0 of 935 tets (0.0%: 0 radius-edge, 0 size only; 0 boundary face, 0 boundary node, 0 neither), worst rho 0.0, validate pass, CD pass, min dihedral 2.0° (Gmsh 15.0°), longest boundary edge 2.8 mm, boundary = driver's: yes; meets go
v1 (size on) lens1 / frozen: Isaacs-MacBook-Pro.local, 45.3 s, Ok, nodes 6450 (450 s -, 900 s -; Gmsh 1963, 3.29x, cap 7852), restore flips 1, boundary differs 2 triangles, min angle 34.8°, exception 6662 of 36383 tets (18.3%: 0 radius-edge, 6662 size only; 1343 boundary face, 5161 boundary node, 158 neither), worst rho 1.3, validate pass, CD pass, min dihedral 0.1° (Gmsh 13.5°), longest boundary edge 1.3 mm, boundary = driver's: yes; does not meet go: exception 18.31% > 5%
V1
cat <<'V2'
== v2 (no size bound), #2323's records, kept as printed ==
v2 (no size bound) hex / frozen: Isaacs-MacBook-Pro.local, 0.0 s, Ok, nodes 230 (450 s -, 900 s -; Gmsh 280, 0.82x, cap 1120), restore flips 0, boundary differs 0 triangles, min angle 44.9°, exception 0 of 632 tets (0.0%: 0 radius-edge, 0 size only; 0 boundary face, 0 boundary node, 0 neither), worst rho 0.0, exception by driver (0 input-derived, 0 refused, 0 coincident), interior points inserted 0, interior edges over max_edge 5 mm: max 2.06x, median 0.97x, p95 2.06x; over longest boundary edge 2.78 mm: max 3.71x, median 1.74x, p95 3.70x, validate pass, CD pass, min dihedral 0.8° (Gmsh 15.0°), longest boundary edge 2.8 mm, boundary = driver's: yes; meets go
v2 (no size bound) lens1 / frozen: Isaacs-MacBook-Pro.local, 0.1 s, Ok, nodes 1453 (450 s -, 900 s -; Gmsh 1963, 0.74x, cap 7852), restore flips 1, boundary differs 2 triangles, min angle 34.8°, exception 0 of 4196 tets (0.0%: 0 radius-edge, 0 size only; 0 boundary face, 0 boundary node, 0 neither), worst rho 0.0, exception by driver (0 input-derived, 0 refused, 0 coincident), interior points inserted 10, interior edges over max_edge 1 mm: max 4.29x, median 2.49x, p95 3.86x; over longest boundary edge 1.31 mm: max 3.28x, median 1.90x, p95 2.95x, validate pass, CD pass, min dihedral 0.3° (Gmsh 13.5°), longest boundary edge 1.3 mm, boundary = driver's: yes; meets go
v2 (no size bound) barrel / frozen: Isaacs-MacBook-Pro.local, 9.3 s, Ok, nodes 5837 (450 s -, 900 s -; Gmsh 8672, 0.67x, cap 34688), restore flips 0, boundary differs 0 triangles, min angle 33.6°, exception 1237 of 17642 tets (7.0%: 1 radius-edge, 1199 size only, 37 not bad; 1237 boundary face, 0 boundary node, 0 neither), worst rho 8.2, exception by driver (1236 input-derived, 1 refused, 0 coincident), interior points inserted 149, interior edges over max_edge 1 mm: max 4.59x, median 2.18x, p95 3.57x; over longest boundary edge 1.39 mm: max 3.29x, median 1.56x, p95 2.56x, validate pass, CD pass, min dihedral 0.1° (Gmsh 11.1°), longest boundary edge 1.4 mm, boundary = driver's: yes; does not meet go: exception 7.01% > 5%
v2 (no size bound) cooke1 / frozen: Isaacs-MacBook-Pro.local, 0.0 s, Ok, nodes 836 (450 s -, 900 s -; Gmsh 1332, 0.63x, cap 5328), restore flips 0, boundary differs 0 triangles, min angle 38.7°, exception 0 of 2462 tets (0.0%: 0 radius-edge, 0 size only; 0 boundary face, 0 boundary node, 0 neither), worst rho 0.0, exception by driver (0 input-derived, 0 refused, 0 coincident), interior points inserted 0, interior edges over max_edge 1 mm: max 3.41x, median 2.10x, p95 3.21x; over longest boundary edge 1.30 mm: max 2.61x, median 1.61x, p95 2.46x, validate pass, CD pass, min dihedral 0.3° (Gmsh 12.8°), longest boundary edge 1.3 mm, boundary = driver's: yes; meets go
V2
echo "== v2 with the improvement pass (rule 7, #2336) =="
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
echo "frozen v2+improve: $meet of $total meet go: $v"
