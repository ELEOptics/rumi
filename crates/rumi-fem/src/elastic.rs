//! Linear isotropic elasticity on Tet4 with a thermal-strain load: element stiffness, vector assembly,
//! per-component Dirichlet by elimination and a sparse Cholesky solve.
//!
//! Voigt order `[xx, yy, zz, xy, yz, zx]`, engineering shear strains. SI inside: m, Pa, N.

use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Side};
use rumi_core::{Cte, Length, Ratio, Stress, Temperature};
use rumi_mesh::{Axis, VolumeMesh};

use crate::Error;
use crate::tet4::{self, Xyz};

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

/// Element stiffness `K = V Bᵀ D B` (N/m) and thermal load `f = V Bᵀ D ε_th` (N), local dof `3 a + c`
/// for node `a`, component `c`, for a uniform thermal strain `eps_th` (a linear ΔT integrates exactly to
/// its nodal mean).
fn element(x: [Xyz; 4], dm: &[[f64; 6]; 6], eps_th: f64) -> ([[f64; 12]; 12], [f64; 12]) {
    let (v, g) = tet4::volume_and_gradients(x);
    let bs = g.map(b);
    let mut k = [[0.0; 12]; 12];
    let mut f = [0.0; 12];
    let sigma_th = dm.map(|row| eps_th * (row[0] + row[1] + row[2]));
    for (a, ba) in bs.iter().enumerate() {
        for (c, fc) in bt(ba, sigma_th).into_iter().enumerate() {
            f[3 * a + c] = v * fc;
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

fn component(axis: Axis) -> usize {
    match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    }
}

/// Solves static linear elasticity `K u = f_th` on `mesh` for Young's modulus `e`, Poisson's ratio `nu`
/// and CTE `alpha`. The load is the thermal strain `alpha (T - t_ref)` from the nodal `temperature`
/// (indexed like `mesh.nodes`); there are no other loads. `fixed` prescribes displacement components
/// `(node, axis, u)`; a later entry for the same component wins. Returns u per node, in mm.
///
/// The fixed components must remove every rigid-body motion of every connected part, and every free
/// node must belong to a tet; otherwise this returns [`Error::Singular`].
///
/// # Panics
/// When `temperature` is shorter than `mesh.nodes`.
pub fn solve_elastic(
    mesh: &VolumeMesh,
    e: Stress,
    nu: Ratio,
    alpha: Cte,
    temperature: &[Temperature],
    t_ref: Temperature,
    fixed: &[(usize, Axis, Length)],
) -> Result<Vec<[Length; 3]>, Error> {
    let n = mesh.nodes.len();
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

    let xyz: Vec<Xyz> = mesh
        .nodes
        .iter()
        .map(|p| [p.x.m(), p.y.m(), p.z.m()])
        .collect();
    let dm = d(e.value(), nu.value());

    let mut triplets = Vec::new();
    let mut rhs = Mat::<f64>::zeros(n_free, 1);
    for t in &mesh.tets {
        let dt = t
            .iter()
            .map(|&i| temperature[i].value() - t_ref.value())
            .sum::<f64>()
            / 4.0;
        let (ke, fe) = element(t.map(|i| xyz[i]), &dm, alpha.value() * dt);
        let dofs: [usize; 12] = std::array::from_fn(|p| 3 * t[p / 3] + p % 3);
        for (p, &gp) in dofs.iter().enumerate() {
            let Some(i) = eq[gp] else { continue };
            rhs[(i, 0)] += fe[p];
            for (q, &gq) in dofs.iter().enumerate() {
                match (eq[gq], prescribed[gq]) {
                    // Lower triangle only: that is the side the Cholesky reads.
                    (Some(j), _) if j <= i => triplets.push(Triplet::new(i, j, ke[p][q])),
                    (Some(_), _) => {}
                    (None, Some(u)) => rhs[(i, 0)] -= ke[p][q] * u,
                    (None, None) => unreachable!("a dof is free or fixed"),
                }
            }
        }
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
    Ok(u.chunks_exact(3)
        .map(|c| [c[0], c[1], c[2]].map(Length::from_m))
        .collect())
}

#[cfg(test)]
#[path = "../tests/tolerances.rs"]
mod tolerances;

#[cfg(test)]
mod tests {
    //! Patch tests (plan #4, #15) on a 2×2×2-cell Kuhn cube: Tet4 reproduces any linear displacement
    //! field exactly, so every check bounds roundoff only.

    use super::*;
    use rumi_core::Point3;
    use rumi_predicates::{Orientation, orient3d};
    use std::collections::BTreeMap;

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

    /// N³ cells, each split into the 6 Kuhn tets along its (0,0,0)-(1,1,1) diagonal, made positive.
    fn cube() -> VolumeMesh {
        let h = SIDE_MM / N as f64;
        let mut nodes = Vec::new();
        for k in 0..=N {
            for j in 0..=N {
                for i in 0..=N {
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
        for k in 0..N {
            for j in 0..N {
                for i in 0..N {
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

    fn solve(mesh: &VolumeMesh, dt: f64, fixed: &[(usize, Axis, Length)]) -> Vec<[Length; 3]> {
        let t_ref = Temperature::new(293.15);
        let temperature = vec![Temperature::new(t_ref.value() + dt); mesh.nodes.len()];
        solve_elastic(
            mesh,
            Stress::new(E_PA),
            Ratio::new(NU),
            Cte::new(ALPHA),
            &temperature,
            t_ref,
            fixed,
        )
        .expect("solve")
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
                    (un[c].value() - w[c]).abs() <= tolerances::DISPLACEMENT_REL * scale,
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
                    (sigma - want[k]).abs() <= tolerances::STRESS_REL * E_PA * eps,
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
}
