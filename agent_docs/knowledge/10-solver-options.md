# Solver options (E1-01, E1-04)

Last verified: 2026-09-27. Written by plan #25 M1: #26 (sparse solvers, this section), #27 (FEM frameworks),
#28 (meshing, CAD/STEP, recommendation, ADR-0016). Criteria: `09-research-backlog.md`. Licence rule:
`06-licenses.md` and ADR-0002 (GPL family, LGPL included, only as a subprocess; never linked).
Clean room: every row below comes from docs, licence files, crates.io metadata and release notes, not source,
except faer (MIT), whose source was read to find its CG API and the bug in the quirks below.

## Sparse linear solvers

### Candidates

Licence: upstream licence file or README, and crates.io metadata, both checked 2026-09-27. "Link" means
linkable into rumi under ADR-0002.

| Candidate | What it is | Licence (verified at) | Link? | Rust-native | Maintenance (crates.io, 2026-09-27) | Fit for rumi |
|---|---|---|---|---|---|---|
| faer 0.24.4 (in use, ADR-0006) | Dense and sparse linear algebra: supernodal and simplicial sparse Cholesky (LLᵀ, LDLᵀ, Bunch-Kaufman), sparse LU, sparse QR; AMD and COLAMD orderings; matrix-free CG, BiCGSTAB, LSMR (`faer::matrix_free`) | MIT (https://codeberg.org/sarah-quinones/faer/raw/branch/main/LICENSE; crates.io) | yes | yes | last release 2026-06-24, last commit 2026-09-04; 4.7M downloads; one principal author (bus factor 1) | **Keep.** Timed below. Covers direct and CG. Missing: nested-dissection ordering (only AMD, identity or a custom permutation) and preconditioners beyond what you write (a Jacobi diagonal is one `Col::as_diagonal()`) |
| sprs 0.11.5 | CSR/CSC containers, triangular solves, RCM ordering, BiCGSTAB (`sprs::linalg`). No Cholesky or LU in the core crate | MIT OR Apache-2.0 (https://github.com/sparsemat/sprs; crates.io) | yes | yes | release 2026-07-26; 8.1M downloads | No. Fewer solvers than faer; would add a second matrix type |
| sprs-ldl 0.10.0 | LDLᵀ for sprs | LGPL-2.1 (https://github.com/sparsemat/sprs/tree/master/sprs-ldl: "Licensed under the LGPL version 2.1") | **no** | yes | release 2022-06-20 | Excluded: LGPL, so it cannot be linked (ADR-0002) |
| sprs_suitesparse_ldl 0.8.0 | sprs binding to SuiteSparse LDL | crate MIT OR Apache-2.0 (crates.io), but it links LDL, LGPL-2.1+ (SuiteSparse LICENSE.txt below) | **no** | no (C) | release 2022-06-20 | Excluded: links LGPL code |
| russell_sparse 3.3.1 | Bindings to UMFPACK (always), MUMPS (`local_sparse`), cuDSS (`cudss`); no iterative solvers | crate MIT (https://github.com/cpmech/russell; crates.io); links UMFPACK, GPL-2.0+, and MUMPS, CeCILL-C (https://mumps-solver.org/index.php?page=dwnld) | **no** | no (C, Fortran; needs OpenBLAS and SuiteSparse installed) | release 2026-09-24; 58k downloads | Excluded: UMFPACK is GPL and is always linked. MUMPS (CeCILL-C, LGPL-like copyleft) would also need a human decision |
| suitesparse_sys 0.1.4 | Raw FFI to SuiteSparse (default KLU, AMD, COLAMD, BTF; optional UMFPACK, CHOLMOD, SPQR…); system library or vendored build | crate MIT (crates.io; README states none); links KLU and BTF, LGPL-2.1+ | **no** | no (C) | release 2024-10-02 | Excluded: default features link LGPL |
| SuiteSparse (upstream) | AMD, CAMD, COLAMD, CCOLAMD: BSD-3. KLU, BTF, LDL, CSparse, CXSparse, CHOLMOD Check, Cholesky, Utility and Partition: LGPL-2.1+. CHOLMOD Supernodal, MatrixOps and Modify, UMFPACK, SPQR, RBio: GPL-2.0+. ParU, Mongoose: GPL-3 | https://raw.githubusercontent.com/DrTimothyAldenDavis/SuiteSparse/dev/LICENSE.txt | orderings only | no | active | Only the BSD-3 orderings could be linked, and faer already has AMD and COLAMD. The fast supernodal CHOLMOD is GPL |
| MUMPS 5.9.1 (July 2026) | Parallel multifrontal direct solver (Fortran, MPI) | CeCILL-C (https://mumps-solver.org/index.php?page=dwnld; LAPACK-derived parts BSD-3, PORD has its own licence) | human decision | no | active | Possible later as a subprocess oracle. Not a dependency |
| nalgebra-sparse 0.12.0 | CSR/CSC/COO and `CscCholesky` only; docs name no fill-reducing ordering and no iterative solver | Apache-2.0 (https://github.com/dimforge/nalgebra; crates.io) | yes | yes | release 2026-05-24 | No: one factorization, less than faer |
| rsparse 1.2.1 | LU, Cholesky, QR and triangular solves; README lists CSparse and Davis's book as sources | MIT (https://github.com/rlado/rsparse) | licence yes, provenance unclear | yes | release 2025-03-29 | No. If it translates CSparse (LGPL-2.1+), the MIT label would not hold; the README does not say. Do not read its source without asking the human (ADR-0002) |
| kryst 4.3.0 | Krylov methods (CG, GMRES, MINRES, BiCGSTAB…) and preconditioners (Jacobi, SSOR, ILU(T), AMG, ASM, BDDC); faer backend; optional MPI and CUDA | MIT (https://github.com/tmathis720/kryst; crates.io) | yes | yes | release 2026-07-19; 7.8k downloads, 20 stars, 3 forks (bus factor 1) | Watch. The only Rust crate here with ILU and AMG. Too young to depend on today; revisit if direct solves stop fitting in memory |
| argmin-math 0.5.1 (argmin) | Optimization framework with a linear CG solver | MIT OR Apache-2.0 (https://github.com/argmin-rs/argmin; crates.io) | yes | yes | release 2025-10-02 | No: an optimization framework, not a sparse solver; faer has CG |

### faer benchmark

Rerun: `/usr/bin/time -l cargo run --release -p rumi-fem --example faer_bench`
(`crates/rumi-fem/examples/faer_bench.rs`; on Linux use `/usr/bin/time -v`).

The example builds its own matrices. It uses a 27-point grid Laplacian on n³ interior nodes (diagonal 26,
−1 to each neighbour, Dirichlet boundary eliminated, so SPD). That stencil is denser than a Tet4 stiffness
(15 neighbours on Kuhn cubes), so the direct-solver numbers err on the high side. "block" is L ⊗ C with a
3×3 SPD tridiagonal C: 3 coupled DOF per node, like elasticity. The right-hand side is all ones. CG is
faer's `conjugate_gradient` with the inverse diagonal as preconditioner (Jacobi). It starts from x = 0
and stops at faer's default relative tolerance of 128·ε. "factor" is symbolic plus numeric (for CG, setting
up the diagonal). "L_entries" is the Cholesky factor's storage, in f64 values. rel_res is ‖Ax − b‖/‖b‖.
The workspace builds faer without `rayon`, so every run is single-threaded.

Run 2026-09-27 on an Apple M6 with 16 GB of RAM, macOS, rustc 1.94.1, release build:

```
faer 0.24.4 sparse benchmark, single-threaded, rhs = ones; times in ms
kind       dof    nnz(A) solver  factor_ms  solve_ms   L_entries  iters   rel_res
scalar    1000     21952 llt          2.2       0.1      103566      -   3.2e-15
scalar    1000     21952 lu           5.8       0.1           -      -   2.4e-15
scalar    1000     21952 cg           0.0       0.3           -     19   3.5e-15
scalar   10648    262144 llt         52.5       1.1     3883774      -   1.4e-14
scalar   10648    262144 lu         260.5       4.6           -      -   1.7e-14
scalar   10648    262144 cg           0.1       4.1           -     44   1.6e-14
scalar   32768    830584 llt        469.2       6.5    21131837      -   2.9e-14
scalar   32768    830584 lu        2578.2      26.1           -      -   4.1e-14
scalar   32768    830584 cg           0.2      18.9           -     64   3.6e-14
scalar   97336   2515456 llt       4055.9      29.0   100745491      -   5.9e-14
scalar   97336   2515456 lu       34484.5     165.5           -      -   9.7e-14
scalar   97336   2515456 cg           0.8      87.6           -     99   7.7e-14
block     1029     48013 llt          2.3       0.1      219699      -   1.9e-15
block     1029     48013 lu           5.4       0.1           -      -   1.4e-15
block     1029     48013 cg           0.0       0.5           -     30   2.9e-14
block    10125    556549 llt        114.4       1.9     6870856      -   7.9e-15
block    10125    556549 lu         264.1       4.3           -      -   6.7e-15
block    10125    556549 cg           0.3      12.8           -     73   2.7e-14
block    31944   1835008 llt       1569.5      13.3    46720383      -   1.7e-14
block    31944   1835008 lu        3204.9      19.4           -      -   1.6e-14
block    31944   1835008 cg           1.2      62.2           -    110   3.3e-14
block    98304   5814088 llt      19028.6      71.1   272632195      -   3.5e-14
block    98304   5814088 lu       89320.8     346.4           -      -   3.9e-14
block    98304   5814088 cg           6.3     290.6           -    161   5.6e-14
      158.19 real       153.67 user         2.65 sys
          6920749056  maximum resident set size
         10047431008  peak memory footprint
```

Findings:
- Every solver reaches a relative residual of 1e-13 or better at every size.
- Cholesky is 2 to 8.5 times faster than LU on these SPD matrices. Use `sp_cholesky` for conduction and
  elasticity, as `rumi-fem` already does.
- Direct 3D solves grow super-linearly. The factor goes from 0.2M entries to 273M (2.2 GB) between the
  1k and 98k block cases, and the factor time from 2 ms to 19 s. The process peak (6.9 GB RSS) comes
  from the 98k block LU. faer 0.24 orders with AMD only; nested dissection (METIS-style), which suits 3D
  meshes better, would take a custom permutation.
- Jacobi CG solves the 98k block case in 0.3 s and 161 iterations, 65 times faster than Cholesky and with
  no fill. This Laplacian is well conditioned, though. A real elasticity stiffness (graded meshes,
  ν → 0.5, slender parts) conditions worse, so read the iteration counts as a lower bound.
- For plan #25's meshes (about 30k DOF at most), Cholesky takes 0.5 to 1.6 s: fine. Past about 10^5 DOF
  in elasticity, CG with a stronger preconditioner (kryst or an in-house one) or a nested-dissection
  ordering is the next step (elasticity past 300,000 now has one, below).

### Large elastic solves (CR #3664, #3688)
`rumi-fem` solves an elastic system of more than `ITERATIVE_ABOVE` (300,000) free unknowns by its own
conjugate gradients with an incomplete Cholesky preconditioner (`src/iterative.rs`), and falls back to
`sp_cholesky` when that does not converge. faer has no incomplete factorization, and its CG takes a
preconditioner the caller writes anyway. Measured in the trial of CR #3664 on the joined Cooke at 0.5 mm, on a
16 GB Mac: 999,120 unknowns in 2.5 min against about 27 min direct (1,703 iterations, shift 0.016), and
1,059,000 all-tet unknowns in 2.6 min against about 37 min (1,614 iterations, shift 0.032), displacements equal
to 6.7e-11 in relative L2. At about 150,000 unknowns: 8 s against 19 s. The unshifted factorization breaks down
on these meshes, so the shift is needed in practice. Conduction, transient and modal solves stay direct.

### Quirks found (also for `11-quirks.md`)
- faer 0.24.4 `matrix_free::conjugate_gradient` with `InitialGuessStatus::Zero` never writes b into its
  residual buffer. It iterates on uninitialised memory and either returns `NonPositiveDefiniteOperator`
  or reports convergence with the true residual ‖Ax − b‖/‖b‖ = 1. Reproduced on a 1D Laplacian
  (n = 3 to 1000). Workaround: zero `x` and pass `InitialGuessStatus::MaybeNonZero`.
- faer's `Diag` and `DiagRef` implement `Precond` by multiplying by the diagonal, so a Jacobi
  preconditioner is the inverse diagonal (`Col::as_diagonal()`), not the diagonal itself.

### Sparse-solver conclusion (input to ADR-0016, #28)
faer stays the sparse solver. It is the only permissive, Rust-native candidate with supernodal Cholesky,
LU and CG, and it is already a dependency. Every mature C solver with the same reach (CHOLMOD Supernodal,
UMFPACK, KLU, LDL) is GPL or LGPL, so a binding cannot be linked (ADR-0002). MUMPS is CeCILL-C and
needs the human's decision. The risks are faer's bus factor of 1 and the missing nested dissection and
AMG. Mitigation: `rumi-fem` keeps faer behind its own functions, and kryst is watched for AMG.

## FEM frameworks

### Frameworks (C++, Fortran, Python)

Licence: upstream licence file, checked 2026-09-27. Maintenance: latest release or tag and last push
(GitHub or GitLab API, 2026-09-27). "Use" is what ADR-0002 allows: link, subprocess only, or neither.
None of these is Rust-native. Only the licence files, READMEs, feature pages and release lists were read. "(unverified)" marks a
cell from general knowledge that no page read today confirms; #28 or the human should not rely on it.

| Candidate | Licence (verified at) | Use | Elements | Mesh formats | Parallelism | Maintenance | Correctness evidence | Rust binding, agent ergonomics | Fit for rumi |
|---|---|---|---|---|---|---|---|---|---|
| MFEM 4.10 | BSD-3-Clause (https://raw.githubusercontent.com/mfem/mfem/master/LICENSE) | link, read, port | Tri, quad, tet, wedge, hex, arbitrary order; H1, H(curl), H(div), L2, NURBS (https://mfem.org/features/) | MFEM native, VTK, VTU, Gmsh 2.2 and 4.1, Genesis/Cubit, Netgen, TrueGrid (https://mfem.org/mesh-formats/) | MPI through hypre; CUDA, HIP, OCCA, RAJA, OpenMP | v4.10 released 2026-09-01; pushed 2026-09-27; 2250 stars, 233 open issues; LLNL team | 41 examples and many miniapps, CI tests (features page) | C++ only. mfem-rs (below) wraps 4.6 through `cxx` and is marked work in progress. The build is CMake plus optional hypre and METIS. Optional SuiteSparse is GPL/LGPL and must stay off | **Best reference.** Readable and portable (CLAUDE.md), so its element and integrator formulas are a legal source for in-house code. As a dependency the C++ build and MPI stack cost more than the Tet4/Tet10 thermal-elastic scope needs |
| deal.II 9.8.0 | Apache-2.0 WITH LLVM-exception, and separately LGPL-2.1-or-later (https://raw.githubusercontent.com/dealii/dealii/HEAD/LICENSE.md; LICENSE.md last changed 2026-02-16). Relicensing issue https://github.com/dealii/dealii/issues/16665 is still open and some files carry their own SPDX header | none today | not checked (excluded) | not checked (excluded) | not checked (excluded) | v9.8.0 released 2026-08-09; pushed 2026-09-25; 1726 stars, 635 open issues | not checked (excluded) | C++ templates; no Rust binding on crates.io | Excluded. CLAUDE.md and ADR-0002 list deal.II as do-not-read; the Apache option may change that, but only by the human amending ADR-0002 (see findings) |
| FEniCSx (DOLFINx 0.11.0) | DOLFINx LGPL-3.0-or-later (https://raw.githubusercontent.com/FEniCS/dolfinx/main/COPYING.LESSER and README); UFL and FFCx LGPL-3.0-or-later (repo COPYING.LESSER; FFCx LICENSE), except `ufcx.h` Unlicense; Basix MIT (https://raw.githubusercontent.com/FEniCS/basix/HEAD/LICENSE) | subprocess only; Basix could be linked | Arbitrary-order Lagrange, N1curl, RT, DG through Basix (unverified) | XDMF, VTX, Gmsh through `gmshio` (unverified) | MPI, PETSc (unverified) | v0.11.0.post0 released 2026-06-10; pushed 2026-09-27; 1207 stars, 130 open issues | not checked | Python front end, C++ core; no Rust binding. A Python script run as a subprocess is the only lawful route | No as a dependency. Possible oracle, but CalculiX or Elmer are simpler to drive from files |
| CalculiX 2.23 | GPL-2.0 (http://www.dhondt.de/, which links the GPL v2 text; GitHub mirror https://github.com/Dhondtguido/CalculiX reports GPL-2.0) | subprocess only | Abaqus-style element names; the page names C3D8R, C3D8I and the US3 shell. Full list and thermal coupling: its manual (not checked here) | Abaqus-like `.inp` in, `.frd` and `.dat` out (not checked here) | Multithreaded; SPOOLES, optional PaStiX, optional CUDA | 2.23 current on dhondt.de; mirror pushed 2026-09-26; 214 stars, 76 open issues; one principal author (bus factor 1) | Download page ships test examples plus large fluid and large structural test-example archives | `.inp` is plain text an agent can write and read; `rumi-brep` face tags map to `*SURFACE` and `*ELSET` names | **Oracle candidate** for the E6-06 cross-check (#37): the same subprocess pattern as `tools/oracle-gmsh`, text I/O; confirm thermal-structural coupling in its manual first |
| Code_Aster 17.5.5 / 18.1.8 | GPL-3.0 (https://gitlab.com/codeaster/src/-/raw/main/LICENSE) | subprocess only | Solids, shells, beams, thermal, nonlinear, contact (unverified) | MED, the Salome format (unverified) | MPI, MUMPS, PETSc (unverified) | tags 17.5.5 and 18.1.8 on 2026-09-25; GitLab last activity 2026-09-25; EDF team | `astest/` directory in the repo tree (contents not read) | Python `.comm` command files; built and run inside Salome-Meca containers (README). Heavy for CI | No. Too heavy for an oracle here; CalculiX covers the same checks with less setup |
| Elmer release-26.2 | Mixed: ElmerSolver library, matc and fhutiter LGPL-2.1; ElmerGUI, ElmerGrid and most solver modules GPL-2.0 (https://raw.githubusercontent.com/ElmerCSC/elmerfem/HEAD/license_texts/ElmerLicensePolicy.md; LICENSE.md is GPL-2.0) | subprocess only | Heat, elasticity and many coupled physics (unverified) | ElmerGrid imports Gmsh, UNV and others (unverified) | MPI, hypre, MUMPS (unverified) | release-26.2 on 2026-04-28; pushed 2026-09-26; 1713 stars, 95 open issues; CSC team | not checked | `.sif` text input, ElmerGrid mesh conversion; no Rust binding | Second oracle candidate if CalculiX falls short (multiphysics coupling is its strength) |

### Rust FEM crates on crates.io

Search: crates.io API for "finite element", "finite-element", "fem", "fea", "galerkin", "elasticity",
"structural analysis" and "heat conduction", 2026-09-27. About 770 distinct crates came back; the rows
below are every one that implements finite elements. The rest were name collisions (femtovg, femme,
femtopb, Elasticsearch clients…). Licence: crates.io metadata, cross-checked against the repository's
licence file where the two differ (noted). Maintenance: last release on crates.io, all 2026-09-27.

| Crate (version) | What it is | Licence (crates.io; repo) | Link? | Maintenance | Fit for rumi |
|---|---|---|---|---|---|
| fenris 0.0.33 (+ fenris-quadrature 0.0.4) | Generic Lagrange elements (tri, quad, tet, hex, low and high order), assembly, quadrature, VTK export; no solvers (README) | MIT OR Apache-2.0; repo LICENSE-MIT and LICENSE-APACHE (https://github.com/InteractiveComputerGraphics/fenris) | yes | last release 2023-09-25, last push the same day; 43k downloads, 155 stars. README: "not recommended for general usage", no API stability | **No as a dependency** (unmaintained three years, nalgebra types). **Yes as a reading source** (permissive): quadrature rules and element tables |
| mfem 0.2.0, mfem-sys 0.2.0, mfem-cpp 0.2.0+mfem-4.6.0 | `cxx` bindings to MFEM 4.6, static C++ build | MIT (crates.io and https://github.com/mkovaxx/mfem-rs) | yes (MFEM BSD-3) | release 2024-10-19, last push 2025-04-23; 18 stars; "work in progress" | No: pins MFEM 4.6 (upstream is 4.10), a C++ build in every `cargo build`, stalled |
| finite_element_method 0.9.12 | Educational truss, beam and plate elements for a browser FEA app (README) | MIT OR Apache-2.0 on crates.io; **no licence file in the repo** (https://github.com/RomanShushakov/finite_element_method) | metadata only | release 2026-01-02; 2 stars | No: structural elements only, no solids or heat |
| gemlab 3.1.0, pmsim 0.3.0 | Geometry and mesh lab for FEA; porous-media simulator (cpmech) | MIT (crates.io; repo) | **no**: both depend on russell_sparse, which always links UMFPACK (GPL-2.0+, row above) | gemlab 2026-09-24, pmsim 2023-10-15 | Excluded transitively by the GPL link |
| tpt-fem 0.1.0 (27 crates: element, assembly, elasticity, thermal, coupling, eigen, io-abaqus, io-exodus…) | Broad FEM stack published in two days | MIT OR Apache-2.0 (crates.io; repo LICENSE-MIT, LICENSE-APACHE, https://github.com/tpt-solutions/tpt-fem) | no for `tpt-fem-sparse` and all that use it (it depends on russell_sparse, so UMFPACK) | one release each, 2026-08-22/23; 1 star, 18–226 downloads | No: links GPL through its sparse layer; no track record |
| vcad-kernel-fea 0.10.0, vcad-kernel-thermal 0.10.0 | Static structural FEA on B-rep geometry; heat conduction on a voxel grid (part of the vcad CAD kernel) | MIT on crates.io; **repo LICENSE is Apache-2.0** (https://github.com/ecto/vcad) | yes (either) | one release 2026-09-09; repo 428 stars, 118 open issues | Watch. Closest in scope (B-rep to FEA) but one release old and tied to vcad's kernel |
| runmat-analysis-fea 0.6.2 | FEA assembly, solve and post "scaffolding" in RunMat | MIT on crates.io; **repo LICENSE.md is Apache-2.0** (https://github.com/runmat-org/runmat) | yes | release 2026-08-28 | No: part of a MATLAB-like runtime |
| del-fem, del-fem-core, del-fem-cpu, del-fem-ls, del-fem-cudarc, del-fem-candle | FEM utilities and a sparse solver for graphics research | MIT (crates.io; repo) | yes | del-fem-cpu 2025-12-10; repo pushed 2025-12-31; 8 stars | No: research prototype, no docs of element coverage |
| fem_2d 0.2.2 | 2D hp-FEM toolkit (h- and p-refinement) | MIT (crates.io; repo) | yes | 2023-04-20 | No: 2D, electromagnetics |
| RatRod-rs 0.2.1 | Truss/bar FEM | MIT | yes | 2024-06-04 | No |
| qtruss 0.13.0 | Truss solver | MIT (no repository listed) | yes | 2023-10-29 | No |
| finiteelement 0.3.0 | Mass-spring style "finite element systems" for DNA design (codenano) | MIT/Apache-2.0 | yes | 2019-08-29 | No |
| principia_fem 0.1.0 | FEM library, no repository | MIT OR Apache-2.0 | yes | 2023-08-26, single release | No: no source link, no docs |
| electro 0.9.3 | Computational electromagnetics (FD, MM, FEM) | MPL-2.0 | file-level copyleft: human decision | 2017-02-09 | No: abandoned, electromagnetics |
| ndelement 0.4.0, ndmesh 0.4.0, ndfunctionspace 0.4.0 | Finite element definitions (Ciarlet style), mesh, function spaces | BSD-3-Clause (https://codeberg.org/nd-project/nd) | yes | 2026-04-13 | Watch: clean element definitions, but no assembly or solvers yet |
| formoniq 0.2.0, cartan-feec 0.0.0 | Finite element exterior calculus on simplices | MIT OR Apache-2.0; MIT | yes | 2026-07-19; 2026-06-22 | No: research FEEC |
| ferromotion-fem 0.73.0, ferromotion-cloth | Differentiable Neo-Hookean tet FEM on wgpu for physical AI | MIT OR Apache-2.0 (repo LICENSE-MIT and LICENSE-APACHE) | yes | 2026-09-15 | No: graphics/robotics soft bodies |
| gizmo-physics-soft 0.10.0 | FEM tets and XPBD for a game engine | MIT OR Apache-2.0 | yes | 2026-08-16 | No |
| oxiphysics-fem 0.1.2, oxicuda-pde 0.5.5 | FEM for the OxiPhysics engine; CUDA PDE solvers | Apache-2.0 | yes | 2026-06-06; 2026-08-13 | No |
| pyrucast 0.10.0 | FEM inspired by Cast3M, exposed to Python; uses faer | MPL-2.0 | file-level copyleft: human decision | 2026-09-24; 0 stars | No: MPL, no track record |
| sim-lib-femm-* 0.4–0.5 | FEMM-style 2D magnetics, electrostatics, heat | MPL-2.0 | human decision | 2026-09-04 | No: 2D, low-frequency electromagnetics |
| math-fem 0.4.0 (+ math-solvers, math-xem-common) | Multigrid Helmholtz FEM for room acoustics | math-fem GPL-3.0-or-later | **no** | 2026-03-11 | Excluded: GPL |
| lobatto 0.1.3 | Gauss–Lobatto points and spectral-element basis | LGPL-3.0-only | **no** | 2026-07-29 | Excluded: LGPL |
| gmt-fem 5.2.2, gmt_dos-clients_fem, fem-macros, fem-cuda-solver | State-space models built from the Giant Magellan Telescope's FEM (a Nastran-style modal model), not a solver | MIT | yes | 2026-04-25 / 2026-08-25 | No for rumi: it is phos-core-side integrated modelling |
| rlx-fem 0.2.16 | Nonlinear scalar P1 on triangles | MIT OR Apache-2.0 | yes | 2026-09-16, single release | No: 2D scalar |
| section-properties 0.4.0 | Beam cross-section properties by 2D FE | MIT | yes | 2026-09-23 | No |
| solid-mechanics 0.1.0, dualis-elastic 0.14.0, pantometry-elastic 0.22.0 | Mechanics-of-materials helpers; "elasticity as a field" | MIT OR Apache-2.0 | yes | 2026-06-02; 2026-08-19; 2026-09-26 | No: not general FEM |
| bevyistr 0.2.0 | Bevy pre/post-processor for FrontISTR | MIT | yes | 2026-09-20 | No: GUI |
| duckbubble 0.1.2 | Interface to external FEM software | MIT OR Apache-2.0 | yes | 2023-02-23 | No |
| calfem 0.0.0-reserved | Name reservation, no code | non-standard | no | 2024-06-03 | No |
| weka 0.1.0 | "Pure-Rust port of Shewchuk's Triangle", for FEA meshing | MIT on crates.io and repo (https://github.com/TomSimpsonNZ/weka/blob/HEAD/weka/LICENSE) | **no** | 2026-08-16, single release | Excluded: a port of Triangle, whose licence bars commercial use (09-research-backlog); the MIT label does not clear that. Meshing: #28 |

### Findings
- deal.II's LICENSE.md now offers Apache-2.0 WITH LLVM-exception as well as LGPL-2.1-or-later, but the
  relicensing issue (dealii/dealii#16665) is open and some files keep their own licence. CLAUDE.md and
  ADR-0002 still say "never read" deal.II. Leave it excluded until the human amends ADR-0002 (#28 can flag
  it); `06-licenses.md` also lists it as LGPL only.
- crates.io licence metadata disagrees with the repository's licence file for vcad (MIT vs Apache-2.0)
  and runmat (MIT vs Apache-2.0); finite_element_method has no licence file at all. Read the repository
  file, not just `license =` in the manifest, before depending on a young crate.
- russell_sparse is a hidden GPL link: gemlab, pmsim and tpt-fem-sparse depend on it, so it always pulls
  in UMFPACK (GPL-2.0+). `cargo deny` catches the Rust crate but not the C library it links; check
  `-sys`-style dependencies by hand.
- No Rust crate is a maintained, general 3D thermal-structural FEM framework. fenris came closest and has
  had no release since 2023-09.

### FEM-framework conclusion (input to ADR-0016, #28)
Nothing to depend on. No Rust crate is mature enough, and every mature framework but MFEM is GPL or
LGPL (deal.II's Apache option is pending the human). This supports ADR-0006's in-house FEM on faer.
Two uses remain: MFEM (BSD-3) and fenris (MIT/Apache-2.0) as reading and porting sources for element
formulas and quadrature, and CalculiX (GPL-2.0, subprocess, plain-text `.inp`/`.frd`) as the external
cross-check oracle for E6-06 (#37), with Elmer as the fallback.

## Meshing

Licence: upstream licence file, licence page or README, checked 2026-09-27; crates.io metadata for crates.
Maintenance: GitHub API (last push, latest release) or crates.io (last release), 2026-09-27. "Use" is what
ADR-0002 allows. Only licence files, READMEs, product pages, user guides and papers were read; no mesher
source. "(unverified)" marks a cell from general knowledge that no page read today confirms.

### Mesh generators (C, C++)

| Candidate | What it is | Licence (verified at) | Use | Maintenance | Fit for rumi |
|---|---|---|---|---|---|
| Gmsh 4.15.2 (in use, ADR-0005) | 1D–3D mesher with a CAD layer; reads STEP through its built-in OpenCASCADE; Delaunay, frontal and HXT tet algorithms (unverified); MSH 2/4 (rumi reads MSH), VTK, UNV and more (unverified) | GPL-2.0-or-later with an exception for linking Netgen, METIS, OpenCASCADE and ParaView (https://gmsh.info/LICENSE.txt; https://gmsh.info/ "version 4.15.2, 24 March 2026"). Commercial licence exists (06-licenses.md; not rechecked) | subprocess only | 4.15.2 on 2026-03-24; Université de Liège / Louvain team | **Keep as the temporary mesher and oracle** (`rumi-mesh-gmsh`, `tools/oracle-gmsh`, pin 4.15.2). It also does rumi's STEP import today, through its OCCT |
| HXT (papers) | Parallel Delaunay tet generation: Hilbert-sorted incremental insertion, then parallel refinement and optimisation. Marot, Pellerin, Remacle, "One machine, one minute, three billion tetrahedra", IJNME 2019, https://arxiv.org/abs/1805.08831; Marot and Remacle, "Quality tetrahedral mesh generation with HXT", 2020 (unverified title) | Paper: arXiv. Code ships inside Gmsh; Gmsh's LICENSE.txt names no separate HXT licence, so treat it as GPL-2.0+ | read the papers; never the code | code in Gmsh | **Reading source** for `rumi-mesh-tet` (E4-06 onwards), if speed ever matters. 04-meshing.md says HXT speed is not needed |
| TetGen 1.5.0 | Constrained Delaunay tet mesher, boundary recovery, quality refinement | AGPL-3.0-or-later; commercial licence for a one-time fee from WIAS (https://wias-berlin.de/software/tetgen/1.5/FAQ-license.html) | **do not read** (CLAUDE.md); subprocess allowed by licence but not planned | 1.5.0 on 2013-11-04 (https://wias-berlin.de/software/tetgen/) | No. Its algorithm is published in Si's papers (Si 2015, in 07-references.md), which `rumi-mesh-tet` follows |
| Netgen 6.2.2604 | Advancing-front surface and volume mesher, with an OCC geometry kernel; Python front end with NGSolve (unverified) | LGPL-2.1 (GitHub licence detection on https://github.com/NGSolve/netgen, LICENSE) | subprocess only; do not read (CLAUDE.md) | release v6.2.2604 on 2026-04-30; pushed 2026-09-25; 395 stars, 116 open issues | No. Gmsh already covers the fallback role; a second GPL-family subprocess adds nothing now |
| MMG 5.8.0 | Remeshing and metric adaptation of surface and tet meshes (mmg2d, mmgs, mmg3d); level-set discretisation (unverified) | LGPL-3.0-or-later (https://raw.githubusercontent.com/MmgTools/mmg/develop/LICENSE) | subprocess only | release v5.8.0 on 2024-10-31; pushed 2026-09-25; 487 stars | Not now. A candidate subprocess post-processor if in-house sliver removal (E4-09) falls short; its adaptation papers are readable |
| Triangle (Shewchuk; 1.6, unverified) | 2D constrained Delaunay and quality mesher | Copyrighted; "may not be sold or included in commercial products without a license" (https://www.cs.cmu.edu/~quake/triangle.html). Its predicates are public domain (same page) | **no** (rumi may be sold and included in products, ADR-0096; ADR-0016) | stable, unchanged for years (unverified) | No. Shewchuk's papers on Delaunay refinement are the lawful source; the predicates are already in `robust` |

### Rust meshing crates

Search: crates.io API for "tetrahedral", "tetrahedralization", "delaunay 3d", "tetrahedral mesh", "mesh
generation" and "constrained delaunay", 2026-09-27. Rows: the backlog's crates, every 3D (tet) generator
found, and the 2D CDTs a surface mesher could use. Graphics-only triangulators (polygon fill, terrain, games)
are left out.

| Crate (version) | What it is | Licence (crates.io; repo) | Link? | Maintenance | Fit for rumi |
|---|---|---|---|---|---|
| spade 2.15.1 (workspace dependency) | 2D Delaunay, 2D CDT, Delaunay refinement, vertex removal, Voronoi, natural-neighbour interpolation; exact predicates by default (README) | MIT OR Apache-2.0 (crates.io; README; repo LICENSE-MIT and LICENSE-APACHE, https://github.com/Stoeoef/spade) | yes | release 2026-03-24; 19.8M downloads, 339 stars, 16 open issues; one principal author | **Use** for the per-face parametric-space CDT in `rumi-mesh-surf` (E4-05, which already names it), or as its oracle if rumi writes its own; also the cross-section CDT of `rumi-mesh-axi` (E4-13). No 3D |
| robust 1.2.0 (in use) | Shewchuk's adaptive orient2d/3d, incircle, insphere | MIT OR Apache-2.0 (crates.io; https://github.com/georust/robust) | yes | release 2025-05-10; 24.7M downloads | **Keep** behind `rumi-predicates` (ADR-0007) |
| delaunator 1.1.0 | 2D Delaunay of points (port of Mapbox Delaunator); no constraints | ISC (crates.io; https://github.com/mourner/delaunator-rs) | yes | release 2026-05-12 | No: no constrained edges, which trimmed faces need |
| cdt 0.1.0 (foxtrot) | 2D Delaunay and CDT with exact predicates (README) | MIT OR Apache-2.0 (crates.io; foxtrot README) | yes | single release 2021-06-25; foxtrot pushed 2022-09-06 | No as a dependency (unmaintained); spade does more |
| tritet 3.4.0 | Rust wrapper of Triangle (always) and TetGen (feature `with_tetgen`); C code vendored in `c_code/` | "Without Tetgen, MIT. With Tetgen, AGPL" (README, https://github.com/cpmech/tritet); crates.io "MIT OR AGPL-3.0" | **no** | release 2026-09-24 | Excluded: the MIT half still compiles Triangle, whose licence bars commercial use; the other half is AGPL. Same trap as weka |
| weka 0.1.0 | "Pure-Rust port of Shewchuk's Triangle" (#27's table) | MIT label (crates.io; repo) | **no** | single release 2026-08-16 | Excluded: a port of Triangle; see the open question in ADR-0016 |
| delaunay 0.8.2 | d-dimensional Delaunay triangulations and convex hulls, exact predicates, deterministic degeneracy handling (description) | BSD-3-Clause (crates.io; https://github.com/acgetchell/delaunay) | yes | release 2026-09-15; 30 versions | Watch: the only active, permissive 3D Delaunay crate. Unconstrained (no boundary recovery, no refinement), so it is at most an oracle for `rumi-mesh-tet`'s Bowyer-Watson core (E4-06) |
| dd-delaunay 0.1.1 | d-dimensional Delaunay, "inspired by CGAL" | BSD-3-Clause (crates.io) | licence yes, provenance unclear | single release 2025-03-27 | No. CGAL's triangulation packages are GPL; do not read it to find out how close the inspiration is |
| rita 0.2.1 | 2D and 3D randomised incremental triangulation | MIT (crates.io; https://github.com/glennDittmann/rita) | yes | release 2025-04-29; 5k downloads | No: research-grade, unconstrained |
| simple_delaunay_lib 0.2.0 | 2D and 3D Delaunay | MIT (crates.io) | yes | release 2024-02-02 | No: stale, unconstrained |
| tpt-fem-mesh-gen 0.1.0 | "Dependency-free 3D tetrahedral mesh generation": Delaunay tetrahedralisation and structured meshes (description) | MIT OR Apache-2.0 (crates.io; tpt-fem repo, #27's table) | yes | single release 2026-08-23; 61 downloads | No: no track record (see tpt-fem in #27's table) |
| gaia-mesh 0.4.0 | Watertight CFD meshes for millifluidic devices, BSP-based | MIT OR Apache-2.0 (crates.io) | yes | release 2026-08-11 | No: domain-specific |
| outram-park-fork-cfmesh 0.0.1 | Rust port of cfMesh | GPL-3.0-only (crates.io) | **no** | single release 2026-08-04 | Excluded: GPL |
| shull 0.3.0 | Sweep-hull Delaunay, 2D and 3D | GPL-3.0-only (crates.io) | **no** | release 2026-07-08 | Excluded: GPL |
| ogeom-mesh 0.3.4, kika 0.7.1, neco-cdt 0.1.0, ghx_constrained_delaunay 0.2.0, i_triangle 0.49.0 | 2D CDTs; ogeom-mesh does per-face edge discretisation and CDT for a B-rep, like E4-05 | MIT OR Apache-2.0, MIT (neco-cdt) (crates.io) | yes | 2026 releases except ghx (2025-03-13) | No: spade covers 2D CDT with more users. ogeom-mesh is worth a look as a design reference for E4-05 |

### Findings
- No permissive tet mesher exists to depend on, in Rust or C/C++. Every mature one is GPL (Gmsh, with HXT
  inside), AGPL (TetGen) or LGPL (Netgen, MMG); the permissive Rust 3D crates are unconstrained Delaunay
  only. This supports ADR-0005: in-house `rumi-mesh-tet` from papers, Gmsh as the subprocess fallback.
- 2D is solved: spade (MIT/Apache-2.0, exact predicates, CDT and refinement) is already in
  `[workspace.dependencies]` and fits the per-face CDT of `rumi-mesh-surf`.
- Licence labels lie in two new ways: tritet and weka carry MIT on crates.io but contain or port Triangle,
  whose non-commercial clause survives any wrapper; cadrum and occt-wasm (CAD table below) carry MIT and
  bundle OCCT (LGPL). Check what a crate compiles or ports, not just its `license =`.
- Gmsh's licence exception covers linking Netgen, METIS, OpenCASCADE and ParaView into Gmsh; it does not
  weaken the GPL for rumi. Subprocess use (ADR-0005) is unaffected.

## CAD and STEP

Same sources and dates as above. The OCCT rows come from OCCT 8.0.1's user guides (docs, not source).

| Candidate | What it is | Licence (verified at) | Use | Maintenance | Fit for rumi |
|---|---|---|---|---|---|
| ruststep 0.4.0 (+ espr, ruststep-derive) | EXPRESS compiler (espr) and Part 21 deserialiser; the crate ships generated AP201 and AP203 modules only. The repo's `schemas/APs` holds AP201–AP240 EXPRESS (AP214 editions included) but **no AP242**. README: "still in experimental stage. DO NOT USE FOR PRODUCT"; serialisation and WHERE rules are TODO (issues #13, #43); open issue #122 "Parse ap214" | Apache-2.0 (crates.io; repo LICENSE, https://github.com/ricosjp/ruststep). 06-licenses.md says MIT/Apache: wrong | yes | release 0.4.0 on 2024-09-20; last push 2025-03-19; 176 stars, 26 open issues | **Doubtful as the base of `rumi-step`.** E1-03 must parse the fixtures and ABC models before rumi depends on it; the fallback is an in-house Part 21 tokenizer plus hand-written entity mapping for the AP203/214/242 geometry and topology subset (the entities `rumi-brep` needs are few) |
| truck-stepio 0.3.0 | STEP I/O for truck; docs: "Shapes created by set operations cannot be output yet. Input will come further down the road" (docs.rs 0.3.0); master has a `step-to-mesh` example (README) | Apache-2.0 (crates.io; https://github.com/ricosjp/truck/blob/master/LICENSE) | yes | crates.io 0.3.0 on 2024-09-20; truck repo pushed 2026-09-07 (master ahead of crates.io); 1569 stars | Reading reference for mapping STEP entities to B-rep, not a dependency (released input is missing; tied to truck's types) |
| foxtrot | STEP viewer: parser generated from EXPRESS, triangulation by its `cdt` crate. README: "a proof-of-concept demo, not an industrial-strength CAD kernel… a handful of surfaces that it fails to triangulate"; "No one at Formlabs is paid to maintain this" | MIT OR Apache-2.0 (README; repo LICENSE-MIT and LICENSE-APACHE, https://github.com/Formlabs/foxtrot). 06-licenses.md says Apache-2.0 only | read, port | last push 2022-09-06; 341 stars | **Reading reference** (as ADR-0003 says) for STEP→surface→triangles |
| step-p21 0.1.1, step-io 0.2.4, stepperoni 0.1.0, cadmpeg-codec-step 0.5.5 | New Part 21 parsers; cadmpeg-codec-step claims AP203, AP214 and AP242 read and write | Apache-2.0; MIT OR Apache-2.0; MIT OR Apache-2.0; Apache-2.0 (crates.io) | yes | all first released 2026; 255–1113 downloads | Watch. None has a track record; E1-03 may compare one against ruststep on the same fixtures |
| OCCT 8.0.1 | C++ CAD kernel. STEP reader: AP214 CC2, AP203 "and some parts of AP242"; AP242 tessellated entities with `read.step.tessellated`; names, colours and assemblies through XDE (`STEPCAFControl_Reader`); ShapeFix shape healing runs after translation by default, tuned by `read.precision.mode`, `read.precision.val` (default 0.0001 mm), `read.maxprecision.val` (https://occt3d.com/dev/doc/overview/html/occt_user_guides__step.html). BRepMesh_IncrementalMesh: linear and angular deflection, relative mode, InParallel, MinSize, InternalVerticesMode, ControlSurfaceDeflection; one `Poly_Triangulation` per `TopoDS_Face`, edges discretised once and shared by the adjacent faces through `Poly_PolygonOnTriangulation` (https://occt3d.com/dev/doc/overview/html/occt_user_guides__mesh.html) | LGPL-2.1 with the Open CASCADE exception 1.0 (https://raw.githubusercontent.com/Open-Cascade-SAS/OCCT/master/LICENSE_LGPL_21.txt and OCCT_LGPL_EXCEPTION.txt) | subprocess only (ADR-0004); docs readable, source not | release V8.0.1 on 2026-07-30; pushed 2026-09-05; 2918 stars | **Keep as oracle and v1 backend** (ADR-0004). Per-face triangulations with shared edge polygons give exactly the face-tagged, watertight surface mesh the oracle protocol needs |
| pythonocc-core 8.0.1 | SWIG Python wrapper of OCCT 8.0.1; conda-forge; release notes: faster `ShapeTesselator` with parallel face processing, mesh face export (https://github.com/tpaviot/pythonocc-core/releases) | LGPL-3.0 (GitHub licence detection, https://github.com/tpaviot/pythonocc-core) | subprocess only | release 8.0.1 on 2026-09-23; 1975 stars, 297 open issues | **Not built**: ADR-0004 (accepted) uses Gmsh 4.15.2's OCCT 7.8.1 as the oracle; revisit only if a consumer needs `heal` or `tessellate` beyond Gmsh |
| opencascade 0.3.0, occt-sys 7.8.1 | Rust bindings that statically build OCCT | LGPL-2.1 (crates.io; https://github.com/bschwind/opencascade-rs) | **no** | release 2026-08-24/22 | Excluded: links OCCT (ADR-0004 says never linked) |
| cadrum 0.8.20, occt-wasm 4.0.0 | Rust CAD on statically linked OCCT; OCCT compiled to WebAssembly | MIT; MIT OR Apache-2.0 (crates.io) | **no** | 2026 releases | Excluded: the label is permissive, but both bundle OCCT (LGPL-2.1) |

### Findings
- ADR-0003's "STEP import is our own (`rumi-step` on `ruststep`)" rests on a crate that calls itself
  experimental, has not released in two years and ships no AP242 schema. Treat ruststep as unproven until
  E1-03 runs; plan for an in-house Part 21 reader as the fallback.
- OCCT through Gmsh's `occ` kernel (subprocess, ADR-0004) gives the oracle what it needs; pythonocc is not built. It does: AP203/214 and partial AP242 import,
  default ShapeFix healing, deflection-controlled per-face tessellation with shared edge nodes, so face ids
  survive into the mesh. rumi reaches OCCT only inside Gmsh; `tools/oracle-occt` does not exist.
- 06-licenses.md has three rows this section corrects: ruststep is Apache-2.0 only, foxtrot is MIT OR
  Apache-2.0, MMG is LGPL-3.0-or-later. Netgen (LGPL-2.1) and pythonocc-core (LGPL-3.0) are not in it.

## Recommendation (ADR-0016)

Keep the in-house strategy; nothing found justifies superseding ADR-0006, and the meshing and CAD findings
support ADR-0005, ADR-0003 and ADR-0004 as written, with one caveat on ruststep.

| Layer | Build in-house | Depend on (permissive) | Read or port (permissive, papers) | Subprocess oracle or fallback (GPL family) |
|---|---|---|---|---|
| Sparse solve | thin wrappers in `rumi-fem` | faer 0.24 (Cholesky, LU, CG) | — | MUMPS: open question |
| FEM | `rumi-fem` Tet4/Tet10, `rumi-thermal`, `rumi-structural` (ADR-0006) | — | MFEM, fenris | CalculiX (E6-06, #37); Elmer as fallback |
| Surface mesh | `rumi-mesh-surf` (ADR-0005) | spade (2D CDT), robust (predicates) | foxtrot, truck-meshalgo, ogeom-mesh; Shewchuk's papers | Gmsh 4.15.2 |
| Tet mesh | `rumi-mesh-tet` (ADR-0005) | — (delaunay 0.8 as a test oracle at most) | Si 2015, HXT papers, Shewchuk | Gmsh 4.15.2; MMG if slivers resist |
| STEP, B-rep | `rumi-step`, `rumi-brep` (ADR-0003) | ruststep only if E1-03 passes | openNURBS, truck, foxtrot | OCCT 7.8.1 through Gmsh 4.15.2's `occ` kernel (ADR-0004) |

Risks: faer's and spade's bus factor of one (mitigation: each stays behind a rumi function); ruststep's
maturity (mitigation: E1-03 decides, in-house Part 21 fallback); nested dissection and AMG for large 3D
solves (kryst watched). The human's open questions are listed in ADR-0016.
