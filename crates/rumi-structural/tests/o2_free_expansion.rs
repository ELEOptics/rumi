//! O2 (plan #4): a uniform-ΔT thermal run of the bar drives a static solve on three rollers, giving free
//! expansion u = α·ΔT·(x, y, z) at every node, in a run chained structural → thermal → mesh.
//!
//! oracle: closed-form a body free to expand under a uniform ΔT moves by α ΔT x from its fixed point; the field is
//! linear, so the linear tetrahedron holds it to round-off

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{BodyForce, Conductivity, Cte, HeatGeneration, Length, Ratio, Stress, Temperature};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, run_static};

use common::{read_json, upstream_of};

#[test]
fn bar_free_expansion() {
    // Box 10 x 10 x 100 mm at the origin (fixtures/README.md). Aluminium-like material.
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("o2_free_expansion");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (t0, dt, length) = (293.15, 100.0, 100.0);
    let (e, nu, alpha) = (69e9, 0.33, 2.3e-5);
    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };

    // Uniform T0 + ΔT: both ends of the bar at the same temperature.
    let hot = Temperature::new(t0 + dt);
    let thermal = rumi_thermal::run_steady_from_step(
        &step,
        Length::new(5.0),
        &[(plane(Axis::Z, 0.0), hot), (plane(Axis::Z, length), hot)],
        &BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(1.0))]),
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");

    // Three rollers remove all six rigid-body modes.
    let rollers = [
        (plane(Axis::X, 0.0), Axis::X),
        (plane(Axis::Y, 0.0), Axis::Y),
        (plane(Axis::Z, 0.0), Axis::Z),
    ];
    let run = run_static(
        &thermal,
        &rumi_structural::StaticInput {
            t_ref: Temperature::new(t0),
            materials: &BTreeMap::from([(
                "gmsh:1".to_string(),
                ElasticMaterial {
                    e: Stress::new(e),
                    nu: Ratio::new(nu),
                    alpha: Cte::new(alpha),
                },
            )]),
            body_force: [BodyForce::default(); 3],
            rollers: &rollers,
            mounts: &[],
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());
    assert!(
        dir.join("result.vtk").is_file(),
        "result.vtk in {}",
        dir.display()
    );

    // Every node: u = α·ΔT·(x, y, z).
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    for n in nodes {
        for i in 0..3 {
            let x = n["xyz_mm"][i].as_f64().expect("xyz_mm");
            let u = n["u_mm"][i].as_f64().expect("u_mm");
            let want = alpha * dt * x;
            assert!(
                (u - want).abs() <= tolerances::DISPLACEMENT_MM,
                "node {} component {i}: u = {u} mm, want {want} mm",
                n["id"]
            );
        }
    }

    // fields.json: u on every Gmsh surface of the box.
    let fields = read_json(&dir.join("fields.json"));
    let fields = fields.as_object().expect("fields.json is an object");
    assert_eq!(fields.len(), 6, "tags: {:?}", fields.keys());
    assert!(
        fields
            .iter()
            .all(|(t, f)| t.starts_with("gmsh:") && f["u_mm"].is_array()),
        "fields: {fields:?}"
    );

    // Provenance: structural -> thermal -> mesh.
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(manifest["tool"], "rumi-structural");
    let thermal_id = upstream_of(&manifest);
    assert_eq!(thermal_id, thermal.as_str());
    let thermal_m = read_json(&runs_root.join(thermal_id).join("manifest.json"));
    assert_eq!(thermal_m["tool"], "rumi-thermal");
    let mesh_m = read_json(
        &runs_root
            .join(upstream_of(&thermal_m))
            .join("manifest.json"),
    );
    assert_eq!(mesh_m["tool"], "gmsh");
}
