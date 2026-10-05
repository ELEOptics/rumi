//! Linear isotropic elasticity on Tet4 with thermal-strain and body-force loads: element stiffness,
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

fn component(axis: Axis) -> usize {
    match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    }
}

/// Solves static linear elasticity `K u = f` on `mesh` for Young's modulus `e`, Poisson's ratio `nu`
/// and CTE `alpha`. The load is the thermal strain `alpha (T - t_ref)` from the nodal `temperature`
/// (indexed like `mesh.nodes`) plus the body force `body_force` (one `[x, y, z]` per node, N/m³,
/// interpolated linearly in each tet). `fixed` prescribes displacement components `(node, axis, u)`; a
/// later entry for the same component wins. Returns u per node, in mm.
///
/// The body-force load is consistent, `f_i = ∫ N_i b dV`: for a tet of volume V, component c,
/// `f_ac = V/20 · (b_ac + Σ_d b_dc)`.
///
/// The fixed components must remove every rigid-body motion of every connected part, and every free
/// node must belong to a tet; otherwise this returns [`Error::Singular`]. A `temperature` or `body_force`
/// that is not one value per node returns [`Error::SourceLength`].
#[allow(clippy::too_many_arguments)]
pub fn solve_elastic(
    mesh: &VolumeMesh,
    e: Stress,
    nu: Ratio,
    alpha: Cte,
    temperature: &[Temperature],
    t_ref: Temperature,
    body_force: &[[BodyForce; 3]],
    fixed: &[(usize, Axis, Length)],
) -> Result<Vec<[Length; 3]>, Error> {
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
        let body = t.map(|i| body_force[i].map(|b| b.value()));
        let (ke, fe) = element(t.map(|i| xyz[i]), &dm, alpha.value() * dt, body);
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
            &vec![[BodyForce::default(); 3]; mesh.nodes.len()],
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
        let u = solve_elastic(
            &mesh,
            Stress::new(E_PA),
            Ratio::new(NU),
            Cte::new(ALPHA),
            &vec![t_ref; mesh.nodes.len()],
            t_ref,
            &vec![b.map(BodyForce::new); mesh.nodes.len()],
            &fixed,
        )
        .expect("solve");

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
                (reaction[c] + b[c] * volume).abs() <= tolerances::STRESS_REL * scale,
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
                    (f[3 * n + c] - want).abs() <= tolerances::STRESS_REL * scale,
                    "node {n} component {c}: f = {} N, want {want} N",
                    f[3 * n + c]
                );
            }
        }
    }

    #[test]
    fn wrong_length_body_force_is_an_error() {
        let mesh = cube();
        let t_ref = Temperature::new(293.15);
        let n = mesh.nodes.len();
        assert_eq!(
            solve_elastic(
                &mesh,
                Stress::new(E_PA),
                Ratio::new(NU),
                Cte::new(ALPHA),
                &vec![t_ref; n],
                t_ref,
                &vec![[BodyForce::default(); 3]; n - 1],
                &rollers(&mesh),
            ),
            Err(Error::SourceLength {
                len: n - 1,
                nodes: n
            })
        );
    }

    #[test]
    fn wrong_length_temperature_is_an_error() {
        let p = |x: f64, y: f64, z: f64| Point3 {
            x: Length::new(x),
            y: Length::new(y),
            z: Length::new(z),
        };
        let mesh = VolumeMesh {
            nodes: vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(0.0, 1.0, 0.0),
                p(0.0, 0.0, 1.0),
            ],
            tets: vec![[0, 1, 2, 3]],
            ..Default::default()
        };
        let t_ref = Temperature::new(293.15);
        assert_eq!(
            solve_elastic(
                &mesh,
                Stress::new(E_PA),
                Ratio::new(NU),
                Cte::new(ALPHA),
                &[t_ref; 3],
                t_ref,
                &[[BodyForce::default(); 3]; 4],
                &rollers(&mesh),
            ),
            Err(Error::SourceLength { len: 3, nodes: 4 })
        );
    }
}
