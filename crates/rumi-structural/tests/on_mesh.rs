//! #2726: `run_static` with `options.mesh` is `run_static` without it, after the mesh is opened (ADR-0074).
//!
//! oracle: metamorphic the two-slab Gmsh mesh with or without `options.mesh` gives the same run id and byte-equal `nodal.json`

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{BodyForce, Conductivity, Cte, HeatGeneration, Length, Ratio, Stress, Temperature};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, Mount, StaticInput, run_static};

use common::upstream_of;

#[test]
fn run_static_on_an_opened_mesh_is_the_run_without_it() {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("on_mesh");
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

    let material = |e: f64| ElasticMaterial {
        e: Stress::new(e),
        nu: Ratio::new(0.0),
        alpha: Cte::new(23e-6),
    };
    let materials: BTreeMap<String, ElasticMaterial> = [
        ("metal".to_string(), material(70e9)),
        ("glass".to_string(), material(80e9)),
    ]
    .into();
    let zero = Some(Length::new(0.0));
    let mounts = [
        Mount::Face {
            name: "metal:bottom".to_string(),
            u: [zero, zero, zero],
        },
        Mount::Face {
            name: "glass:top".to_string(),
            u: [None, None, Some(Length::new(-0.01))],
        },
    ];
    let input = StaticInput {
        t_ref: t,
        materials: &materials,
        body_force: [BodyForce::default(); 3],
        rollers: &[],
        mounts: &mounts,
        nodal_stress: true,
    };

    let via_with = run_static(
        &thermal,
        &input,
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("run_static without a mesh");
    // Read, then delete, the first run's `nodal.json` so the run is incomplete and the second call
    // rebuilds it (spec E2-04).
    let nodal_path = |r: &rumi_jobs::RunId| runs_root.join(r.as_str()).join("nodal.json");
    let with_bytes = std::fs::read(nodal_path(&via_with)).expect("nodal.json");
    std::fs::remove_file(nodal_path(&via_with)).expect("remove nodal.json");

    let thermal_manifest =
        common::read_json(&runs_root.join(thermal.as_str()).join("manifest.json"));
    let mesh_run = upstream_of(&thermal_manifest);
    let mesh = rumi_mesh_gmsh::open_mesh(&runs_root.join(mesh_run)).expect("open mesh");
    let via_mesh = run_static(
        &thermal,
        &input,
        &rumi_structural::StaticOptions {
            mesh: Some(&mesh),
            ..Default::default()
        },
        &runs_root,
    )
    .expect("on_mesh");

    assert_eq!(via_with, via_mesh, "same run id");
    let mesh_bytes = std::fs::read(nodal_path(&via_mesh)).expect("nodal.json rewritten");
    assert_eq!(with_bytes, mesh_bytes, "byte-equal nodal.json");
}

#[test]
fn a_rewritten_mesh_under_a_thermal_run_is_stale() {
    // oracle: property: the thermal run recorded its mesh run's file hashes; a mesh rewritten since is
    // refused as "stale run" by both entries, before the mesh is opened (spec E2-04).
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("on_mesh_stale");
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
        nu: Ratio::new(0.0),
        alpha: Cte::new(23e-6),
    };
    let materials: BTreeMap<String, ElasticMaterial> = [
        ("metal".to_string(), material),
        ("glass".to_string(), material),
    ]
    .into();
    let zero = Some(Length::new(0.0));
    let mounts = [Mount::Face {
        name: "metal:bottom".to_string(),
        u: [zero, zero, zero],
    }];
    let input = StaticInput {
        t_ref: t,
        materials: &materials,
        body_force: [BodyForce::default(); 3],
        rollers: &[],
        mounts: &mounts,
        nodal_stress: false,
    };
    let thermal_manifest =
        common::read_json(&runs_root.join(thermal.as_str()).join("manifest.json"));
    let mesh_dir = runs_root.join(upstream_of(&thermal_manifest));
    let mesh = rumi_mesh_gmsh::open_mesh(&mesh_dir).expect("open mesh");

    let msh = mesh_dir.join("mesh.msh");
    let mut bytes = std::fs::read(&msh).expect("mesh.msh");
    bytes.extend_from_slice(b"\n");
    std::fs::write(&msh, bytes).expect("rewrite mesh.msh");

    let is_stale = |r: Result<rumi_jobs::RunId, rumi_core::Error>| {
        matches!(
            r,
            Err(rumi_core::Error::Failed {
                what: "stale run",
                ..
            })
        )
    };
    assert!(
        is_stale(run_static(
            &thermal,
            &input,
            &rumi_structural::StaticOptions::default(),
            &runs_root
        )),
        "with"
    );
    assert!(
        is_stale(run_static(
            &thermal,
            &input,
            &rumi_structural::StaticOptions {
                mesh: Some(&mesh),
                ..Default::default()
            },
            &runs_root
        )),
        "on_mesh"
    );
}

#[test]
fn an_unparseable_nodal_json_under_a_thermal_run_is_stale() {
    // oracle: spec E8-01:115: the stale check runs before the upstream's files are opened, so a
    // thermal `nodal.json` rewritten to bytes that do not parse is `stale run`, not a JSON error.
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("on_mesh_garbage");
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
        nu: Ratio::new(0.0),
        alpha: Cte::new(23e-6),
    };
    let materials: BTreeMap<String, ElasticMaterial> = [
        ("metal".to_string(), material),
        ("glass".to_string(), material),
    ]
    .into();
    let zero = Some(Length::new(0.0));
    let mounts = [Mount::Face {
        name: "metal:bottom".to_string(),
        u: [zero, zero, zero],
    }];
    let input = StaticInput {
        t_ref: t,
        materials: &materials,
        body_force: [BodyForce::default(); 3],
        rollers: &[],
        mounts: &mounts,
        nodal_stress: false,
    };
    let thermal_manifest =
        common::read_json(&runs_root.join(thermal.as_str()).join("manifest.json"));
    let mesh = rumi_mesh_gmsh::open_mesh(&runs_root.join(upstream_of(&thermal_manifest)))
        .expect("open mesh");
    std::fs::write(
        runs_root.join(thermal.as_str()).join("nodal.json"),
        b"garbage",
    )
    .expect("rewrite nodal.json");

    let is_stale = |r: Result<rumi_jobs::RunId, rumi_core::Error>| {
        matches!(
            r,
            Err(rumi_core::Error::Failed {
                what: "stale run",
                ..
            })
        )
    };
    assert!(
        is_stale(run_static(
            &thermal,
            &input,
            &rumi_structural::StaticOptions::default(),
            &runs_root
        )),
        "with"
    );
    assert!(
        is_stale(run_static(
            &thermal,
            &input,
            &rumi_structural::StaticOptions {
                mesh: Some(&mesh),
                ..Default::default()
            },
            &runs_root
        )),
        "on_mesh"
    );
}
