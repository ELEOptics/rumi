# Plan #2351 item #2445 (spike): which step of rumi-mesh-surf's loop adds the points of each face of barrel, and which
# triangles they came from (stderr lines START / INS / NEAR from inserts.patch, which only prints). Runs `survey` (the
# surfaces alone, no refinement) and counts the last triangulation of each face (a face is run again after a piece split).
# NEAR = an inserted node whose nearest other node of the face is under 0.4 mm; its source triangle's three edges are given.
#   run.sh <BASE> inserts [barrel]      inserts.deps = frozen.patch, trace.patch, inserts.patch
echo "== git apply --numstat (added, deleted, file) =="
git apply --numstat "$FOLDER/inserts.patch" || exit 1
FB_INPUT=${1:-barrel} cargo test --release -p rumi-mesh-tet --test ss_probe -- --nocapture --exact survey >"$T/rumi-sz-inserts.out" 2>&1
st=$?
python3 - "$T/rumi-sz-inserts.out" <<'PY'
import re, sys, collections
last = collections.defaultdict(list)
cur = None
runs = collections.Counter()
for l in open(sys.argv[1]):
    m = re.match(r"START face (\d+)", l)
    if m:
        cur = int(m.group(1)); last[cur] = []; runs[cur] += 1; continue
    if cur is not None and (l.startswith("INS") or l.startswith("NEAR")):
        last[cur].append(l.strip())
print("face (tag brep:<i>): step-6 rounds, chord/normal-bad centroids, angle-bad circumcentres, nodes inserted, of them nearest node under 0.4 mm")
agg = collections.defaultdict(list)
for f in sorted(last):
    ins = [l for l in last[f] if l.startswith("INS")]
    cb = sum(int(re.search(r"normal-bad (\d+)", l).group(1)) for l in ins)
    ab = sum(int(re.search(r"angle-bad (\d+)", l).group(1)) for l in ins)
    tot = sum(int(re.search(r"inserted (\d+)", l).group(1)) for l in ins)
    near = [l for l in last[f] if l.startswith("NEAR")]
    print(f"  face {f}: runs {runs[f]}, rounds {len(ins)}, centroids {cb}, circumcentres {ab}, inserted {tot}, near {len(near)}")
    for l in near:
        m = re.match(r"NEAR face \d+ (\w+) nearest ([\d.]+) source triangle edges ([\d.]+) ([\d.]+) ([\d.]+)", l)
        e = sorted(float(x) for x in m.groups()[2:])
        agg[m.group(1)].append((float(m.group(2)), e[0], e[1], e[2], e[2] / e[0]))
for k, v in agg.items():
    n = len(v)
    def med(i):
        x = sorted(t[i] for t in v); return x[n // 2]
    print(f"NEAR nodes by {k}: {n}; nearest median {med(0):.2f} mm; source triangle shortest/middle/longest edge medians {med(1):.2f}/{med(2):.2f}/{med(3):.2f} mm; longest over shortest median {med(4):.1f}")
grep = open(sys.argv[1]).read().count("panicked")
PY
grep -E "^test |panicked|^error" "$T/rumi-sz-inserts.out"
exit $st
