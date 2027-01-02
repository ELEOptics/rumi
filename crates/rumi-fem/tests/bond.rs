//! Roadmap row `interface-layers` (R14): the bond layer (ADR-0067).
//!
//! oracle: closed-form a zero-thickness layer of normal stiffness k_n and shear stiffness k_s per unit area
//! between two blocks carries a uniform traction σ by opening σ / k_n and a uniform shear τ by sliding τ / k_s;
//! heated by ΔT with nothing else it grows α t ΔT across its thickness and the blocks (of zero expansion)
//! separate by that with no stress. With ν = 0 in the blocks every field here is linear in each block with a
//! jump on the interface, so Tet4 and Tet10 hold it to round-off.
//! oracle: closed-form Gent and Lindley's apparent modulus of a bonded disc, E_a = E (1 + 2 S²),
//! S = a / (2 t), with 1 / E_a' = 1 / E_a + 1 / K (A. N. Gent and P. B. Lindley, "The compression of bonded
//! rubber blocks", Proc. Instn Mech. Engrs 173 (1959) 111), the helper against hand values; and the
//! idealisation itself: a Tet10 solid disc of the elastomer held between rigid plates (`fixtures/bond/`)
//! against the formula, within `BOND_SOLID_REL`.

mod blocks;
mod tolerances;

use std::collections::BTreeSet;
use std::path::PathBuf;

use rumi_core::{BodyForce, Cte, Force, Length, Ratio, StiffnessPerArea, Stress, Temperature};
use rumi_fem::{
    Bond, BondLayer, Compressibility, ElasticMaterial, ElasticOptions, ExtraLoads, GeneralMaterial,
    Loads, UNFILLED_BETA, apparent_modulus, apparent_modulus_with, element_stress, reactions,
    reactions_bonded, reactions_general, reactions_general_bonded, solve_elastic,
    solve_elastic_bonded, solve_elastic_general, solve_elastic_general_bonded,
};
use rumi_mesh::{Axis, VolumeMesh, split_interface};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};

use blocks::{kuhn_box, promote_tet10};
use tolerances::{BOND_SOLID_REL, DISPLACEMENT_REL, FORCE_REL, HAND_VALUE_REL, STRESS_REL};

/// Two 10 × 10 × 5 mm blocks, `a` (z < 5 mm) under `b`, of 2 × 2 × 2 Kuhn cells; Tet10 when `quadratic`.
fn two_blocks(quadratic: bool) -> VolumeMesh {
    let mut mesh = kuhn_box([2, 2, 2], 5.0);
    mesh.regions = mesh
        .tets
        .iter()
        .map(|t| {
            let z: f64 = t.iter().map(|&n| mesh.nodes[n].z.value()).sum::<f64>() / 4.0;
            if z < 5.0 { "a" } else { "b" }.to_string()
        })
        .collect();
    if quadratic { promote_tet10(mesh) } else { mesh }
}

/// Stiff blocks: E = 1e11 Pa, ν = 0, no expansion.
const BLOCK: ElasticMaterial = ElasticMaterial {
    e: Stress::new(1e11),
    nu: Ratio::new(0.0),
    alpha: Cte::new(0.0),
};

const LAYER: BondLayer = BondLayer {
    k_n: StiffnessPerArea::new(2e12),
    k_s: StiffnessPerArea::new(5e11),
    thickness: Length::new(0.1),
    alpha: Cte::new(2e-4),
};

const AREA_M2: f64 = 1e-4;
const T_REF: f64 = 293.15;

/// The consistent nodal load of a uniform traction `t` (Pa) on the triangles of `tag`: `t A / 3` at each
/// corner of a Tri3, or at each mid-edge node of a straight Tri6 (nothing at its corners).
fn traction(mesh: &VolumeMesh, tag: &str, t: [f64; 3], load: &mut [[f64; 3]]) {
    let tris = &mesh.boundary[tag];
    for (i, tri) in tris.iter().enumerate() {
        let x = tri.map(|n| {
            let p = mesh.nodes[n];
            [p.x.m(), p.y.m(), p.z.m()]
        });
        let u: [f64; 3] = std::array::from_fn(|c| x[1][c] - x[0][c]);
        let v: [f64; 3] = std::array::from_fn(|c| x[2][c] - x[0][c]);
        let w = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let area = 0.5 * w.iter().map(|c| c * c).sum::<f64>().sqrt();
        let nodes = if mesh.tet_mids.is_empty() {
            *tri
        } else {
            mesh.boundary_mids[tag][i]
        };
        for n in nodes {
            for c in 0..3 {
                load[n][c] += t[c] * area / 3.0;
            }
        }
    }
}

/// Every node of `a`'s base held in z, and two of its corners in x and y so nothing turns.
fn base_held(mesh: &VolumeMesh, all: bool) -> Vec<(usize, Axis, Length)> {
    let mut fixed = Vec::new();
    for n in mesh.face_nodes("z0", true) {
        if all {
            fixed.push((n, Axis::X, Length::new(0.0)));
            fixed.push((n, Axis::Y, Length::new(0.0)));
        }
        fixed.push((n, Axis::Z, Length::new(0.0)));
    }
    if !all {
        let at = |x: f64, y: f64| {
            (0..mesh.nodes.len())
                .find(|&n| {
                    let p = mesh.nodes[n];
                    p.x.value() == x && p.y.value() == y && p.z.value() == 0.0
                })
                .expect("a base corner")
        };
        let (o, e) = (at(0.0, 0.0), at(10.0, 0.0));
        fixed.push((o, Axis::X, Length::new(0.0)));
        fixed.push((o, Axis::Y, Length::new(0.0)));
        fixed.push((e, Axis::Y, Length::new(0.0)));
    }
    fixed
}

/// The nodes `region`'s tets use in `mesh`, corners and mid-edge nodes: a node's side of a split interface.
fn region_nodes(mesh: &VolumeMesh, region: &str) -> BTreeSet<usize> {
    let mut nodes = BTreeSet::new();
    for (e, t) in mesh.tets.iter().enumerate() {
        if mesh.regions[e] == region {
            nodes.extend(t);
            nodes.extend(mesh.tet_mids.get(e).into_iter().flatten());
        }
    }
    nodes
}

struct Solved {
    mesh: VolumeMesh,
    /// The nodes of `b`'s tets: side b of the split interface.
    b_nodes: BTreeSet<usize>,
    u: Vec<[Length; 3]>,
    reaction: Vec<[Force; 3]>,
    sigma: Vec<[Stress; 6]>,
}

fn solve(
    quadratic: bool,
    load: impl Fn(&VolumeMesh, &mut [[f64; 3]]),
    t: f64,
    all: bool,
) -> Solved {
    let (mesh, iface) = split_interface(&two_blocks(quadratic), "a", "b").expect("split");
    let n = mesh.nodes.len();
    let mut f = vec![[0.0; 3]; n];
    load(&mesh, &mut f);
    let nodal: Vec<[Force; 3]> = f.iter().map(|c| c.map(Force::new)).collect();
    let temperature = vec![Temperature::new(t); n];
    let body = vec![[BodyForce::new(0.0); 3]; n];
    let loads = Loads {
        temperature: &temperature,
        t_ref: Temperature::new(T_REF),
        body_force: &body,
    };
    let extra = ExtraLoads {
        nodal_force: &nodal,
        tet_body_force: &[],
    };
    let material = vec![BLOCK; mesh.tets.len()];
    let bonds = [Bond {
        pairs: &iface,
        layer: LAYER,
    }];
    let fixed = base_held(&mesh, all);
    let u = solve_elastic_bonded(
        &mesh,
        &material,
        &loads,
        &extra,
        &bonds,
        &fixed,
        &ElasticOptions::default(),
    )
    .expect("solve");
    let reaction =
        reactions_bonded(&mesh, &material, &loads, &extra, &bonds, &u).expect("reactions");
    let sigma = element_stress(&mesh, &material, &loads, &u).expect("stress");
    let b_nodes = region_nodes(&mesh, "b");
    Solved {
        mesh,
        b_nodes,
        u,
        reaction,
        sigma,
    }
}

/// The largest |u − want| over all nodes, relative to `scale` (m).
fn check_u(s: &Solved, scale: f64, want: impl Fn(usize, [f64; 3], bool) -> [f64; 3]) -> f64 {
    let mut worst: f64 = 0.0;
    for (n, p) in s.mesh.nodes.iter().enumerate() {
        let x = [p.x.m(), p.y.m(), p.z.m()];
        let on_b = s.b_nodes.contains(&n);
        let w = want(n, x, on_b);
        for (c, (got, want)) in s.u[n].iter().zip(w).enumerate() {
            let err = (got.m() - want).abs() / scale;
            assert!(
                err <= DISPLACEMENT_REL,
                "node {n} {c}: {} m, want {want} m",
                got.m()
            );
            worst = worst.max(err);
        }
    }
    worst
}

fn pulled(quadratic: bool) {
    let sigma = 1e6;
    let s = solve(
        quadratic,
        |m, f| traction(m, "z1", [0.0, 0.0, sigma], f),
        T_REF,
        false,
    );
    let open = sigma / LAYER.k_n.value();
    let worst = check_u(&s, open, |_, x, on_b| {
        [
            0.0,
            0.0,
            sigma * x[2] / BLOCK.e.value() + if on_b { open } else { 0.0 },
        ]
    });
    // The base carries the pull.
    let base: f64 = s
        .mesh
        .face_nodes("z0", true)
        .iter()
        .map(|&n| s.reaction[n][2].value())
        .sum();
    assert!(
        (base + sigma * AREA_M2).abs() <= FORCE_REL * sigma * AREA_M2,
        "base {base} N"
    );
    println!("pulled (quadratic {quadratic}): opening {open:e} m, worst relative error {worst:e}");
}

fn sheared(quadratic: bool) {
    let tau = 1e6;
    let s = solve(
        quadratic,
        |m, f| {
            traction(m, "z1", [tau, 0.0, 0.0], f);
            traction(m, "x1", [0.0, 0.0, tau], f);
            traction(m, "x0", [0.0, 0.0, -tau], f);
        },
        T_REF,
        true,
    );
    let slide = tau / LAYER.k_s.value();
    let g = BLOCK.e.value() / 2.0; // ν = 0
    let worst = check_u(&s, slide, |_, x, on_b| {
        [tau * x[2] / g + if on_b { slide } else { 0.0 }, 0.0, 0.0]
    });
    println!("sheared (quadratic {quadratic}): slide {slide:e} m, worst relative error {worst:e}");
}

fn heated(quadratic: bool) {
    let dt = 50.0;
    let s = solve(quadratic, |_, _| {}, T_REF + dt, false);
    let grow = LAYER.alpha.value() * LAYER.thickness.m() * dt;
    let worst = check_u(&s, grow, |_, _, on_b| {
        [0.0, 0.0, if on_b { grow } else { 0.0 }]
    });
    // No stress in either block and nothing at the supports.
    let scale = LAYER.k_n.value() * grow; // the traction a held layer would carry
    for (e, sig) in s.sigma.iter().enumerate() {
        for c in sig {
            assert!(c.value().abs() <= STRESS_REL * scale, "tet {e}: {sig:?}");
        }
    }
    for r in &s.reaction {
        for c in r {
            assert!(c.value().abs() <= FORCE_REL * scale * AREA_M2, "{r:?}");
        }
    }
    println!("heated (quadratic {quadratic}): growth {grow:e} m, worst relative error {worst:e}");
}

#[test]
fn bond_pulled_opens_by_sigma_over_kn() {
    pulled(false);
    pulled(true);
}

#[test]
fn bond_sheared_slides_by_tau_over_ks() {
    sheared(false);
    sheared(true);
}

#[test]
fn bond_heated_grows_by_alpha_t_dt_without_stress() {
    heated(false);
    heated(true);
}

#[test]
fn no_bond_is_the_elastic_solve_to_the_bit() {
    let mesh = two_blocks(true);
    let n = mesh.nodes.len();
    let temperature: Vec<Temperature> = (0..n)
        .map(|i| Temperature::new(T_REF + mesh.nodes[i].z.value()))
        .collect();
    let body = vec![
        [
            BodyForce::new(0.0),
            BodyForce::new(0.0),
            BodyForce::new(-1e4)
        ];
        n
    ];
    let loads = Loads {
        temperature: &temperature,
        t_ref: Temperature::new(T_REF),
        body_force: &body,
    };
    let material = vec![
        ElasticMaterial {
            e: Stress::new(7e10),
            nu: Ratio::new(0.3),
            alpha: Cte::new(2e-5)
        };
        mesh.tets.len()
    ];
    let fixed = base_held(&mesh, true);
    let plain = solve_elastic(&mesh, &material, &loads, &fixed).expect("plain");
    let bonded = solve_elastic_bonded(
        &mesh,
        &material,
        &loads,
        &ExtraLoads::default(),
        &[],
        &fixed,
        &ElasticOptions::default(),
    )
    .expect("bonded, no bond");
    assert_eq!(plain, bonded);
    assert_eq!(
        reactions(&mesh, &material, &loads, &plain).expect("r"),
        reactions_bonded(
            &mesh,
            &material,
            &loads,
            &ExtraLoads::default(),
            &[],
            &plain
        )
        .expect("r")
    );
    // And the general material's pair (review: the old entry points are their twins with no layer).
    let general = GeneralMaterial::isotropic(material[0]);
    let per_tet = vec![&general; mesh.tets.len()];
    let extra = ExtraLoads::default();
    let plain = solve_elastic_general(&mesh, &per_tet, &loads, &extra, &fixed).expect("general");
    let bonded = solve_elastic_general_bonded(&mesh, &per_tet, &loads, &extra, &[], &fixed)
        .expect("general bonded, no bond");
    assert_eq!(plain, bonded);
    assert_eq!(
        reactions_general(&mesh, &per_tet, &loads, &extra, &plain).expect("r"),
        reactions_general_bonded(&mesh, &per_tet, &loads, &extra, &[], &plain).expect("r")
    );
}

/// Given a disc of 10 mm by 2.5 mm; when its modulus is taken with a factor of 1.5; then it is E (1 + 1.5 x 4) = 7 E, and with
/// `UNFILLED_BETA` it is `apparent_modulus`'s to the bit.
/// oracle: closed-form Gent and Lindley's E (1 + beta S^2) at S = 2, incompressible
#[test]
fn a_filled_rubber_s_factor_is_the_caller_s() {
    let (a, t) = (Length::new(10.0), Length::new(2.5));
    let e = Stress::new(1e6);
    let bulk = Compressibility::Poisson(Ratio::new(0.5));
    let filled = apparent_modulus_with(Ratio::new(1.5), e, bulk, a, t).value();
    assert!((filled - 7e6).abs() / 7e6 <= STRESS_REL, "{filled}");
    assert_eq!(
        apparent_modulus_with(UNFILLED_BETA, e, bulk, a, t).value(),
        apparent_modulus(e, bulk, a, t).value()
    );
}

#[test]
fn gent_lindley_helper_against_hand_values() {
    // a = 10 mm, t = 2.5 mm: S = 2, E_a = E (1 + 8) = 9 E. Hand values, E = 1 MPa.
    let (a, t) = (Length::new(10.0), Length::new(2.5));
    let e = Stress::new(1e6);
    let rel = |got: f64, want: f64| (got - want).abs() / want;
    // Incompressible: E_a = 9e6 Pa; k_n = 9e6 / 2.5e-3 = 3.6e9 Pa/m; G = E / 3, k_s = 1.3333e8 Pa/m.
    let incompressible = Compressibility::Poisson(Ratio::new(0.5));
    assert!(rel(apparent_modulus(e, incompressible, a, t).value(), 9e6) <= STRESS_REL);
    let layer = BondLayer::disc(e, incompressible, a, t, Cte::new(1e-4));
    assert!(rel(layer.k_n.value(), 3.6e9) <= STRESS_REL);
    assert!(rel(layer.k_s.value(), 1e6 / 3.0 / 2.5e-3) <= STRESS_REL);
    // K = 2 GPa: 1 / E_a' = 1 / 9e6 + 1 / 2e9 = 1.116111...e-7, E_a' = 8.959681...e6 Pa.
    let bulk = Compressibility::Bulk(Stress::new(2e9));
    assert!(
        rel(
            apparent_modulus(e, bulk, a, t).value(),
            1.0 / (1.0 / 9e6 + 1.0 / 2e9)
        ) <= STRESS_REL
    );
    assert!(rel(apparent_modulus(e, bulk, a, t).value(), 8.959_681_4e6) <= HAND_VALUE_REL);
    // ν = 0.499: K = E / (3 · 0.002) = 1.6667e8 Pa, E_a' = 1 / (1/9e6 + 6e-9) = 8.538899e6 Pa.
    let nu = Compressibility::Poisson(Ratio::new(0.499));
    assert!(rel(apparent_modulus(e, nu, a, t).value(), 8.538_899e6) <= HAND_VALUE_REL);
    // The same material as its K gives the same layer.
    let k = Compressibility::Bulk(Stress::new(1e6 / (3.0 * (1.0 - 2.0 * 0.499))));
    let (by_nu, by_k) = (
        BondLayer::disc(e, nu, a, t, Cte::new(0.0)),
        BondLayer::disc(e, k, a, t, Cte::new(0.0)),
    );
    assert!(rel(by_nu.k_n.value(), by_k.k_n.value()) <= STRESS_REL);
    assert!(rel(by_nu.k_s.value(), by_k.k_s.value()) <= STRESS_REL);
}

#[test]
fn an_infinite_bulk_modulus_is_the_incompressible_layer() {
    // K = ∞ is ν = 0.5: E_a = 9 E, k_n = 3.6e9 Pa/m, G = E / 3, k_s = 1.3333e8 Pa/m (the hand values above).
    let (a, t) = (Length::new(10.0), Length::new(2.5));
    let e = Stress::new(1e6);
    let rel = |got: f64, want: f64| (got - want).abs() / want;
    let layer = BondLayer::disc(
        e,
        Compressibility::Bulk(Stress::new(f64::INFINITY)),
        a,
        t,
        Cte::new(1e-4),
    );
    assert!(layer.check().is_ok(), "{layer:?}");
    assert!(rel(layer.k_n.value(), 3.6e9) <= STRESS_REL, "{layer:?}");
    assert!(
        rel(layer.k_s.value(), 1e6 / 3.0 / 2.5e-3) <= STRESS_REL,
        "{layer:?}"
    );
}

/// `fixtures/bond/bond_disc.step`: radius 10 mm, thickness 2.5 mm, S = 2.
const DISC_A_MM: f64 = 10.0;
const DISC_T_MM: f64 = 2.5;

/// The apparent modulus of the solid disc meshed at `size` mm (Tet10), held on `elastomer:bottom` and
/// pressed by `δ` on `elastomer:top` (both flats bonded to rigid plates: all components held).
fn solid_disc_modulus(size: f64, material: ElasticMaterial) -> (f64, usize) {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/bond/bond_disc.step");
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("bond-disc-{size}"));
    let _ = std::fs::remove_dir_all(&root);
    let spec = MeshSpec {
        size: Length::new(size),
        order: ElementOrder::Quadratic,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let mesh = mesh_step_spec(&step, &spec, &root).expect("disc mesh").1;
    let delta = 1e-3; // mm
    let mut fixed = Vec::new();
    for (tag, uz) in [("elastomer:bottom", 0.0), ("elastomer:top", -delta)] {
        for n in mesh.face_nodes(tag, true) {
            fixed.push((n, Axis::X, Length::new(0.0)));
            fixed.push((n, Axis::Y, Length::new(0.0)));
            fixed.push((n, Axis::Z, Length::new(uz)));
        }
    }
    let n = mesh.nodes.len();
    let temperature = vec![Temperature::new(T_REF); n];
    let body = vec![[BodyForce::new(0.0); 3]; n];
    let loads = Loads {
        temperature: &temperature,
        t_ref: Temperature::new(T_REF),
        body_force: &body,
    };
    let material = vec![material; mesh.tets.len()];
    let u = solve_elastic(&mesh, &material, &loads, &fixed).expect("disc solve");
    let r = reactions(&mesh, &material, &loads, &u).expect("reactions");
    let force: f64 = -mesh
        .face_nodes("elastomer:top", true)
        .iter()
        .map(|&i| r[i][2].value())
        .sum::<f64>();
    let area = std::f64::consts::PI * (DISC_A_MM / 1000.0).powi(2);
    let strain = delta / DISC_T_MM;
    (force / area / strain, n)
}

#[test]
fn solid_disc_against_gent_lindley() {
    // ν = 0.499: K / E = 167, finite; the compressibility correction is 5 % of E_a at S = 2.
    let e = 1e6;
    let nu = 0.499;
    let material = ElasticMaterial {
        e: Stress::new(e),
        nu: Ratio::new(nu),
        alpha: Cte::new(0.0),
    };
    let formula = apparent_modulus(
        Stress::new(e),
        Compressibility::Poisson(Ratio::new(nu)),
        Length::new(DISC_A_MM),
        Length::new(DISC_T_MM),
    )
    .value();
    let sizes: Vec<f64> = std::env::var("RUMI_BOND_DISC_SIZES")
        .map(|s| {
            s.split(',')
                .map(|v| v.trim().parse().expect("a size in mm"))
                .collect()
        })
        .unwrap_or_else(|_| vec![1.25, 0.8]);
    let mut last = 0.0;
    for &size in &sizes {
        let (measured, nodes) = solid_disc_modulus(size, material);
        println!(
            "bonded disc S = 2, nu = {nu}, Tet10 at {size} mm ({nodes} nodes): E_a solid = {measured:.6e} Pa, \
             formula E_a' = {formula:.6e} Pa, ratio {:.4}",
            measured / formula
        );
        last = measured;
    }
    let rel = (last - formula).abs() / formula;
    assert!(
        rel <= BOND_SOLID_REL,
        "solid {last} Pa against the formula's {formula} Pa: {rel}"
    );
}
