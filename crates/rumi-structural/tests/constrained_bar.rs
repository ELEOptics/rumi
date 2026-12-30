//! O2 (plan #472): a Tet10 bar held at both ends and heated carries the uniaxially constrained thermal
//! stress, through the product API chained mesh → thermal → structural.
//!
//! oracle: closed-form uniaxially constrained thermal expansion (Timoshenko and Goodier, *Theory of
//! Elasticity*, thermal stress): ε_zz = 0 with traction-free lateral faces gives σ_zz = −EαΔT and
//! ε_xx = ε_yy = (1 + ν)αΔT. A linear field, so Tet10 holds it to round-off.

mod common;
mod tolerances;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use rumi_core::{BodyForce, Conductivity, Cte, HeatGeneration, Length, Ratio, Stress, Temperature};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, StaticInput, run_static};
use rumi_thermal::{ElementOrder, MeshSpec};

use common::{read_json, upstream_of};

#[test]
fn tet10_constrained_bar_under_uniform_heating() {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("constrained_bar");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (t_ref, t_hot, length_mm) = (293.15, 313.15, 100.0);
    let dt = t_hot - t_ref;
    let (e, nu, alpha) = (69e9, 0.33, 2.3e-5);
    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };

    // Both end planes at 313.15 K: a uniform temperature.
    let hot = Temperature::new(t_hot);
    let thermal = rumi_thermal::run_steady_meshed(
        &step,
        &MeshSpec {
            size: Length::new(5.0),
            order: ElementOrder::Quadratic,
            boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        },
        &[(plane(Axis::Z, 0.0), hot), (plane(Axis::Z, length_mm), hot)],
        &[],
        &BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(1.0))]),
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");

    // Rollers z on both ends, x on x = 0 and y on y = 0: the lateral faces are free to expand.
    let run = run_static(
        &thermal,
        &rumi_structural::StaticInput {
            t_ref: Temperature::new(t_ref),
            materials: &BTreeMap::from([(
                "gmsh:1".to_string(),
                ElasticMaterial {
                    e: Stress::new(e),
                    nu: Ratio::new(nu),
                    alpha: Cte::new(alpha),
                },
            )]),
            body_force: [BodyForce::default(); 3],
            rollers: &[
                (plane(Axis::Z, 0.0), Axis::Z),
                (plane(Axis::Z, length_mm), Axis::Z),
                (plane(Axis::X, 0.0), Axis::X),
                (plane(Axis::Y, 0.0), Axis::Y),
            ],
            mounts: &[],
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());

    // Provenance: this run's one upstream is the thermal run.
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());

    let lateral = (1.0 + nu) * alpha * dt;
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let mut worst_u: f64 = 0.0;
    for (i, n) in nodes.iter().enumerate() {
        let (x, y) = (
            n["xyz_mm"][0].as_f64().expect("xyz_mm"),
            n["xyz_mm"][1].as_f64().expect("xyz_mm"),
        );
        let want = [lateral * x, lateral * y, 0.0];
        for (k, w) in want.iter().enumerate() {
            let err = (n["u_mm"][k].as_f64().expect("u_mm") - w).abs();
            worst_u = worst_u.max(err);
            assert!(
                err <= tolerances::DISPLACEMENT_MM,
                "node {i} u[{k}]: error {err} mm"
            );
        }
    }

    let s = e * alpha * dt;
    let stress = read_json(&dir.join("stress.json"));
    let tets = stress.as_array().expect("stress.json is an array");
    assert!(!tets.is_empty());
    let mut worst_s: f64 = 0.0;
    for (i, tet) in tets.iter().enumerate() {
        let sigma = tet["sigma_Pa"].as_array().expect("sigma_Pa");
        let want = [0.0, 0.0, -s, 0.0, 0.0, 0.0];
        for (k, w) in want.iter().enumerate() {
            let rel = (sigma[k].as_f64().expect("sigma_Pa") - w).abs() / s;
            worst_s = worst_s.max(rel);
            assert!(
                rel <= tolerances::STRESS_REL,
                "tet {i} sigma[{k}]: relative error {rel}"
            );
        }
    }
    println!(
        "largest displacement error {worst_u:.3e} mm, largest stress error {worst_s:.3e} (relative)"
    );
}

#[test]
fn tet10_nodal_stress_covers_every_node() {
    // oracle: closed-form O2's uniform stress, σ = (0, 0, -EαΔT, 0, 0, 0) everywhere (Timoshenko and
    // Goodier, thermal stress); every node of the region, mid-edge nodes included, carries it.
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("constrained_bar_nodal_stress");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (t_ref, t_hot, length_mm) = (293.15, 313.15, 100.0);
    let (e, nu, alpha) = (69e9, 0.33, 2.3e-5);
    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };
    let hot = Temperature::new(t_hot);
    let thermal = rumi_thermal::run_steady_meshed(
        &step,
        &MeshSpec {
            size: Length::new(5.0),
            order: ElementOrder::Quadratic,
            boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        },
        &[(plane(Axis::Z, 0.0), hot), (plane(Axis::Z, length_mm), hot)],
        &[],
        &BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(1.0))]),
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");
    let materials = BTreeMap::from([(
        "gmsh:1".to_string(),
        ElasticMaterial {
            e: Stress::new(e),
            nu: Ratio::new(nu),
            alpha: Cte::new(alpha),
        },
    )]);
    let rollers = [
        (plane(Axis::Z, 0.0), Axis::Z),
        (plane(Axis::Z, length_mm), Axis::Z),
        (plane(Axis::X, 0.0), Axis::X),
        (plane(Axis::Y, 0.0), Axis::Y),
    ];
    let run = run_static(
        &thermal,
        &StaticInput {
            t_ref: Temperature::new(t_ref),
            materials: &materials,
            body_force: [BodyForce::default(); 3],
            rollers: &rollers,
            mounts: &[],
            nodal_stress: true,
        },
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("structural run");
    let dir = runs_root.join(run.as_str());

    let nodal = read_json(&dir.join("nodal.json"));
    let all: BTreeSet<u64> = nodal
        .as_array()
        .expect("nodal.json is an array")
        .iter()
        .map(|n| n["id"].as_u64().expect("node id"))
        .collect();

    let stress = read_json(&dir.join("stress_nodal.json"));
    let region = &stress["gmsh:1"];
    let listed: Vec<u64> = region["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .map(|n| n.as_u64().expect("node id"))
        .collect();
    let sigma = region["sigma_Pa"].as_array().expect("sigma_Pa");
    assert_eq!(listed.len(), sigma.len());
    // One region: stress_nodal.json lists every node nodal.json does, mid-edge nodes included.
    let listed_set: BTreeSet<u64> = listed.iter().copied().collect();
    let missing = all.difference(&listed_set).count();
    assert_eq!(
        (missing, listed_set.len()),
        (0, all.len()),
        "stress_nodal.json lists {} nodes, nodal.json {}: {missing} missing",
        listed_set.len(),
        all.len()
    );
    println!(
        "stress_nodal.json: {} nodes, nodal.json: {} nodes",
        listed.len(),
        all.len()
    );

    let s = e * alpha * (t_hot - t_ref);
    for (node, sig) in listed.iter().zip(sigma) {
        let want = [0.0, 0.0, -s, 0.0, 0.0, 0.0];
        for (k, w) in want.iter().enumerate() {
            let rel = (sig[k].as_f64().expect("sigma_Pa") - w).abs() / s;
            assert!(
                rel <= tolerances::STRESS_REL,
                "node {node} sigma[{k}]: relative error {rel}"
            );
        }
    }
}
