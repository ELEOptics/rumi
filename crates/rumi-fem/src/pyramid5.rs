//! Linear pyramid (Pyramid5) kernels, in SI: coordinates in m (ADR-0106).
//!
//! Node order is VTK_PYRAMID (`CONVENTIONS.md`): the base 0..3 counter-clockwise seen from the apex, then
//! the apex 4. The element is the Hex8 whose four top nodes are the apex, its top four shape functions
//! summed, so it lives on the hex's reference cube `[-1, 1]³` and takes the hex's 2×2×2 rule. It is linear
//! on each triangular side, as a tet is, and bilinear on the base, as a hex is. CalculiX solves the same
//! element as a `C3D8` with the apex listed four times.

use crate::hex8;

/// The five shape functions at reference point `r`: the hex's four base ones, then its top four summed.
pub(crate) fn shape(r: [f64; 3]) -> [f64; 5] {
    let n = hex8::shape(r);
    [n[0], n[1], n[2], n[3], n[4..].iter().sum()]
}

/// `∂N_i/∂(ξ, η, ζ)` at `r`: the gradients in the reference cube.
pub(crate) fn shape_ref_gradients(r: [f64; 3]) -> [[f64; 3]; 5] {
    let d = hex8::shape_ref_gradients(r);
    let apex = std::array::from_fn(|c| d[4..].iter().map(|g| g[c]).sum());
    [d[0], d[1], d[2], d[3], apex]
}

#[cfg(test)]
mod tests {
    //! oracle: closed-form a linear T is in the span of the hex, the pyramid and the tet and continuous
    //! across their shared faces; a pyramid's volume is a third of base times height; property MMS observed
    //! order, O(h²) in L2 and O(h) in the H1 seminorm (Brenner and Scott, ch. 4–5; R9's bar).
    use std::collections::BTreeMap;
    use std::f64::consts::PI;

    use rumi_core::{Conductivity, HeatGeneration, Length, Point3, Temperature};
    use rumi_mesh::VolumeMesh;

    use crate::tet4::Xyz;
    use crate::{Error, hex8, solve_conduction, tolerances};

    fn point(p: Xyz) -> Point3 {
        Point3 {
            x: Length::new(p[0]),
            y: Length::new(p[1]),
            z: Length::new(p[2]),
        }
    }

    fn xyz(mesh: &VolumeMesh, n: usize) -> Xyz {
        let p = mesh.nodes[n];
        [p.x.value(), p.y.value(), p.z.value()]
    }

    /// The cube's side, in mm.
    const SIDE_MM: f64 = 10.0;

    /// A cube of `n`³ cells (`n` even) joined of all three kinds, and its boundary nodes. A cell of even `i`
    /// is a hex. Every other cell has a node at its centre: a face it shares with a hex is a pyramid's base,
    /// every other face two tets. With `wavy`, the interior grid nodes are moved off the grid.
    fn joined(n: usize, wavy: bool) -> (VolumeMesh, Vec<usize>) {
        let h = SIDE_MM / n as f64;
        let node = |i: usize, j: usize, k: usize| (k * (n + 1) + j) * (n + 1) + i;
        let mut mesh = VolumeMesh::default();
        let mut boundary = Vec::new();
        for k in 0..=n {
            for j in 0..=n {
                for i in 0..=n {
                    let at = [i, j, k];
                    let mut p = at.map(|c| c as f64 * h);
                    if at.iter().any(|&c| c == 0 || c == n) {
                        boundary.push(node(i, j, k));
                    } else if wavy {
                        let seed = node(i, j, k) as f64;
                        for (a, v) in p.iter_mut().enumerate() {
                            *v += 0.15 * h * (seed * (a as f64 + 1.3)).sin();
                        }
                    }
                    mesh.nodes.push(point(p));
                }
            }
        }
        for k in 0..n {
            for j in 0..n {
                for i in 0..n {
                    let c = |a, b, d| node(i + a, j + b, k + d);
                    let cell = [
                        c(0, 0, 0),
                        c(1, 0, 0),
                        c(1, 1, 0),
                        c(0, 1, 0),
                        c(0, 0, 1),
                        c(1, 0, 1),
                        c(1, 1, 1),
                        c(0, 1, 1),
                    ];
                    if i % 2 == 0 {
                        mesh.hexes.push(cell);
                        continue;
                    }
                    let centre = mesh.nodes.len();
                    mesh.nodes
                        .push(point([i, j, k].map(|c| (c as f64 + 0.5) * h)));
                    // The faces seen from outside, counter-clockwise: -x, +x, -y, +y, -z, +z.
                    let faces = [
                        [0, 4, 7, 3],
                        [1, 2, 6, 5],
                        [0, 1, 5, 4],
                        [3, 7, 6, 2],
                        [0, 3, 2, 1],
                        [4, 5, 6, 7],
                    ];
                    for (f, face) in faces.into_iter().enumerate() {
                        let mut q = face.map(|v| cell[v]);
                        // The x faces inside the cube touch a hex.
                        if f == 0 || (f == 1 && i + 1 < n) {
                            mesh.pyramids.push([q[0], q[3], q[2], q[1], centre]);
                        } else {
                            // Both cells on a face cut it through its lowest node.
                            let low = (0..4).min_by_key(|&v| q[v]).expect("four");
                            q.rotate_left(low);
                            mesh.tets.push([q[0], q[2], q[1], centre]);
                            mesh.tets.push([q[0], q[3], q[2], centre]);
                        }
                    }
                }
            }
        }
        assert!(!mesh.tets.is_empty() && !mesh.hexes.is_empty() && !mesh.pyramids.is_empty());
        (mesh, boundary)
    }

    /// Solve on `mesh` with `field` held on `boundary` and the source `q`, conductivity 1 W/(m·K).
    fn solve(
        mesh: &VolumeMesh,
        boundary: &[usize],
        field: impl Fn(Xyz) -> f64,
        q: impl Fn(Xyz) -> f64,
    ) -> Vec<f64> {
        let fixed: BTreeMap<usize, Temperature> = boundary
            .iter()
            .map(|&i| (i, Temperature::new(field(xyz(mesh, i)))))
            .collect();
        let source: Vec<HeatGeneration> = (0..mesh.nodes.len())
            .map(|i| HeatGeneration::new(q(xyz(mesh, i))))
            .collect();
        let k = vec![Conductivity::new(1.0); mesh.cell_count()];
        solve_conduction(mesh, &k, &source, &fixed)
            .expect("solve")
            .temperature
            .iter()
            .map(|t| t.value())
            .collect()
    }

    #[test]
    fn a_linear_t_is_exact_on_hexes_pyramids_and_tets_joined() {
        let linear = |p: Xyz| 300.0 + 2.0 * p[0] - 3.0 * p[1] + 1.5 * p[2];
        for wavy in [false, true] {
            let (mesh, boundary) = joined(4, wavy);
            let t = solve(&mesh, &boundary, linear, |_| 0.0);
            for (i, t) in t.iter().enumerate() {
                let want = linear(xyz(&mesh, i));
                assert!(
                    (t - want).abs() <= tolerances::TEMPERATURE_K,
                    "wavy {wavy}, node {i}: T = {t} K, want {want} K"
                );
            }
        }
    }

    /// Given one pyramid on a 2 × 3 mm base with its apex 4 mm above, off the middle; then the reactions to
    /// a uniform source sum to `-q A h / 3`, and with the apex 100 K over the base the heat entering there is
    /// `k ΔT A / (3 h)`, since `N_apex = z / h` and so `∫ |∇N_apex|² dV = V / h²`.
    #[test]
    fn a_pyramid_holds_a_third_of_base_times_height() {
        let mesh = VolumeMesh {
            nodes: [
                [0.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [2.0, 3.0, 0.0],
                [0.0, 3.0, 0.0],
                [1.7, 0.5, 4.0],
            ]
            .map(point)
            .to_vec(),
            pyramids: vec![[0, 1, 2, 3, 4]],
            ..Default::default()
        };
        let (area_m2, height_m) = (6e-6, 4e-3);
        let (k, q, t0, t1) = (2.0, 1e6, 300.0, 400.0);
        let base: BTreeMap<usize, Temperature> =
            (0..4).map(|n| (n, Temperature::new(t0))).collect();
        let solve = |fixed: &BTreeMap<usize, Temperature>, q: f64| {
            solve_conduction(
                &mesh,
                &[Conductivity::new(k)],
                &[HeatGeneration::new(q); 5],
                fixed,
            )
            .expect("solve")
        };
        let sum: f64 = solve(&base, q).reaction.values().map(|r| r.value()).sum();
        let want = -q * area_m2 * height_m / 3.0;
        assert!(
            (sum - want).abs() <= tolerances::HEAT_FLOW_REL * want.abs(),
            "reactions sum to {sum} W, want {want} W"
        );
        let mut all = base;
        all.insert(4, Temperature::new(t1));
        let got = solve(&all, 0.0).reaction[&4].value();
        let want = k * (t1 - t0) * area_m2 / (3.0 * height_m);
        assert!(
            (got - want).abs() <= tolerances::HEAT_FLOW_REL * want,
            "apex flow {got} W, want {want} W"
        );
    }

    #[test]
    fn a_pyramid_on_a_mid_edge_node_is_an_error() {
        let mut mesh = crate::promote_tet10(crate::one_tet());
        // Node 4 is the tet's first mid-edge node.
        mesh.pyramids.push([0, 1, 2, 3, 4]);
        let source = vec![HeatGeneration::default(); mesh.nodes.len()];
        let fixed = BTreeMap::from([(0, Temperature::new(300.0))]);
        assert_eq!(
            solve_conduction(&mesh, &[Conductivity::new(1.0); 2], &source, &fixed),
            Err(Error::MidNodeInCell { node: 4 })
        );
    }

    /// Wavenumber of the manufactured field in 1/mm and its offset in rad, so no face sits at T0.
    const WAVE: f64 = PI / 20.0;
    const PHASE: f64 = PI / 6.0;
    const T0: f64 = 300.0;
    const AMPLITUDE: f64 = 50.0;

    fn exact(p: Xyz) -> f64 {
        T0 + AMPLITUDE * p.iter().map(|&v| (WAVE * v + PHASE).sin()).product::<f64>()
    }

    fn exact_grad(p: Xyz) -> Xyz {
        std::array::from_fn(|c| {
            AMPLITUDE
                * WAVE
                * (0..3)
                    .map(|a| {
                        let x = WAVE * p[a] + PHASE;
                        if a == c { x.cos() } else { x.sin() }
                    })
                    .product::<f64>()
        })
    }

    /// The squared L2 and H1-seminorm errors of `t` (coordinates in mm). Every cell is integrated as a hex
    /// with repeated nodes, which spans the pyramid's and the tet's own field, by 3 × 3 × 3 Gauss points.
    fn errors_squared(mesh: &VolumeMesh, t: &[f64]) -> (f64, f64) {
        let g = (0.6_f64).sqrt();
        let rule = [(-g, 5.0 / 9.0), (0.0, 8.0 / 9.0), (g, 5.0 / 9.0)];
        let cells = mesh
            .hexes
            .iter()
            .copied()
            .chain(
                mesh.pyramids
                    .iter()
                    .map(|&[a, b, c, d, e]| [a, b, c, d, e, e, e, e]),
            )
            .chain(
                mesh.tets
                    .iter()
                    .map(|&[a, b, c, d]| [a, b, c, c, d, d, d, d]),
            );
        let (mut l2, mut h1) = (0.0, 0.0);
        for cell in cells {
            let x = cell.map(|n| xyz(mesh, n));
            for (r, wr) in rule {
                for (s, ws) in rule {
                    for (u, wu) in rule {
                        let at = [r, s, u];
                        let n = hex8::shape(at);
                        let (det, dn) =
                            hex8::jacobian_gradients(&x, &hex8::shape_ref_gradients(at))
                                .expect("positive Jacobian");
                        let p: Xyz = std::array::from_fn(|c| (0..8).map(|a| n[a] * x[a][c]).sum());
                        let value: f64 = (0..8).map(|a| n[a] * t[cell[a]]).sum();
                        let grad: Xyz =
                            std::array::from_fn(|c| (0..8).map(|a| dn[a][c] * t[cell[a]]).sum());
                        let dv = wr * ws * wu * det;
                        l2 += dv * (value - exact(p)).powi(2);
                        let want = exact_grad(p);
                        h1 += dv * (0..3).map(|c| (grad[c] - want[c]).powi(2)).sum::<f64>();
                    }
                }
            }
        }
        (l2, h1)
    }

    #[test]
    fn mms_on_the_three_joined_converges() {
        // q = −k∇²T = 3 k WAVE² (T − T0), with WAVE² from mm⁻² to m⁻².
        let source = |p: Xyz| 3.0 * WAVE * WAVE * 1e6 * (exact(p) - T0);
        let errors: Vec<(f64, f64)> = [2, 4, 8]
            .into_iter()
            .map(|n| {
                let (mesh, boundary) = joined(n, false);
                let t = solve(&mesh, &boundary, exact, source);
                let (l2, h1) = errors_squared(&mesh, &t);
                (l2.sqrt(), h1.sqrt())
            })
            .collect();
        for pair in errors.windows(2) {
            let l2 = (pair[0].0 / pair[1].0).log2();
            let h1 = (pair[0].1 / pair[1].1).log2();
            println!("L2 order {l2:.3}, H1 order {h1:.3}");
            assert!(l2 >= tolerances::L2_ORDER_MIN, "L2 order {l2}");
            assert!(h1 >= tolerances::H1_ORDER_MIN, "H1 order {h1}");
        }
    }
}
