# OCCT oracle

Superseded in form by ADR-0004 (accepted): there is no `tools/oracle-occt`, no pythonocc env and no
`rumi-geom-occt`. OCCT is reached through Gmsh's `occ` kernel; the `step_import` operation and its protocol are in
[`gmsh.md`](gmsh.md#step_import).

`heal` (ShapeFix) and `tessellate` (BRepMesh) are not built; each waits for a consumer and, when built, gets its
protocol here or in `gmsh.md`.
