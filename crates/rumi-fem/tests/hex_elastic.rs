//! O2 (plan #2980): thermo-elasticity on scripted Hex8 bricks and Wedge6 columns, full integration. A linear
//! u on every boundary node is reproduced (also with one interior node moved, Irons' patch), a uniform ΔT on
//! a body held statically determinate expands it freely, a manufactured u converges at the theoretical rate
//! on three halvings, and the tip of a 10 × 10 × 200 mm cantilever is measured against Euler–Bernoulli.
//!
//! oracle: closed-form a linear u is in the span of the trilinear (hex) and linear-by-linear (wedge)
//! elements and the free thermal expansion u = α ΔT (x − x₀) is linear too, so every node holds it to
//! round-off; property MMS observed order, O(h²) in L2 and O(h) in the H1 seminorm (Brenner and Scott,
//! *The Mathematical Theory of Finite Element Methods*, ch. 4–5; R2's bounds); measurement the locking
//! ratio, tip u_x over wL⁴/(8EI) (Timoshenko and Gere, *Mechanics of Materials*), recorded and asserted
//! only in (0, 1].

mod common;
#[path = "common/hex.rs"]
mod hex;
mod tolerances;

use std::f64::consts::PI;

use common::Xyz;
use rumi_core::{BodyForce, Cte, Length, Ratio, Stress, Temperature};
use rumi_fem::{ElasticMaterial, Loads, solve_elastic};
use rumi_mesh::{Axis, VolumeMesh, write_vtk};

/// The box of the patch and MMS meshes, in mm.
const SIZE_MM: Xyz = [10.0, 10.0, 20.0];
/// Cells per axis of the coarsest MMS mesh; each halving doubles every count.
const COARSE: [usize; 3] = [2, 2, 4];
/// Halvings of the MMS mesh: four meshes.
const HALVINGS: usize = 3;
/// Young's modulus, in Pa, and Poisson's ratio: aluminium-like, away from incompressibility.
const E_PA: f64 = 70e9;
const NU: f64 = 0.3;
/// Coefficient of thermal expansion, in 1/K, for the free-expansion case.
const ALPHA: f64 = 23e-6;
/// Uniform temperature rise of the free-expansion case, in K.
const DELTA_T: f64 = 100.0;
/// Reference temperature, in K.
const T_REF: f64 = 293.15;
/// Cells per axis of the patch and free-expansion meshes.
const FREE_CELLS: [usize; 3] = [2, 2, 2];
/// Interior node (1, 1, 1) of the patch meshes moves by this, in mm: off every grid line, still convex cells.
const MOVED_MM: Xyz = [1.1, -0.9, 1.7];
/// The linear displacement of the patch tests: u = G x, in mm, with x in mm (so G is dimensionless).
const GRADIENT: [Xyz; 3] = [
    [1.0e-3, 2.0e-4, -3.0e-4],
    [-1.5e-4, 8.0e-4, 5.0e-4],
    [4.0e-4, -2.5e-4, 1.2e-3],
];
/// Amplitude of the manufactured displacement, in mm.
const AMPLITUDE: f64 = 0.01;
/// Wavenumbers across (x, y) and along z, in 1/mm: a quarter wave over the 10 mm section and over the 20 mm
/// length.
const K: Xyz = [PI / 20.0, PI / 20.0, PI / 40.0];
/// Phase of each factor, in rad, per component `[u_x, u_y, u_z]`: different per component, none a multiple of
/// π/2, so no face has u = 0 or a zero gradient.
const PHASE: [Xyz; 3] = [
    [PI / 6.0, PI / 5.0, PI / 7.0],
    [PI / 5.0, PI / 7.0, PI / 6.0],
    [PI / 7.0, PI / 6.0, PI / 5.0],
];
/// Pa/mm → Pa/m (= N/m³), for the divergence of the stress.
const PER_MM_IN_PER_M: f64 = 1e3;
/// Uniform lateral body force of the cantilever, in N/m³ (a tip deflection of about 0.3 mm).
const CANTILEVER_B: f64 = 1e6;

fn material(alpha: f64, nu: f64) -> ElasticMaterial {
    ElasticMaterial {
        e: Stress::new(E_PA),
        nu: Ratio::new(nu),
        alpha: Cte::new(alpha),
    }
}

/// Solve with the isotropic material on every cell, a uniform `temperature`, body force `b(x)` per node.
fn solve(
    mesh: &VolumeMesh,
    mat: ElasticMaterial,
    temperature: f64,
    b: impl Fn(Xyz) -> [BodyForce; 3],
    fixed: &[(usize, Axis, Length)],
) -> Vec<[Length; 3]> {
    let n = mesh.nodes.len();
    let body: Vec<[BodyForce; 3]> = (0..n).map(|i| b(common::xyz(mesh, i))).collect();
    let loads = Loads {
        temperature: &vec![Temperature::new(temperature); n],
        t_ref: Temperature::new(T_REF),
        body_force: &body,
    };
    solve_elastic(mesh, &vec![mat; hex::cell_count(mesh)], &loads, fixed).expect("solve")
}

const AXES: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

/// Every node of `mesh` holds the linear displacement u = G x within `DISPLACEMENT_REL`, relative to the
/// largest displacement.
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
    let u = solve(
        mesh,
        material(0.0, NU),
        T_REF,
        |_| [BodyForce::new(0.0); 3],
        &fixed,
    );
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

/// A uniform ΔT on `mesh` held statically determinate (the origin fixed, the x-axis corner held in y and z, the
/// y-axis corner in z): u = α ΔT x.
fn assert_free_expansion(mesh: &VolumeMesh, what: &str) {
    // Corners by the builders' grid index (x fastest), so no coordinate is compared.
    let o = hex::node(FREE_CELLS, 0, 0, 0);
    let a = hex::node(FREE_CELLS, FREE_CELLS[0], 0, 0);
    let b = hex::node(FREE_CELLS, 0, FREE_CELLS[1], 0);
    let zero = Length::new(0.0);
    let fixed = [
        (o, Axis::X, zero),
        (o, Axis::Y, zero),
        (o, Axis::Z, zero),
        (a, Axis::Y, zero),
        (a, Axis::Z, zero),
        (b, Axis::Z, zero),
    ];
    let u = solve(
        mesh,
        material(ALPHA, NU),
        T_REF + DELTA_T,
        |_| [BodyForce::new(0.0); 3],
        &fixed,
    );
    let (mut worst, mut largest) = (0.0_f64, 0.0_f64);
    for (i, ui) in u.iter().enumerate() {
        let p = common::xyz(mesh, i);
        for c in 0..3 {
            let want = ALPHA * DELTA_T * p[c];
            worst = worst.max((ui[c].value() - want).abs());
            largest = largest.max(want.abs());
        }
    }
    println!("{what}: worst nodal error {worst:.3e} mm of {largest:.3e} mm");
    assert!(
        worst <= tolerances::DISPLACEMENT_REL * largest,
        "{what}: error {worst} mm of {largest} mm"
    );
}

/// The sines and cosines of each factor of component `c` at `p` (mm).
fn factors(c: usize, p: Xyz) -> (Xyz, Xyz) {
    let arg = [0, 1, 2].map(|i| K[i] * p[i] + PHASE[c][i]);
    (arg.map(f64::sin), arg.map(f64::cos))
}

/// Component `c` of the manufactured displacement, in mm: a product of sines.
fn exact(c: usize, p: Xyz) -> f64 {
    let (s, _) = factors(c, p);
    AMPLITUDE * s[0] * s[1] * s[2]
}

/// The gradient of component `c`, dimensionless (mm/mm).
fn exact_grad(c: usize, p: Xyz) -> Xyz {
    let (s, co) = factors(c, p);
    [0, 1, 2].map(|i| {
        let others: f64 = (0..3).filter(|&j| j != i).map(|j| s[j]).product();
        AMPLITUDE * K[i] * co[i] * others
    })
}

/// The Hessian of component `c`, in 1/mm.
fn exact_hessian(c: usize, p: Xyz) -> [Xyz; 3] {
    let (s, co) = factors(c, p);
    [0, 1, 2].map(|i| {
        [0, 1, 2].map(|j| {
            if i == j {
                -K[i] * K[i] * exact(c, p)
            } else {
                let l = 3 - i - j;
                AMPLITUDE * K[i] * K[j] * co[i] * co[j] * s[l]
            }
        })
    })
}

/// b = −∇·σ(u) = −(μ ∇²u + (λ + μ) ∇(∇·u)), in N/m³.
fn body_force(p: Xyz) -> [BodyForce; 3] {
    let lambda = E_PA * NU / ((1.0 + NU) * (1.0 - 2.0 * NU));
    let mu = E_PA / (2.0 * (1.0 + NU));
    let h = [0, 1, 2].map(|c| exact_hessian(c, p));
    [0, 1, 2].map(|i| {
        let laplacian: f64 = (0..3).map(|j| h[i][j][j]).sum();
        let grad_div: f64 = (0..3).map(|c| h[c][c][i]).sum();
        BodyForce::new(-(mu * laplacian + (lambda + mu) * grad_div) * PER_MM_IN_PER_M)
    })
}

/// Write `mesh` with `u` to `target/hex/<name>` (the demo's ParaView files).
fn write_demo_vtk(mesh: &VolumeMesh, u: &[[Length; 3]], name: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/hex");
    std::fs::create_dir_all(&dir).expect("create target/hex");
    let text = write_vtk(mesh, None, Some(u));
    assert!(text.contains("CELL_TYPES"), "{name}: no cells written");
    std::fs::write(dir.join(name), text).expect("write vtk");
}

/// Solve the MMS on four meshes from `build` and assert every halving's observed orders.
fn assert_orders(build: impl Fn([usize; 3]) -> VolumeMesh, what: &str, vtk: &str) {
    let mut results = Vec::new();
    for level in 0..=HALVINGS {
        let cells = COARSE.map(|c| c << level);
        let mesh = build(cells);
        let fixed: Vec<(usize, Axis, Length)> = hex::boundary_nodes(&mesh)
            .into_iter()
            .flat_map(|i| {
                let p = common::xyz(&mesh, i);
                AXES.into_iter()
                    .enumerate()
                    .map(move |(c, a)| (i, a, Length::new(exact(c, p))))
            })
            .collect();
        let u = solve(&mesh, material(0.0, NU), T_REF, body_force, &fixed);
        // Each component goes through the scalar helper as its value in mm; the vector norms are the root
        // sum of squares of the components'.
        let (mut l2, mut h1) = (0.0, 0.0);
        for c in 0..3 {
            let u_c: Vec<f64> = u.iter().map(|ui| ui[c].value()).collect();
            let e = hex::errors(&mesh, &u_c, |p| exact(c, p), |p| exact_grad(c, p));
            l2 += e.l2 * e.l2;
            h1 += e.h1 * e.h1;
        }
        let e = common::Errors {
            l2: l2.sqrt(),
            h1: h1.sqrt(),
        };
        println!(
            "{what} {cells:?}: {} cells, L2 = {:.4e} mm·mm^1.5, H1 = {:.4e} mm·mm^0.5",
            hex::cell_count(&mesh),
            e.l2,
            e.h1
        );
        results.push(e);
        if level == HALVINGS {
            write_demo_vtk(&mesh, &u, vtk);
        }
    }
    for (level, pair) in results.windows(2).enumerate() {
        let l2 = hex::order_per_halving(pair[0].l2, pair[1].l2);
        let h1 = hex::order_per_halving(pair[0].h1, pair[1].h1);
        println!("{what} halving {level}: L2 order {l2:.3}, H1 order {h1:.3}");
        assert!(
            l2 >= tolerances::L2_ORDER_MIN,
            "{what}: L2 order {l2} at halving {level}"
        );
        assert!(
            h1 >= tolerances::H1_ORDER_MIN,
            "{what}: H1 order {h1} at halving {level}"
        );
    }
}

/// The clamped cantilever's mean tip u_x over wL⁴/(8EI), printed, and asserted in (0, 1].
fn assert_locking_ratio(mesh: &VolumeMesh, what: &str) {
    let [h_mm, w_mm, l_mm] = hex::CANTILEVER_SIZE_MM;
    let zero = Length::new(0.0);
    let fixed: Vec<(usize, Axis, Length)> = hex::nodes_on(mesh, "z0")
        .into_iter()
        .flat_map(|i| AXES.map(|a| (i, a, zero)))
        .collect();
    let u = solve(
        mesh,
        material(0.0, 0.0),
        T_REF,
        |_| {
            [
                BodyForce::new(CANTILEVER_B),
                BodyForce::new(0.0),
                BodyForce::new(0.0),
            ]
        },
        &fixed,
    );
    let tip = hex::nodes_on(mesh, "z1");
    assert!(!tip.is_empty(), "{what}: no tip nodes");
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
    println!("{what}: tip u_x {tip_mm:.5e} mm, Euler-Bernoulli {eb_mm:.5e} mm, ratio {ratio:.4}");
    assert!(ratio > 0.0 && ratio <= 1.0, "{what}: ratio {ratio}");
}

#[test]
#[ignore = "#2994: elasticity assembles hexes and wedges only after #2992"]
fn patch_brick() {
    assert_patch(&hex::brick([2, 2, 2], SIZE_MM, None), "regular brick");
    assert_patch(
        &hex::brick([2, 2, 2], SIZE_MM, Some(MOVED_MM)),
        "brick, interior node moved",
    );
}

#[test]
#[ignore = "#2994: elasticity assembles hexes and wedges only after #2992"]
fn patch_wedge_column() {
    assert_patch(
        &hex::wedge_column([2, 2, 2], SIZE_MM, None),
        "regular wedge column",
    );
    assert_patch(
        &hex::wedge_column([2, 2, 2], SIZE_MM, Some(MOVED_MM)),
        "wedge column, interior node moved",
    );
}

#[test]
#[ignore = "#2994: elasticity assembles hexes and wedges only after #2992"]
fn free_expansion() {
    assert_free_expansion(&hex::brick([2, 2, 2], SIZE_MM, None), "brick");
    assert_free_expansion(
        &hex::brick([2, 2, 2], SIZE_MM, Some(MOVED_MM)),
        "brick, interior node moved",
    );
    assert_free_expansion(&hex::wedge_column([2, 2, 2], SIZE_MM, None), "wedge column");
    assert_free_expansion(
        &hex::wedge_column([2, 2, 2], SIZE_MM, Some(MOVED_MM)),
        "wedge column, interior node moved",
    );
}

#[test]
#[ignore = "#2994: elasticity assembles hexes and wedges only after #2992"]
fn mms_brick() {
    assert_orders(
        |cells| hex::brick(cells, SIZE_MM, None),
        "brick",
        "elastic_brick.vtk",
    );
}

#[test]
#[ignore = "#2994: elasticity assembles hexes and wedges only after #2992"]
fn mms_wedge_column() {
    assert_orders(
        |cells| hex::wedge_column(cells, SIZE_MM, None),
        "wedge column",
        "elastic_wedge_column.vtk",
    );
}

#[test]
#[ignore = "#2994: elasticity assembles hexes and wedges only after #2992"]
fn cantilever_locking_ratio() {
    assert_locking_ratio(&hex::cantilever_brick(), "Hex8 cantilever");
    assert_locking_ratio(&hex::cantilever_wedge(), "Wedge6 cantilever");
}
