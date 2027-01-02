//! O1 (plan #4): a STEP bar becomes nodal temperatures on tagged faces, in a run with provenance.
//!
//! oracle: closed-form steady conduction along a bar between two fixed ends, T(z) = T0 + (T1 − T0) z / L, and its
//! heat flow k A (T1 − T0) / L (Incropera and DeWitt, *Fundamentals of Heat and Mass Transfer*, the plane wall)

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{Conductivity, HeatGeneration, Length, Temperature};
use rumi_thermal::{Axis, FacePlane, run_steady_from_step};
use serde_json::Value;

use common::read_json;

fn z_of(xyz: &Value) -> f64 {
    xyz[2].as_f64().expect("xyz_mm[2] is a number")
}

#[test]
fn bar_linear_profile() {
    // Box 10 x 10 x 100 mm at the origin (fixtures/README.md).
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("o1_bar_steady");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (t0, t1, length, area_m2) = (300.0, 400.0, 100.0, 1e-4);
    let k = 1.0;
    let plane = |z: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };

    let run = run_steady_from_step(
        &step,
        Length::new(5.0),
        &[
            (plane(0.0), Temperature::new(t0)),
            (plane(length), Temperature::new(t1)),
        ],
        &BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(k))]),
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");
    let dir = runs_root.join(run.as_str());
    println!("thermal run: {}", dir.display());
    assert!(
        dir.join("result.vtk").is_file(),
        "result.vtk in {}",
        dir.display()
    );

    // Every node: T = 300 K + z * 1 K/mm.
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    for n in nodes {
        let z = z_of(&n["xyz_mm"]);
        let t = n["T_K"].as_f64().expect("T_K");
        let want = t0 + z * (t1 - t0) / length;
        assert!(
            (t - want).abs() <= tolerances::TEMPERATURE_K,
            "node {}: T = {t} K, want {want} K",
            n["id"]
        );
    }

    // fields.json: one entry per Gmsh surface of the box.
    let fields = read_json(&dir.join("fields.json"));
    let fields = fields.as_object().expect("fields.json is an object");
    assert_eq!(fields.len(), 6, "tags: {:?}", fields.keys());
    assert!(
        fields.keys().all(|t| t.starts_with("gmsh:")),
        "tags: {:?}",
        fields.keys()
    );

    // Heat flow through z = 0: Q = k A dT / L, in W (k in W/(m K), A and L in m).
    let tol = COINCIDENT.length().value();
    let z0_tag = fields
        .iter()
        .find(|(_, f)| {
            let xyz = f["xyz_mm"].as_array().expect("xyz_mm");
            !xyz.is_empty() && xyz.iter().all(|p| z_of(p).abs() <= tol)
        })
        .map(|(tag, _)| tag)
        .expect("a tag on z = 0");
    let reactions = read_json(&dir.join("reactions.json"));
    let q = reactions[z0_tag.as_str()]
        .as_f64()
        .expect("heat flow at z = 0");
    let want_q = k * area_m2 * (t1 - t0) / (length / 1000.0);
    // Magnitude only: the sign convention of a reaction is #12's to define.
    assert!(
        (q.abs() - want_q).abs() <= tolerances::HEAT_FLOW_REL * want_q,
        "Q = {q} W, want {want_q} W"
    );

    // Provenance: thermal -> mesh, with the Gmsh version.
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(manifest["tool"], "rumi-thermal");
    let upstream = manifest["upstream"].as_array().expect("upstream");
    assert_eq!(upstream.len(), 1, "thermal has one upstream: the mesh run");
    let mesh_id = upstream[0].as_str().expect("upstream id");
    let mesh = read_json(&runs_root.join(mesh_id).join("manifest.json"));
    assert_eq!(mesh["tool"], "gmsh");
    assert_eq!(mesh["version"], "4.15.2");
}
