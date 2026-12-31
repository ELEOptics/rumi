"""rumi-mesh-gmsh's Gmsh driver (protocol v7, agent_docs/oracles/gmsh.md). Run as `python3 -I mesh.py` in a
rumi-jobs run directory holding `input.step`, `params.json` and, optionally, `faces.json` and `heal.json`; writes
`mesh.msh` and `names.json`.

`heal.json` (`{"drop": [solid, ...], "cut": [[object, tool], ...]}`, a solid named by the last `/` component of
its Gmsh name) is applied first, after the tolerance step (every run: `Geometry.ToleranceBoolean` from
`params["boolean_tolerance_mm"]`, then every curve with no surface removed): each `drop` solid goes with its surfaces and curves recursively, then every
curve with no surface; each `cut` object is cut by its tool (kept) and the result takes the object's name.
A solid that is unknown, or named twice by the STEP or in `drop`, a cut solid that is dropped or cut by itself,
a cut that consumes its object, or one that splits it when a later pair uses it again, fails the run with a
`heal.json:` line naming it.

Every run, with or without `heal.json`, calls `removeDuplicateNodes()` after `generate(3)`: it merges the
coincident nodes (the seams `fragment` and the cut leave).

Every solid is fragmented against the others, so bonded parts share one conformal mesh and their touching
faces become one interior surface. `faces.json` maps a face name to a point `[x, y, z]` (mm) on it; each
name must appear once, its point be three finite numbers a double can hold and lie, within `params["probe_mm"]`, on exactly one surface after
fragmenting, and not equal `gmsh:<tag>` of any other surface, interior ones included, or the run fails
naming the face. `names.json` lists every named volume (Gmsh's raw
`getEntityName`, which the Rust reader turns into a region) and every mapped surface (the map name).
"""

import json
import math
import os
import sys

import gmsh


def record_pairs(pairs):
    """`object_pairs_hook` for `faces.json`: records each object's pairs. The decoder calls it innermost
    first, so for a top-level object its last call holds the top-level pairs, the face names (#152)."""
    last_pairs[:] = pairs
    return dict(pairs)


def nested_deeper_than(value, limit):
    """True when `value` nests lists and objects more than `limit` deep. A loop, so no depth can exhaust the stack."""
    level = [value]
    for _ in range(limit):
        containers = [v for v in level if isinstance(v, (list, dict))]
        if not containers:
            return False
        level = [c for v in containers for c in (v.values() if isinstance(v, dict) else v)]
    return any(isinstance(v, (list, dict)) for v in level)


def too_long(name):
    """What is wrong with `name` when `json.load` raises a plain `ValueError`: Python reads no whole number of more digits
    than this (3.11 and later, and the later patch releases of some older versions)."""
    return f"{name}: a whole number has more than {sys.get_int_max_str_digits()} digits, the most that Python reads"


last_pairs = []
with open("params.json", encoding="utf-8") as f:
    params = json.load(f)
faces = {}
if os.path.exists("faces.json"):
    # UTF-8 whatever the locale (#159): a locale decode would silently mangle a face name.
    with open("faces.json", encoding="utf-8") as f:
        try:
            faces = json.load(f, object_pairs_hook=record_pairs)
            # Python 3.14 and later read any depth that older versions refuse, so the depth is checked here for every
            # version. A map of points is 2 deep.
            if nested_deeper_than(faces, 100):
                raise RecursionError("nested more than 100 deep")
        # RecursionError: nesting past Python's recursion limit (#160).
        except (json.JSONDecodeError, UnicodeDecodeError, RecursionError) as e:
            print(f"faces.json: not JSON: {e}", file=sys.stderr)
            sys.exit(1)
        except ValueError:
            print(too_long("faces.json"), file=sys.stderr)
            sys.exit(1)
if not isinstance(faces, dict):
    print("faces.json: want an object from face name to [x, y, z] mm", file=sys.stderr)
    sys.exit(1)
# A repeated name fails the run (JSON keeps only the last). Only top-level keys are names: a repeated key
# inside a value is not a face, and the point check below rejects that value.
seen = set()
for name, _ in last_pairs:
    if name in seen:
        print(f"faces.json: face {name!r} given twice", file=sys.stderr)
        sys.exit(1)
    seen.add(name)


def finite_number(c):
    # `bool` is an `int` in Python, so exclude it; Python's `json` reads `NaN` and `Infinity` as
    # floats, so require finite; it reads a long integer literal as an `int` too large for a float,
    # on which `math.isfinite` raises `OverflowError`, so such an `int` counts only if `float` takes it.
    if isinstance(c, bool):
        return False
    if isinstance(c, int):
        try:
            float(c)
        except OverflowError:
            return False
        return True
    return isinstance(c, float) and math.isfinite(c)


for name, point in faces.items():
    # Gmsh's own error for a bad point names no face.
    if not (isinstance(point, list) and len(point) == 3 and all(finite_number(c) for c in point)):
        print(f"faces.json: face {name!r} wants [x, y, z] mm, got {point!r}", file=sys.stderr)
        sys.exit(1)


def on_surface(tag, point):
    """True when `point` is within `probe_mm` of surface `tag`, inside its trimmed face."""
    closest, uv = gmsh.model.getClosestPoint(2, tag, point)
    # Not `(c - p) ** 2`: float `**` raises `OverflowError` for a large finite point; `math.dist` does not.
    distance = math.dist(closest, point)
    # The projection is onto the untrimmed surface: check it lies on this face, not a coplanar neighbour.
    return distance <= params["probe_mm"] and gmsh.model.isInside(2, tag, uv, parametric=True) > 0


def heal_fail(message):
    print(f"heal.json: {message}", file=sys.stderr)
    sys.exit(1)


def load_heal():
    """The parsed `heal.json` as (drop names, cut pairs), or `None` when there is none."""
    if not os.path.exists("heal.json"):
        return None
    with open("heal.json", encoding="utf-8") as f:
        try:
            heal = json.load(f)
        except (json.JSONDecodeError, UnicodeDecodeError, RecursionError) as e:
            heal_fail(f"not JSON: {e}")
        except ValueError:
            print(too_long("heal.json"), file=sys.stderr)
            sys.exit(1)
    if not isinstance(heal, dict) or not set(heal) <= {"drop", "cut"}:
        heal_fail('want an object with "drop" and "cut" only')
    drop = heal.get("drop", [])
    cut = heal.get("cut", [])
    if not (isinstance(drop, list) and all(isinstance(n, str) for n in drop)):
        heal_fail('"drop" wants a list of solid names')
    if not (
        isinstance(cut, list)
        and all(isinstance(p, list) and len(p) == 2 and all(isinstance(n, str) for n in p) for p in cut)
    ):
        heal_fail('"cut" wants a list of [object, tool] solid names')
    for name in {n for n in drop if drop.count(n) > 1}:
        heal_fail(f"solid {name!r} dropped twice")
    for obj, tool in cut:
        for name in (obj, tool):
            if name in drop:
                heal_fail(f"solid {name!r} is cut and dropped")
        if obj == tool:
            heal_fail(f"solid {obj!r} is cut by itself")
    return drop, [tuple(p) for p in cut]


def solid_tags(name):
    """The tags of the volumes whose Gmsh name's last `/` component is `name`; exactly one, or the run fails."""
    tags = [
        tag
        for _, tag in gmsh.model.getEntities(3)
        if gmsh.model.getEntityName(3, tag).rsplit("/", 1)[-1] == name
    ]
    if not tags:
        heal_fail(f"unknown solid {name!r}")
    if len(tags) > 1:
        heal_fail(f"solid {name!r} names {len(tags)} solids {tags}, want 1")
    return tags


def remove_free_curves(occ):
    """Removes every curve with no adjacent surface: free sketch curves in the STEP would stay in the mesh."""
    loose = [
        (1, tag)
        for _, tag in gmsh.model.getEntities(1)
        if not len(gmsh.model.getAdjacencies(1, tag)[0])
    ]
    occ.remove(loose)
    occ.synchronize()


def heal(occ):
    """Applies `heal.json`: drops, then cuts, each result named for its object."""
    healed = load_heal()
    if healed is None:
        return
    drop, cut = healed
    for name in drop:
        tags = solid_tags(name)
        # A removed volume keeps its name on its tag, and a later `fragment` reuses the tag (CR #672).
        for tag in tags:
            gmsh.model.setEntityName(3, tag, "")
        occ.remove([(3, tag) for tag in tags], recursive=True)
    occ.synchronize()
    # The drops can leave curves with no surface.
    remove_free_curves(occ)
    for i, (obj, tool) in enumerate(cut):
        (obj_tag,) = solid_tags(obj)
        (tool_tag,) = solid_tags(tool)
        raw = gmsh.model.getEntityName(3, obj_tag)
        result, _ = occ.cut([(3, obj_tag)], [(3, tool_tag)], removeTool=False)
        occ.synchronize()
        # Known here, not when the object is next looked up, where the map or the STEP would take the blame.
        if not result:
            heal_fail(f"cutting solid {obj!r} by {tool!r} consumes it")
        if len(result) > 1 and any(obj in pair for pair in cut[i + 1 :]):
            heal_fail(f"cutting solid {obj!r} by {tool!r} splits it into {len(result)} solids, and it is used again")
        # A removed volume keeps its name on its tag, and a later `fragment` reuses the tag (CR #672, #682).
        gmsh.model.setEntityName(3, obj_tag, "")
        for _, tag in result:
            gmsh.model.setEntityName(3, tag, raw)


gmsh.initialize(["gmsh"], readConfigFiles=False)
try:
    gmsh.option.setNumber("General.Terminal", 0)
    gmsh.option.setNumber("Mesh.MeshSizeMax", params["mesh_size_mm"])
    gmsh.option.setNumber("Mesh.MshFileVersion", 4.1)
    gmsh.option.setNumber("Mesh.SaveAll", 1)
    # `"order": 2` (absent for linear) makes Tet10: Gmsh puts the mid-edge nodes on the CAD geometry.
    if params.get("order") == 2:
        gmsh.option.setNumber("Mesh.ElementOrder", 2)
    gmsh.merge("input.step")
    occ = gmsh.model.occ
    # The import's boolean tolerance (`params.json`, protocol v7): the exported solids overlap or miss by
    # micrometres, and `fragment` and `cut` below treat entities closer than this as one.
    gmsh.option.setNumber("Geometry.ToleranceBoolean", params["boolean_tolerance_mm"])
    remove_free_curves(occ)
    heal(occ)
    volumes = occ.getEntities(3)
    if len(volumes) > 1:
        occ.fragment(volumes[:1], volumes[1:])
        occ.synchronize()
    surfaces = [tag for _, tag in gmsh.model.getEntities(2)]
    face_names = []
    for name, point in faces.items():
        hits = [tag for tag in surfaces if on_surface(tag, point)]
        if len(hits) != 1:
            print(
                f"faces.json: face {name!r} at {point} mm lies on {len(hits)} surfaces {hits}, want 1",
                file=sys.stderr,
            )
            sys.exit(1)
        # Checked here, where interior surfaces are still known: the client sees only boundary tags.
        clash = [tag for tag in surfaces if tag != hits[0] and name == f"gmsh:{tag}"]
        if clash:
            print(
                f"faces.json: face {name!r} at {point} mm has the tag of surface {clash[0]}",
                file=sys.stderr,
            )
            sys.exit(1)
        face_names.append({"dim": 2, "tag": hits[0], "name": name})
    gmsh.model.mesh.generate(3)
    # `fragment` (and a `heal.json` cut) leaves each seam as duplicate nodes, one per side: merge them on
    # every run (#671, #686).
    gmsh.model.mesh.removeDuplicateNodes()
    gmsh.write("mesh.msh")
    names = [
        {"dim": 3, "tag": tag, "name": name}
        for _, tag in gmsh.model.getEntities(3)
        if (name := gmsh.model.getEntityName(3, tag))
    ] + face_names
    with open("names.json", "w", encoding="utf-8") as f:
        json.dump(names, f, indent=1)
        f.write("\n")
finally:
    gmsh.finalize()
# quad_rims
# Not part of a run's script as it stands here. The client cuts the file at the line above; a run whose `params.json` has
# `quad_rims`, `[{"solid", "sectors", "rows"}]`, gets the functions below before `gmsh.initialize` and calls to them
# around `generate(3)`, so a run without the setting keeps its script and its id. Each `solid` (a lens, named as a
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
