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
