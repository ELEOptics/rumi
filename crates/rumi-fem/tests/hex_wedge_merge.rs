//! The merge of row AI's Hex8 and Wedge6 cells (plan #2980, ADR-0058) with the lane's tet-only features:
//! each feature built on tets alone refuses a mesh with hexes or wedges with `Error::NotImplemented` naming
//! itself; stress and reactions are built on them (issue #3406); and the lane's extra nodal forces reach the hexes and wedges of the one elastic solve
//! (`solve_elastic_bonded` with `ElasticOptions`).
//!
//! oracle: closed-form a prismatic bar held by rollers on x = 0, y = 0 and z = 0 and pulled by a force F
//! spread over its x = L end (F/4 at each corner of the one end quad, the consistent load of a uniform
//! traction on a bilinear face) is in uniaxial stress σ = F/A: u_x = F x / (E A), u_y = −ν F y / (E A),
//! u_z = −ν F z / (E A), a linear field every Hex8 and Wedge6 reproduces exactly.

mod common;
#[path = "common/hex.rs"]
mod hex;
mod tolerances;

use std::collections::BTreeMap;

use rumi_core::{
    Acceleration, BodyForce, Conductivity, Cte, Density, Force, HeatGeneration, HeatTransferCoeff,
    Length, Point3, Ratio, StiffnessPerArea, Stress, Temperature,
};
use rumi_fem::{
    Bond, BondLayer, ConductivityTensor, ElasticMaterial, ElasticOptions, Error, ExtraLoads,
    GeneralMaterial, Hex8, Joint, Loads, PressureFace, element_stress, element_stress_general,
    inertia_force, joint_heat_flow, nodal_stress, pressure_load, reactions, reactions_bonded,
    reactions_general, reactions_with, solve_conduction_general, solve_conduction_joined,
    solve_elastic_bonded, solve_elastic_general, solve_modes, stress_at_nodes,
    stress_at_nodes_general,
};
use rumi_mesh::{Axis, Interface, VolumeMesh};
use tolerances::{DISPLACEMENT_REL, FORCE_REL, STRESS_REL};

/// Young's modulus, in Pa: aluminium-like.
const E_PA: f64 = 70e9;
/// Poisson's ratio.
const NU: f64 = 0.3;
/// The bar's cells along x, y and z.
const CELLS: [usize; 3] = [2, 1, 1];
/// The bar's size, in mm: 20 long, a 10 × 10 section.
const SIZE_MM: [f64; 3] = [20.0, 10.0, 10.0];
/// The pull at the x = L end, in N (σ = 1e7 Pa on the 1e-4 m² section).
const PULL_N: f64 = 1000.0;
/// Reference and nodal temperature, in K: no thermal strain.
const T_REF: f64 = 293.15;

fn material() -> ElasticMaterial {
    ElasticMaterial {
        e: Stress::new(E_PA),
        nu: Ratio::new(NU),
        alpha: Cte::new(23e-6),
    }
}

/// One hex and two wedges: the two meshes a refusal is checked on.
fn meshes() -> [(&'static str, VolumeMesh); 2] {
    [
        ("hex", hex::brick(CELLS, SIZE_MM, None)),
        ("wedge", hex::wedge_column(CELLS, SIZE_MM, None)),
    ]
}

fn cells(mesh: &VolumeMesh) -> usize {
    mesh.tets.len() + mesh.hexes.len() + mesh.wedges.len()
}

/// Asserts `result` is `Error::NotImplemented` naming `feature` and "hexes or wedges".
fn assert_refused<T: std::fmt::Debug>(kind: &str, feature: &str, result: Result<T, Error>) {
    match result {
        Err(Error::NotImplemented { what }) => {
            println!("{kind}: {feature}: refused: {what}");
            assert!(
                what.contains(feature) && what.contains("hexes or wedges"),
                "{kind}: {feature}: the refusal names something else: {what}"
            );
        }
        other => panic!("{kind}: {feature}: expected NotImplemented, got {other:?}"),
    }
}

/// An interface with one pair, enough to make a joint or a bond list non-empty.
fn one_pair() -> Interface {
    Interface {
        a: "a".into(),
        b: "b".into(),
        a_side: vec![[0, 1, 2]],
        b_side: vec![[0, 1, 2]],
        first: 0,
        ..Default::default()
    }
}

/// `(temperature, body_force)` per node: T = T_REF everywhere, no body force.
fn rest(mesh: &VolumeMesh) -> (Vec<Temperature>, Vec<[BodyForce; 3]>) {
    let n = mesh.nodes.len();
    (
        vec![Temperature::new(T_REF); n],
        vec![[BodyForce::new(0.0); 3]; n],
    )
}

#[test]
fn general_material_refuses_hexes_and_wedges() {
    let general = GeneralMaterial::isotropic(material());
    for (kind, mesh) in meshes() {
        let (temperature, body_force) = rest(&mesh);
        let loads = Loads {
            temperature: &temperature,
            t_ref: Temperature::new(T_REF),
            body_force: &body_force,
        };
        let per_cell = vec![&general; cells(&mesh)];
        let u = vec![[Length::new(0.0); 3]; mesh.nodes.len()];
        let extra = ExtraLoads::default();
        let feature = "a general material";
        assert_refused(
            kind,
            feature,
            solve_elastic_general(&mesh, &per_cell, &loads, &extra, &[]),
        );
        assert_refused(
            kind,
            feature,
            reactions_general(&mesh, &per_cell, &loads, &extra, &u),
        );
        assert_refused(
            kind,
            feature,
            element_stress_general(&mesh, &per_cell, &loads, &u),
        );
        assert_refused(
            kind,
            feature,
            stress_at_nodes_general(&mesh, &per_cell, &loads, &u),
        );
    }
}

#[test]
fn conductivity_tensor_refuses_hexes_and_wedges() {
    let tensor = ConductivityTensor::isotropic(Conductivity::new(100.0));
    for (kind, mesh) in meshes() {
        let per_cell = vec![&tensor; cells(&mesh)];
        let source = vec![HeatGeneration::new(0.0); mesh.nodes.len()];
        let fixed = BTreeMap::from([(0, Temperature::new(T_REF))]);
        assert_refused(
            kind,
            "a conductivity tensor",
            solve_conduction_general(&mesh, &per_cell, &source, &fixed, &[], &[]),
        );
    }
}

#[test]
fn joint_refuses_hexes_and_wedges() {
    let pairs = one_pair();
    let joint = Joint {
        pairs: &pairs,
        h: HeatTransferCoeff::new(1e3),
    };
    for (kind, mesh) in meshes() {
        let k = vec![Conductivity::new(100.0); cells(&mesh)];
        let source = vec![HeatGeneration::new(0.0); mesh.nodes.len()];
        let fixed = BTreeMap::from([(0, Temperature::new(T_REF))]);
        assert_refused(
            kind,
            "a joint",
            solve_conduction_joined(&mesh, &k, &source, &fixed, &[], &[], &[joint]),
        );
        let temperature = vec![Temperature::new(T_REF); mesh.nodes.len()];
        assert_refused(
            kind,
            "a joint",
            joint_heat_flow(&mesh, &joint, &temperature),
        );
    }
}

#[test]
fn bond_refuses_hexes_and_wedges() {
    let pairs = one_pair();
    let bond = Bond {
        pairs: &pairs,
        layer: BondLayer {
            k_n: StiffnessPerArea::new(1e12),
            k_s: StiffnessPerArea::new(1e11),
            thickness: Length::new(0.1),
            alpha: Cte::new(0.0),
        },
    };
    for (kind, mesh) in meshes() {
        let (temperature, body_force) = rest(&mesh);
        let loads = Loads {
            temperature: &temperature,
            t_ref: Temperature::new(T_REF),
            body_force: &body_force,
        };
        let m = vec![material(); cells(&mesh)];
        assert_refused(
            kind,
            "a bond",
            solve_elastic_bonded(
                &mesh,
                &m,
                &loads,
                &ExtraLoads::default(),
                &[bond],
                &[],
                &ElasticOptions::default(),
            ),
        );
    }
}

#[test]
fn reactions_bonded_refuses_hexes_and_wedges() {
    let pairs = one_pair();
    let bond = Bond {
        pairs: &pairs,
        layer: BondLayer {
            k_n: StiffnessPerArea::new(1e12),
            k_s: StiffnessPerArea::new(1e11),
            thickness: Length::new(0.1),
            alpha: Cte::new(0.0),
        },
    };
    for (kind, mesh) in meshes() {
        let (temperature, body_force) = rest(&mesh);
        let loads = Loads {
            temperature: &temperature,
            t_ref: Temperature::new(T_REF),
            body_force: &body_force,
        };
        let m = vec![material(); cells(&mesh)];
        let u = vec![[Length::new(0.0); 3]; mesh.nodes.len()];
        assert_refused(
            kind,
            "reactions",
            reactions_bonded(&mesh, &m, &loads, &ExtraLoads::default(), &[bond], &u),
        );
    }
}

/// The pulled bar of the header: the nodal forces, and the displacement of its solve.
fn pulled_bar(mesh: &VolumeMesh) -> (Vec<[Force; 3]>, Vec<[Length; 3]>) {
    let (temperature, body_force) = rest(mesh);
    let loads = Loads {
        temperature: &temperature,
        t_ref: Temperature::new(T_REF),
        body_force: &body_force,
    };
    let mut fixed = Vec::new();
    let mut force = vec![[Force::new(0.0); 3]; mesh.nodes.len()];
    for k in 0..=CELLS[2] {
        for j in 0..=CELLS[1] {
            for i in 0..=CELLS[0] {
                let node = hex::node(CELLS, i, j, k);
                for (on, axis) in [(i, Axis::X), (j, Axis::Y), (k, Axis::Z)] {
                    if on == 0 {
                        fixed.push((node, axis, Length::new(0.0)));
                    }
                }
                if i == CELLS[0] {
                    force[node][0] = Force::new(PULL_N / 4.0);
                }
            }
        }
    }
    let extra = ExtraLoads {
        nodal_force: &force,
        tet_body_force: &[],
    };
    let m = vec![material(); cells(mesh)];
    let u = solve_elastic_bonded(
        mesh,
        &m,
        &loads,
        &extra,
        &[],
        &fixed,
        &ElasticOptions::default(),
    )
    .expect("solve");
    (force, u)
}

/// Asserts `got` is the uniaxial stress `[sigma, 0, 0, 0, 0, 0]` Pa.
fn assert_uniaxial(got: [Stress; 6], sigma: f64, what: &str) {
    for (c, s) in got.into_iter().enumerate() {
        let want = if c == 0 { sigma } else { 0.0 };
        assert!(
            (s.value() - want).abs() <= STRESS_REL * sigma,
            "{what}: component {c} is {:e} Pa, want {want:e} Pa",
            s.value()
        );
    }
}

#[test]
fn a_pulled_bar_has_f_over_a_in_every_cell_and_node() {
    let sigma = PULL_N / (SIZE_MM[1] * SIZE_MM[2] * 1e-6);
    for (kind, mesh) in meshes() {
        let (temperature, body_force) = rest(&mesh);
        let loads = Loads {
            temperature: &temperature,
            t_ref: Temperature::new(T_REF),
            body_force: &body_force,
        };
        let m = vec![material(); cells(&mesh)];
        let (_, u) = pulled_bar(&mesh);
        let element = element_stress(&mesh, &m, &loads, &u).expect("element stress");
        assert_eq!(element.len(), cells(&mesh), "{kind}: one stress per cell");
        for (e, s) in element.iter().enumerate() {
            assert_uniaxial(*s, sigma, &format!("{kind} cell {e}"));
        }
        for (name, got) in [
            ("nodal_stress", nodal_stress(&mesh, &element)),
            ("stress_at_nodes", stress_at_nodes(&mesh, &m, &loads, &u)),
        ] {
            let got = got.expect(name);
            let nodes = &got["block"];
            assert_eq!(nodes.len(), mesh.nodes.len(), "{kind}: {name}: every node");
            for &(n, s) in nodes {
                assert_uniaxial(s, sigma, &format!("{kind} {name} node {n}"));
            }
        }
    }
}

#[test]
fn reactions_balance_the_pull() {
    for (kind, mesh) in meshes() {
        let (temperature, body_force) = rest(&mesh);
        let loads = Loads {
            temperature: &temperature,
            t_ref: Temperature::new(T_REF),
            body_force: &body_force,
        };
        let m = vec![material(); cells(&mesh)];
        let (force, u) = pulled_bar(&mesh);
        let extra = ExtraLoads {
            nodal_force: &force,
            tet_body_force: &[],
        };
        let r = reactions_with(&mesh, &m, &loads, &extra, &u).expect("reactions");
        // F / 4 at each corner of the x = 0 end quad, against the pull; nothing anywhere else.
        for (n, rn) in r.iter().enumerate() {
            let held = common::xyz(&mesh, n)[0] == 0.0;
            let want = [if held { -PULL_N / 4.0 } else { 0.0 }, 0.0, 0.0];
            for (got, want) in rn.iter().zip(want) {
                assert!(
                    (got.value() - want).abs() <= FORCE_REL * PULL_N,
                    "{kind} node {n}: reaction {:e} N, want {want:e} N",
                    got.value()
                );
            }
        }
        // `reactions` has no nodal force in f: K u, the pull itself at the loaded end.
        let bare = reactions(&mesh, &m, &loads, &u).expect("reactions");
        for (n, (b, f)) in bare.iter().zip(&force).enumerate() {
            let want = r[n][0].value() + f[0].value();
            assert!(
                (b[0].value() - want).abs() <= FORCE_REL * PULL_N,
                "{kind} node {n}: K u is {:e} N, want {want:e} N",
                b[0].value()
            );
        }
    }
}

/// A Tet10 beside the bar, both heated alike and held still: every cell and node has the same hydrostatic
/// stress −E α ΔT / (1 − 2ν), the hexes' and wedges' from their centroids and the tet's at its nodes.
#[test]
fn stress_at_nodes_reads_hexes_and_wedges_beside_tet10() {
    const DT: f64 = 10.0;
    let sigma = -E_PA * material().alpha.value() * DT / (1.0 - 2.0 * NU);
    for (kind, mut mesh) in meshes() {
        let first = mesh.nodes.len();
        let corners = [
            [30.0, 0.0, 0.0],
            [31.0, 0.0, 0.0],
            [30.0, 1.0, 0.0],
            [30.0, 0.0, 1.0],
        ];
        let edges = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];
        let mids = edges.map(|[a, b]: [usize; 2]| {
            std::array::from_fn(|c| 0.5 * (corners[a][c] + corners[b][c]))
        });
        for [x, y, z] in corners.into_iter().chain(mids) {
            mesh.nodes.push(Point3 {
                x: Length::new(x),
                y: Length::new(y),
                z: Length::new(z),
            });
        }
        mesh.tets.push(std::array::from_fn(|i| first + i));
        mesh.tet_mids.push(std::array::from_fn(|i| first + 4 + i));
        mesh.regions.insert(0, "tet".into());
        let n = mesh.nodes.len();
        let temperature = vec![Temperature::new(T_REF + DT); n];
        let body_force = vec![[BodyForce::new(0.0); 3]; n];
        let loads = Loads {
            temperature: &temperature,
            t_ref: Temperature::new(T_REF),
            body_force: &body_force,
        };
        let m = vec![material(); cells(&mesh)];
        let u = vec![[Length::new(0.0); 3]; n];
        let got = stress_at_nodes(&mesh, &m, &loads, &u).expect("stress at nodes");
        assert_eq!(got["tet"].len(), 10, "{kind}");
        assert_eq!(got["block"].len(), first, "{kind}");
        for (region, nodes) in &got {
            for &(node, s) in nodes {
                for (c, s) in s.into_iter().enumerate() {
                    let want = if c < 3 { sigma } else { 0.0 };
                    assert!(
                        (s.value() - want).abs() <= STRESS_REL * sigma.abs(),
                        "{kind} {region} node {node} σ[{c}] = {:e} Pa, want {want:e} Pa",
                        s.value()
                    );
                }
            }
        }
    }
}

#[test]
fn mass_and_modes_refuse_hexes_and_wedges() {
    for (kind, mesh) in meshes() {
        let density = vec![Density::new(2700.0); cells(&mesh)];
        let acceleration = vec![[Acceleration::new(1.0); 3]; mesh.nodes.len()];
        assert_refused(
            kind,
            "a mass matrix",
            inertia_force(&mesh, &density, &acceleration),
        );
        let m = vec![material(); cells(&mesh)];
        assert_refused(kind, "modes", solve_modes(&mesh, &m, &density, &[], 1));
    }
}

/// A per-tet body force on a mesh that also has hexes or wedges: the hexes and wedges would take none of
/// it, so the solve refuses rather than load the tets alone. One tet on the brick's first corner (it overlaps
/// the first cell; the refusal comes before any assembly) makes the list's tet length valid.
#[test]
fn tet_body_force_refuses_hexes_and_wedges() {
    for (kind, mut mesh) in meshes() {
        let corner = |i, j, k| hex::node(CELLS, i, j, k);
        mesh.tets.push([
            corner(0, 0, 0),
            corner(1, 0, 0),
            corner(0, 1, 0),
            corner(0, 0, 1),
        ]);
        mesh.regions.insert(0, "block".into());
        let (temperature, body_force) = rest(&mesh);
        let loads = Loads {
            temperature: &temperature,
            t_ref: Temperature::new(T_REF),
            body_force: &body_force,
        };
        let m = vec![material(); cells(&mesh)];
        let weight = vec![[
            BodyForce::new(0.0),
            BodyForce::new(0.0),
            BodyForce::new(-2.65e4),
        ]];
        let extra = ExtraLoads {
            nodal_force: &[],
            tet_body_force: &weight,
        };
        let fixed: Vec<_> = (0..mesh.nodes.len())
            .flat_map(|i| [Axis::X, Axis::Y, Axis::Z].map(|a| (i, a, Length::new(0.0))))
            .collect();
        assert_refused(
            kind,
            "a per-tet body force",
            solve_elastic_bonded(
                &mesh,
                &m,
                &loads,
                &extra,
                &[],
                &fixed,
                &ElasticOptions::default(),
            ),
        );
    }
}

#[test]
fn pressure_face_refuses_hexes_and_wedges() {
    for (kind, mesh) in meshes() {
        let face = PressureFace {
            triangles: vec![[0, 1, 2]],
            p: Stress::new(1e5),
        };
        assert_refused(kind, "a pressure face", pressure_load(&mesh, &[face]));
    }
}

/// The lane's extra nodal forces reach the hexes and wedges of the one elastic solve, under both Hex8
/// formulations: the uniaxial bar of the header, to round-off.
#[test]
fn extra_nodal_force_pulls_hex_and_wedge_bar() {
    let area_m2 = SIZE_MM[1] * SIZE_MM[2] * 1e-6;
    let strain = PULL_N / (E_PA * area_m2);
    let mut incompatible = ElasticOptions::default();
    incompatible.hex8 = Hex8::Incompatible;
    for (kind, mesh) in meshes() {
        for options in [ElasticOptions::default(), incompatible] {
            let n = mesh.nodes.len();
            let (temperature, body_force) = rest(&mesh);
            let loads = Loads {
                temperature: &temperature,
                t_ref: Temperature::new(T_REF),
                body_force: &body_force,
            };
            let at = |i: usize| common::xyz(&mesh, i);
            // Rollers on the grid planes i = 0, j = 0 and k = 0; the pull on the plane i = CELLS[0].
            let mut fixed = Vec::new();
            let mut force = vec![[Force::new(0.0); 3]; n];
            for k in 0..=CELLS[2] {
                for j in 0..=CELLS[1] {
                    for i in 0..=CELLS[0] {
                        let node = hex::node(CELLS, i, j, k);
                        for (on, axis) in [(i, Axis::X), (j, Axis::Y), (k, Axis::Z)] {
                            if on == 0 {
                                fixed.push((node, axis, Length::new(0.0)));
                            }
                        }
                        if i == CELLS[0] {
                            // The end is one quad (one cell across y and z): a quarter of the pull at
                            // each corner.
                            force[node][0] = Force::new(PULL_N / 4.0);
                        }
                    }
                }
            }
            let extra = ExtraLoads {
                nodal_force: &force,
                tet_body_force: &[],
            };
            let m = vec![material(); cells(&mesh)];
            let u = solve_elastic_bonded(&mesh, &m, &loads, &extra, &[], &fixed, &options)
                .expect("solve");
            let exact = |x: [f64; 3]| [strain * x[0], -NU * strain * x[1], -NU * strain * x[2]];
            let scale = strain * SIZE_MM[0];
            let mut worst: f64 = 0.0;
            for (i, ui) in u.iter().enumerate() {
                for (got, want) in ui.iter().zip(exact(at(i))) {
                    worst = worst.max((got.value() - want).abs());
                }
            }
            println!(
                "{kind} {:?}: tip u_x {:.6e} mm (exact {:.6e}), worst |u − exact| / u_tip {:.3e}",
                options.hex8,
                u[hex::node(CELLS, CELLS[0], 0, 0)][0].value(),
                scale,
                worst / scale
            );
            assert!(
                worst <= DISPLACEMENT_REL * scale,
                "{kind} {:?}: |u − exact| {worst:e} mm against u_tip {scale:e} mm",
                options.hex8
            );
        }
    }
}
