//! Linear wedge (Wedge6) kernels, in SI: coordinates in m.
//!
//! Node order is VTK_WEDGE (`CONVENTIONS.md`): the triangle 0..2, then the triangle 3..5 above it, node
//! `i + 3` over node `i`. Reference coordinates `(ξ, η, ζ)` run over the unit right triangle `ξ, η ≥ 0`,
//! `ξ + η ≤ 1` times `ζ ∈ [-1, 1]`; the triangle nodes sit at `(0, 0)`, `(1, 0)`, `(0, 1)`. Shape
//! functions are the product of the linear triangle functions `(1 − ξ − η, ξ, η)` and the linear line
//! functions `(1 ∓ ζ)/2`: Zienkiewicz, Taylor and Zhu, *The Finite Element Method: Its Basis and
//! Fundamentals*, 7th ed., ch. 8. The Jacobian is [`crate::hex8::jacobian_gradients`].

use crate::Integration;

/// The reference coordinates of each node, in VTK_WEDGE order.
const NODES: [[f64; 3]; 6] = [
    [0.0, 0.0, -1.0],
    [1.0, 0.0, -1.0],
    [0.0, 1.0, -1.0],
    [0.0, 0.0, 1.0],
    [1.0, 0.0, 1.0],
    [0.0, 1.0, 1.0],
];

/// A quadrature rule on the reference wedge: points and weights summing to its volume, 1.
pub(crate) struct Rule<const N: usize = 6> {
    pub(crate) points: [[f64; 3]; N],
    pub(crate) weights: [f64; N],
}

// 1/√3 to f64 precision: `f64::sqrt` is not const.
const G: f64 = 0.577_350_269_189_625_8;

/// `C3D6`'s rule, for `Integration::Calculix` alone (CR #3448): the triangle's centroid (weight 1/2, its
/// area) times 2-point Gauss–Legendre (`±1/√3`, weight 1). Exact to degree 1 in `(ξ, η)` and 3 in `ζ`.
const CENTROID: Rule<2> = Rule {
    points: [[1.0 / 3.0, 1.0 / 3.0, -G], [1.0 / 3.0, 1.0 / 3.0, G]],
    weights: [0.5; 2],
};

/// The points and weights of the rule `integration` names: [`RULE`], or `C3D6`'s two points.
pub(crate) fn rule(integration: Integration) -> (&'static [[f64; 3]], &'static [f64]) {
    match integration {
        Integration::Rumi => (&RULE.points, &RULE.weights),
        Integration::Calculix => (&CENTROID.points, &CENTROID.weights),
    }
}

/// The degree-2 three-point triangle rule (interior points `(1/6, 1/6)`, `(2/3, 1/6)`, `(1/6, 2/3)`,
/// weight 1/6) times 2-point Gauss–Legendre (`±1/√3`, weight 1). Exact to degree 2 in `(ξ, η)` and 3 in
/// `ζ`, which covers the stiffness of a right prism (quadratic in each factor); the one-point triangle
/// rule does not.
pub(crate) const RULE: Rule = {
    const TRI: [[f64; 2]; 3] = [
        [1.0 / 6.0, 1.0 / 6.0],
        [2.0 / 3.0, 1.0 / 6.0],
        [1.0 / 6.0, 2.0 / 3.0],
    ];
    let mut points = [[0.0; 3]; 6];
    let mut i = 0;
    while i < 6 {
        let z = if i < 3 { -G } else { G };
        points[i] = [TRI[i % 3][0], TRI[i % 3][1], z];
        i += 1;
    }
    Rule {
        points,
        weights: [1.0 / 6.0; 6],
    }
};

/// The six shape functions at reference point `r`: `N_i = L_i(ξ, η) (1 + ζ_i ζ) / 2`.
pub(crate) fn shape(r: [f64; 3]) -> [f64; 6] {
    let l = [1.0 - r[0] - r[1], r[0], r[1]];
    std::array::from_fn(|i| l[i % 3] * (1.0 + NODES[i][2] * r[2]) / 2.0)
}

/// `∂N_i/∂(ξ, η, ζ)` at `r`: the gradients in the reference wedge.
pub(crate) fn shape_ref_gradients(r: [f64; 3]) -> [[f64; 3]; 6] {
    let l = [1.0 - r[0] - r[1], r[0], r[1]];
    let dl = [[-1.0, -1.0], [1.0, 0.0], [0.0, 1.0]];
    std::array::from_fn(|i| {
        let s = NODES[i][2];
        let line = (1.0 + s * r[2]) / 2.0;
        [dl[i % 3][0] * line, dl[i % 3][1] * line, l[i % 3] * s / 2.0]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex8::jacobian_gradients;
    use crate::tet4::Xyz;
    use crate::tolerances::QUADRATURE_REL;

    /// Oracle: closed form. `N_i(node j) = δ_ij`, `Σ N_i = 1` and `Σ ∇N_i = 0` anywhere in the wedge.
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
        for r in [[0.1, 0.2, 0.3], [0.3, 0.1, -0.9], [0.0; 3]] {
            let sum: f64 = shape(r).iter().sum();
            assert!((sum - 1.0).abs() <= QUADRATURE_REL, "ΣN = {sum} at {r:?}");
            let dn = shape_ref_gradients(r);
            for c in 0..3 {
                let s: f64 = dn.iter().map(|g| g[c]).sum();
                assert!(s.abs() <= QUADRATURE_REL, "Σ∂N/∂r{c} = {s} at {r:?}");
            }
        }
    }

    /// Oracle: closed form. `∫ ξᵃηᵇζᶜ` over the reference wedge is `a! b! / (a + b + 2)!` times `2/(c + 1)`
    /// for even `c` (0 for odd); the rule gets every monomial with `a + b ≤ 2` and `c ≤ 3`.
    #[test]
    fn rule_integrates_monomials_exactly() {
        let total: f64 = RULE.weights.iter().sum();
        assert!((total - 1.0).abs() <= QUADRATURE_REL, "volume {total}");
        let fact = |n: i32| (1..=n).map(f64::from).product::<f64>();
        for a in 0..=2 {
            for b in 0..=(2 - a) {
                for c in 0..=3 {
                    let got: f64 = RULE
                        .points
                        .iter()
                        .zip(&RULE.weights)
                        .map(|(p, w)| w * p[0].powi(a) * p[1].powi(b) * p[2].powi(c))
                        .sum();
                    let line = if c % 2 == 1 {
                        0.0
                    } else {
                        2.0 / f64::from(c + 1)
                    };
                    let want = fact(a) * fact(b) / fact(a + b + 2) * line;
                    assert!(
                        (got - want).abs() <= QUADRATURE_REL,
                        "ξ^{a} η^{b} ζ^{c} = {got}, want {want}"
                    );
                }
            }
        }
    }

    /// Oracle: closed form. `C3D6`'s two-point rule: its weights sum to the reference volume, 1, and it gets
    /// every monomial `ξᵃηᵇζᶜ` with `a + b ≤ 1` and `c ≤ 3` (the integrals as above).
    #[test]
    fn two_point_rule_weights_sum_to_the_reference_volume() {
        let (points, weights) = rule(Integration::Calculix);
        assert_eq!(points.len(), 2);
        let total: f64 = weights.iter().sum();
        assert!((total - 1.0).abs() <= QUADRATURE_REL, "volume {total}");
        for (a, b, c) in [
            (0, 0, 0),
            (1, 0, 0),
            (0, 1, 0),
            (0, 0, 2),
            (1, 0, 2),
            (0, 0, 3),
        ] {
            let got: f64 = points
                .iter()
                .zip(weights)
                .map(|(p, w)| w * p[0].powi(a) * p[1].powi(b) * p[2].powi(c))
                .sum();
            // a! b! / (a + b + 2)!: 1/2 for a constant, 1/6 for ξ or η.
            let tri = if a + b == 0 { 0.5 } else { 1.0 / 6.0 };
            let line = if c % 2 == 1 {
                0.0
            } else {
                2.0 / f64::from(c + 1)
            };
            let want = tri * line;
            assert!(
                (got - want).abs() <= QUADRATURE_REL,
                "ξ^{a} η^{b} ζ^{c} = {got}, want {want}"
            );
        }
    }

    /// Oracle: closed form. On a right prism of triangle legs `a`, `b` and height `h`, `det J = a b h / 4`
    /// everywhere, so `Σ w det J` is the volume `a b h / 2`, and `∇N` reproduces a linear field.
    #[test]
    fn prism_jacobian_is_its_volume() {
        let (a, b, h) = (2.0e-3, 3.0e-3, 5.0e-3);
        let x: [Xyz; 6] = std::array::from_fn(|i| {
            [
                a * NODES[i][0],
                b * NODES[i][1],
                h * (NODES[i][2] + 1.0) / 2.0,
            ]
        });
        let mut volume = 0.0;
        for (p, w) in RULE.points.iter().zip(&RULE.weights) {
            let (det, g) = jacobian_gradients(&x, &shape_ref_gradients(*p)).expect("positive det");
            volume += w * det;
            for d in 0..3 {
                for e in 0..3 {
                    let got: f64 = x.iter().zip(&g).map(|(xi, gi)| xi[d] * gi[e]).sum();
                    let want = if d == e { 1.0 } else { 0.0 };
                    assert!((got - want).abs() <= QUADRATURE_REL, "∂x{d}/∂x{e} = {got}");
                }
            }
        }
        let want = a * b * h / 2.0;
        assert!(
            (volume - want).abs() <= QUADRATURE_REL * want,
            "volume {volume}, want {want}"
        );
    }
}
