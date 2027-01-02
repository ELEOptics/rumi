//! O5 (plan #186): a fixed face and a prescribed displacement, selected by face name, give the
//! series-spring column. The O1 fixture (`metal` 30 mm under `glass` 20 mm, bonded on z = 30 mm) at a
//! uniform 300 K = t_ref, ν = 0, `metal` E = 70 GPa, `glass` E = 80 GPa, mounts `Face` `metal:bottom`
//! fixing x, y, z to 0 and `Face` `glass:top` fixing z to −δ, δ = 0.01 mm.
//!
//! oracle: closed-form two bars in series under an end displacement, ν = 0: one axial force through
//! both, so σ_zz = −δ/(L_m/E_m + L_g/E_g) in every tet, the other components zero; u_x = u_y = 0 and
//! u_z = −δ·(z/E_m)/(L_m/E_m + L_g/E_g) for z ≤ L_m, −δ·(L_m/E_m + (z − L_m)/E_g)/(L_m/E_m + L_g/E_g)
//! above. Piecewise linear with the interface a mesh face, so Tet4 reproduces it to round-off (plan #60 O2).

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{
    BodyForce, Conductivity, Cte, Error, HeatGeneration, Length, Ratio, Stress, Temperature,
};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, Mount, StaticInput, run_static};

use common::{read_json, upstream_of};

#[test]
fn fixed_and_prescribed_series_column() {
    // metal 10 x 10 x 30 mm under glass 10 x 10 x 20 mm, touching on z = 30 mm (fixtures/README.md).
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("face_mounts");
    let _ = std::fs::remove_dir_all(&runs_root);
    let t_ref = 300.0;
    let (l_m, l_g) = (30.0, 20.0);
    // E in Pa; ν = 0 for the exact 1D solution; δ in mm.
    let (e_m, e_g) = (70e9, 80e9);
    let delta = 0.01;
    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };

    // Uniform 300 K = t_ref: no thermal strain.
    let t = Temperature::new(t_ref);
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(1.0)),
        ("glass".to_string(), Conductivity::new(1.0)),
    ]
    .into();
    let thermal = rumi_thermal::run_steady_from_step(
        &step,
        Length::new(5.0),
        &[(plane(Axis::Z, 0.0), t), (plane(Axis::Z, l_m + l_g), t)],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");

    let material = |e: f64| ElasticMaterial {
        e: Stress::new(e),
        nu: Ratio::new(0.0),
        alpha: Cte::new(23e-6),
    };
    let materials: BTreeMap<String, ElasticMaterial> = [
        ("metal".to_string(), material(e_m)),
        ("glass".to_string(), material(e_g)),
    ]
    .into();

    let zero = Some(Length::new(0.0));
    let mounts = |bottom: &str| {
        [
            Mount::Face {
                name: bottom.to_string(),
                u: [zero, zero, zero],
            },
            Mount::Face {
                name: "glass:top".to_string(),
                u: [None, None, Some(Length::new(-delta))],
            },
        ]
    };
    let run_with = |mounts: &[Mount]| {
        run_static(
            &thermal,
            &StaticInput {
                t_ref: Temperature::new(t_ref),
                materials: &materials,
                body_force: [BodyForce::default(); 3],
                rollers: &[],
                mounts,
                nodal_stress: false,
            },
            &rumi_structural::StaticOptions::default(),
            &runs_root,
        )
    };

    // A mount naming a face the mesh does not have fails naming it.
    match run_with(&mounts("metal:botom")) {
        Err(Error::Failed { what, detail }) => {
            println!("metal:botom: {what}: {detail}");
            assert!(
                detail.contains("metal:botom"),
                "want metal:botom in {detail}"
            );
        }
        other => panic!("want Error::Failed naming metal:botom, got {other:?}"),
    }

    let run = run_with(&mounts("metal:bottom")).expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());
    // Provenance: the structural run's one upstream is the thermal run (ADR-0010).
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());

    // Every node: u = (0, 0, u_z(z)), u_z piecewise linear with its kink at the interface.
    let compliance = l_m / e_m + l_g / e_g;
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let mut max_err: f64 = 0.0;
    for n in nodes {
        let z = n["xyz_mm"][2].as_f64().expect("xyz_mm");
        let u_z = if z <= l_m {
            -delta * (z / e_m) / compliance
        } else {
            -delta * (l_m / e_m + (z - l_m) / e_g) / compliance
        };
        for (i, want) in [0.0, 0.0, u_z].into_iter().enumerate() {
            let u = n["u_mm"][i].as_f64().expect("u_mm");
            max_err = max_err.max((u - want).abs());
            assert!(
                (u - want).abs() <= tolerances::DISPLACEMENT_MM,
                "node {} at z = {z} mm, component {i}: u = {u} mm, want {want} mm",
                n["id"]
            );
        }
    }
    println!(
        "u_z: max nodal error {max_err:e} mm (u_z at the top: {} mm)",
        -delta
    );

    // Every tet: σ_zz = −δ/(L_m/E_m + L_g/E_g) (mm / (mm/Pa) = Pa), the other components zero.
    let sigma_zz = -delta / compliance;
    let tol = tolerances::STRESS_REL * sigma_zz.abs();
    let stress = read_json(&dir.join("stress.json"));
    let tets = stress.as_array().expect("stress.json is an array");
    assert!(!tets.is_empty());
    let mut max_err: f64 = 0.0;
    for tet in tets {
        for (i, want) in [0.0, 0.0, sigma_zz, 0.0, 0.0, 0.0].into_iter().enumerate() {
            let s = tet["sigma_Pa"][i].as_f64().expect("sigma_Pa");
            max_err = max_err.max((s - want).abs());
            assert!(
                (s - want).abs() <= tol,
                "tet {} ({}), component {i}: sigma = {s} Pa, want {want} Pa",
                tet["id"],
                tet["region"]
            );
        }
    }
    println!("sigma_zz = {sigma_zz:e} Pa closed form; max element error {max_err:e} Pa");
}

#[test]
fn no_constraint_is_an_elastic_solve_error() {
    // oracle: spec, #192 and `rumi_fem::solve_elastic`'s rustdoc: with no roller and no mount nothing
    // removes the rigid-body motions, so K is singular and the run fails as `elastic solve` instead of
    // writing a displacement. Meshes `two_slab.step`, so it needs Gmsh.
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("face_mounts_unconstrained");
    let _ = std::fs::remove_dir_all(&runs_root);
    let t = Temperature::new(300.0);
    let plane = |at: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(at),
    };
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(1.0)),
        ("glass".to_string(), Conductivity::new(1.0)),
    ]
    .into();
    let thermal = rumi_thermal::run_steady_from_step(
        &step,
        Length::new(5.0),
        &[(plane(0.0), t), (plane(50.0), t)],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");
    let material = ElasticMaterial {
        e: Stress::new(70e9),
        nu: Ratio::new(0.3),
        alpha: Cte::new(23e-6),
    };
    let materials: BTreeMap<String, ElasticMaterial> = [
        ("metal".to_string(), material),
        ("glass".to_string(), material),
    ]
    .into();
    let r = run_static(
        &thermal,
        &StaticInput {
            t_ref: t,
            materials: &materials,
            body_force: [BodyForce::default(); 3],
            rollers: &[],
            mounts: &[],
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    );
    println!("no constraint: {r:?}");
    assert!(
        matches!(
            r,
            Err(Error::Failed {
                what: "elastic solve",
                ..
            })
        ),
        "want Error::Failed {{ what: \"elastic solve\" }}, got {r:?}"
    );
}
