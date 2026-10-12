//! O2 (plan #472): a Tet10 bar held at both ends and heated carries the uniaxially constrained thermal
//! stress, through the product API chained mesh → thermal → structural.
//!
//! oracle: closed-form uniaxially constrained thermal expansion (Timoshenko and Goodier, *Theory of
//! Elasticity*, thermal stress): ε_zz = 0 with traction-free lateral faces gives σ_zz = −EαΔT and
//! ε_xx = ε_yy = (1 + ν)αΔT. A linear field, so Tet10 holds it to round-off.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{BodyForce, Conductivity, Cte, HeatGeneration, Length, Ratio, Stress, Temperature};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, run_static};
use rumi_thermal::{ElementOrder, MeshSpec};

use common::{read_json, upstream_of};

#[test]
#[ignore = "#482: Tet10 meshing arrives with plan #472 A4; unskipped by the last item"]
fn tet10_constrained_bar_under_uniform_heating() {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("constrained_bar");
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
        Temperature::new(t_ref),
        &BTreeMap::from([(
            "gmsh:1".to_string(),
            ElasticMaterial {
                e: Stress::new(e),
                nu: Ratio::new(nu),
                alpha: Cte::new(alpha),
            },
        )]),
        [BodyForce::default(); 3],
        &[
            (plane(Axis::Z, 0.0), Axis::Z),
            (plane(Axis::Z, length_mm), Axis::Z),
            (plane(Axis::X, 0.0), Axis::X),
            (plane(Axis::Y, 0.0), Axis::Y),
        ],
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
