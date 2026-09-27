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
  ordering is the next step.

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
