//! Linear isotropic elasticity on Tet4 with thermal-strain and body-force loads: element stiffness,
//! vector assembly, per-component Dirichlet by elimination and a sparse Cholesky solve.
//!
//! Voigt order `[xx, yy, zz, xy, yz, zx]`, engineering shear strains. SI inside: m, Pa, N.

use std::collections::BTreeMap;

use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Side};
use rumi_core::{BodyForce, Cte, Force, Length, Ratio, Stress, Temperature};
use rumi_mesh::{Axis, VolumeMesh};

use crate::Error;
use crate::interface::{Bond, bond_systems};
use crate::tet4::{self, Xyz};
use crate::tet10;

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
    let sigma_th = dm.map(|row| eps_th * (row[0] + row[1] + row[2]));
    element_loaded(x, dm, sigma_th, body)
}

/// [`element`] for a thermal stress given whole: stiffness `K = V Bᵀ D B` and load
/// `f = V Bᵀ σ_th + ∫ N b dV` for the uniform `sigma_th = D ε_th` (Pa, Voigt). The isotropic material
/// forms it as `ε_th (D₁₁ + D₁₂ + D₁₃)` per row ([`element`]), the general one as `D ε_th` (ADR-0065).
pub(crate) fn element_loaded(
    x: [Xyz; 4],
    dm: &[[f64; 6]; 6],
    sigma_th: [f64; 6],
    body: [[f64; 3]; 4],
) -> ([[f64; 12]; 12], [f64; 12]) {
    let (v, g) = tet4::volume_and_gradients(x);
    let bs = g.map(b);
    let mut k = [[0.0; 12]; 12];
    let mut f = [0.0; 12];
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
    let sigma_th = |n: &[f64; 10]| {
        let eps_th = alpha * n.iter().zip(dt).map(|(n, t)| n * t).sum::<f64>();
        dm.map(|row| eps_th * (row[0] + row[1] + row[2]))
    };
    element10_loaded(x, dm, sigma_th, body)
}

/// [`element10`] for a thermal stress given as a function: `sigma_th(N)` is `D ε_th` (Pa, Voigt) at the
/// quadrature point whose ten shape-function values are `N`. The isotropic material interpolates the
/// nodal temperature rise with them ([`element10`]); the general one forms `D ε_th` with its expansion
/// tensor or curve (ADR-0065).
pub(crate) fn element10_loaded(
    x: &[Xyz; 10],
    dm: &[[f64; 6]; 6],
    sigma_th: impl Fn(&[f64; 10]) -> [f64; 6],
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
        let sigma_th = sigma_th(&n);
        let b_at = [0, 1, 2].map(|c| l.iter().zip(body).map(|(lk, bk)| lk * bk[c]).sum::<f64>());
        for (a, ga) in g.into_iter().enumerate() {
            for (c, fc) in bt(&b(ga), sigma_th).into_iter().enumerate() {
                f[3 * a + c] += w * det * (fc + n[a] * b_at[c]);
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
/// One struct, not separate arguments, because [`element_stress`] takes the same `Loads` as the solve: the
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

/// Solves static linear elasticity `K u = f` on `mesh` with `material[t]` in tet `t` (indexed like
/// `mesh.tets`, constant in each tet). The load is the thermal strain `alpha (T - t_ref)` of
/// `loads.temperature` plus `loads.body_force` ([`Loads`]). `fixed` prescribes displacement components
/// `(node, axis, u)`; a later entry for the same component wins. Returns u per node, in mm.
///
/// The body-force load is consistent, `f_i = ∫ N_i b dV`: for a tet of volume V, component c,
/// `f_ac = V/20 · (b_ac + Σ_d b_dc)`.
///
/// The fixed components must remove every rigid-body motion of every connected part, and every free
/// node must belong to a tet; otherwise this returns [`Error::Singular`]. A `temperature` or `body_force`
/// that is not one value per node, or a `material` that is not one per tet (then `nodes` is the tet
/// count), returns [`Error::SourceLength`].
///
/// A mesh with `tet_mids` is solved as Tet10 (`tet10`): isoparametric, ∫BᵀDB by a degree-2 rule, the
/// thermal and body loads by a degree-3 rule, ΔT interpolated from all ten nodes and the body force linearly
/// from the four corners. A
/// non-positive Jacobian at a quadrature point is [`Error::Singular`] naming the tet.
pub fn solve_elastic(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    loads: &Loads<'_>,
    fixed: &[(usize, Axis, Length)],
) -> Result<Vec<[Length; 3]>, Error> {
    solve_elastic_with(mesh, material, loads, &ExtraLoads::default(), fixed)
}

/// Loads beside [`Loads`], for [`solve_elastic_with`] and [`reactions_with`]: forces given at nodes and
/// a body force given per tet. Each list is empty (none) or complete; the default is no extra load.
///
/// A struct of its own, not fields of [`Loads`], because `Loads` is built by struct literal wherever a
/// solve is called and [`element_stress`] reads none of these.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ExtraLoads<'a> {
    /// A force `[x, y, z]` applied to the body at every node, in N, indexed like `mesh.nodes` (e.g.
    /// [`crate::pressure_load`]'s consistent pressure forces), or empty.
    pub nodal_force: &'a [[Force; 3]],
    /// A body force `[x, y, z]` uniform in each tet, in N/m³, indexed like `mesh.tets` (e.g. a region's
    /// density times gravity), or empty. It adds to `Loads::body_force`.
    pub tet_body_force: &'a [[BodyForce; 3]],
}

impl ExtraLoads<'_> {
    /// Checks each list is empty or has one entry per node (`nodal_force`) or per tet (`tet_body_force`,
    /// then `nodes` is the tet count): [`Error::SourceLength`] otherwise.
    pub(crate) fn check(&self, mesh: &VolumeMesh) -> Result<(), Error> {
        for (len, want) in [
            (self.nodal_force.len(), mesh.nodes.len()),
            (self.tet_body_force.len(), mesh.tets.len()),
        ] {
            if len != 0 && len != want {
                return Err(Error::SourceLength { len, nodes: want });
            }
        }
        Ok(())
    }

    /// Tet `e`'s uniform body force, in N/m³: zero when none is given.
    pub(crate) fn body(&self, e: usize) -> [f64; 3] {
        self.tet_body_force
            .get(e)
            .map_or([0.0; 3], |b| b.map(|c| c.value()))
    }
}

/// [`solve_elastic`] with the loads of `extra` added ([`ExtraLoads`]); `solve_elastic` is this with none.
///
/// `extra.nodal_force` enters f as given. `extra.tet_body_force` is uniform in its tet and adds to the
/// nodal `loads.body_force` there: the consistent load `∫ N_a b dV`, `V/4 · b` to each corner of a Tet4
/// and, on a Tet10, by the degree-3 rule of the body force (a straight-sided Tet10 gets `−V/20 · b` at
/// each corner and `V/5 · b` at each mid-edge node). A list that is neither empty nor complete returns
/// [`Error::SourceLength`]; the other errors are [`solve_elastic`]'s.
pub fn solve_elastic_with(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    loads: &Loads<'_>,
    extra: &ExtraLoads<'_>,
    fixed: &[(usize, Axis, Length)],
) -> Result<Vec<[Length; 3]>, Error> {
    if material.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: material.len(),
            nodes: mesh.tets.len(),
        });
    }
    solve_system(mesh, loads, extra, fixed, |xyz, e| {
        element_system(mesh, xyz, e, &material[e], loads, extra.body(e))
    })
}

/// [`solve_elastic_with`] with bonds (roadmap row `interface-layers`, ADR-0067): across each [`Bond`]'s
/// pairs of a split interface the layer adds the energy `½ ∫ [k_n (δ_n − α t ΔT)² + k_s |δ_t|²] dA`, with
/// `δ = u_b − u_a`, n the unit normal from a to b (from a's owning tet) and ΔT the mean of the two sides'
/// temperatures (`loads.temperature`, interpolated) against `loads.t_ref`. Each pair adds the stiffness
/// `∫ (g gᵀ) ⊗ (k_n n nᵀ + k_s (I − n nᵀ)) dA` and the load `∫ g k_n α t ΔT n dA`, `g = (−N_a, +N_b)`, on
/// the Tri3 of a Tet4 mesh or the (possibly curved) Tri6 of a Tet10 mesh, by the 6-point degree-4 rule of
/// [`crate::pressure_load`] (exact on a straight face).
///
/// With no bonds this is [`solve_elastic_with`], to the bit. A pair whose side-a triangle is not a face of
/// exactly one tet is [`Error::NotBoundaryFace`]; a pair node outside the mesh, [`Error::NodeOutOfRange`];
/// pairs whose lists are not parallel, [`Error::SourceLength`]; the other errors are
/// [`solve_elastic_with`]'s. A part held only through a bond with `k_s` = 0 can slide: [`Error::Singular`].
pub fn solve_elastic_bonded(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    loads: &Loads<'_>,
    extra: &ExtraLoads<'_>,
    bonds: &[Bond<'_>],
    fixed: &[(usize, Axis, Length)],
) -> Result<Vec<[Length; 3]>, Error> {
    if material.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: material.len(),
            nodes: mesh.tets.len(),
        });
    }
    solve_system_layered(
        mesh,
        loads,
        extra,
        fixed,
        |xyz| bond_systems(mesh, xyz, bonds, loads.temperature, loads.t_ref),
        |xyz, e| element_system(mesh, xyz, e, &material[e], loads, extra.body(e)),
    )
}

/// [`reactions_with`] for a `u` that [`solve_elastic_bonded`] solved with `bonds`: `K u − f` with the
/// bonds' stiffness and expansion load in K and f, so the supports' forces balance the loads with the
/// layers carrying their part; with no bonds it is [`reactions_with`], to the bit. Errors as
/// [`solve_elastic_bonded`] and [`reactions_with`].
pub fn reactions_bonded(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    loads: &Loads<'_>,
    extra: &ExtraLoads<'_>,
    bonds: &[Bond<'_>],
    u: &[[Length; 3]],
) -> Result<Vec<[Force; 3]>, Error> {
    residual_layered(
        mesh,
        material.len(),
        loads,
        extra,
        u,
        |xyz| bond_systems(mesh, xyz, bonds, loads.temperature, loads.t_ref),
        |xyz, e| element_system(mesh, xyz, e, &material[e], loads, extra.body(e)),
    )
}

/// Assembles and solves `K u = f` from each tet's [`ElementSystem`], which `system(xyz, e)` gives for tet
/// `e` with `xyz` the node coordinates in m ([`nodes_m`]): the part of [`solve_elastic_with`] that does
/// not know the material, shared with the general material's solve (ADR-0065). The caller has checked
/// that there is one material per tet; the other input checks are here.
pub(crate) fn solve_system(
    mesh: &VolumeMesh,
    loads: &Loads<'_>,
    extra: &ExtraLoads<'_>,
    fixed: &[(usize, Axis, Length)],
    system: impl Fn(&[Xyz], usize) -> Result<ElementSystem, Error>,
) -> Result<Vec<[Length; 3]>, Error> {
    solve_system_layered(mesh, loads, extra, fixed, |_| Ok(Vec::new()), system)
}

/// [`solve_system`] with the element systems `layers(xyz)` gives (an interface layer's, ADR-0067) assembled
/// after the tets'; with none it is [`solve_system`], to the bit.
pub(crate) fn solve_system_layered(
    mesh: &VolumeMesh,
    loads: &Loads<'_>,
    extra: &ExtraLoads<'_>,
    fixed: &[(usize, Axis, Length)],
    layers: impl Fn(&[Xyz]) -> Result<Vec<ElementSystem>, Error>,
    system: impl Fn(&[Xyz], usize) -> Result<ElementSystem, Error>,
) -> Result<Vec<[Length; 3]>, Error> {
    let &Loads {
        temperature,
        body_force,
        ..
    } = loads;
    let n = mesh.nodes.len();
    for len in [temperature.len(), body_force.len()] {
        if len != n {
            return Err(Error::SourceLength { len, nodes: n });
        }
    }
    extra.check(mesh)?;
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
    let xyz = nodes_m(mesh);
    let mut triplets = Vec::new();
    let mut rhs = Mat::<f64>::zeros(n_free, 1);
    for (dof, f) in extra.nodal_force.iter().flatten().enumerate() {
        if let Some(i) = eq[dof] {
            rhs[(i, 0)] += f.value();
        }
    }
    let mut scatter = |(nodes, ke, fe): ElementSystem| {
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
    };
    for e in 0..mesh.tets.len() {
        scatter(system(&xyz, e)?);
    }
    for layer in layers(&xyz)? {
        scatter(layer);
    }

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

/// One tet's nodes, stiffness and load ([`element_system`]).
pub(crate) type ElementSystem = (Vec<usize>, Vec<f64>, Vec<f64>);

/// Tet `e`'s nodes (its corners, then its mid-edge nodes on a Tet10 mesh), its stiffness (N/m, row-major,
/// square of side three times the node count, local dof `3 a + c`) and its load (N), for the material `m`
/// and `loads`: what [`solve_elastic`] assembles and [`reactions`] multiplies back. `xyz` is
/// [`nodes_m`]. `tet_body` is the tet's own uniform body force (N/m³, [`ExtraLoads::tet_body_force`]),
/// added to each corner's nodal body force: a field linear from the corners plus a constant is the
/// corner values each raised by it. A Tet10 with a non-positive Jacobian at a quadrature point is
/// [`Error::Singular`].
pub(crate) fn element_system(
    mesh: &VolumeMesh,
    xyz: &[Xyz],
    e: usize,
    m: &ElasticMaterial,
    loads: &Loads<'_>,
    tet_body: [f64; 3],
) -> Result<ElementSystem, Error> {
    let &Loads {
        temperature,
        t_ref,
        body_force,
    } = loads;
    let t = &mesh.tets[e];
    let dm = d(m.e.value(), m.nu.value());
    let corner_body =
        |i: usize| -> [f64; 3] { std::array::from_fn(|c| body_force[i][c].value() + tet_body[c]) };
    if mesh.tet_mids.is_empty() {
        let dt = mean_dt(t, temperature, t_ref);
        let body = t.map(corner_body);
        let (ke, fe) = element(t.map(|i| xyz[i]), &dm, m.alpha.value() * dt, body);
        return Ok((
            t.to_vec(),
            ke.iter().flatten().copied().collect(),
            fe.to_vec(),
        ));
    }
    let nodes: Vec<usize> = t.iter().chain(&mesh.tet_mids[e]).copied().collect();
    let at = |i: usize| nodes[i];
    let (ke, fe) = element10(
        &std::array::from_fn(|i| xyz[at(i)]),
        &dm,
        m.alpha.value(),
        &std::array::from_fn(|i| temperature[at(i)].value() - t_ref.value()),
        &std::array::from_fn(|i| corner_body(at(i))), // corners only: the mid-edge values do not enter
    )
    .ok_or_else(|| Error::Singular {
        detail: format!("tet {e} has a non-positive Jacobian at a quadrature point"),
    })?;
    Ok((nodes, ke, fe))
}

/// The force the supports apply to the body at every node, `K u − f`, in N, `[x, y, z]` per node indexed
/// like `mesh.nodes`, for the displacement `u` (mm, as [`solve_elastic`] returns it) under the same
/// `material` and `loads`: K and f are the ones that solve assembled. At a prescribed component it is the
/// reaction (positive along the axis when the support pushes the body that way); at a free component it
/// is the solve's residual, zero to round-off. Summed over a face's nodes it is the force that face's
/// support carries; over all nodes it balances the body force.
///
/// Refuses as [`element_stress`] does, and a `loads.body_force` that is not one value per node the same
/// way.
pub fn reactions(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    loads: &Loads<'_>,
    u: &[[Length; 3]],
) -> Result<Vec<[Force; 3]>, Error> {
    reactions_with(mesh, material, loads, &ExtraLoads::default(), u)
}

/// [`reactions`] for a `u` that [`solve_elastic_with`] solved with `extra`: `K u − f` with the extra
/// loads in f, so the supports' forces balance the body forces and the nodal forces together; `reactions`
/// is this with none. An `extra` list that is neither empty nor complete is [`Error::SourceLength`].
pub fn reactions_with(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    loads: &Loads<'_>,
    extra: &ExtraLoads<'_>,
    u: &[[Length; 3]],
) -> Result<Vec<[Force; 3]>, Error> {
    residual(mesh, material.len(), loads, extra, u, |xyz, e| {
        element_system(mesh, xyz, e, &material[e], loads, extra.body(e))
    })
}

/// `K u − f` from each tet's [`ElementSystem`] (`system(xyz, e)`, as [`solve_system`] takes it): the part
/// of [`reactions_with`] that does not know the material, shared with the general material's
/// (ADR-0065). `materials` is how many materials the caller was given; one per tet is checked here, in
/// the order [`reactions_with`] always checked its inputs.
pub(crate) fn residual(
    mesh: &VolumeMesh,
    materials: usize,
    loads: &Loads<'_>,
    extra: &ExtraLoads<'_>,
    u: &[[Length; 3]],
    system: impl Fn(&[Xyz], usize) -> Result<ElementSystem, Error>,
) -> Result<Vec<[Force; 3]>, Error> {
    residual_layered(mesh, materials, loads, extra, u, |_| Ok(Vec::new()), system)
}

/// [`residual`] with the element systems `layers(xyz)` gives (ADR-0067) multiplied back after the tets';
/// with none it is [`residual`], to the bit.
pub(crate) fn residual_layered(
    mesh: &VolumeMesh,
    materials: usize,
    loads: &Loads<'_>,
    extra: &ExtraLoads<'_>,
    u: &[[Length; 3]],
    layers: impl Fn(&[Xyz]) -> Result<Vec<ElementSystem>, Error>,
    system: impl Fn(&[Xyz], usize) -> Result<ElementSystem, Error>,
) -> Result<Vec<[Force; 3]>, Error> {
    extra.check(mesh)?;
    if materials != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: materials,
            nodes: mesh.tets.len(),
        });
    }
    let n = mesh.nodes.len();
    for len in [loads.temperature.len(), loads.body_force.len(), u.len()] {
        if len != n {
            return Err(Error::SourceLength { len, nodes: n });
        }
    }
    if !mesh.tet_mids.is_empty() && mesh.tet_mids.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: mesh.tet_mids.len(),
            nodes: mesh.tets.len(),
        });
    }
    if let Some(&node) = mesh.tet_mids.iter().flatten().find(|&&i| i >= n) {
        return Err(Error::NodeOutOfRange { node, nodes: n });
    }
    let xyz = nodes_m(mesh);
    let mut r = vec![[0.0; 3]; n];
    for (rn, f) in r.iter_mut().zip(extra.nodal_force) {
        *rn = f.map(|c| -c.value());
    }
    let mut multiply = |(nodes, ke, fe): ElementSystem| {
        let nd = 3 * nodes.len();
        let ue: Vec<f64> = (0..nd).map(|q| u[nodes[q / 3]][q % 3].m()).collect();
        for p in 0..nd {
            let ku: f64 = (0..nd).map(|q| ke[p * nd + q] * ue[q]).sum();
            r[nodes[p / 3]][p % 3] += ku - fe[p];
        }
    };
    for e in 0..mesh.tets.len() {
        multiply(system(&xyz, e)?);
    }
    for layer in layers(&xyz)? {
        multiply(layer);
    }
    Ok(r.into_iter().map(|f| f.map(Force::new)).collect())
}

/// Groups the displacement vector `u` (m, three DOFs per node in DOF order) into one `[x, y, z]` per node.
fn per_node(u: Vec<f64>) -> Vec<[Length; 3]> {
    u.as_chunks::<3>()
        .0
        .iter()
        .map(|c| c.map(Length::from_m))
        .collect()
}

/// Per-tet stress `σ = D (B u − α ΔT [1, 1, 1, 0, 0, 0])` in Pa, Voigt `[xx, yy, zz, xy, yz, zx]`, for the
/// displacement `u` (mm, per node, as [`solve_elastic`] returns it) on `mesh` with `material[t]` in tet `t`.
/// ΔT is the tet's mean of `loads.temperature − loads.t_ref`, the thermal strain [`solve_elastic`] loads
/// with; B and D are the ones its stiffness uses, so a solved `u` gives the stress of that solve. Tet4
/// stress is constant in each tet. On a Tet10 mesh (`mesh.tet_mids` non-empty) it is the stress at the tet's
/// centroid (ADR-0024), with B through the isoparametric Jacobian and ΔT interpolated from all ten nodes.
/// `loads.body_force` does not enter.
///
/// A `material` that is not one per tet (then `nodes` is the tet count), or a `temperature` or `u` that is
/// not one value per node, returns [`Error::SourceLength`]; a Tet10 with a non-positive centroid Jacobian
/// is [`Error::Singular`] naming the tet.
pub fn element_stress(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    loads: &Loads<'_>,
    u: &[[Length; 3]],
) -> Result<Vec<[Stress; 6]>, Error> {
    let quadratic = stress_inputs(mesh, material.len(), loads, u)?;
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

/// The input checks [`element_stress`] and [`stress_at_nodes`] share (and the general material's,
/// ADR-0065), for `materials` materials given; `Ok(true)` on a Tet10 mesh.
pub(crate) fn stress_inputs(
    mesh: &VolumeMesh,
    materials: usize,
    loads: &Loads<'_>,
    u: &[[Length; 3]],
) -> Result<bool, Error> {
    if materials != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: materials,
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
    Ok(quadratic)
}

/// Per-region stress at the nodes, in [`crate::nodal_stress`]'s shape: for each region of `mesh.regions`,
/// `(node, σ)` for every node of that region's tets, ascending by node, σ the volume-weighted mean, over
/// the node's tets in that region only, of each tet's own stress **at that node**. A node shared by two
/// regions gets one value in each, never a blend.
///
/// On a Tet10 mesh a tet's stress at its node is `D (B u − α ΔT [1, 1, 1, 0, 0, 0])` with B through the
/// isoparametric Jacobian at the node and ΔT the node's own `loads.temperature − loads.t_ref`. A Tet10's
/// strain is linear in the tet, so this follows a stress that varies across an element (bending through
/// a plate's thickness) to the surface, where the mean of centroid stresses ([`crate::nodal_stress`] of
/// [`element_stress`]) stops a fraction of an element short. On a Tet4 mesh a tet's stress is constant
/// and this is [`crate::nodal_stress`] of [`element_stress`].
///
/// Errors as [`element_stress`], and `mesh.regions` not one per tet is [`Error::SourceLength`]; a Tet10
/// with a non-positive Jacobian at a node is [`Error::Singular`] naming the tet and the node. The weight
/// is a tet's absolute corner volume; a node whose tet volumes sum to zero gets non-finite values, which
/// the caller checks.
pub fn stress_at_nodes(
    mesh: &VolumeMesh,
    material: &[ElasticMaterial],
    loads: &Loads<'_>,
    u: &[[Length; 3]],
) -> Result<crate::NodalStress, Error> {
    if !stress_inputs(mesh, material.len(), loads, u)? {
        return crate::nodal_stress(mesh, &element_stress(mesh, material, loads, u)?);
    }
    if mesh.regions.len() != mesh.tets.len() {
        return Err(Error::SourceLength {
            len: mesh.regions.len(),
            nodes: mesh.tets.len(),
        });
    }
    let xyz = nodes_m(mesh);
    // region -> node -> (Σ V σ, Σ V)
    let mut sums: BTreeMap<&str, BTreeMap<usize, ([f64; 6], f64)>> = BTreeMap::new();
    for (e, ((t, m), region)) in mesh
        .tets
        .iter()
        .zip(material)
        .zip(&mesh.regions)
        .enumerate()
    {
        let nodes: [usize; 10] = std::array::from_fn(|i| match i {
            0..=3 => t[i],
            _ => mesh.tet_mids[e][i - 4],
        });
        let x: [Xyz; 10] = nodes.map(|i| xyz[i]);
        let volume = tet4::volume_and_gradients(t.map(|i| xyz[i])).0.abs();
        let stiffness = d(m.e.value(), m.nu.value());
        let at = sums.entry(region.as_str()).or_default();
        for (local, &node) in nodes.iter().enumerate() {
            let (_, g) =
                tet10::jacobian_gradients(&x, tet10::node_point(local)).ok_or_else(|| {
                    Error::Singular {
                        detail: format!("tet {e} has a non-positive Jacobian at its node {node}"),
                    }
                })?;
            let eps_th = m.alpha.value() * (loads.temperature[node].value() - loads.t_ref.value());
            let mut strain = [-eps_th, -eps_th, -eps_th, 0.0, 0.0, 0.0];
            for (ga, &i) in g.into_iter().zip(&nodes) {
                let ba = b(ga);
                for (s, row) in strain.iter_mut().zip(&ba) {
                    *s += (0..3).map(|c| row[c] * u[i][c].m()).sum::<f64>();
                }
            }
            let (acc, weight) = at.entry(node).or_insert(([0.0; 6], 0.0));
            for (a, row) in acc.iter_mut().zip(&stiffness) {
                *a += volume * (0..6).map(|k| row[k] * strain[k]).sum::<f64>();
            }
            *weight += volume;
        }
    }
    Ok(sums
        .into_iter()
        .map(|(region, nodes)| {
            let mean = nodes
                .into_iter()
                .map(|(node, (acc, weight))| (node, acc.map(|a| Stress::new(a / weight))))
                .collect();
            (region.to_string(), mean)
        })
        .collect())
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
pub(crate) mod tests {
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
    pub(crate) fn kuhn_box(cells: [usize; 3], h: f64) -> VolumeMesh {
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
    fn reactions_hold_the_body_against_its_weight() {
        // oracle: closed-form statics: the supports' forces sum to minus the applied load, -b V, and a
        // free node carries none. The mesh, load and supports of
        // `uniform_body_force_total_reaction_is_minus_b_v`, through the public function.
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
        let material = aluminium(&mesh);
        let u = solve_elastic(&mesh, &material, &loads, &fixed).expect("solve");
        let r = reactions(&mesh, &material, &loads, &u).expect("reactions");
        assert_eq!(r.len(), mesh.nodes.len());
        let volume = Length::new(SIDE_MM).m().powi(3);
        let scale = b.iter().fold(0.0_f64, |m, x| m.max(x.abs())) * volume;
        for c in 0..3 {
            let total: f64 = r.iter().map(|f| f[c].value()).sum();
            assert!(
                (total + b[c] * volume).abs() <= crate::tolerances::STRESS_REL * scale,
                "component {c}: total reaction {total} N, want {} N",
                -b[c] * volume
            );
            assert!(
                r[centre][c].value().abs() <= crate::tolerances::STRESS_REL * scale,
                "the free node's residual {} N",
                r[centre][c].value()
            );
        }
    }

    #[test]
    fn heated_bar_between_rollers_pushes_on_its_ends() {
        // oracle: closed-form uniaxially constrained thermal expansion (Timoshenko and Goodier, thermal
        // stress): σ_zz = -E α ΔT with the lateral faces free, so the support at z = 0 pushes the bar
        // with +E α ΔT A along z, the one at z = L with the opposite, and the lateral rollers carry
        // nothing. A linear field: Tet4 holds it to round-off.
        let (cells, h) = ([2, 2, 4], 5.0);
        let mesh = kuhn_box(cells, h);
        let length = cells[2] as f64 * h;
        let mut fixed = rollers(&mesh);
        for (n, p) in mesh.nodes.iter().enumerate() {
            if on_plane(p, Axis::Z, length) {
                fixed.push((n, Axis::Z, Length::new(0.0)));
            }
        }
        let dt = 50.0;
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &vec![Temperature::new(t_ref.value() + dt); mesh.nodes.len()],
            t_ref,
            body_force: &vec![[BodyForce::default(); 3]; mesh.nodes.len()],
        };
        let material = aluminium(&mesh);
        let u = solve_elastic(&mesh, &material, &loads, &fixed).expect("solve");
        let r = reactions(&mesh, &material, &loads, &u).expect("reactions");
        let area = Length::new(cells[0] as f64 * h).m() * Length::new(cells[1] as f64 * h).m();
        let push = E_PA * ALPHA * dt * area;
        let on = |axis, at: f64, c: usize| -> f64 {
            let at_plane = |n: &usize| on_plane(&mesh.nodes[*n], axis, at);
            (0..mesh.nodes.len())
                .filter(at_plane)
                .map(|n| r[n][c].value())
                .sum()
        };
        for (what, got, want) in [
            ("z = 0, along z", on(Axis::Z, 0.0, 2), push),
            ("z = L, along z", on(Axis::Z, length, 2), -push),
            ("x = 0, along x", on(Axis::X, 0.0, 0), 0.0),
            ("y = 0, along y", on(Axis::Y, 0.0, 1), 0.0),
        ] {
            assert!(
                (got - want).abs() <= crate::tolerances::STRESS_REL * push,
                "{what}: {got} N, want {want} N"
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
    fn tet10_stress_at_nodes_follows_pure_bending_to_the_surface() {
        // oracle: closed-form pure bending of a prismatic bar (Timoshenko and Goodier, Theory of
        // Elasticity, art. 102): with curvature κ about z, u = (−κ x y, κ (x² + ν (y² − z²)) / 2, ν κ y z)
        // gives σ_xx = −E κ y and every other component zero. The displacement is quadratic, so Tet10
        // holds it exactly and the stress at each node is the closed form to round-off; the mean of
        // centroid stresses is not (a centroid is inside its tet, where |y| is smaller than at the face).
        let mut mesh = crate::promote_tet10(kuhn_box([2, 2, 2], 10.0));
        mesh.regions = vec!["bar".to_string(); mesh.tets.len()];
        let kappa = 1e-6; // 1/mm
        let u: Vec<[Length; 3]> = mesh
            .nodes
            .iter()
            .map(|p| {
                let [x, y, z] = mm(p);
                [
                    Length::new(-kappa * x * y),
                    Length::new(kappa * (x * x + NU * (y * y - z * z)) / 2.0),
                    Length::new(NU * kappa * y * z),
                ]
            })
            .collect();
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &vec![t_ref; mesh.nodes.len()],
            t_ref,
            body_force: &vec![[BodyForce::default(); 3]; mesh.nodes.len()],
        };
        let material = aluminium(&mesh);
        let got = stress_at_nodes(&mesh, &material, &loads, &u).expect("stress at nodes");
        let nodes = &got["bar"];
        assert_eq!(nodes.len(), mesh.nodes.len(), "every node of the region");
        // The largest |σ_xx|: E κ y at y = 20 mm, κ in 1/m.
        let reference = E_PA * (kappa * 1e3) * 20e-3;
        for (node, sigma) in nodes {
            let y = mm(&mesh.nodes[*node])[1];
            let want = [-E_PA * (kappa * 1e3) * (y * 1e-3), 0.0, 0.0, 0.0, 0.0, 0.0];
            for (c, (s, w)) in sigma.iter().zip(want).enumerate() {
                assert!(
                    (s.value() - w).abs() <= crate::tolerances::STRESS_REL * reference,
                    "node {node} (y = {y} mm) component {c}: {} Pa, want {w} Pa",
                    s.value()
                );
            }
        }
        // The mean of centroid stresses reads low at the face y = 20 mm: that is what this function is for.
        let centroid = crate::nodal_stress(
            &mesh,
            &element_stress(&mesh, &material, &loads, &u).expect("element stress"),
        )
        .expect("nodal stress");
        let top = centroid["bar"]
            .iter()
            .filter(|(node, _)| mm(&mesh.nodes[*node])[1] == 20.0)
            .map(|(_, s)| s[0].value().abs())
            .fold(0.0, f64::max);
        println!(
            "largest centroid-mean |σ_xx| on y = 20 mm: {:.4} of E κ y",
            top / reference
        );
        assert!(top < reference, "the centroid mean stops short of the face");
    }

    #[test]
    fn tet4_stress_at_nodes_is_the_mean_of_the_element_stresses() {
        // oracle: property on a Tet4 mesh a tet's stress is constant, so the stress at its nodes is its
        // one stress and `stress_at_nodes` is `nodal_stress` of `element_stress`, exactly.
        let mut mesh = cube();
        mesh.regions = vec!["bar".to_string(); mesh.tets.len()];
        // Any displacement serves: a quadratic one, so the tets' stresses differ.
        let u: Vec<[Length; 3]> = mesh
            .nodes
            .iter()
            .map(|p| {
                let [x, y, z] = mm(p);
                [
                    Length::new(1e-6 * x * y),
                    Length::new(2e-6 * z * z),
                    Length::new(-1e-6 * x * z),
                ]
            })
            .collect();
        let t_ref = Temperature::new(293.15);
        let loads = Loads {
            temperature: &vec![Temperature::new(t_ref.value() + 30.0); mesh.nodes.len()],
            t_ref,
            body_force: &vec![[BodyForce::default(); 3]; mesh.nodes.len()],
        };
        let material = aluminium(&mesh);
        let got = stress_at_nodes(&mesh, &material, &loads, &u).expect("stress at nodes");
        let want = crate::nodal_stress(
            &mesh,
            &element_stress(&mesh, &material, &loads, &u).expect("element stress"),
        )
        .expect("nodal stress");
        assert_eq!(got, want);
    }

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
}
