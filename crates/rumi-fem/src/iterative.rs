//! The sparse symmetric positive definite solve of an elastic system: direct up to
//! [`ITERATIVE_ABOVE`] unknowns, above it conjugate gradients preconditioned by an incomplete Cholesky
//! factor with no fill (CR #3664).

use std::collections::BTreeMap;

use faer::linalg::solvers::Solve;
use faer::sparse::SparseColMat;
use faer::{Mat, Side};
use rumi_core::tolerance::{
    ITERATIVE_MAX_SHIFTS, ITERATIVE_RESIDUAL, ITERATIVE_SHIFT, RIGID_MOTION_REL,
};

use crate::Error;
use crate::mpc::{Constraint, Element};
use crate::tet4::Xyz;

/// Solves `K x = rhs` for the symmetric positive definite `K` given by its lower triangle: by [`direct`] up
/// to `above` unknowns ([`rumi_core::tolerance::ITERATIVE_ABOVE`]), above it by [`conjugate_gradient`], and by
/// [`direct`] when that does not converge in `max_iterations`. Every loop runs on one thread in a fixed order,
/// so a run reproduces its bits.
pub(crate) fn solve_with(
    k: &SparseColMat<usize, f64>,
    rhs: &[f64],
    above: usize,
    max_iterations: usize,
) -> Result<Vec<f64>, Error> {
    if rhs.len() > above
        && let Some(x) = conjugate_gradient(k, rhs, max_iterations)
    {
        // The preconditioner is dropped by now: the direct factor never sits beside it.
        return Ok(x);
    }
    direct(k, rhs)
}

/// A linear combination of [`moves_freely`]'s unknowns: `(unknown, coefficient)` terms.
type Combination = Vec<(usize, f64)>;

/// Whether some rigid motion of the parts is free (CR #3695): conjugate gradients would then return one of
/// many solutions, when the load balances, where the direct solve refuses. A part is the cells (the first
/// `cells` of `elements`) joined through shared nodes, so a mechanism inside one (cells that meet in a node or
/// an edge alone) is not seen. The other elements, the layers, hold a motion that strains them. Dof `3 n + c`
/// is node `n`'s component `c`, at `xyz[n]`; the dofs past the nodes are the rows' gaps.
///
/// With `q` the six motions of each part (and the value of each gap), every fixed component and row is an
/// equation `a · q = 0` and every layer an energy: their sum `qᵀ M q` is zero for a free motion, so a free
/// motion is there when `M`, less [`RIGID_MOTION_REL`] of its largest diagonal, has no Cholesky factor.
pub(crate) fn moves_freely(
    xyz: &[Xyz],
    elements: &[Element],
    cells: usize,
    prescribed: &[Option<f64>],
    rows: &[Constraint],
) -> bool {
    let (part, parts) = rigid_parts(xyz.len(), &elements[..cells]);
    // Each part's centre and size, which makes a rotation's column of the order of a translation's.
    let mut centre = vec![([0.0; 3], 0.0); parts];
    for (x, p) in xyz.iter().zip(&part) {
        if let Some(p) = *p {
            let (sum, count) = &mut centre[p];
            sum.iter_mut().zip(x).for_each(|(s, x)| *s += x);
            *count += 1.0;
        }
    }
    for (sum, count) in &mut centre {
        sum.iter_mut().for_each(|s| *s /= *count);
    }
    let mut size = vec![0.0_f64; parts];
    for (x, p) in xyz.iter().zip(&part) {
        if let Some(p) = *p {
            size[p] = (0..3).fold(size[p], |m, c| m.max((x[c] - centre[p].0[c]).abs()));
        }
    }

    // Dof `d` as a combination of the unknowns `q`. A dof of no part (a gap, or a node in no cell) is an
    // unknown of its own where a row names it.
    let mut others = BTreeMap::new();
    let mut motion = |d: usize| -> Combination {
        let (node, c) = (d / 3, d % 3);
        match part.get(node).copied().flatten() {
            Some(p) => {
                let r: [f64; 3] =
                    std::array::from_fn(|k| (xyz[node][k] - centre[p].0[k]) / size[p]);
                let (next, last) = ((c + 1) % 3, (c + 2) % 3);
                vec![
                    (6 * p + c, 1.0),
                    (6 * p + 3 + next, r[last]),
                    (6 * p + 3 + last, -r[next]),
                ]
            }
            None if prescribed[d].is_some() => Vec::new(),
            None => {
                let column = 6 * parts + others.len();
                vec![(*others.entry(d).or_insert(column), 1.0)]
            }
        }
    };

    let mut equations: Vec<Combination> = Vec::new();
    for (d, value) in prescribed.iter().enumerate() {
        if value.is_some() && part.get(d / 3).is_some_and(Option::is_some) {
            equations.push(motion(d));
        }
    }
    // A gap's dof follows the nodes'.
    let gaps = 3 * xyz.len();
    for row in rows {
        let dof = |(node, c): (usize, usize)| 3 * node + c;
        let mut equation = motion(dof(row.slave));
        let masters = row.terms.iter().map(|&(m, c)| (dof(m), c));
        for (d, c) in masters.chain(row.gap.map(|(g, c)| (gaps + g, c))) {
            equation.extend(motion(d).into_iter().map(|(i, v)| (i, -c * v)));
        }
        equations.push(equation);
    }
    let layers: Vec<(Vec<Combination>, &[f64])> = elements[cells..]
        .iter()
        .map(|(dofs, ke, _)| (dofs.iter().map(|&d| motion(d)).collect(), ke.as_slice()))
        .collect();

    let n = 6 * parts + others.len();
    let mut m = Mat::<f64>::zeros(n, n);
    for equation in &equations {
        for &(i, a) in equation {
            for &(j, b) in equation {
                m[(i, j)] += a * b;
            }
        }
    }
    for (motions, ke) in &layers {
        let nd = motions.len();
        // Over the layer's own largest stiffness, so that it counts like an equation's 1.
        let scale = (0..nd).fold(0.0_f64, |s, p| s.max(ke[p * nd + p]));
        if scale <= 0.0 {
            continue;
        }
        for (p, row) in motions.iter().enumerate() {
            for (q, column) in motions.iter().enumerate() {
                for &(i, a) in row {
                    for &(j, b) in column {
                        m[(i, j)] += a * ke[p * nd + q] * b / scale;
                    }
                }
            }
        }
    }
    let largest = (0..n).fold(0.0_f64, |s, i| s.max(m[(i, i)]));
    for i in 0..n {
        m[(i, i)] -= RIGID_MOTION_REL.ratio().value() * largest;
    }
    m.llt(Side::Lower).is_err()
}

/// The part of each of `nodes` nodes, `None` for a node in none of `cells`, and the number of parts: two
/// cells that share a node are in one part.
fn rigid_parts(nodes: usize, cells: &[Element]) -> (Vec<Option<usize>>, usize) {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut parent: Vec<usize> = (0..nodes).collect();
    let mut held = vec![false; nodes];
    for (dofs, ..) in cells {
        let first = root(&mut parent, dofs[0] / 3);
        for &d in dofs.iter().step_by(3) {
            held[d / 3] = true;
            let other = root(&mut parent, d / 3);
            parent[other] = first;
        }
    }
    let mut number = vec![None; nodes];
    let mut parts = 0;
    let part = (0..nodes)
        .map(|i| {
            held[i].then(|| {
                let r = root(&mut parent, i);
                *number[r].get_or_insert_with(|| {
                    parts += 1;
                    parts - 1
                })
            })
        })
        .collect();
    (part, parts)
}

/// Faer's sparse Cholesky.
fn direct(k: &SparseColMat<usize, f64>, rhs: &[f64]) -> Result<Vec<f64>, Error> {
    let llt = k.sp_cholesky(Side::Lower).map_err(|e| Error::Singular {
        detail: format!("{e:?}"),
    })?;
    let mut b = Mat::<f64>::from_fn(rhs.len(), 1, |i, _| rhs[i]);
    llt.solve_in_place(b.as_mut());
    Ok((0..rhs.len()).map(|i| b[(i, 0)]).collect())
}

/// Conjugate gradients on `K` scaled to a unit diagonal, preconditioned by its [`incomplete_cholesky`]
/// factor, until the scaled relative residual is at most [`ITERATIVE_RESIDUAL`]. `None` when it gets there
/// in no `max_iterations`, when a column has no positive diagonal, when no shift gives a factor, or when a
/// direction shows `K` is not positive definite.
fn conjugate_gradient(
    k: &SparseColMat<usize, f64>,
    rhs: &[f64],
    max_iterations: usize,
) -> Option<Vec<f64>> {
    let n = rhs.len();
    let (col_ptr, row_idx) = (k.symbolic().col_ptr(), k.symbolic().row_idx());
    let values = k.val();
    // Rows ascend in a column, so a lower triangle's column starts with its diagonal.
    let mut d = Vec::with_capacity(n);
    for j in 0..n {
        let first = col_ptr[j];
        if first == col_ptr[j + 1] || row_idx[first] != j || values[first] <= 0.0 {
            return None;
        }
        d.push(1.0 / values[first].sqrt());
    }
    let mut a = values.to_vec();
    for j in 0..n {
        for q in col_ptr[j]..col_ptr[j + 1] {
            a[q] *= d[j] * d[row_idx[q]];
        }
    }
    let shifts = (0..ITERATIVE_MAX_SHIFTS).scan(ITERATIVE_SHIFT.ratio().value(), |next, _| {
        let shift = *next;
        *next *= 2.0;
        Some(shift)
    });
    let l = std::iter::once(0.0)
        .chain(shifts)
        .find_map(|shift| incomplete_cholesky(col_ptr, row_idx, &a, shift))?;

    let mut r: Vec<f64> = rhs.iter().zip(&d).map(|(b, d)| b * d).collect();
    let norm_b = dot(&r, &r).sqrt();
    let mut x = vec![0.0; n];
    if norm_b == 0.0 {
        return Some(x);
    }
    let goal = ITERATIVE_RESIDUAL.ratio().value() * norm_b;
    let (mut z, mut q) = (vec![0.0; n], vec![0.0; n]);
    precondition(col_ptr, row_idx, &l, &r, &mut z);
    let mut p = z.clone();
    let mut rz = dot(&r, &z);
    for _ in 0..max_iterations {
        multiply(col_ptr, row_idx, &a, &p, &mut q);
        let pq = dot(&p, &q);
        // A NaN stops here too.
        if pq.is_nan() || pq <= 0.0 {
            return None;
        }
        let alpha = rz / pq;
        for i in 0..n {
            x[i] += alpha * p[i];
            r[i] -= alpha * q[i];
        }
        if dot(&r, &r).sqrt() <= goal {
            return Some(x.iter().zip(&d).map(|(x, d)| x * d).collect());
        }
        precondition(col_ptr, row_idx, &l, &r, &mut z);
        let next = dot(&r, &z);
        let beta = next / rz;
        rz = next;
        for i in 0..n {
            p[i] = z[i] + beta * p[i];
        }
    }
    None
}

/// The Cholesky factor, on the pattern of `a` alone (no fill), of `a + shift I`, `a` a lower triangle in
/// compressed columns with ascending rows and the diagonal first. `None` on a pivot that is not positive.
fn incomplete_cholesky(
    col_ptr: &[usize],
    row_idx: &[usize],
    a: &[f64],
    shift: f64,
) -> Option<Vec<f64>> {
    let n = col_ptr.len() - 1;
    let mut l = a.to_vec();
    for j in 0..n {
        l[col_ptr[j]] += shift;
    }
    for k in 0..n {
        let (first, end) = (col_ptr[k], col_ptr[k + 1]);
        if l[first].is_nan() || l[first] <= 0.0 {
            return None;
        }
        let pivot = l[first].sqrt();
        l[first] = pivot;
        for entry in &mut l[first + 1..end] {
            *entry /= pivot;
        }
        // Subtract column k's outer product from the later columns, where they have an entry.
        for q in first + 1..end {
            let (j, ljk) = (row_idx[q], l[q]);
            let (mut t, t_end) = (col_ptr[j], col_ptr[j + 1]);
            for s in q..end {
                let i = row_idx[s];
                while t < t_end && row_idx[t] < i {
                    t += 1;
                }
                if t == t_end {
                    break;
                }
                if row_idx[t] == i {
                    l[t] -= l[s] * ljk;
                }
            }
        }
    }
    Some(l)
}

/// `y = A x` for the symmetric `A` given by its lower triangle, diagonal first in each column.
fn multiply(col_ptr: &[usize], row_idx: &[usize], a: &[f64], x: &[f64], y: &mut [f64]) {
    y.fill(0.0);
    for j in 0..x.len() {
        let xj = x[j];
        let mut sum = a[col_ptr[j]] * xj;
        for q in col_ptr[j] + 1..col_ptr[j + 1] {
            let i = row_idx[q];
            y[i] += a[q] * xj;
            sum += a[q] * x[i];
        }
        y[j] += sum;
    }
}

/// `z = (L Lᵀ)⁻¹ r`.
fn precondition(col_ptr: &[usize], row_idx: &[usize], l: &[f64], r: &[f64], z: &mut [f64]) {
    z.copy_from_slice(r);
    for j in 0..r.len() {
        let first = col_ptr[j];
        z[j] /= l[first];
        let zj = z[j];
        for q in first + 1..col_ptr[j + 1] {
            z[row_idx[q]] -= l[q] * zj;
        }
    }
    for j in (0..r.len()).rev() {
        let first = col_ptr[j];
        let mut sum = z[j];
        for q in first + 1..col_ptr[j + 1] {
            sum -= l[q] * z[row_idx[q]];
        }
        z[j] = sum / l[first];
    }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

#[cfg(test)]
mod tests {
    //! oracle: closed-form a uniform strain is reproduced by Tet4 exactly; a small system's right-hand side is
    //! formed from a chosen solution.

    use faer::sparse::Triplet;
    use rumi_core::tolerance::ITERATIVE_MAX_ITERATIONS;
    use rumi_core::{BodyForce, Cte, Length, Ratio, Stress, Temperature};
    use rumi_mesh::{Axis, VolumeMesh};

    use super::*;
    use crate::Constraint;
    use crate::elastic::tests::kuhn_box;
    use crate::elastic::{
        Constrained, ElasticMaterial, ElementSystem, ExtraLoads, Loads, direct_scatter,
        element_system, nodes_m, solve_system_above,
    };
    use crate::tolerances::DISPLACEMENT_REL;

    /// `K_ff` and `f_f` of a 4×4×4 Kuhn box with `u = G x` prescribed on its boundary, and that field at the
    /// interior nodes (m).
    fn strained_box() -> (SparseColMat<usize, f64>, Vec<f64>, Vec<f64>) {
        const CELLS: usize = 4;
        const H_MM: f64 = 5.0;
        let g = [
            [1.0e-3, 0.4e-3, -0.2e-3],
            [-0.3e-3, -0.5e-3, 0.6e-3],
            [0.1e-3, 0.7e-3, 0.8e-3],
        ];
        let mesh = kuhn_box([CELLS; 3], H_MM);
        let xyz = nodes_m(&mesh);
        let side = CELLS as f64 * H_MM * 1e-3;
        let (mut prescribed, mut exact) = (Vec::new(), Vec::new());
        for x in &xyz {
            let u = g.map(|row| row[0] * x[0] + row[1] * x[1] + row[2] * x[2]);
            if x.iter().any(|&c| c <= 0.0 || c >= side - H_MM * 0.5e-3) {
                prescribed.extend(u.map(Some));
            } else {
                prescribed.extend([None; 3]);
                exact.extend(u);
            }
        }
        let t = Temperature::new(293.15);
        let loads = Loads {
            temperature: &vec![t; mesh.nodes.len()],
            t_ref: t,
            body_force: &vec![[BodyForce::default(); 3]; mesh.nodes.len()],
        };
        let m = ElasticMaterial {
            e: Stress::new(70e9),
            nu: Ratio::new(0.33),
            alpha: Cte::new(23e-6),
        };
        let elements: Vec<_> = (0..mesh.tets.len())
            .map(|e| {
                let (nodes, ke, fe) =
                    element_system(&mesh, &xyz, e, &m, &loads, [0.0; 3]).expect("tet");
                let dofs = (0..12).map(|p| 3 * nodes[p / 3] + p % 3).collect();
                (dofs, ke, fe)
            })
            .collect();
        let load = vec![0.0; 3 * mesh.nodes.len()];
        let (n, scatter) = direct_scatter(&elements, &load, &prescribed);
        assert_eq!(n, exact.len());
        let k = SparseColMat::try_new_from_triplets(n, n, &scatter.triplets).expect("matrix");
        (k, scatter.rhs, exact)
    }

    /// Kershaw's 4×4 symmetric positive definite matrix (1978), lower triangle, and `A [1, 2, 3, 4]`.
    fn kershaw() -> (SparseColMat<usize, f64>, Vec<f64>) {
        let lower = [
            (0, 0, 3.0),
            (1, 0, -2.0),
            (3, 0, 2.0),
            (1, 1, 3.0),
            (2, 1, -2.0),
            (2, 2, 3.0),
            (3, 2, -2.0),
            (3, 3, 3.0),
        ];
        let triplets: Vec<_> = lower
            .iter()
            .map(|&(i, j, v)| Triplet::new(i, j, v))
            .collect();
        let k = SparseColMat::try_new_from_triplets(4, 4, &triplets).expect("matrix");
        (k, vec![7.0, -2.0, -3.0, 8.0])
    }

    fn bits(x: &[f64]) -> Vec<u64> {
        x.iter().map(|v| v.to_bits()).collect()
    }

    fn assert_close(got: &[f64], want: &[f64]) {
        let scale = want.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
        assert_eq!(got.len(), want.len());
        for (i, (g, w)) in got.iter().zip(want).enumerate() {
            assert!(
                (g - w).abs() <= DISPLACEMENT_REL * scale,
                "x[{i}] = {g}, want {w}"
            );
        }
    }

    #[test]
    fn iterative_solve_of_a_uniform_strain_is_exact() {
        let (k, rhs, exact) = strained_box();
        let x = conjugate_gradient(&k, &rhs, ITERATIVE_MAX_ITERATIONS).expect("converges");
        assert_close(&x, &exact);
        // The residual of the system scaled to a unit diagonal is within the stopping bound (twice it: the
        // recurrence's residual and this recomputed one differ by round-off).
        let (p, i, v) = (k.symbolic().col_ptr(), k.symbolic().row_idx(), k.val());
        let mut r = rhs.clone();
        for j in 0..x.len() {
            for q in p[j]..p[j + 1] {
                r[i[q]] -= v[q] * x[j];
                if i[q] != j {
                    r[j] -= v[q] * x[i[q]];
                }
            }
        }
        let scaled = |y: &[f64]| {
            let sum: f64 = (0..y.len()).map(|j| y[j] * y[j] / v[p[j]]).sum();
            sum.sqrt()
        };
        let relative = scaled(&r) / scaled(&rhs);
        assert!(
            relative <= 2.0 * ITERATIVE_RESIDUAL.ratio().value(),
            "{relative}"
        );
    }

    #[test]
    fn breakdown_of_the_unshifted_factorization_is_solved_after_a_shift() {
        let (k, rhs) = kershaw();
        let (p, i) = (k.symbolic().col_ptr(), k.symbolic().row_idx());
        // Scaled to a unit diagonal, which is 3 everywhere here.
        let unit: Vec<f64> = k.val().iter().map(|v| v / 3.0).collect();
        assert_eq!(incomplete_cholesky(p, i, &unit, 0.0), None);
        let x = conjugate_gradient(&k, &rhs, ITERATIVE_MAX_ITERATIONS).expect("converges");
        assert_close(&x, &[1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn no_convergence_gives_the_direct_solves_bits() {
        let (k, rhs, _) = strained_box();
        assert_eq!(conjugate_gradient(&k, &rhs, 1), None);
        let got = solve_with(&k, &rhs, 0, 1).expect("solve");
        assert_eq!(bits(&got), bits(&direct(&k, &rhs).expect("direct")));
    }

    #[test]
    fn a_system_at_or_below_the_limit_takes_the_direct_solve() {
        let (k, rhs, _) = strained_box();
        let n = rhs.len();
        let at = solve_with(&k, &rhs, n, ITERATIVE_MAX_ITERATIONS).expect("solve");
        assert_eq!(bits(&at), bits(&direct(&k, &rhs).expect("direct")));
        let above = solve_with(&k, &rhs, n - 1, ITERATIVE_MAX_ITERATIONS).expect("solve");
        let iterated = conjugate_gradient(&k, &rhs, ITERATIVE_MAX_ITERATIONS).expect("converges");
        assert_eq!(bits(&above), bits(&iterated));
    }

    /// Nodes per edge of [`parts`]' boxes, whose cells are 5 mm.
    const EDGE: usize = 3;

    /// `count` 2×2×2 Kuhn boxes, each stacked on the one before along z with nodes of its own.
    fn parts(count: usize) -> VolumeMesh {
        let one = kuhn_box([EDGE - 1; 3], 5.0);
        let mut mesh = one.clone();
        for part in 1..count {
            let first = mesh.nodes.len();
            mesh.nodes.extend(one.nodes.iter().map(|&p| {
                let mut p = p;
                p.z = Length::new(p.z.value() + part as f64 * 5.0 * (EDGE - 1) as f64);
                p
            }));
            mesh.tets
                .extend(one.tets.iter().map(|t| t.map(|i| i + first)));
        }
        mesh
    }

    /// Box `part`'s node `(i, j, k)`.
    fn node(part: usize, i: usize, j: usize, k: usize) -> usize {
        part * EDGE.pow(3) + (k * EDGE + j) * EDGE + i
    }

    /// The six components that just hold box `part`: a corner, two along x, one along y.
    fn three_two_one(part: usize) -> [(usize, Axis); 6] {
        let (o, x, y) = (
            node(part, 0, 0, 0),
            node(part, EDGE - 1, 0, 0),
            node(part, 0, EDGE - 1, 0),
        );
        [
            (o, Axis::X),
            (o, Axis::Y),
            (o, Axis::Z),
            (x, Axis::Y),
            (x, Axis::Z),
            (y, Axis::Z),
        ]
    }

    fn at_rest(dofs: &[(usize, Axis)]) -> Vec<(usize, Axis, Length)> {
        dofs.iter()
            .map(|&(n, a)| (n, a, Length::new(0.0)))
            .collect()
    }

    /// `mesh` heated by 50 K, whose load balances, solved iteratively above `above` unknowns.
    fn heated(
        above: usize,
        mesh: &VolumeMesh,
        fixed: &[(usize, Axis, Length)],
        rows: &[Constraint],
        layers: &[ElementSystem],
    ) -> Result<Constrained, Error> {
        let t_ref = Temperature::new(293.15);
        let n = mesh.nodes.len();
        let loads = Loads {
            temperature: &vec![Temperature::new(343.15); n],
            t_ref,
            body_force: &vec![[BodyForce::default(); 3]; n],
        };
        let m = ElasticMaterial {
            e: Stress::new(70e9),
            nu: Ratio::new(0.33),
            alpha: Cte::new(23e-6),
        };
        solve_system_above(
            above,
            mesh,
            &loads,
            &ExtraLoads::default(),
            fixed,
            rows,
            &[],
            |_| Ok(layers.to_vec()),
            |xyz, e| element_system(mesh, xyz, e, &m, &loads, [0.0; 3]),
        )
    }

    fn assert_refused(got: Result<Constrained, Error>) {
        match got {
            Err(Error::Singular { .. }) => {}
            other => panic!("want Singular, got {:?}", other.map(|c| c.u.len())),
        }
    }

    /// The iterative solve accepts the model and agrees with the direct one.
    fn assert_as_direct(
        mesh: &VolumeMesh,
        fixed: &[(usize, Axis, Length)],
        rows: &[Constraint],
        layers: &[ElementSystem],
    ) {
        let metres = |c: Constrained| -> Vec<f64> { c.u.iter().flatten().map(|u| u.m()).collect() };
        let got = heated(0, mesh, fixed, rows, layers).expect("held");
        let want = heated(usize::MAX, mesh, fixed, rows, layers).expect("held");
        assert_close(&metres(got), &metres(want));
    }

    #[test]
    fn a_large_unsupported_model_is_refused() {
        assert_refused(heated(0, &parts(1), &[], &[], &[]));
    }

    #[test]
    fn a_large_model_with_one_rotation_free_is_refused() {
        // Everything but the turn about the x axis.
        let fixed = at_rest(&three_two_one(0)[..5]);
        assert_refused(heated(0, &parts(1), &fixed, &[], &[]));
    }

    #[test]
    fn a_large_model_with_one_part_of_two_free_is_refused() {
        let fixed = at_rest(&three_two_one(0));
        assert_refused(heated(0, &parts(2), &fixed, &[], &[]));
    }

    #[test]
    fn a_large_model_held_by_supports_is_accepted() {
        assert_as_direct(&parts(1), &at_rest(&three_two_one(0)), &[], &[]);
    }

    #[test]
    fn a_large_model_whose_second_part_is_held_by_rows_is_accepted() {
        let rows: Vec<Constraint> = three_two_one(1)
            .into_iter()
            .map(|(n, a)| {
                let c = match a {
                    Axis::X => 0,
                    Axis::Y => 1,
                    Axis::Z => 2,
                };
                Constraint {
                    slave: (n, c),
                    terms: vec![((n - EDGE.pow(3), c), 1.0)],
                    gap: None,
                    b: 0.0,
                }
            })
            .collect();
        assert_as_direct(&parts(2), &at_rest(&three_two_one(0)), &rows, &[]);
    }

    /// Springs between the facing nodes of two [`parts`], of stiffness `k` (N/m) along x, y and z.
    fn springs(k: [f64; 3]) -> Vec<ElementSystem> {
        let mut layers = Vec::new();
        for j in 0..EDGE {
            for i in 0..EDGE {
                let mut ke = vec![0.0; 36];
                for c in 0..3 {
                    for (p, q, sign) in [(c, c, 1.0), (c, c + 3, -1.0), (c + 3, c, -1.0)] {
                        ke[6 * p + q] = sign * k[c];
                    }
                    ke[6 * (c + 3) + c + 3] = k[c];
                }
                let pair = vec![node(0, i, j, EDGE - 1), node(1, i, j, 0)];
                layers.push((pair, ke, vec![0.0; 6]));
            }
        }
        layers
    }

    #[test]
    fn a_large_model_sliding_on_a_layer_without_shear_is_refused() {
        let fixed = at_rest(&three_two_one(0));
        assert_refused(heated(0, &parts(2), &fixed, &[], &springs([0.0, 0.0, 1e9])));
        assert_as_direct(&parts(2), &fixed, &[], &springs([1e8, 1e8, 1e9]));
    }
}
