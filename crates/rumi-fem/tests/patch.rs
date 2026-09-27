//! Patch test (plan #4, #12): Tet4 conduction recovers a linear temperature exactly, and the reaction
//! at the fixed faces is the heat flow Q = k·A·ΔT/L.

mod tolerances;

use std::collections::BTreeMap;

use rumi_core::{Conductivity, Length, Point3, Temperature};
use rumi_fem::solve_conduction;
use rumi_mesh::VolumeMesh;
use rumi_predicates::{Orientation, orient3d};

/// Cells per side of the cube.
const N: usize = 2;
/// Cube side, in mm.
const SIDE_MM: f64 = 20.0;

fn node(i: usize, j: usize, k: usize) -> usize {
    (k * (N + 1) + j) * (N + 1) + i
}

/// A cube of N³ cells, each split into the 6 Kuhn tets along its (0,0,0)-(1,1,1) diagonal
/// (conforming, since every cell is split the same way). Tets are reordered to be positive.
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
    let axes = [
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
                for perm in axes {
                    let mut c = [i, j, k];
                    let mut tet = [node(c[0], c[1], c[2]); 4];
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

#[test]
fn linear_temperature_and_heat_flow() {
    let mesh = cube();
    let (t0, t1) = (300.0, 400.0);
    let k = 2.0;
    let linear = |z: f64| t0 + (t1 - t0) * z / SIDE_MM;

    // Fix both z faces to the linear field; the mid-plane nodes are free.
    let fixed: BTreeMap<usize, Temperature> = (0..mesh.nodes.len())
        .filter(|&n| [0, N].contains(&(n / ((N + 1) * (N + 1)))))
        .map(|n| (n, Temperature::new(linear(mesh.nodes[n].z.value()))))
        .collect();

    let sol = solve_conduction(&mesh, Conductivity::new(k), &fixed).expect("solve");

    assert_eq!(sol.temperature.len(), mesh.nodes.len());
    for (n, (t, p)) in sol.temperature.iter().zip(&mesh.nodes).enumerate() {
        let want = linear(p.z.value());
        assert!(
            (t.value() - want).abs() <= tolerances::TEMPERATURE_K,
            "node {n}: T = {} K, want {want} K",
            t.value()
        );
    }

    // Q = k A dT / L with A and L in m. Heat enters at the hot face and leaves at the cold one.
    let side_m = Length::new(SIDE_MM).m();
    let want_q = k * side_m * side_m * (t1 - t0) / side_m;
    let q = |plane: usize| -> f64 {
        sol.reaction
            .iter()
            .filter(|&(&n, _)| n / ((N + 1) * (N + 1)) == plane)
            .map(|(_, r)| r.value())
            .sum()
    };
    let (q_cold, q_hot) = (q(0), q(N));
    assert!(
        (q_hot - want_q).abs() <= tolerances::HEAT_FLOW_REL * want_q,
        "hot face: Q = {q_hot} W, want {want_q} W"
    );
    assert!(
        (q_cold + want_q).abs() <= tolerances::HEAT_FLOW_REL * want_q,
        "cold face: Q = {q_cold} W, want -{want_q} W"
    );
    assert_eq!(sol.reaction.len(), fixed.len());
}
