# quad_rims
# A run whose `params.json` has `quad_rims`, `[{"solid", "sectors", "rows"}]`, gets these functions before
# `gmsh.initialize` in its `mesh.py`, and calls to them around `generate(3)`; a run without the setting gets neither, so it
# keeps its script and its id. Each `solid` (a lens, named as a
# `heal.json` solid is) is left out of the mesh. The faces it shares with its one neighbour, a band around its rim, get a
# grid of `sectors` by `rows` quads under the face name `<neighbour>:<solid>`, and behind each quad the neighbour gets one
# pyramid (ADR-0106).
def rim_fail(message):
    print(f"quad_rims: {message}", file=sys.stderr)
    sys.exit(1)


def region_of(volume):
    return gmsh.model.getEntityName(3, volume).rsplit("/", 1)[-1] or f"gmsh:{volume}"


def lay_rims(occ, face_names):
    """Takes each solid of `quad_rims` out of the model and sets its rim's faces to quads; gives one record per solid.
    In `face_names`, the names of the faces that go are removed and the rims' own added."""
    volumes = [tag for _, tag in gmsh.model.getEntities(3)]
    boundary = {v: {abs(t) for _, t in gmsh.model.getBoundary([(3, v)], oriented=False)} for v in volumes}
    wanted = [r["solid"] for r in params["quad_rims"]]
    rims = []
    for rim in params["quad_rims"]:
        name, sectors = rim["solid"], rim["sectors"]
        tags = [v for v in volumes if region_of(v) == name]
        if len(tags) != 1:
            rim_fail(f"solid {name!r} names {len(tags)} solids, want 1")
        (solid,) = tags
        neighbours = [v for v in volumes if v != solid and boundary[v] & boundary[solid]]
        names = [region_of(v) for v in neighbours]
        if len(neighbours) != 1:
            rim_fail(f"solid {name!r} has {len(neighbours)} neighbours {names}, want 1")
        if names[0] in wanted:
            rim_fail(f"solid {name!r} and its neighbour {names[0]!r} are both left out")
        contact = sorted(boundary[solid] & boundary[neighbours[0]])
        edges = {}
        for s in contact:
            edges[s] = {abs(c) for _, c in gmsh.model.getBoundary([(2, s)], oriented=False)}
            if len(edges[s]) != 4:
                rim_fail(f"face {s} of solid {name!r} has {len(edges[s])} edges, want 4")
        # In a band around the rim, the edges between two of its faces cross it and the others run along it.
        uses = [c for s in contact for c in edges[s]]
        across = {c for c in uses if uses.count(c) == 2}
        if any(len(edges[s] & across) != 2 for s in contact):
            rim_fail(f"solid {name!r}: the faces {contact} it shares with {names[0]!r} are not a band around a rim")
        if sectors % len(contact):
            rim_fail(f"solid {name!r}: {sectors} sectors do not divide over its {len(contact)} rim faces")
        face = f"{names[0]}:{name}"
        if face in faces:
            rim_fail(f"faces.json: face {face!r} has the name of the rim of solid {name!r}")
        for named in face_names:
            if named["tag"] in contact:
                rim_fail(f"faces.json: face {named['name']!r} lies on the rim of solid {name!r}")
        rims.append(
            {
                "solid": solid,
                "neighbour": neighbours[0],
                "face": face,
                "faces": contact,
                "others": sorted(boundary[solid] - set(contact)),
                "along": sorted(set(uses) - across),
                "across": sorted(across),
                "points": sectors // len(contact) + 1,
                "rows": rim["rows"],
                "centre": occ.getCenterOfMass(3, solid),
            }
        )
    occ.remove([(3, r["solid"]) for r in rims])
    occ.synchronize()
    others = [s for r in rims for s in r["others"]]
    occ.remove([(2, s) for s in others], recursive=True)
    occ.synchronize()
    face_names[:] = [f for f in face_names if f["tag"] not in others]
    for r in rims:
        for c in r["along"]:
            gmsh.model.mesh.setTransfiniteCurve(c, r["points"])
        for c in r["across"]:
            gmsh.model.mesh.setTransfiniteCurve(c, r["rows"] + 1)
        for s in r["faces"]:
            gmsh.model.mesh.setTransfiniteSurface(s)
            gmsh.model.mesh.setRecombine(2, s)
            face_names.append({"dim": 2, "tag": s, "name": r["face"]})
    return rims


def stand_pyramids(rims):
    """Meshes the surfaces, and puts in place of each rim quad the four triangles of a pyramid on it, for `generate(3)`
    to mesh the tets against. The apex is half the quad's size out from the solid that was left out. Gmsh's own
    pyramids leave overlapping tets (CR #3613)."""
    # Linear here: `generate(3)` gives the mid-edge nodes their order.
    gmsh.option.setNumber("Mesh.ElementOrder", 1)
    gmsh.model.mesh.generate(2)
    gmsh.option.setNumber("Mesh.ElementOrder", params.get("order", 1))
    # The pyramids are kept by node tag over `generate(3)`, which would else renumber the nodes.
    gmsh.option.setNumber("Mesh.Renumber", 0)
    tags, xyz, _ = gmsh.model.mesh.getNodes()
    at = {t: list(xyz[3 * k : 3 * k + 3]) for k, t in enumerate(tags)}
    apex = gmsh.model.mesh.getMaxNodeTag()
    for r in rims:
        r["cells"] = {}
        for s in r["faces"]:
            types, _, nodes = gmsh.model.mesh.getElements(2, s)
            if list(types) != [3]:
                rim_fail(f"face {s} did not mesh in quads only")
            quads = [list(nodes[0][k : k + 4]) for k in range(0, len(nodes[0]), 4)]
            apexes, points, triangles, pyramids = [], [], [], []
            for q in quads:
                p = [at[n] for n in q]
                middle = [sum(c) / 4 for c in zip(*p)]
                u = [p[2][d] - p[0][d] for d in range(3)]
                v = [p[3][d] - p[1][d] for d in range(3)]
                normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
                # A pyramid's base is wound counter-clockwise seen from its apex.
                if sum(normal[d] * (middle[d] - r["centre"][d]) for d in range(3)) < 0:
                    q, normal = q[::-1], [-c for c in normal]
                size = math.sqrt(math.dist(p[0], p[1]) * math.dist(p[1], p[2]))
                out = size / 2 / math.hypot(*normal)
                apex += 1
                apexes.append(apex)
                points += [middle[d] + out * normal[d] for d in range(3)]
                for k in range(4):
                    triangles += [q[k], q[(k + 1) % 4], apex]
                pyramids.append(q + [apex])
            gmsh.model.mesh.removeElements(2, s)
            gmsh.model.mesh.addNodes(2, s, apexes, points)
            gmsh.model.mesh.addElementsByType(s, 2, [], triangles)
            r["cells"][s] = pyramids


def add_pyramids(rims):
    """After `generate(3)`: the pyramids go into the neighbour's volume, and on the rim their sides' triangles give way
    to the quads again."""
    for r in rims:
        for s, pyramids in r["cells"].items():
            gmsh.model.mesh.removeElements(2, s)
            gmsh.model.mesh.addElementsByType(s, 3, [], [n for p in pyramids for n in p[:4]])
            gmsh.model.mesh.addElementsByType(r["neighbour"], 7, [], [n for p in pyramids for n in p])
