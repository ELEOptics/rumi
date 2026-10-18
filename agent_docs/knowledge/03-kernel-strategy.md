# B-rep kernel strategy

Last verified: 2026-09-24

## Candidates examined
| Option | License | Status / notes | Verdict |
|---|---|---|---|
| OpenCASCADE (OCCT) | LGPL 2.1 + exception | Millions of lines; C++ only, no C API; FFI painful; LGPL boundary | Subprocess oracle and v1 backend only (ADR 0004) |
| truck (ricosjp) | Apache-2.0 | Rust B-rep with NURBS; crates: geometry, topology, modeling, shapeops (booleans, healing), meshalgo (uses `spade`), stepio (uses `ruststep`). Development slowed; a tracker shows a push in May 2026; Diode Computers maintains a fork; a `monstertruck` fork exists. Stalled on boolean complexity. Global tolerance model. | Reading reference. Not the base (ADR 0003). |
| openNURBS (McNeel) | MIT (SDKs/APIs incl. openNURBS, rhino3dm, RhinoCommon are MIT per developer.rhino3d.com/license) | Public build: .3dm I/O, NURBS classes and evaluation, `ON_Brep` with vertices/edges/trims/loops/faces, 2D pcurves, per-entity tolerances. Lacks intersections, booleans, meshing, STEP (those live in Rhino, closed; Rhino's opennurbs.dll not redistributable). | **Port the ON_Brep data model** (ADR 0003). |
| Rhino.Compute | Commercial, per core-hour, runs on own infra | Exposes all Rhino geometry as web API; historically Windows-only (Rhino 9 Linux question open as of Mar 2026); mesher takes edge-length/aspect params, no sizing field. McNeel refuses standalone geometry-library licensing. | Rejected for v1 (all-public, Linux-first). Could be a second oracle later. |
| Parasolid / ACIS | Commercial ISV | What SolidWorks/NX/Onshape run on; expensive, slow to negotiate | No |
| C3D | Commercial, C++ API | More accessible pricing | Fallback only |
| foxtrot (Formlabs) | MIT OR Apache-2.0 | Rust STEP viewer with triangulation | Reading reference for STEP→triangles |
| ruststep (ricosjp) | Apache-2.0 | STEP Part 21 parser + EXPRESS codegen in Rust | Not used: `rumi-step` has its own Part 21 reader (ADR-0028) |
| Onshape | SaaS (human has access) | Parasolid; STEP export; tessellation endpoints | Manual oracle only (human decision) |

## Why porting ON_Brep beats extending truck
- ON_Brep is the most battle-tested permissive B-rep model available to read.
- Per-entity tolerances are already in the model (Jackson 1995 style); truck's are global.
- Trims as 2D pcurves with explicit sense; loop types (outer/inner/slit); this maps directly
  onto parametric-space surface meshing.
- Our scope excludes what truck stalled on (booleans).

## Scope of `rumi-brep` v1
In: vertices, edges, trims, loops, faces, shells, solids; 2D/3D curves; surfaces via
`rumi-nurbs` (moved from phos-core, ADR-0014, ADR-0017) plus analytic (plane, cylinder, cone, sphere, torus); local tolerances;
queries (bbox, closest point, normal, mass properties); minimal healing (sew, trim gaps).
Out: booleans, fillets, offsets, surface-surface intersection.
