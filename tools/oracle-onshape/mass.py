#!/usr/bin/env python3
"""Read Onshape mass properties of the fixture STEPs through the REST API (CR #1025).

Imports each fixtures/step/*.step into a scratch Onshape document, reads every part's volume, area and
centroid, and prints the comment for plan issue #965 (JSON per fixture, mm units, keyed by STEP product
name). Exits non-zero, printing nothing to post, if a translation fails, a part name is not a STEP product
name, or `bar` or `sphere` misses its closed form. Standard library only; the keys are never printed.
Run from anywhere: python3 -I tools/oracle-onshape/mass.py
"""

import base64
import json
import math
import os
import pathlib
import re
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

ROOT = pathlib.Path(__file__).resolve().parents[2]
BASE = "https://cad.onshape.com"
# The docs show only versioned paths (onshape-public.github.io/docs); whether unversioned /api/... works is
# not documented, so each call pins the version its docs page shows.
V_DOCUMENTS = "/api/v10"
V_TRANSLATIONS = "/api/v6"
V_PARTSTUDIOS = "/api/v9"
V_METADATA = "/api/v10"
V_PARTS = "/api/v9"  # unverified: the parts page was not read; v9 is the neighbouring documented version
KEYS = ("ONSHAPE_ACCESS_KEY", "ONSHAPE_SECRET_KEY")
# Onshape returns SI (m, m^2, m^3); the fixtures and rumi are in mm.
M_TO_MM = 1000.0
# Relative miss allowed against bar's and sphere's closed forms (issue #1026): Onshape returns about 6+
# digits, so a miss above 1e-6 means a wrong unit, part or import, not rounding.
CLOSED_FORM_REL_TOL = 1e-6
POLL_SECONDS = 2.0
POLL_LIMIT_SECONDS = 300.0

CLOSED_FORMS = {
    "bar": {"volume_mm3": 10000.0, "area_mm2": 4200.0, "centroid_mm": (5.0, 5.0, 50.0)},
    "sphere": {
        "volume_mm3": 4.0 / 3.0 * math.pi * 10.0**3,
        "area_mm2": 4.0 * math.pi * 10.0**2,
        "centroid_mm": (0.0, 0.0, 0.0),
    },
}


class Refusal(Exception):
    """A reason to stop with nothing to post."""


def parse_dotenv(text):
    """KEY=value lines; blank lines and # comments skipped; optional `export ` and quotes. Never executed."""
    out = {}
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, value = line.split("=", 1)
        key = key.strip().removeprefix("export ").strip()
        value = value.strip()
        if len(value) >= 2 and value[0] == value[-1] and value[0] in "'\"":
            value = value[1:-1]
        out[key] = value
    return out


def load_keys(environ, root):
    """The two keys, the environment taking precedence over `<root>/.env`."""
    dotenv_path = pathlib.Path(root) / ".env"
    dotenv = parse_dotenv(dotenv_path.read_text()) if dotenv_path.is_file() else {}
    keys = {k: environ.get(k) or dotenv.get(k) for k in KEYS}
    missing = [k for k, v in keys.items() if not v]
    if missing:
        raise Refusal("missing " + ", ".join(missing) + " (environment or repo-root .env)")
    return keys


def require_env_ignored(root):
    """Refuse unless git ignores `<root>/.env`, so the keys cannot be committed."""
    r = subprocess.run(["git", "check-ignore", "-q", ".env"], cwd=root, capture_output=True)
    if r.returncode != 0:
        raise Refusal(".env is not git-ignored in this clone: refusing to run")


def step_products(step_text):
    """The PRODUCT names of a STEP file."""
    return set(re.findall(r"=\s*PRODUCT\(\s*'([^']*)'", step_text))


def part_record(part_name, body, products):
    """One part's mm-unit record from an Onshape mass-property body (SI).

    volume and periphery are [value, lo, hi] (documented). centroid is 9 numbers whose layout the docs do not
    give: we assume [x, y, z] of the value first (then lo, hi triples). Unverified against a live response;
    bar's closed form guards it (a x/y/z-per-triple layout reads (5, 5, 5) mm for bar and is refused).
    """
    if part_name not in products:
        raise Refusal(f"part name {part_name!r} is not a STEP product name {sorted(products)}")
    c = body["centroid"]
    return {
        "name": part_name,
        "volume_mm3": body["volume"][0] * M_TO_MM**3,
        "area_mm2": body["periphery"][0] * M_TO_MM**2,
        "centroid_mm": [c[0] * M_TO_MM, c[1] * M_TO_MM, c[2] * M_TO_MM],
    }


def new_part_studios(before, after):
    """Ids of Part Studios in `after` (the elements listing) that are not in `before`: the imported ones.

    Skips the empty default Part Studio a new document already has. Imports leave `resultElementIds` null
    (documented), so the element listing is the way to find them.
    """
    old = {e["id"] for e in before}
    return [e["id"] for e in after if e.get("elementType") == "PARTSTUDIO" and e["id"] not in old]


def solid_parts(parts):
    """The solids of a parts listing. A STEP can also import curves (`bodyType` wire; seen live in the Cooke
    triplet), which have no volume, area or mass and are not STEP products with mass properties."""
    return [p for p in parts if p.get("bodyType") == "solid"]


def name_lone_part(parts, products):
    """A STEP with one product and one imported solid names it by that product. Onshape ignores the product
    name of an unnamed solid and calls the part "Part 1" (seen live on bar, whose only product is the Open
    CASCADE translator default); with several parts the names must match as they are."""
    if len(parts) == 1 and len(products) == 1 and parts[0]["name"] not in products:
        return [dict(parts[0], name=next(iter(products)))]
    return parts


def require_mass(mass, parts):
    """Refuse a massproperties reply where a listed solid has no mass: Onshape zeroes its centroid then."""
    for p in parts:
        if not mass["bodies"].get(p["partId"], {}).get("hasMass"):
            raise Refusal(f"part {p['name']!r}: hasMass is false (no material), so its centroid is not valid")


def part_records(parts, mass, products):
    """Records for every part, in the order Onshape lists them. `mass` is the massproperties response."""
    bodies = mass["bodies"]
    out = []
    for p in parts:
        if p["partId"] not in bodies:
            raise Refusal(f"no mass properties for part {p['name']!r}")
        out.append(part_record(p["name"], bodies[p["partId"]], products))
    return out


def check_closed_form(stem, records):
    """bar and sphere must match their closed forms within CLOSED_FORM_REL_TOL; other stems pass."""
    want = CLOSED_FORMS.get(stem)
    if want is None:
        return
    if len(records) != 1:
        raise Refusal(f"{stem}: expected 1 part, got {len(records)}")
    got = records[0]

    def miss(a, b, scale):
        return abs(a - b) / scale

    for key in ("volume_mm3", "area_mm2"):
        if miss(got[key], want[key], want[key]) > CLOSED_FORM_REL_TOL:
            raise Refusal(f"{stem}: {key} {got[key]!r} misses closed form {want[key]!r}")
    # Centroid relative to the part's length scale (a centroid at 0 has no relative error of its own).
    scale = math.sqrt(sum(x * x for x in want["centroid_mm"])) or math.cbrt(want["volume_mm3"])
    for g, w in zip(got["centroid_mm"], want["centroid_mm"]):
        if miss(g, w, scale) > CLOSED_FORM_REL_TOL:
            raise Refusal(f"{stem}: centroid_mm {got['centroid_mm']!r} misses closed form {want['centroid_mm']!r}")


def format_comment(results):
    """The comment for plan issue #965. `results`: list of dicts with stem, document, workspace, microversion, parts."""
    lines = [
        "Onshape mass properties of the fixture STEPs, read through the API by `tools/oracle-onshape/mass.py`",
        "(SI converted to mm; `name` is the STEP product name; parts listed as Onshape returns them).",
        "",
    ]
    for r in results:
        lines += [
            f"### {r['stem']}",
            f"Onshape document `{r['document']}`, workspace `{r['workspace']}`, microversion `{r['microversion']}`",
            "```json",
            json.dumps(r["parts"], indent=2),
            "```",
            "",
        ]
    return "\n".join(lines)


def material_update(part_id, property_id):
    """Metadata-part body that gives a part a uniform material. An imported STEP part has none, and Onshape then
    reports `hasMass: false` and a zero centroid (seen live). Volume and area do not depend on it, and the
    centroid of a uniform body does not depend on the density, so any density serves; steel's 7850 kg/m^3 is a
    placeholder, never read back. The value shape is the one the live API accepted (BTPartMaterialInfo without
    a libraryReference; with one it answered HTTP 500)."""
    density = {"name": "DENS", "displayName": "Density", "type": "REAL", "units": "kg/m^3", "value": "7850"}
    return {
        "jsonType": "metadata-part",
        "partId": part_id,
        "properties": [
            {"propertyId": property_id, "value": {"id": "Steel", "displayName": "Steel", "properties": [density]}}
        ],
    }


class Client:
    def __init__(self, keys):
        token = base64.b64encode(f"{keys[KEYS[0]]}:{keys[KEYS[1]]}".encode()).decode()
        self._auth = "Basic " + token

    def call(self, method, path, body=None, content_type=None):
        req = urllib.request.Request(BASE + path, data=body, method=method)
        req.add_header("Authorization", self._auth)
        req.add_header("Accept", "application/json;charset=UTF-8; qs=0.09")
        if content_type:
            req.add_header("Content-Type", content_type)
        try:
            with urllib.request.urlopen(req, timeout=120) as resp:
                raw = resp.read()
                return json.loads(raw) if raw.strip() else None  # a metadata update may answer with no body
        except urllib.error.HTTPError as e:
            # Status and path only: never headers, never the request.
            raise Refusal(f"{method} {path.split('?')[0]}: HTTP {e.code} {e.read()[:300]!r}") from None

    def json(self, method, path, obj=None):
        body = None if obj is None else json.dumps(obj).encode()
        return self.call(method, path, body, "application/json" if body else None)

    def upload(self, path, fields, filename, data):
        boundary = uuid.uuid4().hex
        parts = []
        for k, v in fields.items():
            parts.append(f'--{boundary}\r\nContent-Disposition: form-data; name="{k}"\r\n\r\n{v}\r\n'.encode())
        parts.append(
            f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="{filename}"\r\n'
            "Content-Type: application/octet-stream\r\n\r\n".encode() + data + b"\r\n"
        )
        parts.append(f"--{boundary}--\r\n".encode())
        return self.call("POST", path, b"".join(parts), f"multipart/form-data; boundary={boundary}")


def translation_fields():
    """Form fields of the import request. No formatName: the docs (api-adv/translation, Imports) translate a
    recognised file (type from the .step suffix) into ONSHAPE format by default, and a formatName overrides that;
    formatName=STEP left a BLOB and no Part Studio (CR #1034)."""
    return {"flattenAssemblies": "true", "storeInDocument": "true"}


def import_fixture(client, step_path):
    """Import one STEP into a new scratch document; returns (did, wid, imported Part Studio ids)."""
    stem = step_path.stem
    doc = client.json("POST", V_DOCUMENTS + "/documents", {"name": f"rumi-oracle-{stem}-{time.strftime('%Y%m%d')}", "isPublic": False})
    did, wid = doc["id"], doc["defaultWorkspace"]["id"]
    elements = f"{V_DOCUMENTS}/documents/d/{did}/w/{wid}/elements"
    before = client.json("GET", elements)
    tr = client.upload(
        f"{V_TRANSLATIONS}/translations/d/{did}/w/{wid}",
        translation_fields(),
        step_path.name,
        step_path.read_bytes(),
    )
    deadline = time.monotonic() + POLL_LIMIT_SECONDS
    while tr.get("requestState") not in ("DONE", "FAILED"):
        if time.monotonic() > deadline:
            raise Refusal(f"{stem}: translation still {tr.get('requestState')} after {POLL_LIMIT_SECONDS}s")
        time.sleep(POLL_SECONDS)
        tr = client.json("GET", f"{V_TRANSLATIONS}/translations/{tr['id']}")
    if tr["requestState"] != "DONE":
        raise Refusal(f"{stem}: translation failed: {tr.get('failureReason')}")
    eids = new_part_studios(before, client.json("GET", elements))
    if not eids:
        raise Refusal(f"{stem}: no new Part Studio after the import")
    return did, wid, eids


def run(environ=os.environ, root=ROOT):
    require_env_ignored(root)
    client = Client(load_keys(environ, root))
    results = []
    for step_path in sorted((pathlib.Path(root) / "fixtures" / "step").glob("*.step")):
        products = step_products(step_path.read_text(errors="replace"))
        did, wid, eids = import_fixture(client, step_path)
        records = []
        mv = None
        for eid in eids:
            parts = solid_parts(client.json("GET", f"{V_PARTS}/parts/d/{did}/w/{wid}/e/{eid}"))
            for p in parts:
                meta = f"{V_METADATA}/metadata/d/{did}/w/{wid}/e/{eid}/p/{urllib.parse.quote(p['partId'], safe='')}"  # ids can hold "/" (seen live: KF/P)
                (prop,) = [x for x in client.json("GET", meta)["properties"] if x["name"] == "Material"]
                client.json("POST", meta, material_update(p["partId"], prop["propertyId"]))
            # massAsGroup=false (per-part bodies) is unverified against a live response.
            mass = client.json(
                "GET", f"{V_PARTSTUDIOS}/partstudios/d/{did}/w/{wid}/e/{eid}/massproperties?massAsGroup=false"
            )
            require_mass(mass, parts)
            mv = mv or mass.get("microversionId")  # top level of the documented response
            records += part_records(name_lone_part(parts, products), mass, products)
        check_closed_form(step_path.stem, records)
        results.append(
            {"stem": step_path.stem, "document": did, "workspace": wid, "microversion": mv, "parts": records}
        )
    return format_comment(results)


USAGE = "usage: python3 -I tools/oracle-onshape/mass.py  (takes no arguments; prints the comment to stdout)"


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    if argv:  # --help and typos included: never reach Onshape on a mistyped command
        print(USAGE, file=sys.stderr)
        return 2
    try:
        out = run()
    except Refusal as e:
        print(f"mass.py: {e}", file=sys.stderr)
        return 1
    print(out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
