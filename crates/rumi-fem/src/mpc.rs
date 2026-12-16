//! Linear multi-point constraints by master-slave elimination (ADR-0079): the rows and the one reduced
//! scatter both hubs (elastic and conduction) call.
//!
//! A row is `u_s = Σ c_i u_i + c_g g + b`: one slave dof (a node's displacement component or its
//! temperature), a combination of other node dofs, an optional extra retained dof `g` with its own
//! generalized force, and a constant. The slave is eliminated in the scatter, `u = T u_r + u₀`:
//! `K_r = Tᵀ K T` from each element's lower triangle and `f_r = Tᵀ (f − K u₀)`, so `K_r` stays symmetric
//! positive definite and the sparse Cholesky is unchanged. SI inside (m, N, K).
//!
//! Dof numbering: node `n`'s component `c` is dof `ncomp · n + c` (`ncomp` 3 for displacement, 1 for
//! temperature); extra dof `i` is dof `ncomp · nodes + i`. Ported from `agent_docs/plans/3052-mpc-spike/mpc.patch`.

use faer::sparse::Triplet;

use crate::Error;

/// One constraint row `u_slave = Σ c · u_master + c_g · g + b` (ADR-0079).
#[derive(Debug, Clone, PartialEq)]
pub struct Constraint {
    /// The eliminated dof: (node, component).
    pub slave: (usize, usize),
    /// Master dofs, (node, component), and their coefficients.
    pub terms: Vec<((usize, usize), f64)>,
    /// The extra retained dof `g`: (its index among the extras, coefficient `c_g`).
    pub gap: Option<(usize, f64)>,
    /// The constant `b`, in the dof's SI unit (m for a displacement, K for a temperature).
    pub b: f64,
}

/// An element: its dofs, row-major element matrix over them, and element load.
pub(crate) type Element = (Vec<usize>, Vec<f64>, Vec<f64>);

/// `u_d = u0 + Σ c x_i` for one dof: its free-equation terms and constant.
type Map = (Vec<(usize, f64)>, f64);

/// The elimination of a set of rows: which dofs are free, and every dof as a function of the free ones.
#[derive(Debug, Clone)]
pub(crate) struct Reduction {
    maps: Vec<Map>,
    n_free: usize,
}

/// `K_r`'s lower triangle and `f_r`, from [`Reduction::scatter`].
#[derive(Debug, Clone)]
pub(crate) struct Scatter {
    /// Lower-triangle entries of `K_r`; duplicates add.
    pub(crate) triplets: Vec<Triplet<usize, usize, f64>>,
    /// `f_r`, one per free equation.
    pub(crate) rhs: Vec<f64>,
}

impl Reduction {
    /// Eliminates `rows` over `prescribed.len()` dofs (`None` = free, `Some` = fixed value): `ncomp`
    /// components per node, the last `extras` dofs the retained extras. A slave of two rows, or a row's
    /// master that is another row's slave, is [`Error::Constraint`] naming both rows (`second` is `Some`).
    /// A slave that is fixed, a dof (node, component) not in the model, or a gap dof the model does not
    /// have, or a row that takes its own slave dof as a master, is [`Error::Constraint`] naming that one
    /// row (`second` is `None`).
    pub(crate) fn new(
        ncomp: usize,
        extras: usize,
        prescribed: &[Option<f64>],
        rows: &[Constraint],
    ) -> Result<Self, Error> {
        let n = prescribed.len();
        let nodes = (n - extras) / ncomp;
        let node_dof = |r: usize, (node, c): (usize, usize)| {
            if node < nodes && c < ncomp {
                Ok(ncomp * node + c)
            } else {
                Err(Error::Constraint {
                    first: r,
                    second: None,
                    detail: format!("dof (node {node}, component {c}) is not in the model"),
                })
            }
        };
        let mut slave_of: Vec<Option<usize>> = vec![None; n];
        for (r, row) in rows.iter().enumerate() {
            let s = node_dof(r, row.slave)?;
            if prescribed[s].is_some() {
                return Err(Error::Constraint {
                    first: r,
                    second: None,
                    detail: format!("slave dof {s} is also fixed"),
                });
            }
            if let Some(q) = slave_of[s] {
                return Err(Error::Constraint {
                    first: q,
                    second: Some(r),
                    detail: format!("both eliminate dof {s}"),
                });
            }
            slave_of[s] = Some(r);
        }
        let mut masters = Vec::with_capacity(rows.len());
        for (r, row) in rows.iter().enumerate() {
            let mut m = Vec::with_capacity(row.terms.len() + 1);
            for &(dof, c) in &row.terms {
                m.push((node_dof(r, dof)?, c));
            }
            if let Some((i, c)) = row.gap {
                if i >= extras {
                    return Err(Error::Constraint {
                        first: r,
                        second: None,
                        detail: format!("gap dof {i} but the model has {extras} extra dofs"),
                    });
                }
                m.push((n - extras + i, c));
            }
            for &(d, _) in &m {
                if let Some(q) = slave_of[d] {
                    if q == r {
                        return Err(Error::Constraint {
                            first: r,
                            second: None,
                            detail: format!("row {r} takes its own slave dof {d} as a master"),
                        });
                    }
                    return Err(Error::Constraint {
                        first: r,
                        second: Some(q),
                        detail: format!("row {r} takes dof {d} as a master, the slave of row {q}"),
                    });
                }
            }
            masters.push(m);
        }
        let mut n_free = 0;
        let eq: Vec<Option<usize>> = (0..n)
            .map(|d| {
                (prescribed[d].is_none() && slave_of[d].is_none()).then(|| {
                    n_free += 1;
                    n_free - 1
                })
            })
            .collect();
        let maps = (0..n)
            .map(|d| match (prescribed[d], slave_of[d]) {
                (Some(u), _) => (vec![], u),
                (None, Some(r)) => {
                    let mut c0 = rows[r].b;
                    let mut terms = Vec::new();
                    for &(m, c) in &masters[r] {
                        match (eq[m], prescribed[m]) {
                            (Some(i), _) => terms.push((i, c)),
                            (None, Some(u)) => c0 += c * u,
                            (None, None) => unreachable!("a master is free or fixed"),
                        }
                    }
                    (terms, c0)
                }
                (None, None) => (vec![(eq[d].expect("free dof"), 1.0)], 0.0),
            })
            .collect();
        Ok(Self { maps, n_free })
    }

    /// The number of free equations.
    pub(crate) fn n_free(&self) -> usize {
        self.n_free
    }

    /// The one reduced scatter: each element's lower triangle into `K_r` through the slaves' terms,
    /// `f_r = Tᵀ (f_e − K_e u0)` per element plus `load` (one value per dof, `Tᵀ load`).
    pub(crate) fn scatter(&self, elements: &[Element], load: &[f64]) -> Scatter {
        let mut triplets = Vec::new();
        let mut rhs = vec![0.0; self.n_free];
        for (dofs, ke, fe) in elements {
            let nd = dofs.len();
            for p in 0..nd {
                let tp = &self.maps[dofs[p]].0;
                if tp.is_empty() {
                    continue;
                }
                let r = fe[p]
                    - (0..nd)
                        .map(|q| ke[p * nd + q] * self.maps[dofs[q]].1)
                        .sum::<f64>();
                for &(i, ci) in tp {
                    rhs[i] += ci * r;
                    for q in 0..nd {
                        for &(j, cj) in &self.maps[dofs[q]].0 {
                            // Lower triangle only: that is the side the Cholesky reads.
                            if j <= i {
                                triplets.push(Triplet::new(i, j, ci * ke[p * nd + q] * cj));
                            }
                        }
                    }
                }
            }
        }
        for (d, &l) in load.iter().enumerate() {
            for &(i, c) in &self.maps[d].0 {
                rhs[i] += c * l;
            }
        }
        Scatter { triplets, rhs }
    }

    /// Every dof's value (fixed, free, slave, extra) from the free solution `x`.
    pub(crate) fn expand(&self, x: &[f64]) -> Vec<f64> {
        self.maps
            .iter()
            .map(|(terms, c0)| c0 + terms.iter().map(|&(i, c)| c * x[i]).sum::<f64>())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rumi_core::tolerance::MPC_ROUND_OFF_REL;

    /// A two-dof spring of stiffness `k` between dofs `a` and `b`.
    fn spring(a: usize, b: usize, k: f64) -> Element {
        (vec![a, b], vec![k, -k, -k, k], vec![0.0, 0.0])
    }

    /// Dense solve of the reduced system (Gaussian elimination, partial pivoting), expanded to every dof.
    fn solve(
        elements: &[Element],
        load: &[f64],
        prescribed: &[Option<f64>],
        extras: usize,
        rows: &[Constraint],
    ) -> Result<Vec<f64>, Error> {
        let red = Reduction::new(1, extras, prescribed, rows)?;
        let s = red.scatter(elements, load);
        let m = red.n_free();
        let mut a = vec![vec![0.0; m + 1]; m];
        for t in &s.triplets {
            a[t.row][t.col] += t.val;
            if t.row != t.col {
                a[t.col][t.row] += t.val;
            }
        }
        for (i, row) in a.iter_mut().enumerate() {
            row[m] = s.rhs[i];
        }
        for c in 0..m {
            let p = (c..m)
                .max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))
                .unwrap();
            a.swap(c, p);
            for i in c + 1..m {
                let f = a[i][c] / a[c][c];
                for j in c..=m {
                    a[i][j] -= f * a[c][j];
                }
            }
        }
        let mut x = vec![0.0; m];
        for i in (0..m).rev() {
            x[i] = (a[i][m] - (i + 1..m).map(|j| a[i][j] * x[j]).sum::<f64>()) / a[i][i];
        }
        Ok(red.expand(&x))
    }

    fn rel(got: f64, want: f64) -> f64 {
        (got - want).abs() / want.abs()
    }

    fn row(slave: usize, master: usize) -> Constraint {
        Constraint {
            slave: (slave, 0),
            terms: vec![((master, 0), 1.0)],
            gap: None,
            b: 0.0,
        }
    }

    /// Oracle (closed-form, AR's hand check, #3057): spring `k1` from the wall (dof 0, held at 0) to dof 1;
    /// spring `k2` from dof 2 to dof 3; the row `u2 = u1` ties them; `P` pulls dof 3. In series:
    /// `u1 = u2 = P/k1`, `u3 = P/k1 + P/k2`.
    #[test]
    fn tied_springs() {
        let (k1, k2, p) = (3.0, 5.0, 7.0);
        let elements = [spring(0, 1, k1), spring(2, 3, k2)];
        let mut prescribed = vec![None; 4];
        prescribed[0] = Some(0.0);
        let mut load = vec![0.0; 4];
        load[3] = p;
        let u = solve(&elements, &load, &prescribed, 0, &[row(2, 1)]).expect("solve");
        let want = [0.0, p / k1, p / k1, p / k1 + p / k2];
        let err = (1..4).map(|i| rel(u[i], want[i])).fold(0.0_f64, f64::max);
        assert!(
            err <= MPC_ROUND_OFF_REL.ratio().value(),
            "{u:?} vs {want:?}: {err:e}"
        );
    }

    /// Oracle (closed-form, AR's hand check, #3057): spring `k1` from the wall (dof 0, held at 0) to dof 1;
    /// spring `k2` from dof 2 to the wall (dof 3, held at 0); the gap row `u2 = u1 + g`, `g` the extra dof
    /// (dof 4) carrying `F`. Stationary where `k1 u1 + k2 (u1+g) = 0` and `k2 (u1+g) = F`:
    /// `u1 = -F/k1`, `u2 = F/k2`, `g = F/k1 + F/k2`.
    #[test]
    fn gap_springs() {
        let (k1, k2, f) = (3.0, 5.0, 7.0);
        let elements = [spring(0, 1, k1), spring(2, 3, k2)];
        let mut prescribed = vec![None; 5];
        prescribed[0] = Some(0.0);
        prescribed[3] = Some(0.0);
        let mut load = vec![0.0; 5];
        load[4] = f;
        let gap = Constraint {
            slave: (2, 0),
            terms: vec![((1, 0), 1.0)],
            gap: Some((0, 1.0)),
            b: 0.0,
        };
        let u = solve(&elements, &load, &prescribed, 1, &[gap]).expect("solve");
        let want = [0.0, -f / k1, f / k2, 0.0, f / k1 + f / k2];
        let err = [1, 2, 4]
            .into_iter()
            .map(|i| rel(u[i], want[i]))
            .fold(0.0_f64, f64::max);
        assert!(
            err <= MPC_ROUND_OFF_REL.ratio().value(),
            "{u:?} vs {want:?}: {err:e}"
        );
    }

    /// A constant and a fixed master: `u2 = u1 + 0.5` with `u1` held at 2 gives `u2 = 2.5` exactly.
    #[test]
    fn constant_and_fixed_master() {
        let elements = [spring(0, 1, 1.0), spring(2, 3, 1.0)];
        let prescribed = [Some(0.0), Some(2.0), None, None];
        let mut r = row(2, 1);
        r.b = 0.5;
        let u = solve(&elements, &[0.0; 4], &prescribed, 0, &[r]).expect("solve");
        assert!(rel(u[2], 2.5) <= MPC_ROUND_OFF_REL.ratio().value(), "{u:?}");
    }

    /// Each refusal's text names both rows (a fixed slave names its row and the dof).
    #[test]
    fn refusals_name_both_rows() {
        let prescribed = [Some(0.0), None, None];
        let red = |rows: &[Constraint]| {
            Reduction::new(1, 0, &prescribed, rows)
                .expect_err("refused")
                .to_string()
        };
        let e = red(&[row(0, 1)]);
        assert!(e.contains("row 0") && e.contains("fixed"), "{e}");
        let e = red(&[row(2, 1), row(2, 1)]);
        assert!(e.contains("rows 0 and 1"), "{e}");
        let e = red(&[row(2, 1), row(1, 2)]);
        assert!(e.contains("rows 0 and 1"), "{e}");
    }

    /// A row taking its own slave as a master names one row, not "rows r and r".
    #[test]
    fn a_row_taking_its_own_slave_as_master_names_one_row() {
        let prescribed = [Some(0.0), None, None];
        let e = Reduction::new(1, 0, &prescribed, &[row(2, 2)])
            .expect_err("refused")
            .to_string();
        assert!(e.contains("row 0") && !e.contains("rows 0 and 0"), "{e}");
        assert!(e.contains("its own slave dof 2"), "{e}");
    }
}
