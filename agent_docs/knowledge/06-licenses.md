# License table

Last verified: NOT YET — from memory; E1-02 must verify each row with URL and date.
Rule: only permissive code may be read, ported, or linked. GPL-family only as subprocess (ADR-0002).
stopkit is ELEO-proprietary (ADR-0013): ported permissive code keeps its original notice in the file header.

| Project | License (believed) | Allowed use |
|---|---|---|
| openNURBS, rhino3dm, RhinoCommon APIs | MIT | Read, port |
| truck | Apache-2.0 | Read, port, depend |
| foxtrot (Formlabs) | Apache-2.0 | Read, port |
| ruststep | MIT/Apache-2.0 | Depend |
| robust (georust) | MIT/Apache-2.0 | Depend |
| spade | MIT/Apache-2.0 | Depend |
| faer, nalgebra | MIT/Apache-2.0 | Depend |
| fenris | MIT/Apache-2.0 | Read, port, depend (maturity check) |
| MFEM | BSD-3 | Read, port |
| Shewchuk predicates | Public domain | Port |
| Gmsh | GPL-2.0+ (commercial available) | Subprocess only |
| TetGen | AGPL-3.0 (commercial available) | Do not read |
| Netgen | LGPL | Subprocess only |
| MMG | LGPL | Subprocess only |
| OpenCASCADE | LGPL-2.1 + exception | Subprocess only |
| CalculiX | GPL | Subprocess only (E6-06 cross-check) |
| Code_Aster | GPL | Subprocess only |
| Elmer | GPL (solver) / LGPL (lib) | Subprocess only |
| FEniCSx | LGPL-3.0 | Do not read |
| deal.II | LGPL-2.1+ | Do not read |
| ABC dataset | Per-model Onshape public-doc terms; check redistribution | Fetch in CI, do not redistribute |
