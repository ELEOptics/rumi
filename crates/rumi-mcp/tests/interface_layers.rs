//! R14 (roadmap row `interface-layers`, ADR-0067): the request fields `joints` of `thermal_steady` and
//! `bonds` of `structural_static` reach the core calls: a request with them is the run the core call gives,
//! a request without them (or with them empty) is the run it was, and a value that is not one is
//! `invalid_request` before any run or file is looked for.
//!
//! oracle: property same inputs give the same run id (ADR-0010 content hash), so a request and the core
//! call it stands for name one run; spec E8-01 for the request fields, the error kinds and their order
//! (`agent_docs/specs/E8-01-mcp-tools.md`, as amended by this row).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, HeatTransferCoeff, Length, Ratio,
    StiffnessPerArea, Stress, Temperature,
};
use rumi_mcp::call;
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use rumi_structural::{
    Axis, Bond, BondLayer, ElasticMaterial, ExportDetail, FacePlane, Mount, RunId, StaticInput,
    StaticOptions, run_static,
};
use rumi_thermal::{Joint, SteadyLoads, run_steady_meshed_joined};
use serde_json::{Value, json};

/// `two_slab.step` (`fixtures/README.md`): `metal` 10 × 10 × 30 mm under `glass` 10 × 10 × 20 mm.
fn step() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step")
}

fn fresh(name: &str) -> PathBuf {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs);
    runs
}

/// A `thermal_steady` request on the column held at 300 K and 400 K, with a joint of 500 W/(m²·K)
/// between the metal and the glass.
fn thermal_request() -> Value {
    json!({
        "mesh": {"step_path": step(), "size_mm": 5.0, "order": "linear"},
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 300.0},
            {"axis": "z", "at_mm": 50.0, "t_k": 400.0}
        ],
        "conductivity_w_per_m_k": {"metal": 10.0, "glass": 1.0},
        "joints": [{"between": ["metal", "glass"], "h_w_per_m2_k": 500.0}]
    })
}

/// The core call `thermal_request` stands for, with `joints`.
fn thermal_direct(runs: &Path, joints: &[Joint]) -> RunId {
    let plane = |z: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };
    let k = BTreeMap::from([
        ("metal".to_string(), Conductivity::new(10.0)),
        ("glass".to_string(), Conductivity::new(1.0)),
    ]);
    run_steady_meshed_joined(
        &step(),
        &MeshSpec {
            size: Length::new(5.0),
            order: ElementOrder::Linear,
            boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        },
        &SteadyLoads {
            fixed: &[
                (plane(0.0), Temperature::new(300.0)),
                (plane(50.0), Temperature::new(400.0)),
            ],
            fixed_faces: &[],
            convection: &[],
            flux: &[],
            power: &[],
            k: &k,
            q: HeatGeneration::default(),
            source: None,
        },
        ExportDetail::Faces,
        &BTreeMap::new(),
        joints,
        runs,
    )
    .expect("direct thermal")
}

fn joint() -> Joint {
    Joint {
        between: ["metal".into(), "glass".into()],
        h: HeatTransferCoeff::new(500.0),
    }
}

/// A `structural_static` request on `thermal`, the metal's base held, with a bond between the metal and
/// the glass.
fn structural_request(thermal: &str) -> Value {
    json!({
        "thermal_run_id": thermal,
        "t_ref_k": 300.0,
        "materials": {
            "metal": {"e_pa": 70e9, "nu": 0.33, "alpha_per_k": 2.3e-5},
            "glass": {"e_pa": 80e9, "nu": 0.2, "alpha_per_k": 7e-6}
        },
        "rollers": [],
        "mounts": [{"face": "metal:bottom", "u_mm": [0.0, 0.0, 0.0]}],
        "bonds": [{
            "between": ["metal", "glass"],
            "k_n_pa_per_m": 2e12,
            "k_s_pa_per_m": 5e11,
            "thickness_mm": 0.1,
            "alpha_per_k": 2e-4
        }]
    })
}

/// The core call `structural_request` stands for, with `bonds`.
fn structural_direct(runs: &Path, thermal: &RunId, bonds: &[Bond]) -> RunId {
    let material = |e: f64, nu: f64, alpha: f64| ElasticMaterial {
        e: Stress::new(e),
        nu: Ratio::new(nu),
        alpha: Cte::new(alpha),
    };
    let materials = BTreeMap::from([
        ("metal".to_string(), material(70e9, 0.33, 2.3e-5)),
        ("glass".to_string(), material(80e9, 0.2, 7e-6)),
    ]);
    let mounts = [Mount::Face {
        name: "metal:bottom".into(),
        u: [Some(Length::new(0.0)); 3],
    }];
    run_static(
        thermal,
        &StaticInput {
            t_ref: Temperature::new(300.0),
            materials: &materials,
            body_force: [BodyForce::default(); 3],
            rollers: &[],
            mounts: &mounts,
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions {
            general: Some(&BTreeMap::new()),
            bonds,
            ..StaticOptions::default()
        },
        runs,
    )
    .expect("direct structural")
}

fn bond() -> Bond {
    Bond {
        between: ["metal".into(), "glass".into()],
        layer: BondLayer {
            k_n: StiffnessPerArea::new(2e12),
            k_s: StiffnessPerArea::new(5e11),
            thickness: Length::new(0.1),
            alpha: Cte::new(2e-4),
        },
    }
}

fn manifest(runs: &Path, run_id: &str) -> Value {
    serde_json::from_slice(
        &std::fs::read(runs.join(run_id).join("manifest.json")).expect("manifest.json"),
    )
    .expect("manifest.json")
}

#[test]
fn requests_with_joints_and_bonds_give_the_core_runs() {
    let runs = fresh("requests_with_joints_and_bonds_give_the_core_runs");
    let thermal =
        call("thermal_steady", &thermal_request().to_string(), &runs).expect("thermal call");
    let direct = thermal_direct(&runs, &[joint()]);
    assert_eq!(thermal.run_id, direct.as_str());
    assert!(manifest(&runs, &thermal.run_id)["inputs"]["joints"].is_string());
    assert!(runs.join(&thermal.run_id).join("interfaces.json").is_file());

    let request = structural_request(&thermal.run_id);
    let out = call("structural_static", &request.to_string(), &runs).expect("structural call");
    assert_eq!(
        out.run_id,
        structural_direct(&runs, &direct, &[bond()]).as_str()
    );
    assert!(manifest(&runs, &out.run_id)["inputs"]["bonds"].is_string());

    // The thermal run's joint must be bonded: by the core, after the lookup, as `invalid_request`.
    let mut unbonded = request.clone();
    unbonded.as_object_mut().expect("request").remove("bonds");
    let e = call("structural_static", &unbonded.to_string(), &runs).expect_err("no bond");
    assert_eq!(e.kind, "invalid_request", "{}", e.detail);
    assert!(
        e.detail.contains("joint between metal and glass"),
        "{}",
        e.detail
    );
    // A region the mesh does not have: by the core, as `invalid_request`.
    let mut steel = thermal_request();
    steel["joints"][0]["between"] = json!(["metal", "steel"]);
    let e = call("thermal_steady", &steel.to_string(), &runs).expect_err("no steel");
    assert_eq!(e.kind, "invalid_request", "{}", e.detail);
    assert!(e.detail.contains("steel"), "{}", e.detail);
}

/// A request without the fields, or with them empty, names the run it named before this row: the run of
/// the core call that takes none.
#[test]
fn requests_without_joints_or_bonds_name_the_runs_they_did() {
    let runs = fresh("requests_without_joints_or_bonds_name_the_runs_they_did");
    let mut request = thermal_request();
    request.as_object_mut().expect("request").remove("joints");
    let plain = call("thermal_steady", &request.to_string(), &runs).expect("thermal call");
    let direct = thermal_direct(&runs, &[]);
    assert_eq!(plain.run_id, direct.as_str());
    assert!(manifest(&runs, &plain.run_id)["inputs"]["joints"].is_null());
    request["joints"] = json!([]);
    let empty = call("thermal_steady", &request.to_string(), &runs).expect("thermal call");
    assert_eq!(empty.run_id, plain.run_id);

    let mut request = structural_request(&plain.run_id);
    request.as_object_mut().expect("request").remove("bonds");
    let out = call("structural_static", &request.to_string(), &runs).expect("structural call");
    assert_eq!(out.run_id, structural_direct(&runs, &direct, &[]).as_str());
    assert!(manifest(&runs, &out.run_id)["inputs"]["bonds"].is_null());
    request["bonds"] = json!([]);
    let empty = call("structural_static", &request.to_string(), &runs).expect("structural call");
    assert_eq!(empty.run_id, out.run_id);
}

/// A value that is not one is `invalid_request` before the run and file lookups (spec E8-01, "Ordering
/// when several apply"): the STEP and the thermal run named here do not exist, and neither is reported.
/// Each request is a good one with one value changed.
#[test]
fn bad_joint_and_bond_values_are_refused_before_the_lookups() {
    let runs = fresh("bad_joint_and_bond_values_are_refused_before_the_lookups");
    let mut good = thermal_request();
    good["mesh"]["step_path"] = json!(step().with_file_name("no_such_part.step"));
    let e = call("thermal_steady", &good.to_string(), &runs).expect_err("no STEP");
    assert_eq!(
        e.kind, "step_not_found",
        "the good request gets to the lookup: {}",
        e.detail
    );
    for (what, pointer, value, names) in [
        (
            "a zero h",
            "/joints/0/h_w_per_m2_k",
            json!(0.0),
            "h_w_per_m2_k",
        ),
        (
            "a negative h",
            "/joints/0/h_w_per_m2_k",
            json!(-5.0),
            "h_w_per_m2_k",
        ),
        (
            "a joint between a region and itself",
            "/joints/0/between",
            json!(["glass", "glass"]),
            "both are glass",
        ),
    ] {
        let mut request = good.clone();
        *request.pointer_mut(pointer).expect(pointer) = value;
        let e = call("thermal_steady", &request.to_string(), &runs).expect_err(what);
        assert_eq!(e.kind, "invalid_request", "{what}: {}", e.detail);
        assert!(e.detail.contains(names), "{what}: {}", e.detail);
        assert!(e.detail.contains("joints[0]"), "{what}: {}", e.detail);
    }
    let mut request = good.clone();
    request["joints"][0]["h"] = json!(500.0);
    let e = call("thermal_steady", &request.to_string(), &runs).expect_err("unknown field");
    assert_eq!(e.kind, "invalid_request", "{}", e.detail);

    let good = structural_request(&"0".repeat(64));
    let e = call("structural_static", &good.to_string(), &runs).expect_err("no thermal run");
    assert_eq!(
        e.kind, "run_not_found",
        "the good request gets to the lookup: {}",
        e.detail
    );
    for (what, pointer, value, names) in [
        ("a zero k_n", "/bonds/0/k_n_pa_per_m", json!(0.0), "k_n"),
        (
            "a negative k_s",
            "/bonds/0/k_s_pa_per_m",
            json!(-1.0),
            "k_s",
        ),
        (
            "a negative thickness",
            "/bonds/0/thickness_mm",
            json!(-0.1),
            "thickness",
        ),
        (
            "a bond between a region and itself",
            "/bonds/0/between",
            json!(["metal", "metal"]),
            "both are metal",
        ),
    ] {
        let mut request = good.clone();
        *request.pointer_mut(pointer).expect(pointer) = value;
        let e = call("structural_static", &request.to_string(), &runs).expect_err(what);
        assert_eq!(e.kind, "invalid_request", "{what}: {}", e.detail);
        assert!(e.detail.contains(names), "{what}: {}", e.detail);
        assert!(e.detail.contains("bonds[0]"), "{what}: {}", e.detail);
    }
    let mut request = good.clone();
    request["bonds"][0]["k_n"] = json!(1.0);
    let e = call("structural_static", &request.to_string(), &runs).expect_err("unknown field");
    assert_eq!(e.kind, "invalid_request", "{}", e.detail);
}
