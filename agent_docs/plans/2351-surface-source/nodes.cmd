# Plan #2351 item 3 (#2373): the Steiner point and the node count against Gmsh, on #2371's base (nodes.deps: angle.patch,
# pole.patch, nodes.patch; fix A, the projected chart, always on).
#   run.sh <BASE> nodes <variant> [hex barrel lens1 cooke1 ...]     (default: all four, in parallel)
# variant: `gmsh` (Gmsh 4.15.2's surface of each input, statistics only) or flags joined with `+`:
#   base    #2371's fix A as it stands
#   equal   step 2 cuts each edge into n equal-arc-length pieces, n the least count at or above ceil(L/h) whose pieces all
#           meet the chord and the angle (SZ_EQUAL)
#   area    spade's maximum area is a factor c of (sqrt 3 / 4) h^2, c read so the mean interior triangle (one touching no
#           boundary piece) matches the equilateral one on h: run at c = 1 (no recover), then c = c / (mean / equilateral),
#           three times, then the real run at the last c (SZ_AREA)
#   flip    intrinsic Delaunay flips on each face's triangles after step 6 (SZ_FLIP): an interior edge whose two 3D
#           opposite angles sum to over 180 deg, convex quad only
#   hpieces diagnostic, `equal`'s cut with exactly ceil(L/h) pieces, the chord and the angle not tested (SZ_HPIECES)
#   chord2  the chord that steps 2 and 6 meet is 0.02 mm, not 0.01 (SZ_CHORD): above the 0.0192 mm Gmsh's barrel reaches;
#           the probe's chord read stays against 0.01
#   loop    step 6 and spade's pass repeated until spade adds nothing (SZ_LOOP); on a chart face, the chord test of step 6 on
#           the chart's mesh, its failing triangles' centroids inserted, repeated; both end on a mesh step 6 accepts
#   a<c>    spade's maximum area is the fixed factor <c> (a2.0), no calibration (SZ_AREA)
#   noang   spade's angle limit off (SZ_NOANG)
# Environment the caller may set: SZ_AREA (the first c, default 1), SZ_NOREC=1 (skip `recover`).
# Output per input: the probe's summary and `recover` lines (and the trace of each Steiner point), then the statistics
# of the dump (stats.py). The dumps are $T/rumi-sz-out/dump-<input>-<label>.txt.
OUT="$T/rumi-sz-out"
mkdir -p "$OUT"
if [ ! -f "$OUT/hex_prism.step" ]; then
python - "$OUT/hex_prism.step" <<'EOFPY'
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
EOFPY
fi
cat > "$OUT/gmsh_dump.py" <<'EOFPY'
"""Gmsh 4.15.2's surface mesh of one input (as plan #2319's surf.py loads it), written in nodes_probe's dump format."""
import sys, importlib.util, re, os
src = open(os.path.join(os.environ["REPO"], "agent_docs/plans/2319-frozen-boundary-spike/surf.py")).read()
src = re.sub(r"^main\(\)\s*$", "", src, flags=re.M)
ns = {"__name__": "surf"}
exec(compile(src, "surf.py", "exec"), ns)
import gmsh
key, out = sys.argv[1], sys.argv[2]
ns["fresh"](key)
gmsh.model.mesh.generate(2)
tags, coords, _ = gmsh.model.mesh.getNodes()
idx = {t: i for i, t in enumerate(tags)}
lines = [f"n {coords[3*i]} {coords[3*i+1]} {coords[3*i+2]}" for i in range(len(tags))]
for _, s in gmsh.model.getEntities(2):
    types, _, nodes = gmsh.model.mesh.getElements(2, s)
    for ty, ns_ in zip(types, nodes):
        if ty == 2:
            for k in range(0, len(ns_), 3):
                lines.append(f"t gmsh:{s} {idx[ns_[k]]} {idx[ns_[k+1]]} {idx[ns_[k+2]]}")
for _, c in gmsh.model.getEntities(1):
    types, _, nodes = gmsh.model.mesh.getElements(1, c)
    for ty, ns_ in zip(types, nodes):
        if ty == 1:
            for k in range(0, len(ns_), 2):
                lines.append(f"e {c} {idx[ns_[k]]} {idx[ns_[k+1]]}")
open(out, "w").write("\n".join(lines) + "\n")
gmsh.finalize()
EOFPY
cat > "$OUT/stats.py" <<'EOFPY'
"""Statistics of a surface dump (nodes_probe's format): pieces, interior edges, areas, angles, nodes per face."""
import sys, math, statistics
from collections import defaultdict

def load(path):
    P, T, E = [], [], []
    for ln in open(path):
        w = ln.split()
        if w[0] == "n": P.append(tuple(map(float, w[1:4])))
        elif w[0] == "t": T.append((w[1], tuple(map(int, w[2:5]))))
        elif w[0] == "e": E.append((w[1], tuple(map(int, w[2:4]))))
    return P, T, E

def d(a, b): return math.dist(a, b)

def pct(xs, q):
    xs = sorted(xs); k = (len(xs) - 1) * q; f = int(math.floor(k)); c = min(f + 1, len(xs) - 1)
    return xs[f] + (xs[c] - xs[f]) * (k - f)

def stats(path):
    P, T, E = load(path)
    key = lambda a, b: (a, b) if a < b else (b, a)
    piece = {key(*e): tag for tag, e in E}
    per_edge = defaultdict(list)
    for tag, e in E: per_edge[tag].append(d(P[e[0]], P[e[1]]))
    plen = [x for v in per_edge.values() for x in v]
    inter = {}
    area, ang, rer, iarea = [], [], [], []
    face_nodes = defaultdict(set); face_area = defaultdict(float)
    for tag, t in T:
        p = [P[i] for i in t]
        e = [d(p[1], p[2]), d(p[2], p[0]), d(p[0], p[1])]
        s = sum(e) / 2; a = math.sqrt(max(s * (s - e[0]) * (s - e[1]) * (s - e[2]), 0.0))
        area.append(a); face_area[tag] += a
        if a > 0:
            r = e[0] * e[1] * e[2] / (4 * a) / min(e); rer.append(r)
            ang.append(math.degrees(math.asin(min(1.0, 1 / (2 * r)))))
        face_nodes[tag].update(t)
        touches = False
        for j in range(3):
            k = key(t[j], t[(j + 1) % 3])
            if k not in piece: inter[k] = d(P[k[0]], P[k[1]])
            else: touches = True
        if not touches: iarea.append(a)
    il = list(inter.values())
    used = set(i for _, t in T for i in t)
    faces = sorted(face_area, key=lambda f: -face_area[f])
    return dict(nodes=len(used), tris=len(T), edges=len(per_edge), pieces=len(plen),
        per_edge=[len(v) for v in per_edge.values()], iarea=iarea, plen=plen, il=il, area=area, ang=ang, rer=rer,
        faces=[(f, len(face_nodes[f]), face_area[f]) for f in faces])

def line(name, s):
    pe = s["per_edge"]; pl = s["plen"]; il = s["il"]; ar = s["area"]
    return (f"{name}: nodes {s['nodes']}, triangles {s['tris']}; boundary pieces {s['pieces']} on {s['edges']} edges "
            f"(per edge mean {statistics.mean(pe):.1f}, range {min(pe)} to {max(pe)}), piece length mean {statistics.mean(pl):.3f} "
            f"range {min(pl):.3f} to {max(pl):.3f}; interior edge length mean {statistics.mean(il):.3f} median {statistics.median(il):.3f} "
            f"p5 {pct(il,.05):.3f} p95 {pct(il,.95):.3f}; triangle area mean {statistics.mean(ar):.4f} median {statistics.median(ar):.4f}; "
            f"triangles touching no boundary piece {len(s['iarea'])}, their area mean {statistics.mean(s['iarea']) if s['iarea'] else 0:.4f}; "
            f"smallest angle {min(s['ang']):.2f} deg, worst radius-edge {max(s['rer']):.3f}")

if __name__ == "__main__":
    # stats.py <label> <dump> [<h>]: one line; with h, the mean triangle area over the equilateral one on h.
    s = stats(sys.argv[2]); out = line(sys.argv[1], s)
    if len(sys.argv) > 3:
        h = float(sys.argv[3]); eq = math.sqrt(3) / 4 * h * h
        ir = statistics.mean(s['iarea']) / eq if s['iarea'] else 0
        out += f"; mean area / equilateral(h) {statistics.mean(s['area'])/eq:.4f}, interior (touching no boundary piece) {ir:.4f}"
        if "-ratio" in sys.argv:
            out = f"{ir:.4f}"
    print(out)
    if "-faces" in sys.argv:
        print("  nodes per face (by area, large first): " + ", ".join(f"{f}:{n}" for f, n, _ in s["faces"]))
EOFPY
cargo test --release -p rumi-mesh-tet --test nodes_probe --no-run 2>&1 | grep -E "^error" -A8
BIN=$(ls -t "$CARGO_TARGET_DIR"/release/deps/nodes_probe-* | grep -v '\.d$' | head -1)
variant=${1:?variant: gmsh, or base equal area flip noang joined with +}
shift
[ $# -eq 0 ] && set -- hex barrel lens1 cooke1
hof() { [ "$1" = hex ] && echo 5 || echo 1; }
if [ "$variant" = gmsh ]; then
  for i in "$@"; do
    python "$OUT/gmsh_dump.py" "$i" "$OUT/dump-$i-gmsh.txt" && python "$OUT/stats.py" "$i [gmsh 4.15.2]" "$OUT/dump-$i-gmsh.txt" "$(hof "$i")" -faces
    SZ_INPUT=$i "$BIN" --nocapture --exact gmsh_reads 2>&1 | grep -E "^$i |^  |panicked"
  done
  exit 0
fi
export SZ_POLE=chart
want_area=0
for f in ${variant//+/ }; do
  case $f in
    base) ;;
    equal) export SZ_EQUAL=1 ;;
    hpieces) export SZ_EQUAL=1 SZ_HPIECES=1 ;;
    area) want_area=1 ;;
    flip) export SZ_FLIP=1 ;;
    noang) export SZ_NOANG=1 ;;
    a[0-9]*) export SZ_AREA=${f#a} ;;
    loop) export SZ_LOOP=1 ;;
    chord2) export SZ_CHORD=0.02 ;;
    *) echo "nodes.cmd: unknown flag $f" >&2; exit 2 ;;
  esac
done
probe() { "$BIN" --nocapture --exact nodes 2>&1; }
one() {
  export SZ_INPUT=$1 SZ_LABEL="$variant"
  i=$1
  if [ $want_area = 1 ]; then
    c=${SZ_AREA:-1}
    for round in 1 2 3; do
      export SZ_AREA=$c
      SZ_NOREC=1 probe >/dev/null
      r=$(python "$OUT/stats.py" x "$OUT/dump-$i-$variant.txt" "$(hof "$i")" -ratio)
      echo "area factor $c -> interior mean area / equilateral $r"
      c=$(python -c "print(round($c / $r, 4))")
    done
    export SZ_AREA=$c
    echo "area factor used $c"
  fi
  probe | grep -E "^$i |^  |panicked|^error|^CHART" | cut -c1-1100
  python "$OUT/stats.py" "$i [$variant]" "$OUT/dump-$i-$variant.txt" "$(hof "$i")" -faces
}
for i in "$@"; do
  one "$i" >"$OUT/run-$i-$variant.log" 2>&1 &
done
wait
st=0
for i in "$@"; do
  echo "== $i =="
  cat "$OUT/run-$i-$variant.log"
  grep -q "panicked\|^error" "$OUT/run-$i-$variant.log" && st=1
done
exit $st
