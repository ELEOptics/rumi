"""Draws overlap.svg and checks spike.py overlap count another way: a plane cut, and the area two cells share.

Run with the Gmsh venv Python, after spike.py wrote join1, own1 and tet05 (1 mm; the all-tet run at 0.5 mm):

    python3 -I overlap.py <out_root> spike.py overlap.svg
"""
import importlib.util, sys, json
root, spike, svg = sys.argv[1:4]
sp = importlib.util.spec_from_file_location("spike", spike); m = importlib.util.module_from_spec(sp); sp.loader.exec_module(m)
M = {}
for k in ("join1", "own1"):
    c, cells, _, _ = m.join(f"{root}/{k}", 1.0, f"{root}/tet05"); M[k] = (c, cells)
EDGES = {4: [(0,1),(0,2),(0,3),(1,2),(1,3),(2,3)], 5: [(0,1),(1,2),(2,3),(3,0),(0,4),(1,4),(2,4),(3,4)],
 8: [(0,1),(1,2),(2,3),(3,0),(4,5),(5,6),(6,7),(7,4),(0,4),(1,5),(2,6),(3,7)], 6: [(0,1),(1,2),(2,0),(3,4),(4,5),(5,3),(0,3),(1,4),(2,5)]}
def hull(p):
    p = sorted(set((round(x,12), round(y,12)) for x, y in p))
    if len(p) < 3: return []
    cr = lambda o,a,b: (a[0]-o[0])*(b[1]-o[1])-(a[1]-o[1])*(b[0]-o[0])
    def half(q):
        h = []
        for x in q:
            while len(h) > 1 and cr(h[-2], h[-1], x) <= 0: h.pop()
            h.append(x)
        return h[:-1]
    return half(p) + half(p[::-1])
def cut(c, cell, z):
    pts = []
    for a, b in EDGES[len(cell)]:
        p, q = c[cell[a]], c[cell[b]]
        if (p[2]-z)*(q[2]-z) < 0:
            t = (z-p[2])/(q[2]-p[2]); pts.append((p[0]+t*(q[0]-p[0]), p[1]+t*(q[1]-p[1])))
    return hull(pts)
def area(p): return abs(sum(p[i-1][0]*p[i][1]-p[i][0]*p[i-1][1] for i in range(len(p))))/2 if len(p) > 2 else 0.0
def clip(p, q):
    out = p
    for i in range(len(q)):
        a, b = q[i-1], q[i]; src, out = out, []
        s = lambda x: (b[0]-a[0])*(x[1]-a[1])-(b[1]-a[1])*(x[0]-a[0])
        for j in range(len(src)):
            u, v = src[j-1], src[j]; su, sv = s(u), s(v)
            if su*sv < 0:
                t = su/(su-sv); out.append((u[0]+t*(v[0]-u[0]), u[1]+t*(v[1]-u[1])))
            if sv >= 0: out.append(v)
        if not out: return []
    return out
def slices(k, z):
    c, cells = M[k]; r = []
    for reg, kind, cell in cells:
        zs = [c[n][2] for n in cell]
        if min(zs) < z < max(zs):
            p = cut(c, cell, z)
            if len(p) > 2: r.append((reg, kind, p))
    return r
def overlaps(sl):
    sl = [s for s in sl]; bb = [(min(x for x,_ in p), max(x for x,_ in p), min(y for _,y in p), max(y for _,y in p)) for _,_,p in sl]
    order = sorted(range(len(sl)), key=lambda i: bb[i][0]); out = []; act = []
    for i in order:
        act = [j for j in act if bb[j][1] > bb[i][0]]
        for j in act:
            if bb[i][2] < bb[j][3] and bb[j][2] < bb[i][3]:
                q = clip(sl[i][2], sl[j][2]); a = area(q)
                if a > 1e-9: out.append((a, q))
        act.append(i)
    return out
c, cells = M["join1"]; own = {}
for ci, (_, kind, cell) in enumerate(cells):
    ctr = [sum(c[n][d] for n in cell)/len(cell) for d in range(3)]
    for side in m.SIDES[kind]:
        key = tuple(sorted(cell[i] for i in side)); own.setdefault(key, []).append((m.det(*[c[n] for n in key[:3]], ctr), ctr))
zs = sorted({round(sum(x[1][2] for x in v)/2, 2) for v in own.values() if len(v) == 2 and v[0][0]*v[1][0] > 0})
print(len(zs), "candidate heights", zs[0], zs[-1])
best = max(zs, key=lambda z: sum(a for a, _ in overlaps(slices("join1", z))))
for k in M:
    tot = []
    for z in [best] + zs[::4]:
        tot.append(sum(a for a, _ in overlaps(slices(k, z))))
    print(k, "overlap area mm2 at best z", tot[0], "largest elsewhere", max(tot[1:]), "slices", len(tot))
big = max(overlaps(slices("join1", best)), key=lambda t: t[0])[1]
cx, cy = (sum(p[i] for p in big)/len(big) for i in (0, 1)); w = 2.0; px = 420
f = [f'<svg xmlns="http://www.w3.org/2000/svg" width="900" height="500" viewBox="0 0 900 500" font-family="sans-serif"><rect width="900" height="500" fill="white"/>']
for n, (k, title) in enumerate((("join1", "Gmsh builds the pyramids (the plan today)"), ("own1", "Our driver builds them (accept)"))):
    ox = 15 + n*450; sl = slices(k, best); ov = overlaps(sl)
    f.append(f'<text x="{ox}" y="28" font-size="17" font-weight="bold" fill="#111">{title}</text><svg x="{ox}" y="42" width="{px}" height="{px}" viewBox="0 0 {px} {px}"><rect width="{px}" height="{px}" fill="#eee"/>')
    P = lambda p: " ".join(f"{(x-cx+w)/(2*w)*px:.2f},{(cy+w-y)/(2*w)*px:.2f}" for x, y in p)
    near = lambda p: any(abs(x-cx) < 2*w and abs(y-cy) < 2*w for x, y in p)
    for reg, kind, p in sl:
        if near(p): f.append(f'<polygon points="{P(p)}" fill="{"#f2b134" if kind=="PYR" else "#cfe3f5" if reg=="Barrel" else "#d9ead3"}" stroke="#345" stroke-width="0.8"/>')
    inwin = 0
    for a, q in ov:
        if near(q): f.append(f'<polygon points="{P(q)}" fill="#d62728"/>'); inwin += 1
    print(k, "overlap pieces near window", inwin)
    f.append('</svg>')
f.append('<text x="15" y="485" font-size="13" fill="#111">Red: two cells fill the same place. Blue: the barrel. Grey: outside it. Each view is 4 mm wide, 1 mm mesh, same cut.</text></svg>')
open(svg, "w").write("\n".join(f)); print("z", best, "centre", cx, cy)
