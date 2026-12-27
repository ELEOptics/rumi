# License table

Last verified: NOT YET — from memory; E1-02 must verify each row with URL and date.
Rule: only permissive code may be read, ported, or linked. GPL-family only as subprocess (ADR-0002).
rumi is Apache-2.0 (ADR-0096); ported permissive code keeps its original notice in the file header (ADR-0013).

| Project | License (believed) | Allowed use |
|---|---|---|
| openNURBS, rhino3dm, RhinoCommon APIs | MIT | Read, port |
| truck | Apache-2.0 | Read, port, depend (truck-stepio: reading reference only, ADR-0028) |
| foxtrot (Formlabs) | MIT OR Apache-2.0 | Read, port |
| ruststep | Apache-2.0 | Do not depend: no AP214 or AP242 schema, shipped AP203 tables fail the fixtures (ADR-0028) |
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
| deal.II | LGPL-2.1+; Apache-2.0 WITH LLVM-exception offered, relicensing open (dealii/dealii#16665) | Do not read (ADR-0016; revisit when the relicensing closes) |
| Triangle (Shewchuk) | Not for sale or commercial products without a licence | Do not read |
| weka, tritet | MIT-labelled, but a port of Triangle (weka) and a build of Triangle's C code (tritet) | Excluded: a port or binding of a restrictively licensed program is treated like the program (ADR-0016) |
| MUMPS | CeCILL-C | Not used, not even as a subprocess (ADR-0016; revisit if faer's direct and CG solves stop fitting) |
| rsparse | MIT label; README names CSparse (LGPL-2.1+) as a source | Not used. A provenance check against CSparse's public docs (never its source) is allowed if a row wants rsparse (ADR-0016) |
| NIST MBE PMI test cases (`NIST-PMI-STEP-Files.zip`) | Published "without any restrictions" (nist.gov/document/nist-pmi-step-files, read 2026-10-30); `FILE_NAME` has no originating system | Data, redistributed in `fixtures/`, unrestricted (ADR-0034) |
| ABC dataset | Per-model Onshape public-doc terms; check redistribution | Fetch in CI, do not redistribute |
