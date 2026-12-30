//! O3 (plan #2980): rumi's Hex8 and Wedge6 match CalculiX 2.23's `C3D8` and `C3D6` on the same mesh. Both
//! tests build the mesh here (`rumi-fem`'s `tests/common` is not reachable from this crate), solve it with
//! `rumi_fem::solve_elastic_with` (the tools are a non-goal on hexes) and with `rumi_ccx::run_static`, and
//! compare nodal displacements.
//!
//! oracle: reference CalculiX 2.23 (ADR-0016, `agent_docs/oracles/calculix.md`), a subprocess exchanging
//! files. The first two cases run rumi's own rules. `C3D8` is fully integrated (2x2x2), so under a body force
//! alone the Hex8 cantilever differs by round-off and `.dat` print precision
//! (`rumi_core::tolerance::XCHECK_U_REL`). The Wedge6 bar has a uniform dT on a statically determinate bar:
//! the integrand is constant, so every wedge rule integrates it exactly. Neither case can tell the rules apart.
//! Under a temperature that varies inside the cells they can: `C3D6` uses one in-plane point times two Gauss
//! points, and `C3D8` takes the thermal strain from the mean of its eight nodal temperatures. The last two
//! cases show rumi matches under `Integration::Calculix` (CR #3448) and does not under its own rules.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_ccx::{Axis, ElasticMaterial, FacePlane, Mount, StaticCase, run_static};
use rumi_core::tolerance::XCHECK_U_REL;
use rumi_core::{BodyForce, Cte, Length, Point3, Ratio, Stress, Temperature};
use rumi_fem::{ElasticOptions, Integration, Loads, solve_elastic_with};
use rumi_mesh::VolumeMesh;

/// Aluminium-like, away from incompressibility.
const E_PA: f64 = 70e9;
const NU: f64 = 0.3;
const T_REF: f64 = 293.15;
/// Uniform temperature rise of the wedge leg, in K, and its CTE, in 1/K.
const DELTA_T: f64 = 100.0;
const ALPHA: f64 = 23e-6;
/// Uniform lateral body force of the cantilever, in N/m^3 (a tip deflection of about 0.3 mm).
const CANTILEVER_B: f64 = 1e6;
/// The cantilever: 10 x 10 x 200 mm of 5 mm cubes (plan O2). The wedge bar: 10 x 10 x 20 mm, 2 x 2 x 2 cells.
const CANTILEVER_MM: [f64; 3] = [10.0, 10.0, 200.0];
const CANTILEVER_CELLS: [usize; 3] = [2, 2, 40];
const BAR_MM: [f64; 3] = [10.0, 10.0, 20.0];
const BAR_CELLS: [usize; 3] = [2, 2, 2];

fn node(cells: [usize; 3], i: usize, j: usize, k: usize) -> usize {
    (k * (cells[1] + 1) + j) * (cells[0] + 1) + i
}

fn grid_nodes(cells: [usize; 3], size_mm: [f64; 3]) -> Vec<Point3> {
    let mut nodes = Vec::new();
    for k in 0..=cells[2] {
        for j in 0..=cells[1] {
            for i in 0..=cells[0] {
                let p = [i, j, k].map(|c| c as f64);
                let p = [0, 1, 2].map(|a| p[a] * size_mm[a] / cells[a] as f64);
                nodes.push(point(p[0], p[1], p[2]));
            }
        }
    }
    nodes
}

fn point(x: f64, y: f64, z: f64) -> Point3 {
    Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    }
}

/// A brick of Hex8 (VTK order), region `block`, the `z0` face as outward quads (the clamp).
fn brick(cells: [usize; 3], size_mm: [f64; 3]) -> VolumeMesh {
    let mut hexes = Vec::new();
    let mut z0: Vec<[usize; 4]> = Vec::new();
    for k in 0..cells[2] {
        for j in 0..cells[1] {
            for i in 0..cells[0] {
                let n = |a, b, c| node(cells, i + a, j + b, k + c);
                hexes.push([
                    n(0, 0, 0),
                    n(1, 0, 0),
                    n(1, 1, 0),
                    n(0, 1, 0),
                    n(0, 0, 1),
                    n(1, 0, 1),
                    n(1, 1, 1),
                    n(0, 1, 1),
                ]);
                if k == 0 {
                    z0.push([n(0, 0, 0), n(0, 1, 0), n(1, 1, 0), n(1, 0, 0)]);
                }
            }
        }
    }
    VolumeMesh {
        nodes: grid_nodes(cells, size_mm),
        regions: vec!["block".into(); hexes.len()],
        hexes,
        boundary_quads: BTreeMap::from([("z0".to_string(), z0)]),
        ..Default::default()
    }
}

/// A column of Wedge6: each brick cell split into two wedges along the (i, j)-(i+1, j+1) diagonal, both
/// counter-clockwise seen from the top triangle (CONVENTIONS, Meshes). Region `block`.
fn wedge_column(cells: [usize; 3], size_mm: [f64; 3]) -> VolumeMesh {
    let mut wedges = Vec::new();
    for k in 0..cells[2] {
        for j in 0..cells[1] {
            for i in 0..cells[0] {
                let n = |a, b, c| node(cells, i + a, j + b, k + c);
                let a = [n(0, 0, 0), n(1, 0, 0), n(1, 1, 0)];
                let b = [n(0, 0, 0), n(1, 1, 0), n(0, 1, 0)];
                for tri in [a, b] {
                    let top = tri.map(|v| v + node(cells, 0, 0, 1));
                    wedges.push([tri[0], tri[1], tri[2], top[0], top[1], top[2]]);
                }
            }
        }
    }
    VolumeMesh {
        nodes: grid_nodes(cells, size_mm),
        regions: vec!["block".into(); wedges.len()],
        wedges,
        ..Default::default()
    }
}

/// [`difference`] under the uniform `temperature` and rumi's default options, inside `XCHECK_U_REL`.
fn compare(name: &str, mesh: &VolumeMesh, case: &StaticCase, temperature: f64, cells: [usize; 3]) {
    let t = vec![Temperature::new(temperature); mesh.nodes.len()];
    let du = difference(name, mesh, case, &t, cells, &ElasticOptions::default());
    let tol = XCHECK_U_REL.ratio().value();
    assert!(du <= tol, "{name}: relative L2 du {du} > {tol}");
}

/// The relative L2 difference of rumi's displacements (under `options`) from CalculiX's on `mesh` under
/// `case` at the nodal temperatures `t`, printed with the mean tip `u_x` of the nodes of the last grid layer
/// (k = `cells[2]`).
fn difference(
    name: &str,
    mesh: &VolumeMesh,
    case: &StaticCase,
    t: &[Temperature],
    cells: [usize; 3],
    options: &ElasticOptions,
) -> f64 {
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs_root);
    let n = mesh.nodes.len();
    let fixed =
        rumi_structural::constraints(mesh, &case.rollers, &case.mounts).expect("constraints");
    let material = rumi_mesh::per_region(mesh, &case.materials, "material").expect("per_region");
    let body = vec![case.body_force; n];
    let loads = Loads {
        temperature: t,
        t_ref: case.t_ref,
        body_force: &body,
    };
    let rumi = solve_elastic_with(mesh, &material, &loads, &fixed, options).expect("rumi solve");
    let ccx = run_static(mesh, case, t, &runs_root).expect("ccx static run");
    let (mut diff, mut norm) = (0.0, 0.0);
    for (a, b) in rumi.iter().zip(&ccx.u) {
        for c in 0..3 {
            diff += (a[c].value() - b[c].value()).powi(2);
            norm += b[c].value().powi(2);
        }
    }
    let du = (diff / norm).sqrt();
    let tip: Vec<usize> = (node(cells, 0, 0, cells[2])..n).collect();
    let mean =
        |u: &[[Length; 3]]| tip.iter().map(|&i| u[i][0].value()).sum::<f64>() / tip.len() as f64;
    let tol = XCHECK_U_REL.ratio().value();
    println!(
        "{name}: tip u_x rumi {:.6e} mm, CalculiX {:.6e} mm, relative L2 |du| {du:.3e} (tolerance {tol:e})",
        mean(&rumi),
        mean(&ccx.u)
    );
    du
}

fn material(alpha: f64) -> BTreeMap<String, ElasticMaterial> {
    BTreeMap::from([(
        "block".to_string(),
        ElasticMaterial {
            e: Stress::new(E_PA),
            nu: Ratio::new(NU),
            alpha: Cte::new(alpha),
        },
    )])
}

#[test]
fn cantilever_hex8_matches_c3d8() {
    let mesh = brick(CANTILEVER_CELLS, CANTILEVER_MM);
    let clamp = [Axis::X, Axis::Y, Axis::Z].map(|a| {
        (
            FacePlane {
                axis: Axis::Z,
                at: Length::new(0.0),
            },
            a,
        )
    });
    let case = StaticCase {
        t_ref: Temperature::new(T_REF),
        materials: material(0.0),
        body_force: [
            BodyForce::new(CANTILEVER_B),
            BodyForce::new(0.0),
            BodyForce::new(0.0),
        ],
        rollers: clamp.to_vec(),
        mounts: vec![],
    };
    compare(
        "hex_cross_check_hex8",
        &mesh,
        &case,
        T_REF,
        CANTILEVER_CELLS,
    );
}

/// Thermal expansion of the bar (`BAR_MM`), held statically determinate: the origin fixed, the x-axis corner
/// in y and z, the y-axis corner in z.
fn determinate_bar_case() -> StaticCase {
    let zero = Some(Length::new(0.0));
    let mounts = vec![
        Mount::Point {
            at: point(0.0, 0.0, 0.0),
            u: [zero, zero, zero],
        },
        Mount::Point {
            at: point(BAR_MM[0], 0.0, 0.0),
            u: [None, zero, zero],
        },
        Mount::Point {
            at: point(0.0, BAR_MM[1], 0.0),
            u: [None, None, zero],
        },
    ];
    StaticCase {
        t_ref: Temperature::new(T_REF),
        materials: material(ALPHA),
        body_force: [BodyForce::new(0.0); 3],
        rollers: vec![],
        mounts,
    }
}

/// The bar of `mesh` under a temperature rise `DELTA_T (x / Lx) (z / Lz)`, which varies inside every cell:
/// with `Integration::Calculix` rumi matches CalculiX inside `XCHECK_U_REL`, with its own rules it does not.
fn matches_only_as_calculix(name: &str, mesh: &VolumeMesh) {
    let t: Vec<Temperature> = mesh
        .nodes
        .iter()
        .map(|p| {
            let rise = DELTA_T * (p.x.value() / BAR_MM[0]) * (p.z.value() / BAR_MM[2]);
            Temperature::new(T_REF + rise)
        })
        .collect();
    let case = determinate_bar_case();
    let mut options = ElasticOptions::default();
    let own = difference(name, mesh, &case, &t, BAR_CELLS, &options);
    options.integration = Integration::Calculix;
    let as_ccx = difference(name, mesh, &case, &t, BAR_CELLS, &options);
    let tol = XCHECK_U_REL.ratio().value();
    assert!(
        as_ccx <= tol,
        "{name}: as CalculiX, relative L2 du {as_ccx} > {tol}"
    );
    assert!(
        own > tol,
        "{name}: rumi's own rules give relative L2 du {own} <= {tol}: the case cannot tell the rules apart"
    );
}

#[test]
fn hex8_matches_c3d8_under_a_varying_temperature() {
    matches_only_as_calculix("hex_cross_check_hex8_varying", &brick(BAR_CELLS, BAR_MM));
}

#[test]
fn wedge6_matches_c3d6_under_a_varying_temperature() {
    matches_only_as_calculix(
        "hex_cross_check_wedge6_varying",
        &wedge_column(BAR_CELLS, BAR_MM),
    );
}

#[test]
fn wedge6_expansion_matches_c3d6() {
    let mesh = wedge_column(BAR_CELLS, BAR_MM);
    let case = determinate_bar_case();
    compare(
        "hex_cross_check_wedge6",
        &mesh,
        &case,
        T_REF + DELTA_T,
        BAR_CELLS,
    );
}
