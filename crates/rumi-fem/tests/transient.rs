//! O1 (plan #3128): implicit-Euler transient conduction with a lumped capacity matrix steps the closed-form
//! lumped cooling, is unchanged when the capacity and the time double together, and factorizes once.
//!
//! O3 (same plan): the lumped field on the bar stays between its extremes.
//!
//! oracle: closed-form lumped cooling, spec E5-06 Test plan; metamorphic time scaling; spec cost rule;
//! property: bounded field

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use rumi_core::tolerance::{TRANSIENT_ALGEBRA_REL, TRANSIENT_BOUND_T, TRANSIENT_SCALE_REL};
use rumi_core::{
    Conductivity, Density, HeatGeneration, HeatTransferCoeff, Length, Point3, SpecificHeat,
    Temperature, Time,
};
use rumi_fem::{ConvectiveFace, TransientInput, solve_transient};
use rumi_mesh::VolumeMesh;
use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};

const T0: f64 = 400.0;
const T_INF: f64 = 300.0;
const RHO: f64 = 2330.0;
const CP: f64 = 700.0;
const H: f64 = 10.0;
/// Steps of both closed-form checks (spec E5-06 Test plan).
const STEPS: usize = 100;

type P = [f64; 3];

fn mesh_of(nodes: &[P], tets: Vec<[usize; 4]>) -> VolumeMesh {
    VolumeMesh {
        nodes: nodes
            .iter()
            .map(|p| Point3 {
                x: Length::new(p[0]),
                y: Length::new(p[1]),
                z: Length::new(p[2]),
            })
            .collect(),
        regions: vec!["block".into(); tets.len()],
        tets,
        ..Default::default()
    }
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Volume of a tet in mm^3.
fn volume(nodes: &[P], t: [usize; 4]) -> f64 {
    let e = |i: usize| sub(nodes[t[i]], nodes[t[0]]);
    dot(e(1), cross(e(2), e(3))) / 6.0
}

/// Area of a triangle in mm^2.
fn area(nodes: &[P], t: [usize; 3]) -> f64 {
    let c = cross(sub(nodes[t[1]], nodes[t[0]]), sub(nodes[t[2]], nodes[t[0]]));
    0.5 * dot(c, c).sqrt()
}

/// The faces that belong to one tet only, with their area in mm^2 summed.
fn boundary(tets: &[[usize; 4]]) -> Vec<[usize; 3]> {
    let mut count: HashMap<[usize; 3], (usize, [usize; 3])> = HashMap::new();
    for t in tets {
        for f in [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]] {
            let tri = f.map(|i| t[i]);
            let mut key = tri;
            key.sort_unstable();
            count.entry(key).or_insert((0, tri)).0 += 1;
        }
    }
    let mut out: Vec<_> = count
        .into_values()
        .filter(|&(n, _)| n == 1)
        .map(|(_, t)| t)
        .collect();
    out.sort_unstable();
    out
}

/// A regular tet (all four faces equal) of edge 10 sqrt(2) mm, positively oriented.
fn regular_tet() -> (Vec<P>, Vec<[usize; 4]>) {
    let nodes = vec![
        [5.0, 5.0, 5.0],
        [5.0, -5.0, -5.0],
        [-5.0, 5.0, -5.0],
        [-5.0, -5.0, 5.0],
    ];
    let t = if volume(&nodes, [0, 1, 2, 3]) > 0.0 {
        [0, 1, 2, 3]
    } else {
        [0, 2, 1, 3]
    };
    (nodes, vec![t])
}

/// A 10 mm cube of 2 x 2 x 2 cells, each in six tets about its main diagonal (48 tets).
fn cube() -> (Vec<P>, Vec<[usize; 4]>) {
    let id = |i: usize, j: usize, k: usize| i + 3 * (j + 3 * k);
    let mut nodes = Vec::new();
    for k in 0..3 {
        for j in 0..3 {
            for i in 0..3 {
                nodes.push([5.0 * i as f64, 5.0 * j as f64, 5.0 * k as f64]);
            }
        }
    }
    let mut tets = Vec::new();
    for k in 0..2 {
        for j in 0..2 {
            for i in 0..2 {
                // Kuhn: the six monotone paths from corner (0,0,0) to (1,1,1).
                for path in [
                    [0, 1, 2],
                    [0, 2, 1],
                    [1, 0, 2],
                    [1, 2, 0],
                    [2, 0, 1],
                    [2, 1, 0],
                ] {
                    let mut c = [i, j, k];
                    let mut t = [id(c[0], c[1], c[2]); 4];
                    for (s, axis) in path.into_iter().enumerate() {
                        c[axis] += 1;
                        t[s + 1] = id(c[0], c[1], c[2]);
                    }
                    if volume(&nodes, t) < 0.0 {
                        t.swap(1, 2);
                    }
                    tets.push(t);
                }
            }
        }
    }
    (nodes, tets)
}

fn film(tris: Vec<[usize; 3]>) -> ConvectiveFace {
    ConvectiveFace {
        triangles: tris,
        h: HeatTransferCoeff::new(H),
        t_inf: Temperature::new(T_INF),
    }
}

/// Runs `steps` of a pure-film cooling on `nodes`/`tets` at conductivity `k`; returns the field at `steps`
/// and lambda dt.
fn cool(
    nodes: &[P],
    tets: Vec<[usize; 4]>,
    k: f64,
    lambda_dt: f64,
    steps: &[usize],
) -> (Vec<Vec<Temperature>>, f64) {
    let tris = boundary(&tets);
    let a_m2: f64 = tris.iter().map(|&t| area(nodes, t)).sum::<f64>() * 1e-6;
    let v_m3: f64 = tets.iter().map(|&t| volume(nodes, t)).sum::<f64>() * 1e-9;
    let lambda = H * a_m2 / (RHO * CP * v_m3);
    let n = tets.len();
    let mesh = mesh_of(nodes, tets);
    let source = vec![HeatGeneration::new(0.0); mesh.nodes.len()];
    let fixed = BTreeMap::new();
    let convection = [film(tris)];
    let input = TransientInput {
        k: &vec![Conductivity::new(k); n],
        rho: &vec![Density::new(RHO); n],
        cp: &vec![SpecificHeat::new(CP); n],
        source: &source,
        fixed: &fixed,
        convection: &convection,
        t0: Temperature::new(T0),
        dt: Time::new(lambda_dt / lambda),
    };
    let out = solve_transient(&mesh, &input, steps).expect("transient solve");
    (out.temperature, lambda)
}

#[test]
fn lumped_cooling_matches_the_closed_form() {
    let tol = TRANSIENT_ALGEBRA_REL.ratio().value();
    // Check (1): one equifacial tet, every face a film; exact for backward Euler with lumped C.
    let (nodes, tets) = regular_tet();
    let lambda_dt = 0.01;
    let (field, _) = cool(&nodes, tets, 1e6, lambda_dt, &[STEPS]);
    let exact = T_INF + (T0 - T_INF) / (1.0 + lambda_dt).powi(STEPS as i32);
    for t in &field[0] {
        assert!(
            (t.value() - exact).abs() <= tol * exact,
            "tet: {} vs {exact}",
            t.value()
        );
    }
    // Check (2): a 10 mm cube, k 1e6 (Bi <= 1e-5), lambda dt = 0.01, 100 steps, against the exponential
    // within the leading backward-Euler error with margin 1.2.
    let (nodes, tets) = cube();
    let lambda_dt = 0.01;
    let (field, _) = cool(&nodes, tets, 1e6, lambda_dt, &[STEPS]);
    let lambda_t = lambda_dt * STEPS as f64;
    let exact = T_INF + (T0 - T_INF) * (-lambda_t).exp();
    let bound = 0.6 * lambda_dt * lambda_t * (-lambda_t).exp() * (T0 - T_INF).abs();
    for t in &field[0] {
        assert!(
            (t.value() - exact).abs() <= bound,
            "cube: {} vs {exact} within {bound}",
            t.value()
        );
    }
}

/// The cube with its x = 0 face fixed, films elsewhere and a source, run at the given scale of
/// (rho cp, dt, steps' times).
fn scaled(scale: f64) -> Vec<Vec<Temperature>> {
    let (nodes, tets) = cube();
    let tris = boundary(&tets);
    let (wall, rest): (Vec<_>, Vec<_>) = tris
        .into_iter()
        .partition(|t| t.iter().all(|&i| nodes[i][0] == 0.0));
    let fixed: BTreeMap<usize, Temperature> = wall
        .iter()
        .flatten()
        .map(|&i| (i, Temperature::new(350.0)))
        .collect();
    let n = tets.len();
    let mesh = mesh_of(&nodes, tets);
    let source = vec![HeatGeneration::new(1e6); mesh.nodes.len()];
    let convection = [film(rest)];
    let input = TransientInput {
        k: &vec![Conductivity::new(167.0); n],
        rho: &vec![Density::new(RHO * scale); n],
        cp: &vec![SpecificHeat::new(CP); n],
        source: &source,
        fixed: &fixed,
        convection: &convection,
        t0: Temperature::new(T0),
        dt: Time::new(0.5 * scale),
    };
    solve_transient(&mesh, &input, &[3, 20])
        .expect("transient solve")
        .temperature
}

#[test]
fn doubling_capacity_and_time_changes_nothing() {
    let tol = TRANSIENT_SCALE_REL.ratio().value();
    let (a, b) = (scaled(1.0), scaled(2.0));
    for (fa, fb) in a.iter().zip(&b) {
        for (x, y) in fa.iter().zip(fb) {
            assert!(
                (x.value() - y.value()).abs() <= tol * x.value().abs(),
                "{} vs {}",
                x.value(),
                y.value()
            );
        }
    }
}

#[test]
fn a_run_factorizes_once() {
    let (nodes, tets) = cube();
    let tris = boundary(&tets);
    let n = tets.len();
    let mesh = mesh_of(&nodes, tets);
    let source = vec![HeatGeneration::new(0.0); mesh.nodes.len()];
    let fixed = BTreeMap::new();
    let convection = [film(tris)];
    let input = TransientInput {
        k: &vec![Conductivity::new(167.0); n],
        rho: &vec![Density::new(RHO); n],
        cp: &vec![SpecificHeat::new(CP); n],
        source: &source,
        fixed: &fixed,
        convection: &convection,
        t0: Temperature::new(T0),
        dt: Time::new(1.0),
    };
    let out = solve_transient(&mesh, &input, &[10, STEPS]).expect("transient solve");
    assert_eq!(out.factorizations, 1);
    assert_eq!(out.temperature.len(), 2);
}

/// Given the 10 x 10 x 100 mm bar (5 mm Tet4) at 300 K with z = 0 held at 400 K and the rest insulated; when
/// it is stepped at dt = 0.01 s; then no node at any stored step leaves [300 K, 400 K] by more than
/// `TRANSIENT_BOUND_T`, the excursion measured on this mesh (spec E5-06 item 2).
#[test]
fn lumped_field_stays_between_its_extremes() {
    let (lo, hi) = (300.0, 400.0);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("transient-bounded-bar");
    let _ = std::fs::remove_dir_all(&root);
    let spec = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let mesh = mesh_step_spec(&step, &spec, &root).expect("mesh the bar").1;
    let n = mesh.tets.len();
    let fixed: BTreeMap<usize, Temperature> = mesh
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, p)| p.z.value().abs() <= rumi_core::tolerance::COINCIDENT.length().value())
        .map(|(i, _)| (i, Temperature::new(hi)))
        .collect();
    assert!(!fixed.is_empty(), "the z = 0 face has nodes");
    let source = vec![HeatGeneration::new(0.0); mesh.nodes.len()];
    let input = TransientInput {
        k: &vec![Conductivity::new(167.0); n],
        rho: &vec![Density::new(RHO); n],
        cp: &vec![SpecificHeat::new(CP); n],
        source: &source,
        fixed: &fixed,
        convection: &[],
        t0: Temperature::new(lo),
        dt: Time::new(0.01),
    };
    let steps: Vec<usize> = (1..=100).collect();
    let out = solve_transient(&mesh, &input, &steps).expect("transient solve");
    let tol = TRANSIENT_BOUND_T.kelvin().value();
    let mut excursion = 0.0_f64;
    for (s, field) in steps.iter().zip(&out.temperature) {
        for t in field {
            assert!(
                t.value().is_finite(),
                "step {s}: non-finite temperature {}",
                t.value()
            );
            excursion = excursion.max(lo - t.value()).max(t.value() - hi);
        }
        if [1, 2, 3, 5, 10, 20, 50, 100].contains(s) {
            println!("step {s}: excursion so far {excursion:e} K");
        }
    }
    println!("largest excursion {excursion:e} K beside {tol:e} K");
    assert!(excursion <= tol, "excursion {excursion} K over {tol} K");
}
