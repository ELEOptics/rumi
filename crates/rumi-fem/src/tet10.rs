//! Quadratic tetrahedron (Tet10) kernels, in SI: coordinates in m.
//!
//! Node order is VTK_QUADRATIC_TETRA (`CONVENTIONS.md`): corners 0..3, then the mid-edge nodes of edges
//! 0-1, 1-2, 2-0, 0-3, 1-3, 2-3, as `VolumeMesh::tet_mids` stores them (ADR-0024). Points are barycentric
//! `[L0, L1, L2, L3]`; the reference coordinates are `(L1, L2, L3)`. Shape functions: Zienkiewicz, Taylor
//! and Zhu, *The Finite Element Method: Its Basis and Fundamentals*, 7th ed., ch. 6.

use rumi_mesh::VolumeMesh;
use rumi_predicates::{Orientation, orient3d};

use crate::Error;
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

/// The 14-point rule of degree 5 with positive weights (tabulated by Walkington, "Quadrature on
/// simplices of arbitrary dimension", 2000): the four permutations of `(a, a, a, 1 − 3a)` for two values
/// of `a` and the six of `(b, b, ½ − b, ½ − b)`. Used for the consistent mass `∫ N_a N_b`, whose
/// integrand has degree 4 (ADR-0066). The constants are checked, whatever their source, by
/// `degree_5_rule_integrates_monomials_exactly`.
pub(crate) const DEGREE_5: Rule = Rule {
    points: &[
        [A5, A5, A5, C5],
        [A5, A5, C5, A5],
        [A5, C5, A5, A5],
        [C5, A5, A5, A5],
        [D5, D5, D5, E5],
        [D5, D5, E5, D5],
        [D5, E5, D5, D5],
        [E5, D5, D5, D5],
        [B5, B5, F5, F5],
        [B5, F5, B5, F5],
        [B5, F5, F5, B5],
        [F5, B5, B5, F5],
        [F5, B5, F5, B5],
        [F5, F5, B5, B5],
    ],
    weights: &[
        W5A, W5A, W5A, W5A, W5D, W5D, W5D, W5D, W5B, W5B, W5B, W5B, W5B, W5B,
    ],
};
const A5: f64 = 0.310_885_919_263_300_6;
const C5: f64 = 1.0 - 3.0 * A5;
const D5: f64 = 0.092_735_250_310_891_23;
const E5: f64 = 1.0 - 3.0 * D5;
const B5: f64 = 0.045_503_704_125_649_65;
const F5: f64 = 0.5 - B5;
/// Weights as fractions of the reference volume 1/6.
const W5A: f64 = 0.112_687_925_718_015_85 / 6.0;
const W5D: f64 = 0.073_493_043_116_361_95 / 6.0;
const W5B: f64 = 0.042_546_020_777_081_47 / 6.0;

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

/// Why Tet10 `e` of `mesh` has no Jacobian to use `at` a point (`"a quadrature point"`, `"its node 7"`): it is folded
/// ([`Error::Folded`]) when its corners are wound right, and inverted or flat ([`Error::Singular`]) when they are not.
pub(crate) fn not_positive(mesh: &VolumeMesh, e: usize, at: impl Into<String>) -> Error {
    let at = at.into();
    let [a, b, c, d] = mesh.tets[e].map(|n| mesh.nodes[n]);
    if orient3d(a, b, c, d) == Orientation::Positive {
        Error::Folded { tet: e, at }
    } else {
        Error::Singular {
            detail: format!("tet {e} has a non-positive Jacobian at {at}"),
        }
    }
}

/// The barycentric coordinates of node `i` (0..10, in node order).
pub(crate) fn node_point(i: usize) -> [f64; 4] {
    let mut l = [0.0; 4];
    match i {
        0..=3 => l[i] = 1.0,
        _ => EDGES[i - 4].iter().for_each(|&c| l[c] = 0.5),
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tolerances::QUADRATURE_REL;
    use rumi_validate::{SolveFor, folded};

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

    /// A mesh of one Tet10 with the nodes `x`, in mm.
    fn one_tet(x: [Xyz; 10]) -> VolumeMesh {
        use rumi_core::{Length, Point3};
        VolumeMesh {
            nodes: x
                .map(|[x, y, z]| Point3 {
                    x: Length::new(x),
                    y: Length::new(y),
                    z: Length::new(z),
                })
                .to_vec(),
            tets: vec![[0, 1, 2, 3]],
            tet_mids: vec![[4, 5, 6, 7, 8, 9]],
            regions: vec!["r".into()],
            ..Default::default()
        }
    }

    /// Whether the solver's own code refuses [`one_tet`] as folded for a displacement (the stiffness, the loads and the
    /// stress at the centroid), for frequencies (with them the mass matrix) and for the stress at the nodes.
    fn solver_refuses(mesh: &VolumeMesh) -> [bool; 3] {
        use rumi_core::{BodyForce, Cte, Length, Ratio, Stress, Temperature};
        let glass = [crate::ElasticMaterial {
            e: Stress::new(1.0),
            nu: Ratio::new(0.0),
            alpha: Cte::new(0.0),
        }];
        let loads = crate::Loads {
            temperature: &[Temperature::new(300.0); 10],
            t_ref: Temperature::new(300.0),
            body_force: &[[BodyForce::new(0.0); 3]; 10],
        };
        let at_rest = [[Length::new(0.0); 3]; 10];
        let folds = |stress: Result<(), Error>| match stress {
            Ok(()) => false,
            Err(Error::Folded { .. }) => true,
            Err(other) => panic!("{other:?}"),
        };
        let x: [Xyz; 10] = crate::elastic::nodes_m(mesh).try_into().expect("ten nodes");
        let no_stiffness =
            crate::elastic::element10_loaded(&x, &[[0.0; 6]; 6], |_| [0.0; 6], &[[0.0; 3]; 4])
                .is_none();
        let no_displacement =
            no_stiffness || folds(crate::element_stress(mesh, &glass, &loads, &at_rest).map(drop));
        [
            no_displacement,
            no_displacement || crate::mass::scalar_tet10(&x).is_none(),
            no_displacement
                || folds(crate::stress_at_nodes(mesh, &glass, &loads, &at_rest).map(drop)),
        ]
    }

    /// Given 4,000 thin tets on a cylinder, as Gmsh makes them on a hole's wall: one edge runs along it, the opposite
    /// one across it, and both have their middle at the same point of it. Then `det J` is zero at the centroid, which
    /// the loads read, and only rounding gives it a sign. Each has another shape, size, place and turn (a fixed seed).
    /// When the mesh step's check and the solver read each; then they agree on every one, and both answers occur.
    /// oracle: property the mesh step refuses exactly the elements a solver refuses (ADR-0099)
    #[test]
    fn the_fold_check_and_a_solve_agree_where_det_j_is_zero_but_for_rounding() {
        let mut seed = 1;
        let mut within =
            |lo: f64, hi: f64| lo + (hi - lo) * (crate::modal::next_uniform(&mut seed) + 1.0) / 2.0;
        let mut refused = 0;
        for _ in 0..4_000 {
            let (half_angle, half_length) = (within(0.3, 0.6), within(0.2, 0.6));
            let on = |angle: f64, z: f64| [angle.cos(), angle.sin(), z];
            let (a, h) = (half_angle, half_length);
            let x = [
                on(-a, 0.0),
                on(0.0, h),
                on(0.0, -h),
                on(a, 0.0),
                on(-a / 2.0, h / 2.0),
                on(0.0, 0.0),
                on(-a / 2.0, -h / 2.0),
                on(0.0, 0.0),
                on(a / 2.0, h / 2.0),
                on(a / 2.0, -h / 2.0),
            ];
            // A turn about each axis, then a size and a place.
            let turns = [0, 1, 2].map(|axis| (axis, within(-3.0, 3.0)));
            let (radius, place) = (within(1.0, 20.0), [0, 1, 2].map(|_| within(-100.0, 100.0)));
            let mesh = one_tet(x.map(|mut p| {
                for (axis, angle) in turns {
                    let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
                    (p[b], p[c]) = (
                        angle.cos() * p[b] - angle.sin() * p[c],
                        angle.sin() * p[b] + angle.cos() * p[c],
                    );
                }
                std::array::from_fn(|c| radius * p[c] + place[c])
            }));
            let solver = solver_refuses(&mesh);
            let check = [
                SolveFor::Displacement,
                SolveFor::Frequency,
                SolveFor::NodalStress,
            ]
            .map(|solve| folded(&mesh, solve).is_some());
            assert_eq!(check, solver, "nodes {:?}", mesh.nodes);
            refused += usize::from(solver[0]);
        }
        assert!(
            (400..3_600).contains(&refused),
            "rounding goes both ways: {refused} of 4,000 refused"
        );
    }

    /// Given 60,000 unit right tets whose mid-edge nodes are each moved by up to half an edge along each axis (a fixed
    /// seed); when `rumi_validate::folded` reads each for a displacement, for frequencies and for the stress at the
    /// nodes; then it finds an element folded exactly when the code of that solve refuses it: the stiffness, the loads
    /// and the stress at the centroid, with them the mass matrix, or the stress at the nodes. Every point of their rules
    /// is the only one refused in some tet, so a point that the check does not read fails here.
    /// oracle: property the mesh step refuses exactly the elements a solver refuses (ADR-0099)
    #[test]
    fn the_fold_check_reads_every_point_a_solve_reads() {
        let corners = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        let displacement = [DEGREE_2.points, DEGREE_3.points].concat();
        let nodes: Vec<[f64; 4]> = (0..10).map(node_point).collect();
        let solves = [
            (SolveFor::Displacement, displacement.clone()),
            (
                SolveFor::Frequency,
                [&displacement[..], DEGREE_5.points].concat(),
            ),
            (
                SolveFor::NodalStress,
                [&displacement[..], &nodes[..]].concat(),
            ),
        ];
        let mut alone: Vec<Vec<usize>> = solves.iter().map(|(_, p)| vec![0; p.len()]).collect();
        let mut seed = 1;
        for _ in 0..60_000 {
            let x: [Xyz; 10] = std::array::from_fn(|i| match i {
                0..=3 => corners[i],
                _ => {
                    let [a, b] = EDGES[i - 4];
                    std::array::from_fn(|c| {
                        (corners[a][c] + corners[b][c]) / 2.0
                            + crate::modal::next_uniform(&mut seed) / 2.0
                    })
                }
            });
            let mesh = one_tet(x);
            for (((solve, points), alone), solver_fails) in
                (solves.iter().zip(&mut alone)).zip(solver_refuses(&mesh))
            {
                let refused: Vec<usize> = (0..points.len())
                    .filter(|&k| jacobian_gradients(&x, points[k]).is_none())
                    .collect();
                assert_eq!(
                    folded(&mesh, *solve).is_some(),
                    solver_fails,
                    "{solve:?}, nodes {x:?}: refused at {refused:?} of the rules' points"
                );
                if let [k] = refused[..] {
                    alone[k] += 1;
                }
            }
        }
        // A displacement's points are shown by its own list; the other two add theirs after them.
        let (d, f, n) = (&alone[0], &alone[1][9..], &alone[2][9..]);
        for (what, counts) in [("displacement", &d[..]), ("mass", f), ("nodes", n)] {
            assert!(
                counts.iter().all(|&c| c > 0),
                "{what}: tets refused at each point alone {counts:?}"
            );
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

    /// Oracle: closed form. `∫ xᵃyᵇzᶜ` over the unit tet is `a! b! c! / (a + b + c + 3)!`; the 14-point
    /// rule gets every monomial to degree 5, its weights are positive and sum to the volume 1/6, and it
    /// misses a monomial of degree 6 (so the test would see a rule of higher degree put in its place).
    #[test]
    fn degree_5_rule_integrates_monomials_exactly() {
        let rule = &DEGREE_5;
        assert_eq!(rule.points.len(), 14);
        assert_eq!(rule.weights.len(), 14);
        assert!(rule.weights.iter().all(|w| *w > 0.0));
        let integral = |a: usize, b: usize, c: usize| -> f64 {
            rule.points
                .iter()
                .zip(rule.weights)
                .map(|(p, w)| w * p[1].powi(a as i32) * p[2].powi(b as i32) * p[3].powi(c as i32))
                .sum()
        };
        let exact = |a: usize, b: usize, c: usize| {
            factorial(a) * factorial(b) * factorial(c) / factorial(a + b + c + 3)
        };
        for p in rule.points {
            let sum: f64 = p.iter().sum();
            assert!(
                (sum - 1.0).abs() <= QUADRATURE_REL,
                "point {p:?} sums to {sum}"
            );
        }
        for a in 0..=5 {
            for b in 0..=5 - a {
                for c in 0..=5 - a - b {
                    let (got, want) = (integral(a, b, c), exact(a, b, c));
                    assert!(
                        (got - want).abs() <= QUADRATURE_REL * want,
                        "x^{a} y^{b} z^{c} = {got}, want {want}"
                    );
                }
            }
        }
        let (got, want) = (integral(6, 0, 0), exact(6, 0, 0));
        assert!(
            (got - want).abs() > QUADRATURE_REL * want,
            "the rule is exact for x^6 too: {got}"
        );
    }
}
