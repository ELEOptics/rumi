//! O1 (plan #2980): steady conduction on scripted Hex8 bricks and Wedge6 columns reproduces a linear T
//! exactly (also with one interior node moved, Irons' patch) and converges at the theoretical rate for a
//! manufactured T on three halvings.
//!
//! oracle: closed-form a linear T is in the span of a trilinear (hex) and a linear-by-linear (wedge)
//! element, so every node holds it to round-off; property MMS observed order, O(h²) in L2 and O(h) in the H1
//! seminorm (Brenner and Scott, *The Mathematical Theory of Finite Element Methods*, ch. 4–5; R2's bounds).

mod common;
#[path = "common/hex.rs"]
mod hex;
mod tolerances;

use std::collections::BTreeMap;
use std::f64::consts::PI;

use common::Xyz;
use rumi_core::{Conductivity, HeatGeneration, Temperature};
use rumi_fem::solve_conduction;
use rumi_mesh::{VolumeMesh, write_vtk};

/// The box, in mm.
const SIZE_MM: Xyz = [10.0, 10.0, 20.0];
/// Cells per axis of the coarsest MMS mesh; each halving doubles every count.
const COARSE: [usize; 3] = [2, 2, 4];
/// Halvings of the MMS mesh: four meshes.
const HALVINGS: usize = 3;
/// Conductivity, in W/(m·K).
const K: f64 = 1.0;
/// Base temperature and amplitude of the manufactured field, in K.
const T0: f64 = 300.0;
const AMPLITUDE: f64 = 50.0;
/// Wavenumbers across (x, y) and along z, in 1/mm: a quarter wave over the 10 mm section, a quarter wave
/// over the 20 mm length, offset by `PHASE` rad so no face sits at T0.
const KX: f64 = PI / 20.0;
const KZ: f64 = PI / 40.0;
const PHASE: f64 = PI / 6.0;
/// mm⁻² → m⁻², for the Laplacian.
const PER_MM2_IN_PER_M2: f64 = 1e6;
/// Interior node (1, 1, 1) of the patch meshes moves by this, in mm: off every grid line, still convex cells.
const MOVED_MM: Xyz = [1.1, -0.9, 1.7];

fn exact(p: Xyz) -> f64 {
    T0 + AMPLITUDE
        * (KX * p[0] + PHASE).sin()
        * (KX * p[1] + PHASE).sin()
        * (KZ * p[2] + PHASE).sin()
}

fn exact_grad(p: Xyz) -> Xyz {
    let k = [KX, KX, KZ];
    let s = [0, 1, 2].map(|i| (k[i] * p[i] + PHASE).sin());
    let c = [0, 1, 2].map(|i| (k[i] * p[i] + PHASE).cos());
    [
        AMPLITUDE * k[0] * c[0] * s[1] * s[2],
        AMPLITUDE * k[1] * s[0] * c[1] * s[2],
        AMPLITUDE * k[2] * s[0] * s[1] * c[2],
    ]
}

/// q = −k∇²T = k (2 KX² + KZ²)(T − T0), in W/m³.
fn source(p: Xyz) -> HeatGeneration {
    let factor = (2.0 * KX * KX + KZ * KZ) * PER_MM2_IN_PER_M2;
    HeatGeneration::new(K * factor * (exact(p) - T0))
}

/// Solve with T = `field` fixed on every boundary node and source `q`, one conductivity per cell.
fn solve(
    mesh: &VolumeMesh,
    field: impl Fn(Xyz) -> f64,
    q: impl Fn(Xyz) -> HeatGeneration,
) -> Vec<Temperature> {
    let fixed: BTreeMap<usize, Temperature> = hex::boundary_nodes(mesh)
        .into_iter()
        .map(|i| (i, Temperature::new(field(common::xyz(mesh, i)))))
        .collect();
    let q: Vec<HeatGeneration> = (0..mesh.nodes.len())
        .map(|i| q(common::xyz(mesh, i)))
        .collect();
    solve_conduction(
        mesh,
        &vec![Conductivity::new(K); hex::cell_count(mesh)],
        &q,
        &fixed,
    )
    .expect("solve")
    .temperature
}

/// Every node of `mesh` holds the linear field within `TEMPERATURE_K`.
fn assert_patch(mesh: &VolumeMesh, what: &str) {
    let linear = |p: Xyz| T0 + 2.0 * p[0] - 3.0 * p[1] + 1.5 * p[2];
    let t = solve(mesh, linear, |_| HeatGeneration::new(0.0));
    let worst = (0..mesh.nodes.len())
        .map(|i| (t[i].value() - linear(common::xyz(mesh, i))).abs())
        .fold(0.0, f64::max);
    println!("{what}: worst nodal error {worst:.3e} K");
    assert!(
        worst <= tolerances::TEMPERATURE_K,
        "{what}: error {worst} K"
    );
}

/// Write `mesh` with `t` to `target/hex/<name>` (the demo's ParaView files).
fn write_demo_vtk(mesh: &VolumeMesh, t: &[Temperature], name: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/hex");
    std::fs::create_dir_all(&dir).expect("create target/hex");
    let text = write_vtk(mesh, Some(t), None);
    assert!(text.contains("CELL_TYPES"), "{name}: no cells written");
    std::fs::write(dir.join(name), text).expect("write vtk");
}

/// Solve the MMS on four meshes from `build` and assert every halving's observed orders.
fn assert_orders(build: impl Fn([usize; 3]) -> VolumeMesh, what: &str, vtk: &str) {
    let mut results = Vec::new();
    for level in 0..=HALVINGS {
        let cells = COARSE.map(|c| c << level);
        let mesh = build(cells);
        let t = solve(&mesh, exact, source);
        let e = hex::errors(&mesh, &t, exact, exact_grad);
        println!(
            "{what} {cells:?}: {} cells, L2 = {:.4e} K·mm^1.5, H1 = {:.4e} K·mm^0.5",
            hex::cell_count(&mesh),
            e.l2,
            e.h1
        );
        results.push(e);
        if level == HALVINGS {
            write_demo_vtk(&mesh, &t, vtk);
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

#[test]
fn patch_brick() {
    assert_patch(&hex::brick([2, 2, 2], SIZE_MM, None), "regular brick");
    assert_patch(
        &hex::brick([2, 2, 2], SIZE_MM, Some(MOVED_MM)),
        "brick, interior node moved",
    );
}

#[test]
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
fn mms_brick() {
    assert_orders(
        |cells| hex::brick(cells, SIZE_MM, None),
        "brick",
        "brick.vtk",
    );
}

#[test]
fn mms_wedge_column() {
    assert_orders(
        |cells| hex::wedge_column(cells, SIZE_MM, None),
        "wedge column",
        "wedge_column.vtk",
    );
}
