//! Natural frequencies and mode shapes (ADR-0066): the lowest modes of `K φ = λ M φ` on the components
//! no support holds, by shift-and-invert subspace iteration with a Rayleigh–Ritz step, on faer's sparse
//! Cholesky and dense self-adjoint eigen-solver. `K` is the stiffness the static solve assembles, `M`
//! the consistent mass of `mass`. SI inside: m, kg, s; eigenvalues in (rad/s)².

use faer::diag::Diag;
use faer::dyn_stack::{MemBuffer, MemStack};
use faer::linalg::evd::{
    ComputeEigenvectors, EvdError, SelfAdjointEvdParams, self_adjoint_evd, self_adjoint_evd_scratch,
};
use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Side};
use rumi_core::tolerance::{
    MODAL_EIGENVALUE, MODAL_LEAST, MODAL_MAX_ITERATIONS, MODAL_MAX_MODES, MODAL_RESIDUAL,
    MODAL_RIGID, MODAL_ROUND_OFF, MODAL_SHIFT,
};
use rumi_core::{BodyForce, Density, Frequency, Mass, Ratio, Temperature};
use rumi_mesh::{Axis, VolumeMesh};

use crate::Error;
use crate::elastic::{self, ElasticMaterial, Loads, nodes_m};
use crate::free_motion::free_motions;
use crate::mass::{self, MassQuadrature};
use crate::tet4::Xyz;

/// The vectors the block carries beyond the wanted modes (ADR-0066, The guard): mode `i` converges at
/// the rate `(λ_i + μ) / (λ_{q+1} + μ)` for a block of `q`, so eight more put eight modes between the
/// last wanted one and the one that sets its rate.
const GUARD: usize = 8;

/// The vectors beyond `count` wanted modes. Up to [`MODAL_MAX_MODES`] it is [`GUARD`], so such a solve does not depend on the caller's
/// limit. Over that number it is as many as the modes (ADR-0104; Bathe 2013, eq. 19): the eigenvalues lie closer together the higher they
/// are, so a fixed guard converges ever more slowly, and one that grows with the count takes about as many iterations for any count.
fn guard(count: usize) -> usize {
    if count > MODAL_MAX_MODES {
        count
    } else {
        GUARD
    }
}

/// After this many iterations a solve is slow: more modes lie close to the wanted ones than the guard holds. From then on the Rayleigh–Ritz
/// step also searches the last block and the direction it moved in, which takes no more solves with the factor (ADR-0105; Knyazev, Toward
/// the Optimal Preconditioned Eigensolver, SIAM J. Sci. Comput. 23, 2001). A solve that ends before does not depend on it.
const SLOW: usize = 20;

/// A mode that only its own scale lets pass must also balance through the inverse: `‖φ − (λ + μ) (K + μ M)⁻¹ M φ‖_M · (λ + μ) / λ` is at most the
/// residual asked for, or [`MODAL_ROUND_OFF`] of its scale over its eigenvalue where that is more, but never more than this many times the residual
/// (dimensionless). Rounding limits this measure as well: with no allowance, 22 of 1,018 measured models more are refused, 10 of them one bar of 800
/// times its thickness. With ten times for every mode, 5 of the 638 that were solved before #3662 get shapes up to 5 times less accurate.
/// Proposed in change request #3662, which asks for it as a constant of `rumi_core::tolerance`; it moves there if that is accepted.
const INVERSE_OVER_RESIDUAL: f64 = 10.0;

/// How many iterations without a new lowest residual by the mesh's scale a solve goes on for, before it takes modes that only their own scales let
/// pass. While that residual falls, the modes still get better. Of 638 measured models that were solved before #3662, 16 get a less accurate shape
/// where the solve doesn't wait, by up to 1.9 times, 1 with a wait of 5 and none with 10. Proposed in change request #3662, like the one above.
const WAIT: usize = 10;

/// A column that keeps less than this fraction of its M-norm through a second Gram–Schmidt pass lay in
/// the span of the columns before it to round-off, and is reseeded: Kahan's criterion as Parlett gives it
/// ("twice is enough", The Symmetric Eigenvalue Problem, 1998, section 6.9), with his 1/√2. A column
/// that keeps more is orthogonal to working precision after the second pass.
const KEEP_AFTER_SECOND_PASS: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// The seed of the starting block's SplitMix64 stream: any fixed value makes a run repeat; this one is
/// the generator's own increment.
const SEED: u64 = 0x9E37_79B9_7F4A_7C15;

/// The lowest modes of a body ([`solve_modes`]), ascending in frequency.
#[derive(Debug, Clone, PartialEq)]
pub struct Modes {
    /// Each mode's natural frequency. A rigid-body mode is exactly 0 Hz.
    pub frequency: Vec<Frequency>,
    /// How many of the modes are rigid-body modes: the first `rigid` ones (the motions the supports
    /// leave free; six for a body nothing holds).
    pub rigid: usize,
    /// Each mode's shape: `shape[i][n]` is `[x, y, z]` at node `n` (indexed like `mesh.nodes`),
    /// dimensionless and scaled to a modal mass of 1 kg, `φ_iᵀ M φ_j = δ_ij` kg, with the sign that makes
    /// its largest component positive. Zero at a held component.
    pub shape: Vec<Vec<[Ratio; 3]>>,
    /// Each mode's participation factor along x, y and z: `φ_iᵀ M r / (1 kg)` for `r` the unit
    /// translation along the axis, over every component (held ones included, so the mass a moving
    /// support drags is counted).
    pub participation: Vec<[Ratio; 3]>,
    /// Each mode's effective mass along x, y and z: the participation squared, times the modal mass of
    /// 1 kg. Over all the modes of a held body it sums to the mass that can move along the axis.
    pub effective_mass: Vec<[Mass; 3]>,
    /// The body's mass, `Σ ρ V`.
    pub total_mass: Mass,
    /// How many iterations the solve took.
    pub iterations: usize,
    /// Each mode's residual when the solve stopped, `‖K φ − λ M φ‖₂ / max(‖K φ‖₂, μ ‖M φ‖₂)` (at most
    /// `rumi_core::tolerance::MODAL_RESIDUAL`).
    pub residual: Vec<Ratio>,
}

/// The lower triangle of a symmetric sparse matrix, in compressed columns.
struct Symmetric {
    col_ptr: Vec<usize>,
    row_idx: Vec<usize>,
    val: Vec<f64>,
}

impl Symmetric {
    /// From lower-triangle triplets of an `n × n` matrix; entries given twice are summed.
    fn new(n: usize, triplets: &[Triplet<usize, usize, f64>]) -> Result<Self, Error> {
        let m = SparseColMat::<usize, f64>::try_new_from_triplets(n, n, triplets).map_err(|e| {
            Error::Singular {
                detail: format!("{e:?}"),
            }
        })?;
        Ok(Self {
            col_ptr: m.symbolic().col_ptr().to_vec(),
            row_idx: m.symbolic().row_idx().to_vec(),
            val: m.val().to_vec(),
        })
    }

    fn n(&self) -> usize {
        self.col_ptr.len() - 1
    }

    /// The entries `(row, col, value)` of the lower triangle.
    fn entries(&self) -> impl Iterator<Item = (usize, usize, f64)> + '_ {
        (0..self.n()).flat_map(move |j| {
            (self.col_ptr[j]..self.col_ptr[j + 1]).map(move |k| (self.row_idx[k], j, self.val[k]))
        })
    }

    fn trace(&self) -> f64 {
        self.entries()
            .filter(|(i, j, _)| i == j)
            .map(|(_, _, v)| v)
            .sum()
    }

    /// The diagonal.
    fn diagonal(&self) -> Vec<f64> {
        let mut d = vec![0.0; self.n()];
        for (i, _, v) in self.entries().filter(|(i, j, _)| i == j) {
            d[i] = v;
        }
        d
    }

    /// `A x`.
    fn apply(&self, x: &[f64]) -> Vec<f64> {
        let mut y = vec![0.0; x.len()];
        for (i, j, v) in self.entries() {
            y[i] += v * x[j];
            if i != j {
                y[j] += v * x[i];
            }
        }
        y
    }

    fn apply_block(&self, x: &[Vec<f64>]) -> Vec<Vec<f64>> {
        x.iter().map(|col| self.apply(col)).collect()
    }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn norm(a: &[f64]) -> f64 {
    dot(a, a).sqrt()
}

/// The symmetric `q × q` matrix `aᵀ b` of two blocks (row-major): each pair's two products averaged, so
/// round-off does not leave it unsymmetric.
fn gram(a: &[Vec<f64>], b: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let q = a.len();
    let mut g = vec![vec![0.0; q]; q];
    for i in 0..q {
        for j in 0..=i {
            let v = 0.5 * (dot(&a[i], &b[j]) + dot(&a[j], &b[i]));
            g[i][j] = v;
            g[j][i] = v;
        }
    }
    g
}

/// The Ritz pairs of the dense pencil `A c = λ B c` (`A` symmetric, `B` symmetric positive definite,
/// both `q × q`): the eigenvalues ascending and the coefficient vectors `c_j` (as columns: `c[j]`),
/// B-orthonormal. `B = G Gᵀ` by faer's dense Cholesky, then faer's self-adjoint eigen-solver ([`eigen`]) on
/// `G⁻¹ A G⁻ᵀ`, and `c = G⁻ᵀ u` by faer's triangular solves.
fn ritz(a: &[Vec<f64>], b: &[Vec<f64>]) -> Result<(Vec<f64>, Vec<Vec<f64>>), Error> {
    let q = a.len();
    let failed = |what: &str| Error::Modes {
        detail: format!("the Rayleigh–Ritz step failed: {what}"),
    };
    let llt = Mat::from_fn(q, q, |i, j| b[i][j])
        .llt(Side::Lower)
        .map_err(|e| failed(&format!("the block's vectors are not independent ({e:?})")))?;
    let g = llt.L();
    // G⁻¹ A, then (G⁻¹ (G⁻¹ A)ᵀ)ᵀ = G⁻¹ A G⁻ᵀ (A is symmetric).
    let mut z = Mat::from_fn(q, q, |i, j| a[i][j]);
    g.solve_lower_triangular_in_place(z.as_mut());
    let mut ct = z.transpose().to_owned();
    g.solve_lower_triangular_in_place(ct.as_mut());
    let dense = Mat::from_fn(q, q, |i, j| 0.5 * (ct[(i, j)] + ct[(j, i)]));
    let (values, mut c) = eigen(&dense).map_err(|e| failed(&format!("{e:?}")))?;
    if values.iter().any(|v| !v.is_finite()) {
        return Err(failed("a Ritz value is not finite"));
    }
    g.transpose().solve_upper_triangular_in_place(c.as_mut());
    let vectors = (0..q)
        .map(|j| (0..q).map(|i| c[(i, j)]).collect())
        .collect();
    Ok((values, vectors))
}

/// The eigenvalues, ascending, and the eigenvectors of the symmetric `a` (its lower triangle), as `Mat::self_adjoint_eigen` gives them but
/// by the QR iteration at every size. Over 128 rows faer 0.24.4 divides and conquers, which leaves the smallest pairs of a matrix
/// of many decades right only against its norm: on 300 rows over seven decades the lowest pair had a residual of 0.8 of itself, and with
/// QR 5e-9 (11-quirks.md). Those are the modes a modal solve wants.
fn eigen(a: &Mat<f64>) -> Result<(Vec<f64>, Mat<f64>), EvdError> {
    let n = a.nrows();
    let mut params: faer::Spec<SelfAdjointEvdParams, f64> = Default::default();
    params.recursion_threshold = usize::MAX;
    let par = faer::get_global_parallelism();
    let mut values = Diag::<f64>::zeros(n);
    let mut vectors = Mat::<f64>::zeros(n, n);
    let work = self_adjoint_evd_scratch::<f64>(n, ComputeEigenvectors::Yes, par, params);
    self_adjoint_evd(
        a.as_ref(),
        values.as_mut(),
        Some(vectors.as_mut()),
        par,
        MemStack::new(&mut MemBuffer::new(work)),
        params,
    )?;
    let values = values.column_vector();
    Ok(((0..n).map(|i| values[i]).collect(), vectors))
}

/// The block `cols · C`: column `j` is `Σ_k cols[k] c[j][k]`.
fn combine(cols: &[Vec<f64>], c: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = cols.first().map_or(0, Vec::len);
    c.iter()
        .map(|cj| {
            let mut out = vec![0.0; n];
            for (col, &w) in cols.iter().zip(cj) {
                for (o, v) in out.iter_mut().zip(col) {
                    *o += w * v;
                }
            }
            out
        })
        .collect()
}

/// One step of SplitMix64 (Steele, Lea and Flood 2014), mapped to (−1, 1).
pub(crate) fn next_uniform(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 11) as f64 + 0.5) / (1u64 << 53) as f64 * 2.0 - 1.0
}

/// Makes the block `y` M-orthonormal in place by Gram–Schmidt in the M inner product with one
/// re-orthogonalisation, and returns `M y`. A column the earlier ones span to round-off (it keeps less
/// than [`KEEP_AFTER_SECOND_PASS`] of its norm through the second pass, or has none) is replaced by the
/// next vector of the seed stream and orthogonalised again, so the block keeps its size and
/// `yᵀ M y = I`: the Rayleigh–Ritz step's `B` is then the identity to round-off whatever the block's
/// conditioning (a block that reaches the top of the spectrum, where shift-and-invert shrinks the top
/// modes' components below round-off of the bottom ones'). Fails only when no seed in a row of
/// `q` tries gives an independent column, which `q ≤ n` rules out but for round-off.
///
/// Only the first `q` columns are kept so. A later one that the earlier ones span is dropped: a random vector in its place would bring in
/// the top of the spectrum, whose rounding moves the lowest eigenvalues.
fn m_orthonormalise(
    m: &Symmetric,
    y: &mut Vec<Vec<f64>>,
    q: usize,
    state: &mut u64,
) -> Result<Vec<Vec<f64>>, Error> {
    m_orthonormalise_beside(&Known::default(), m, y, q, state)
}

/// [`m_orthonormalise`], and M-orthogonal to the modes that are `known`.
fn m_orthonormalise_beside(
    known: &Known,
    m: &Symmetric,
    y: &mut Vec<Vec<f64>>,
    q: usize,
    state: &mut u64,
) -> Result<Vec<Vec<f64>>, Error> {
    let mut my: Vec<Vec<f64>> = Vec::with_capacity(y.len());
    while my.len() < y.len() {
        let j = my.len();
        let mut accepted = false;
        for _attempt in 0..=q {
            let mut size = [0.0; 2];
            let (done, rest) = y.split_at_mut(j);
            let column = &mut rest[0];
            for pass_size in &mut size {
                let found = known.vectors.iter().zip(&known.m_vectors);
                for (yk, myk) in found.chain(done.iter().zip(&my)) {
                    let c = dot(myk, column);
                    for (v, w) in column.iter_mut().zip(yk) {
                        *v -= c * w;
                    }
                }
                *pass_size = dot(column, &m.apply(column)).max(0.0).sqrt();
            }
            if size[1].is_finite() && size[1] > 0.0 && size[1] >= KEEP_AFTER_SECOND_PASS * size[0] {
                y[j].iter_mut().for_each(|v| *v /= size[1]);
                accepted = true;
                break;
            }
            if j >= q {
                break;
            }
            y[j] = (0..y[j].len()).map(|_| next_uniform(state)).collect();
        }
        if !accepted && j >= q {
            y.remove(j);
            continue;
        }
        if !accepted {
            return Err(Error::Modes {
                detail: format!("block vector {j} stays in the span of the ones before it"),
            });
        }
        my.push(m.apply(&y[j]));
    }
    Ok(my)
}

/// The rigid-body motions of a mesh, which the solve does not have to look for (#3662).
#[derive(Default)]
struct Known {
    /// M-orthonormal, on the free components.
    vectors: Vec<Vec<f64>>,
    /// `M` times each.
    m_vectors: Vec<Vec<f64>>,
    residual: Vec<f64>,
    scale: Vec<f64>,
}

impl Known {
    /// The motions `x`, or none of them where one has an eigenvalue that rounding does not explain: that one is not free, and the solve looks for all.
    fn of(k: &Symmetric, m: &Symmetric, scale: f64, mut x: Vec<Vec<f64>>) -> Result<Self, Error> {
        let (q, mut state) = (x.len(), SEED);
        let m_vectors = m_orthonormalise(m, &mut x, q, &mut state)?;
        let (k_diagonal, m_diagonal) = (k.diagonal(), m.diagonal());
        let (mut residual, mut scales) = (Vec::with_capacity(q), Vec::with_capacity(q));
        for (x, mx) in x.iter().zip(&m_vectors) {
            let kx = k.apply(x);
            let own = own_scale(scale, &k_diagonal, &m_diagonal, x);
            if dot(x, &kx).abs() > MODAL_RIGID.ratio().value() * own {
                return Ok(Self::default());
            }
            residual.push(norm(&kx) / (MODAL_SHIFT.ratio().value() * own * norm(mx)));
            scales.push(own);
        }
        Ok(Self {
            vectors: x,
            m_vectors,
            residual,
            scale: scales,
        })
    }
}

/// What a mode's rounding goes with: the stiffness over mass of the components that move in it, `tr(K) / tr(M)` with each component weighted by its
/// square in the mode `x`. The whole mesh's, `scale`, is a floor, which a heavy and coarse part can bring far below a light and fine one's
/// (ADR-0105).
fn own_scale(scale: f64, k_diagonal: &[f64], m_diagonal: &[f64], x: &[f64]) -> f64 {
    let weighed = |d: &[f64]| x.iter().zip(d).map(|(x, d)| x * x * d).sum::<f64>();
    scale.max(weighed(k_diagonal) / weighed(m_diagonal))
}

/// What the iteration returns: the eigenvalues and M-orthonormal vectors of the wanted modes on the
/// free components, the iteration count and each mode's residual.
struct Converged {
    lambda: Vec<f64>,
    vectors: Vec<Vec<f64>>,
    iterations: usize,
    residual: Vec<f64>,
    /// Each mode's scale, which its rounding is judged by.
    scale: Vec<f64>,
}

/// The error of a solve that `rounds` iterations did not finish, which names the condition that failed: the residual, or where every residual
/// is small enough, the change of the eigenvalue; and the residual `wanted`, by the name of the setting. Fewer modes can help the first, not the second, whose rounding stays. `residual` and `drift` hold one number for each mode wanted, `drift` the last change of its
/// eigenvalue over the change allowed.
fn not_converged_to(wanted: f64, rounds: usize, residual: &[f64], drift: &[f64]) -> Error {
    // How many are over the limit (or not a number), and which is the largest.
    let over = |values: &[f64], limit: f64| {
        let n = values.iter().filter(|v| v.is_nan() || **v > limit).count();
        let largest = (0..values.len()).max_by(|&a, &b| values[a].total_cmp(&values[b]));
        (n, largest.unwrap_or(0))
    };
    let count = residual.len();
    let (why, slow) = match over(residual, wanted) {
        (0, _) => {
            let (n, i) = over(drift, 1.0);
            let why = format!(
                "the residuals are small enough, but the eigenvalue did not settle for {n} of {count}: mode {}'s last change is {:.3e} times \
                 what is allowed",
                i + 1,
                drift[i]
            );
            (why, false)
        }
        (n, i) => {
            let why = format!(
                "the residual is over the {wanted:e} wanted for {n} of {count}, the largest {:.3e} for mode {}",
                residual[i],
                i + 1
            );
            (why, true)
        }
    };
    let s = if count == 1 { "" } else { "s" };
    let advice = if slow && count > 1 {
        "; ask for fewer modes"
    } else {
        ""
    };
    Error::Modes {
        detail: format!(
            "{count} mode{s} did not converge in {rounds} iterations: {why}{advice} (mode_residual {wanted:e})"
        ),
    }
}

/// [`not_converged_to`] the default residual.
#[cfg(test)]
fn not_converged(rounds: usize, residual: &[f64], drift: &[f64]) -> Error {
    not_converged_to(MODAL_RESIDUAL.ratio().value(), rounds, residual, drift)
}

/// The refusal of a mode that rounding hides: `mode` counts from 1, `low` is its eigenvalue over its scale, and the supports leave
/// `motions` rigid-body motions, which all come before it.
fn too_low(mode: usize, low: f64, motions: usize) -> Error {
    Error::Modes {
        detail: format!(
            "mode {mode} is too low to tell from rounding: its eigenvalue is at most {:.1e} of its scale, tr(K) / tr(M) of what moves in it; it is \
             not a rigid-body mode, for the supports leave {motions} of those; a coarser mesh, a shorter or thicker part, or supports that are not almost in one \
             line raise it",
            low.max(0.0)
        ),
    }
}

/// [`iterate_to`] the default residual.
#[cfg(test)]
fn iterate(
    k: &Symmetric,
    m: &Symmetric,
    scale: f64,
    count: usize,
    motions: usize,
) -> Result<Converged, Error> {
    iterate_at_most(k, m, scale, (count, motions), MODAL_MAX_ITERATIONS)
}

/// [`iterate`] in at most `rounds` iterations.
#[cfg(test)]
fn iterate_at_most(
    k: &Symmetric,
    m: &Symmetric,
    scale: f64,
    asked: (usize, usize),
    rounds: usize,
) -> Result<Converged, Error> {
    let wanted = MODAL_RESIDUAL.ratio().value();
    iterate_to(k, m, scale, asked, rounds, wanted, Known::default())
}

/// The lowest `count` eigenpairs of `K x = λ M x` (lower triangles, `n × n`, `count ≤ n`), ADR-0066's
/// iteration. `scale` is `tr(K) / tr(M)`, and the first `motions` modes may be rigid-body modes. It ends when each residual is at most `wanted`
/// and each eigenvalue moved by at most as much less of itself as the defaults of the two limits are apart (ADR-0107), or fails after `rounds`
/// iterations. The modes that are `known` come first and count as found; there are at most `count` of them, and with any no other one is a rigid-body
/// mode.
///
/// The residual ‖K φ − λ M φ‖ is judged against the larger of ‖K φ‖ and `μ` ‖M φ‖, with `μ` from the mode's own scale (#3662). Where the mesh's scale
/// would not have let a mode pass, the residual may be rounding that hides an unfinished mode, one with a share of its neighbors in it. Such a mode
/// must balance through the inverse as well, where that rounding, which is spread over the highest modes, is small and the share is not.
fn iterate_to(
    k: &Symmetric,
    m: &Symmetric,
    scale: f64,
    (count, motions): (usize, usize),
    rounds: usize,
    wanted: f64,
    known: Known,
) -> Result<Converged, Error> {
    // What follows counts the modes still to find; `found` ones come before them.
    let found = known.vectors.len();
    let mut all = Converged {
        lambda: vec![0.0; found],
        vectors: Vec::new(),
        iterations: 0,
        residual: known.residual.clone(),
        scale: known.scale.clone(),
    };
    if count == found {
        all.vectors = known.vectors;
        return Ok(all);
    }
    let (count, motions) = (count - found, if found > 0 { 0 } else { motions });
    let settled = wanted * (MODAL_EIGENVALUE.ratio().value() / MODAL_RESIDUAL.ratio().value());
    let n = k.n();
    let mu = MODAL_SHIFT.ratio().value() * scale;
    let least = MODAL_LEAST.ratio().value();
    let (k_diagonal, m_diagonal) = (k.diagonal(), m.diagonal());
    let shifted: Vec<Triplet<usize, usize, f64>> = k
        .entries()
        .map(|(i, j, v)| Triplet::new(i, j, v))
        .chain(m.entries().map(|(i, j, v)| Triplet::new(i, j, mu * v)))
        .collect();
    let singular = |detail: String| Error::Singular { detail };
    let shifted = SparseColMat::<usize, f64>::try_new_from_triplets(n, n, &shifted)
        .map_err(|e| singular(format!("{e:?}")))?;
    let llt = shifted
        .sp_cholesky(Side::Lower)
        .map_err(|e| singular(format!("K + μ M: {e:?}")))?;

    let q = (count + guard(count)).min(n - found);
    let mut state = SEED;
    let x: Vec<Vec<f64>> = (0..q)
        .map(|_| (0..n).map(|_| next_uniform(&mut state)).collect())
        .collect();
    let mut mx = m.apply_block(&x);
    drop(x);
    let mut previous: Option<Vec<f64>> = None;
    // Once the solve is slow: the last block, the direction it moved in, and which of its vectors the search goes on for.
    let (mut last, mut direction): (Vec<Vec<f64>>, Vec<Vec<f64>>) = Default::default();
    let mut sought: Vec<usize> = (0..q).collect();
    let mut before = f64::INFINITY;
    // The last modes that only their own scales let pass, the lowest residual by the mesh's scale, and the iterations since.
    let (mut finished, mut lowest, mut waited): (Option<Converged>, f64, usize) =
        (None, f64::INFINITY, 0);
    let mut iteration = 0;
    // The blocks are dropped as soon as they are used: they are most of the memory beside the factor.
    loop {
        iteration += 1;
        // Y = (K + μ M)⁻¹ M X, then M-orthonormalised.
        let mut rhs = Mat::<f64>::from_fn(n, sought.len(), |i, j| mx[sought[j]][i]);
        drop(mx);
        llt.solve_in_place(rhs.as_mut());
        let mut y: Vec<Vec<f64>> = (0..sought.len())
            .map(|j| (0..n).map(|i| rhs[(i, j)]).collect())
            .collect();
        drop(rhs);
        let wide = !last.is_empty();
        if wide {
            // The last block comes first: it is M-orthonormal, so Gram–Schmidt leaves the others what they add to it.
            y = last.drain(..).chain(y).chain(direction.drain(..)).collect();
        }
        // M-orthonormal, so the Ritz step's B is the identity to round-off.
        let my = m_orthonormalise_beside(&known, m, &mut y, q, &mut state)?;
        let ky = k.apply_block(&y);
        // Rayleigh–Ritz on the block's span with the unshifted K and M.
        let (mut lambda, mut c) = ritz(&gram(&y, &ky), &gram(&y, &my))?;
        lambda.truncate(q);
        c.truncate(q);
        let x = combine(&y, &c);
        mx = combine(&my, &c);
        drop(my);
        let kx = combine(&ky, &c);
        drop(ky);

        // A Ritz value is never under the eigenvalue it goes to, so one this low is final.
        if let Some(i) = (motions..count).find(|&i| lambda[i] <= least * scale) {
            return Err(too_low(found + i + 1, lambda[i] / scale, found + motions));
        }
        let scales: Vec<f64> = x[..count]
            .iter()
            .map(|x| own_scale(scale, &k_diagonal, &m_diagonal, x))
            .collect();

        // The size of each residual, and what it is judged against with the shift of a scale.
        let left: Vec<f64> = (0..count)
            .map(|i| {
                let r: Vec<f64> = kx[i]
                    .iter()
                    .zip(&mx[i])
                    .map(|(kv, mv)| kv - lambda[i] * mv)
                    .collect();
                norm(&r)
            })
            .collect();
        let against = |i: usize, scale: f64| {
            norm(&kx[i]).max(MODAL_SHIFT.ratio().value() * scale * norm(&mx[i]))
        };
        let by_mesh: Vec<f64> = (0..count).map(|i| left[i] / against(i, scale)).collect();
        let mut residual: Vec<f64> = (0..count)
            .map(|i| left[i] / against(i, scales[i]))
            .collect();
        if residual.iter().all(|r| *r <= wanted) {
            for i in (0..count).filter(|&i| by_mesh[i] > wanted) {
                let mut z = Mat::<f64>::from_fn(n, 1, |a, _| mx[i][a]);
                llt.solve_in_place(z.as_mut());
                let e: Vec<f64> = (0..n)
                    .map(|a| x[i][a] - (lambda[i] + mu) * z[(a, 0)])
                    .collect();
                let size = dot(&e, &m.apply(&e)).max(0.0).sqrt();
                let inverse = size * (lambda[i] + mu) / lambda[i].abs();
                // Rounding leaves this much of the share as well, by which the mode may miss what is wanted, up to a limit.
                let rounding = MODAL_ROUND_OFF.ratio().value() * scales[i] / lambda[i].abs();
                let times = (rounding / wanted).clamp(1.0, INVERSE_OVER_RESIDUAL);
                residual[i] = residual[i].max(inverse / times);
            }
        }
        // Each eigenvalue's change over the change allowed. A rigid-body mode's value is round-off, reported as zero: only its residual counts.
        let drift: Vec<f64> = (0..count)
            .map(|i| {
                if i < motions && lambda[i] <= MODAL_RIGID.ratio().value() * scales[i] {
                    return 0.0;
                }
                let allowed =
                    (settled * lambda[i].abs()).max(MODAL_ROUND_OFF.ratio().value() * scales[i]);
                (previous.as_ref()).map_or(f64::INFINITY, |p| (lambda[i] - p[i]).abs() / allowed)
            })
            .collect();
        let done = (0..count).all(|i| residual[i] <= wanted && drift[i] <= 1.0);
        // A mode's own scale is known once the mode is.
        if (done || iteration >= rounds)
            && let Some(i) = (motions..count).find(|&i| lambda[i] <= least * scales[i])
        {
            return Err(too_low(
                found + i + 1,
                lambda[i] / scales[i],
                found + motions,
            ));
        }
        // The search goes on by the mesh's scale, and so does what ends it while that residual falls.
        let worst = by_mesh.iter().copied().fold(0.0, f64::max);
        waited = if worst < lowest { 0 } else { waited + 1 };
        lowest = lowest.min(worst);
        if done {
            finished = Some(Converged {
                lambda: lambda[..count].to_vec(),
                vectors: x[..count].to_vec(),
                iterations: iteration,
                residual: residual.clone(),
                scale: scales,
            });
        }
        let over = (done && worst <= wanted) || waited >= WAIT || iteration >= rounds;
        if over && let Some(modes) = finished.take() {
            all.lambda.extend(modes.lambda);
            all.vectors = known.vectors;
            all.vectors.extend(modes.vectors);
            all.iterations = iteration;
            all.residual.extend(modes.residual);
            all.scale.extend(modes.scale);
            return Ok(all);
        }
        if iteration >= rounds {
            // The known modes count, so that a mode's number is its own.
            let drift = [vec![0.0; found], drift].concat();
            all.residual.extend(residual);
            return Err(not_converged_to(wanted, rounds, &all.residual, &drift));
        }
        previous = Some(lambda);
        // A wide search divides by what little the new vectors add, which can bring in as much rounding as it gains. The search of one block
        // does not, so it takes the next iteration when the largest residual did not fall.
        let stalled = wide && worst >= before;
        before = worst;
        sought = (0..q).collect();
        if iteration >= SLOW && !stalled {
            // A mode whose residual is small enough stays in the last block, and nothing more is sought for it: what the solve and the
            // direction add to it is rounding.
            sought.retain(|&i| i >= count || by_mesh[i] > wanted);
            if wide && y.len() > q {
                let beyond: Vec<Vec<f64>> = sought.iter().map(|&i| c[i][q..].to_vec()).collect();
                direction = combine(&y[q..], &beyond);
            }
            last = x;
        }
    }
}

/// Each tet's nodes and stiffness (N/m, row-major, local dof `3 a + c`), as `elastic::element_system`
/// gives them.
type ElementStiffness = (Vec<usize>, Vec<f64>);

/// The lowest `count` natural frequencies and mode shapes of `mesh` with `material[t]` and `density[t]`
/// in tet `t` (indexed like `mesh.tets`), with the displacement components `held` (`(node, axis)`: the
/// components rollers and mounts hold, ADR-0019) removed from `K` and `M`. Tet4 and Tet10; the mass is
/// consistent ([`crate::inertia_force`]).
///
/// Shift-and-invert subspace iteration with a Rayleigh–Ritz step (ADR-0066): `K + μ M` is factored once
/// by sparse Cholesky with `μ = √ε · tr(K) / tr(M)`, a block of `count + 8` vectors from a fixed-seed
/// stream is iterated, and the solve stops when every wanted mode's residual and eigenvalue change are
/// under `rumi_core::tolerance::MODAL_RESIDUAL` and `MODAL_EIGENVALUE`, or the change is within rounding (`MODAL_ROUND_OFF`). After 20
/// iterations each one also searches the last block and the direction it moved in, for modes that lie close together, unless the one before it
/// gained nothing by that (ADR-0105). The residual is judged by the mode's own scale, so a light part beside a heavy one is not refused for its
/// rounding, and a mode that passes only for that must balance through the inverse too (#3662). The same
/// request gives the same modes, bit for bit, on one build.
///
/// A body, or a part of it, that the held components do not fix has rigid-body modes: they come first,
/// at exactly 0 Hz ([`Modes::rigid`] counts them). There are never more than the motions that the held components leave (tets that share a
/// face move together), and their shapes come from the geometry, so the iteration looks only for the other modes (#3662). A held part's low frequency is reported as it is, however low, until rounding hides it
/// (`rumi_core::tolerance::MODAL_LEAST`, [`Error::Modes`]; ADR-0105).
///
/// `count` of zero, above the number of free components or above `rumi_core::tolerance::MODAL_MAX_MODES`, a density that is not positive and finite
/// ([`Error::Material`]) and a solve that does not converge are refused ([`Error::Modes`] says why);
/// `material` or `density` not one per tet is [`Error::SourceLength`]; a held node outside the mesh is
/// [`Error::NodeOutOfRange`]; a free node in no tet is [`Error::Singular`], and a Tet10 with a non-positive
/// Jacobian [`Error::Folded`] (`Singular` when its corners are inverted). Modes are built on tets: a mesh with hexes or wedges is
/// [`Error::NotImplemented`], before any other check.
pub fn solve_modes(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    density: &[Density],
    held: &[(usize, Axis)],
    count: usize,
) -> Result<Modes, Error> {
    solve_modes_with(mesh, material, density, held, count, MassQuadrature::Exact)
}

/// [`solve_modes`] of at most `most` modes instead of `rumi_core::tolerance::MODAL_MAX_MODES`. Over that number the block has twice as
/// many vectors as modes instead of eight more (ADR-0104); up to it the solve is `solve_modes`'s, bit for bit. The memory is about
/// 48 bytes for each free component and each vector of the block beside the factor's, 88 in a solve of more than 20 iterations (ADR-0105), and
/// the time grows faster than `count`.
pub fn solve_modes_at_most(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    density: &[Density],
    held: &[(usize, Axis)],
    count: usize,
    most: usize,
) -> Result<Modes, Error> {
    let residual = MODAL_RESIDUAL.ratio();
    solve_modes_to(mesh, material, density, held, count, most, residual)
}

/// [`solve_modes_at_most`] with modes as accurate as `residual` asks, above 0 and below 1, instead of
/// `rumi_core::tolerance::MODAL_RESIDUAL`; the limit on an eigenvalue's last change goes along, a thousandth of it (ADR-0107). A larger one
/// takes fewer iterations. A frequency's error goes with its square, a shape's with the residual itself over the gap to the next mode, and a base
/// shake's response follows the shapes. Any other `residual`, and a solve that doesn't get there, is [`Error::Modes`], which names it
/// `mode_residual`.
pub fn solve_modes_to(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    density: &[Density],
    held: &[(usize, Axis)],
    count: usize,
    most: usize,
    residual: Ratio,
) -> Result<Modes, Error> {
    let residual = residual.value();
    if !(residual > 0.0 && residual < 1.0) {
        return Err(Error::Modes {
            detail: format!("mode_residual: {residual:e} must be a number above 0 and below 1"),
        });
    }
    let asked = Asked {
        count,
        most,
        residual,
    };
    solve_modes_of(mesh, material, density, held, asked, MassQuadrature::Exact)
}

/// [`solve_modes`] with the element mass integrated by `quadrature`: [`MassQuadrature::Exact`] is
/// [`solve_modes`], bit for bit; [`MassQuadrature::StiffnessRule`] is the mass some codes use
/// (CalculiX 2.23's), for comparing with them. The participation is taken with the same mass.
pub fn solve_modes_with(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    density: &[Density],
    held: &[(usize, Axis)],
    count: usize,
    quadrature: MassQuadrature,
) -> Result<Modes, Error> {
    let asked = Asked {
        count,
        most: MODAL_MAX_MODES,
        residual: MODAL_RESIDUAL.ratio().value(),
    };
    solve_modes_of(mesh, material, density, held, asked, quadrature)
}

/// How many modes are asked for, the most there may be, and the residual each must get down to.
#[derive(Clone, Copy)]
struct Asked {
    count: usize,
    most: usize,
    residual: f64,
}

/// [`solve_modes_with`] of the modes `asked` for.
fn solve_modes_of(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    density: &[Density],
    held: &[(usize, Axis)],
    asked: Asked,
    quadrature: MassQuadrature,
) -> Result<Modes, Error> {
    crate::tets_only(mesh, "modes on a mesh with hexes or wedges")?;
    if material.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: material.len(),
            nodes: mesh.tets.len(),
        });
    }
    // The stiffness is the static solve's, with no load.
    let n = mesh.nodes.len();
    let temperature = vec![Temperature::new(0.0); n];
    let body_force = vec![[BodyForce::new(0.0); 3]; n];
    let loads = Loads {
        temperature: &temperature,
        t_ref: Temperature::new(0.0),
        body_force: &body_force,
    };
    modes_of(mesh, density, held, asked, quadrature, |xyz, e| {
        elastic::element_system(mesh, xyz, e, &material[e], &loads, [0.0; 3])
            .map(|(nodes, ke, _)| (nodes, ke))
    })
}

/// [`solve_modes`] for any element stiffness: `stiffness(xyz, e)` gives tet `e`'s nodes and stiffness
/// for `xyz` the node coordinates in m; `asked.count` modes, refused over `asked.most`. The part that does not know the material.
fn modes_of(
    mesh: &VolumeMesh,
    density: &[Density],
    held: &[(usize, Axis)],
    Asked {
        count,
        most,
        residual,
    }: Asked,
    quadrature: MassQuadrature,
    stiffness: impl Fn(&[Xyz], usize) -> Result<ElementStiffness, Error>,
) -> Result<Modes, Error> {
    if count > most {
        let whose = if most == MODAL_MAX_MODES {
            "(rumi_core::tolerance::MODAL_MAX_MODES, ADR-0066)"
        } else {
            "here, as the caller asked"
        };
        return Err(Error::Modes {
            detail: format!("{count} modes asked; a modal solve computes at most {most} {whose}"),
        });
    }
    mass::check(mesh, density)?;
    let n = mesh.nodes.len();
    let mut is_held = vec![false; 3 * n];
    for &(node, axis) in held {
        if node >= n {
            return Err(Error::NodeOutOfRange { node, nodes: n });
        }
        is_held[3 * node + axis as usize] = true;
    }
    // Free component → equation number.
    let mut free = 0;
    let eq: Vec<Option<usize>> = is_held
        .iter()
        .map(|held| {
            (!held).then(|| {
                free += 1;
                free - 1
            })
        })
        .collect();
    if count == 0 || count > free {
        return Err(Error::Modes {
            detail: format!(
                "{count} modes asked of a model with {free} free displacement components"
            ),
        });
    }

    let xyz = nodes_m(mesh);
    let mut k_triplets = Vec::new();
    let mut m_triplets = Vec::new();
    let mut total_mass = 0.0;
    for (e, rho) in density.iter().enumerate() {
        let (nodes, ke) = stiffness(&xyz, e)?;
        let nd = 3 * nodes.len();
        let dofs: Vec<Option<usize>> = (0..nd).map(|p| eq[3 * nodes[p / 3] + p % 3]).collect();
        for (p, &i) in dofs.iter().enumerate() {
            let Some(i) = i else { continue };
            for (q, &j) in dofs.iter().enumerate() {
                // Lower triangle only: that is the side the Cholesky reads.
                if let Some(j) = j.filter(|&j| j <= i) {
                    k_triplets.push(Triplet::new(i, j, ke[p * nd + q]));
                }
            }
        }
        let (nodes, kernel) = mass::element_kernel(mesh, &xyz, e, quadrature)?;
        let nn = nodes.len();
        total_mass += rho.value() * kernel.iter().sum::<f64>();
        for (a, &na) in nodes.iter().enumerate() {
            for (b, &nb) in nodes.iter().enumerate() {
                let value = rho.value() * kernel[a * nn + b];
                for c in 0..3 {
                    if let (Some(i), Some(j)) = (eq[3 * na + c], eq[3 * nb + c])
                        && j <= i
                    {
                        m_triplets.push(Triplet::new(i, j, value));
                    }
                }
            }
        }
    }
    let k = Symmetric::new(free, &k_triplets)?;
    drop(k_triplets);
    let m = Symmetric::new(free, &m_triplets)?;
    drop(m_triplets);
    let (trace_k, trace_m) = (k.trace(), m.trace());
    if !(trace_k.is_finite() && trace_k > 0.0 && trace_m.is_finite() && trace_m > 0.0) {
        return Err(Error::Singular {
            detail: format!("tr(K) = {trace_k}, tr(M) = {trace_m}"),
        });
    }
    let scale = trace_k / trace_m;
    let (motions, shapes) = free_motions(mesh, &xyz, held, count);
    let mut on_free = Vec::with_capacity(shapes.len());
    for moved in shapes {
        let mut x = vec![0.0; free];
        for (node, by) in moved {
            for (c, v) in by.into_iter().enumerate() {
                if let Some(i) = eq[3 * node + c] {
                    x[i] = v;
                }
            }
        }
        on_free.push(x);
    }
    let known = Known::of(&k, &m, scale, on_free)?;
    let rounds = MODAL_MAX_ITERATIONS;
    let converged = iterate_to(&k, &m, scale, (count, motions), rounds, residual, known)?;

    let rigid = converged
        .lambda
        .iter()
        .take(motions)
        .zip(&converged.scale)
        .take_while(|(l, scale)| **l <= MODAL_RIGID.ratio().value() * **scale)
        .count();
    let frequency = converged
        .lambda
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let hz = if i < rigid {
                0.0
            } else {
                l.max(0.0).sqrt() / (2.0 * std::f64::consts::PI)
            };
            Frequency::new(hz)
        })
        .collect();

    let mut shape = Vec::with_capacity(count);
    let mut participation = Vec::with_capacity(count);
    let mut effective_mass = Vec::with_capacity(count);
    for vector in &converged.vectors {
        // The sign that makes the largest component positive (the first of equals).
        let mut largest = 0.0_f64;
        for v in vector {
            if v.abs() > largest.abs() {
                largest = *v;
            }
        }
        let sign = if largest < 0.0 { -1.0 } else { 1.0 };
        let full: Vec<[f64; 3]> = (0..n)
            .map(|node| std::array::from_fn(|c| eq[3 * node + c].map_or(0.0, |i| sign * vector[i])))
            .collect();
        // Γ_c = φᵀ M r_c: the sum of (M φ)'s component c over every node, held ones included.
        let m_phi = mass::apply(mesh, &xyz, density, &full, quadrature)?;
        let gamma: [f64; 3] = std::array::from_fn(|c| m_phi.iter().map(|node| node[c]).sum());
        participation.push(gamma.map(Ratio::new));
        effective_mass.push(gamma.map(|g| Mass::new(g * g)));
        shape.push(full.into_iter().map(|node| node.map(Ratio::new)).collect());
    }
    Ok(Modes {
        frequency,
        rigid,
        shape,
        participation,
        effective_mass,
        total_mass: Mass::new(total_mass),
        iterations: converged.iterations,
        residual: converged.residual.into_iter().map(Ratio::new).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tolerances::MODE_M_ORTHO_REL;

    /// Given the pencil `A = [[5, 2], [2, 2]]`, `B = [[2, 1], [1, 1]]`, whose characteristic polynomial
    /// is `(2 − λ)(3 − λ)`; when `ritz` solves it; then the values are 2 and 3 ascending and the vectors
    /// are B-orthonormal with `A c = λ B c`.
    /// oracle: closed-form det(A − λ B) = (5 − 2λ)(2 − λ) − (2 − λ)² = (2 − λ)(3 − λ)
    #[test]
    fn ritz_solves_a_two_by_two_pencil() {
        let a = vec![vec![5.0, 2.0], vec![2.0, 2.0]];
        let b = vec![vec![2.0, 1.0], vec![1.0, 1.0]];
        let (values, vectors) = ritz(&a, &b).expect("ritz");
        for (got, want) in values.iter().zip([2.0, 3.0]) {
            assert!((got - want).abs() <= MODE_M_ORTHO_REL * want, "{values:?}");
        }
        let times =
            |m: &[Vec<f64>], c: &[f64]| -> Vec<f64> { m.iter().map(|r| dot(r, c)).collect() };
        for (i, ci) in vectors.iter().enumerate() {
            for (j, cj) in vectors.iter().enumerate() {
                let want = if i == j { 1.0 } else { 0.0 };
                let got = dot(ci, &times(&b, cj));
                assert!(
                    (got - want).abs() <= MODE_M_ORTHO_REL,
                    "cᵢᵀ B cⱼ = {got} for {i}, {j}"
                );
            }
            let (ac, bc) = (times(&a, ci), times(&b, ci));
            for (x, y) in ac.iter().zip(&bc) {
                assert!(
                    (x - values[i] * y).abs() <= MODE_M_ORTHO_REL * values[i],
                    "{ac:?} {bc:?}"
                );
            }
        }
    }

    /// Given pencils of 100 to 300 rows whose values lie seven decades apart and whose rows are weakly coupled; when `ritz` solves them;
    /// then each pair holds to the residual that the solve asks of a mode, the lowest ones too.
    /// oracle: property `A c = λ c` with `B` the identity
    #[test]
    fn ritz_is_as_accurate_for_a_large_block_as_for_a_small_one() {
        for q in [100, 129, 300] {
            let mut state = SEED;
            let (mut a, mut b) = (vec![vec![0.0; q]; q], vec![vec![0.0; q]; q]);
            for i in 0..q {
                for j in 0..i {
                    a[i][j] = next_uniform(&mut state);
                    a[j][i] = a[i][j];
                }
                a[i][i] = 1e3 * (1.0 + i as f64).powi(3);
                b[i][i] = 1.0;
            }
            let (values, vectors) = ritz(&a, &b).expect("ritz");
            for (value, c) in values.iter().zip(&vectors) {
                let ac: Vec<f64> = a.iter().map(|row| dot(row, c)).collect();
                let rest: Vec<f64> = ac.iter().zip(c).map(|(x, y)| x - value * y).collect();
                let off = norm(&rest) / norm(&ac);
                assert!(
                    off <= MODAL_RESIDUAL.ratio().value(),
                    "{q} rows, value {value:e}: residual {off:e}"
                );
            }
        }
    }

    /// Both matrices of a cube of `n + 1` trilinear elements a side, of length 1, for a scalar field that is zero on its walls, and their
    /// eigenvalues in closed form, ascending. In one dimension the pencil `[-1, 2, -1] u = λ [1, 4, 1] / 6 u` has the eigenvectors
    /// `sin(j t)`, `t = k π / (n + 1)`, and the eigenvalues `6 (1 - cos t) / (2 + cos t)`; the cube's are the sums of three of them, so
    /// most of them come three or six times.
    fn cube(n: usize) -> (Symmetric, Symmetric, Vec<f64>) {
        let stiff = |i: usize, j: usize| [2.0, -1.0].get(i.abs_diff(j)).copied().unwrap_or(0.0);
        let mass = |i: usize, j: usize| {
            [4.0 / 6.0, 1.0 / 6.0]
                .get(i.abs_diff(j))
                .copied()
                .unwrap_or(0.0)
        };
        let at = |p: usize| [p / (n * n), p / n % n, p % n];
        let (mut k, mut m) = (Vec::new(), Vec::new());
        for i in 0..n * n * n {
            for j in 0..=i {
                let (a, b) = (at(i), at(j));
                if (0..3).any(|c| a[c].abs_diff(b[c]) > 1) {
                    continue;
                }
                let s: [f64; 3] = std::array::from_fn(|c| stiff(a[c], b[c]));
                let w: [f64; 3] = std::array::from_fn(|c| mass(a[c], b[c]));
                k.push(Triplet::new(
                    i,
                    j,
                    s[0] * w[1] * w[2] + w[0] * s[1] * w[2] + w[0] * w[1] * s[2],
                ));
                m.push(Triplet::new(i, j, w[0] * w[1] * w[2]));
            }
        }
        let line: Vec<f64> = (1..=n)
            .map(|k| (k as f64 * std::f64::consts::PI / (n as f64 + 1.0)).cos())
            .map(|c| 6.0 * (1.0 - c) / (2.0 + c))
            .collect();
        let mut values = Vec::new();
        for a in &line {
            for b in &line {
                values.extend(line.iter().map(|c| a + b + c));
            }
        }
        values.sort_by(f64::total_cmp);
        let matrix = |t: &[_]| Symmetric::new(n * n * n, t).expect("a matrix");
        (matrix(&k), matrix(&m), values)
    }

    /// Given a cube of trilinear elements whose eigenvalues are known, most of them three or six times over; when its lowest 100 and 200 of 512
    /// are asked for; then each is the closed form's, so none is wrong and no copy is missed.
    /// oracle: closed-form the sums of the one-dimensional element's eigenvalues ([`cube`])
    #[test]
    fn many_modes_of_a_cube_are_the_closed_form_s() {
        let (k, m, want) = cube(8);
        for count in [MODAL_MAX_MODES, 200] {
            let got = iterate(&k, &m, k.trace() / m.trace(), count, 0).expect("modes");
            assert_eq!(got.lambda.len(), count);
            for (i, (got, want)) in got.lambda.iter().zip(&want).enumerate() {
                assert!(
                    (got - want).abs() <= MODAL_EIGENVALUE.ratio().value() * want,
                    "mode {i} of {count}: {got:e} against {want:e}"
                );
            }
        }
    }

    /// As [`cube`], for a layer of `n × n × 1` nodes that is `stiffer` times stiffer through its thickness: the thickness adds the same number to
    /// every eigenvalue, so all of them lie close together against their size, as a thin held plate's do.
    fn layer(n: usize, stiffer: f64) -> (Symmetric, Symmetric, Vec<f64>) {
        let stiff = |i: usize, j: usize| [2.0, -1.0].get(i.abs_diff(j)).copied().unwrap_or(0.0);
        let mass = |i: usize, j: usize| {
            [4.0 / 6.0, 1.0 / 6.0]
                .get(i.abs_diff(j))
                .copied()
                .unwrap_or(0.0)
        };
        let (mut k, mut m) = (Vec::new(), Vec::new());
        for i in 0..n * n {
            for j in 0..=i {
                let (s0, s1) = (stiff(i / n, j / n), stiff(i % n, j % n));
                let (w0, w1) = (mass(i / n, j / n), mass(i % n, j % n));
                if w0 * w1 != 0.0 {
                    let (s2, w2) = (stiffer * stiff(0, 0), mass(0, 0));
                    k.push(Triplet::new(i, j, (s0 * w1 + w0 * s1) * w2 + w0 * w1 * s2));
                    m.push(Triplet::new(i, j, w0 * w1 * w2));
                }
            }
        }
        let line: Vec<f64> = (1..=n)
            .map(|k| (k as f64 * std::f64::consts::PI / (n as f64 + 1.0)).cos())
            .map(|c| 6.0 * (1.0 - c) / (2.0 + c))
            .collect();
        let mut values: Vec<f64> = (line.iter())
            .flat_map(|a| line.iter().map(move |b| a + b + 3.0 * stiffer))
            .collect();
        values.sort_by(f64::total_cmp);
        let matrix = |t: &[_]| Symmetric::new(n * n, t).expect("a matrix");
        (matrix(&k), matrix(&m), values)
    }

    /// Given the layers of 25 and 100 unknowns, too few for three whole blocks; when 1 to 91 modes are asked for; then they are found, for the
    /// search is as wide as the model allows (review of #3528: refused after 300 iterations).
    /// oracle: closed-form as above
    #[test]
    fn close_modes_of_a_small_model_are_found() {
        for (n, counts) in [(5, [1, 5, 10]), (10, [30, 50, 91])] {
            let (k, m, want) = layer(n, 100.0);
            for count in counts {
                let got = iterate(&k, &m, k.trace() / m.trace(), count, 0)
                    .unwrap_or_else(|e| panic!("{count} modes: {e}"));
                println!("{n}, {count}: {} iterations", got.iterations);
                for (got, want) in got.lambda.iter().zip(&want) {
                    assert!((got - want).abs() <= MODAL_EIGENVALUE.ratio().value() * want);
                }
            }
        }
    }

    /// `K` with the eigenvalues `low (1 + step i)` for `i` under 60 and 1 for the other 140, turned by one Householder reflection, so that no
    /// entry is zero and rounding reaches from the top of the spectrum to its bottom; `M` is the identity. The eigenvalues ascending.
    fn turned(low: f64, step: f64) -> (Symmetric, Symmetric, Vec<f64>) {
        let n = 200;
        let value = |i: usize| {
            if i < 60 {
                low * (1.0 + step * i as f64)
            } else {
                1.0
            }
        };
        let mut state = SEED;
        let v: Vec<f64> = (0..n).map(|_| next_uniform(&mut state)).collect();
        let vv = dot(&v, &v);
        let turn = |i: usize, j: usize| f64::from(u8::from(i == j)) - 2.0 * v[i] * v[j] / vv;
        let mut k = Vec::new();
        for i in 0..n {
            for j in 0..=i {
                // H D H = I + H (D - I) H, and D - I is zero past the 60th.
                let low: f64 = (0..60)
                    .map(|e| turn(i, e) * (value(e) - 1.0) * turn(j, e))
                    .sum();
                k.push(Triplet::new(i, j, low + f64::from(u8::from(i == j))));
            }
        }
        let m: Vec<_> = (0..n).map(|i| Triplet::new(i, i, 1.0)).collect();
        let matrix = |t: &[Triplet<usize, usize, f64>]| Symmetric::new(n, t).expect("matrix");
        (matrix(&k), matrix(&m), (0..n).map(value).collect())
    }

    /// Given close modes eight decades under the top of the spectrum in a matrix without a zero entry, where a wider search alone stalls: the
    /// residual stays at about 7e-6; when 1 and 10 modes are asked for; then they are found (review of #3528: refused after 300 iterations,
    /// though the search of one block finds them in 89 to 264).
    /// oracle: closed-form a reflection keeps the eigenvalues, which rounding moves by about ε times the largest
    #[test]
    fn a_wider_search_that_stalls_goes_on() {
        for (low, step, count) in [
            (1e-8, 0.01, 10),
            (1e-8, 0.02, 10),
            (1e-8, 0.04, 10),
            (1e-9, 0.04, 1),
        ] {
            let (k, m, want) = turned(low, step);
            let got = iterate(&k, &m, k.trace() / m.trace(), count, 0)
                .unwrap_or_else(|e| panic!("{low:e}, {step}, {count}: {e}"));
            println!("{low:e}, {step}, {count}: {} iterations", got.iterations);
            for (got, want) in got.lambda.iter().zip(&want) {
                assert!(
                    (got - want).abs() <= 100.0 * f64::EPSILON,
                    "{got:e}, want {want:e}"
                );
            }
        }
    }

    /// Given a layer whose 11 lowest eigenvalues lie within 2% of each other; when the lowest one, five and thirty are asked for; then each is
    /// the closed form's, and none is missed (#3528: the lowest one was not found in 300 iterations).
    /// oracle: closed-form the sums of the one-dimensional element's eigenvalues ([`layer`])
    #[test]
    fn modes_that_lie_close_together_are_the_closed_form_s() {
        let (k, m, want) = layer(30, 3.0);
        for count in [1, 5, 30] {
            let got = iterate(&k, &m, k.trace() / m.trace(), count, 0)
                .unwrap_or_else(|e| panic!("{count} modes: {e}"));
            println!("{count}: {} iterations", got.iterations);
            for (i, (got, want)) in got.lambda.iter().zip(&want).enumerate() {
                assert!(
                    (got - want).abs() <= MODAL_EIGENVALUE.ratio().value() * want,
                    "mode {i} of {count}: {got:e} against {want:e}"
                );
            }
        }
    }

    /// Given the layer of close eigenvalues; when its lowest mode, and its lowest five, are asked for in fewer iterations than they need; then the
    /// solve is refused, and the text names the residual as what failed. Fewer modes are advised for the five only.
    /// oracle: spec #3528: the message names the condition that failed, and advises fewer modes only when more than one was asked for
    #[test]
    fn a_solve_that_does_not_converge_says_which_condition_failed() {
        let (k, m, _) = layer(30, 3.0);
        for (count, modes, fewer) in [
            (1, "1 mode did not converge", false),
            (5, "5 modes did not converge", true),
        ] {
            match iterate_at_most(&k, &m, k.trace() / m.trace(), (count, 0), 4) {
                Err(Error::Modes { detail }) => {
                    println!("{detail}");
                    for part in [modes, "in 4 iterations", "the residual is over"] {
                        assert!(detail.contains(part), "{part}: {detail}");
                    }
                    assert_eq!(detail.contains("fewer modes"), fewer, "{detail}");
                }
                other => panic!("{count}: {:?}", other.map(|c| c.iterations)),
            }
        }
    }

    /// Given two modes whose residuals are small enough, the second one's eigenvalue still moving by three times what is allowed; when the error
    /// is written; then it names the eigenvalue of mode 2, and not the residual as what failed.
    /// oracle: spec #3528: the message names the condition that failed
    #[test]
    fn an_eigenvalue_that_does_not_settle_is_named() {
        let Error::Modes { detail } = not_converged(300, &[1e-9, 2e-9], &[0.5, 3.0]) else {
            panic!("another error");
        };
        println!("{detail}");
        for part in [
            "the eigenvalue did not settle for 1 of 2",
            "mode 2's",
            "3.000e0 times",
        ] {
            assert!(detail.contains(part), "{part}: {detail}");
        }
        assert!(!detail.contains("the residual is over"), "{detail}");
        assert!(!detail.contains("fewer modes"), "{detail}");
    }

    /// Given a block of two vectors to keep whose second repeats the first, and two more, of which one lies in the span of the others; when it is
    /// made M-orthonormal; then the second is replaced, the dependent one of the rest is dropped and the other stays, and `yᵀ M y` is the
    /// identity (#3528: a random vector in place of the dropped one kept the lowest eigenvalues of a slender beam moving).
    /// oracle: closed-form unit vectors, `M` diagonal
    #[test]
    fn a_dependent_vector_beyond_the_block_is_dropped() {
        let n = 6;
        let diagonal: Vec<_> = (0..n).map(|i| Triplet::new(i, i, 1.0 + i as f64)).collect();
        let m = Symmetric::new(n, &diagonal).expect("a matrix");
        let unit = |i: usize| -> Vec<f64> { (0..n).map(|k| f64::from(u8::from(k == i))).collect() };
        let mut y = vec![unit(0), unit(0), unit(0), unit(3)];
        let mut state = SEED;
        let my = m_orthonormalise(&m, &mut y, 2, &mut state).expect("a basis");
        assert_ne!(state, SEED, "the second vector was not replaced");
        assert_eq!((y.len(), my.len()), (3, 3));
        for (i, a) in y.iter().enumerate() {
            for (j, b) in my.iter().enumerate() {
                let want = if i == j { 1.0 } else { 0.0 };
                assert!(
                    (dot(a, b) - want).abs() <= MODE_M_ORTHO_REL,
                    "{i}, {j}: {}",
                    dot(a, b)
                );
            }
        }
    }

    /// Given a `B` that is not positive definite; when `ritz` runs; then it is `Error::Modes`.
    /// oracle: spec ADR-0066 (a block whose vectors are not independent fails the step, it is not solved)
    #[test]
    fn ritz_refuses_a_singular_b() {
        let a = vec![vec![1.0, 0.0], vec![0.0, 1.0]];
        let b = vec![vec![1.0, 1.0], vec![1.0, 1.0]];
        assert!(matches!(ritz(&a, &b), Err(Error::Modes { .. })));
    }
}
