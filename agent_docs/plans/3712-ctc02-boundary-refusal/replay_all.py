# The whole surface with every added point split into its edge, against recover's boundary. usage: replay_all.py <dir>
import sys, math, struct
d = sys.argv[1]
f = lambda h: struct.unpack('>d', bytes.fromhex(h))[0]
sn, tris = [], []   # tris: (tag, triple, origin)
for l in open(d+'/surface.txt'):
    w = l.split()
    if w[0] == 'n': sn.append(tuple(map(f, w[1:])))
    elif w[0] == 't': tris.append((w[1], tuple(map(int, w[2:])), len(tris)))
nodes = [tuple(map(f, l.split())) for l in open(d+'/nodes-recovery.txt')]
first = len(sn)
rec = set()
canon = lambda t: min(t, t[1:]+t[:1], t[2:]+t[:2])
for l in open(d+'/boundary-recovery.txt'):
    w = l.split(); rec.add((w[0], canon(tuple(map(int, w[1:])))))
sub = lambda a, b: (a[0]-b[0], a[1]-b[1], a[2]-b[2])
cross = lambda a, b: (a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0])
dot = lambda a, b: a[0]*b[0]+a[1]*b[1]+a[2]*b[2]
def segd(p, a, b):
    ab = sub(b, a); t = max(0, min(1, dot(sub(p, a), ab)/dot(ab, ab)))
    return math.dist(p, (a[0]+t*ab[0], a[1]+t*ab[1], a[2]+t*ab[2]))
added = range(first, len(nodes))
near = {v: [] for v in added}
for i, (g, t, o) in enumerate(tris):
    c = list(zip(*(sn[v] for v in t)))
    lo = [min(x)-1e-6 for x in c]; hi = [max(x)+1e-6 for x in c]
    for v in added:
        p = nodes[v]
        if lo[0] <= p[0] <= hi[0] and lo[1] <= p[1] <= hi[1] and lo[2] <= p[2] <= hi[2]: near[v].append(i)
alive = [True]*len(tris); kids = {}
def leaves(i):
    if alive[i]: yield i
    else:
        for j in kids.get(i, ()): yield from leaves(j)
worst = 0.0
for v in added:
    p = nodes[v]
    cand = [j for i in near[v] for j in leaves(i)]
    dist, e = min((segd(p, nodes[tris[j][1][k]], nodes[tris[j][1][(k+1)%3]]), frozenset((tris[j][1][k], tris[j][1][(k+1)%3]))) for j in cand for k in range(3))
    worst = max(worst, dist)
    for j in cand:
        g, t, o = tris[j]
        if not e <= set(t): continue
        for k in range(3):
            x, y, z = t[k], t[(k+1)%3], t[(k+2)%3]
            if {x, y} == e:
                kids[j] = (len(tris), len(tris)+1); alive[j] = False
                tris.append((g, (x, v, z), o)); alive.append(True)
                tris.append((g, (v, y, z), o)); alive.append(True)
print('added points', len(added), 'largest distance to the edge it split (mm): %.3g' % worst)
want = {(g, canon(t)): o for (g, t, o), a in zip(tris, alive) if a}
gone, new = set(want)-rec, rec-set(want)
print('boundary triangles: split surface', len(want), 'recovery', len(rec), 'differing', len(gone), 'vs', len(new))
def edges(t): return [frozenset((t[k], t[(k+1)%3])) for k in range(3)]
def groups(side, other):
    oe = {(g, e) for g, t in other for e in edges(t)}
    by = {}
    for g, t in side:
        for e in edges(t): by.setdefault((g, e), []).append((g, t))
    seen, out = set(), []
    for s in sorted(side):
        if s in seen: continue
        comp, q = [s], [s]; seen.add(s)
        while q:
            g, t = q.pop()
            for e in edges(t):
                if (g, e) in oe: continue
                for n in by[(g, e)]:
                    if n not in seen: seen.add(n); q.append(n); comp.append(n)
        out.append(comp)
    return out
def outline(ts):
    es = [(t[k], t[(k+1)%3]) for _, t in ts for k in range(3)]
    return sorted(e for e in es if (e[1], e[0]) not in es)
G, N = groups(gone, new), groups(new, gone)
byset = {(c[0][0], frozenset(v for _, t in c for v in t)): c for c in N}
print('differing groups', len(G), 'and', len(N))
surf_of = {}
for (g, t, o) in tris[:sum(1 for _ in open(d+'/surface.txt') if _.startswith('t '))]: surf_of[o] = t
def normal(t): return cross(sub(nodes[t[1]], nodes[t[0]]), sub(nodes[t[2]], nodes[t[0]]))
from collections import Counter
kinds = Counter(); ok = 0; off_max = 0.0; ang_max = 0.0; rows = []
for c in G:
    g = c[0][0]; key = (g, frozenset(v for _, t in c for v in t))
    m = byset.get(key)
    origins = sorted({want[x] for x in c})
    o0 = surf_of[origins[0]]; n = normal(o0); L = math.sqrt(dot(n, n))
    off = max(abs(dot(n, sub(nodes[v], nodes[o0[0]])))/L for v in key[1])
    for o in origins[1:]:
        u = normal(surf_of[o]); ang_max = max(ang_max, math.degrees(math.acos(min(1, dot(u, n)/L/math.sqrt(dot(u, u))))))
    same = m is not None and outline(c) == outline(m) and all(dot(normal(t), n) > 0 for _, t in c+m)
    ok += same; off_max = max(off_max, off)
    pts = sum(v >= first for v in key[1])
    kinds[(len(origins), 'surface triangles;', 'with added points' if pts else 'no added point', 'nodes %d' % len(key[1]))] += 1
    if pts: rows.append((g, [surf_of[o] for o in origins], len(c), sorted(key[1]), '%.2g' % off))
print('groups with the same nodes, outline and winding on both sides:', ok, 'of', len(G))
print('largest distance of a group node from the plane of its surface triangle (mm): %.3g' % off_max, ' largest angle between the surface triangles of one group (deg): %.3g' % ang_max)
for k, v in sorted(kinds.items(), key=str): print('  ', v, 'x', k)
print('groups holding an added point:')
for r in rows: print('  ', r)
