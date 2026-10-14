//! E8-01 (#574) tool table: a request JSON gives the run id of the direct core call.
//! oracle: property same inputs give the same run id (ADR-0010 content hash)

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{
    BodyForce, Conductivity, Cte, HeatGeneration, Length, Point3, Ratio, Stress, Temperature,
};
use rumi_mcp::{call, tools};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};
use rumi_structural::{
    Axis, ElasticMaterial, FacePlane, Mount, RunId, StaticInput, run_static_with,
};
use rumi_thermal::run_steady_meshed;

fn bar() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step")
}

/// Given `bar.step`, a `mesh` request and a `thermal_steady` request (both ends fixed, k = 1 on `gmsh:1`);
/// when `call` runs each; then each run id is the one the direct core call gives, and the tool table names
/// both tools with an object schema.
#[test]
fn requests_match_core_calls() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("requests_match_core_calls");
    let step = bar();
    let spec = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Linear,
    };
    let mesh_json = serde_json::json!({
        "step_path": step, "size_mm": 5.0, "order": "linear"
    });

    let out = call("mesh", &mesh_json.to_string(), &runs).expect("mesh call");
    let (direct, _) = mesh_step_spec(&step, &spec, &runs).expect("direct mesh");
    assert_eq!(out.run_id, direct.id.as_str());
    assert_eq!(out.result["run_id"], direct.id.as_str());
    assert!(out.result["nodes"].as_u64().unwrap() > 0);
    assert!(out.result["tets"].as_u64().unwrap() > 0);
    assert_eq!(out.result["regions"], serde_json::json!(["gmsh:1"]));
    assert_eq!(out.result["faces"].as_array().unwrap().len(), 6);

    let thermal_json = serde_json::json!({
        "mesh": mesh_json,
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 300.0},
            {"axis": "z", "at_mm": 100.0, "t_k": 400.0}
        ],
        "conductivity_w_per_m_k": {"gmsh:1": 1.0}
    });
    let out = call("thermal_steady", &thermal_json.to_string(), &runs).expect("thermal call");
    let plane = |z: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };
    let direct = run_steady_meshed(
        &step,
        &spec,
        &[
            (plane(0.0), Temperature::new(300.0)),
            (plane(100.0), Temperature::new(400.0)),
        ],
        &[],
        &BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(1.0))]),
        HeatGeneration::default(),
        &runs,
    )
    .expect("direct thermal");
    assert_eq!(out.run_id, direct.as_str());

    let names: Vec<_> = tools().iter().map(|t| t.name).collect();
    assert!(
        names.contains(&"mesh") && names.contains(&"thermal_steady"),
        "{names:?}"
    );
    for t in tools() {
        assert_eq!(t.input_schema["type"], "object", "{}", t.name);
    }
}

/// Given the thermal run of `bar.step` held at 350 K and a `structural_static` request with rollers on three
/// planes, a point mount, a material, a body force and `nodal_stress`; when `call` runs it; then the run id
/// is the one `run_static_with` gives for the same inputs, and the nodal stress file exists.
#[test]
fn structural_request_matches_core_call() {
    let runs =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("structural_request_matches_core_call");
    let step = bar();
    let thermal_json = serde_json::json!({
        "mesh": {"step_path": step, "size_mm": 5.0, "order": "linear"},
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 350.0},
            {"axis": "z", "at_mm": 100.0, "t_k": 350.0}
        ],
        "conductivity_w_per_m_k": {"gmsh:1": 1.0}
    });
    let thermal = call("thermal_steady", &thermal_json.to_string(), &runs).expect("thermal call");

    let request = serde_json::json!({
        "thermal_run_id": thermal.run_id,
        "t_ref_k": 293.15,
        "materials": {"gmsh:1": {"e_pa": 69e9, "nu": 0.33, "alpha_per_k": 2.3e-5}},
        "body_force_n_per_m3": [0.0, 0.0, -26487.0],
        "rollers": [
            {"axis": "z", "at_mm": 0.0, "fix": "z"},
            {"axis": "x", "at_mm": 0.0, "fix": "x"},
            {"axis": "y", "at_mm": 0.0, "fix": "y"}
        ],
        "mounts": [{"at_mm": [10.0, 0.0, 0.0], "u_mm": [0.0, null, null]}],
        "nodal_stress": true
    });
    let out = call("structural_static", &request.to_string(), &runs).expect("structural call");

    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };
    let materials = BTreeMap::from([(
        "gmsh:1".to_string(),
        ElasticMaterial {
            e: Stress::new(69e9),
            nu: Ratio::new(0.33),
            alpha: Cte::new(2.3e-5),
        },
    )]);
    let thermal_id: RunId = serde_json::from_value(thermal.run_id.clone().into()).unwrap();
    let direct = run_static_with(
        &thermal_id,
        &StaticInput {
            t_ref: Temperature::new(293.15),
            materials: &materials,
            body_force: [
                BodyForce::new(0.0),
                BodyForce::new(0.0),
                BodyForce::new(-26487.0),
            ],
            rollers: &[
                (plane(Axis::Z, 0.0), Axis::Z),
                (plane(Axis::X, 0.0), Axis::X),
                (plane(Axis::Y, 0.0), Axis::Y),
            ],
            mounts: &[Mount::Point {
                at: Point3 {
                    x: Length::new(10.0),
                    y: Length::new(0.0),
                    z: Length::new(0.0),
                },
                u: [Some(Length::new(0.0)), None, None],
            }],
            nodal_stress: true,
        },
        &runs,
    )
    .expect("direct structural");
    assert_eq!(out.run_id, direct.as_str());
    assert_eq!(out.result["run_id"], direct.as_str());
    assert!(
        runs.join(direct.as_str())
            .join("stress_nodal.json")
            .exists()
    );
    assert!(tools().iter().any(|t| t.name == "structural_static"));

    let missing = serde_json::json!({
        "thermal_run_id": "0".repeat(64), "t_ref_k": 293.15, "materials": {}, "rollers": []
    });
    let err = call("structural_static", &missing.to_string(), &runs).expect_err("no such run");
    assert_eq!(err.kind, "run_not_found");
}

/// Given a `thermal_steady` request with no `fixed` faces and no convection; when `call` runs it; then the
/// singular conduction solve is `solve_failed`, not `internal` (spec E8-01 Error kinds, CR #592).
/// oracle: spec E8-01 Error kinds: solve_failed is a singular or non-finite solve
#[test]
fn singular_thermal_is_solve_failed() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("singular_thermal_is_solve_failed");
    let request = serde_json::json!({
        "mesh": {"step_path": bar(), "size_mm": 5.0, "order": "linear"},
        "fixed": [],
        "conductivity_w_per_m_k": {"gmsh:1": 1.0}
    });
    let err = call("thermal_steady", &request.to_string(), &runs).expect_err("singular");
    assert_eq!(err.kind, "solve_failed", "{}", err.detail);
    assert!(err.detail.contains("conduction solve"), "{}", err.detail);
}

/// Given a `mesh` request that omits `order` and one that says `linear`; when `call` runs each; then both
/// give the same run id (the default order is linear; #606).
/// oracle: metamorphic omitting a field equals its documented default
#[test]
fn omitted_order_is_linear() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("omitted_order_is_linear");
    let with = serde_json::json!({"step_path": bar(), "size_mm": 5.0, "order": "linear"});
    let without = serde_json::json!({"step_path": bar(), "size_mm": 5.0});
    let a = call("mesh", &with.to_string(), &runs).expect("explicit linear");
    let b = call("mesh", &without.to_string(), &runs).expect("omitted order");
    assert_eq!(a.run_id, b.run_id);
}

/// Given a `mesh` request whose `size_mm` overflows to infinity (`1e999`); when `call` runs it; then the
/// parser refuses it as `invalid_request` before any meshing, so no finite check is needed (#606).
/// oracle: spec serde_json refuses numbers out of f64 range while parsing
#[test]
fn overflowing_number_is_invalid_request() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("overflowing_number");
    let request = r#"{"step_path": "x.step", "size_mm": 1e999}"#;
    let err = call("mesh", request, &runs).expect_err("overflow");
    assert_eq!(err.kind, "invalid_request", "{}", err.detail);
}

/// Given a `mesh` request whose `step_path` is a directory; when `call` runs it; then it is
/// `step_not_found`, not an `io` error from the gmsh run (spec E8-01: does not exist or cannot be read; #596).
/// oracle: spec E8-01 step_not_found covers a STEP that does not exist or cannot be read
#[test]
fn step_path_directory_is_step_not_found() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("step_path_directory");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let request = serde_json::json!({"step_path": dir, "size_mm": 5.0});
    let err = call("mesh", &request.to_string(), &runs).expect_err("directory");
    assert_eq!(err.kind, "step_not_found", "{}", err.detail);
}

/// Given a `structural_static` request whose `thermal_run_id` is 64 uppercase hex digits; when `call` runs it;
/// then it is `invalid_request`, so case-insensitive filesystems cannot mint a second run id (#597, ADR-0010).
/// oracle: spec E8-01 run ids are lowercase hex
#[test]
fn uppercase_run_id_is_invalid_request() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("uppercase_run_id");
    let request = serde_json::json!({
        "thermal_run_id": "A".repeat(64), "t_ref_k": 293.15, "materials": {}, "rollers": []
    });
    let err = call("structural_static", &request.to_string(), &runs).expect_err("uppercase");
    assert_eq!(err.kind, "invalid_request", "{}", err.detail);
}

/// Given a `mesh` request whose `step_path` is a regular file with mode 000; when `call` runs it; then it is
/// `step_not_found`, not an `io` error from the gmsh run (spec E8-01: cannot be read; #609).
/// oracle: spec E8-01 step_not_found covers a STEP that does not exist or cannot be read
#[cfg(unix)]
#[test]
fn unreadable_step_is_step_not_found() {
    use std::os::unix::fs::PermissionsExt;

    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("unreadable_step");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let step = dir.join("locked.step");
    std::fs::write(&step, b"ISO-10303-21;").expect("write step");
    std::fs::set_permissions(&step, std::fs::Permissions::from_mode(0o000)).expect("chmod 000");
    // Root opens a mode-000 file, so the branch cannot be reached: skip the assertion then.
    let readable = std::fs::File::open(&step).is_ok();
    let request = serde_json::json!({"step_path": step, "size_mm": 5.0});
    let result = call("mesh", &request.to_string(), &dir.join("runs"));
    // Restore the mode so a later cleanup of the target directory can delete the file.
    std::fs::set_permissions(&step, std::fs::Permissions::from_mode(0o600)).expect("chmod 600");
    if readable {
        return;
    }
    let err = result.expect_err("unreadable");
    assert_eq!(err.kind, "step_not_found", "{}", err.detail);
}
