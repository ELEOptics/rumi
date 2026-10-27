# oracle-onshape

`mass.py` reads Onshape's mass properties of the fixture STEPs through the REST API and prints the comment for
plan issue #965 (CR #1025; protocol `agent_docs/oracles/onshape-manual.md`). Onshape (Parasolid) is an oracle
service, never a dependency. Standard library only.

`tess.py` records Onshape's tessellation of the same fixtures as goldens (see "tess.py" below).

## Setup (once per clone)

Put the API keys in the repo-root `.env`, which git must ignore (`git check-ignore -q .env`; the script
refuses to run otherwise):

```
ONSHAPE_ACCESS_KEY=...
ONSHAPE_SECRET_KEY=...
```

The environment takes precedence over `.env`. The file is parsed, never `source`d. The keys are never printed,
logged, written or committed.

## Use

```sh
python3 -I tools/oracle-onshape/mass.py > comment.md
```

For each `fixtures/step/*.step` it creates a scratch document, imports the STEP
(`POST /api/translations/d/{did}/w/{wid}`, `flattenAssemblies=true`, `storeInDocument=true`, no `formatName`,
polling `GET /api/translations/{id}`), gives each solid a material, reads `.../partstudios/.../massproperties`
and `.../parts/...`, converts SI to mm, and prints per fixture its
document, workspace and microversion ids and per part `name` (a STEP `PRODUCT` name), `volume_mm3`, `area_mm2`
and `centroid_mm`. Scratch documents stay as provenance.

It takes no arguments: any argument, `--help` included, prints a usage line to stderr and exits 2 before any
Onshape call.

It exits non-zero and prints nothing to post when a translation fails, a part's name is not a `PRODUCT` name of
that STEP, or `bar` or `sphere` misses its closed form by more than 1e-6 relative.

## tess.py

```sh
python3 -I tools/oracle-onshape/tess.py --out "$(mktemp -d)"
```

Only `--out <dir>` is accepted (default `fixtures/step`, whose committed goldens a run must not touch). Any other
argument, `--help` included, prints usage and exits 2 with no Onshape call. It refuses, before any Onshape call, when `--out` is not a directory, sits under a non-directory, or is a dangling
symlink, and when a target `<stem>.tess.json` already exists in the directory.

Imports each fixture as `mass.py` does (its helpers are imported, not copied; same keys and `.env` rules), reads
`GET /api/v9/partstudios/d/{did}/w/{wid}/e/{eid}/tessellatedfaces?chordTolerance=<m>&angleTolerance=<rad>` at
`MESH_CHORD` and `MESH_ANGLE` (read from `crates/rumi-core/src/tolerance.rs`; `maxFacetWidth` unset) and writes
`<dir>/<stem>.tess.json`: the document, workspace and element ids, then per part `name` (a STEP product
name), `part_id`, `vertices` (mm), `triangles` and `face_ids`. It writes nothing when `sphere`'s facet vertices are
off r = 10 mm (by more than 1e-5 mm) or their sag exceeds 1.5 chords, or when no `sphere.step` is listed. Scratch documents stay as provenance. The
reply layout is from Onshape's OpenAPI document (`https://cad.onshape.com/api/openapi`, 1.222; `tess.py`'s docstring
names the schemas): bodies of faces of facets whose `vertices` are `{x, y, z}` in m. The document does not say that a
body `id` is the part id, or when a facet carries `indices` instead of `vertices`; #1095's live run (2026-10-26)
confirmed a body `id` is the part id, facets carry `vertices`, the reply is an object, and API v9 serves the
endpoint. The golden also records the document `microversion`, read from a `massproperties` call.

## Test

```sh
python3 -I -m unittest discover -s tools/oracle-onshape -p 'test_*.py'
```

Offline: `.env` parsing and precedence, the ignore refusal, `mass.py`'s argument refusal, SI to mm on a canned `bar` reply, the import
request's fields (no `formatName`), the material update body, wires skipped, a lone part named by its product; for `tess.py` (`test_tess.py`), the request fields, m to mm, the sphere refusals, the argument, `--out` and overwrite refusals, and the `-I` import.
The live `bar` and `sphere` self-check is the end-to-end proof.

## What is verified

Read from the Onshape docs (onshape-public.github.io/docs, 2026-10-24): versioned paths (the script pins v10
documents, v6 translations, v9 partstudios; unversioned `/api/...` is not documented), element listing
`GET .../documents/d/{did}/w/{wid}/elements` (`id`, `elementType`), an import's `resultElementIds` is null (the
script finds the imported Part Studio as the new `PARTSTUDIO` element after the import, which also skips the
default empty one), `volume`/`periphery` as `[value, lo, hi]`, `microversionId` at the top of the
massproperties response.

Shown by the live run (2026-10-24; exit 0, all seven fixtures printed, `bar` and `sphere` within 1e-6 of their
closed forms):

- The import: the docs say a recognised file is translated into ONSHAPE format by default and that a `formatName`
  overrides that. The first version sent `formatName=STEP`, which stored a `BLOB` and no Part Studio (CR #1034);
  with no `formatName` each STEP becomes a Part Studio. `resultElementIds` is still null, so the new `PARTSTUDIO`
  element is found by listing.
- An imported part has no material: `hasMass` is false and the centroid reads 0. The script sets one through
  `POST /metadata/d/{did}/w/{wid}/e/{eid}/p/{pid}` (`jsonType metadata-part`, the `Material` property, value
  `{id, displayName, properties: [DENS]}`; a value with a `libraryReference` got HTTP 500). Volume and area do not
  depend on it, and a uniform body's centroid does not depend on the density; the 7850 kg/m^3 is never read back.
- The `centroid` layout is `[x, y, z]` of the value, then lo and hi triples; `periphery` is the surface area in
  m^2; `massAsGroup=false` gives `bodies` keyed by part id; the parts list has `partId`, `name`, `bodyType`.
- Part ids can contain `/` (`KF/P` in the Cooke triplet): the metadata path percent-encodes them.
- A STEP can import curves (`bodyType` wire): they have no mass and are skipped; only solids are measured.
- Onshape names an unnamed solid "Part 1", not the STEP product name. `bar`'s only product is the Open CASCADE
  translator default, so a STEP with one product and one solid keys that part by the product. Every other fixture's
  part names are STEP product names as they are (the Cooke triplet's `Lens 1`, `Barrel`, ... too).
- The comment lists parts in Onshape's order, not the STEP's.

Auth is HTTP Basic with the API keys, which the docs mark as the lowest-security option for local use only.
