//! O1 (plan #453): a uniform-temperature thermal run of the scripted triplet (`fixtures/step/triplet.step`)
//! drives a static solve on one roller and two point mounts, giving T = 313.15 K and stress-free free
//! expansion u = α·ΔT·(x − 14.5, y, z + 1.914) at every node, the optical faces `opt:0` ... `opt:5` included.
//!
//! oracle: closed-form uniform temperature (constant Dirichlet data, no source) and free expansion about the
//! mounts: one α in every region gives zero elastic strain whatever E, and Tet4 holds the linear field
//! exactly (plan #4, O2).

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, Mount, StaticInput, run_static_with};
use serde_json::Value;

use common::{read_json, upstream_of};

/// The barrel's end planes, mm (`fixtures/step/triplet.py`): the roller plane and the far end.
const Z_BOTTOM: f64 = -1.914;
const Z_TOP: f64 = 19.5;
/// The barrel vertices the point mounts sit on, mm: (x, 0, `Z_BOTTOM`).
const X_OUTER: f64 = 14.5;
const X_INNER: f64 = 11.715;

#[test]
#[ignore = "#455: unskipped by #458"]
fn triplet_uniform_heating_expands_freely() {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/triplet.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("triplet_run");
    let (t_ref, t) = (293.15, 313.15);
    let dt = t - t_ref;
    let alpha = 2.3e-5;
    let plane = |at: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    };

    // Uniform 313.15 K: both barrel end planes at the same temperature, one conductivity.
    let hot = Temperature::new(t);
    let k: BTreeMap<String, Conductivity> = ["barrel", "lens1", "lens2", "lens3"]
        .iter()
        .map(|r| (r.to_string(), Conductivity::new(1.0)))
        .collect();
    let thermal = rumi_thermal::run_steady_from_step(
        &step,
        Length::new(2.0),
        &[(plane(Z_BOTTOM), hot), (plane(Z_TOP), hot)],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");

    // One α, E by region: zero elastic strain whatever E.
    let material = |e: f64, nu: f64| ElasticMaterial {
        e: Stress::new(e),
        nu: Ratio::new(nu),
        alpha: Cte::new(alpha),
    };
    let materials: BTreeMap<String, ElasticMaterial> = [
        ("barrel", material(69e9, 0.33)),
        ("lens1", material(82e9, 0.21)),
        ("lens2", material(60e9, 0.22)),
        ("lens3", material(90e9, 0.25)),
    ]
    .into_iter()
    .map(|(r, m)| (r.to_string(), m))
    .collect();

    // A roller (z) on the bottom plane; point mounts on two barrel vertices fix x, y and the rotation about z.
    let point = |x: f64| Point3 {
        x: Length::new(x),
        y: Length::new(0.0),
        z: Length::new(Z_BOTTOM),
    };
    let zero = Some(Length::new(0.0));
    let mounts = [
        Mount::Point {
            at: point(X_OUTER),
            u: [zero, zero, None],
        },
        Mount::Point {
            at: point(X_INNER),
            u: [None, zero, None],
        },
    ];
    let rollers = [(plane(Z_BOTTOM), Axis::Z)];
    let run = run_static_with(
        &thermal,
        &StaticInput {
            t_ref: Temperature::new(t_ref),
            materials: &materials,
            body_force: [BodyForce::default(); 3],
            rollers: &rollers,
            mounts: &mounts,
            nodal_stress: false,
        },
        &runs_root,
    )
    .expect("structural run");
    let thermal_dir = runs_root.join(thermal.as_str());
    let dir = runs_root.join(run.as_str());
    println!("thermal run: {}", thermal_dir.display());
    println!("structural run: {}", dir.display());
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());

    let want_u = |xyz: [f64; 3]| {
        [
            alpha * dt * (xyz[0] - X_OUTER),
            alpha * dt * xyz[1],
            alpha * dt * (xyz[2] - Z_BOTTOM),
        ]
    };
    let xyz_of = |v: &Value| -> [f64; 3] {
        std::array::from_fn(|i| v["xyz_mm"][i].as_f64().expect("xyz_mm"))
    };
    let (mut max_t_all, mut max_u_all): (f64, f64) = (0.0, 0.0);
    let (mut max_t_opt, mut max_u_opt): (f64, f64) = (0.0, 0.0);

    // Every node of both nodal.json files: T from the thermal run, u from the structural run. The mounts sit
    // off the optical faces, so a wrong mount shows there.
    let thermal_nodal = read_json(&thermal_dir.join("nodal.json"));
    let thermal_nodes = thermal_nodal
        .as_array()
        .expect("thermal nodal.json is an array");
    assert!(!thermal_nodes.is_empty());
    for n in thermal_nodes {
        let te = (n["T_K"].as_f64().expect("T_K") - t).abs();
        max_t_all = max_t_all.max(te);
        assert!(
            te <= tolerances::TEMPERATURE_K,
            "node {}: T off by {te} K",
            n["id"]
        );
    }
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert_eq!(nodes.len(), thermal_nodes.len(), "one mesh, one node count");
    for n in nodes {
        let want = want_u(xyz_of(n));
        for (i, w) in want.iter().enumerate() {
            let u = n["u_mm"][i].as_f64().expect("u_mm");
            max_u_all = max_u_all.max((u - w).abs());
            assert!(
                (u - w).abs() <= tolerances::DISPLACEMENT_MM,
                "node {} component {i}: u = {u} mm, want {w} mm",
                n["id"]
            );
        }
    }

    // The optical faces of each run's export.json (the file phos-core reads, ADR-0018).
    for (label, run_dir) in [("thermal", &thermal_dir), ("structural", &dir)] {
        let export = read_json(&run_dir.join("export.json"));
        let faces = export["faces"].as_object().expect("export.json faces");
        for k in 0..6 {
            let tag = format!("opt:{k}");
            let face = faces.get(&tag).unwrap_or_else(|| {
                panic!("{label} export.json has no {tag}; has {:?}", faces.keys())
            });
            let count = face["nodes"].as_array().expect("nodes").len();
            assert!(count > 0, "{label} {tag}: no nodes");
            let xyz = face["xyz_mm"].as_array().expect("xyz_mm");
            assert_eq!(xyz.len(), count, "{label} {tag}: xyz_mm length");
            if label == "thermal" {
                let ts = face["T_K"].as_array().expect("thermal T_K");
                assert_eq!(ts.len(), count, "{label} {tag}: T_K length");
                for v in ts {
                    let te = (v.as_f64().expect("T_K") - t).abs();
                    max_t_opt = max_t_opt.max(te);
                    assert!(te <= tolerances::TEMPERATURE_K, "{tag}: T off by {te} K");
                }
            } else {
                let us = face["u_mm"].as_array().expect("structural u_mm");
                assert_eq!(us.len(), count, "{label} {tag}: u_mm length");
                for (p, u) in xyz.iter().zip(us) {
                    let want = want_u(std::array::from_fn(|i| p[i].as_f64().expect("xyz")));
                    for (i, w) in want.iter().enumerate() {
                        let got = u[i].as_f64().expect("u_mm");
                        max_u_opt = max_u_opt.max((got - w).abs());
                        assert!(
                            (got - w).abs() <= tolerances::DISPLACEMENT_MM,
                            "{tag} component {i}: u = {got} mm, want {w} mm"
                        );
                    }
                }
            }
        }
    }
    println!("largest |T - 313.15|: all nodes {max_t_all:e} K, opt faces {max_t_opt:e} K");
    println!(
        "largest |u - alpha dT (x - 14.5, y, z + 1.914)|: all nodes {max_u_all:e} mm, opt faces {max_u_opt:e} mm"
    );
}
