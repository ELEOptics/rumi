# Knowledge base

Everything learned before and during development. Agents read the docs linked from their
work item before doing research. If you research something, check here first; if it is not
here, add it when you are done. Each doc carries a "Last verified" date. Facts older than
six months about companies, licenses, or crate versions must be re-verified before use.

| Doc | Content |
| -- | -- |
| 03-kernel-strategy.md | truck, openNURBS, Rhino.Compute, OCCT, commercial kernels; why we port ON_Brep |
| 04-meshing.md | Why 3D meshing is harder than 2D; revised effort estimates; staged approach |
| 05-ai-failure-modes.md | Where agents fail on kernel code and the harness defense for each |
| 06-licenses.md | License table for every candidate dependency; verify status |
| 07-references.md | Papers and books, by topic, with what each is used for |
| 09-research-backlog.md | What E1-01 must investigate; the questions to answer per candidate |
| 10-solver-options.md | Sparse solvers (faer benchmark), FEM frameworks, meshers and CAD/STEP readers: licences verified, fit for rumi; recommendation behind ADR-0016 |
| 11-quirks.md | Crate quirks, degenerate cases, and gotchas discovered during work (append-only) |
| 12-cad-healing.md | Gmsh/OCCT methods (import and boolean options, interference cuts, defeature, glue solids) probed on the Onshape lens assembly's three defects, with probe scripts and pass or fail per lens; also a paper-only, unprobed section on tied contact across non-matching faces and one on the other dirty-CAD classes (taxonomy), both from [#386] (plan [#381]) |
| 13-boundary-recovery-study.md | Black-box Gmsh probes on generated and Cooke surfaces, the boundary-recovery literature (Si, Shewchuk, George, Diazzi), and a candidate step 6 for spec E4-07 with its termination argument; from [#1598] (plan [#1310]) |
| 14-refinement-planar-walls-study.md | Study of how `refine` treats walls coplanar only to rounding: the ledger of M2's measurements and refuted fixes ([#2072] to [#2156]); later sections append the literature, the O3 solids and the probes; from [#2157] (plan [#1772]) |
| 15-mpc-ties-and-pretension.md | Plan [#3052]'s spike of linear multi-point constraints by elimination against CalculiX 2.23: which cards the pinned `ccx` takes, the tied two-block bar (and why a node-to-face tie misses a linear closed form), the pretensioned bar, CalculiX's hex-to-tet tie against all-Tet10, and what stays unrun; also the Cooke joined through pyramids with no tie (its R9 band margins and CalculiX gaps) and Gmsh's rules for quad rims; behind ADR-0079 |
| 16-under-bar-census.md | Why 18 of the 33 fetched NIST parts mesh under the 15 degree bar at 0.05 of the diagonal: one table by cause (clumps the refinement leaves at the walls, thin corners in the files, a plate thinner than the element), what each tested change gave, and what was ruled out; roadmap row under-bar-census |

Open questions live in the roadmap (`agent_docs/roadmap.md`). `10-solver-options.md` was written by roadmap items E1-01 and E1-04 (plan [#25] M1).

[#1310]: https://github.com/ELEOptics/rumi/issues/1310
[#1598]: https://github.com/ELEOptics/rumi/issues/1598
[#1772]: https://github.com/ELEOptics/rumi/issues/1772
[#2072]: https://github.com/ELEOptics/rumi/issues/2072
[#2156]: https://github.com/ELEOptics/rumi/issues/2156
[#2157]: https://github.com/ELEOptics/rumi/issues/2157
[#25]: https://github.com/ELEOptics/rumi/issues/25
[#3052]: https://github.com/ELEOptics/rumi/issues/3052
[#381]: https://github.com/ELEOptics/rumi/issues/381
[#386]: https://github.com/ELEOptics/rumi/issues/386
