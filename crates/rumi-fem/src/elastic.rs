//! Linear isotropic elasticity on Tet4 (and Tet10, Hex8, Wedge6) with thermal-strain and body-force loads: element stiffness,
//! vector assembly, per-component Dirichlet by elimination and a sparse Cholesky solve.
//!
//! Voigt order `[xx, yy, zz, xy, yz, zx]`, engineering shear strains. SI inside: m, Pa, N.

use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Side};
use rumi_core::{BodyForce, Cte, Length, Ratio, Stress, Temperature};
use rumi_mesh::{Axis, VolumeMesh};

use crate::Error;
use crate::tet4::{self, Xyz};
use crate::{hex8, tet10, wedge6};

/// Strain-displacement rows of one node with shape-function gradient `g`: `ε = Σ_i B_i u_i`.
pub(crate) fn b(g: Xyz) -> [[f64; 3]; 6] {
    let [x, y, z] = g;
    [
        [x, 0.0, 0.0],
        [0.0, y, 0.0],
        [0.0, 0.0, z],
        [y, x, 0.0],
        [0.0, z, y],
        [z, 0.0, x],
    ]
}

/// Isotropic elasticity matrix `σ = D ε`, in Pa for `e` in Pa.
pub(crate) fn d(e: f64, nu: f64) -> [[f64; 6]; 6] {
    let c = e / ((1.0 + nu) * (1.0 - 2.0 * nu));
    let (a, l, g) = (c * (1.0 - nu), c * nu, c * (1.0 - 2.0 * nu) / 2.0);
    [
        [a, l, l, 0.0, 0.0, 0.0],
        [l, a, l, 0.0, 0.0, 0.0],
        [l, l, a, 0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, g, 0.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, g, 0.0],
        [0.0, 0.0, 0.0, 0.0, 0.0, g],
    ]
}

/// `Bᵀ s` for one node's rows: the 3-vector `Σ_k B[k][c] s[k]`.
fn bt(bi: &[[f64; 3]; 6], s: [f64; 6]) -> [f64; 3] {
    [0, 1, 2].map(|c| (0..6).map(|k| bi[k][c] * s[k]).sum())
}

/// Element stiffness `K = V Bᵀ D B` (N/m) and load `f = V Bᵀ D ε_th + ∫ N b dV` (N), local dof `3 a + c`
/// for node `a`, component `c`, for a uniform thermal strain `eps_th` (a linear ΔT integrates exactly to
/// its nodal mean) and the nodal body force `body` (N/m³, linear in the tet: `V/20 · (b_a + Σ_d b_d)`).
fn element(
    x: [Xyz; 4],
    dm: &[[f64; 6]; 6],
    eps_th: f64,
    body: [[f64; 3]; 4],
) -> ([[f64; 12]; 12], [f64; 12]) {
    let (v, g) = tet4::volume_and_gradients(x);
    let bs = g.map(b);
    let mut k = [[0.0; 12]; 12];
    let mut f = [0.0; 12];
    let sigma_th = dm.map(|row| eps_th * (row[0] + row[1] + row[2]));
    let body_sum = [0, 1, 2].map(|c| body.iter().map(|ba| ba[c]).sum::<f64>());
    for (a, ba) in bs.iter().enumerate() {
        for (c, fc) in bt(ba, sigma_th).into_iter().enumerate() {
            f[3 * a + c] = v * fc + v / 20.0 * (body[a][c] + body_sum[c]);
        }
        for (bb, bj) in bs.iter().enumerate() {
            for cb in 0..3 {
                // Column cb of D B_b, then B_aᵀ times it.
                let dbj = dm.map(|row| (0..6).map(|m| row[m] * bj[m][cb]).sum::<f64>());
                for (ca, kc) in bt(ba, dbj).into_iter().enumerate() {
                    k[3 * a + ca][3 * bb + cb] = v * kc;
                }
            }
        }
    }
    (k, f)
}

/// Tet10 stiffness `K = ∫ Bᵀ D B dV` (degree-2 Keast rule) and load `f = ∫ Bᵀ D ε_th dV + ∫ Nᵀ b dV`
/// (degree-3 rule) in the order of `tet10`'s nodes, local dof `3 a + c`, for the nodal temperature rise
/// `dt` (K) interpolated by the shape functions, the CTE `alpha` and the corner body force `body` (N/m³),
/// interpolated linearly from the four corners (`Σ L_k b_k`) as Tet4 does, so `N b` is cubic and the
/// degree-3 rule integrates it exactly. `None` when the Jacobian is not positive at a quadrature point.
fn element10(
    x: &[Xyz; 10],
    dm: &[[f64; 6]; 6],
    alpha: f64,
    dt: &[f64; 10],
    body: &[[f64; 3]; 4],
) -> Option<(Vec<f64>, Vec<f64>)> {
    let mut k = vec![0.0; 900];
    let mut f = vec![0.0; 30];
    let rule = &tet10::DEGREE_2;
    for (&l, &w) in rule.points.iter().zip(rule.weights) {
        let (det, g) = tet10::jacobian_gradients(x, l)?;
        let bs = g.map(b);
        for (a, ba) in bs.iter().enumerate() {
            for (bb, bj) in bs.iter().enumerate() {
                for cb in 0..3 {
                    let dbj = dm.map(|row| (0..6).map(|m| row[m] * bj[m][cb]).sum::<f64>());
                    for (ca, kc) in bt(ba, dbj).into_iter().enumerate() {
                        k[(3 * a + ca) * 30 + 3 * bb + cb] += w * det * kc;
                    }
                }
            }
        }
    }
    let rule = &tet10::DEGREE_3;
    for (&l, &w) in rule.points.iter().zip(rule.weights) {
        let (det, g) = tet10::jacobian_gradients(x, l)?;
        let n = tet10::shape(l);
        let eps_th = alpha * n.iter().zip(dt).map(|(n, t)| n * t).sum::<f64>();
        let sigma_th = dm.map(|row| eps_th * (row[0] + row[1] + row[2]));
        let b_at = [0, 1, 2].map(|c| l.iter().zip(body).map(|(lk, bk)| lk * bk[c]).sum::<f64>());
        for (a, ga) in g.into_iter().enumerate() {
            for (c, fc) in bt(&b(ga), sigma_th).into_iter().enumerate() {
                f[3 * a + c] += w * det * (fc + n[a] * b_at[c]);
            }
        }
    }
    Some((k, f))
}

/// A hex or wedge by quadrature: row-major stiffness `∫ Bᵀ D B dV` (`3N × 3N`, N/m) and load
/// `∫ Bᵀ D ε_th dV + ∫ Nᵀ b dV` (N), local dof `3 a + c`, for the nodal temperature rise `dt` (K)
/// interpolated by the shape functions, the CTE `alpha` and the nodal body force `body` (N/m³), likewise
/// interpolated. `points` and `weights` are the element's rule on its reference cell, `shape` and `dshape`
/// its shape functions and their reference gradients. `None` when the Jacobian is not positive at a point.
#[allow(clippy::too_many_arguments)]
fn element_quadrature<const N: usize>(
    x: &[Xyz; N],
    dm: &[[f64; 6]; 6],
    alpha: f64,
    dt: &[f64; N],
    body: &[[f64; 3]; N],
    points: &[[f64; 3]],
    weights: &[f64],
    shape: fn([f64; 3]) -> [f64; N],
    dshape: fn([f64; 3]) -> [[f64; 3]; N],
) -> Option<(Vec<f64>, Vec<f64>)> {
    let nd = 3 * N;
    let mut k = vec![0.0; nd * nd];
    let mut f = vec![0.0; nd];
    for (&r, &w) in points.iter().zip(weights) {
        let (det, g) = hex8::jacobian_gradients(x, &dshape(r))?;
        let n = shape(r);
        let eps_th = alpha * n.iter().zip(dt).map(|(n, t)| n * t).sum::<f64>();
        let sigma_th = dm.map(|row| eps_th * (row[0] + row[1] + row[2]));
        let b_at = [0, 1, 2].map(|c| n.iter().zip(body).map(|(n, bk)| n * bk[c]).sum::<f64>());
        let bs = g.map(b);
        // D·B_b column by column: it depends on b only, so once per point, not once per (a, b).
        let dbs: [[[f64; 3]; 6]; N] = bs.map(|bj| {
            let mut db = [[0.0; 3]; 6];
            for (r, row) in dm.iter().enumerate() {
                for cb in 0..3 {
                    db[r][cb] = (0..6).map(|m| row[m] * bj[m][cb]).sum::<f64>();
                }
            }
            db
        });
        for (a, ba) in bs.iter().enumerate() {
            for (c, fc) in bt(ba, sigma_th).into_iter().enumerate() {
                f[3 * a + c] += w * det * (fc + n[a] * b_at[c]);
            }
            for (bb, db) in dbs.iter().enumerate() {
                for cb in 0..3 {
                    let dbj = db.map(|row| row[cb]);
                    for (ca, kc) in bt(ba, dbj).into_iter().enumerate() {
                        k[(3 * a + ca) * nd + 3 * bb + cb] += w * det * kc;
                    }
                }
            }
        }
    }
    Some((k, f))
}

fn component(axis: Axis) -> usize {
    match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    }
}

/// An isotropic thermo-elastic material: Young's modulus `e`, Poisson's ratio `nu` and CTE `alpha`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElasticMaterial {
    /// Young's modulus.
    pub e: Stress,
    /// Poisson's ratio.
    pub nu: Ratio,
    /// Coefficient of thermal expansion.
    pub alpha: Cte,
}

/// The loads of [`solve_elastic`]: the thermal strain `alpha (T - t_ref)` from the nodal `temperature`
/// and the nodal `body_force`, both indexed like `mesh.nodes`.
///
/// One struct, not separate arguments, because [`crate::element_stress`] takes the same `Loads` as the solve: the
/// thermal strain it subtracts is then the one the solve loaded with, and cannot drift from it (#113).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loads<'a> {
    /// Temperature at every node.
    pub temperature: &'a [Temperature],
    /// The stress-free temperature.
    pub t_ref: Temperature,
    /// Body force `[x, y, z]` at every node, in N/m³, interpolated linearly from the four corners of each tet
    /// (a Tet10's mid-edge values are not read).
    pub body_force: &'a [[BodyForce; 3]],
}

/// How a Hex8's stiffness is formed (ADR-0059's options struct).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Hex8 {
    /// Full 2×2×2 Gauss integration of the trilinear element.
    #[default]
    Full,
    /// The trilinear element plus nine incompatible modes (Taylor, Beresford and Wilson 1976), condensed per
    /// element (`hex8::incompatible_element`): softer in bending (no shear locking). Its extra
    /// [`Error::Singular`] causes are listed on [`solve_elastic_with`].
    Incompatible,
}

/// Options of [`solve_elastic_with`]; `Default` is what [`solve_elastic`] uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ElasticOptions {
    /// The Hex8 formulation.
    pub hex8: Hex8,
}

/// Solves static linear elasticity `K u = f` as [`solve_elastic_with`] with the default [`ElasticOptions`].
pub fn solve_elastic(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    loads: &Loads<'_>,
    fixed: &[(usize, Axis, Length)],
) -> Result<Vec<[Length; 3]>, Error> {
    solve_elastic_with(mesh, material, loads, fixed, &ElasticOptions::default())
}

/// Solves static linear elasticity `K u = f` on `mesh` with `material[c]` in cell `c`, constant in each
/// cell, indexed in ADR-0058's order: `mesh.tets`, then `mesh.hexes`, then `mesh.wedges`. The load is the
/// thermal strain `alpha (T - t_ref)` of `loads.temperature` plus `loads.body_force` ([`Loads`]). `fixed`
/// prescribes displacement components `(node, axis, u)`; a later entry for the same component wins.
/// Returns u per node, in mm.
///
/// The body-force load is consistent, `f_i = ∫ N_i b dV`: for a tet of volume V, component c,
/// `f_ac = V/20 · (b_ac + Σ_d b_dc)`.
///
/// The fixed components must remove every rigid-body motion of every connected part, and every free
/// node must belong to a cell; otherwise this returns [`Error::Singular`]. A `temperature` or `body_force`
/// that is not one value per node, or a `material` that is not one per cell (then `nodes` is the cell
/// count), returns [`Error::SourceLength`].
///
/// A mesh with `tet_mids` is solved as Tet10 (`tet10`): isoparametric, ∫BᵀDB by a degree-2 rule, the
/// thermal and body loads by a degree-3 rule, ΔT interpolated from all ten nodes and the body force linearly
/// from the four corners. A non-positive Jacobian at a quadrature point is [`Error::Singular`] naming the
/// tet.
///
/// Hexes are isoparametric trilinear (`hex8`), ∫BᵀDB by the 2×2×2 Gauss rule (`options.hex8`); wedges are
/// linear (`wedge6`), by the three-point triangle rule times two-point Gauss. Both interpolate ΔT and the
/// body force from their own nodes and integrate both loads by the same rule. A non-positive Jacobian at
/// a quadrature point is [`Error::Singular`] naming the cell's nodes, under `Hex8::Incompatible` also a
/// non-positive Jacobian at the centroid or an incompatible-mode stiffness `K_αα` that is not positive
/// definite. A hex or wedge corner that is a
/// `tet_mids` node is [`Error::MidNodeInCell`], one that is not a mesh node [`Error::NodeOutOfRange`].
pub fn solve_elastic_with(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    loads: &Loads<'_>,
    fixed: &[(usize, Axis, Length)],
    options: &ElasticOptions,
) -> Result<Vec<[Length; 3]>, Error> {
    let ElasticOptions { hex8 } = *options;
    let &Loads {
        temperature,
        t_ref,
        body_force,
    } = loads;
    let cells = mesh.tets.len() + mesh.hexes.len() + mesh.wedges.len();
    if material.len() != cells {
        return Err(Error::SourceLength {
            len: material.len(),
            nodes: cells,
        });
    }
    let n = mesh.nodes.len();
    for len in [temperature.len(), body_force.len()] {
        if len != n {
            return Err(Error::SourceLength { len, nodes: n });
        }
    }
    let mut prescribed = vec![None; 3 * n];
    for &(node, axis, u) in fixed {
        if node >= n {
            return Err(Error::NodeOutOfRange { node, nodes: n });
        }
        prescribed[3 * node + component(axis)] = Some(u.m());
    }
    // Free dof → equation number.
    let mut n_free = 0;
    let eq: Vec<Option<usize>> = prescribed
        .iter()
        .map(|p| {
            p.is_none().then(|| {
                n_free += 1;
                n_free - 1
            })
        })
        .collect();

    let quadratic = !mesh.tet_mids.is_empty();
    if quadratic && mesh.tet_mids.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: mesh.tet_mids.len(),
            nodes: mesh.tets.len(),
        });
    }
    if let Some(&node) = mesh.tet_mids.iter().flatten().find(|&&i| i >= n) {
        return Err(Error::NodeOutOfRange { node, nodes: n });
    }
    let mut is_mid = vec![false; n];
    for &m in mesh.tet_mids.iter().flatten() {
        is_mid[m] = true;
    }
    for &node in mesh
        .hexes
        .iter()
        .flatten()
        .chain(mesh.wedges.iter().flatten())
    {
        if node >= n {
            return Err(Error::NodeOutOfRange { node, nodes: n });
        }
        if is_mid[node] {
            return Err(Error::MidNodeInCell { node });
        }
    }
    let xyz = nodes_m(mesh);
    let dt_at = |i: usize| temperature[i].value() - t_ref.value();
    let singular = |nodes: &[usize], reason: &str| Error::Singular {
        detail: format!("cell {nodes:?} {reason}"),
    };
    // Every cell as its nodes, row-major stiffness and load, tets then hexes then wedges.
    let mut elements: Vec<(Vec<usize>, Vec<f64>, Vec<f64>)> = Vec::with_capacity(cells);
    let mut materials = material.iter();
    for (e, t) in mesh.tets.iter().enumerate() {
        let m = materials.next().expect("one material per cell");
        let dm = d(m.e.value(), m.nu.value());
        elements.push(if quadratic {
            let nodes: Vec<usize> = t.iter().chain(&mesh.tet_mids[e]).copied().collect();
            let at = |i: usize| nodes[i];
            let (ke, fe) = element10(
                &std::array::from_fn(|i| xyz[at(i)]),
                &dm,
                m.alpha.value(),
                &std::array::from_fn(|i| dt_at(at(i))),
                &std::array::from_fn(|i| body_force[at(i)].map(|b| b.value())), // corners only: the mid-edge values do not enter
            )
            .ok_or_else(|| Error::Singular {
                detail: format!("tet {e} has a non-positive Jacobian at a quadrature point"),
            })?;
            (nodes, ke, fe)
        } else {
            let dt = mean_dt(t, temperature, t_ref);
            let body = t.map(|i| body_force[i].map(|b| b.value()));
            let (ke, fe) = element(t.map(|i| xyz[i]), &dm, m.alpha.value() * dt, body);
            (
                t.to_vec(),
                ke.iter().flatten().copied().collect(),
                fe.to_vec(),
            )
        });
    }
    for h in &mesh.hexes {
        let m = materials.next().expect("one material per cell");
        let (x, dm) = (h.map(|i| xyz[i]), d(m.e.value(), m.nu.value()));
        let (dt, body) = (h.map(dt_at), h.map(|i| body_force[i].map(|b| b.value())));
        let (ke, fe) = match hex8 {
            Hex8::Full => element_quadrature(
                &x,
                &dm,
                m.alpha.value(),
                &dt,
                &body,
                &hex8::GAUSS_2X2X2.points,
                &hex8::GAUSS_2X2X2.weights,
                hex8::shape,
                hex8::shape_ref_gradients,
            )
            .ok_or(hex8::NON_POSITIVE_QUADRATURE),
            Hex8::Incompatible => hex8::incompatible_element(&x, &dm, m.alpha.value(), &dt, &body),
        }
        .map_err(|reason| singular(h, reason))?;
        elements.push((h.to_vec(), ke, fe));
    }
    for w in &mesh.wedges {
        let m = materials.next().expect("one material per cell");
        let (ke, fe) = element_quadrature(
            &w.map(|i| xyz[i]),
            &d(m.e.value(), m.nu.value()),
            m.alpha.value(),
            &w.map(dt_at),
            &w.map(|i| body_force[i].map(|b| b.value())),
            &wedge6::RULE.points,
            &wedge6::RULE.weights,
            wedge6::shape,
            wedge6::shape_ref_gradients,
        )
        .ok_or_else(|| singular(w, hex8::NON_POSITIVE_QUADRATURE))?;
        elements.push((w.to_vec(), ke, fe));
    }
    // The one scatter: the lower triangle of each element into the triplets, the fixed columns into the
    // right-hand side.
    let mut triplets = Vec::new();
    let mut rhs = Mat::<f64>::zeros(n_free, 1);
    for (nodes, ke, fe) in &elements {
        let nd = 3 * nodes.len();
        let dofs: Vec<usize> = (0..nd).map(|p| 3 * nodes[p / 3] + p % 3).collect();
        for (p, &gp) in dofs.iter().enumerate() {
            let Some(i) = eq[gp] else { continue };
            rhs[(i, 0)] += fe[p];
            for (q, &gq) in dofs.iter().enumerate() {
                match (eq[gq], prescribed[gq]) {
                    // Lower triangle only: that is the side the Cholesky reads.
                    (Some(j), _) if j <= i => triplets.push(Triplet::new(i, j, ke[p * nd + q])),
                    (Some(_), _) => {}
                    (None, Some(u)) => rhs[(i, 0)] -= ke[p * nd + q] * u,
                    (None, None) => unreachable!("a dof is free or fixed"),
                }
            }
        }
    }
    // Nothing reads the element store again: free it before the factorisation's peak.
    drop(elements);

    let mut u: Vec<f64> = prescribed.iter().map(|p| p.unwrap_or_default()).collect();
    if n_free > 0 {
        let k_ff = SparseColMat::<usize, f64>::try_new_from_triplets(n_free, n_free, &triplets)
            .map_err(|e| Error::Singular {
                detail: format!("{e:?}"),
            })?;
        let llt = k_ff.sp_cholesky(Side::Lower).map_err(|e| Error::Singular {
            detail: format!("{e:?}"),
        })?;
        llt.solve_in_place(rhs.as_mut());
        for (dof, e) in eq.iter().enumerate() {
            if let &Some(i) = e {
                u[dof] = rhs[(i, 0)];
            }
        }
    }
    Ok(per_node(u))
}

/// Groups the displacement vector `u` (m, three DOFs per node in DOF order) into one `[x, y, z]` per node.
fn per_node(u: Vec<f64>) -> Vec<[Length; 3]> {
    u.as_chunks::<3>()
        .0
        .iter()
        .map(|c| c.map(Length::from_m))
        .collect()
}

/// Per-tet stress; the contract is [`crate::element_stress`]'s.
pub fn element_stress(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    loads: &Loads<'_>,
    u: &[[Length; 3]],
) -> Result<Vec<[Stress; 6]>, Error> {
    if material.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: material.len(),
            nodes: mesh.tets.len(),
        });
    }
    let n = mesh.nodes.len();
    for len in [loads.temperature.len(), u.len()] {
        if len != n {
            return Err(Error::SourceLength { len, nodes: n });
        }
    }
    let quadratic = !mesh.tet_mids.is_empty();
    if quadratic && mesh.tet_mids.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: mesh.tet_mids.len(),
            nodes: mesh.tets.len(),
        });
    }
    if let Some(&node) = mesh.tet_mids.iter().flatten().find(|&&i| i >= n) {
        return Err(Error::NodeOutOfRange { node, nodes: n });
    }
    let xyz = nodes_m(mesh);
    mesh.tets
        .iter()
        .zip(material)
        .enumerate()
        .map(|(e, (t, m))| {
            // Nodes, gradients and the thermal strain: Tet4's mean ΔT, or Tet10's quadratic ΔT at the centroid.
            let (nodes, g, eps_th): (Vec<usize>, Vec<Xyz>, f64) = if quadratic {
                let nodes: Vec<usize> = t.iter().chain(&mesh.tet_mids[e]).copied().collect();
                let x: [Xyz; 10] = std::array::from_fn(|i| xyz[nodes[i]]);
                let l = [0.25; 4];
                let (_, g) = tet10::jacobian_gradients(&x, l).ok_or_else(|| Error::Singular {
                    detail: format!("tet {e} has a non-positive Jacobian at its centroid"),
                })?;
                let dt = tet10::shape(l)
                    .iter()
                    .zip(&nodes)
                    .map(|(n, &i)| n * (loads.temperature[i].value() - loads.t_ref.value()))
                    .sum::<f64>();
                (nodes, g.to_vec(), m.alpha.value() * dt)
            } else {
                let (_, g) = tet4::volume_and_gradients(t.map(|i| xyz[i]));
                let eps_th = m.alpha.value() * mean_dt(t, loads.temperature, loads.t_ref);
                (t.to_vec(), g.to_vec(), eps_th)
            };
            let mut strain = [-eps_th, -eps_th, -eps_th, 0.0, 0.0, 0.0];
            for (ga, &i) in g.into_iter().zip(&nodes) {
                let ba = b(ga);
                for (s, row) in strain.iter_mut().zip(&ba) {
                    *s += (0..3).map(|c| row[c] * u[i][c].m()).sum::<f64>();
                }
            }
            Ok(d(m.e.value(), m.nu.value())
                .map(|row| Stress::new((0..6).map(|k| row[k] * strain[k]).sum())))
        })
        .collect()
}

/// Node coordinates in m, indexed like `mesh.nodes`.
pub(crate) fn nodes_m(mesh: &VolumeMesh) -> Vec<Xyz> {
    mesh.nodes
        .iter()
        .map(|p| [p.x.m(), p.y.m(), p.z.m()])
        .collect()
}

/// The mean of `T − t_ref` over tet `t`'s nodes, in K: a linear ΔT's uniform part, the tet's thermal load.
fn mean_dt(t: &[usize; 4], temperature: &[Temperature], t_ref: Temperature) -> f64 {
    t.iter()
        .map(|&i| temperature[i].value() - t_ref.value())
        .sum::<f64>()
        / 4.0
}

#[cfg(test)]
mod tests {
    //! Patch tests (plan #4, #15) on a 2×2×2-cell Kuhn cube: Tet4 reproduces any linear displacement
    //! field exactly, so every check bounds roundoff only.

    use super::*;
    use rumi_core::Point3;
    use rumi_predicates::{Orientation, orient3d};
    use std::collections::BTreeMap;

    #[test]
    fn per_node_groups_three_dofs_in_order() {
        let nodes = per_node(vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
        let m: Vec<[f64; 3]> = nodes.iter().map(|n| n.map(Length::m)).collect();
        assert_eq!(m, vec![[0.0, 1.0, 2.0], [3.0, 4.0, 5.0]]);
    }

    const N: usize = 2;
    /// Cube side, in mm.
    const SIDE_MM: f64 = 20.0;
    /// 70 GPa, ν 0.33, 23e-6 /K: aluminium-like, so the numbers have realistic magnitudes.
    const E_PA: f64 = 70e9;
    const NU: f64 = 0.33;
    const ALPHA: f64 = 23e-6;

    fn node(i: usize, j: usize, k: usize) -> usize {
        (k * (N + 1) + j) * (N + 1) + i
    }

    /// N³ cells of side `SIDE_MM / N`, each split into the 6 Kuhn tets.
    fn cube() -> VolumeMesh {
        kuhn_box([N; 3], SIDE_MM / N as f64)
    }

    /// `cells[0] × cells[1] × cells[2]` cells of side `h` mm from the origin, each split into the 6 Kuhn
    /// tets along its (0,0,0)-(1,1,1) diagonal, made positive. Node `(i, j, k)` is
    /// `(k (cells[1] + 1) + j) (cells[0] + 1) + i`.
    fn kuhn_box(cells: [usize; 3], h: f64) -> VolumeMesh {
        let [nx, ny, nz] = cells;
        let node = |i: usize, j: usize, k: usize| (k * (ny + 1) + j) * (nx + 1) + i;
        let mut nodes = Vec::new();
        for k in 0..=nz {
            for j in 0..=ny {
                for i in 0..=nx {
                    nodes.push(Point3 {
                        x: Length::new(i as f64 * h),
                        y: Length::new(j as f64 * h),
                        z: Length::new(k as f64 * h),
                    });
                }
            }
        }
        let perms = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let mut tets = Vec::new();
        for k in 0..nz {
            for j in 0..ny {
                for i in 0..nx {
                    for perm in perms {
                        let mut c = [i, j, k];
                        let mut tet = [node(i, j, k); 4];
                        for (step, &a) in perm.iter().enumerate() {
                            c[a] += 1;
                            tet[step + 1] = node(c[0], c[1], c[2]);
                        }
                        let o = |t: [usize; 4]| {
                            orient3d(nodes[t[0]], nodes[t[1]], nodes[t[2]], nodes[t[3]])
                        };
                        if o(tet) == Orientation::Negative {
                            tet.swap(2, 3);
                        }
                        assert_eq!(o(tet), Orientation::Positive);
                        tets.push(tet);
                    }
                }
            }
        }
        VolumeMesh {
            nodes,
            tets,
            boundary: BTreeMap::new(),
            ..Default::default()
        }
    }

    fn mm(p: &Point3) -> [f64; 3] {
        [p.x.value(), p.y.value(), p.z.value()]
    }

    fn on_plane(p: &Point3, axis: Axis, at: f64) -> bool {
        rumi_mesh::FacePlane {
            axis,
            at: Length::new(at),
        }
        .contains(p)
    }

    /// Rollers on the three coordinate planes through the origin: x = 0 fixes u_x, and so on.
    fn rollers(mesh: &VolumeMesh) -> Vec<(usize, Axis, Length)> {
        let mut fixed = Vec::new();
        for (n, p) in mesh.nodes.iter().enumerate() {
            for axis in [Axis::X, Axis::Y, Axis::Z] {
                if on_plane(p, axis, 0.0) {
                    fixed.push((n, axis, Length::new(0.0)));
                }
            }
        }
        fixed
    }

    /// `E_PA`, `NU` and `ALPHA` in every tet of `mesh`.
    fn aluminium(mesh: &VolumeMesh) -> Vec<ElasticMaterial> {
        let m = ElasticMaterial {
            e: Stress::new(E_PA),
            nu: Ratio::new(NU),
            alpha: Cte::new(ALPHA),
        };
        vec![m; mesh.tets.len()]
    }

    fn solve(mesh: &VolumeMesh, dt: f64, fixed: &[(usize, Axis, Length)]) -> Vec<[Length; 3]> {
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &vec![Temperature::new(t_ref.value() + dt); mesh.nodes.len()],
            t_ref,
            body_force: &vec![[BodyForce::default(); 3]; mesh.nodes.len()],
        };
        solve_elastic(mesh, &aluminium(mesh), &loads, fixed).expect("solve")
    }

    /// Asserts every node's u (mm) equals `want(xyz mm)` within `DISPLACEMENT_REL` of `scale` (mm).
    fn assert_field(
        mesh: &VolumeMesh,
        u: &[[Length; 3]],
        scale: f64,
        want: impl Fn([f64; 3]) -> [f64; 3],
    ) {
        assert_eq!(u.len(), mesh.nodes.len());
        for (n, (un, p)) in u.iter().zip(&mesh.nodes).enumerate() {
            let w = want(mm(p));
            for c in 0..3 {
                assert!(
                    (un[c].value() - w[c]).abs() <= crate::tolerances::DISPLACEMENT_REL * scale,
                    "node {n} component {c}: u = {} mm, want {} mm",
                    un[c].value(),
                    w[c]
                );
            }
        }
    }

    #[test]
    fn uniform_strain_is_reproduced() {
        let mesh = cube();
        // u = G x with a general (non-symmetric) G: strain plus a small rotation. 1e-3-scale entries.
        let g = [
            [1.0e-3, 0.4e-3, -0.2e-3],
            [-0.3e-3, -0.5e-3, 0.6e-3],
            [0.1e-3, 0.7e-3, 0.8e-3],
        ];
        let lin = |x: [f64; 3]| g.map(|row| row[0] * x[0] + row[1] * x[1] + row[2] * x[2]);
        // Prescribe every component on the boundary; the centre node is free.
        let fixed: Vec<_> = mesh
            .nodes
            .iter()
            .enumerate()
            .filter(|&(n, _)| n != node(1, 1, 1))
            .flat_map(|(n, p)| {
                let u = lin(mm(p));
                [Axis::X, Axis::Y, Axis::Z]
                    .into_iter()
                    .zip(u)
                    .map(move |(a, c)| (n, a, Length::new(c)))
            })
            .collect();
        let u = solve(&mesh, 0.0, &fixed);
        assert_field(&mesh, &u, 1e-3 * SIDE_MM, lin);
    }

    #[test]
    fn uniaxial_stress_is_e_times_strain() {
        let mesh = cube();
        let eps = 1e-3;
        let mut fixed = rollers(&mesh);
        for (n, p) in mesh.nodes.iter().enumerate() {
            if on_plane(p, Axis::Z, SIDE_MM) {
                fixed.push((n, Axis::Z, Length::new(eps * SIDE_MM)));
            }
        }
        let u = solve(&mesh, 0.0, &fixed);
        assert_field(&mesh, &u, eps * SIDE_MM, |x| {
            [-NU * eps * x[0], -NU * eps * x[1], eps * x[2]]
        });

        // σ = D B u in every tet: only σ_zz, equal to E ε.
        let dm = d(E_PA, NU);
        let want = [0.0, 0.0, E_PA * eps, 0.0, 0.0, 0.0];
        for (t, tet) in mesh.tets.iter().enumerate() {
            let x = tet.map(|i| mm(&mesh.nodes[i]).map(|c| Length::new(c).m()));
            let (_, g) = tet4::volume_and_gradients(x);
            let mut strain = [0.0; 6];
            for (a, &i) in tet.iter().enumerate() {
                let bi = b(g[a]);
                for (k, s) in strain.iter_mut().enumerate() {
                    *s += (0..3).map(|c| bi[k][c] * u[i][c].m()).sum::<f64>();
                }
            }
            for k in 0..6 {
                let sigma: f64 = (0..6).map(|m| dm[k][m] * strain[m]).sum();
                assert!(
                    (sigma - want[k]).abs() <= crate::tolerances::STRESS_REL * E_PA * eps,
                    "tet {t} σ[{k}] = {sigma} Pa, want {} Pa",
                    want[k]
                );
            }
        }
    }

    #[test]
    fn uniform_temperature_rise_with_rollers_expands_freely() {
        let mesh = cube();
        let dt = 50.0;
        let u = solve(&mesh, dt, &rollers(&mesh));
        assert_field(&mesh, &u, ALPHA * dt * SIDE_MM, |x| {
            x.map(|c| ALPHA * dt * c)
        });
    }

    /// #1027: the solution vector splits into one `[x, y, z]` per node, in node order. A 3×2×1 box, so a
    /// node's three coordinates (and so its expected components) differ from its neighbours'.
    #[test]
    fn displacement_is_one_triple_per_node_in_node_order() {
        let mesh = kuhn_box([3, 2, 1], 4.0);
        let dt = 50.0;
        let u = solve(&mesh, dt, &rollers(&mesh));
        assert_field(&mesh, &u, ALPHA * dt * 12.0, |x| x.map(|c| ALPHA * dt * c));
    }

    #[test]
    fn stacked_cubes_expand_by_their_own_alpha() {
        // Two unit cubes stacked in z, α₁ below z = 1 and α₂ above, ν = 0, rollers on the four sides and
        // the base, top free, uniform ΔT. ν = 0 decouples z from the side constraints, so each layer is
        // stress-free along z: u_z = α₁ΔT·z below the shared face and α₁ΔT + α₂ΔT·(z − 1) above it,
        // piecewise linear with its kink on the shared face, which Tet4 reproduces exactly.
        let mesh = kuhn_box([1, 1, 2], 1.0);
        let (alpha_1, alpha_2, dt) = (10e-6, 30e-6, 50.0);
        let material: Vec<ElasticMaterial> = mesh
            .tets
            .iter()
            .map(|t| {
                let z = t.iter().map(|&i| mesh.nodes[i].z.value()).sum::<f64>() / 4.0;
                ElasticMaterial {
                    e: Stress::new(E_PA),
                    nu: Ratio::new(0.0),
                    alpha: Cte::new(if z < 1.0 { alpha_1 } else { alpha_2 }),
                }
            })
            .collect();
        let mut fixed = Vec::new();
        for (n, p) in mesh.nodes.iter().enumerate() {
            for (axis, at) in [
                (Axis::X, 0.0),
                (Axis::X, 1.0),
                (Axis::Y, 0.0),
                (Axis::Y, 1.0),
            ] {
                if on_plane(p, axis, at) {
                    fixed.push((n, axis, Length::new(0.0)));
                }
            }
            if on_plane(p, Axis::Z, 0.0) {
                fixed.push((n, Axis::Z, Length::new(0.0)));
            }
        }
        let t_ref = Temperature::new(293.15);
        let n = mesh.nodes.len();
        let loads = Loads {
            temperature: &vec![Temperature::new(t_ref.value() + dt); n],
            t_ref,
            body_force: &vec![[BodyForce::default(); 3]; n],
        };
        let u = solve_elastic(&mesh, &material, &loads, &fixed).expect("solve");
        let scale = (alpha_1 + alpha_2) * dt;
        assert_field(&mesh, &u, scale, |x| {
            let z = x[2];
            let uz = if z <= 1.0 {
                alpha_1 * dt * z
            } else {
                alpha_1 * dt + alpha_2 * dt * (z - 1.0)
            };
            [0.0, 0.0, uz]
        });
    }

    #[test]
    fn uniform_body_force_total_reaction_is_minus_b_v() {
        // Every boundary node fixed at u = 0, so only the centre node is free. The reaction at a fixed
        // dof is (K u - f), with f the consistent load of a uniform b: V/4 · b to each node of a tet. The
        // reactions hold the body up against its weight, so they sum to -b·V over the cube.
        let mesh = cube();
        let centre = node(1, 1, 1);
        let b = [1.0e4, -2.0e4, 3.0e4];
        let fixed: Vec<_> = (0..mesh.nodes.len())
            .filter(|&n| n != centre)
            .flat_map(|n| [Axis::X, Axis::Y, Axis::Z].map(|a| (n, a, Length::new(0.0))))
            .collect();
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &vec![t_ref; mesh.nodes.len()],
            t_ref,
            body_force: &vec![b.map(BodyForce::new); mesh.nodes.len()],
        };
        let u = solve_elastic(&mesh, &aluminium(&mesh), &loads, &fixed).expect("solve");

        let dm = d(E_PA, NU);
        let mut reaction = [0.0; 3];
        for tet in &mesh.tets {
            let x = tet.map(|i| mm(&mesh.nodes[i]).map(|c| Length::new(c).m()));
            let (v, _) = tet4::volume_and_gradients(x);
            let (ke, _) = element(x, &dm, 0.0, [[0.0; 3]; 4]);
            let ue: [f64; 12] = std::array::from_fn(|q| u[tet[q / 3]][q % 3].m());
            for (a, &i) in tet.iter().enumerate() {
                if i == centre {
                    continue;
                }
                for (c, r) in reaction.iter_mut().enumerate() {
                    let ku: f64 = (0..12).map(|q| ke[3 * a + c][q] * ue[q]).sum();
                    *r += ku - v / 4.0 * b[c];
                }
            }
        }
        let volume = Length::new(SIDE_MM).m().powi(3);
        let scale = b.iter().fold(0.0_f64, |m, x| m.max(x.abs())) * volume;
        for c in 0..3 {
            // A reaction is Σ V Bᵀ σ: roundoff only, as for the element stress.
            assert!(
                (reaction[c] + b[c] * volume).abs() <= crate::tolerances::STRESS_REL * scale,
                "component {c}: total reaction {} N, want {} N",
                reaction[c],
                -b[c] * volume
            );
        }
    }

    #[test]
    fn body_force_at_one_node_gives_consistent_split() {
        // oracle: closed-form ∫ N_a N_d dV = V (1 + δ_ad) / 20 over a tet (volume-coordinate integration,
        // Zienkiewicz–Taylor), so b non-zero only at node a loads a with V/10 · b and each other node with
        // V/20 · b. A lumped split (V/4 · b at a, nothing elsewhere) fails it; a uniform b cannot tell.
        let h = Length::new(10.0).m();
        let x = [[0.0, 0.0, 0.0], [h, 0.0, 0.0], [0.0, h, 0.0], [0.0, 0.0, h]];
        let v = h.powi(3) / 6.0;
        let b = [1.0e4, -2.0e4, 3.0e4];
        let a = 2;
        let mut body = [[0.0; 3]; 4];
        body[a] = b;
        let (_, f) = element(x, &d(E_PA, NU), 0.0, body);
        let scale = b.iter().fold(0.0_f64, |m, x| m.max(x.abs())) * v;
        for n in 0..4 {
            let weight = if n == a { 2.0 } else { 1.0 };
            for c in 0..3 {
                let want = v / 20.0 * weight * b[c];
                // f is a sum of four products: roundoff only, as for the element stress.
                assert!(
                    (f[3 * n + c] - want).abs() <= crate::tolerances::STRESS_REL * scale,
                    "node {n} component {c}: f = {} N, want {want} N",
                    f[3 * n + c]
                );
            }
        }
    }

    /// Lamé form of Hooke's law, `σ = λ tr(ε) I + 2 μ ε`, independent of `d`: Voigt `[xx, yy, zz, xy, yz,
    /// zx]` of a symmetric tensor strain `eps`, in Pa for `e` in Pa.
    fn hooke(e: f64, nu: f64, eps: [[f64; 3]; 3]) -> [f64; 6] {
        let lambda = e * nu / ((1.0 + nu) * (1.0 - 2.0 * nu));
        let mu = e / (2.0 * (1.0 + nu));
        let tr = eps[0][0] + eps[1][1] + eps[2][2];
        let s = |i: usize, j: usize| 2.0 * mu * eps[i][j] + if i == j { lambda * tr } else { 0.0 };
        [s(0, 0), s(1, 1), s(2, 2), s(0, 1), s(1, 2), s(2, 0)]
    }

    #[test]
    fn uniform_strain_gives_hookes_law() {
        // oracle: closed-form Hooke's law. u = ε·x is linear, so B u is ε exactly in Voigt form
        // (engineering shears 2 ε_ij) and the stress is σ = λ tr(ε) I + 2 μ ε.
        let mesh = crate::one_tet();
        let nu = 0.3;
        let eps = [
            [1.0e-3, 0.2e-3, -0.4e-3],
            [0.2e-3, -0.5e-3, 0.3e-3],
            [-0.4e-3, 0.3e-3, 0.8e-3],
        ];
        let u: Vec<[Length; 3]> = mesh
            .nodes
            .iter()
            .map(|p| {
                let x = mm(p);
                eps.map(|row| Length::new(row[0] * x[0] + row[1] * x[1] + row[2] * x[2]))
            })
            .collect();
        let material = [ElasticMaterial {
            e: Stress::new(E_PA),
            nu: Ratio::new(nu),
            alpha: Cte::new(ALPHA),
        }];
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &[t_ref; 4],
            t_ref,
            body_force: &[[BodyForce::default(); 3]; 4],
        };
        let sigma = element_stress(&mesh, &material, &loads, &u).expect("stress");
        assert_eq!(sigma.len(), 1);
        let want = hooke(E_PA, nu, eps);
        let scale = want.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
        for (k, (s, w)) in sigma[0].iter().zip(want).enumerate() {
            assert!(
                (s.value() - w).abs() <= crate::tolerances::STRESS_REL * scale,
                "σ[{k}] = {} Pa, want {w} Pa",
                s.value()
            );
        }
    }

    #[test]
    fn free_thermal_expansion_is_stress_free() {
        // oracle: closed-form Hooke's law with σ = D (ε − α ΔT [1, 1, 1, 0, 0, 0]). The nodal ΔT differ
        // and u = α ΔT̄ x with ΔT̄ their mean, the tet's thermal strain, so the mechanical strain is zero.
        let mesh = crate::one_tet();
        let t_ref = Temperature::new(293.15);
        let dts = [20.0, 40.0, 60.0, 80.0];
        let dt_mean = dts.iter().sum::<f64>() / 4.0;
        let u: Vec<[Length; 3]> = mesh
            .nodes
            .iter()
            .map(|p| mm(p).map(|c| Length::new(ALPHA * dt_mean * c)))
            .collect();
        let loads = Loads {
            temperature: &dts.map(|dt| Temperature::new(t_ref.value() + dt)),
            t_ref,
            body_force: &[[BodyForce::default(); 3]; 4],
        };
        let sigma = element_stress(&mesh, &aluminium(&mesh), &loads, &u).expect("stress");
        assert_eq!(sigma.len(), 1);
        // The stress α ΔT̄ would give if fully constrained in one direction sets the scale.
        let scale = E_PA * ALPHA * dt_mean;
        for (k, s) in sigma[0].iter().enumerate() {
            assert!(
                s.value().abs() <= crate::tolerances::STRESS_REL * scale,
                "σ[{k}] = {} Pa, want 0 Pa",
                s.value()
            );
        }
    }

    #[test]
    fn element_stress_wrong_length_displacement_is_an_error() {
        let mesh = crate::one_tet();
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &[t_ref; 4],
            t_ref,
            body_force: &[[BodyForce::default(); 3]; 4],
        };
        assert_eq!(
            element_stress(
                &mesh,
                &aluminium(&mesh),
                &loads,
                &[[Length::default(); 3]; 3]
            ),
            Err(Error::SourceLength { len: 3, nodes: 4 })
        );
    }

    #[test]
    fn wrong_length_body_force_is_an_error() {
        let mesh = cube();
        let t_ref = Temperature::new(293.15);
        let n = mesh.nodes.len();
        let loads = Loads {
            temperature: &vec![t_ref; n],
            t_ref,
            body_force: &vec![[BodyForce::default(); 3]; n - 1],
        };
        assert_eq!(
            solve_elastic(&mesh, &aluminium(&mesh), &loads, &rollers(&mesh)),
            Err(Error::SourceLength {
                len: n - 1,
                nodes: n
            })
        );
    }

    #[test]
    fn wrong_length_temperature_is_an_error() {
        let mesh = crate::one_tet();
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &[t_ref; 3],
            t_ref,
            body_force: &[[BodyForce::default(); 3]; 4],
        };
        assert_eq!(
            solve_elastic(&mesh, &aluminium(&mesh), &loads, &rollers(&mesh)),
            Err(Error::SourceLength { len: 3, nodes: 4 })
        );
    }

    #[test]
    fn wrong_length_material_is_an_error() {
        let mesh = crate::one_tet();
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &[t_ref; 4],
            t_ref,
            body_force: &[[BodyForce::default(); 3]; 4],
        };
        let material = aluminium(&mesh).repeat(2);
        assert_eq!(
            solve_elastic(&mesh, &material, &loads, &rollers(&mesh)),
            Err(Error::SourceLength { len: 2, nodes: 1 })
        );
    }

    /// Oracle: closed form. A column of height `LZ` fixed at z = 0, free on top, loaded by gravity
    /// `b = −ρ|g|` in z with ν = 0: σ_zz = −ρ|g| (LZ − z), so u_z = −ρ|g| (LZ z − z²/2) / E, quadratic, and
    /// Tet10 holds it to roundoff on a Kuhn box with mid-edge nodes.
    #[test]
    fn tet10_gravity_column_is_exact() {
        const LZ: f64 = 4.0;
        /// ρ|g| in N/m³: aluminium, 2700 kg/m³ × 9.81 m/s².
        const RHO_G: f64 = 2700.0 * 9.81;
        let mesh = crate::promote_tet10(kuhn_box([1, 1, 4], 1.0));
        let n = mesh.nodes.len();
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &vec![t_ref; n],
            t_ref,
            body_force: &vec![
                [
                    BodyForce::new(0.0),
                    BodyForce::new(0.0),
                    BodyForce::new(-RHO_G)
                ];
                n
            ],
        };
        let material = vec![
            ElasticMaterial {
                e: Stress::new(E_PA),
                nu: Ratio::new(0.0),
                alpha: Cte::new(ALPHA),
            };
            mesh.tets.len()
        ];
        let u = solve_elastic(&mesh, &material, &loads, &rollers(&mesh)).expect("solve");
        // Lengths are mm: the column is LZ mm tall, so z is in mm and the body force per mm³ is 1e-9 of N/m³.
        let m = 1e-3;
        let scale = RHO_G * (LZ * m).powi(2) / (2.0 * E_PA) / m;
        assert_field(&mesh, &u, scale, |x| {
            let z = x[2] * m;
            [0.0, 0.0, -RHO_G * (LZ * m * z - z * z / 2.0) / E_PA / m]
        });
    }

    /// Oracle: closed form. On one straight-sided Tet10 whose corner body force is linear in x, the element
    /// load is `det Σ_k b_k ∫ N_a L_k dξ`, with `∫ L₀ᵃ L₁ᵇ L₂ᶜ L₃ᵈ dξ = a! b! c! d! / (a+b+c+d+3)!`. The
    /// mid-edge body-force values are off the corner field and must not enter.
    #[test]
    fn tet10_linear_body_force_load_is_exact() {
        const EDGES: [[usize; 2]; 6] = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];
        fn fact(n: usize) -> f64 {
            (1..=n).map(|i| i as f64).product()
        }
        /// `∫ Π L_i^e_i dξ` over the reference tet.
        fn mono(e: [usize; 4]) -> f64 {
            e.iter().map(|&n| fact(n)).product::<f64>() / fact(e.iter().sum::<usize>() + 3)
        }
        let corners: [Xyz; 4] = [
            [0.0, 0.0, 0.0],
            [2.0, 0.1, 0.0],
            [0.3, 1.5, 0.2],
            [0.2, 0.4, 1.8],
        ];
        let x: [Xyz; 10] = std::array::from_fn(|i| match i {
            0..=3 => corners[i],
            _ => {
                let [p, q] = EDGES[i - 4];
                std::array::from_fn(|c| 0.5 * (corners[p][c] + corners[q][c]))
            }
        });
        // b linear in x at the corners; the mid-edge values are not an argument of `element10`.
        let field = |p: Xyz| [1.0 + 2.0 * p[0], -3.0 + 0.5 * p[0], 4.0 - 1.5 * p[0]];
        let body: [[f64; 3]; 4] = std::array::from_fn(|i| field(corners[i]));
        let dm = d(E_PA, 0.3);
        let (_, f) = element10(&x, &dm, 0.0, &[0.0; 10], &body).expect("positive Jacobian");
        let det = {
            let e: [Xyz; 3] =
                std::array::from_fn(|i| std::array::from_fn(|c| corners[i + 1][c] - corners[0][c]));
            e[0][0] * (e[1][1] * e[2][2] - e[1][2] * e[2][1])
                - e[0][1] * (e[1][0] * e[2][2] - e[1][2] * e[2][0])
                + e[0][2] * (e[1][0] * e[2][1] - e[1][1] * e[2][0])
        };
        for a in 0..10 {
            // ∫ N_a L_k: a corner N_a = 2 L_a² - L_a, a mid-edge N_a = 4 L_i L_j.
            let int_nl: [f64; 4] = std::array::from_fn(|k| {
                let mut e = [0; 4];
                e[k] += 1;
                if a < 4 {
                    let mut e2 = e;
                    e2[a] += 2;
                    let mut e1 = e;
                    e1[a] += 1;
                    2.0 * mono(e2) - mono(e1)
                } else {
                    e[EDGES[a - 4][0]] += 1;
                    e[EDGES[a - 4][1]] += 1;
                    4.0 * mono(e)
                }
            });
            for c in 0..3 {
                let want = det * (0..4).map(|k| int_nl[k] * body[k][c]).sum::<f64>();
                let got = f[3 * a + c];
                assert!(
                    (got - want).abs() <= crate::tolerances::QUADRATURE_REL * want.abs().max(1.0),
                    "node {a} component {c}: got {got}, want {want}"
                );
            }
        }
    }

    /// The same column: σ_zz = −ρ|g| (LZ − z) is linear, so the centroid stress of each Tet10 is exact at
    /// the tet's centroid z, and every other component is zero (ν = 0).
    #[test]
    fn tet10_column_stress_at_centroid() {
        const LZ: f64 = 4.0;
        /// ρ|g| in N/m³: aluminium, 2700 kg/m³ × 9.81 m/s².
        const RHO_G: f64 = 2700.0 * 9.81;
        let mesh = crate::promote_tet10(kuhn_box([1, 1, 4], 1.0));
        let n = mesh.nodes.len();
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &vec![t_ref; n],
            t_ref,
            body_force: &vec![
                [
                    BodyForce::new(0.0),
                    BodyForce::new(0.0),
                    BodyForce::new(-RHO_G)
                ];
                n
            ],
        };
        let material = vec![
            ElasticMaterial {
                e: Stress::new(E_PA),
                nu: Ratio::new(0.0),
                alpha: Cte::new(ALPHA),
            };
            mesh.tets.len()
        ];
        let u = solve_elastic(&mesh, &material, &loads, &rollers(&mesh)).expect("solve");
        let sigma = element_stress(&mesh, &material, &loads, &u).expect("stress");
        assert_eq!(sigma.len(), mesh.tets.len());
        let m = 1e-3;
        let scale = RHO_G * LZ * m;
        for (t, (tet, s)) in mesh.tets.iter().zip(&sigma).enumerate() {
            let z_c = tet.iter().map(|&i| mm(&mesh.nodes[i])[2]).sum::<f64>() / 4.0 * m;
            let want = [0.0, 0.0, -RHO_G * (LZ * m - z_c), 0.0, 0.0, 0.0];
            for k in 0..6 {
                assert!(
                    (s[k].value() - want[k]).abs() <= crate::tolerances::STRESS_REL * scale,
                    "tet {t} component {k}: {} Pa, want {} Pa",
                    s[k].value(),
                    want[k]
                );
            }
        }
    }

    /// A positively oriented Tet10 mirrored in z has a negative Jacobian: `Error::Singular` naming tet 0.
    #[test]
    fn tet10_inverted_jacobian_is_singular() {
        let mut mesh = crate::promote_tet10(crate::one_tet());
        for p in &mut mesh.nodes {
            p.z = Length::new(-p.z.value());
        }
        let n = mesh.nodes.len();
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &vec![t_ref; n],
            t_ref,
            body_force: &vec![[BodyForce::default(); 3]; n],
        };
        let err = solve_elastic(&mesh, &aluminium(&mesh), &loads, &rollers(&mesh))
            .expect_err("inverted tet");
        match err {
            Error::Singular { detail } => assert!(detail.contains("tet 0"), "{detail}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn nodes_m_is_in_metres() {
        // Oracle: closed-form, 1 mm = 1e-3 m. x / 1000 and x * 1e-3 both round the same real, so exact.
        let mesh = VolumeMesh {
            nodes: vec![Point3 {
                x: Length::new(1.0),
                y: Length::new(2.0),
                z: Length::new(3.0),
            }],
            ..Default::default()
        };
        assert_eq!(nodes_m(&mesh), vec![[1e-3, 2e-3, 3e-3]]);
    }

    /// How one unit-side (1 mm) layer of a bar is meshed.
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        /// The six Kuhn tets of the cube, along its 0 to t + 2 diagonal.
        Tets,
        /// One hex.
        Hex,
        /// Two wedges, the square split along its 0-2 diagonal.
        Wedges,
    }

    /// One bar: its layers bottom to top, each a kind and a Young's modulus (Pa).
    type Bar<'a> = &'a [(Kind, f64)];

    /// The bars side by side along x, 2 mm apart, as one mesh, with each cell's modulus in ADR-0058's order
    /// (tets, hexes, wedges) and each bar's first node. A bar's layer `l` has its four corners,
    /// counter-clockwise from the bar's origin, at nodes `first + 4 l .. first + 4 l + 4`.
    fn bars_mesh(bars: &[Bar<'_>]) -> (VolumeMesh, Vec<f64>, Vec<usize>) {
        let p = |x: f64, y: f64, z: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let mut mesh = VolumeMesh::default();
        let (mut e_tets, mut e_hexes, mut e_wedges, mut firsts) = (vec![], vec![], vec![], vec![]);
        for (i, bar) in bars.iter().enumerate() {
            let first = mesh.nodes.len();
            firsts.push(first);
            for l in 0..=bar.len() {
                for (x, y) in corners {
                    mesh.nodes.push(p(2.0 * i as f64 + x, y, l as f64));
                }
            }
            for (l, &(kind, e)) in bar.iter().enumerate() {
                let (b, t) = (first + 4 * l, first + 4 * (l + 1));
                match kind {
                    Kind::Hex => {
                        mesh.hexes
                            .push([b, b + 1, b + 2, b + 3, t, t + 1, t + 2, t + 3]);
                        e_hexes.push(e);
                    }
                    Kind::Wedges => {
                        mesh.wedges.push([b, b + 1, b + 2, t, t + 1, t + 2]);
                        mesh.wedges.push([b, b + 2, b + 3, t, t + 2, t + 3]);
                        e_wedges.extend([e; 2]);
                    }
                    Kind::Tets => {
                        // The six monotone paths 0 to t + 2 (steps x, y, z in each order).
                        for ids in [
                            [b, b + 1, b + 2, t + 2],
                            [b, b + 1, t + 1, t + 2],
                            [b, b + 3, b + 2, t + 2],
                            [b, b + 3, t + 3, t + 2],
                            [b, t, t + 1, t + 2],
                            [b, t, t + 3, t + 2],
                        ] {
                            let mut tet = ids;
                            let o = orient3d(
                                mesh.nodes[tet[0]],
                                mesh.nodes[tet[1]],
                                mesh.nodes[tet[2]],
                                mesh.nodes[tet[3]],
                            );
                            if o == Orientation::Negative {
                                tet.swap(2, 3);
                            }
                            mesh.tets.push(tet);
                            e_tets.push(e);
                        }
                    }
                }
            }
        }
        let e = [e_tets, e_hexes, e_wedges].concat();
        (mesh, e, firsts)
    }

    /// Oracle: closed form. A bar under a prescribed top displacement (mm) with ν = 0 and its bottom held
    /// in z (pins in x and y only remove rigid motion) is in uniform axial stress, each layer straining by
    /// σ / E_l, so u_z at the top of layer `l` is `σ Σ_{m ≤ l} 1 mm / E_m` and every node on a level moves
    /// alike, laterally not at all. Bars are separate because a hex's quad face and a triangle-faced cell
    /// share a node set but not equal load shares, so a hex meeting tets or wedges is not in uniform stress.
    fn check_bars(bars: &[Bar<'_>]) {
        let (mesh, e, firsts) = bars_mesh(bars);
        let delta = 0.1;
        let mut fixed = vec![];
        for (&first, bar) in firsts.iter().zip(bars) {
            let top = first + 4 * bar.len();
            fixed.extend([
                (first, Axis::X, Length::new(0.0)),
                (first, Axis::Y, Length::new(0.0)),
                (first + 1, Axis::Y, Length::new(0.0)),
                (first + 3, Axis::X, Length::new(0.0)),
            ]);
            fixed.extend((first..first + 4).map(|n| (n, Axis::Z, Length::new(0.0))));
            fixed.extend((top..top + 4).map(|n| (n, Axis::Z, Length::new(delta))));
        }
        let material: Vec<ElasticMaterial> = e
            .iter()
            .map(|&e| ElasticMaterial {
                e: Stress::new(e),
                nu: Ratio::new(0.0),
                alpha: Cte::new(0.0),
            })
            .collect();
        let t = Temperature::new(293.15);
        let loads = Loads {
            temperature: &vec![t; mesh.nodes.len()],
            t_ref: t,
            body_force: &vec![[BodyForce::default(); 3]; mesh.nodes.len()],
        };
        let u = solve_elastic_with(&mesh, &material, &loads, &fixed, &ElasticOptions::default())
            .expect("solve");
        for (&first, bar) in firsts.iter().zip(bars) {
            let sigma = delta / bar.iter().map(|(_, e)| 1.0 / e).sum::<f64>();
            let mut level = 0.0;
            for l in 0..=bar.len() {
                if l > 0 {
                    level += sigma / bar[l - 1].1;
                }
                for (n, un) in u.iter().enumerate().skip(first + 4 * l).take(4) {
                    let got = un.map(Length::value);
                    assert!(
                        (got[2] - level).abs() <= crate::tolerances::DISPLACEMENT_REL * delta,
                        "level {l} node {n}: u_z = {} mm, want {level} mm",
                        got[2]
                    );
                    for g in &got[..2] {
                        assert!(
                            g.abs() <= crate::tolerances::DISPLACEMENT_REL * delta,
                            "level {l} node {n}: u = {got:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn one_hex_uniform_strain() {
        check_bars(&[&[(Kind::Hex, 70e9)]]);
    }

    #[test]
    fn one_wedge_uniform_strain() {
        check_bars(&[&[(Kind::Wedges, 70e9)]]);
    }

    #[test]
    fn hex_material_count_mismatch_is_source_length() {
        // oracle: spec ADR-0058, `material` one value per cell (tets, hexes, wedges).
        let (mesh, _, _) = bars_mesh(&[&[(Kind::Hex, E_PA)]]);
        let m = ElasticMaterial {
            e: Stress::new(E_PA),
            nu: Ratio::new(NU),
            alpha: Cte::new(ALPHA),
        };
        let t = Temperature::new(293.15);
        let loads = Loads {
            temperature: &[t; 8],
            t_ref: t,
            body_force: &[[BodyForce::default(); 3]; 8],
        };
        assert_eq!(
            solve_elastic_with(&mesh, &[m; 2], &loads, &[], &ElasticOptions::default()),
            Err(Error::SourceLength { len: 2, nodes: 1 })
        );
    }

    /// Solves `mesh` unloaded and unfixed, one aluminium-like material per cell, for the refusals below.
    fn solve_unloaded(mesh: &VolumeMesh) -> Result<Vec<[Length; 3]>, Error> {
        let m = ElasticMaterial {
            e: Stress::new(E_PA),
            nu: Ratio::new(NU),
            alpha: Cte::new(ALPHA),
        };
        let t = Temperature::new(293.15);
        let n = mesh.nodes.len();
        let loads = Loads {
            temperature: &vec![t; n],
            t_ref: t,
            body_force: &vec![[BodyForce::default(); 3]; n],
        };
        let cells = mesh.tets.len() + mesh.hexes.len() + mesh.wedges.len();
        solve_elastic_with(
            mesh,
            &vec![m; cells],
            &loads,
            &[],
            &ElasticOptions::default(),
        )
    }

    /// Oracle: spec ADR-0058, a hex or wedge corner must be a mesh corner, never a `tet_mids` node.
    #[test]
    fn hex_node_in_tet_mids_is_an_error() {
        let mut mesh = crate::promote_tet10(crate::one_tet());
        // Node 4 is the first tet's first mid-edge node.
        mesh.hexes.push([0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(solve_unloaded(&mesh), Err(Error::MidNodeInCell { node: 4 }));
    }

    /// Oracle: spec ADR-0058, a hex or wedge corner must index a mesh node.
    #[test]
    fn hex_node_out_of_range_is_an_error() {
        let (mut mesh, _, _) = bars_mesh(&[&[(Kind::Hex, E_PA)]]);
        mesh.hexes[0][7] = 99;
        assert_eq!(
            solve_unloaded(&mesh),
            Err(Error::NodeOutOfRange { node: 99, nodes: 8 })
        );
        let (mut mesh, _, _) = bars_mesh(&[&[(Kind::Wedges, E_PA)]]);
        mesh.wedges[0][5] = 99;
        assert_eq!(
            solve_unloaded(&mesh),
            Err(Error::NodeOutOfRange { node: 99, nodes: 8 })
        );
    }

    /// A wedge mirrored in z has a negative Jacobian: `Error::Singular` naming its nodes.
    #[test]
    fn inverted_wedge_is_singular() {
        let (mut mesh, _, _) = bars_mesh(&[&[(Kind::Wedges, E_PA)]]);
        for p in &mut mesh.nodes {
            p.z = Length::new(-p.z.value());
        }
        match solve_unloaded(&mesh) {
            Err(Error::Singular { detail }) => {
                assert!(detail.contains("non-positive Jacobian"), "{detail}");
            }
            other => panic!("{other:?}"),
        }
    }

    /// Oracle: closed form. A free element's stiffness is symmetric and positive semidefinite, and its
    /// null space is exactly the six rigid-body modes: three translations and three rotations
    /// `u_i = ω × x_i`. Nullity at most six is shown by a Cholesky factorisation of `K + s Σ q qᵀ`
    /// (`q` the orthonormalised rigid modes, `s` the largest diagonal), which exists only then.
    fn check_free_element<const N: usize>(
        x: [Xyz; N],
        points: &[[f64; 3]],
        weights: &[f64],
        shape: fn([f64; 3]) -> [f64; N],
        dshape: fn([f64; 3]) -> [[f64; 3]; N],
    ) {
        let nd = 3 * N;
        let (k, _) = element_quadrature(
            &x,
            &d(70e9, 0.33),
            0.0,
            &[0.0; N],
            &[[0.0; 3]; N],
            points,
            weights,
            shape,
            dshape,
        )
        .expect("positive Jacobian");
        let scale = k.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
        for i in 0..nd {
            for j in 0..i {
                assert!(
                    (k[i * nd + j] - k[j * nd + i]).abs()
                        <= crate::tolerances::STIFFNESS_REL * scale,
                    "K[{i}][{j}] != K[{j}][{i}]"
                );
            }
        }
        let mut modes: Vec<Vec<f64>> = Vec::new();
        for axis in 0..3 {
            modes.push(
                (0..nd)
                    .map(|i| f64::from(u8::from(i % 3 == axis)))
                    .collect(),
            );
        }
        for axis in 0..3 {
            let mut u = vec![0.0; nd];
            for (a, xa) in x.iter().enumerate() {
                let (c1, c2) = ((axis + 1) % 3, (axis + 2) % 3);
                // ω = e_axis: ω × x = (0, −x_c2, x_c1) in the cyclic frame (axis, c1, c2).
                u[3 * a + c1] = -xa[c2];
                u[3 * a + c2] = xa[c1];
            }
            modes.push(u);
        }
        let mut q: Vec<Vec<f64>> = Vec::new();
        for m in &modes {
            let mut v = m.clone();
            for qi in &q {
                let dot: f64 = v.iter().zip(qi).map(|(a, b)| a * b).sum();
                v.iter_mut().zip(qi).for_each(|(a, b)| *a -= dot * b);
            }
            let norm = v.iter().map(|a| a * a).sum::<f64>().sqrt();
            v.iter_mut().for_each(|a| *a /= norm);
            q.push(v);
        }
        for qi in &q {
            for i in 0..nd {
                let ku: f64 = (0..nd).map(|j| k[i * nd + j] * qi[j]).sum();
                assert!(
                    ku.abs() <= crate::tolerances::STIFFNESS_REL * scale,
                    "K q [{i}] = {ku}: a rigid mode is not in the null space"
                );
            }
        }
        let s = (0..nd).map(|i| k[i * nd + i]).fold(0.0_f64, f64::max);
        let mut a: Vec<f64> = k.clone();
        for qi in &q {
            for i in 0..nd {
                for j in 0..nd {
                    a[i * nd + j] += s * qi[i] * qi[j];
                }
            }
        }
        // Dense Cholesky: every pivot must be clearly positive.
        for j in 0..nd {
            let pivot = a[j * nd + j] - (0..j).map(|m| a[j * nd + m].powi(2)).sum::<f64>();
            assert!(
                pivot > crate::tolerances::PIVOT_REL * s,
                "pivot {j} = {pivot}: more than six zero-energy modes"
            );
            a[j * nd + j] = pivot.sqrt();
            for i in j + 1..nd {
                let dot: f64 = (0..j).map(|m| a[i * nd + m] * a[j * nd + m]).sum();
                a[i * nd + j] = (a[i * nd + j] - dot) / a[j * nd + j];
            }
        }
    }

    #[test]
    fn hex_element_stiffness_is_symmetric_with_six_rigid_modes() {
        // A distorted hexahedron: the VTK cube with each node moved by a different small offset.
        let cube = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ];
        let kick = [
            [0.05, -0.02, 0.03],
            [-0.04, 0.06, -0.01],
            [0.02, 0.03, 0.05],
            [-0.06, -0.04, 0.02],
            [0.03, 0.05, -0.06],
            [0.01, -0.03, 0.04],
            [-0.05, 0.02, -0.03],
            [0.04, -0.06, 0.05],
        ];
        let x: [Xyz; 8] = std::array::from_fn(|i| std::array::from_fn(|c| cube[i][c] + kick[i][c]));
        check_free_element(
            x,
            &hex8::GAUSS_2X2X2.points,
            &hex8::GAUSS_2X2X2.weights,
            hex8::shape,
            hex8::shape_ref_gradients,
        );
        let tri = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        let xw: [Xyz; 6] = std::array::from_fn(|i| {
            let z = f64::from(u8::from(i >= 3));
            [
                tri[i % 3][0] + kick[i][0],
                tri[i % 3][1] + kick[i][1],
                z + kick[i][2],
            ]
        });
        check_free_element(
            xw,
            &wedge6::RULE.points,
            &wedge6::RULE.weights,
            wedge6::shape,
            wedge6::shape_ref_gradients,
        );
    }

    #[test]
    fn mixed_tet_hex_wedge_bar_in_tension() {
        // A tet layer (70 GPa) under two wedges (10 GPa), and beside it a hex (200 GPa): a different E per
        // kind, the cells in ADR-0058's order (tets, hexes, wedges) whatever the bar order.
        check_bars(&[
            &[(Kind::Tets, 70e9), (Kind::Wedges, 10e9)],
            &[(Kind::Hex, 200e9)],
        ]);
    }

    /// Behaviour: `Hex8::Incompatible` is selectable and differs from `Full`. One slender 1×1×8 mm brick,
    /// clamped at z = 0, under a transverse body force bends; the trilinear element locks in shear and is
    /// stiffer, the incompatible-mode element is softer, so its tip moves strictly further.
    #[test]
    fn hex_formulation_selector() {
        let p = |x: f64, y: f64, z: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let mut mesh = VolumeMesh::default();
        for z in [0.0, 8.0] {
            for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                mesh.nodes.push(p(x, y, z));
            }
        }
        mesh.hexes.push([0, 1, 2, 3, 4, 5, 6, 7]);
        let material = [ElasticMaterial {
            e: Stress::new(70e9),
            nu: Ratio::new(0.3),
            alpha: Cte::new(0.0),
        }];
        let t = Temperature::new(293.15);
        let loads = Loads {
            temperature: &[t; 8],
            t_ref: t,
            body_force: &[[
                BodyForce::new(1.0e6),
                BodyForce::new(0.0),
                BodyForce::new(0.0),
            ]; 8],
        };
        let fixed: Vec<_> = (0..4)
            .flat_map(|n| [Axis::X, Axis::Y, Axis::Z].map(|a| (n, a, Length::new(0.0))))
            .collect();
        let tip = |hex8| {
            let u = solve_elastic_with(&mesh, &material, &loads, &fixed, &ElasticOptions { hex8 })
                .expect("solve");
            u[4..].iter().map(|n| n[0].value()).sum::<f64>() / 4.0
        };
        let (full, inc) = (tip(Hex8::Full), tip(Hex8::Incompatible));
        assert!(full > 0.0, "full tip {full} mm");
        assert!(inc > full, "incompatible {inc} mm not above full {full} mm");
        assert_eq!(tip(Hex8::default()), full);
    }

    /// Behaviour: a one-hex mesh whose K_αα is not positive definite (ν = 0.7) under `Hex8::Incompatible`
    /// is `Singular` naming the incompatible-mode stiffness, not the Jacobian.
    #[test]
    fn incompatible_non_pd_names_its_cause() {
        let p = |x: f64, y: f64, z: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let mut mesh = VolumeMesh::default();
        for z in [0.0, 1.0] {
            for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                mesh.nodes.push(p(x, y, z));
            }
        }
        mesh.hexes.push([0, 1, 2, 3, 4, 5, 6, 7]);
        let material = [ElasticMaterial {
            e: Stress::new(70e9),
            nu: Ratio::new(0.7),
            alpha: Cte::new(0.0),
        }];
        let t = Temperature::new(293.15);
        let loads = Loads {
            temperature: &[t; 8],
            t_ref: t,
            body_force: &[[BodyForce::new(0.0); 3]; 8],
        };
        let fixed: Vec<_> = (0..4)
            .flat_map(|n| [Axis::X, Axis::Y, Axis::Z].map(|a| (n, a, Length::new(0.0))))
            .collect();
        let hex8 = Hex8::Incompatible;
        match solve_elastic_with(&mesh, &material, &loads, &fixed, &ElasticOptions { hex8 }) {
            Err(Error::Singular { detail }) => {
                assert!(
                    detail.contains("incompatible-mode stiffness not positive definite"),
                    "{detail}"
                );
                assert!(!detail.contains("Jacobian"), "{detail}");
            }
            other => panic!("expected Singular, got {other:?}"),
        }
    }
}
