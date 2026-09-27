# OCCT oracle (tools/oracle-occt)

Runs pythonocc in a pinned conda env as a separate process. Protocol: `rumi-geom-occt`
writes a request JSON and input files to a temp dir, spawns `python -m oracle_occt <dir>`,
reads `response.json` plus output files.

Operations (v1):
- `step_import`: STEP → summary (solid/face/edge/vertex counts, bbox, area, volume, per-face type and bbox) + optional BREP dump.
- `heal`: ShapeFix with tolerance → healed STEP + change report.
- `tessellate`: BRepMesh with linear/angular deflection → OBJ/PLY with per-face ids preserved.

Pin: pythonocc-core version and OCCT version recorded in `tools/oracle-occt/environment.yml`.
Change requires ADR because goldens depend on it.
