//! O4 (plan #2980): the incompatible-mode Hex8 bends. The tip of a 10 × 10 × 200 mm cantilever, 2 elements
//! through the thickness, is within `CANTILEVER_TIP_REL` of Euler–Bernoulli; the constant-strain patch
//! holds on a regular and a distorted brick; and a statically determinate bar with ΔT linear through the
//! thickness bends stress-free to curvature α·dT/dx.
//!
//! oracle: closed-form Euler–Bernoulli cantilever under a uniform load, tip u = wL⁴/(8EI) (Timoshenko and
//! Gere, *Mechanics of Materials*); closed-form the linear-u patch and the thermal-curvature bar
//! (u_x = −κz²/2, u_z = κ(x − x_c)z at ν = 0, κ = α·dT/dx; Taylor, Beresford and Wilson 1976, IJNME 10).
//!
//! Written before the formulation exists: until #3000 adds `Hex8::Incompatible`, `incompatible()` returns
//! `Hex8::Full` and every test is ignored; #3001 switches it and removes the guards.

mod common;
#[path = "common/hex.rs"]
mod hex;
mod tolerances;

use common::Xyz;
use rumi_core::{BodyForce, Cte, Length, Ratio, Stress, Temperature};
use rumi_fem::{ElasticMaterial, ElasticOptions, Hex8, Loads, solve_elastic_with};
use rumi_mesh::{Axis, VolumeMesh};

/// Young's modulus, in Pa: aluminium-like.
const E_PA: f64 = 70e9;
/// Poisson's ratio of the patch test, away from incompressibility.
const NU_PATCH: f64 = 0.3;
/// Reference temperature, in K.
const T_REF: f64 = 293.15;
/// Uniform lateral body force of the cantilever, in N/m³ (a tip deflection of about 0.3 mm).
const CANTILEVER_B: f64 = 1e6;
/// Coefficient of thermal expansion, in 1/K, of the curvature bar.
const ALPHA: f64 = 23e-6;
/// Temperature gradient through the thickness (x) of the curvature bar, in K/mm.
const GRADIENT_K_PER_MM: f64 = 1.0;
/// The box of the patch meshes, in mm.
const SIZE_MM: Xyz = [10.0, 10.0, 20.0];
/// Interior node (1, 1, 1) of the distorted patch moves by this, in mm: off every grid line, still convex.
const MOVED_MM: Xyz = [1.1, -0.9, 1.7];
/// The linear displacement of the patch: u = G x, in mm, with x in mm.
const GRADIENT: [Xyz; 3] = [
    [1.0e-3, 2.0e-4, -3.0e-4],
    [-1.5e-4, 8.0e-4, 5.0e-4],
    [4.0e-4, -2.5e-4, 1.2e-3],
];
const AXES: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

/// The options of the incompatible-mode Hex8. `Hex8::Full` until #3000 adds the variant (#3001 switches).
fn incompatible() -> ElasticOptions {
    let mut options = ElasticOptions::default();
    options.hex8 = Hex8::Full;
    options
}

fn material(alpha: f64, nu: f64) -> ElasticMaterial {
    ElasticMaterial {
        e: Stress::new(E_PA),
        nu: Ratio::new(nu),
        alpha: Cte::new(alpha),
    }
}

/// Solve with the isotropic material on every cell, nodal `temperature(x)` and body force `b`.
fn solve(
    mesh: &VolumeMesh,
    mat: ElasticMaterial,
    temperature: impl Fn(Xyz) -> f64,
    b: [f64; 3],
    fixed: &[(usize, Axis, Length)],
) -> Vec<[Length; 3]> {
    let n = mesh.nodes.len();
    let temps: Vec<Temperature> = (0..n)
        .map(|i| Temperature::new(temperature(common::xyz(mesh, i))))
        .collect();
    let body = vec![b.map(BodyForce::new); n];
    let loads = Loads {
        temperature: &temps,
        t_ref: Temperature::new(T_REF),
        body_force: &body,
    };
    solve_elastic_with(
        mesh,
        &vec![mat; hex::cell_count(mesh)],
        &loads,
        fixed,
        &incompatible(),
    )
    .expect("solve")
}

#[test]
#[ignore = "#3001: Hex8::Incompatible lands in #2999 and #3000"]
fn cantilever_tip_within_two_percent() {
    let mesh = hex::cantilever_brick();
    let [h_mm, w_mm, l_mm] = hex::CANTILEVER_SIZE_MM;
    let zero = Length::new(0.0);
    let fixed: Vec<(usize, Axis, Length)> = mesh
        .face_nodes("z0", false)
        .into_iter()
        .flat_map(|i| AXES.map(|a| (i, a, zero)))
        .collect();
    let u = solve(
        &mesh,
        material(0.0, 0.0),
        |_| T_REF,
        [CANTILEVER_B, 0.0, 0.0],
        &fixed,
    );
    let tip = mesh.face_nodes("z1", false);
    assert!(!tip.is_empty(), "no tip nodes");
    let tip_mm = tip.iter().map(|&i| u[i][0].value()).sum::<f64>() / tip.len() as f64;
    // w = b·A per length, I = w_y h³/12 for bending in x (thickness h, width w_y); all in m.
    let (h, wy, l) = (
        Length::new(h_mm).m(),
        Length::new(w_mm).m(),
        Length::new(l_mm).m(),
    );
    let (load, inertia) = (CANTILEVER_B * h * wy, wy * h.powi(3) / 12.0);
    let eb_mm = Length::from_m(load * l.powi(4) / (8.0 * E_PA * inertia)).value();
    let ratio = tip_mm / eb_mm;
    println!(
        "Hex8 cantilever: tip u_x {tip_mm:.5e} mm, Euler-Bernoulli {eb_mm:.5e} mm, ratio {ratio:.4}"
    );
    assert!(
        (ratio - 1.0).abs() <= tolerances::CANTILEVER_TIP_REL,
        "tip ratio {ratio}"
    );
}

/// Every node of `mesh` holds the linear displacement u = G x on a fully prescribed boundary.
fn assert_patch(mesh: &VolumeMesh, what: &str) {
    let linear = |p: Xyz| [0, 1, 2].map(|c| (0..3).map(|k| GRADIENT[c][k] * p[k]).sum::<f64>());
    let fixed: Vec<(usize, Axis, Length)> = hex::boundary_nodes(mesh)
        .into_iter()
        .flat_map(|i| {
            let u = linear(common::xyz(mesh, i));
            AXES.into_iter()
                .enumerate()
                .map(move |(c, a)| (i, a, Length::new(u[c])))
        })
        .collect();
    let u = solve(mesh, material(0.0, NU_PATCH), |_| T_REF, [0.0; 3], &fixed);
    let (mut worst, mut largest) = (0.0_f64, 0.0_f64);
    for (i, ui) in u.iter().enumerate() {
        let want = linear(common::xyz(mesh, i));
        for c in 0..3 {
            worst = worst.max((ui[c].value() - want[c]).abs());
            largest = largest.max(want[c].abs());
        }
    }
    println!("{what}: worst nodal error {worst:.3e} mm of {largest:.3e} mm");
    assert!(
        worst <= tolerances::DISPLACEMENT_REL * largest,
        "{what}: error {worst} mm of {largest} mm"
    );
}

#[test]
#[ignore = "#3001: Hex8::Incompatible lands in #2999 and #3000"]
fn incompatible_modes_pass_the_patch() {
    assert_patch(&hex::brick([2, 2, 2], SIZE_MM, None), "regular brick");
    assert_patch(
        &hex::brick([2, 2, 2], SIZE_MM, Some(MOVED_MM)),
        "brick, interior node moved",
    );
}

#[test]
#[ignore = "#3001: Hex8::Incompatible lands in #2999 and #3000"]
fn linear_gradient_bends_stress_free() {
    let cells = hex::CANTILEVER_CELLS;
    let mesh = hex::cantilever_brick();
    let [w_mm, _, _] = hex::CANTILEVER_SIZE_MM;
    let xc = 0.5 * w_mm;
    let zero = Length::new(0.0);
    // Statically determinate: the origin held, the x-axis corner in y and z, the y-axis corner in z.
    let o = hex::node(cells, 0, 0, 0);
    let a = hex::node(cells, cells[0], 0, 0);
    let b = hex::node(cells, 0, cells[1], 0);
    let fixed = [
        (o, Axis::X, zero),
        (o, Axis::Y, zero),
        (o, Axis::Z, zero),
        (a, Axis::Y, zero),
        (a, Axis::Z, zero),
        (b, Axis::Z, zero),
    ];
    let u = solve(
        &mesh,
        material(ALPHA, 0.0),
        |p| T_REF + GRADIENT_K_PER_MM * (p[0] - xc),
        [0.0; 3],
        &fixed,
    );
    // Thermal strain is isotropic, so ν = 0 does not remove the in-plane expansion. With κ = α·dT/dx
    // in 1/mm and x′ = x − x_c the stress-free field is
    // u_x = κ (x′² − y² − z²)/2, u_y = κ x′ y, u_z = κ x′ z,
    // plus the rigid motion the six supports leave. The origin is held, so the translation is −u(o).
    // The x-axis corner holds u_y = u_z = 0 and the y-axis corner u_z = 0, where the field is already
    // zero, so no rotation is left. Only u_x(o) is non-zero.
    let kappa = ALPHA * GRADIENT_K_PER_MM;
    let field = |p: Xyz| {
        let xp = p[0] - xc;
        [
            0.5 * kappa * (xp * xp - p[1] * p[1] - p[2] * p[2]),
            kappa * xp * p[1],
            kappa * xp * p[2],
        ]
    };
    let shift = field(common::xyz(&mesh, o));
    let exact = |p: Xyz| {
        let f = field(p);
        [f[0] - shift[0], f[1] - shift[1], f[2] - shift[2]]
    };
    let (mut worst, mut largest) = (0.0_f64, 0.0_f64);
    for (i, ui) in u.iter().enumerate() {
        let want = exact(common::xyz(&mesh, i));
        for c in 0..3 {
            worst = worst.max((ui[c].value() - want[c]).abs());
            largest = largest.max(want[c].abs());
        }
    }
    println!("thermal bend: worst nodal error {worst:.3e} mm of {largest:.3e} mm");
    assert!(
        worst <= tolerances::DISPLACEMENT_REL * largest,
        "error {worst} mm of {largest} mm"
    );
}
