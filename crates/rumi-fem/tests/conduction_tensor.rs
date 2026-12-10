//! oracle: closed-form steady conduction in an anisotropic solid, heat flux q = −K ∇T with K a symmetric
//! tensor (Carslaw and Jaeger, *Conduction of Heat in Solids*, 2nd ed., §1.17 to §1.20): a slab between
//! two isothermal faces whose principal axes are the slab's carries k_zz ΔT/L whatever k_xx and k_yy
//! are; with the principal axes turned, a slab whose every face is held at the profile T(z) carries
//! n·K·n ΔT/L through its faces, and a rod with insulated sides carries ΔT/(L n·K⁻¹·n) along its axis
//! (each derived at its test). Property: turning the part and the material frame together changes
//! nothing, and an isotropic conductivity given as a tensor is the isotropic solve.
//!
//! Roadmap row `materials-2` (R14), ADR-0065. Every temperature field here is linear in x, which Tet4
//! holds exactly, so each check bounds round-off only.

mod blocks;
mod tolerances;

use std::collections::BTreeMap;

use blocks::{M3, apply, kuhn_box, mm, mul, promote_tet10, rotation, transpose, turned};
use rumi_core::{Conductivity, HeatFlux, HeatGeneration, HeatTransferCoeff, Ratio, Temperature};
use rumi_fem::{
    ConductivityTensor, ConvectiveFace, Error, FluxFace, MaterialFrame, solve_conduction_general,
    solve_conduction_loaded,
};
use rumi_mesh::VolumeMesh;
use tolerances::{HEAT_FLOW_REL, TEMPERATURE_K};

/// The frame whose axes are the columns of `r`.
fn frame(r: &M3) -> MaterialFrame {
    let axis = |a: usize| [0, 1, 2].map(|i| Ratio::new(r[i][a]));
    MaterialFrame {
        x: axis(0),
        y: axis(1),
        z: axis(2),
    }
}

fn diagonal(k: [f64; 3]) -> M3 {
    std::array::from_fn(|i| std::array::from_fn(|j| if i == j { k[i] } else { 0.0 }))
}

fn no_source(mesh: &VolumeMesh) -> Vec<HeatGeneration> {
    vec![HeatGeneration::default(); mesh.nodes.len()]
}

/// The sum of the reactions over the corner nodes of face `tag`, W.
fn face_flow(mesh: &VolumeMesh, reaction: &BTreeMap<usize, rumi_core::HeatFlow>, tag: &str) -> f64 {
    mesh.face_nodes(tag, false)
        .iter()
        .map(|n| reaction[n].value())
        .sum()
}

/// A slab between two isothermal faces, its principal axes along the slab's: T is linear in z and the
/// heat flow is `k_zz A (T0 − T1)/L`, in at the hot face and out at the cold one, whatever `k_xx` and
/// `k_yy` are (no gradient lies along them). On a Tet10 mesh conduction solves the corners and the
/// mid-edge nodes take their edge's mean (ADR-0024), which is the same line.
#[test]
fn slab_carries_k_zz_whatever_k_xx_and_k_yy_are() {
    const H_MM: f64 = 10.0;
    const CELLS: [usize; 3] = [2, 2, 3];
    const K_ZZ: f64 = 12.0;
    const T0: f64 = 320.0;
    const T1: f64 = 290.0;
    let length_m = CELLS[2] as f64 * H_MM * 1e-3;
    let area_m2 = (CELLS[0] as f64 * H_MM * 1e-3) * (CELLS[1] as f64 * H_MM * 1e-3);
    let want = K_ZZ * area_m2 * (T0 - T1) / length_m;
    let tet4 = kuhn_box(CELLS, H_MM);
    for (order, mesh) in [("Tet4", tet4.clone()), ("Tet10", promote_tet10(tet4))] {
        for (k_xx, k_yy) in [(1.0, 500.0), (300.0, 7.0), (K_ZZ, K_ZZ)] {
            let k = ConductivityTensor::principal(
                [k_xx, k_yy, K_ZZ].map(Conductivity::new),
                MaterialFrame::PART,
            );
            let per_tet = vec![&k; mesh.tets.len()];
            let mut fixed = BTreeMap::new();
            for (tag, t) in [("z0", T0), ("z1", T1)] {
                for n in mesh.face_nodes(tag, false) {
                    fixed.insert(n, Temperature::new(t));
                }
            }
            let solved =
                solve_conduction_general(&mesh, &per_tet, &no_source(&mesh), &fixed, &[], &[])
                    .expect("solve");
            let mut dt = 0.0_f64;
            for (t, p) in solved.temperature.iter().zip(&mesh.nodes) {
                let line = T0 + (T1 - T0) * mm(p)[2] * 1e-3 / length_m;
                dt = dt.max((t.value() - line).abs());
            }
            let (hot, cold) = (
                face_flow(&mesh, &solved.reaction, "z0"),
                face_flow(&mesh, &solved.reaction, "z1"),
            );
            println!(
                "slab, {order}, k = diag({k_xx}, {k_yy}, {K_ZZ}): max |T − line| = {dt:.2e} K; heat in at z0 \
                 {hot:.9e} W, out at z1 {:.9e} W, closed form {want:.9e} W",
                -cold
            );
            assert!(dt <= TEMPERATURE_K, "{order}: T off the line by {dt} K");
            assert!(
                (hot - want).abs() <= HEAT_FLOW_REL * want,
                "{order}: hot face {hot} W"
            );
            assert!(
                (cold + want).abs() <= HEAT_FLOW_REL * want,
                "{order}: cold face {cold} W"
            );
        }
    }
}

const PRINCIPAL: [f64; 3] = [40.0, 15.0, 4.0];

/// The outward unit normal of each box face.
const NORMALS: [(&str, [f64; 3]); 6] = [
    ("x0", [-1.0, 0.0, 0.0]),
    ("x1", [1.0, 0.0, 0.0]),
    ("y0", [0.0, -1.0, 0.0]),
    ("y1", [0.0, 1.0, 0.0]),
    ("z0", [0.0, 0.0, -1.0]),
    ("z1", [0.0, 0.0, 1.0]),
];

/// Principal axes turned 45 degrees about y, in a slab whose every face is held at the profile
/// `T = T0 + g z`. A linear T solves `∇·(K ∇T) = 0` for a uniform K, so it is the solution, and the heat
/// flux is the uniform `q = −K (0, 0, g)`: through a face of normal z it is `−K_zz g`, the effective
/// conductivity along n being `n·K·n` (here `(k₁ + k₃)/2`, the arithmetic mean); the off-diagonal `K_xz`
/// sends heat in through one side face and out through the other, which is why the sides are held, not
/// insulated. Node by node the reaction is the consistent boundary integral of that flux,
/// `Σ over the node's boundary triangles of (A/3) (K ∇T)·n` (the divergence theorem on `∫ ∇N·K ∇T`), so
/// a node strictly inside the end face reads `K_zz g` times its share of the area.
#[test]
fn turned_axes_in_a_held_slab_carry_n_k_n() {
    const H_MM: f64 = 5.0;
    const CELLS: [usize; 3] = [4, 4, 2];
    const T0: f64 = 300.0;
    const G_PER_M: f64 = 2000.0; // K/m: 20 K across the 10 mm slab
    let r = rotation([0.0, 1.0, 0.0], std::f64::consts::FRAC_PI_4);
    let k_part = mul(&mul(&r, &diagonal(PRINCIPAL)), &transpose(&r));
    let k_zz = 0.5 * (PRINCIPAL[0] + PRINCIPAL[2]);
    assert!(
        (k_part[2][2] - k_zz).abs() <= HEAT_FLOW_REL * k_zz,
        "n·K·n is the arithmetic mean"
    );
    let tensor = ConductivityTensor::principal(PRINCIPAL.map(Conductivity::new), frame(&r));
    let mesh = kuhn_box(CELLS, H_MM);
    let per_tet = vec![&tensor; mesh.tets.len()];
    let profile = |p: [f64; 3]| T0 + G_PER_M * p[2] * 1e-3;
    let mut fixed = BTreeMap::new();
    for tag in mesh.boundary.keys() {
        for n in mesh.face_nodes(tag, false) {
            fixed.insert(n, Temperature::new(profile(mm(&mesh.nodes[n]))));
        }
    }
    let solved = solve_conduction_general(&mesh, &per_tet, &no_source(&mesh), &fixed, &[], &[])
        .expect("solve");
    let dt = solved
        .temperature
        .iter()
        .zip(&mesh.nodes)
        .fold(0.0_f64, |m, (t, p)| {
            m.max((t.value() - profile(mm(p))).abs())
        });
    assert!(
        fixed.len() < mesh.nodes.len(),
        "the slab has interior nodes to solve"
    );
    assert!(dt <= TEMPERATURE_K, "T off the profile by {dt} K");

    // K ∇T, W/m², and each node's consistent share of its flow into the body.
    let k_grad = apply(&k_part, [0.0, 0.0, G_PER_M]);
    let tri_area = 0.5 * (H_MM * 1e-3) * (H_MM * 1e-3);
    let mut want: BTreeMap<usize, f64> = BTreeMap::new();
    for (tag, n) in NORMALS {
        let flow = (0..3).map(|c| k_grad[c] * n[c]).sum::<f64>() * tri_area / 3.0;
        for tri in &mesh.boundary[tag] {
            for &node in tri {
                *want.entry(node).or_default() += flow;
            }
        }
    }
    let scale = k_zz * G_PER_M * tri_area;
    let mut worst = 0.0_f64;
    for (node, w) in &want {
        worst = worst.max((solved.reaction[node].value() - w).abs());
    }
    // The nodes strictly inside the end face z1: six triangles of the face meet at each, so each
    // carries K_zz g over a whole cell's area, h².
    let inside: Vec<usize> = mesh
        .face_nodes("z1", false)
        .into_iter()
        .filter(|&n| {
            let [x, y, _] = mm(&mesh.nodes[n]);
            let side = CELLS[0] as f64 * H_MM;
            x > 0.0 && x < side && y > 0.0 && y < side
        })
        .collect();
    assert_eq!(inside.len(), 9);
    let cell = (H_MM * 1e-3) * (H_MM * 1e-3);
    for &n in &inside {
        let flux = solved.reaction[&n].value() / cell;
        assert!(
            (flux - k_zz * G_PER_M).abs() <= HEAT_FLOW_REL * k_zz * G_PER_M,
            "node {n}: {flux} W/m², want n·K·n g = {} W/m²",
            k_zz * G_PER_M
        );
    }
    println!(
        "held slab, axes turned 45 degrees about y: n·K·n = {k_zz} W/(m·K) (K_xz = {:.3}); flux at the end \
         face's inner nodes {:.9e} W/m², closed form {:.9e} W/m²; worst nodal reaction off by {:.2e} of \
         K_zz g A_triangle",
        k_part[0][2],
        solved.reaction[&inside[0]].value() / cell,
        k_zz * G_PER_M,
        worst / scale
    );
    assert!(
        worst <= HEAT_FLOW_REL * scale,
        "a nodal reaction is off by {worst} W"
    );
}

/// The same turned axes in a rod along z with insulated sides. No heat crosses the sides, so the flux is
/// along the rod, `q = (0, 0, q_z)`, and the gradient that drives it is `∇T = −K⁻¹ q`: it has a
/// transverse part (the isotherms are tilted) and its axial part is `−(K⁻¹)_zz q_z`. So the rod carries
/// `q_z = ΔT_axial / (L n·K⁻¹·n)`: the effective conductivity is `1/(n·K⁻¹·n)`, here the harmonic mean
/// `2 k₁ k₃/(k₁ + k₃)`, not `n·K·n`. That field is linear and exact when the ends are held at it, each
/// end's temperature varying across the end as the tilt asks. (With each end held at one temperature the
/// field is not uniform near the ends and has no closed form: this is the case that is exact.)
#[test]
fn turned_axes_in_an_insulated_rod_carry_the_inverse_of_n_kinv_n() {
    const H_MM: f64 = 5.0;
    const CELLS: [usize; 3] = [2, 2, 8];
    const T0: f64 = 300.0;
    const Q_Z: f64 = -8000.0; // W/m² along +z: negative, so heat flows from z1 down to z0
    let r = rotation([0.0, 1.0, 0.0], std::f64::consts::FRAC_PI_4);
    // K⁻¹ = R diag(1/k) Rᵀ.
    let resistivity = mul(
        &mul(&r, &diagonal(PRINCIPAL.map(|k| 1.0 / k))),
        &transpose(&r),
    );
    let k_rod = 2.0 * PRINCIPAL[0] * PRINCIPAL[2] / (PRINCIPAL[0] + PRINCIPAL[2]);
    assert!(
        (1.0 / resistivity[2][2] - k_rod).abs() <= HEAT_FLOW_REL * k_rod,
        "1/(n·K⁻¹·n) is the harmonic mean"
    );
    let gradient = apply(&resistivity, [0.0, 0.0, -Q_Z]); // K/m
    let profile = |p: [f64; 3]| T0 + (0..3).map(|c| gradient[c] * p[c] * 1e-3).sum::<f64>();
    let tensor = ConductivityTensor::principal(PRINCIPAL.map(Conductivity::new), frame(&r));
    let mesh = kuhn_box(CELLS, H_MM);
    let per_tet = vec![&tensor; mesh.tets.len()];
    let mut fixed = BTreeMap::new();
    for tag in ["z0", "z1"] {
        for n in mesh.face_nodes(tag, false) {
            fixed.insert(n, Temperature::new(profile(mm(&mesh.nodes[n]))));
        }
    }
    let solved = solve_conduction_general(&mesh, &per_tet, &no_source(&mesh), &fixed, &[], &[])
        .expect("solve");
    let dt = solved
        .temperature
        .iter()
        .zip(&mesh.nodes)
        .fold(0.0_f64, |m, (t, p)| {
            m.max((t.value() - profile(mm(p))).abs())
        });
    let area_m2 = (CELLS[0] as f64 * H_MM * 1e-3) * (CELLS[1] as f64 * H_MM * 1e-3);
    let length_m = CELLS[2] as f64 * H_MM * 1e-3;
    let axial_drop = gradient[2] * length_m; // T(z1) − T(z0) along the axis
    let want = k_rod * area_m2 * axial_drop / length_m; // W, entering at the hot end z1
    let (bottom, top) = (
        face_flow(&mesh, &solved.reaction, "z0"),
        face_flow(&mesh, &solved.reaction, "z1"),
    );
    println!(
        "insulated rod, axes turned 45 degrees about y: 1/(n·K⁻¹·n) = {k_rod:.6} W/(m·K) against n·K·n = \
         {} W/(m·K); gradient {gradient:?} K/m; max |T − profile| = {dt:.2e} K; heat in at z1 {top:.9e} W, \
         out at z0 {:.9e} W, closed form {want:.9e} W",
        0.5 * (PRINCIPAL[0] + PRINCIPAL[2]),
        -bottom
    );
    assert!(
        gradient[0].abs() > 0.1 * gradient[2].abs(),
        "the isotherms are tilted"
    );
    assert!(dt <= TEMPERATURE_K, "T off the profile by {dt} K");
    assert!(
        (want - (-Q_Z) * area_m2).abs() <= HEAT_FLOW_REL * want,
        "the closed form is q_z A"
    );
    assert!(
        (top - want).abs() <= HEAT_FLOW_REL * want,
        "hot end {top} W"
    );
    assert!(
        (bottom + want).abs() <= HEAT_FLOW_REL * want,
        "cold end {bottom} W"
    );
}

/// A block with a source, one face held, one convective and one with a flux.
struct Loaded {
    source: Vec<HeatGeneration>,
    fixed: BTreeMap<usize, Temperature>,
    convection: Vec<ConvectiveFace>,
    flux: Vec<FluxFace>,
}

fn loaded(mesh: &VolumeMesh) -> Loaded {
    let source = mesh
        .nodes
        .iter()
        .enumerate()
        .map(|(n, _)| HeatGeneration::new(2.0e5 + 1.0e4 * (n % 5) as f64))
        .collect();
    let fixed = mesh
        .face_nodes("z0", false)
        .into_iter()
        .map(|n| (n, Temperature::new(300.0 + (n % 3) as f64)))
        .collect();
    Loaded {
        source,
        fixed,
        convection: vec![ConvectiveFace {
            triangles: mesh.boundary["z1"].clone(),
            h: HeatTransferCoeff::new(150.0),
            t_inf: Temperature::new(280.0),
        }],
        flux: vec![FluxFace {
            triangles: mesh.boundary["x1"].clone(),
            q: HeatFlux::new(2500.0),
        }],
    }
}

/// Turning the part and the material frame together changes nothing: temperature is a scalar, so with
/// the nodes and the frame's axes both turned by Q every node keeps its temperature and every reaction
/// its value (the loads are given by node and by triangle, which turn with the part).
#[test]
fn turning_the_part_and_the_frame_together_changes_nothing() {
    let r0 = rotation([1.0, 2.0, -1.0], 35.0_f64.to_radians());
    let q = rotation([-0.4, 1.0, 0.7], 100.0_f64.to_radians());
    let mesh0 = kuhn_box([3, 2, 2], 6.0);
    let case = loaded(&mesh0);
    let solve = |mesh: &VolumeMesh, r: &M3| {
        let tensor = ConductivityTensor::principal(PRINCIPAL.map(Conductivity::new), frame(r));
        let per_tet = vec![&tensor; mesh.tets.len()];
        solve_conduction_general(
            mesh,
            &per_tet,
            &case.source,
            &case.fixed,
            &case.convection,
            &case.flux,
        )
        .expect("solve")
    };
    let a = solve(&mesh0, &r0);
    let b = solve(&turned(&mesh0, &q), &mul(&q, &r0));
    let dt = a
        .temperature
        .iter()
        .zip(&b.temperature)
        .fold(0.0_f64, |m, (x, y)| m.max((x.value() - y.value()).abs()));
    let spread = a
        .temperature
        .iter()
        .fold(0.0_f64, |m, t| m.max((t.value() - 300.0).abs()));
    let largest = a
        .reaction
        .values()
        .fold(0.0_f64, |m, r| m.max(r.value().abs()));
    assert_eq!(
        a.reaction.keys().collect::<Vec<_>>(),
        b.reaction.keys().collect::<Vec<_>>()
    );
    let dr = a
        .reaction
        .values()
        .zip(b.reaction.values())
        .fold(0.0_f64, |m, (x, y)| m.max((x.value() - y.value()).abs()));
    println!(
        "frame property (conduction): max |T' − T| = {dt:.2e} K over a field {spread:.2} K off 300 K; \
         reactions differ by {:.2e} of the largest ({largest:.3e} W)",
        dr / largest
    );
    assert!(spread > 1.0, "the case is loaded");
    assert!(dt <= TEMPERATURE_K, "T differs by {dt} K");
    assert!(dr <= HEAT_FLOW_REL * largest, "reactions differ by {dr} W");

    // The frame matters: the unturned frame on the turned part is another problem.
    let c = solve(&turned(&mesh0, &q), &r0);
    let other = a
        .temperature
        .iter()
        .zip(&c.temperature)
        .fold(0.0_f64, |m, (x, y)| m.max((x.value() - y.value()).abs()));
    assert!(
        other > 1e3 * TEMPERATURE_K,
        "the frame changes the answer: {other} K"
    );
}

/// An isotropic conductivity given as a tensor is the isotropic solve, to round-off: temperatures,
/// reactions, and each convective and flux face's flow.
#[test]
fn isotropic_conductivity_as_a_tensor_is_the_isotropic_solve() {
    const K: f64 = 167.0;
    let tet4 = kuhn_box([3, 2, 2], 6.0);
    for (order, mesh) in [("Tet4", tet4.clone()), ("Tet10", promote_tet10(tet4))] {
        let mut case = loaded(&mesh);
        case.source
            .resize(mesh.nodes.len(), HeatGeneration::new(2.0e5));
        let iso = solve_conduction_loaded(
            &mesh,
            &vec![Conductivity::new(K); mesh.tets.len()],
            &case.source,
            &case.fixed,
            &case.convection,
            &case.flux,
        )
        .expect("isotropic solve");
        let tensor = ConductivityTensor::isotropic(Conductivity::new(K));
        let general = solve_conduction_general(
            &mesh,
            &vec![&tensor; mesh.tets.len()],
            &case.source,
            &case.fixed,
            &case.convection,
            &case.flux,
        )
        .expect("general solve");
        let dt = iso
            .temperature
            .iter()
            .zip(&general.temperature)
            .fold(0.0_f64, |m, (x, y)| m.max((x.value() - y.value()).abs()));
        let flows = |c: &rumi_fem::Conduction| -> Vec<(usize, f64)> {
            c.reaction
                .iter()
                .chain(c.convective.iter().flatten())
                .chain(c.flux.iter().flatten())
                .map(|(&n, q)| (n, q.value()))
                .collect()
        };
        let (a, b) = (flows(&iso), flows(&general));
        assert_eq!(a.len(), b.len());
        let largest = a.iter().fold(0.0_f64, |m, (_, q)| m.max(q.abs()));
        let mut dq = 0.0_f64;
        for ((na, qa), (nb, qb)) in a.iter().zip(&b) {
            assert_eq!(na, nb);
            dq = dq.max((qa - qb).abs());
        }
        println!(
            "isotropic k as a tensor, {order}: max |ΔT| = {dt:.2e} K, flows differ by {:.2e} of the largest",
            dq / largest
        );
        assert!(dt <= TEMPERATURE_K, "{order}: T differs by {dt} K");
        assert!(
            dq <= HEAT_FLOW_REL * largest,
            "{order}: flows differ by {dq} W"
        );
    }
}

/// What `ConductivityTensor::check` refuses, and that the solve makes the check; a list that is not one
/// tensor per tet is `SourceLength` with the tet count.
#[test]
fn a_bad_conductivity_is_refused_naming_what_is_wrong() {
    let good = ConductivityTensor::principal(PRINCIPAL.map(Conductivity::new), MaterialFrame::PART);
    good.check().expect("a conductivity");
    let refused = |k: &ConductivityTensor, word: &str| match k.check() {
        Err(Error::Material { detail }) => assert!(detail.contains(word), "{detail}"),
        other => panic!("want a refusal naming {word:?}, got {other:?}"),
    };
    let mut asymmetric = good;
    asymmetric.k[0][2] = Conductivity::new(1.0);
    refused(&asymmetric, "symmetric");
    let mut negative = good;
    negative.k[1][1] = Conductivity::new(-15.0);
    refused(&negative, "positive definite");
    let mut zero = good;
    zero.k[2][2] = Conductivity::new(0.0);
    refused(&zero, "positive definite");
    let mut nan = good;
    nan.k[0][0] = Conductivity::new(f64::INFINITY);
    refused(&nan, "finite");
    let mut skewed = good;
    skewed.frame.x = [Ratio::new(0.8), Ratio::new(0.0), Ratio::new(0.0)];
    refused(&skewed, "orthonormal");

    let mesh = kuhn_box([1; 3], 10.0);
    let fixed: BTreeMap<usize, Temperature> = [(0, Temperature::new(300.0))].into();
    let err = solve_conduction_general(
        &mesh,
        &vec![&asymmetric; mesh.tets.len()],
        &no_source(&mesh),
        &fixed,
        &[],
        &[],
    )
    .expect_err("an asymmetric conductivity");
    assert!(matches!(err, Error::Material { .. }), "{err:?}");
    let err = solve_conduction_general(&mesh, &[&good], &no_source(&mesh), &fixed, &[], &[])
        .expect_err("one tensor for six tets");
    assert_eq!(
        err,
        Error::SourceLength {
            len: 1,
            nodes: mesh.tets.len()
        }
    );
}
