//! Trilinear hexahedron (Hex8) kernels, in SI: coordinates in m.
//!
//! Node order is VTK_HEXAHEDRON (`CONVENTIONS.md`): the bottom face 0..3 counter-clockwise seen from
//! above, then the top face 4..7 above them. Reference coordinates `(ξ, η, ζ)` run over `[-1, 1]³`;
//! node `i` sits at `NODES[i]`. Shape functions: Zienkiewicz, Taylor and Zhu, *The Finite Element
//! Method: Its Basis and Fundamentals*, 7th ed., ch. 8. [`jacobian_gradients`] is generic over the node
//! count so Wedge6 shares it.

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tolerances::QUADRATURE_REL;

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
}
