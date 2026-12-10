//! O4 (plan #186): a kinematic 3-2-1 point mount holds a part without stressing it. The O1 fixture
//! (`metal` under `glass`, bonded on z = 30 mm), both parts one material (E = 70 GPa, ν = 0.33,
//! α = 23e-6 /K), at a uniform 320 K against t_ref = 300 K, held by three `Point` mounts on box corners:
//! (0, 0, 0) fixing x, y, z; (10, 0, 0) fixing y, z; (0, 10, 0) fixing z.
//!
//! oracle: closed-form free thermal expansion u = α·ΔT·(x, y, z) with zero stress (exact for Tet4, a
//! linear field; plan #4 O2); property a statically determinate (3-2-1) support removes the six rigid-body
//! motions and adds no stress (Yoder, *Opto-Mechanical Systems Design*, kinematic mounting). The free
//! expansion about the origin already satisfies every mount (u = 0 at the origin, u_y = u_z = 0 at
//! (10, 0, 0), u_z = 0 at (0, 10, 0)), so it is the solution.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, Mount, StaticInput, run_static};

use common::{read_json, upstream_of};

#[test]
fn kinematic_321_free_expansion() {
    // metal 10 x 10 x 30 mm under glass 10 x 10 x 20 mm, touching on z = 30 mm (fixtures/README.md).
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("kinematic_mount");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (t_ref, t) = (300.0, 320.0);
    let dt = t - t_ref;
    let height = 50.0;
    // E in Pa, α in 1/K: one material in both regions, so the free expansion is one linear field.
    let (e, nu, alpha) = (70e9, 0.33, 23e-6);
    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };

    // Uniform 320 K: both ends at the same temperature.
    let hot = Temperature::new(t);
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(1.0)),
        ("glass".to_string(), Conductivity::new(1.0)),
    ]
    .into();
    let thermal = rumi_thermal::run_steady_from_step(
        &step,
        Length::new(5.0),
        &[(plane(Axis::Z, 0.0), hot), (plane(Axis::Z, height), hot)],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");

    let material = ElasticMaterial {
        e: Stress::new(e),
        nu: Ratio::new(nu),
        alpha: Cte::new(alpha),
    };
    let materials: BTreeMap<String, ElasticMaterial> = [
        ("metal".to_string(), material),
        ("glass".to_string(), material),
    ]
    .into();

    // 3-2-1: three components at the origin, two at (10, 0, 0), one at (0, 10, 0); all box corners.
    let point = |x: f64, y: f64| Point3 {
        x: Length::new(x),
        y: Length::new(y),
        z: Length::new(0.0),
    };
    let zero = Some(Length::new(0.0));
    let mounts = [
        Mount::Point {
            at: point(0.0, 0.0),
            u: [zero, zero, zero],
        },
        Mount::Point {
            at: point(10.0, 0.0),
            u: [None, zero, zero],
        },
        Mount::Point {
            at: point(0.0, 10.0),
            u: [None, None, zero],
        },
    ];
    let run = run_static(
        &thermal,
        &StaticInput {
            t_ref: Temperature::new(t_ref),
            materials: &materials,
            body_force: [BodyForce::default(); 3],
            rollers: &[],
            mounts: &mounts,
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());
    // Provenance: the structural run's one upstream is the thermal run (ADR-0010).
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());

    // Every node: u = α·ΔT·(x, y, z).
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let mut max_u_err: f64 = 0.0;
    for n in nodes {
        for i in 0..3 {
            let x = n["xyz_mm"][i].as_f64().expect("xyz_mm");
            let u = n["u_mm"][i].as_f64().expect("u_mm");
            let want = alpha * dt * x;
            max_u_err = max_u_err.max((u - want).abs());
            assert!(
                (u - want).abs() <= tolerances::DISPLACEMENT_MM,
                "node {}, component {i}: u = {u} mm, want {want} mm",
                n["id"]
            );
        }
    }
    println!("largest |u - alpha dT x|: {max_u_err:e} mm");

    // Every tet: no stress, against the stress a fully held part would carry, E·α·ΔT.
    let scale = e * alpha * dt;
    let stress = read_json(&dir.join("stress.json"));
    let tets = stress.as_array().expect("stress.json is an array");
    assert!(!tets.is_empty());
    let mut max_sigma: f64 = 0.0;
    for tet in tets {
        for i in 0..6 {
            let s = tet["sigma_Pa"][i].as_f64().expect("sigma_Pa");
            max_sigma = max_sigma.max(s.abs());
            assert!(
                s.abs() <= tolerances::STRESS_REL * scale,
                "tet {} ({}), component {i}: sigma = {s} Pa, want 0 within {} Pa",
                tet["id"],
                tet["region"],
                tolerances::STRESS_REL * scale
            );
        }
    }
    println!("largest |sigma|: {max_sigma:e} Pa (E alpha dT = {scale:e} Pa)");
}
