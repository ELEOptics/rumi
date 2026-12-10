//! R14 (roadmap row `loads-by-face`): the request fields `fixed_faces`, `flux`, `power` and `heat_source`
//! of `thermal_steady` and `pressure` and `gravity` of `structural_static` reach the core calls: a request
//! with them is the run the core call gives, and what the core refuses comes back as an existing error
//! kind.
//!
//! oracle: property same inputs give the same run id (ADR-0010 content hash), so a request and the core
//! call it stands for name one run; spec E8-01 for the request fields and the error kinds
//! (`agent_docs/specs/E8-01-mcp-tools.md`, as amended by this row).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::{
    Acceleration, BodyForce, Conductivity, Cte, Density, HeatFlow, HeatFlux, HeatGeneration,
    Length, Point3, Ratio, Stress, Temperature,
};
use rumi_mcp::call;
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use rumi_structural::{
    Axis, ElasticMaterial, ExportDetail, FacePlane, Gravity, Pressure, RunId, StaticInput,
    StaticOptions, run_static,
};
use rumi_thermal::{Flux, HeatField, Power, SteadyLoads, run_steady_meshed_exporting};
use serde_json::{Value, json};

/// `two_slab.step` (`fixtures/README.md`): `metal` 10 × 10 × 30 mm under `glass` 10 × 10 × 20 mm, with
/// the faces `metal:bottom` and `glass:top` named.
fn step() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step")
}

fn fresh(name: &str) -> PathBuf {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs);
    runs
}

/// A `thermal_steady` request on the column with every load by face.
fn thermal_request() -> Value {
    json!({
        "mesh": {"step_path": step(), "size_mm": 5.0, "order": "linear"},
        "fixed": [],
        "fixed_faces": [{"face": "metal:bottom", "t_k": 300.0}],
        "flux": [{"face": "glass:top", "q_w_per_m2": 1000.0}],
        "power": [{"face": "glass:top", "p_w": 0.05}],
        "conductivity_w_per_m_k": {"metal": 200.0, "glass": 1.0},
        "heat_generation_w_per_m3": 1000.0,
        "heat_source": {
            "origin_mm": [0.0, 0.0, 0.0],
            "spacing_mm": [10.0, 10.0, 50.0],
            "counts": [2, 2, 2],
            "q_w_per_m3": [1e4, 1e4, 1e4, 1e4, 2e4, 2e4, 2e4, 2e4]
        }
    })
}

/// The core call `thermal_request` stands for.
fn thermal_direct(runs: &Path) -> RunId {
    let k = BTreeMap::from([
        ("metal".to_string(), Conductivity::new(200.0)),
        ("glass".to_string(), Conductivity::new(1.0)),
    ]);
    let mm = Length::new;
    let source = HeatField {
        origin: Point3 {
            x: mm(0.0),
            y: mm(0.0),
            z: mm(0.0),
        },
        spacing: [mm(10.0), mm(10.0), mm(50.0)],
        counts: [2, 2, 2],
        values: [1e4, 1e4, 1e4, 1e4, 2e4, 2e4, 2e4, 2e4]
            .map(HeatGeneration::new)
            .to_vec(),
    };
    run_steady_meshed_exporting(
        &step(),
        &MeshSpec {
            size: Length::new(5.0),
            order: ElementOrder::Linear,
            boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        },
        &SteadyLoads {
            fixed: &[],
            fixed_faces: &[("metal:bottom".to_string(), Temperature::new(300.0))],
            convection: &[],
            flux: &[Flux {
                face: "glass:top".to_string(),
                q: HeatFlux::new(1000.0),
            }],
            power: &[Power {
                face: "glass:top".to_string(),
                p: HeatFlow::new(0.05),
            }],
            k: &k,
            q: HeatGeneration::new(1000.0),
            source: Some(&source),
        },
        ExportDetail::Faces,
        runs,
    )
    .expect("direct thermal")
}

#[test]
fn requests_with_loads_by_face_give_the_core_runs() {
    let runs = fresh("requests_with_loads_by_face_give_the_core_runs");
    let thermal =
        call("thermal_steady", &thermal_request().to_string(), &runs).expect("thermal call");
    let direct = thermal_direct(&runs);
    assert_eq!(thermal.run_id, direct.as_str());
    // The loads are in the run: its manifest lists each as an input.
    let manifest: Value = serde_json::from_slice(
        &std::fs::read(runs.join(&thermal.run_id).join("manifest.json")).expect("manifest.json"),
    )
    .expect("manifest.json");
    for input in ["fixed_faces", "flux", "power", "source"] {
        assert!(manifest["inputs"][input].is_string(), "{input} is an input");
    }

    let request = json!({
        "thermal_run_id": thermal.run_id,
        "t_ref_k": 300.0,
        "materials": {
            "metal": {"e_pa": 70e9, "nu": 0.33, "alpha_per_k": 2.3e-5},
            "glass": {"e_pa": 80e9, "nu": 0.2, "alpha_per_k": 7e-6}
        },
        "rollers": [
            {"axis": "z", "at_mm": 0.0, "fix": "z"},
            {"axis": "x", "at_mm": 0.0, "fix": "x"},
            {"axis": "y", "at_mm": 0.0, "fix": "y"}
        ],
        "pressure": [{"face": "glass:top", "p_pa": 1e5}],
        "gravity": {
            "g_m_per_s2": [0.0, 0.0, -9.81],
            "density_kg_per_m3": {"metal": 2700.0, "glass": 2200.0}
        },
        "export": "stress"
    });
    let out = call("structural_static", &request.to_string(), &runs).expect("structural call");
    let material = |e: f64, nu: f64, alpha: f64| ElasticMaterial {
        e: Stress::new(e),
        nu: Ratio::new(nu),
        alpha: Cte::new(alpha),
    };
    let materials = BTreeMap::from([
        ("metal".to_string(), material(70e9, 0.33, 2.3e-5)),
        ("glass".to_string(), material(80e9, 0.2, 7e-6)),
    ]);
    let density = BTreeMap::from([
        ("metal".to_string(), Density::new(2700.0)),
        ("glass".to_string(), Density::new(2200.0)),
    ]);
    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };
    let direct = run_static(
        &direct,
        &StaticInput {
            t_ref: Temperature::new(300.0),
            materials: &materials,
            body_force: [BodyForce::default(); 3],
            rollers: &[
                (plane(Axis::Z, 0.0), Axis::Z),
                (plane(Axis::X, 0.0), Axis::X),
                (plane(Axis::Y, 0.0), Axis::Y),
            ],
            mounts: &[],
            nodal_stress: false,
        },
        &StaticOptions {
            export: ExportDetail::Stress,
            pressure: &[Pressure {
                face: "glass:top".to_string(),
                p: Stress::new(1e5),
            }],
            gravity: Some(Gravity {
                g: [0.0, 0.0, -9.81].map(Acceleration::new),
                density: &density,
            }),
            ..Default::default()
        },
        &runs,
    )
    .expect("direct structural");
    assert_eq!(out.run_id, direct.as_str());

    // What the core refuses, by kind. Each request is the good one with one field changed.
    let refused = |tool: &str, mut request: Value, pointer: &str, value: Value| {
        *request.pointer_mut(pointer).expect(pointer) = value;
        call(tool, &request.to_string(), &runs).expect_err("a refusal")
    };
    let e = refused(
        "structural_static",
        request.clone(),
        "/pressure/0/face",
        json!("glass:lid"),
    );
    assert_eq!(e.kind, "unknown_face", "{}", e.detail);
    assert!(
        e.detail.contains("glass:top"),
        "the known faces: {}",
        e.detail
    );
    let e = refused(
        "structural_static",
        request.clone(),
        "/gravity/density_kg_per_m3",
        json!({"metal": 2700.0}),
    );
    assert_eq!(e.kind, "unknown_region", "{}", e.detail);
    assert!(e.detail.contains("glass"), "{}", e.detail);
    let e = refused(
        "structural_static",
        request.clone(),
        "/gravity/density_kg_per_m3/glass",
        json!(-1.0),
    );
    assert_eq!(e.kind, "invalid_request", "{}", e.detail);
    // An unknown field of a new object is refused as every unknown field is.
    let e = refused(
        "structural_static",
        request.clone(),
        "/pressure/0",
        json!({"face": "glass:top", "p_pa": 1e5, "p_bar": 1.0}),
    );
    assert_eq!(e.kind, "invalid_request", "{}", e.detail);

    for (pointer, face) in [
        ("/fixed_faces/0/face", "metal:base"),
        ("/flux/0/face", "glass:lid"),
        ("/power/0/face", "glass:lid"),
    ] {
        let e = refused("thermal_steady", thermal_request(), pointer, json!(face));
        assert_eq!(e.kind, "unknown_face", "{pointer}: {}", e.detail);
        assert!(e.detail.contains(face), "{pointer}: {}", e.detail);
    }
    // A grid that stops at z = 25 mm does not cover the column.
    let e = refused(
        "thermal_steady",
        thermal_request(),
        "/heat_source/spacing_mm/2",
        json!(25.0),
    );
    assert_eq!(e.kind, "invalid_request", "{}", e.detail);
    assert!(e.detail.contains("outside the source grid"), "{}", e.detail);
    let e = refused(
        "thermal_steady",
        thermal_request(),
        "/heat_source/counts",
        json!([2, 2, 3]),
    );
    assert_eq!(e.kind, "invalid_request", "{}", e.detail);
    let e = refused(
        "thermal_steady",
        thermal_request(),
        "/heat_source",
        json!({"origin_mm": [0, 0, 0], "spacing_mm": [10, 10, 50], "counts": [2, 2, 2]}),
    );
    assert_eq!(e.kind, "invalid_request", "{}", e.detail);
}

/// Review of the row: a load whose own values are wrong is `invalid_request` before the run and file
/// lookups (spec E8-01, "Ordering when several apply"), so nothing is meshed for it.
#[test]
fn a_bad_load_value_is_refused_before_the_lookups() {
    // oracle: spec E8-01's ordering, `invalid_request` first, then the run and file lookups
    let runs = fresh("a_bad_load_value_is_refused_before_the_lookups");
    let missing = json!(step().with_file_name("no_such_part.step"));
    for (pointer, value) in [
        ("/heat_source/counts", json!([1, 2, 2])),
        ("/heat_source/spacing_mm/1", json!(0.0)),
        ("/heat_source/q_w_per_m3", json!([1e4, 1e4, 1e4])),
    ] {
        let mut request = thermal_request();
        *request.pointer_mut("/mesh/step_path").expect("step_path") = missing.clone();
        *request.pointer_mut(pointer).expect(pointer) = value;
        let e = call("thermal_steady", &request.to_string(), &runs).expect_err(pointer);
        assert_eq!(e.kind, "invalid_request", "{pointer}: {}", e.detail);
    }
    let structural = json!({
        "thermal_run_id": "0".repeat(64),
        "t_ref_k": 300.0,
        "materials": {"metal": {"e_pa": 70e9, "nu": 0.33, "alpha_per_k": 2.3e-5}},
        "rollers": [],
        "pressure": [{"face": "glass:top", "p_pa": 1e5}],
        "gravity": {"g_m_per_s2": [0.0, 0.0, -9.81], "density_kg_per_m3": {"metal": 2700.0}}
    });
    let mut request = structural.clone();
    *request
        .pointer_mut("/gravity/density_kg_per_m3/metal")
        .expect("density") = json!(-1.0);
    let e = call("structural_static", &request.to_string(), &runs).expect_err("density");
    assert_eq!(e.kind, "invalid_request", "{}", e.detail);
    assert!(
        !runs.exists() || std::fs::read_dir(&runs).expect("runs").count() == 0,
        "no run is written"
    );
}
