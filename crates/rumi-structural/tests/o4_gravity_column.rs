//! O4 (plan #25): the bar standing on the three rollers of plan #4's O2, ν = 0, under its own weight
//! b = (0, 0, −ρ|g|), sags as the 1D column through the product API, in a run chained
//! structural → thermal → mesh.
//!
//! oracle: closed-form u = (0, 0, −ρ|g|·(L·z − z²/2)/E): with ν = 0 the 1D column solution satisfies the
//! 3D equations and the roller base exactly (σ_zz = −ρ|g|(L − z), every other stress zero).

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{BodyForce, Conductivity, Cte, HeatGeneration, Length, Ratio, Stress, Temperature};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, run_static};

use common::{read_json, upstream_of};

#[test]
fn column_under_self_weight() {
    // Box 10 x 10 x 100 mm at the origin (fixtures/README.md), standing on z = 0.
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("o4_gravity_column");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (t0, length_mm) = (293.15, 100.0);
    // Aluminium-like E (Pa) and ρ|g| (N/m³: 2700 kg/m³ × 9.81 m/s²); ν = 0 for the exact 1D solution.
    let (e, alpha, rho_g) = (69e9, 2.3e-5, 2700.0 * 9.81);
    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };

    // Uniform T0, equal to t_ref: no thermal strain.
    let t = Temperature::new(t0);
    let thermal = rumi_thermal::run_steady_from_step(
        &step,
        Length::new(5.0),
        &[(plane(Axis::Z, 0.0), t), (plane(Axis::Z, length_mm), t)],
        &BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(1.0))]),
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");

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
                    nu: Ratio::new(0.0),
                    alpha: Cte::new(alpha),
                },
            )]),
            body_force: [
                BodyForce::new(0.0),
                BodyForce::new(0.0),
                BodyForce::new(-rho_g),
            ],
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

    // Relative L2 error over the nodes of u against (0, 0, −ρ|g|·(L·z − z²/2)/E), z and L in m.
    let length_m = Length::new(length_mm).m();
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let (mut err2, mut ref2) = (0.0, 0.0);
    for n in nodes {
        let z = Length::new(n["xyz_mm"][2].as_f64().expect("xyz_mm")).m();
        let sag_mm = Length::from_m(-rho_g * (length_m * z - z * z / 2.0) / e).value();
        let want = [0.0, 0.0, sag_mm];
        for (i, w) in want.iter().enumerate() {
            let u = n["u_mm"][i].as_f64().expect("u_mm");
            err2 += (u - w).powi(2);
            ref2 += w * w;
        }
    }
    let rel = (err2 / ref2).sqrt();
    println!("relative L2 error of u: {rel:.3e}");
    assert!(
        rel <= tolerances::COLUMN_SAG_REL,
        "relative L2 error {rel}, tolerance {}",
        tolerances::COLUMN_SAG_REL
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
