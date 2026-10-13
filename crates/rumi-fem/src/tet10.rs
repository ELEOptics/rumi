//! Quadratic tetrahedron (Tet10) kernels, in SI: coordinates in m.
//!
//! Node order is VTK_QUADRATIC_TETRA (`CONVENTIONS.md`): corners 0..3, then the mid-edge nodes of edges
//! 0-1, 1-2, 2-0, 0-3, 1-3, 2-3, as `VolumeMesh::tet_mids` stores them (ADR-0024). Points are barycentric
//! `[L0, L1, L2, L3]`; the reference coordinates are `(L1, L2, L3)`. Shape functions: Zienkiewicz, Taylor
//! and Zhu, *The Finite Element Method: Its Basis and Fundamentals*, 7th ed., ch. 6.

use crate::tet4::Xyz;

/// The corner pair of each mid-edge node, in node order 4..9.
const EDGES: [[usize; 2]; 6] = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];

/// A quadrature rule on the reference tet: barycentric points and weights summing to its volume, 1/6.
pub(crate) struct Rule {
    pub(crate) points: &'static [[f64; 4]],
    pub(crate) weights: &'static [f64],
}

/// Keast (1986), rule 2: 4 points, degree 2, all weights positive. Points are the permutations of
/// `(a, a, a, b)` with `a = (5 - √5) / 20`, `b = (5 + 3√5) / 20`, weight V/4. Used for the stiffness.
pub(crate) const DEGREE_2: Rule = Rule {
    points: &[
        [A2, A2, A2, B2],
        [A2, A2, B2, A2],
        [A2, B2, A2, A2],
        [B2, A2, A2, A2],
    ],
    weights: &[1.0 / 24.0; 4],
};
const A2: f64 = 0.138_196_601_125_010_5;
const B2: f64 = 0.585_410_196_624_968_5;

/// Keast (1986), rule 3: 5 points, degree 3: the centroid with weight -4/5 V and the permutations of
/// `(1/6, 1/6, 1/6, 1/2)` with weight 9/20 V. The negative weight is why the stiffness, which wants a
/// positive rule, uses [`DEGREE_2`]; the loads, whose integrands are cubic (B times a quadratic ΔT, N times
/// a body force linear from the four corners), use this one.
pub(crate) const DEGREE_3: Rule = Rule {
    points: &[
        [0.25, 0.25, 0.25, 0.25],
        [1.0 / 6.0, 1.0 / 6.0, 1.0 / 6.0, 0.5],
        [1.0 / 6.0, 1.0 / 6.0, 0.5, 1.0 / 6.0],
        [1.0 / 6.0, 0.5, 1.0 / 6.0, 1.0 / 6.0],
        [0.5, 1.0 / 6.0, 1.0 / 6.0, 1.0 / 6.0],
    ],
    weights: &[
        -4.0 / 5.0 / 6.0,
        9.0 / 20.0 / 6.0,
        9.0 / 20.0 / 6.0,
        9.0 / 20.0 / 6.0,
        9.0 / 20.0 / 6.0,
    ],
};

/// The ten shape functions at barycentric point `l`.
pub(crate) fn shape(l: [f64; 4]) -> [f64; 10] {
    std::array::from_fn(|i| match i {
        0..=3 => l[i] * (2.0 * l[i] - 1.0),
        _ => 4.0 * l[EDGES[i - 4][0]] * l[EDGES[i - 4][1]],
    })
}

/// `∂N_i/∂(L1, L2, L3)` at `l`: the gradients in the reference tet.
fn shape_ref_gradients(l: [f64; 4]) -> [[f64; 3]; 10] {
    // ∂N/∂L_k for the four barycentric coordinates, then the chain rule with L0 = 1 - L1 - L2 - L3.
    let d: [[f64; 4]; 10] = std::array::from_fn(|i| {
        let mut row = [0.0; 4];
        match i {
            0..=3 => row[i] = 4.0 * l[i] - 1.0,
            _ => {
                let [a, b] = EDGES[i - 4];
                row[a] = 4.0 * l[b];
                row[b] = 4.0 * l[a];
            }
        }
        row
    });
    d.map(|r| [r[1] - r[0], r[2] - r[0], r[3] - r[0]])
}

/// `det J` (m³ per unit reference volume) and the gradients `∇N_i` (1/m) at `l` for a Tet10 with node
/// coordinates `x`; `J = Σ x_i ⊗ ∂N_i/∂r`, `∇N_i = J⁻ᵀ ∂N_i/∂r`. `None` when `det J` is not positive.
pub(crate) fn jacobian_gradients(x: &[Xyz; 10], l: [f64; 4]) -> Option<(f64, [Xyz; 10])> {
    let dn = shape_ref_gradients(l);
    let mut j = [[0.0; 3]; 3];
    for (xi, di) in x.iter().zip(&dn) {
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

    /// The barycentric coordinates of node `i`.
    fn node_point(i: usize) -> [f64; 4] {
        let mut l = [0.0; 4];
        match i {
            0..=3 => l[i] = 1.0,
            _ => EDGES[i - 4].iter().for_each(|&c| l[c] = 0.5),
        }
        l
    }

    /// Oracle: property. `N_i(node j) = δ_ij`, `Σ N_i = 1` and `Σ ∇N_i = 0` anywhere in the tet.
    #[test]
    fn partition_of_unity_and_nodal_delta() {
        for i in 0..10 {
            let n = shape(node_point(i));
            for (j, nj) in n.iter().enumerate() {
                let want = if i == j { 1.0 } else { 0.0 };
                assert!(
                    (nj - want).abs() <= QUADRATURE_REL,
                    "N_{j} at node {i} = {nj}"
                );
            }
        }
        for l in [[0.1, 0.2, 0.3, 0.4], [0.7, 0.1, 0.1, 0.1], [0.25; 4]] {
            let sum: f64 = shape(l).iter().sum();
            assert!((sum - 1.0).abs() <= QUADRATURE_REL, "ΣN = {sum} at {l:?}");
            let dn = shape_ref_gradients(l);
            for c in 0..3 {
                let s: f64 = dn.iter().map(|g| g[c]).sum();
                assert!(s.abs() <= QUADRATURE_REL, "Σ∂N/∂r{c} = {s} at {l:?}");
            }
        }
    }

    fn factorial(n: usize) -> f64 {
        (1..=n).map(|k| k as f64).product()
    }

    /// Oracle: closed form. `∫ xᵃyᵇzᶜ` over the unit tet is `a! b! c! / (a + b + c + 3)!`; the degree-2
    /// rule gets every monomial to degree 2 and the degree-3 rule to degree 3.
    #[test]
    fn rules_integrate_monomials_exactly() {
        for (rule, degree) in [(&DEGREE_2, 2), (&DEGREE_3, 3)] {
            assert_eq!(rule.points.len(), rule.weights.len());
            for a in 0..=degree {
                for b in 0..=degree - a {
                    for c in 0..=degree - a - b {
                        let got: f64 = rule
                            .points
                            .iter()
                            .zip(rule.weights)
                            .map(|(p, w)| {
                                w * p[1].powi(a as i32) * p[2].powi(b as i32) * p[3].powi(c as i32)
                            })
                            .sum();
                        let want =
                            factorial(a) * factorial(b) * factorial(c) / factorial(a + b + c + 3);
                        assert!(
                            (got - want).abs() <= QUADRATURE_REL * want,
                            "degree {degree}: x^{a} y^{b} z^{c} = {got}, want {want}"
                        );
                    }
                }
            }
        }
    }
}
