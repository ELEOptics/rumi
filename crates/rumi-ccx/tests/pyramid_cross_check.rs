//! rumi's Pyramid5 conduction and elasticity match CalculiX 2.23 on the same mesh, the pyramid written as `C3D8`
//! with the apex listed four times (#3582, #3589, ADR-0106).
//!
//! oracle: reference CalculiX 2.23 (ADR-0016, `agent_docs/oracles/calculix.md`), a subprocess exchanging files.
//! It needs the CalculiX `.conda` env, not Gmsh, and fails, never skips, without it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_ccx::{Axis, ElasticMaterial, FacePlane, StaticCase, run_static, run_thermal_held};
use rumi_core::tolerance::{XCHECK_T, XCHECK_U_REL};
use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_fem::{ElasticOptions, Integration, Loads, solve_elastic_with};
use rumi_mesh::VolumeMesh;

/// A 10 mm cube of six pyramids, one on each face, their apexes one node at the middle.
fn cube_of_six_pyramids() -> VolumeMesh {
    let p = |[x, y, z]: [f64; 3]| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(z),
    };
    let nodes = [
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [10.0, 10.0, 0.0],
        [0.0, 10.0, 0.0],
        [0.0, 0.0, 10.0],
        [10.0, 0.0, 10.0],
        [10.0, 10.0, 10.0],
        [0.0, 10.0, 10.0],
        [5.0, 5.0, 5.0],
    ]
    .map(p)
    .to_vec();
    // Each base is counter-clockwise seen from the apex (VTK_PYRAMID).
    let pyramids = [
        [0, 1, 2, 3],
        [4, 7, 6, 5],
        [0, 4, 5, 1],
        [1, 5, 6, 2],
        [2, 6, 7, 3],
        [3, 7, 4, 0],
    ]
    .map(|[a, b, c, d]| [a, b, c, d, 8])
    .to_vec();
    VolumeMesh {
        nodes,
        pyramids,
        regions: vec!["cube".into(); 6],
        ..VolumeMesh::default()
    }
}

/// The relative L2 difference of rumi's displacements (under `integration`) from CalculiX's on `mesh` under
/// `case` at the nodal temperatures `t`.
fn difference(
    name: &str,
    mesh: &VolumeMesh,
    case: &StaticCase,
    t: &[Temperature],
    integration: Integration,
) -> f64 {
    let fixed =
        rumi_structural::constraints(mesh, &case.rollers, &case.mounts).expect("constraints");
    let material = rumi_mesh::per_region(mesh, &case.materials, "material").expect("per_region");
    let body = vec![case.body_force; mesh.nodes.len()];
    let loads = Loads {
        temperature: t,
        t_ref: case.t_ref,
        body_force: &body,
    };
    let mut options = ElasticOptions::default();
    options.integration = integration;
    let rumi = solve_elastic_with(mesh, &material, &loads, &fixed, &options).expect("rumi solve");
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let ccx = run_static(mesh, case, t, &root).expect("CalculiX's solve");
    let (mut diff, mut norm) = (0.0, 0.0);
    for (a, b) in rumi.iter().zip(&ccx.u) {
        for c in 0..3 {
            diff += (a[c].value() - b[c].value()).powi(2);
            norm += b[c].value().powi(2);
        }
    }
    let du = (diff / norm).sqrt();
    println!("{name} {integration:?}: relative L2 |du| {du:.3e}");
    du
}

/// The cube of six pyramids, clamped on its `z = 0` face, of aluminium with the lateral body force `b` (N/m³).
fn clamped(b: f64) -> (VolumeMesh, StaticCase) {
    let mut mesh = cube_of_six_pyramids();
    mesh.boundary_quads = BTreeMap::from([("z0".to_string(), vec![[0, 3, 2, 1]])]);
    let plane = FacePlane {
        axis: Axis::Z,
        at: Length::new(0.0),
    };
    let material = ElasticMaterial {
        e: Stress::new(70e9),
        nu: Ratio::new(0.3),
        alpha: Cte::new(23e-6),
    };
    let case = StaticCase {
        t_ref: Temperature::new(293.15),
        materials: BTreeMap::from([("cube".to_string(), material)]),
        body_force: [b, 0.0, 0.0].map(BodyForce::new),
        rollers: [Axis::X, Axis::Y, Axis::Z].map(|a| (plane, a)).to_vec(),
        mounts: vec![],
    };
    (mesh, case)
}

#[test]
fn pyramids_under_a_body_force_match_calculix() {
    let (mesh, case) = clamped(1e8);
    let t = vec![case.t_ref; mesh.nodes.len()];
    let du = difference("pyramid-force", &mesh, &case, &t, Integration::Rumi);
    assert!(du <= XCHECK_U_REL.ratio().value(), "relative L2 du {du}");
}

/// Under a temperature that varies inside the pyramids, `C3D8` takes the thermal strain from the mean of its
/// eight listed nodes, the apex four times: rumi matches under `Integration::Calculix`, not under its own rules.
#[test]
fn pyramids_under_a_varying_temperature_match_calculix_as_calculix() {
    let (mesh, case) = clamped(0.0);
    let t: Vec<Temperature> = mesh
        .nodes
        .iter()
        .map(|p| {
            let rise = 100.0 * (p.x.value() / 10.0) * (p.z.value() / 10.0);
            Temperature::new(case.t_ref.value() + rise)
        })
        .collect();
    let tol = XCHECK_U_REL.ratio().value();
    let own = difference("pyramid-varying", &mesh, &case, &t, Integration::Rumi);
    let as_ccx = difference("pyramid-varying", &mesh, &case, &t, Integration::Calculix);
    assert!(as_ccx <= tol, "as CalculiX, relative L2 du {as_ccx}");
    assert!(own > tol, "the case cannot tell the rules apart: {own}");
}

#[test]
fn pyramid_conduction_matches_calculix() {
    let mesh = cube_of_six_pyramids();
    // Three corners held at temperatures no linear field shares with the rest, so the five free corners and the
    // apex depend on the element's matrix.
    let held =
        BTreeMap::from([(0, 300.0), (1, 320.0), (6, 350.0)].map(|(n, t)| (n, Temperature::new(t))));
    let k = Conductivity::new(167.0);
    let rumi = rumi_fem::solve_conduction(
        &mesh,
        &[k; 6],
        &vec![HeatGeneration::new(0.0); mesh.nodes.len()],
        &held,
    )
    .expect("rumi's solve");
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("pyramid-cross-check");
    let by_region = BTreeMap::from([("cube".to_string(), k)]);
    let ccx = run_thermal_held(&mesh, &held, &by_region, &[], &root).expect("CalculiX's solve");
    assert_eq!(ccx.temperature.len(), rumi.temperature.len());
    for (node, (a, b)) in rumi.temperature.iter().zip(&ccx.temperature).enumerate() {
        let difference = (a.value() - b.value()).abs();
        println!(
            "node {node}: rumi {} ccx {} K, apart {difference:e}",
            a.value(),
            b.value()
        );
        assert!(difference <= XCHECK_T.kelvin().value(), "node {node}");
    }
}
