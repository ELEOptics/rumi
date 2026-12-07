//! oracle: closed-form free expansion as the integral of α dT: the thermal strain from the stress-free
//! temperature to T is the area under the table of the instantaneous coefficient, which is linear between
//! its points, so the area is a sum of trapezoids worked by hand below; per axis for an orthotropic
//! table. Property: a constant table is the constant coefficient. A temperature outside the table is an
//! error naming it.
//!
//! Roadmap row `materials-2` (R14), ADR-0065.

mod blocks;
mod tolerances;

use blocks::{M3, apply, kuhn_box, mm, mul, promote_tet10, rotation, transpose};
use rumi_core::{BodyForce, Cte, Length, Ratio, Stress, Temperature};
use rumi_fem::{
    ElasticMaterial, EngineeringConstants, Error, Expansion, ExpansionCurve, ExtraLoads,
    GeneralMaterial, Loads, MaterialFrame, element_stress_general, reactions_general,
    solve_elastic, solve_elastic_general, stress_at_nodes_general,
};
use rumi_mesh::{Axis, VolumeMesh};
use tolerances::{DISPLACEMENT_REL, FORCE_REL, STRAIN_REL, STRESS_REL};

const CELLS: usize = 2;
const H_MM: f64 = 10.0;
const SIDE_MM: f64 = CELLS as f64 * H_MM;
const AXES: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

const E_PA: f64 = 70e9;
const NU: f64 = 0.25;

/// The table, K against 1/K: a coefficient that rises, as a metal's does on warming.
const TABLE: [(f64, f64); 4] = [
    (273.15, 1.0e-6),
    (293.15, 2.0e-6),
    (313.15, 4.0e-6),
    (353.15, 5.0e-6),
];
/// The stress-free temperature, half way along the first piece, where α = 1.5e-6.
const T_REF: f64 = 283.15;
/// A temperature half way along the last piece, where α = 4.5e-6.
const T_HOT: f64 = 333.15;
/// ∫ α dT from `T_REF` to `T_HOT`, piece by piece (width × mean of the two ends):
/// 283.15 → 293.15: 10 × (1.5 + 2.0)/2 = 17.5; 293.15 → 313.15: 20 × (2.0 + 4.0)/2 = 60;
/// 313.15 → 333.15: 20 × (4.0 + 4.5)/2 = 85. Total 162.5, in 1e-6.
const STRAIN_HOT: f64 = 162.5e-6;
/// The table's first temperature, below `T_REF`: ∫ from 283.15 down to 273.15 is
/// −10 × (1.0 + 1.5)/2 = −12.5, in 1e-6.
const T_COLD: f64 = 273.15;
const STRAIN_COLD: f64 = -12.5e-6;

fn kelvin(points: &[(f64, f64)]) -> Vec<(Temperature, Cte)> {
    points
        .iter()
        .map(|&(t, a)| (Temperature::new(t), Cte::new(a)))
        .collect()
}

fn isotropic_with_curve(points: &[(f64, f64)]) -> GeneralMaterial {
    GeneralMaterial::isotropic_with(
        Stress::new(E_PA),
        Ratio::new(NU),
        Expansion::Curve(ExpansionCurve::isotropic(&kelvin(points))),
    )
}

fn cubes() -> [(&'static str, VolumeMesh); 2] {
    let tet4 = kuhn_box([CELLS; 3], H_MM);
    [("Tet4", tet4.clone()), ("Tet10", promote_tet10(tet4))]
}

fn node_at(mesh: &VolumeMesh, at: [f64; 3]) -> usize {
    mesh.nodes
        .iter()
        .position(|p| mm(p) == at)
        .expect("a grid node")
}

/// Statically determinate: u = 0 at the origin, u_y = u_z = 0 at (L, 0, 0), u_z = 0 at (0, L, 0).
fn three_two_one(mesh: &VolumeMesh) -> Vec<(usize, Axis, Length)> {
    let zero = Length::new(0.0);
    let (o, px, py) = (
        node_at(mesh, [0.0; 3]),
        node_at(mesh, [SIDE_MM, 0.0, 0.0]),
        node_at(mesh, [0.0, SIDE_MM, 0.0]),
    );
    vec![
        (o, Axis::X, zero),
        (o, Axis::Y, zero),
        (o, Axis::Z, zero),
        (px, Axis::Y, zero),
        (px, Axis::Z, zero),
        (py, Axis::Z, zero),
    ]
}

/// The largest |u − H x| over the nodes, mm, and the largest |σ| over the tets and the nodes, Pa, of
/// the free block of `material` at the uniform temperature `t`.
fn free_block(mesh: &VolumeMesh, material: &GeneralMaterial, t: f64, h: &M3) -> (f64, f64) {
    let per_tet = vec![material; mesh.tets.len()];
    let loads = Loads {
        temperature: &vec![Temperature::new(t); mesh.nodes.len()],
        t_ref: Temperature::new(T_REF),
        body_force: &vec![[BodyForce::default(); 3]; mesh.nodes.len()],
    };
    let extra = ExtraLoads::default();
    let u =
        solve_elastic_general(mesh, &per_tet, &loads, &extra, &three_two_one(mesh)).expect("solve");
    let mut du = 0.0_f64;
    for (un, p) in u.iter().zip(&mesh.nodes) {
        let want = apply(h, mm(p));
        for c in 0..3 {
            du = du.max((un[c].value() - want[c]).abs());
        }
    }
    let sigma = element_stress_general(mesh, &per_tet, &loads, &u).expect("stress");
    let at_nodes = stress_at_nodes_general(mesh, &per_tet, &loads, &u).expect("nodal stress");
    let ds = sigma
        .iter()
        .chain(at_nodes.values().flatten().map(|(_, s)| s))
        .flatten()
        .fold(0.0_f64, |m, s| m.max(s.value().abs()));
    (du, ds)
}

/// A free isotropic block taken from the stress-free temperature to T: every direction strains by the
/// area under the table between the two, and there is no stress. Warming across two table points, and
/// cooling to the table's first point.
#[test]
fn free_block_expands_by_the_integral_of_alpha() {
    let material = isotropic_with_curve(&TABLE);
    for (order, mesh) in cubes() {
        for (t, strain) in [(T_HOT, STRAIN_HOT), (T_COLD, STRAIN_COLD), (T_REF, 0.0)] {
            let h: M3 =
                std::array::from_fn(|i| std::array::from_fn(|j| if i == j { strain } else { 0.0 }));
            let (du, ds) = free_block(&mesh, &material, t, &h);
            let scale = STRAIN_HOT * SIDE_MM;
            let stress_scale = E_PA * STRAIN_HOT;
            println!(
                "free block with a curve, {order}, {T_REF} K to {t} K: strain {strain:.4e}; max |u − εx| = \
                 {:.2e} of the hot case's εL, max |σ| = {:.2e} of E ε",
                du / scale,
                ds / stress_scale
            );
            assert!(
                du <= DISPLACEMENT_REL * scale,
                "{order}, {t} K: u off by {du} mm"
            );
            assert!(
                ds <= STRESS_REL * stress_scale,
                "{order}, {t} K: stress {ds} Pa"
            );
        }
    }
}

/// The same per axis: an orthotropic solid whose three axes each have their own table. Along axis 1 the
/// coefficient is constant at −0.5e-6 (strain −0.5 × 50 = −25, in 1e-6); along axis 2 it is `TABLE`
/// (162.5); along axis 3 it falls linearly from 30e-6 at 273.15 K to 10e-6 at 353.15 K, so it is 27.5 at
/// 283.15 K and 15 at 333.15 K and the strain is 50 × (27.5 + 15)/2 = 1062.5. In the part's frame the
/// strain is `R diag(ε) Rᵀ`; the block is held at three nodes, so `u = H x` with `H` upper triangular
/// and `ε` its symmetric part (`tests/general_material.rs`).
#[test]
fn orthotropic_curve_expands_each_axis_by_its_own_integral() {
    const STRAINS: [f64; 3] = [-25.0e-6, STRAIN_HOT, 1062.5e-6];
    // Axis 3's line, sampled where `TABLE` has its points: 30 − 20 (T − 273.15)/80.
    let third = [30.0e-6, 25.0e-6, 20.0e-6, 10.0e-6];
    let points: Vec<(Temperature, [Cte; 3])> = TABLE
        .iter()
        .zip(third)
        .map(|(&(t, a2), a3)| {
            (
                Temperature::new(t),
                [Cte::new(-0.5e-6), Cte::new(a2), Cte::new(a3)],
            )
        })
        .collect();
    let stiffness = EngineeringConstants {
        e: [130e9, 10e9, 8e9].map(Stress::new),
        nu12: Ratio::new(0.28),
        nu13: Ratio::new(0.30),
        nu23: Ratio::new(0.40),
        g12: Stress::new(5e9),
        g23: Stress::new(3.5e9),
        g31: Stress::new(4.5e9),
    }
    .stiffness()
    .expect("physical constants");
    for (name, r) in [
        ("the part's axes", rotation([0.0, 0.0, 1.0], 0.0)),
        (
            "30 degrees about z",
            rotation([0.0, 0.0, 1.0], std::f64::consts::PI / 6.0),
        ),
        (
            "50 degrees about (1, −1, 2)",
            rotation([1.0, -1.0, 2.0], 50.0_f64.to_radians()),
        ),
    ] {
        let axis = |a: usize| [0, 1, 2].map(|i| Ratio::new(r[i][a]));
        let material = GeneralMaterial {
            stiffness,
            expansion: Expansion::Curve(ExpansionCurve::principal(&points)),
            frame: MaterialFrame {
                x: axis(0),
                y: axis(1),
                z: axis(2),
            },
        };
        let principal: M3 =
            std::array::from_fn(|i| std::array::from_fn(|j| if i == j { STRAINS[i] } else { 0.0 }));
        let eps = mul(&mul(&r, &principal), &transpose(&r));
        let h: M3 = [
            [eps[0][0], 2.0 * eps[0][1], 2.0 * eps[0][2]],
            [0.0, eps[1][1], 2.0 * eps[1][2]],
            [0.0, 0.0, eps[2][2]],
        ];
        for (order, mesh) in cubes() {
            let (du, ds) = free_block(&mesh, &material, T_HOT, &h);
            let scale = STRAINS[2] * SIDE_MM;
            let stress_scale = 130e9 * STRAINS[2];
            println!(
                "orthotropic curve, {order}, frame {name}: strains {STRAINS:?} along the material axes; \
                 max |u − Hx| = {:.2e} of ε₃L, max |σ| = {:.2e} of E₁ε₃",
                du / scale,
                ds / stress_scale
            );
            assert!(
                du <= DISPLACEMENT_REL * scale,
                "{order}, {name}: u off by {du} mm"
            );
            assert!(
                ds <= STRESS_REL * stress_scale,
                "{order}, {name}: stress {ds} Pa"
            );
        }
    }
}

/// A block clamped on z = 0 with a temperature that varies through it.
fn clamped(mesh: &VolumeMesh) -> (Vec<Temperature>, Vec<(usize, Axis, Length)>) {
    let temperature = mesh
        .nodes
        .iter()
        .map(|p| {
            let [x, y, z] = mm(p);
            Temperature::new(T_REF + 1.5 * x - 0.4 * y + 0.05 * z * z)
        })
        .collect();
    let mut fixed = Vec::new();
    for (n, p) in mesh.nodes.iter().enumerate() {
        if mm(p)[2] == 0.0 {
            fixed.extend(AXES.map(|axis| (n, axis, Length::new(0.0))));
        }
    }
    (temperature, fixed)
}

/// A table that holds one coefficient at every point is that constant coefficient: the clamped block
/// under a temperature field gives the displacement, stress and reactions of the constant-α general
/// material, and the displacement of the isotropic solve, to round-off.
#[test]
fn a_constant_table_is_the_constant_coefficient() {
    const ALPHA: f64 = 23e-6;
    let table = isotropic_with_curve(&[
        (250.0, ALPHA),
        (300.0, ALPHA),
        (320.0, ALPHA),
        (400.0, ALPHA),
    ]);
    let isotropic = ElasticMaterial {
        e: Stress::new(E_PA),
        nu: Ratio::new(NU),
        alpha: Cte::new(ALPHA),
    };
    let constant = GeneralMaterial::isotropic(isotropic);
    for (order, mesh) in cubes() {
        let (temperature, fixed) = clamped(&mesh);
        let loads = Loads {
            temperature: &temperature,
            t_ref: Temperature::new(T_REF),
            body_force: &vec![[BodyForce::default(); 3]; mesh.nodes.len()],
        };
        let extra = ExtraLoads::default();
        let run = |material: &GeneralMaterial| {
            let per_tet = vec![material; mesh.tets.len()];
            let u = solve_elastic_general(&mesh, &per_tet, &loads, &extra, &fixed).expect("solve");
            let sigma = element_stress_general(&mesh, &per_tet, &loads, &u).expect("stress");
            let at_nodes =
                stress_at_nodes_general(&mesh, &per_tet, &loads, &u).expect("nodal stress");
            let force = reactions_general(&mesh, &per_tet, &loads, &extra, &u).expect("reactions");
            let u: Vec<f64> = u.iter().flatten().map(|c| c.value()).collect();
            let stress: Vec<f64> = sigma
                .iter()
                .chain(at_nodes.values().flatten().map(|(_, s)| s))
                .flatten()
                .map(|s| s.value())
                .collect();
            let force: Vec<f64> = force.iter().flatten().map(|f| f.value()).collect();
            (u, stress, force)
        };
        let max = |v: &[f64]| v.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
        let differ = |a: &[f64], b: &[f64]| {
            assert_eq!(a.len(), b.len());
            a.iter()
                .zip(b)
                .fold(0.0_f64, |m, (x, y)| m.max((x - y).abs()))
        };
        let (u_t, s_t, f_t) = run(&table);
        let (u_c, s_c, f_c) = run(&constant);
        let u_iso: Vec<f64> =
            solve_elastic(&mesh, &vec![isotropic; mesh.tets.len()], &loads, &fixed)
                .expect("isotropic solve")
                .iter()
                .flatten()
                .map(|c| c.value())
                .collect();
        let (du, ds, df) = (
            differ(&u_t, &u_c).max(differ(&u_t, &u_iso)) / max(&u_c),
            differ(&s_t, &s_c) / max(&s_c),
            differ(&f_t, &f_c) / max(&f_c),
        );
        println!(
            "constant table, {order}: u differs by {du:.2e} of max |u| ({:.3e} mm), stress by {ds:.2e} of \
             max |σ|, reactions by {df:.2e} of the largest",
            max(&u_c)
        );
        assert!(max(&u_c) > 1e-3, "the case is loaded");
        assert!(du <= DISPLACEMENT_REL, "{order}: u differs by {du}");
        assert!(ds <= STRESS_REL, "{order}: stress differs by {ds}");
        assert!(df <= FORCE_REL, "{order}: reactions differ by {df}");
    }
}

/// Where the integral is evaluated when the temperature varies (ADR-0065), on a block held at every
/// node (u = 0) with T = t₀ + g z and a coefficient linear in temperature, α = a + b (T − t₀), so that
/// the thermal strain `ε(z) = a g z + b g² z²/2` is quadratic in z:
///
/// - the stress at a node is `−C ε(T_node)`: isotropic, `−E ε/(1 − 2ν)` on the diagonal, no shear;
/// - the stress at a Tet10's centroid is the same with the temperature interpolated there;
/// - the thermal load is integrated at the quadrature points: its work on the virtual displacement
///   `v = (0, 0, z)` is `∫ σ_th,zz dV = E/(1 − 2ν) · A · (a g L²/2 + b g² L³/6)`, which the degree-3 rule
///   gets exactly for a quadratic ε; with u = 0 the reactions are minus the load. A Tet4 takes ε at its
///   mean temperature (the one-point rule), so its sum is the midpoint rule's: printed, and bounded by
///   that rule's own error, `b g² h² L A / 24` per unit modulus for cells of height h (the Kuhn tets'
///   centroids sit at a quarter, a half and three quarters of a cell, never farther apart than the cell).
#[test]
fn a_gradient_is_integrated_at_the_quadrature_points_and_read_at_the_nodes() {
    const T0: f64 = 280.0;
    const G_PER_MM: f64 = 2.0; // K/mm: 40 K over the 20 mm block
    const A0: f64 = 2.0e-6;
    const B: f64 = 0.05e-6; // 1/K²
    // Two points: the coefficient is linear between them, and the block's 280 K to 320 K lies inside.
    let table = [
        (270.0, A0 + B * (270.0 - T0)),
        (330.0, A0 + B * (330.0 - T0)),
    ];
    let material = isotropic_with_curve(&table);
    let modulus = E_PA / (1.0 - 2.0 * NU);
    let strain_at = |t: f64| A0 * (t - T0) + 0.5 * B * (t - T0) * (t - T0);
    let side_m = SIDE_MM * 1e-3;
    let g = G_PER_MM * 1e3; // K/m
    let work = modulus
        * side_m
        * side_m
        * (A0 * g * side_m.powi(2) / 2.0 + B * g * g * side_m.powi(3) / 6.0);
    for (order, mesh) in cubes() {
        let quadratic = !mesh.tet_mids.is_empty();
        let per_tet = vec![&material; mesh.tets.len()];
        let temperature: Vec<Temperature> = mesh
            .nodes
            .iter()
            .map(|p| Temperature::new(T0 + G_PER_MM * mm(p)[2]))
            .collect();
        let loads = Loads {
            temperature: &temperature,
            t_ref: Temperature::new(T0),
            body_force: &vec![[BodyForce::default(); 3]; mesh.nodes.len()],
        };
        let u = vec![[Length::new(0.0); 3]; mesh.nodes.len()];
        let stress_scale = modulus * strain_at(T0 + G_PER_MM * SIDE_MM);

        if quadratic {
            let at_nodes =
                stress_at_nodes_general(&mesh, &per_tet, &loads, &u).expect("nodal stress");
            let mut worst = 0.0_f64;
            for &(n, s) in at_nodes.values().flatten() {
                let want = -modulus * strain_at(temperature[n].value());
                for (k, c) in s.iter().enumerate() {
                    let want = if k < 3 { want } else { 0.0 };
                    worst = worst.max((c.value() - want).abs());
                }
            }
            println!(
                "curve under a gradient, {order}: stress at the nodes off −Eε(T_node)/(1 − 2ν) by {:.2e} of \
                 the hot face's",
                worst / stress_scale
            );
            assert!(
                worst <= STRESS_REL * stress_scale,
                "nodal stress off by {worst} Pa"
            );
        }
        // The centroid (Tet10) or the mean nodal temperature (Tet4): the same point for a linear T.
        let sigma = element_stress_general(&mesh, &per_tet, &loads, &u).expect("stress");
        let mut worst = 0.0_f64;
        for (t, s) in mesh.tets.iter().zip(&sigma) {
            let z = t.iter().map(|&i| mm(&mesh.nodes[i])[2]).sum::<f64>() / 4.0;
            let want = -modulus * strain_at(T0 + G_PER_MM * z);
            for (k, c) in s.iter().enumerate() {
                let want = if k < 3 { want } else { 0.0 };
                worst = worst.max((c.value() - want).abs());
            }
        }
        println!(
            "curve under a gradient, {order}: element stress off −Eε(T_centroid)/(1 − 2ν) by {:.2e} of the \
             hot face's",
            worst / stress_scale
        );
        assert!(
            worst <= STRESS_REL * stress_scale,
            "{order}: element stress off by {worst} Pa"
        );

        let force = reactions_general(&mesh, &per_tet, &loads, &ExtraLoads::default(), &u)
            .expect("reactions");
        // −Σ v · r with v = (0, 0, z), z in m.
        let got: f64 = -mesh
            .nodes
            .iter()
            .zip(&force)
            .map(|(p, f)| mm(p)[2] * 1e-3 * f[2].value())
            .sum::<f64>();
        let off = (got - work).abs() / work;
        println!(
            "curve under a gradient, {order}: the load's work on v = (0, 0, z) is {got:.9e} N·m, closed \
             form {work:.9e} N·m, off by {off:.2e}"
        );
        if quadratic {
            assert!(
                off <= FORCE_REL,
                "the degree-3 rule integrates a quadratic strain: off by {off}"
            );
        } else {
            let h = H_MM * 1e-3;
            let midpoint = modulus * B * g * g * h * h * side_m * side_m * side_m / 24.0;
            assert!(
                (got - work).abs() <= midpoint,
                "Tet4's one-point rule is off by {} N·m, its own bound is {midpoint} N·m",
                (got - work).abs()
            );
            assert!(
                off > FORCE_REL,
                "Tet4 takes ε at the mean temperature, not its integral"
            );
        }
    }
}

/// A temperature outside the table is an error naming the temperature and the node; so is a stress-free
/// temperature outside it; nothing is extrapolated. A table that is not one is refused.
#[test]
fn a_temperature_outside_the_table_is_an_error_naming_it() {
    let material = isotropic_with_curve(&TABLE);
    let mesh = kuhn_box([CELLS; 3], H_MM);
    let per_tet = vec![&material; mesh.tets.len()];
    let body = vec![[BodyForce::default(); 3]; mesh.nodes.len()];
    let fixed = three_two_one(&mesh);
    let extra = ExtraLoads::default();
    let zero = vec![[Length::new(0.0); 3]; mesh.nodes.len()];

    // One node 0.5 K above the table's last point.
    let mut temperature = vec![Temperature::new(300.0); mesh.nodes.len()];
    temperature[5] = Temperature::new(353.65);
    let loads = Loads {
        temperature: &temperature,
        t_ref: Temperature::new(T_REF),
        body_force: &body,
    };
    let outside = |err: Error, node: Option<usize>, t: f64| {
        match &err {
            Error::OutsideCurve {
                temperature,
                node: at,
                min,
                max,
            } => {
                assert_eq!(temperature.value(), t);
                assert_eq!(*at, node);
                assert_eq!((min.value(), max.value()), (273.15, 353.15));
            }
            other => panic!("want OutsideCurve, got {other:?}"),
        }
        let text = err.to_string();
        assert!(
            text.contains(&t.to_string()),
            "names the temperature: {text}"
        );
        assert!(
            text.contains("273.15") && text.contains("353.15"),
            "names the table: {text}"
        );
    };
    outside(
        solve_elastic_general(&mesh, &per_tet, &loads, &extra, &fixed).expect_err("solve"),
        Some(5),
        353.65,
    );
    outside(
        element_stress_general(&mesh, &per_tet, &loads, &zero).expect_err("stress"),
        Some(5),
        353.65,
    );
    outside(
        reactions_general(&mesh, &per_tet, &loads, &extra, &zero).expect_err("reactions"),
        Some(5),
        353.65,
    );
    // On a Tet10 mesh the nodal stress reads each node's own temperature: a mid-edge node outside the
    // table is named too.
    let mesh10 = promote_tet10(mesh.clone());
    let mid = mesh10.nodes.len() - 1;
    let mut temperature10 = vec![Temperature::new(300.0); mesh10.nodes.len()];
    temperature10[mid] = Temperature::new(272.0);
    let loads10 = Loads {
        temperature: &temperature10,
        t_ref: Temperature::new(T_REF),
        body_force: &vec![[BodyForce::default(); 3]; mesh10.nodes.len()],
    };
    let zero10 = vec![[Length::new(0.0); 3]; mesh10.nodes.len()];
    outside(
        stress_at_nodes_general(&mesh10, &per_tet, &loads10, &zero10).expect_err("nodal stress"),
        Some(mid),
        272.0,
    );
    outside(
        solve_elastic_general(&mesh10, &per_tet, &loads10, &extra, &fixed).expect_err("solve"),
        Some(mid),
        272.0,
    );

    // The stress-free temperature below the table, every node inside it.
    let inside = vec![Temperature::new(300.0); mesh.nodes.len()];
    let loads = Loads {
        temperature: &inside,
        t_ref: Temperature::new(270.0),
        body_force: &body,
    };
    outside(
        solve_elastic_general(&mesh, &per_tet, &loads, &extra, &fixed).expect_err("solve"),
        None,
        270.0,
    );
    // The table's own function refuses the same way.
    let curve = ExpansionCurve::isotropic(&kelvin(&TABLE));
    assert!(matches!(
        curve.strain(Temperature::new(T_REF), Temperature::new(400.0)),
        Err(Error::OutsideCurve { node: None, .. })
    ));
    let strain = curve
        .strain(Temperature::new(T_REF), Temperature::new(T_HOT))
        .expect("inside the table");
    assert!((strain[1][1].value() - STRAIN_HOT).abs() <= STRAIN_REL * STRAIN_HOT);

    // Not a table: one point, a temperature that does not increase, a tensor that is not symmetric.
    let refused = |points: &[(f64, f64)], word: &str| match isotropic_with_curve(points).check() {
        Err(Error::Material { detail }) => assert!(detail.contains(word), "{detail}"),
        other => panic!("want a refusal naming {word:?}, got {other:?}"),
    };
    refused(&[(300.0, 1e-6)], "at least two points");
    refused(&[(300.0, 1e-6), (300.0, 2e-6)], "strictly increasing");
    refused(
        &[(300.0, 1e-6), (290.0, 2e-6), (310.0, 2e-6)],
        "strictly increasing",
    );
    refused(&[(300.0, 1e-6), (f64::NAN, 2e-6)], "finite");
    let mut skew = ExpansionCurve::isotropic(&kelvin(&TABLE));
    skew.points[1].1[0][1] = Cte::new(1e-6);
    assert!(matches!(skew.check(), Err(Error::Material { .. })));
}

/// Review of the row: ADR-0065 takes a Tet10 quadrature point's interpolated temperature at the table's
/// end when it leaves the table (every nodal temperature being inside). The case: corners at
/// `t_max − d`, mid-edge nodes at `t_max`; the centroid's shape functions are −1/8 at each corner and 1/4
/// at each mid-edge node, so the centroid is at −(t_max − d)/2 + 3 t_max/2 = t_max + d/2, outside.
#[test]
fn a_quadrature_point_past_the_table_is_taken_at_its_end() {
    // The strain at the table's end: `STRAIN_HOT` and the rest of the last piece, 333.15 → 353.15:
    // 20 × (4.5 + 5.0)/2 = 95, so 257.5, in 1e-6. Held at u = 0 an isotropic solid answers a thermal
    // strain ε with σ_xx = σ_yy = σ_zz = −E ε / (1 − 2ν) = −140e9 × 257.5e-6 = −36.05 MPa and no shear.
    // A coefficient held past the end instead (5e-6 over the centroid's 4 K) would give 277.5: 7.8% more.
    let (t_max, d) = (353.15, 8.0);
    let strain_end = 257.5e-6;
    let want = -E_PA / (1.0 - 2.0 * NU) * strain_end;

    let linear = kuhn_box([1; 3], H_MM);
    let corners = linear.nodes.len();
    let mesh = promote_tet10(linear);
    let material = isotropic_with_curve(&TABLE);
    let per_tet = vec![&material; mesh.tets.len()];
    let body = vec![[BodyForce::default(); 3]; mesh.nodes.len()];
    let temperature: Vec<Temperature> = (0..mesh.nodes.len())
        .map(|n| Temperature::new(if n < corners { t_max - d } else { t_max }))
        .collect();
    let loads = Loads {
        temperature: &temperature,
        t_ref: Temperature::new(T_REF),
        body_force: &body,
    };
    let zero = vec![[Length::new(0.0); 3]; mesh.nodes.len()];
    let sigma =
        element_stress_general(&mesh, &per_tet, &loads, &zero).expect("every node is inside");
    for (e, s) in sigma.iter().enumerate() {
        for (c, s) in s.iter().enumerate() {
            let target = if c < 3 { want } else { 0.0 };
            assert!(
                (s.value() - target).abs() <= STRESS_REL * want.abs(),
                "tet {e} component {c}: {} Pa, want {target} Pa",
                s.value()
            );
        }
    }
}
