# oracle-onshape

`mass.py` reads Onshape's mass properties of the fixture STEPs through the REST API and prints the comment for
plan issue #965 (CR #1025; protocol `agent_docs/oracles/onshape-manual.md`). Onshape (Parasolid) is an oracle
service, never a dependency. Standard library only.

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
(`POST /api/translations/d/{did}/w/{wid}`, `flattenAssemblies=true`, polling `GET /api/translations/{id}`),
reads `.../partstudios/.../massproperties` and `.../parts/...`, converts SI to mm, and prints per fixture its
document, workspace and microversion ids and per part `name` (a STEP `PRODUCT` name), `volume_mm3`, `area_mm2`
and `centroid_mm`. Scratch documents stay as provenance.

It exits non-zero and prints nothing to post when a translation fails, a part's name is not a `PRODUCT` name of
that STEP, or `bar` or `sphere` misses its closed form by more than 1e-6 relative.

## Test

```sh
python3 -I -m unittest discover -s tools/oracle-onshape -p 'test_*.py'
```

Offline: `.env` parsing and precedence, the ignore refusal, and SI to mm on a canned `bar` reply.
The live `bar` and `sphere` self-check is the end-to-end proof.

## What is verified

Read from the Onshape docs (onshape-public.github.io/docs, 2026-10-24): versioned paths (the script pins v10
documents, v6 translations, v9 partstudios; unversioned `/api/...` is not documented), element listing
`GET .../documents/d/{did}/w/{wid}/elements` (`id`, `elementType`), an import's `resultElementIds` is null (the
script finds the imported Part Studio as the new `PARTSTUDIO` element after the import, which also skips the
default empty one), `volume`/`periphery` as `[value, lo, hi]`, `microversionId` at the top of the
massproperties response.

Unverified against a live response; `bar`'s closed form guards it:
- the `centroid` layout (9 numbers, undocumented): assumed `[x, y, z]` of the value first, then lo and hi. The
  other plausible layout (x, lo, hi per axis) reads `bar` as (5, 5, 5) mm and is refused.
- `periphery` is the surface area, in m^2; `massAsGroup=false` gives bodies keyed by part id; the parts-list
  path and its `partId`/`name` fields (pinned to v9). The docs do not say whether volume needs a material
  (`hasMass`, `massMissingCount` are not checked).

Auth is HTTP Basic with the API keys, which the docs mark as the lowest-security option for local use only.
