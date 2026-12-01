# ADR-0005: In-house clean-room volume mesher behind `mesher`; Gmsh the default and fallback subprocess

Status: accepted
Date: 2026-09-24 (accepted 2026-12-01)

Proposed until the premise was tested; accepted by plan [#2470] (volume mesher), M3, work item [#2490].

## Context
The human challenged the assumption that 3D meshing takes years; the revised estimate with AI-assisted
development is months for the algorithmic core (`agent_docs/knowledge/04-meshing.md`). Surface meshing
over a B-rep is the true bottleneck. Gmsh is GPL.

## Decision
What was built. `rumi-mesh-surf` (parametric-space CDT per face, edge first for watertightness) and `rumi-mesh-tet`
(Bowyer-Watson with boundary recovery, Shewchuk-style refinement with the boundary frozen, and a sliver pass; clean room,
exact predicates) are the two meshers. `rumi-mesh-inhouse` takes a STEP file to a Tet4 mesh by calling them (surface
per face, then `recover`, `refine_frozen`, `improve`); its own part is the assembly overlay (`src/interface.rs`), which
bonds coplanar faces of several solids into one mesh. Its face tags are the surface's: `brep:<i>` for one solid
(ADR-0032) and `brep:<k>:<i>` for an assembly (ADR-0052). It names no `opt:<n>` tag and refuses a `.faces.json` or
`.heal.json` beside the STEP (`crates/rumi-mesh-inhouse/src/lib.rs:346-354`). A face bonded over its whole area has no
tag, because an empty tag is not kept (`lib.rs:306-313`). `MeshRequest.mesher` (`gmsh` or `inhouse`) chooses the backend
in `rumi-mcp` and `rumi`; Gmsh stays the default and the fallback, a subprocess in `rumi-mesh-gmsh` (file exchange only,
the license boundary). There is no `Mesher` trait: the two backends are chosen by that enum. `rumi-mesh-axi` (2D CDT and
revolve to hex) still follows once hex elements exist.

## Alternatives
- Port Gmsh: GPL derivative, and hundreds of thousands of lines.
- Only Gmsh forever: license boundary and no ownership of quality.

## Consequences
- The harness (predicates, checkers, adversarial generators, corpus scoreboard, minimizer) must exist
  before the mesher (E2-06, E4-02, E4-11, E4-12).
- Verified by: roadmap row E4 exit criterion.

## Verdict
Plan [#2470], O4 and O5, `crates/rumi-mesh-inhouse/tests/r6.rs` run with `--ignored --nocapture` (2026-12-01, dev
profile; the O5 test took 150 s, the O4 test 177 s). The premise holds: the in-house mesher meets R6 on the sample assembly
(`triplet.step`, 1 mm; four regions, each lens bonded to the barrel on its annulus, 138 to 167 shared triangles per lens)
and its minimum dihedral is above Gmsh 4.15.2's in every region measured.

| mesh | region | min dihedral in-house / Gmsh (deg) | volume in-house / Gmsh / exact (mm3) |
|---|---|---|---|
| hex_prism (5 mm) | hex_prism | 28.23 / 15.69 | 2625.000 / 2625.000 / 2625.000 |
| triplet (1 mm) | barrel | 22.88 / 9.37 | 7237.399 / 7239.049 / 7239.131 |
| triplet | lens1 | 25.24 / 13.46 | 1341.637 / 1342.132 / 1344.828 |
| triplet | lens2 | 22.72 / 12.30 | 330.517 / 330.059 / 331.824 |
| triplet | lens3 | 25.00 / 12.87 | 696.364 / 696.457 / 698.320 |
| cooke_lens1 | Lens 1 | 25.01 / 12.80 | not measured |

Every in-house tet of the triplet is above 15 degrees (O4, `triplet_assembly_meets_r6`); the hex prism and Cooke Lens 1 are covered by O2 (`single_solids_meet_r6`). Gmsh's volume is printed, not bounded (its surface breaks the sag bound,
[#2445]). The in-house volumes are at or below the exact ones, and O5 asserts |V - exact| <= area x `MESH_CHORD` for each region.
Gmsh stays as the default and the fallback; the in-house path is chosen with `mesher: inhouse`.

[#2470]: https://github.com/ELEOptics/rumi/issues/2470
[#2490]: https://github.com/ELEOptics/rumi/issues/2490
[#2445]: https://github.com/ELEOptics/rumi/issues/2445
