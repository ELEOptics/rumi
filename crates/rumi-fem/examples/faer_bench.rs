//! faer sparse solver benchmark (spike #26, E1-04). Not production code.
//!
//! Builds SPD test matrices on an n×n×n grid of interior nodes with a 27-point stencil (diagonal 26,
//! -1 to every grid neighbour, Dirichlet boundary eliminated), which is denser than a Tet4 stiffness
//! (15 neighbours on Kuhn cubes) and so a conservative stand-in. The "block" matrices are L ⊗ C with
//! C = [[2,1,0],[1,2,1],[0,1,2]] (SPD), giving 3 coupled DOF per node like elasticity.
//! Each case solves A x = 1 with faer's sparse Cholesky, sparse LU and Jacobi-preconditioned CG
//! (faer's own `matrix_free::conjugate_gradient` with the inverse diagonal as preconditioner).
//! Single-threaded: the workspace builds faer without `rayon`.
//!
//! Rerun: `/usr/bin/time -l cargo run --release -p rumi-fem --example faer_bench`
//! (`-l` is macOS; `/usr/bin/time -v` on Linux). Peak memory is the process maximum RSS it prints,
//! reached by the largest case; `L entries` is the per-case Cholesky factor storage.

use std::time::Instant;

use faer::dyn_stack::{MemBuffer, MemStack};
use faer::linalg::solvers::Solve;
use faer::matrix_free::InitialGuessStatus;
use faer::matrix_free::conjugate_gradient::{
    CgParams, conjugate_gradient, conjugate_gradient_scratch,
};
use faer::sparse::linalg::cholesky::factorize_symbolic_cholesky;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Col, Mat, Par, Side};

const COUPLING: [[f64; 3]; 3] = [[2.0, 1.0, 0.0], [1.0, 2.0, 1.0], [0.0, 1.0, 2.0]];

/// 27-point grid Laplacian on n³ interior nodes, `dof` = 1 (scalar) or 3 (block, ⊗ COUPLING).
fn matrix(n: usize, dof: usize) -> SparseColMat<usize, f64> {
    let id = |i: usize, j: usize, k: usize| (i * n + j) * n + k;
    let mut t = Vec::new();
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                let row = id(i, j, k);
                for di in -1i64..=1 {
                    for dj in -1i64..=1 {
                        for dk in -1i64..=1 {
                            let (a, b, c) = (i as i64 + di, j as i64 + dj, k as i64 + dk);
                            let n = n as i64;
                            if a < 0 || b < 0 || c < 0 || a >= n || b >= n || c >= n {
                                continue;
                            }
                            let col = id(a as usize, b as usize, c as usize);
                            let v = if col == row { 26.0 } else { -1.0 };
                            if dof == 1 {
                                t.push(Triplet::new(row, col, v));
                            } else {
                                for (p, cp) in COUPLING.iter().enumerate() {
                                    for (q, cpq) in cp.iter().enumerate() {
                                        if *cpq != 0.0 {
                                            t.push(Triplet::new(3 * row + p, 3 * col + q, v * cpq));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let m = n * n * n * dof;
    SparseColMat::try_new_from_triplets(m, m, &t).expect("valid triplets")
}

fn rel_residual(a: &SparseColMat<usize, f64>, x: &Mat<f64>, b: &Mat<f64>) -> f64 {
    let r = a * x - b;
    r.norm_l2() / b.norm_l2()
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

fn main() {
    println!("faer 0.24.4 sparse benchmark, single-threaded, rhs = ones; times in ms");
    println!(
        "{:<6} {:>7} {:>9} {:<5} {:>10} {:>9} {:>11} {:>6} {:>9}",
        "kind", "dof", "nnz(A)", "solver", "factor_ms", "solve_ms", "L_entries", "iters", "rel_res"
    );
    let cases = [
        ("scalar", 1, 10),
        ("scalar", 1, 22),
        ("scalar", 1, 32),
        ("scalar", 1, 46),
        ("block", 3, 7),
        ("block", 3, 15),
        ("block", 3, 22),
        ("block", 3, 32),
    ];
    for (kind, dof, n) in cases {
        let a = matrix(n, dof);
        let m = a.nrows();
        let nnz = a.compute_nnz();
        let b = Mat::<f64>::from_fn(m, 1, |_, _| 1.0);
        let row = |solver: &str, f: f64, s: f64, l: String, it: String, x: &Mat<f64>| {
            println!(
                "{kind:<6} {m:>7} {nnz:>9} {solver:<5} {f:>10.1} {s:>9.1} {l:>11} {it:>6} {:>9.1e}",
                rel_residual(&a, x, &b)
            );
        };

        // Cholesky (reads the lower triangle). Factor storage from a separate, untimed symbolic pass.
        let l_entries = factorize_symbolic_cholesky(
            a.symbolic(),
            Side::Lower,
            Default::default(),
            Default::default(),
        )
        .expect("symbolic Cholesky")
        .len_val();
        let t = Instant::now();
        let llt = a.sp_cholesky(Side::Lower).expect("SPD");
        let f = ms(t);
        let t = Instant::now();
        let x = llt.solve(&b);
        row("llt", f, ms(t), l_entries.to_string(), "-".into(), &x);
        drop(llt);

        let t = Instant::now();
        let lu = a.sp_lu().expect("non-singular");
        let f = ms(t);
        let t = Instant::now();
        let x = lu.solve(&b);
        row("lu", f, ms(t), "-".into(), "-".into(), &x);
        drop(lu);

        // Jacobi CG from x = 0: setup = inverse diagonal. Stops at faer's default relative tolerance.
        let t = Instant::now();
        let mut inv_diag = Col::<f64>::zeros(m);
        for j in 0..m {
            let rows = a.row_idx_of_col_raw(j);
            let vals = a.val_of_col(j);
            for (r, v) in rows.iter().zip(vals) {
                if *r == j {
                    inv_diag[j] = 1.0 / v;
                }
            }
        }
        let f = ms(t);
        let t = Instant::now();
        let precond = inv_diag.as_diagonal();
        let op = a.as_ref();
        let mut x = Mat::<f64>::zeros(m, 1);
        let mut mem = MemBuffer::new(conjugate_gradient_scratch(precond, op, 1, Par::Seq));
        // Not `InitialGuessStatus::Zero`: in faer 0.24.4 that path never writes b into the residual
        // buffer, so CG iterates on uninitialised memory (fails or "converges" to garbage).
        let params = CgParams {
            initial_guess: InitialGuessStatus::MaybeNonZero,
            max_iters: m,
            ..Default::default()
        };
        let info = conjugate_gradient(
            x.as_mut(),
            precond,
            op,
            b.as_ref(),
            params,
            |_| {},
            Par::Seq,
            MemStack::new(&mut mem),
        )
        .expect("CG converges");
        row("cg", f, ms(t), "-".into(), info.iter_count.to_string(), &x);
    }
}
