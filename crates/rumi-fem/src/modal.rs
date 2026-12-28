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
    MODAL_EIGENVALUE, MODAL_MAX_ITERATIONS, MODAL_MAX_MODES, MODAL_RESIDUAL, MODAL_RIGID,
    MODAL_SHIFT,
};
use rumi_core::{BodyForce, Density, Frequency, Mass, Ratio, Temperature};
use rumi_mesh::{Axis, VolumeMesh};

use crate::Error;
use crate::elastic::{self, ElasticMaterial, Loads, nodes_m};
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
fn m_orthonormalise(
    m: &Symmetric,
    y: &mut [Vec<f64>],
    state: &mut u64,
) -> Result<Vec<Vec<f64>>, Error> {
    let q = y.len();
    let mut my: Vec<Vec<f64>> = Vec::with_capacity(q);
    for j in 0..q {
        let mut accepted = false;
        for _attempt in 0..=q {
            let mut size = [0.0; 2];
            let (done, rest) = y.split_at_mut(j);
            let column = &mut rest[0];
            for pass_size in &mut size {
                for (yk, myk) in done.iter().zip(&my) {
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
            y[j] = (0..y[j].len()).map(|_| next_uniform(state)).collect();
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

/// What the iteration returns: the eigenvalues and M-orthonormal vectors of the wanted modes on the
/// free components, the iteration count and each mode's residual.
struct Converged {
    lambda: Vec<f64>,
    vectors: Vec<Vec<f64>>,
    iterations: usize,
    residual: Vec<f64>,
}

/// The lowest `count` eigenpairs of `K x = λ M x` (lower triangles, `n × n`, `count ≤ n`), ADR-0066's
/// iteration. `scale` is `tr(K) / tr(M)`.
fn iterate(k: &Symmetric, m: &Symmetric, scale: f64, count: usize) -> Result<Converged, Error> {
    let n = k.n();
    let mu = MODAL_SHIFT.ratio().value() * scale;
    let rigid_below = MODAL_RIGID.ratio().value() * scale;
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

    let q = (count + guard(count)).min(n);
    let mut state = SEED;
    let x: Vec<Vec<f64>> = (0..q)
        .map(|_| (0..n).map(|_| next_uniform(&mut state)).collect())
        .collect();
    let mut mx = m.apply_block(&x);
    let mut previous: Option<Vec<f64>> = None;
    for iteration in 1..=MODAL_MAX_ITERATIONS {
        // Y = (K + μ M)⁻¹ M X, then M-orthonormalised.
        let mut rhs = Mat::<f64>::from_fn(n, q, |i, j| mx[j][i]);
        llt.solve_in_place(rhs.as_mut());
        let mut y: Vec<Vec<f64>> = (0..q)
            .map(|j| (0..n).map(|i| rhs[(i, j)]).collect())
            .collect();
        // M-orthonormal, so the Ritz step's B is the identity to round-off.
        let my = m_orthonormalise(m, &mut y, &mut state)?;
        let ky = k.apply_block(&y);
        // Rayleigh–Ritz on the block's span with the unshifted K and M.
        let (lambda, c) = ritz(&gram(&y, &ky), &gram(&y, &my))?;
        let x = combine(&y, &c);
        mx = combine(&my, &c);
        let kx = combine(&ky, &c);

        let residual: Vec<f64> = (0..count)
            .map(|i| {
                let r: Vec<f64> = kx[i]
                    .iter()
                    .zip(&mx[i])
                    .map(|(kv, mv)| kv - lambda[i] * mv)
                    .collect();
                norm(&r) / norm(&kx[i]).max(mu * norm(&mx[i]))
            })
            .collect();
        let settled = |i: usize| {
            // A rigid-body mode's value is round-off, reported as zero: only its residual counts.
            lambda[i] <= rigid_below
                || previous.as_ref().is_some_and(|p| {
                    (lambda[i] - p[i]).abs() <= MODAL_EIGENVALUE.ratio().value() * lambda[i].abs()
                })
        };
        let done = (0..count).all(|i| residual[i] <= MODAL_RESIDUAL.ratio().value() && settled(i));
        if done {
            return Ok(Converged {
                lambda: lambda[..count].to_vec(),
                vectors: x.into_iter().take(count).collect(),
                iterations: iteration,
                residual,
            });
        }
        if iteration == MODAL_MAX_ITERATIONS {
            let worst = residual.iter().copied().fold(0.0, f64::max);
            return Err(Error::Modes {
                detail: format!(
                    "{count} modes did not converge in {MODAL_MAX_ITERATIONS} iterations (largest \
                     residual {worst:e}, wanted {:e}); ask for fewer modes or refine the mesh",
                    MODAL_RESIDUAL.ratio().value()
                ),
            });
        }
        previous = Some(lambda);
    }
    unreachable!("the loop returns at its last iteration")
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
/// under `rumi_core::tolerance::MODAL_RESIDUAL` and `MODAL_EIGENVALUE`. The same request gives the same
/// modes, bit for bit, on one build.
///
/// A body, or a part of it, that the held components do not fix has rigid-body modes: they come first,
/// at exactly 0 Hz ([`Modes::rigid`] counts them; `rumi_core::tolerance::MODAL_RIGID` judges them).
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
/// 48 bytes for each free component and each vector of the block beside the factor's, and the time grows faster than `count`.
pub fn solve_modes_at_most(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    density: &[Density],
    held: &[(usize, Axis)],
    count: usize,
    most: usize,
) -> Result<Modes, Error> {
    let exact = MassQuadrature::Exact;
    solve_modes_of(mesh, material, density, held, count, exact, most)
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
    let most = MODAL_MAX_MODES;
    solve_modes_of(mesh, material, density, held, count, quadrature, most)
}

/// [`solve_modes_with`] of at most `most` modes.
fn solve_modes_of(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    density: &[Density],
    held: &[(usize, Axis)],
    count: usize,
    quadrature: MassQuadrature,
    most: usize,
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
    modes_of(mesh, density, held, (count, most), quadrature, |xyz, e| {
        elastic::element_system(mesh, xyz, e, &material[e], &loads, [0.0; 3])
            .map(|(nodes, ke, _)| (nodes, ke))
    })
}

/// [`solve_modes`] for any element stiffness: `stiffness(xyz, e)` gives tet `e`'s nodes and stiffness
/// for `xyz` the node coordinates in m; `count` modes, refused over `most`. The part that does not know the material.
fn modes_of(
    mesh: &VolumeMesh,
    density: &[Density],
    held: &[(usize, Axis)],
    (count, most): (usize, usize),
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
    let converged = iterate(&k, &m, scale, count)?;

    let rigid_below = MODAL_RIGID.ratio().value() * scale;
    let rigid = converged
        .lambda
        .iter()
        .take_while(|l| **l <= rigid_below)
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
            let got = iterate(&k, &m, k.trace() / m.trace(), count).expect("modes");
            assert_eq!(got.lambda.len(), count);
            for (i, (got, want)) in got.lambda.iter().zip(&want).enumerate() {
                assert!(
                    (got - want).abs() <= MODAL_EIGENVALUE.ratio().value() * want,
                    "mode {i} of {count}: {got:e} against {want:e}"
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
