//! The small dense linear algebra the kinematic level needs, written here so that the crate links
//! `rumi-core` only (ADR-0061). Systems are six unknowns per part for a handful of parts; every matrix
//! is a `Vec` of rows and every routine is O(n³) or less on that size.
//!
//! All matrices reaching this module are scaled to order one by the caller, and every decision takes
//! the caller's floor (`rumi_core::tolerance::KINEMATIC_RANK` times the quantity's scale).

/// The scalar product of two vectors of one length.
pub(crate) fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// The Euclidean length of a vector.
pub(crate) fn norm(a: &[f64]) -> f64 {
    dot(a, a).sqrt()
}

/// `y += a x`.
pub(crate) fn add_scaled(y: &mut [f64], a: f64, x: &[f64]) {
    for (yi, xi) in y.iter_mut().zip(x) {
        *yi += a * xi;
    }
}

/// Removes from `v` its part along each vector of the orthonormal set `basis`. Done twice: one
/// Gram-Schmidt pass can leave a part of the size of the cancellation, and a second pass removes it
/// ("twice is enough", Parlett, The Symmetric Eigenvalue Problem, section 6.9).
fn remove_span(v: &mut [f64], basis: &[Vec<f64>]) {
    for _pass in 0..2 {
        for b in basis {
            let along = dot(v, b);
            add_scaled(v, -along, b);
        }
    }
}

/// The row space of a matrix, found by Gram-Schmidt on its rows with pivoting: at each step the row
/// with the largest part outside the rows already taken is taken next, until no row has a part above
/// `tol` times the largest row.
pub(crate) struct RowSpace {
    /// An orthonormal basis of the row space; its length is the rank.
    pub basis: Vec<Vec<f64>>,
    /// The row taken at each step: `pivots[k]` is a combination of `basis[..=k]`.
    pub pivots: Vec<usize>,
    /// Every row's components along `basis` (`rows = coefficients * basis`).
    pub coefficients: Vec<Vec<f64>>,
}

/// See [`RowSpace`]. A matrix of no rows, or of zero rows only, has rank zero.
pub(crate) fn row_space(rows: &[Vec<f64>], tol: f64) -> RowSpace {
    let largest = rows.iter().map(|r| norm(r)).fold(0.0, f64::max);
    let mut rest: Vec<Vec<f64>> = rows.to_vec();
    let mut basis: Vec<Vec<f64>> = Vec::new();
    let mut pivots = Vec::new();
    loop {
        let mut next: Option<(usize, f64)> = None;
        for (i, r) in rest.iter().enumerate() {
            let size = norm(r);
            if next.is_none_or(|(_, best)| size > best) {
                next = Some((i, size));
            }
        }
        let Some((pivot, size)) = next else { break };
        if size <= tol * largest || size == 0.0 {
            break;
        }
        let mut q = rest[pivot].clone();
        remove_span(&mut q, &basis);
        let length = norm(&q);
        q.iter_mut().for_each(|x| *x /= length);
        for r in rest.iter_mut() {
            let along = dot(r, &q);
            add_scaled(r, -along, &q);
        }
        rest[pivot].iter_mut().for_each(|x| *x = 0.0);
        basis.push(q);
        pivots.push(pivot);
    }
    let coefficients = rows
        .iter()
        .map(|r| basis.iter().map(|q| dot(r, q)).collect())
        .collect();
    RowSpace {
        basis,
        pivots,
        coefficients,
    }
}

impl RowSpace {
    /// The solution of least length of `rows * y = rhs`, from the pivot rows alone (forward
    /// substitution on their triangular coefficients). When the system is consistent it satisfies
    /// every row; the caller checks the rows that are not pivots.
    pub(crate) fn least_solution(&self, rhs: &[f64], unknowns: usize) -> Vec<f64> {
        let mut along = vec![0.0; self.basis.len()];
        for (k, &pivot) in self.pivots.iter().enumerate() {
            let known: f64 = (0..k).map(|l| self.coefficients[pivot][l] * along[l]).sum();
            along[k] = (rhs[pivot] - known) / self.coefficients[pivot][k];
        }
        let mut y = vec![0.0; unknowns];
        for (a, q) in along.iter().zip(&self.basis) {
            add_scaled(&mut y, *a, q);
        }
        y
    }

    /// Row `row` as a combination of the pivot rows: the weight of each pivot row, in pivot order
    /// (back substitution on the transposed triangular coefficients).
    pub(crate) fn in_pivot_rows(&self, row: usize) -> Vec<f64> {
        let rank = self.basis.len();
        let mut weights = vec![0.0; rank];
        for l in (0..rank).rev() {
            let known: f64 = (l + 1..rank)
                .map(|k| self.coefficients[self.pivots[k]][l] * weights[k])
                .sum();
            weights[l] = (self.coefficients[row][l] - known) / self.coefficients[self.pivots[l]][l];
        }
        weights
    }

    /// The solution of least length of `rowsᵀ * r = b` (one unknown per row), and the length of the
    /// part of `b` outside the row space, which no `r` can balance.
    ///
    /// With `rows = C Q` (`C` the coefficients, `Q` the basis), `rowsᵀ r = Qᵀ Cᵀ r`, so `Cᵀ r = Q b`
    /// and the least `r` is `C (Cᵀ C)⁻¹ Q b`. `Cᵀ C` is symmetric positive definite of the size of
    /// the rank.
    pub(crate) fn least_transposed(&self, b: &[f64]) -> Option<(Vec<f64>, f64)> {
        let rank = self.basis.len();
        let along: Vec<f64> = self.basis.iter().map(|q| dot(q, b)).collect();
        let mut outside = b.to_vec();
        for (a, q) in along.iter().zip(&self.basis) {
            add_scaled(&mut outside, -a, q);
        }
        let mut gram = vec![vec![0.0; rank]; rank];
        for c in &self.coefficients {
            for k in 0..rank {
                for l in 0..rank {
                    gram[k][l] += c[k] * c[l];
                }
            }
        }
        let z = solve_square(gram, along)?;
        let r = self.coefficients.iter().map(|c| dot(c, &z)).collect();
        Some((r, norm(&outside)))
    }
}

/// An orthonormal basis of the vectors of `unknowns` components orthogonal to `basis` (itself
/// orthonormal): the null space of the matrix whose row space `basis` spans. Each new vector is the
/// unit coordinate vector with the largest part outside what is already spanned.
pub(crate) fn null_space(basis: &[Vec<f64>], unknowns: usize) -> Vec<Vec<f64>> {
    let mut spanned: Vec<Vec<f64>> = basis.to_vec();
    let mut null = Vec::new();
    while spanned.len() < unknowns {
        let mut best: Option<(Vec<f64>, f64)> = None;
        for i in 0..unknowns {
            let mut e = vec![0.0; unknowns];
            e[i] = 1.0;
            remove_span(&mut e, &spanned);
            let size = norm(&e);
            if best.as_ref().is_none_or(|(_, s)| size > *s) {
                best = Some((e, size));
            }
        }
        // `spanned` has fewer vectors than `unknowns`, so some coordinate vector lies outside it
        let Some((mut v, size)) = best else { break };
        v.iter_mut().for_each(|x| *x /= size);
        spanned.push(v.clone());
        null.push(v);
    }
    null
}

/// Solves the square system `a x = b` by elimination with partial pivoting. `None` when a pivot is
/// exactly zero (the matrix is singular).
fn solve_square(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for k in 0..n {
        let pivot = (k..n).max_by(|&i, &j| a[i][k].abs().total_cmp(&a[j][k].abs()))?;
        if a[pivot][k] == 0.0 {
            return None;
        }
        a.swap(k, pivot);
        b.swap(k, pivot);
        for i in k + 1..n {
            let factor = a[i][k] / a[k][k];
            let (upper, lower) = a.split_at_mut(i);
            add_scaled(&mut lower[0][k..], -factor, &upper[k][k..]);
            b[i] -= factor * b[k];
        }
    }
    let mut x = vec![0.0; n];
    for k in (0..n).rev() {
        let known: f64 = (k + 1..n).map(|l| a[k][l] * x[l]).sum();
        x[k] = (b[k] - known) / a[k][k];
    }
    Some(x)
}

/// How [`settle`] ended.
pub(crate) enum Settled {
    /// The force is balanced by the closed gaps, each pushing back (a force that is not negative).
    At {
        /// Where the free coordinates came to rest.
        q: Vec<f64>,
        /// The gaps that carry force, by index into the gap list.
        closed: Vec<usize>,
    },
    /// The force drives the coordinates along `direction` and no gap closes on the way.
    Unstopped {
        /// The direction of travel, in the free coordinates.
        direction: Vec<f64>,
    },
    /// The iteration did not end within its bound (a degenerate set of gaps that cycles).
    Not,
}

/// Moves the free coordinates `q` under the generalised force `force` until closed gaps balance it:
/// the linear program "lower the load's potential `-force · q` subject to `gaps * q + open >= 0`",
/// solved by gradient projection on an active set (Rosen, "The gradient projection method for
/// nonlinear programming, part I: linear constraints", J. SIAM 8, 1960; here the objective is linear).
///
/// From `start`, which must satisfy every gap: project the force onto the motions that keep the
/// closed gaps closed; move along it until the next gap closes and add that gap; when nothing of the
/// force is left, find the force in each closed gap; if one pulls (is negative) release it and go on;
/// otherwise stop. Ties go to the lowest index.
///
/// `gap_floor` is the size of the projected direction's rate below which a gap is not being closed,
/// relative to the direction; `force_floor` is the force below which the projected force, or a pull,
/// is zero.
pub(crate) fn settle(
    gaps: &[Vec<f64>],
    open: &[f64],
    force: &[f64],
    start: Vec<f64>,
    gap_floor: f64,
    force_floor: f64,
) -> Settled {
    let mut q = start;
    let mut closed: Vec<usize> = Vec::new();
    // Each pass closes a gap or releases one. Without ties a gap is closed at most once per vertex of
    // the feasible set it bounds, and (gaps + 1) * (coordinates + 1) passes is more than any such path
    // through this many gaps needs; a tie that cycles is reported, not looped on.
    let bound = (gaps.len() + 1) * (force.len() + 1);
    for _pass in 0..bound {
        let rows: Vec<Vec<f64>> = closed.iter().map(|&j| gaps[j].clone()).collect();
        let space = row_space(&rows, gap_floor);
        let mut direction = force.to_vec();
        remove_span(&mut direction, &space.basis);
        let speed = norm(&direction);
        if speed <= force_floor {
            if closed.is_empty() {
                return Settled::At { q, closed };
            }
            let balance: Vec<f64> = force.iter().map(|f| -f).collect();
            let Some((forces, _)) = space.least_transposed(&balance) else {
                return Settled::Not;
            };
            let mut pulling: Option<usize> = None;
            for (k, f) in forces.iter().enumerate() {
                if *f < -force_floor && pulling.is_none_or(|p| *f < forces[p]) {
                    pulling = Some(k);
                }
            }
            match pulling {
                Some(k) => {
                    closed.remove(k);
                }
                None => return Settled::At { q, closed },
            }
            continue;
        }
        let mut next: Option<(usize, f64)> = None;
        for (j, row) in gaps.iter().enumerate() {
            if closed.contains(&j) {
                continue;
            }
            let rate = dot(row, &direction);
            if rate < -gap_floor * speed {
                let gap = (open[j] + dot(row, &q)).max(0.0);
                let step = gap / -rate;
                if next.is_none_or(|(_, best)| step < best) {
                    next = Some((j, step));
                }
            }
        }
        let Some((j, step)) = next else {
            return Settled::Unstopped { direction };
        };
        add_scaled(&mut q, step, &direction);
        closed.push(j);
    }
    Settled::Not
}

/// Non-negative least squares (Lawson and Hanson, Solving Least Squares Problems, 1974, chapter 23,
/// algorithm NNLS): the weights `u >= 0`, one per vector of `columns`, that leave
/// `target - sum u_j columns[j]` shortest; returns the weights and that remainder. A weight enters
/// while its column still points along the remainder by more than `tol` times the sizes involved.
/// `None` when the iteration does not end within its bound (a column that enters and leaves on
/// round-off) or a subproblem is singular.
pub(crate) fn nnls(columns: &[Vec<f64>], target: &[f64], tol: f64) -> Option<(Vec<f64>, Vec<f64>)> {
    let m = columns.len();
    let widest = columns.iter().map(|c| norm(c)).fold(0.0, f64::max);
    let floor = tol * widest * norm(target).max(widest);
    let remainder = |u: &[f64]| {
        let mut left = target.to_vec();
        for (weight, column) in u.iter().zip(columns) {
            add_scaled(&mut left, -weight, column);
        }
        left
    };
    let mut u = vec![0.0; m];
    let mut inside = vec![false; m];
    for _round in 0..3 * m + 3 {
        let left = remainder(&u);
        let mut enter: Option<(usize, f64)> = None;
        for (j, column) in columns.iter().enumerate() {
            let along = dot(column, &left);
            if !inside[j] && along > floor && enter.is_none_or(|(_, best)| along > best) {
                enter = Some((j, along));
            }
        }
        let Some((entering, _)) = enter else {
            return Some((u, left));
        };
        inside[entering] = true;
        for _step in 0..=m {
            let set: Vec<usize> = (0..m).filter(|&j| inside[j]).collect();
            let chosen: Vec<Vec<f64>> = set.iter().map(|&j| columns[j].clone()).collect();
            let (weights, _) = row_space(&chosen, tol).least_transposed(target)?;
            if weights.iter().all(|&w| w > 0.0) {
                u.iter_mut().for_each(|w| *w = 0.0);
                for (&j, &w) in set.iter().zip(&weights) {
                    u[j] = w;
                }
                break;
            }
            // Move from `u` toward the unconstrained weights as far as none turns negative; the
            // weights that reach zero there leave the set.
            let mut reach = 1.0_f64;
            for (&j, &w) in set.iter().zip(&weights) {
                if w <= 0.0 {
                    reach = reach.min(u[j] / (u[j] - w));
                }
            }
            for (&j, &w) in set.iter().zip(&weights) {
                u[j] += reach * (w - u[j]);
                if w <= 0.0 && u[j] <= tol * w.abs().max(u[j].abs()) {
                    u[j] = 0.0;
                    inside[j] = false;
                }
            }
        }
    }
    None
}

/// The shortest `y` with `sum_i y_i directions[i][j] >= bounds[j]` for every `j` (least distance
/// programming, Lawson and Hanson 1974, chapter 23, algorithm LDP, on [`nnls`]). `Some(None)` when no
/// `y` meets every bound: the remainder of the dual problem is then zero, read as not above `tol`.
/// `None` when [`nnls`] does not end.
pub(crate) fn least_within(
    directions: &[Vec<f64>],
    bounds: &[f64],
    tol: f64,
) -> Option<Option<Vec<f64>>> {
    let k = directions.len();
    // One column per bound: its row of the constraint matrix, then the bound.
    let columns: Vec<Vec<f64>> = bounds
        .iter()
        .enumerate()
        .map(|(j, &bound)| {
            let mut column: Vec<f64> = directions.iter().map(|d| d[j]).collect();
            column.push(bound);
            column
        })
        .collect();
    let mut target = vec![0.0; k + 1];
    target[k] = 1.0;
    let (_, left) = nnls(&columns, &target, tol)?;
    // `left` is the target less the combination: Lawson and Hanson's r with its sign turned.
    let last = left[k];
    if last <= tol {
        return Some(None);
    }
    Some(Some(left[..k].iter().map(|r| -r / last).collect()))
}

#[cfg(test)]
mod tests {
    //! oracle: closed-form small systems solved by hand (each test's comment)
    use super::*;
    use rumi_core::tolerance::KINEMATIC_RANK;

    const TOL: f64 = KINEMATIC_RANK.ratio().value();

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() <= TOL
    }

    /// The force in each closed gap that balances `force`.
    fn carried(gaps: &[Vec<f64>], closed: &[usize], force: &[f64]) -> Vec<f64> {
        let rows: Vec<Vec<f64>> = closed.iter().map(|&j| gaps[j].clone()).collect();
        let balance: Vec<f64> = force.iter().map(|f| -f).collect();
        let (forces, outside) = row_space(&rows, TOL).least_transposed(&balance).unwrap();
        assert!(near(outside, 0.0));
        forces
    }

    #[test]
    fn rank_and_least_solution_of_a_redundant_system() {
        // x + y = 2 twice over and x - y = 0: rank 2, x = y = 1
        let rows = vec![vec![1.0, 1.0], vec![2.0, 2.0], vec![1.0, -1.0]];
        let space = row_space(&rows, TOL);
        assert_eq!(space.basis.len(), 2);
        let y = space.least_solution(&[2.0, 4.0, 0.0], 2);
        assert!(near(y[0], 1.0) && near(y[1], 1.0), "{y:?}");
        // the row that is not a pivot is twice the first: row 1 was taken (the longest), row 0 is half of it
        let weights = space.in_pivot_rows(0);
        assert_eq!(space.pivots[0], 1);
        assert!(
            near(weights[0], 0.5) && near(weights[1], 0.0),
            "{weights:?}"
        );
    }

    #[test]
    fn least_solution_of_an_underdetermined_system_has_no_part_in_the_null_space() {
        // x + y + z = 3: the shortest solution is (1, 1, 1); the null space is the plane orthogonal to it
        let rows = vec![vec![1.0, 1.0, 1.0]];
        let space = row_space(&rows, TOL);
        let y = space.least_solution(&[3.0], 3);
        assert!(y.iter().all(|v| near(*v, 1.0)), "{y:?}");
        let null = null_space(&space.basis, 3);
        assert_eq!(null.len(), 2);
        for v in &null {
            assert!(near(dot(v, &rows[0]), 0.0) && near(norm(v), 1.0));
        }
        assert!(near(dot(&null[0], &null[1]), 0.0));
    }

    #[test]
    fn least_transposed_shares_a_load_between_redundant_rows() {
        // two equal rows (0, 1) carrying b = (0, 3): 1.5 each; a b with a part along x cannot be carried
        let rows = vec![vec![0.0, 1.0], vec![0.0, 1.0]];
        let space = row_space(&rows, TOL);
        let (r, outside) = space.least_transposed(&[0.0, 3.0]).unwrap();
        assert!(near(r[0], 1.5) && near(r[1], 1.5) && near(outside, 0.0));
        let (_, outside) = space.least_transposed(&[4.0, 3.0]).unwrap();
        assert!(near(outside, 4.0));
    }

    #[test]
    fn a_force_moves_the_point_into_the_corner_that_balances_it() {
        // gaps x >= 0 and y >= 0 open by 1 and 2 at the start (the origin of q, gaps 1 + x and 2 + y);
        // a force (-1, -1) ends in the corner x = -1, y = -2 with unit forces in both gaps
        let gaps = vec![vec![1.0, 0.0], vec![0.0, 1.0]];
        let force = [-1.0, -1.0];
        let end = settle(&gaps, &[1.0, 2.0], &force, vec![0.0, 0.0], TOL, TOL);
        let Settled::At { q, closed } = end else {
            panic!("not settled")
        };
        assert!(near(q[0], -1.0) && near(q[1], -2.0), "{q:?}");
        assert_eq!(closed, [0, 1]);
        let forces = carried(&gaps, &closed, &force);
        assert!(near(forces[0], 1.0) && near(forces[1], 1.0), "{forces:?}");
    }

    #[test]
    fn a_force_along_an_unbounded_direction_is_unstopped_and_no_force_stays_put() {
        let gaps = vec![vec![1.0, 0.0]];
        let end = settle(&gaps, &[1.0], &[0.0, 1.0], vec![0.0, 0.0], TOL, TOL);
        assert!(matches!(end, Settled::Unstopped { .. }));
        let end = settle(&gaps, &[1.0], &[0.0, 0.0], vec![0.0, 0.0], TOL, TOL);
        let Settled::At { q, closed, .. } = end else {
            panic!("not settled")
        };
        assert_eq!(q, [0.0, 0.0]);
        assert!(closed.is_empty());
    }

    #[test]
    fn a_gap_that_would_pull_is_released() {
        // Walls A: 0.1 + y >= 0, B: 30 - x + 2y >= 0, C: 40 - x >= 0, and a force (1, -0.2). The point
        // meets A at (0.5, -0.1), slides along it to B at (29.8, -0.1); there A would have to pull
        // (-1.8), so it is released and the point climbs B to C at (40, 5), where B carries 0.1 and C 0.9:
        // 0.1 (-1, 2) + 0.9 (-1, 0) = (-1, 0.2), the force reversed.
        let gaps = vec![vec![0.0, 1.0], vec![-1.0, 2.0], vec![-1.0, 0.0]];
        let force = [1.0, -0.2];
        let end = settle(&gaps, &[0.1, 30.0, 40.0], &force, vec![0.0, 0.0], TOL, TOL);
        let Settled::At { q, closed } = end else {
            panic!("not settled")
        };
        assert!(near(q[0], 40.0) && near(q[1], 5.0), "{q:?}");
        assert_eq!(closed, [1, 2]);
        let forces = carried(&gaps, &closed, &force);
        assert!(near(forces[0], 0.1) && near(forces[1], 0.9), "{forces:?}");
    }

    #[test]
    fn nnls_leaves_out_the_column_that_would_pull() {
        // target (-1, -2) from the unit columns: both weights would be negative, so nothing is taken
        // and the remainder is the target
        let (u, left) = nnls(&[vec![1.0, 0.0], vec![0.0, 1.0]], &[-1.0, -2.0], TOL).unwrap();
        assert!(near(u[0], 0.0) && near(u[1], 0.0));
        assert!(near(left[0], -1.0) && near(left[1], -2.0));
        // target (-1, 0) from (1, 0) and (-1, 1): half of the second, the foot of the perpendicular
        // from the target to its ray, remainder (-0.5, -0.5)
        let (u, left) = nnls(&[vec![1.0, 0.0], vec![-1.0, 1.0]], &[-1.0, 0.0], TOL).unwrap();
        assert!(near(u[0], 0.0) && near(u[1], 0.5));
        assert!(near(left[0], -0.5) && near(left[1], -0.5));
        // target (2, 3) from the unit columns is met exactly with weights (2, 3)
        let (u, left) = nnls(&[vec![1.0, 0.0], vec![0.0, 1.0]], &[2.0, 3.0], TOL).unwrap();
        assert!(near(u[0], 2.0) && near(u[1], 3.0) && near(norm(&left), 0.0));
        // target (1, -1): the second weight would be negative; the fit is (1, 0), remainder (0, -1)
        let (u, left) = nnls(&[vec![1.0, 0.0], vec![0.0, 1.0]], &[1.0, -1.0], TOL).unwrap();
        assert!(near(u[0], 1.0) && near(u[1], 0.0) && near(left[1], -1.0));
    }

    #[test]
    fn least_within_finds_the_nearest_point_of_a_corner_and_refuses_an_empty_set() {
        // y1 >= 1 and y2 >= 2: the nearest point to the origin is the corner (1, 2)
        let directions = vec![vec![1.0, 0.0], vec![0.0, 1.0]];
        let y = least_within(&directions, &[1.0, 2.0], TOL)
            .unwrap()
            .unwrap();
        assert!(near(y[0], 1.0) && near(y[1], 2.0));
        // y1 + y2 >= 2 alone: the foot of the perpendicular, (1, 1)
        let y = least_within(&[vec![1.0], vec![1.0]], &[2.0], TOL)
            .unwrap()
            .unwrap();
        assert!(near(y[0], 1.0) && near(y[1], 1.0));
        // bounds already met at the origin: stay there
        let y = least_within(&directions, &[-1.0, -2.0], TOL)
            .unwrap()
            .unwrap();
        assert!(near(y[0], 0.0) && near(y[1], 0.0));
        // y >= 1 and -y >= 1 cannot both hold
        assert!(
            least_within(&[vec![1.0, -1.0]], &[1.0, 1.0], TOL)
                .unwrap()
                .is_none()
        );
    }
}
