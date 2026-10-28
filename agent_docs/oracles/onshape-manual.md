# Onshape manual oracle (Parasolid)

1. Human opens the fixture document in Onshape.
2. Export STEP (AP242, with face names/colors if available) → `fixtures/step/<name>.step`.
3. Export tessellation (STL or Onshape tessellation export) at documented chord/angle
   tolerance → `fixtures/msh/<name>-onshape-<chord>-<angle>.stl`.
   For the surface mesher (plan [#1077], O4) an agent runs `python3 -I tools/oracle-onshape/tess.py --out "$(mktemp -d)"` instead: it imports
   each STEP into a scratch document (as `mass.py` does), reads `tessellatedfaces` at `MESH_CHORD` and `MESH_ANGLE`
   and writes `<dir>/<stem>.tess.json` (mm; per part: name, vertices, triangles, ids). It takes no other argument and refuses to overwrite an existing golden. It refuses unless the
   `sphere` facets lie on r = 10 mm and sag at most 1.5 chords, or when no `sphere.step` is listed. Scratch documents stay as provenance.
4. Record mass properties from Onshape (volume, area, centroid) in `fixtures/step/<stem>.props.json`, an agent transcribing a comment on the plan issue.
   The comment comes from `tools/oracle-onshape/mass.py`, which an agent runs with the keys from the environment or the gitignored repo-root `.env`
   (it imports the STEPs into scratch documents and reads the API; `tools/oracle-onshape/README.md`); a human may post one by hand instead.
   Schema:
   `{"<product name>": {"volume_mm3": v, "area_mm2": a, "centroid_mm": [x, y, z]}}`.
5. Agent computes the same from `rumi-brep` (E3-05) and compares within registry tolerances.

Goldens are hashed; changes need an ADR.

[#1077]: https://github.com/ELEOptics/rumi/issues/1077
