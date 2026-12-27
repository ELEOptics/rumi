//! Patch test (plan #4, #12): Tet4 conduction recovers a linear temperature exactly, and the reaction
//! at the fixed faces is the heat flow Q = k·A·ΔT/L.
//!
//! oracle: closed-form a linear temperature lies in the span of the linear tetrahedron, so every node holds it to
//! round-off (Irons' patch test), and one-dimensional conduction gives Q; property the reactions balance the source

mod tolerances;

use std::collections::BTreeMap;

use rumi_core::{Conductivity, HeatGeneration, Length, Point3, Temperature};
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
        ..Default::default()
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

    let sol = solve_conduction(
        &mesh,
        &vec![Conductivity::new(k); mesh.tets.len()],
        &vec![HeatGeneration::default(); mesh.nodes.len()],
        &fixed,
    )
    .expect("solve");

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

/// Whether node `n` of [`cube`] is on its boundary.
fn on_boundary(n: usize) -> bool {
    let ijk = [
        n % (N + 1),
        (n / (N + 1)) % (N + 1),
        n / ((N + 1) * (N + 1)),
    ];
    ijk.iter().any(|c| [0, N].contains(c))
}

/// A uniform source q in a cube held at one temperature on its whole boundary: the heat generated, q·V,
/// leaves through the boundary, so the reactions (heat flow into the body) sum to −q·V.
#[test]
fn uniform_source_total_reaction() {
    let mesh = cube();
    let q = 1e6;
    let fixed: BTreeMap<usize, Temperature> = (0..mesh.nodes.len())
        .filter(|&n| on_boundary(n))
        .map(|n| (n, Temperature::new(300.0)))
        .collect();
    let source = vec![HeatGeneration::new(q); mesh.nodes.len()];

    let sol = solve_conduction(
        &mesh,
        &vec![Conductivity::new(2.0); mesh.tets.len()],
        &source,
        &fixed,
    )
    .expect("solve");

    let side_m = Length::new(SIDE_MM).m();
    let want = -q * side_m.powi(3);
    let total: f64 = sol.reaction.values().map(|r| r.value()).sum();
    assert!(
        (total - want).abs() <= tolerances::HEAT_FLOW_REL * want.abs(),
        "total reaction {total} W, want {want} W"
    );
}

/// The source load is consistent (`∫ N_i q_h dV`, q_h linear per tet), not lumped. With every node fixed
/// at 0 K the reactions are minus the load vector, and its first moment in z, Σ_n f_n z_n = ∫ q_h z dV, is
/// exact for a consistent load: for q = c·z it is c·A·L³/3. A lumped load (V/4 per corner) misses it.
#[test]
fn linear_source_is_consistent() {
    let mesh = cube();
    let c = 1e8; // W/m⁴
    let z_m = |n: usize| mesh.nodes[n].z.m();
    let fixed: BTreeMap<usize, Temperature> = (0..mesh.nodes.len())
        .map(|n| (n, Temperature::new(0.0)))
        .collect();
    let source: Vec<HeatGeneration> = (0..mesh.nodes.len())
        .map(|n| HeatGeneration::new(c * z_m(n)))
        .collect();

    let sol = solve_conduction(
        &mesh,
        &vec![Conductivity::new(2.0); mesh.tets.len()],
        &source,
        &fixed,
    )
    .expect("solve");

    let side_m = Length::new(SIDE_MM).m();
    let want = -c * side_m.powi(5) / 3.0;
    let moment: f64 = sol.reaction.iter().map(|(&n, r)| r.value() * z_m(n)).sum();
    assert!(
        (moment - want).abs() <= tolerances::HEAT_FLOW_REL * want.abs(),
        "z-moment of the reactions {moment} W·m, want {want} W·m"
    );
}

/// Two materials in series (plan #60, #66): the lower layer of cells (z < SIDE/2) has k₁, the upper k₂, with
/// T₀ fixed on z = 0 and T₁ on z = SIDE. Equal heat flux through both layers of equal thickness gives
/// k₁(T_i − T₀) = k₂(T₁ − T_i), so the shared face sits at T_i = (k₁T₀ + k₂T₁)/(k₁ + k₂). The field is
/// linear in each layer, so Tet4 reproduces it exactly and only roundoff remains.
#[test]
fn series_layers_interface_temperature() {
    let mesh = cube();
    let (t0, t1) = (300.0, 400.0);
    let (k1, k2) = (2.0, 150.0);
    let k: Vec<Conductivity> = mesh
        .tets
        .iter()
        .map(|t| {
            let z = t.iter().map(|&n| mesh.nodes[n].z.value()).sum::<f64>() / 4.0;
            Conductivity::new(if z < SIDE_MM / 2.0 { k1 } else { k2 })
        })
        .collect();
    let plane = |n: usize| n / ((N + 1) * (N + 1));
    let fixed: BTreeMap<usize, Temperature> = (0..mesh.nodes.len())
        .filter_map(|n| match plane(n) {
            0 => Some((n, Temperature::new(t0))),
            p if p == N => Some((n, Temperature::new(t1))),
            _ => None,
        })
        .collect();

    let sol = solve_conduction(
        &mesh,
        &k,
        &vec![HeatGeneration::default(); mesh.nodes.len()],
        &fixed,
    )
    .expect("solve");

    let want = (k1 * t0 + k2 * t1) / (k1 + k2);
    for n in (0..mesh.nodes.len()).filter(|&n| plane(n) == N / 2) {
        let t = sol.temperature[n].value();
        assert!(
            (t - want).abs() <= tolerances::TEMPERATURE_K,
            "interface node {n}: T = {t} K, want {want} K"
        );
    }
}
