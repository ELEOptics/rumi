"""Spike #3575: the joined Cooke's thermal field in CalculiX against the all-tet run.

Run with the Gmsh venv's Python (no numpy needed), outputs outside the repo:

    python3 -I spike.py <tet|join|own> <h_mm> <out_dir> [netgen] [fine_tet_dir]
    python3 -I spike.py report <out_root>

`tet` runs `crates/rumi-mesh-gmsh/src/mesh.py` unchanged. `join` runs it with quad rims put in before
`generate(3)` and the lenses taken out, builds the lens Hex8/Wedge6 with `mesh_capped_disc`'s map at
`ceil(2 e / h)` rows, welds them on the rim, and solves. It does not stop on overlapping cells: it counts
them (`faces_with_both_cells_on_one_side`), removes a tet written twice, and the patch test shows the error. `join` needs a `tet` run at 0.5 mm (the caps'
points, for the sphere fit) as `fine_tet_dir`. `netgen` adds Gmsh's Netgen optimiser after meshing (a
control for what the barrel's bad tets change). `own` is `join` with the pyramids built here instead of by
Gmsh: the control mesh with no overlapping cells. Temperatures are solved as T - 293.15 K, so `job.dat`
prints more digits.
"""

import json
import math
import os
import resource
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "../../../.."))
FIX = os.path.join(REPO, "fixtures/step/Cooke Triplet Barrel Demo")
T0, DT = 293.15, 20.0
# 6061-T6 (`rumi-materials`, MIL-HDBK-5J) and N-BK7 (plan #3390), W/(m K).
K = {"Barrel": 87.5 * 1055.05585262 / (3600.0 * 0.3048 * 5.0 / 9.0), "Lens 1": 1.114, "Lens 3": 1.114}
LENSES = {"Lens 1": ("opt:0", "opt:1"), "Lens 3": ("opt:4", "opt:5")}
FACES = ["opt:0", "opt:1", "opt:4", "opt:5"]


def tool(path):
    """A file under `tools/`, in this checkout or (from a worktree) the main one."""
    for root in (REPO, REPO.split("/.claude/worktrees/")[0]):
        p = os.path.join(root, path)
        if os.path.exists(p):
            return p
    sys.exit(f"missing {path}: run scripts/setup.sh")


def cpu():
    a, b = resource.getrusage(resource.RUSAGE_SELF), resource.getrusage(resource.RUSAGE_CHILDREN)
    return a.ru_utime + a.ru_stime + b.ru_utime + b.ru_stime


def sub(a, b):
    return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def det(p, a, b, c):
    return dot(sub(a, p), cross(sub(b, p), sub(c, p)))


def norm(a):
    return math.sqrt(dot(a, a))


# ---------------------------------------------------------------- Gmsh

# Put before `generate(3)` in mesh.py's source.
QUAD_RIMS = """
    barrel = solid_tags("Barrel")[0]
    faces_of = lambda v: {abs(t) for _, t in gmsh.model.getBoundary([(3, v)], oriented=False)}
    rims = {}
    for lens in ("Lens 1", "Lens 3"):
        tag = solid_tags(lens)[0]
        rims[lens] = sorted(faces_of(tag) & faces_of(barrel))
    for lens in rims:
        occ.remove([(3, solid_tags(lens)[0])])
    occ.synchronize()
    info = {}
    for lens, contact in rims.items():
        h = params["mesh_size_mm"]
        curves = {abs(c) for s in contact for _, c in gmsh.model.getBoundary([(2, s)], oriented=False)}
        spans = {c: occ.getMass(1, c) for c in curves}
        arcs = [c for c in curves if spans[c] > 5.0]
        seams = [c for c in curves if spans[c] <= 5.0]
        assert len(contact) == 2 and len(arcs) == 4 and len(seams) == 2, (contact, spans)
        radius = sum(spans[c] for c in arcs) / (4.0 * math.pi)
        height = sum(spans[c] for c in seams) / 2.0
        sectors = max(8, 4 * math.ceil(2 * math.pi * radius / (4 * h)))
        rows = math.ceil(2 * height / h - 1e-6)
        for c in arcs:
            gmsh.model.mesh.setTransfiniteCurve(c, sectors // 2 + 1)
        for c in seams:
            gmsh.model.mesh.setTransfiniteCurve(c, rows + 1)
        for s in contact:
            gmsh.model.mesh.setTransfiniteSurface(s)
            gmsh.model.mesh.setRecombine(2, s)
        info[lens] = {"contact": contact, "radius": radius, "height": height, "sectors": sectors, "rows": rows}
    with open("rims.json", "w") as f:
        json.dump(info, f)
"""


# The control: our own pyramid layer on the same quads, put after QUAD_RIMS. Each quad's apex sits half the
# quad's size out from the lens's axis; the tets are then meshed by Gmsh against the pyramids' four triangles.
OWN_PYRAMIDS = """
    gmsh.model.mesh.generate(2)
    for lens, i in info.items():
        tags, xyz, _ = gmsh.model.mesh.getNodes()
        at = {t: list(xyz[3 * k : 3 * k + 3]) for k, t in enumerate(tags)}
        cx = sum(occ.getCenterOfMass(2, s)[0] for s in i["contact"]) / 2
        cy = sum(occ.getCenterOfMass(2, s)[1] for s in i["contact"]) / 2
        i["pyramids"] = []
        for s in i["contact"]:
            types, _, conn = gmsh.model.mesh.getElements(2, s)
            assert list(types) == [3], types
            quads = [list(conn[0][k : k + 4]) for k in range(0, len(conn[0]), 4)]
            gmsh.model.mesh.removeElements(2, s)
            tris = []
            for q in quads:
                p = [at[n] for n in q]
                c = [sum(x[d] for x in p) / 4 for d in range(3)]
                size = math.sqrt(math.dist(p[0], p[1]) * math.dist(p[1], p[2]))
                r = math.hypot(c[0] - cx, c[1] - cy)
                apex = [c[0] + (c[0] - cx) / r * size / 2, c[1] + (c[1] - cy) / r * size / 2, c[2]]
                a = gmsh.model.mesh.getMaxNodeTag() + 1
                gmsh.model.mesh.addNodes(2, s, [a], apex)
                for k in range(4):
                    tris += [q[k], q[(k + 1) % 4], a]
                i["pyramids"].append(p + [apex])
            gmsh.model.mesh.addElementsByType(s, 2, [], tris)
    with open("rims.json", "w") as f:
        json.dump(info, f)
"""


def run_gmsh(out, h, join, netgen, own=False):
    os.makedirs(out, exist_ok=True)
    shutil.copy(FIX + ".step", os.path.join(out, "input.step"))
    shutil.copy(FIX + ".faces.json", os.path.join(out, "faces.json"))
    shutil.copy(FIX + ".heal.json", os.path.join(out, "heal.json"))
    params = {"mesh_size_mm": h, "boolean_tolerance_mm": 1e-3, "probe_mm": 1e-3}
    if not join:
        params["order"] = 2
    with open(os.path.join(out, "params.json"), "w") as f:
        json.dump(params, f)
    with open(os.path.join(REPO, "crates/rumi-mesh-gmsh/src/mesh.py")) as f:
        src = f.read()
    marker = "    gmsh.model.mesh.generate(3)\n"
    assert src.count(marker) == 1
    before = (QUAD_RIMS + (OWN_PYRAMIDS if own else "")) if join else ""
    after = '    gmsh.model.mesh.optimize("Netgen")\n' if netgen else ""
    with open(os.path.join(out, "driver.py"), "w") as f:
        f.write(src.replace(marker, before + marker + after))
    subprocess.run([sys.executable, "-I", "driver.py"], cwd=out, check=True)


def read_msh(out):
    """Nodes by Gmsh tag, volume cells by solid name, surface faces by surface tag (corners only)."""
    import gmsh

    gmsh.initialize(["gmsh"], readConfigFiles=False)
    gmsh.option.setNumber("General.Terminal", 0)
    gmsh.open(os.path.join(out, "mesh.msh"))
    tags, xyz, _ = gmsh.model.mesh.getNodes()
    nodes = {t: list(xyz[3 * i : 3 * i + 3]) for i, t in enumerate(tags)}
    with open(os.path.join(out, "names.json")) as f:
        names = json.load(f)
    solid = {n["tag"]: n["name"].rsplit("/", 1)[-1] for n in names if n["dim"] == 3}
    face_tag = {n["name"]: n["tag"] for n in names if n["dim"] == 2}
    # Gmsh type: (all nodes, corner nodes).
    kinds = {4: (4, 4), 11: (10, 4), 7: (5, 5), 2: (3, 3), 9: (6, 3), 3: (4, 4), 10: (9, 4)}
    cells, faces = {}, {}
    for dim in (2, 3):
        for _, ent in gmsh.model.getEntities(dim):
            types, _, conn = gmsh.model.mesh.getElements(dim, ent)
            for ty, c in zip(types, conn):
                n, corners = kinds[ty]
                elems = [list(c[i : i + corners]) for i in range(0, len(c), n)]
                if dim == 3:
                    cells.setdefault(solid[ent], []).extend(elems)
                else:
                    faces.setdefault(ent, []).extend(elems)
    gmsh.finalize()
    return nodes, cells, faces, face_tag


# ---------------------------------------------------------------- lenses


def fit_sphere(points, cx, cy):
    """Least squares `r^2 + z^2 = 2 z0 z + c` about the axis through (cx, cy): centre height and radius."""
    # Heights from their mean, for conditioning.
    zm = sum(p[2] for p in points) / len(points)
    a = [(2 * (p[2] - zm), 1.0) for p in points]
    b = [(p[0] - cx) ** 2 + (p[1] - cy) ** 2 + (p[2] - zm) ** 2 for p in points]
    s11 = sum(r[0] * r[0] for r in a)
    s12 = sum(r[0] for r in a)
    s22 = len(a)
    t1 = sum(r[0] * v for r, v in zip(a, b))
    t2 = sum(b)
    d = s11 * s22 - s12 * s12
    z0 = (t1 * s22 - t2 * s12) / d
    c = (s11 * t2 - s12 * t1) / d
    radius = math.sqrt(c + z0 * z0)
    miss = max(abs(math.sqrt((p[0] - cx) ** 2 + (p[1] - cy) ** 2 + (p[2] - zm - z0) ** 2) - radius) for p in points)
    return z0 + zm, radius, miss


def section(front, back, a, m, h):
    """`axi.rs`'s `section` for a capped disc with no seat, with `m` rows: `grid[j][i] = (r, z)`.
    `front`, `back` are (vertex z, signed curvature radius)."""

    def arc(cap):
        v, rr = cap
        phi1 = math.asin(a / abs(rr))
        length = abs(rr) * phi1

        def at(t):
            phi = t * phi1
            return (abs(rr) * math.sin(phi), v + rr - rr * math.cos(phi))

        return at, length

    (fb, lb), (ft, lt) = arc(front), arc(back)
    n = max(math.ceil(lb / h), math.ceil(lt / h), 1)
    bottom = [fb(i / n) for i in range(n + 1)]
    top = [ft(i / n) for i in range(n + 1)]
    z0, z1 = bottom[0][1], top[0][1]
    left = [(0.0, z0 + (z1 - z0) * j / m) for j in range(m + 1)]
    right = [(a, bottom[n][1] + (top[n][1] - bottom[n][1]) * j / m) for j in range(m + 1)]
    p00, p10, p01, p11 = bottom[0], bottom[n], top[0], top[n]
    grid = []
    for j in range(m + 1):
        row = []
        for i in range(n + 1):
            if j == 0:
                row.append(bottom[i])
            elif j == m:
                row.append(top[i])
            elif i == 0:
                row.append(left[j])
            elif i == n:
                row.append(right[j])
            else:
                u, v = i / n, j / m
                row.append(
                    tuple(
                        (1 - v) * bottom[i][k]
                        + v * top[i][k]
                        + (1 - u) * left[j][k]
                        + u * right[j][k]
                        - ((1 - u) * (1 - v) * p00[k] + u * (1 - v) * p10[k] + (1 - u) * v * p01[k] + u * v * p11[k])
                        for k in (0, 1)
                    )
                )
        grid.append(row)
    return grid


def lens_mesh(centre, seam_angle, grid, s):
    """`mesh_capped_disc`'s revolution of `grid`: nodes, hexes, wedges, the two caps' faces, rim nodes and quads."""
    n, m = len(grid[0]) - 1, len(grid) - 1
    nodes, ids = [], {}
    for j in range(m + 1):
        for i in range(n + 1):
            for k in range(1 if i == 0 else s):
                r, z = grid[j][i]
                th = seam_angle + 2 * math.pi * k / s
                ids[j, i, k] = len(nodes)
                nodes.append([centre[0] + r * math.cos(th), centre[1] + r * math.sin(th), z])

    def at(i, j, k):
        return ids[j, i, 0 if i == 0 else k % s]

    hexes, wedges, front, back, rim_quads = [], [], [], [], []
    for j in range(m):
        for i in range(n):
            for k in range(s):
                a0, b0, c0, d0 = at(i, j, k), at(i + 1, j, k), at(i + 1, j + 1, k), at(i, j + 1, k)
                a1, b1, c1, d1 = at(i, j, k + 1), at(i + 1, j, k + 1), at(i + 1, j + 1, k + 1), at(i, j + 1, k + 1)
                if i == 0:
                    wedges.append([a0, b0, b1, d0, c0, c1])
                    if j == 0:
                        front.append([a0, b1, b0])
                    if j + 1 == m:
                        back.append([d0, c0, c1])
                else:
                    hexes.append([a0, d0, c0, b0, a1, d1, c1, b1])
                    if j == 0:
                        front.append([a0, a1, b1, b0])
                    if j + 1 == m:
                        back.append([d0, c0, c1, d1])
                if i + 1 == n:
                    rim_quads.append([b0, b1, c1, c0])
    rim = [at(n, j, k) for j in range(m + 1) for k in range(s)]
    cap = [[at(i, j, k) for i in range(n + 1) for k in range(1 if i == 0 else s)] for j in (0, m)]
    return nodes, hexes, wedges, [front, back], rim, rim_quads, cap


def closest_on_caps(out, h, solids):
    """Moves each cap node to the closest point of the STEP's own cap surface. `solids`: lens -> (points, caps)."""
    import gmsh

    gmsh.initialize(["gmsh"], readConfigFiles=False)
    gmsh.option.setNumber("General.Terminal", 0)
    gmsh.option.setNumber("Geometry.ToleranceBoolean", 1e-3)
    gmsh.merge(os.path.join(out, "input.step"))
    gmsh.model.occ.synchronize()
    with open(os.path.join(out, "faces.json")) as f:
        probes = json.load(f)
    moved = {}
    for lens, (nodes, cap_ids) in solids.items():
        for name, ids in zip(LENSES[lens], cap_ids):
            (vol,) = [t for _, t in gmsh.model.getEntities(3) if gmsh.model.getEntityName(3, t).endswith("/" + lens)]
            hits = []
            for _, s in gmsh.model.getBoundary([(3, vol)], oriented=False):
                p, uv = gmsh.model.getClosestPoint(2, abs(s), probes[name])
                if math.dist(p, probes[name]) <= 1e-3 and gmsh.model.isInside(2, abs(s), uv, parametric=True) > 0:
                    hits.append(abs(s))
            assert len(hits) == 1, (name, hits)
            most = 0.0
            for n in ids:
                p, _ = gmsh.model.getClosestPoint(2, hits[0], nodes[n])
                most = max(most, math.dist(p, nodes[n]))
                nodes[n] = list(p)
            moved[name] = most
    gmsh.finalize()
    return moved


# ---------------------------------------------------------------- the joined mesh


def cap_points(tet_dir, name):
    nodes, _, faces, face_tag = read_msh(tet_dir)
    return [nodes[n] for n in {n for f in faces[face_tag[name]] for n in f}]


def join(out, h, fine_tet):
    nodes, cells, faces, _ = read_msh(out)
    with open(os.path.join(out, "rims.json")) as f:
        rims = json.load(f)
    assert set(cells) == {"Barrel"}, cells.keys()
    # Gmsh's pyramid step can write one tet twice, on top of the tets that already fill that place. Every
    # copy goes: the rest is then conforming (`exterior_faces` and the rim check below hold it to that).
    seen = {}
    for c in cells["Barrel"]:
        seen[frozenset(c)] = seen.get(frozenset(c), 0) + 1
    twice = [k for k, v in seen.items() if v > 1]
    cells["Barrel"] = [c for c in cells["Barrel"] if seen[frozenset(c)] == 1]
    coords, new = [], {}
    used = sorted({n for c in cells["Barrel"] for n in c})
    for n in used:
        new[n] = len(coords)
        coords.append(nodes[n])
    where = {tuple(round(x, 7) for x in coords[i]): i for i in range(len(coords))}
    find = lambda p: where[tuple(round(x, 7) for x in p)]
    for info in rims.values():
        for p in info.get("pyramids", []):
            ids = [find(x) for x in p]
            if det(*[coords[ids[k]] for k in (0, 1, 3, 4)]) < 0:
                ids[1], ids[3] = ids[3], ids[1]
            cells["Barrel"].append([used[i] for i in ids])
    tets = [[new[n] for n in c] for c in cells["Barrel"] if len(c) == 4]
    pyramids = [[new[n] for n in c] for c in cells["Barrel"] if len(c) == 5]
    built, stats = {}, {}
    for lens, info in rims.items():
        if "pyramids" in info:
            contact = [[used[find(x)] for x in p[:4]] for p in info["pyramids"]]
        else:
            contact = [q for s in info["contact"] for q in faces[s]]
        rim_nodes = sorted({new[n] for q in contact for n in q})
        s, m = info["sectors"], info["rows"]
        assert len(contact) == s * m and len(rim_nodes) == s * (m + 1), (len(contact), len(rim_nodes), s, m)
        cx = sum(coords[n][0] for n in rim_nodes) / len(rim_nodes)
        cy = sum(coords[n][1] for n in rim_nodes) / len(rim_nodes)
        a = sum(math.hypot(coords[n][0] - cx, coords[n][1] - cy) for n in rim_nodes) / len(rim_nodes)
        zs = sorted(coords[n][2] for n in rim_nodes)
        zmid = (zs[0] + zs[-1]) / 2
        caps = []
        for side, name in enumerate(LENSES[lens]):
            pts = cap_points(fine_tet, name)
            z0, radius, miss = fit_sphere(pts, cx, cy)
            # The vertex is the pole on the cap's side of the centre; R > 0 curves towards +z.
            zmean = sum(p[2] for p in pts) / len(pts)
            sign = 1.0 if z0 > zmean else -1.0
            caps.append((z0 - sign * radius, sign * radius))
            stats[name] = {"vertex_z": caps[-1][0], "R": caps[-1][1], "fit_miss_um": 1e3 * miss}
        grid = section(caps[0], caps[1], a, m, h)
        seam = max(rim_nodes, key=lambda n: coords[n][0] - cx)
        seam_angle = math.atan2(coords[seam][1] - cy, coords[seam][0] - cx)
        lnodes, hexes, wedges, lfaces, rim, rim_quads, cap = lens_mesh((cx, cy), seam_angle, grid, s)
        unmoved = max(min(math.dist(coords[b], lnodes[i]) for b in rim_nodes) for i in rim)
        stats.setdefault("weld_far_before_cap_move_um", {})[lens] = 1e3 * unmoved
        built[lens] = (lnodes, hexes, wedges, lfaces, rim, rim_quads, cap, rim_nodes, contact, zmid, a, m, s, len(grid[0]) - 1)
    moved = closest_on_caps(out, h, {k: (v[0], v[6]) for k, v in built.items()})
    hexes, wedges, lens_faces, regions_h, regions_w = [], [], {}, [], []
    for lens, (lnodes, lh, lw, lfaces, rim, rim_quads, _, rim_nodes, contact, _, a, m, s, nr) in built.items():
        # The weld: each rim node of the lens takes the nearest barrel contact node, one to one, within the sagitta.
        ids, reach, far = {}, h * h / (8 * a), 0.0
        for n in rim:
            best = min(rim_nodes, key=lambda b: math.dist(coords[b], lnodes[n]))
            far = max(far, math.dist(coords[best], lnodes[n]))
            ids[n] = best
        assert len(set(ids.values())) == len(rim_nodes) == len(rim), "weld not one to one"
        assert far <= reach, (far, reach)
        welded = {frozenset(ids[n] for n in q) for q in rim_quads}
        assert welded == {frozenset(new[n] for n in q) for q in contact}, "rim quads differ"
        for i, p in enumerate(lnodes):
            if i not in ids:
                ids[i] = len(coords)
                coords.append(p)
        hexes += [[ids[n] for n in c] for c in lh]
        wedges += [[ids[n] for n in c] for c in lw]
        regions_h += [lens] * len(lh)
        regions_w += [lens] * len(lw)
        for name, fs in zip(LENSES[lens], lfaces):
            lens_faces[name] = [[ids[n] for n in f] for f in fs]
        stats[lens] = {"sectors": s, "rows": m, "radial": nr, "rim_quads": len(contact), "weld_far_um": 1e3 * far, "reach_um": 1e3 * reach}
    stats["tets_written_twice"] = len(twice)
    stats["cap_nodes_moved_um"] = {k: 1e3 * v for k, v in moved.items()}
    cells = [("Barrel", "DC3D4", c) for c in tets]
    cells += [(r, "DC3D8", c) for r, c in zip(regions_h, hexes)]
    cells += [(r, "DC3D6", c) for r, c in zip(regions_w, wedges)]
    cells += [("Barrel", "PYR", c) for c in pyramids]
    return coords, cells, lens_faces, stats


def tet_only(out):
    nodes, cells, faces, face_tag = read_msh(out)
    used = sorted({n for cs in cells.values() for c in cs for n in c})
    new = {n: i for i, n in enumerate(used)}
    coords = [nodes[n] for n in used]
    all_cells = [(r, "DC3D4", [new[n] for n in c]) for r, cs in cells.items() for c in cs]
    opt = {name: [[new[n] for n in f] for f in faces[face_tag[name]]] for name in FACES}
    return coords, all_cells, opt, {}


# ---------------------------------------------------------------- checks

SIDES = {
    "DC3D4": [(0, 1, 2), (0, 1, 3), (1, 2, 3), (0, 2, 3)],
    "DC3D8": [(0, 1, 2, 3), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)],
    "DC3D6": [(0, 1, 2), (3, 4, 5), (0, 1, 4, 3), (1, 2, 5, 4), (2, 0, 3, 5)],
    "PYR": [(0, 1, 2, 3), (0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)],
}
# Corner frames (node, then its three edge neighbours, right-handed) for the Jacobian's sign.
CORNERS = {
    "DC3D4": [(0, 1, 2, 3)],
    "DC3D8": [(0, 1, 3, 4), (1, 2, 0, 5), (2, 3, 1, 6), (3, 0, 2, 7), (4, 7, 5, 0), (5, 4, 6, 1), (6, 5, 7, 2), (7, 6, 4, 3)],
    "DC3D6": [(0, 1, 2, 3), (1, 2, 0, 4), (2, 0, 1, 5), (3, 5, 4, 0), (4, 3, 5, 1), (5, 4, 3, 2)],
    "PYR": [(0, 1, 3, 4), (1, 2, 0, 4), (2, 3, 1, 4), (3, 0, 2, 4)],
}


def exterior_faces(cells):
    """The faces one cell owns; fails if three share one."""
    count = {}
    for _, kind, c in cells:
        for side in SIDES[kind]:
            key = tuple(sorted(c[i] for i in side))
            count[key] = count.get(key, 0) + 1
    assert max(count.values()) <= 2
    return [k for k, v in count.items() if v == 1]


def same_side(coords, cells):
    """Faces whose two cells lie on the same side of them: cells that overlap."""
    own = {}
    for _, kind, c in cells:
        centre = [sum(coords[n][d] for n in c) / len(c) for d in range(3)]
        for side in SIDES[kind]:
            key = tuple(sorted(c[i] for i in side))
            own.setdefault(key, []).append(det(*[coords[n] for n in key[:3]], centre))
    return sum(len(v) == 2 and v[0] * v[1] > 0 for v in own.values())


def check(coords, cells):
    for _, kind, c in cells:
        for p, a, b, d in CORNERS[kind]:
            v = det(coords[c[p]], coords[c[a]], coords[c[b]], coords[c[d]])
            assert v > 0, (kind, v, [coords[n] for n in c])


def dihedral_min(p):
    """The smallest dihedral angle of a tet, degrees."""
    normals = []
    for i in range(4):
        a, b, c = [p[j] for j in range(4) if j != i]
        n = cross(sub(b, a), sub(c, a))
        if dot(n, sub(p[i], a)) > 0:
            n = [-x for x in n]
        normals.append([x / norm(n) for x in n])
    return min(
        180 - math.degrees(math.acos(max(-1.0, min(1.0, dot(normals[i], normals[j])))))
        for i in range(4)
        for j in range(i + 1, 4)
    )


# ---------------------------------------------------------------- CalculiX


def solve(out, coords, cells, held, split=None, k_all=None):
    """Steady conduction; `held` is node -> T - 293.15. `split` 0 or 1 replaces each pyramid by two DC3D4
    on that base diagonal (a control for the pyramid element's own share)."""
    lines = ["*NODE, NSET=NALL"]
    lines += [f"{i + 1}, {p[0] / 1e3:.12e}, {p[1] / 1e3:.12e}, {p[2] / 1e3:.12e}" for i, p in enumerate(coords)]
    groups, eid = {}, 0
    for region, kind, c in cells:
        ids = [n + 1 for n in c]
        if kind == "PYR" and split is None:
            items = [("DC3D8", ids[:4] + [ids[4]] * 4)]
        elif kind == "PYR":
            b = ids[:4] if split == 0 else ids[1:4] + ids[:1]
            items = [("DC3D4", [b[0], b[1], b[2], ids[4]]), ("DC3D4", [b[0], b[2], b[3], ids[4]])]
        else:
            items = [(kind, ids)]
        for ty, nn in items:
            eid += 1
            groups.setdefault((region.replace(" ", ""), ty), []).append(f"{eid}, " + ", ".join(map(str, nn)))
    for (region, ty), rows in groups.items():
        lines.append(f"*ELEMENT, TYPE={ty}, ELSET={region}")
        lines += rows
    for region, k in K.items():
        k = k_all or k
        r = region.replace(" ", "")
        lines += [f"*MATERIAL, NAME={r}", "*CONDUCTIVITY", f"{k!r}", f"*SOLID SECTION, ELSET={r}, MATERIAL={r}"]
    lines.append("*BOUNDARY")
    lines += [f"{n + 1}, 11, 11, {t:.12e}" for n, t in sorted(held.items())]
    lines += ["*STEP", "*HEAT TRANSFER, STEADY STATE, SOLVER=SPOOLES", "*NODE PRINT, NSET=NALL", "NT", "*END STEP", ""]
    with open(os.path.join(out, "job.inp"), "w") as f:
        f.write("\n".join(lines))
    env = dict(os.environ, OMP_NUM_THREADS="1")
    r = subprocess.run([tool("tools/oracle-calculix/.conda/bin/ccx"), "job"], cwd=out, env=env, capture_output=True, text=True)
    assert r.returncode == 0 and "*ERROR" not in r.stdout, r.stdout[-3000:]
    temp = [None] * len(coords)
    on = False
    with open(os.path.join(out, "job.dat")) as f:
        for line in f:
            w = line.split()
            if not w:
                continue
            if w[0] == "temperatures":
                on = True
            elif on:
                temp[int(w[0]) - 1] = float(w[1])
    assert None not in temp
    return temp


def face_mean(coords, faces, temp):
    """`hex_lenses.rs`'s `node_areas` and `face_mean`: lumped corner areas."""
    area = {}
    tri = lambda a, b, c: norm(cross(sub(coords[b], coords[a]), sub(coords[c], coords[a]))) / 2
    for f in faces:
        share = tri(*f) / 3 if len(f) == 3 else (tri(f[0], f[1], f[2]) + tri(f[0], f[2], f[3])) / 4
        for n in f:
            area[n] = area.get(n, 0.0) + share
    return sum(w * (temp[n] + T0) for n, w in area.items()) / sum(area.values()), sum(area.values())


def one(kind, h, out, netgen, fine_tet):
    start, wall = cpu(), time.time()
    run_gmsh(out, h, kind != "tet", netgen, kind == "own")
    meshed = cpu()
    coords, cells, opt, stats = tet_only(out) if kind == "tet" else join(out, h, fine_tet)
    check(coords, cells)
    outside = exterior_faces(cells)
    stats["faces_with_both_cells_on_one_side"] = same_side(coords, cells)
    built = cpu()

    # Known answer: a linear temperature held on every exterior node comes back at every node.
    linear = lambda p: 0.7 * p[0] - 0.4 * p[1] + 1.1 * p[2]
    skin = {n for f in outside for n in f}
    patch = solve(out, coords, cells, {n: linear(coords[n]) for n in skin}, k_all=1.0)  # one k: linear is exact
    stats["patch"] = {"max_error_K": max(abs(t - linear(p)) for t, p in zip(patch, coords)), "interior_nodes": len(coords) - len(skin)}
    if kind != "tet":
        # Every welded rim quad is interior: no exterior face lies wholly on a contact.
        quads = [f for f in outside if len(f) == 4]
        stats["exterior_quads_not_on_a_cap"] = len(
            [q for q in quads if not any(set(q) <= set(g) for fs in opt.values() for g in fs)]
        )
        assert stats["exterior_quads_not_on_a_cap"] == 0

    zmin = min(p[2] for p in coords)
    held = {n: 0.0 for n, p in enumerate(coords) if p[2] - zmin < 1e-6}
    stats["held_bottom_nodes"] = len(held)
    for name in ("opt:1", "opt:5"):
        for f in opt[name]:
            for n in f:
                held[n] = DT
    before = cpu()
    temp = solve(out, coords, cells, held)
    solve_cpu = cpu() - before
    means = {name: face_mean(coords, opt[name], temp) for name in FACES}

    splits = {}
    if kind != "tet":
        for d in (0, 1):
            t = solve(out, coords, cells, held, split=d)
            splits[d] = {name: face_mean(coords, opt[name], t)[0] for name in FACES}

    angles = [(dihedral_min([coords[n] for n in c]), r, c) for r, k, c in cells if k == "DC3D4" and r == "Barrel"]
    lens_nodes = {n for r, _, c in cells if r != "Barrel" for n in c}
    pyr_nodes = {n for _, k, c in cells if k == "PYR" for n in c}
    count = {}
    for _, k, _ in cells:
        count[k] = count.get(k, 0) + 1
    result = {
        "kind": kind,
        "h": h,
        "netgen": netgen,
        "nodes": len(coords),
        "cells": count,
        "mean": {n: m[0] for n, m in means.items()},
        "area": {n: m[1] for n, m in means.items()},
        "split": splits,
        "volume": {},
        "slivers": {
            "min_deg": min(a for a, _, _ in angles),
            "under_1": sum(a < 1 for a, _, _ in angles),
            "under_5": sum(a < 5 for a, _, _ in angles),
            "under_5_on_a_lens_node": sum(a < 5 and bool(set(c) & lens_nodes) for a, _, c in angles),
            "under_5_on_a_pyramid_node": sum(a < 5 and bool(set(c) & pyr_nodes) for a, _, c in angles),
        },
        "stats": stats,
        "cpu_s": {"gmsh": meshed - start, "mesh_build_python": built - meshed, "ccx_one_solve": solve_cpu, "all": cpu() - start},
        "wall_s": time.time() - wall,
    }
    for region in K:
        v = 0.0
        for r, k, c in cells:
            if r != region:
                continue
            p = [coords[n] for n in c]
            for side in SIDES[k]:
                q = [c[i] for i in side]
                # Outward by the cell's own centroid (convex cells), then the divergence theorem.
                mid = [sum(x[i] for x in p) / len(p) for i in range(3)]
                for t in [q] if len(q) == 3 else [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]:
                    a, b, cc = (coords[n] for n in t)
                    v += abs(det(mid, a, b, cc)) / 6
        result["volume"][region] = v
    with open(os.path.join(out, "result.json"), "w") as f:
        json.dump(result, f, indent=1)
    print(json.dumps(result))


# ---------------------------------------------------------------- report


def report(root):
    load = lambda n: json.load(open(os.path.join(root, n, "result.json")))
    t1, t2 = load("tet1"), load("tet2")
    rows = {}
    for kind, title in (("join", "Gmsh's pyramids"), ("own", "control: pyramids built here")):
        j1, j2 = load(kind + "1"), load(kind + "2")
        print(f"\n{title}\n")
        print("| face | joined H | joined H/2 | all-tet H | all-tet H/2 | Richardson | joined change | all-tet change | band | off | |")
        print("| -- | -- | -- | -- | -- | -- | -- | -- | -- | -- | -- |")
        for f in FACES:
            a, b, c, d = j1["mean"][f], j2["mean"][f], t1["mean"][f], t2["mean"][f]
            rich = d + (d - c) / (2**2 - 1)
            band = 2 * max(abs(b - a), abs(d - c))
            off = abs(b - rich)
            rows[kind, f] = (off, b - rich, band)
            print(
                f"| {f} | {a:.6f} | {b:.6f} | {c:.6f} | {d:.6f} | {rich:.6f} | {b - a:+.2e} | {d - c:+.2e} | {band:.2e} | {off:.2e} |"
                f" {'inside' if off <= band else 'outside'} |"
            )
        print("\nEach pyramid as two DC3D4 on either base diagonal, change of the face mean in K (and joined - Richardson at H/2):")
        for r in (j1, j2):
            for f in ("opt:0", "opt:4"):
                d = ", ".join(f"{r['split'][k][f] - r['mean'][f]:+.2e}" for k in ("0", "1"))
                print(f"  h {r['h']} {f}: {d} (off {rows[kind, f][1]:+.2e})")
    print("\nNetgen-optimised all-tet minus all-tet (what the bad tets are worth):")
    for n in ("1", "2"):
        base, ng = load("tet" + n), load("tet" + n + "ng")
        d = ", ".join(f"{f} {ng['mean'][f] - base['mean'][f]:+.2e}" for f in ("opt:0", "opt:4"))
        print(f"  h {base['h']}: {d}; min dihedral {base['slivers']['min_deg']:.2f} -> {ng['slivers']['min_deg']:.2f}, under 5 deg {base['slivers']['under_5']} -> {ng['slivers']['under_5']}")
    print()
    for n in ("tet1", "tet2", "join1", "join2", "own1", "own2"):
        r = load(n)
        print(n, json.dumps({k: r[k] for k in ("nodes", "cells", "slivers", "cpu_s", "wall_s", "volume")}))
        print(n, json.dumps(r["stats"]))


if __name__ == "__main__":
    if sys.argv[1] == "report":
        report(sys.argv[2])
    else:
        rest = sys.argv[4:]
        ng = "netgen" in rest
        fine = [a for a in rest if a != "netgen"]
        one(sys.argv[1], float(sys.argv[2]), os.path.abspath(sys.argv[3]), ng, os.path.abspath(fine[0]) if fine else None)
