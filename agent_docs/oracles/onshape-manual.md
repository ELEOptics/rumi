# Onshape manual oracle (Parasolid)

Human-only procedure (agents do not call the Onshape API).

1. Human opens the fixture document in Onshape.
2. Export STEP (AP242, with face names/colors if available) → `fixtures/step/<name>.step`.
3. Export tessellation (STL or Onshape tessellation export) at documented chord/angle
   tolerance → `fixtures/msh/<name>-onshape-<chord>-<angle>.stl`.
4. Record mass properties from Onshape (volume, area, centroid) in `fixtures/step/<stem>.props.json`, an agent transcribing the human's comment:
   `{"<product name>": {"volume_mm3": v, "area_mm2": a, "centroid_mm": [x, y, z]}}`.
5. Agent computes the same from `rumi-brep` (E3-05) and compares within registry tolerances.

Goldens are hashed; changes need an ADR.
