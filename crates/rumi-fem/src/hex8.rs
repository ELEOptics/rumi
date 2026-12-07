//! Trilinear hexahedron (Hex8) kernels, in SI: coordinates in m.
//!
//! Node order is VTK_HEXAHEDRON (`CONVENTIONS.md`): the bottom face 0..3 counter-clockwise seen from
//! above, then the top face 4..7 above them. Reference coordinates `(ξ, η, ζ)` run over `[-1, 1]³`;
//! node `i` sits at `NODES[i]`. Shape functions: Zienkiewicz, Taylor and Zhu, *The Finite Element
//! Method: Its Basis and Fundamentals*, 7th ed., ch. 8. [`jacobian_gradients`] is generic over the node
//! count so Wedge6 shares it.

use faer::linalg::solvers::Solve;

use crate::tet4::Xyz;

/// The reference coordinates of each node, in VTK_HEXAHEDRON order.
const NODES: [[f64; 3]; 8] = [
    [-1.0, -1.0, -1.0],
    [1.0, -1.0, -1.0],
    [1.0, 1.0, -1.0],
    [-1.0, 1.0, -1.0],
    [-1.0, -1.0, 1.0],
    [1.0, -1.0, 1.0],
    [1.0, 1.0, 1.0],
    [-1.0, 1.0, 1.0],
];

/// A quadrature rule on the reference cube `[-1, 1]³`: points and weights summing to its volume, 8.
pub(crate) struct Rule {
    pub(crate) points: [[f64; 3]; 8],
    pub(crate) weights: [f64; 8],
}

/// 2×2×2 Gauss–Legendre: points `±1/√3` on each axis, weight 1. Exact to degree 3 in each variable, which
/// covers the trilinear stiffness on a brick.
pub(crate) const GAUSS_2X2X2: Rule = {
    // 1/√3 to f64 precision: `f64::sqrt` is not const.
    const G: f64 = 0.577_350_269_189_625_8;
    let mut points = [[0.0; 3]; 8];
    let mut i = 0;
    while i < 8 {
        points[i] = [NODES[i][0] * G, NODES[i][1] * G, NODES[i][2] * G];
        i += 1;
    }
    Rule {
        points,
        weights: [1.0; 8],
    }
};

/// The eight shape functions at reference point `r`: `N_i = (1 + ξ_i ξ)(1 + η_i η)(1 + ζ_i ζ) / 8`.
pub(crate) fn shape(r: [f64; 3]) -> [f64; 8] {
    std::array::from_fn(|i| (0..3).map(|c| 1.0 + NODES[i][c] * r[c]).product::<f64>() / 8.0)
}

/// `∂N_i/∂(ξ, η, ζ)` at `r`: the gradients in the reference cube.
pub(crate) fn shape_ref_gradients(r: [f64; 3]) -> [[f64; 3]; 8] {
    std::array::from_fn(|i| {
        std::array::from_fn(|c| {
            let others: f64 = (0..3)
                .filter(|&e| e != c)
                .map(|e| 1.0 + NODES[i][e] * r[e])
                .product();
            NODES[i][c] * others / 8.0
        })
    })
}

/// `det J` (m³ per unit reference volume) and the gradients `∇N_i` (1/m) for an element with node
/// coordinates `x` and reference gradients `dn` (`∂N_i/∂r`) at one point; `J = Σ x_i ⊗ ∂N_i/∂r`,
/// `∇N_i = J⁻ᵀ ∂N_i/∂r`. `None` when `det J` is not positive. Shared by Hex8 and Wedge6.
pub(crate) fn jacobian_gradients<const N: usize>(
    x: &[Xyz; N],
    dn: &[[f64; 3]; N],
) -> Option<(f64, [Xyz; N])> {
    let mut j = [[0.0; 3]; 3];
    for (xi, di) in x.iter().zip(dn) {
        for (c, row) in j.iter_mut().enumerate() {
            for (e, jce) in row.iter_mut().enumerate() {
                *jce += xi[c] * di[e];
            }
        }
    }
    // Adjugate: inv[d][c] = cofactor(c, d) / det.
    let cof = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        j[r1][c1] * j[r2][c2] - j[r1][c2] * j[r2][c1]
    };
    let det = j[0][0] * cof(0, 0) + j[0][1] * cof(0, 1) + j[0][2] * cof(0, 2);
    if det.is_nan() || det <= 0.0 {
        return None;
    }
    let g =
        dn.map(|di| std::array::from_fn(|c| (0..3).map(|e| di[e] * cof(c, e)).sum::<f64>() / det));
    Some((det, g))
}

/// The nine incompatible (Wilson) modes at reference point `r`: displacement `(1 − ξ_k²)` in component
/// `c` is mode `3 k + c`. Returns their strain rows `B_α` (6 × 9, Voigt order of `elastic::b`, 1/m) built
/// as Taylor, Beresford and Wilson (1976) prescribe: the gradient `∇P_k = −2 ξ_k J₀⁻ᵀ e_k` uses the
/// centroid Jacobian `J₀`, and the rows are weighted by `det J₀ / det J(r)`, so that
/// `∫ B_α dV = det J₀ ∫ B(J₀⁻ᵀ ∇̂P_k) dξ = 0` on any brick and the element passes the patch test.
/// `det0` and `g0` are the centroid `det J₀` and `∇N_i(0)` and `det` is `det J(r)`: constant per element
/// and per point, so the caller computes them once.
fn mode_b(r: [f64; 3], det0: f64, g0: &[Xyz; 8], det: f64) -> [[f64; 9]; 6] {
    let mut bm = [[0.0; 9]; 6];
    for k in 0..3 {
        // J₀⁻ᵀ e_k = Σ_i ξ_i,k ∇N_i(0), since Σ_i ξ_i,k ∂N_i/∂ξ_c(0) = δ_kc.
        let dir: Xyz = std::array::from_fn(|d| (0..8).map(|i| NODES[i][k] * g0[i][d]).sum());
        let grad = dir.map(|v| -2.0 * r[k] * v * det0 / det);
        for (m, row) in crate::elastic::b(grad).iter().enumerate() {
            bm[m][3 * k..3 * k + 3].copy_from_slice(row);
        }
    }
    bm
}

/// Why an elastic hex or wedge kernel failed, as the tail of `cell [..] <reason>`.
pub(crate) const NON_POSITIVE_QUADRATURE: &str =
    "has a non-positive Jacobian at a quadrature point";
const NON_POSITIVE_CENTROID: &str = "has a non-positive Jacobian at its centroid";
const NOT_POSITIVE_DEFINITE: &str = "has an incompatible-mode stiffness not positive definite";

/// An incompatible-mode Hex8 (Taylor, Beresford and Wilson 1976): the trilinear element plus the nine
/// modes of [`mode_b`], condensed out per element. Returns the row-major `24 × 24` stiffness
/// `K_uu − K_uα K_αα⁻¹ K_αu` (N/m) and the load `f_u − K_uα K_αα⁻¹ f_α` (N), local dof `3 a + c`, where
/// `f_u` and `f_α` hold the thermal-strain term `∫ Bᵀ D ε_th dV` (ΔT `dt` interpolated, CTE `alpha`) and
/// the body force `∫ Nᵀ b dV` (`body` interpolated; the modes' shape `1 − ξ_k²` for `f_α`), by the
/// 2×2×2 rule. `Err` names the cause: the Jacobian is not positive at a quadrature point or the
/// centroid, or `K_αα` is not positive definite.
pub(crate) fn incompatible_element(
    x: &[Xyz; 8],
    dm: &[[f64; 6]; 6],
    alpha: f64,
    dt: &[f64; 8],
    body: &[[f64; 3]; 8],
) -> Result<(Vec<f64>, Vec<f64>), &'static str> {
    const ND: usize = 24;
    const NA: usize = 9;
    let mut kuu = vec![0.0; ND * ND];
    let mut kua = [[0.0; NA]; ND];
    let mut kaa = [[0.0; NA]; NA];
    let mut fu = vec![0.0; ND];
    let mut fa = [0.0; NA];
    let (det0, g0) =
        jacobian_gradients(x, &shape_ref_gradients([0.0; 3])).ok_or(NON_POSITIVE_CENTROID)?;
    for (&r, &w) in GAUSS_2X2X2.points.iter().zip(&GAUSS_2X2X2.weights) {
        let (det, g) =
            jacobian_gradients(x, &shape_ref_gradients(r)).ok_or(NON_POSITIVE_QUADRATURE)?;
        let ba = mode_b(r, det0, &g0, det);
        let n = shape(r);
        // The 6 × 24 B_u of the trilinear part.
        let mut bu = [[0.0; ND]; 6];
        for (a, ga) in g.iter().enumerate() {
            for (m, row) in crate::elastic::b(*ga).iter().enumerate() {
                bu[m][3 * a..3 * a + 3].copy_from_slice(row);
            }
        }
        let dbu: [[f64; ND]; 6] = std::array::from_fn(|m| {
            std::array::from_fn(|j| (0..6).map(|q| dm[m][q] * bu[q][j]).sum())
        });
        let dba: [[f64; NA]; 6] = std::array::from_fn(|m| {
            std::array::from_fn(|j| (0..6).map(|q| dm[m][q] * ba[q][j]).sum())
        });
        let wd = w * det;
        for i in 0..ND {
            for j in 0..ND {
                kuu[i * ND + j] += wd * (0..6).map(|m| bu[m][i] * dbu[m][j]).sum::<f64>();
            }
            for j in 0..NA {
                kua[i][j] += wd * (0..6).map(|m| bu[m][i] * dba[m][j]).sum::<f64>();
            }
        }
        for i in 0..NA {
            for j in 0..NA {
                kaa[i][j] += wd * (0..6).map(|m| ba[m][i] * dba[m][j]).sum::<f64>();
            }
        }
        let eps_th = alpha * n.iter().zip(dt).map(|(n, t)| n * t).sum::<f64>();
        let sigma_th: [f64; 6] = dm.map(|row| eps_th * (row[0] + row[1] + row[2]));
        let b_at: Xyz = std::array::from_fn(|c| n.iter().zip(body).map(|(n, bk)| n * bk[c]).sum());
        for i in 0..ND {
            fu[i] +=
                wd * ((0..6).map(|m| bu[m][i] * sigma_th[m]).sum::<f64>() + n[i / 3] * b_at[i % 3]);
        }
        for i in 0..NA {
            let p = 1.0 - r[i / 3] * r[i / 3];
            fa[i] += wd * ((0..6).map(|m| ba[m][i] * sigma_th[m]).sum::<f64>() + p * b_at[i % 3]);
        }
    }
    // Condense: X = K_αα⁻¹ [K_αu | f_α], K = K_uu − K_uα X[:, :24], f = f_u − K_uα X[:, 24].
    let llt = faer::Mat::<f64>::from_fn(NA, NA, |i, j| kaa[i][j])
        .llt(faer::Side::Lower)
        .map_err(|_| NOT_POSITIVE_DEFINITE)?;
    let rhs = faer::Mat::<f64>::from_fn(NA, ND + 1, |i, j| if j < ND { kua[j][i] } else { fa[i] });
    let xs = llt.solve(&rhs);
    for i in 0..ND {
        for j in 0..ND {
            kuu[i * ND + j] -= (0..NA).map(|m| kua[i][m] * xs[(m, j)]).sum::<f64>();
        }
        fu[i] -= (0..NA).map(|m| kua[i][m] * xs[(m, ND)]).sum::<f64>();
    }
    Ok((kuu, fu))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tolerances::QUADRATURE_REL;
    use faer::linalg::solvers::DenseSolveCore;

    /// Oracle: closed form. `N_i(node j) = δ_ij`, `Σ N_i = 1` and `Σ ∇N_i = 0` anywhere in the cube.
    #[test]
    fn partition_of_unity_and_nodal_delta() {
        for (i, node) in NODES.iter().enumerate() {
            let n = shape(*node);
            for (j, nj) in n.iter().enumerate() {
                let want = if i == j { 1.0 } else { 0.0 };
                assert!(
                    (nj - want).abs() <= QUADRATURE_REL,
                    "N_{j} at node {i} = {nj}"
                );
            }
        }
        for r in [[0.1, -0.2, 0.3], [0.7, 0.1, -0.9], [0.0; 3]] {
            let sum: f64 = shape(r).iter().sum();
            assert!((sum - 1.0).abs() <= QUADRATURE_REL, "ΣN = {sum} at {r:?}");
            let dn = shape_ref_gradients(r);
            for c in 0..3 {
                let s: f64 = dn.iter().map(|g| g[c]).sum();
                assert!(s.abs() <= QUADRATURE_REL, "Σ∂N/∂r{c} = {s} at {r:?}");
            }
        }
    }

    /// Oracle: closed form. `∫ ξᵃηᵇζᶜ` over `[-1, 1]³` is `Π 2/(k + 1)` for even exponents and 0 for any
    /// odd one; the 2×2×2 rule gets every monomial to degree 3 in each variable.
    #[test]
    fn gauss_integrates_monomials_exactly() {
        let rule = &GAUSS_2X2X2;
        let total: f64 = rule.weights.iter().sum();
        assert!((total - 8.0).abs() <= QUADRATURE_REL, "Σw = {total}");
        for a in 0..=3 {
            for b in 0..=3 {
                for c in 0..=3 {
                    let got: f64 = rule
                        .points
                        .iter()
                        .zip(&rule.weights)
                        .map(|(p, w)| w * p[0].powi(a) * p[1].powi(b) * p[2].powi(c))
                        .sum();
                    let want: f64 = [a, b, c]
                        .iter()
                        .map(|&k| {
                            if k % 2 == 1 {
                                0.0
                            } else {
                                2.0 / f64::from(k + 1)
                            }
                        })
                        .product();
                    assert!(
                        (got - want).abs() <= QUADRATURE_REL,
                        "ξ^{a} η^{b} ζ^{c} = {got}, want {want}"
                    );
                }
            }
        }
    }

    /// Oracle: closed form. On an `a × b × c` brick `det J = abc / 8` at every point, so the rule's
    /// `Σ w det J` is the volume `abc`, and `∇N` reproduces the gradient of a linear field.
    #[test]
    fn brick_jacobian_is_its_volume() {
        let (a, b, c) = (2.0e-3, 3.0e-3, 5.0e-3);
        let x: [Xyz; 8] = std::array::from_fn(|i| {
            [
                a * (NODES[i][0] + 1.0) / 2.0,
                b * (NODES[i][1] + 1.0) / 2.0,
                c * (NODES[i][2] + 1.0) / 2.0,
            ]
        });
        let mut volume = 0.0;
        for (p, w) in GAUSS_2X2X2.points.iter().zip(&GAUSS_2X2X2.weights) {
            let (det, g) = jacobian_gradients(&x, &shape_ref_gradients(*p)).expect("positive det");
            volume += w * det;
            for d in 0..3 {
                // The field f = x_d has ∇f = e_d: Σ x_i[d] ∇N_i.
                for e in 0..3 {
                    let got: f64 = x.iter().zip(&g).map(|(xi, gi)| xi[d] * gi[e]).sum();
                    let want = if d == e { 1.0 } else { 0.0 };
                    assert!((got - want).abs() <= QUADRATURE_REL, "∂x{d}/∂x{e} = {got}");
                }
            }
        }
        let want = a * b * c;
        assert!(
            (volume - want).abs() <= QUADRATURE_REL * want,
            "volume {volume}, want {want}"
        );
    }

    /// The VTK-order corners of a brick distorted by a different small offset at each node.
    fn distorted_brick() -> [Xyz; 8] {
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
        std::array::from_fn(|i| std::array::from_fn(|c| cube[i][c] + kick[i][c]))
    }

    /// Oracle: closed form (Taylor, Beresford and Wilson 1976). With the centroid Jacobian J₀ and the
    /// weight det J₀ / det J, `B_α det J = det J₀ B(J₀⁻ᵀ ∇̂P_k)` and `∇̂P_k = −2 ξ_k e_k` integrates to zero
    /// over the cube, so `∫ B_α dV = 0` on any brick.
    #[test]
    fn incompatible_b_integrates_to_zero_on_a_distorted_brick() {
        let x = distorted_brick();
        let mut integral = [[0.0; 9]; 6];
        let mut magnitude = 0.0_f64;
        let (det0, g0) = jacobian_gradients(&x, &shape_ref_gradients([0.0; 3])).expect("centroid");
        for (p, w) in GAUSS_2X2X2.points.iter().zip(&GAUSS_2X2X2.weights) {
            let (det, _) = jacobian_gradients(&x, &shape_ref_gradients(*p)).expect("positive det");
            let b = mode_b(*p, det0, &g0, det);
            for (row, irow) in b.iter().zip(integral.iter_mut()) {
                for (v, i) in row.iter().zip(irow.iter_mut()) {
                    *i += w * det * v;
                    magnitude = magnitude.max((w * det * v).abs());
                }
            }
        }
        assert!(magnitude > 0.0, "B_α is identically zero");
        for (r, row) in integral.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                assert!(
                    v.abs() <= QUADRATURE_REL * magnitude,
                    "∫B_α[{r}][{c}] = {v}, point magnitude {magnitude}"
                );
            }
        }
    }

    fn eigenvalues(k: &[f64]) -> Vec<f64> {
        let m = faer::Mat::<f64>::from_fn(24, 24, |i, j| k[i * 24 + j]);
        let mut ev: Vec<f64> = m
            .self_adjoint_eigenvalues(faer::Side::Lower)
            .expect("eigenvalues converge");
        ev.sort_by(f64::total_cmp);
        ev
    }

    /// Oracle: closed form. A free elastic body has exactly the six rigid-body zero modes, so the
    /// condensed stiffness of a distorted brick is symmetric, its six lowest eigenvalues vanish and the
    /// seventh is a deformation mode's stiffness; the thermal load of a uniform ΔT is self-equilibrated.
    #[test]
    fn incompatible_stiffness_is_symmetric_with_six_zero_modes() {
        let x = distorted_brick();
        let dm = crate::elastic::d(70e9, 0.33);
        let (k, _) = incompatible_element(&x, &dm, 0.0, &[0.0; 8], &[[0.0; 3]; 8]).expect("det");
        let scale = k.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
        assert!(scale > 0.0, "K is identically zero");
        for i in 0..24 {
            for j in 0..i {
                assert!(
                    (k[i * 24 + j] - k[j * 24 + i]).abs()
                        <= crate::tolerances::STIFFNESS_REL * scale,
                    "K[{i}][{j}] != K[{j}][{i}]"
                );
            }
        }
        let ev = eigenvalues(&k);
        let top = ev[23];
        for (i, v) in ev.iter().take(6).enumerate() {
            assert!(
                v.abs() <= crate::tolerances::STIFFNESS_REL * top,
                "eigenvalue {i} = {v}, want a rigid mode"
            );
        }
        assert!(
            ev[6] > crate::tolerances::PIVOT_REL * top,
            "seventh eigenvalue {} is not a deformation mode (max {top})",
            ev[6]
        );
        let (_, f) = incompatible_element(&x, &dm, 23e-6, &[10.0; 8], &[[0.0; 3]; 8]).expect("det");
        let fmax = f.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
        assert!(fmax > 0.0, "thermal load is zero");
        for c in 0..3 {
            let net: f64 = (0..8).map(|a| f[3 * a + c]).sum();
            assert!(
                net.abs() <= crate::tolerances::STIFFNESS_REL * fmax,
                "net thermal force {net} along {c}"
            );
        }
    }

    /// Oracle: closed form. Pure bending of an `a × b × c` brick centred on the origin, `u_x = κxz`,
    /// `u_y = −νκyz`, `u_z = −κ/2 (x² + ν(z² − y²))`, has `σ_xx = Eκz` and no other stress, so the nodal
    /// forces are those of the end tractions alone: `F_x,i = ξ_i ζ_i E κ b c² / 24` (`∫ N_i z dA = b c² ζ_i/24`
    /// on a face of normal `ξ_i`) and nothing else. The incompatible modes carry the parabolic `u_z` and
    /// reproduce them exactly (Taylor, Beresford and Wilson 1976), which trilinear elements cannot.
    #[test]
    fn pure_bending_exact_on_one_element() {
        let (a, b, c) = (4.0e-3, 1.0e-3, 2.0e-3);
        let (e, nu, kappa) = (70e9, 0.3, 0.5);
        let x: [Xyz; 8] = std::array::from_fn(|i| {
            [
                a * NODES[i][0] / 2.0,
                b * NODES[i][1] / 2.0,
                c * NODES[i][2] / 2.0,
            ]
        });
        let u: Vec<f64> = x
            .iter()
            .flat_map(|&[px, py, pz]| {
                [
                    kappa * px * pz,
                    -nu * kappa * py * pz,
                    -kappa / 2.0 * (px * px + nu * (pz * pz - py * py)),
                ]
            })
            .collect();
        let dm = crate::elastic::d(e, nu);
        let (k, _) = incompatible_element(&x, &dm, 0.0, &[0.0; 8], &[[0.0; 3]; 8]).expect("det");
        let fscale = e * kappa * b * c * c / 24.0;
        for i in 0..24 {
            let got: f64 = (0..24).map(|j| k[i * 24 + j] * u[j]).sum();
            let want = if i % 3 == 0 {
                NODES[i / 3][0] * NODES[i / 3][2] * fscale
            } else {
                0.0
            };
            assert!(
                (got - want).abs() <= crate::tolerances::STIFFNESS_REL * fscale,
                "internal force [{i}] = {got}, want {want}"
            );
        }
    }

    /// Oracle: term-by-term reference (Taylor, Beresford and Wilson 1976). The test rebuilds `J`, `J₀`,
    /// `B_u` and `B_α = det J₀/det J · B(−2 ξ_k J₀⁻ᵀ e_k)` with its own matrix inverse, assembles `K_uu`,
    /// `K_uα`, `K_αα` by plain loops and condenses `K_uu − K_uα K_αα⁻¹ K_αu`; a wrong centroid Jacobian,
    /// gradient or weight handed to the modes changes the result.
    #[test]
    fn condensed_stiffness_matches_a_term_by_term_reference() {
        let x = distorted_brick();
        let dm = crate::elastic::d(70e9, 0.33);
        let jac = |r: [f64; 3]| {
            let dn = shape_ref_gradients(r);
            let j =
                faer::Mat::<f64>::from_fn(3, 3, |c, e| (0..8).map(|i| x[i][c] * dn[i][e]).sum());
            let det = j[(0, 0)] * (j[(1, 1)] * j[(2, 2)] - j[(1, 2)] * j[(2, 1)])
                - j[(0, 1)] * (j[(1, 0)] * j[(2, 2)] - j[(1, 2)] * j[(2, 0)])
                + j[(0, 2)] * (j[(1, 0)] * j[(2, 1)] - j[(1, 1)] * j[(2, 0)]);
            (det, j.partial_piv_lu().inverse(), dn)
        };
        let (det0, inv0, _) = jac([0.0; 3]);
        let mut kuu = faer::Mat::<f64>::zeros(24, 24);
        let mut kua = faer::Mat::<f64>::zeros(24, 9);
        let mut kaa = faer::Mat::<f64>::zeros(9, 9);
        for (&r, &w) in GAUSS_2X2X2.points.iter().zip(&GAUSS_2X2X2.weights) {
            let (det, inv, dn) = jac(r);
            let mut bu = faer::Mat::<f64>::zeros(6, 24);
            for a in 0..8 {
                // ∇N_a = J⁻ᵀ ∂N_a/∂r.
                let g: Xyz = std::array::from_fn(|c| (0..3).map(|e| inv[(e, c)] * dn[a][e]).sum());
                for (m, row) in crate::elastic::b(g).iter().enumerate() {
                    for c in 0..3 {
                        bu[(m, 3 * a + c)] = row[c];
                    }
                }
            }
            let mut ba = faer::Mat::<f64>::zeros(6, 9);
            for k in 0..3 {
                // ∇P_k = −2 ξ_k J₀⁻ᵀ e_k, with (J₀⁻ᵀ)_{c k} = (J₀⁻¹)_{k c}, weighted by det J₀ / det J.
                let g: Xyz = std::array::from_fn(|c| -2.0 * r[k] * inv0[(k, c)] * det0 / det);
                for (m, row) in crate::elastic::b(g).iter().enumerate() {
                    for c in 0..3 {
                        ba[(m, 3 * k + c)] = row[c];
                    }
                }
            }
            let d = faer::Mat::<f64>::from_fn(6, 6, |i, j| dm[i][j]);
            let wd = w * det;
            kuu += &(bu.transpose() * &d * &bu) * faer::Scale(wd);
            kua += &(bu.transpose() * &d * &ba) * faer::Scale(wd);
            kaa += &(ba.transpose() * &d * &ba) * faer::Scale(wd);
        }
        let want = &kuu - &kua * kaa.partial_piv_lu().solve(kua.transpose());
        let (k, _) = incompatible_element(&x, &dm, 0.0, &[0.0; 8], &[[0.0; 3]; 8]).expect("det");
        let scale = (0..24).fold(0.0_f64, |m, i| m.max(want[(i, i)].abs()));
        assert!(scale > 0.0, "K is identically zero");
        for i in 0..24 {
            for j in 0..24 {
                assert!(
                    (k[i * 24 + j] - want[(i, j)]).abs()
                        <= crate::tolerances::STIFFNESS_REL * scale,
                    "K[{i}][{j}] = {}, reference {}",
                    k[i * 24 + j],
                    want[(i, j)]
                );
            }
        }
    }
}
