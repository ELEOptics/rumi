#!/usr/bin/env python3
"""Record Onshape's tessellation of the fixture STEPs as goldens for plan #1077's O4 (E3-11).

Imports each fixtures/step/*.step into a scratch Onshape document exactly as mass.py does (its helpers are
imported, not copied), reads `GET .../partstudios/d/{did}/w/{wid}/e/{eid}/tessellatedfaces` at rumi's default
chord and angle (spec E4-05, "Onshape tolerance mapping"), and writes <dir>/<stem>.tess.json (--out, default fixtures/step):
{"document", "workspace", "microversion", "elements", "parts": [{"name", "part_id", "vertices" (mm), "triangles", "face_ids"}]}.
Reply schema and query parameters: Onshape's OpenAPI document, https://cad.onshape.com/api/openapi (version
1.222.91980, read 2026-10-26), operation `getPartStudioFaces` (`GET /partstudios/d/{did}/{wvm}/{wvmid}/e/{eid}/
tessellatedfaces`, "Coordinates are in meters (m)"): query `chordTolerance` and `angleTolerance` (number, double),
`maxFacetWidth`, `partId`, `faceId`, `outputIndexTable` ...; reply BTExportTessellatedFacesResponse ->
BTExportTessellatedFacesBody -> BTExportTessellatedFacesFace -> BTExportTessellatedFacesFacet -> BTVector3d.
The tolerances' units are not stated there (spec E4-05 pins them from the sphere). The document's server is
`/api/v17`; the request pins mass.py's v9, which #1095's live run (2026-10-26) confirmed serves this endpoint.
Refuses, writing nothing for that run, when the sphere's facet vertices are off r = 10 mm or its facets' sag
exceeds 1.5 chords, or when no sphere fixture is listed. Standard library only. Run from anywhere:
python3 -I tools/oracle-onshape/tess.py --out "$(mktemp -d)"
Only `--out <dir>` is accepted (default fixtures/step; any other argument, --help included, prints usage and exits 2
with no Onshape call). It refuses, before any Onshape call, when --out is not a directory, sits under a non-directory, or is a dangling
symlink, and when a target <stem>.tess.json exists in the directory.
"""

import importlib.util
import json
import math
import pathlib
import re
import sys
import urllib.parse


def _load_mass():
    """mass.py from this file's directory: `python3 -I` leaves that directory off sys.path. A `mass` already
    imported (the unit tests') is reused, so both names share one module."""
    if "mass" in sys.modules:
        return sys.modules["mass"]
    spec = importlib.util.spec_from_file_location("mass", pathlib.Path(__file__).resolve().with_name("mass.py"))
    module = importlib.util.module_from_spec(spec)
    sys.modules["mass"] = module
    spec.loader.exec_module(module)
    return module


mass = _load_mass()

ROOT = mass.ROOT
Refusal = mass.Refusal
M_TO_MM = mass.M_TO_MM
# Distances in the tessellation checks are mm. COINCIDENT (rumi-core, read by coincident_mm) times the
# sphere's radius 10 mm bounds how far a facet vertex may sit off the surface; the factor 1.5 is the spec's
# slack on the chord.
SPHERE_RADIUS_MM = 10.0
SAG_SLACK = 1.5


def golden_tolerances(root=ROOT):
    """(chord mm, angle rad) read from rumi-core's MESH_CHORD and MESH_ANGLE, so the golden follows the default."""
    text = (pathlib.Path(root) / "crates/rumi-core/src/tolerance.rs").read_text()
    chord = re.search(r"pub const MESH_CHORD: DistTol = DistTol\(Length::new\(([0-9.e-]+)\)\)", text)
    angle = re.search(r"pub const MESH_ANGLE: AngTol = AngTol\(([0-9.e-]+)\)", text)
    if not chord or not angle:
        raise Refusal("MESH_CHORD or MESH_ANGLE not found in tolerance.rs")
    return float(chord.group(1)), float(angle.group(1))


def coincident_mm(root=ROOT):
    """rumi-core's COINCIDENT in mm, read from tolerance.rs the way golden_tolerances reads the chord."""
    text = (pathlib.Path(root) / "crates/rumi-core/src/tolerance.rs").read_text()
    m = re.search(r"pub const COINCIDENT: DistTol = DistTol\(Length::new\(([0-9.e-]+)\)\)", text)
    if not m:
        raise Refusal("COINCIDENT not found in tolerance.rs")
    return float(m.group(1))


def tessellation_path(did, wid, eid, chord_mm, angle_rad):
    """The request: the spec sends chordTolerance in meters, angleTolerance in rad, maxFacetWidth unset."""
    query = urllib.parse.urlencode(
        {"chordTolerance": repr(chord_mm / M_TO_MM), "angleTolerance": repr(angle_rad)}
    )
    return f"{mass.V_PARTSTUDIOS}/partstudios/d/{did}/w/{wid}/e/{eid}/tessellatedfaces?{query}"


def part_tessellations(reply, parts, products):
    """Per-part records in mm from a tessellatedfaces reply (SI, m).

    Schema, from the OpenAPI document (see the module docstring): the reply is BTExportTessellatedFacesResponse
    with `bodies`; each body is BTExportTessellatedFacesBody (`id`, `name`, `bodyType`, `faces`); each face is
    BTExportTessellatedFacesFace (`id`, `facets`); each facet is BTExportTessellatedFacesFacet, whose `vertices`
    are BTVector3d objects {x, y, z}. The document does not explain the facet's `vertices` or the `outputIndexTable` flag (which would give
    `indices` into the body's `facetPoints` instead), nor a body's `id`; #1095's live run (2026-10-26) confirmed
    that facets carry three `vertices` (a facet without is refused) and that a body's `id` is the part id. Vertices are merged by exact coordinates.
    """
    names = {p["partId"]: p["name"] for p in mass.name_lone_part(parts, products)}
    out = []
    if not isinstance(reply, dict) or "bodies" not in reply:
        raise Refusal("tessellatedfaces reply is not an object with `bodies`")
    for body in reply["bodies"]:
        pid = body.get("id")
        if pid not in names or body.get("bodyType", "SOLID") != "SOLID":
            continue  # a wire or other body that is not a listed solid
        if names[pid] not in products:
            raise Refusal(f"part name {names[pid]!r} is not a STEP product name {sorted(products)}")
        index, vertices, triangles, face_ids = {}, [], [], []
        for face in body["faces"]:
            for facet in face["facets"]:
                if len(facet.get("vertices", ())) != 3:
                    raise Refusal(f"face {face['id']!r}: a facet without three vertices (outputIndexTable?)")
                tri = []
                for v in facet["vertices"]:
                    p = (v["x"] * M_TO_MM, v["y"] * M_TO_MM, v["z"] * M_TO_MM)
                    if p not in index:
                        index[p] = len(vertices)
                        vertices.append(list(p))
                    tri.append(index[p])
                triangles.append(tri)
                face_ids.append(face["id"])
        out.append(
            {"name": names[pid], "part_id": pid, "vertices": vertices, "triangles": triangles, "face_ids": face_ids}
        )
    if not out:
        raise Refusal("no solid in the tessellation reply")
    return out


def microversion(mass_reply):
    """The document microversion of a massproperties reply, top level `microversionId` as mass.py reads it."""
    mv = mass_reply.get("microversionId")
    if not mv:
        raise Refusal("the massproperties reply has no microversionId")
    return mv


def _sub(a, b):
    return [x - y for x, y in zip(a, b)]


def _cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def check_sphere(records, chord_mm, coincident=None):
    """The sphere's facets must be on r = 10 mm (within COINCIDENT * 10) and sag at most chord * 1.5.

    The sag of a facet inscribed in a sphere about the origin (the closed-form centroid) is R minus the distance
    from the origin to the facet's plane. A tolerance read in the wrong unit fails one of the two checks.
    `coincident` defaults to rumi-core's COINCIDENT."""
    if coincident is None:
        coincident = coincident_mm()
    if len(records) != 1:
        raise Refusal(f"sphere: expected 1 part, got {len(records)}")
    rec = records[0]
    for v in rec["vertices"]:
        off = abs(math.sqrt(sum(c * c for c in v)) - SPHERE_RADIUS_MM)
        if off > coincident * SPHERE_RADIUS_MM:
            raise Refusal(f"sphere: a facet vertex is {off} mm off r = 10 mm")
    worst = 0.0
    for i, j, k in rec["triangles"]:
        a, b, c = (rec["vertices"][n] for n in (i, j, k))
        n = _cross(_sub(b, a), _sub(c, a))
        norm = math.sqrt(sum(x * x for x in n))
        if norm == 0.0:
            continue
        dist = abs(sum(x * y for x, y in zip(n, a))) / norm
        worst = max(worst, SPHERE_RADIUS_MM - dist)
    if worst > chord_mm * SAG_SLACK:
        raise Refusal(f"sphere: facet sag {worst} mm exceeds {SAG_SLACK} x chord {chord_mm} mm")


USAGE = "usage: python3 -I tools/oracle-onshape/tess.py [--out <dir>]  (default <dir>: fixtures/step)"


def parse_args(argv):
    """The `--out <dir>` path, or None for the default; anything else is a ValueError (usage), --help included."""
    if argv == []:
        return None
    if len(argv) == 2 and argv[0] == "--out":
        return pathlib.Path(argv[1])
    raise ValueError(USAGE)


def run(environ=None, root=ROOT, out=None):
    import os

    environ = os.environ if environ is None else environ
    mass.require_env_ignored(root)
    chord_mm, angle_rad = golden_tolerances(root)
    coincident = coincident_mm(root)
    step_paths = sorted((pathlib.Path(root) / "fixtures" / "step").glob("*.step"))
    if not any(p.stem == "sphere" for p in step_paths):
        raise Refusal("fixtures/step has no sphere.step: the unit check would be skipped")
    out = pathlib.Path(root) / "fixtures" / "step" if out is None else pathlib.Path(out)
    if out.exists() and not out.is_dir():
        raise Refusal(f"{out} exists and is not a directory: pass --out <empty dir>")
    # A dangling symlink is not exists() but is a path mkdir cannot create.
    nearest = next((a for a in (out, *out.parents) if a.exists() or a.is_symlink()), None)
    if nearest is not None and not nearest.is_dir():
        raise Refusal(f"{nearest} is not a directory, so {out} cannot be created: pass --out <empty dir>")
    # Before any Onshape call: a committed golden is never overwritten.
    for step_path in step_paths:
        target = out / (step_path.stem + ".tess.json")
        if target.exists():
            raise Refusal(f"{target} already exists: pass --out <empty dir>")
    client = mass.Client(mass.load_keys(environ, root))
    written = {}
    for step_path in step_paths:
        products = mass.step_products(step_path.read_text(errors="replace"))
        did, wid, eids = mass.import_fixture(client, step_path)
        records = []
        mv = None
        for eid in eids:
            parts = mass.solid_parts(client.json("GET", f"{mass.V_PARTS}/parts/d/{did}/w/{wid}/e/{eid}"))
            bodies = client.json("GET", tessellation_path(did, wid, eid, chord_mm, angle_rad))
            records += part_tessellations(bodies, parts, products)
            # The same call mass.py makes; only its top-level microversionId is read.
            mv = mv or microversion(
                client.json(
                    "GET", f"{mass.V_PARTSTUDIOS}/partstudios/d/{did}/w/{wid}/e/{eid}/massproperties?massAsGroup=false"
                )
            )
        if step_path.stem == "sphere":
            check_sphere(records, chord_mm, coincident)
        written[out / (step_path.stem + ".tess.json")] = {
            "document": did,
            "workspace": wid,
            "microversion": mv,
            "elements": eids,
            "chord_mm": chord_mm,
            "angle_rad": angle_rad,
            "parts": records,
        }
    # Write only after every fixture passed, so a refusal leaves no half-recorded golden set.
    out.mkdir(parents=True, exist_ok=True)
    for path, doc in written.items():
        path.write_text(json.dumps(doc, separators=(",", ":")) + "\n")
    return sorted(p.name for p in written)


def main(argv=None):
    try:
        out = parse_args(sys.argv[1:] if argv is None else argv)
    except ValueError as e:
        print(e, file=sys.stderr)
        return 2
    try:
        names = run(out=out)
    except Refusal as e:
        print(f"tess.py: {e}", file=sys.stderr)
        return 1
    print("\n".join(names))
    return 0


if __name__ == "__main__":
    sys.exit(main())
