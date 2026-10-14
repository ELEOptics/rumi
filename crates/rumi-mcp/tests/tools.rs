//! E8-01 (#574) tool table: a request JSON gives the run id of the direct core call.
//! oracle: property same inputs give the same run id (ADR-0010 content hash)

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{Conductivity, HeatGeneration, Length, Temperature};
use rumi_mcp::{call, tools};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec, mesh_step_spec};
use rumi_thermal::{Axis, FacePlane, run_steady_meshed};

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
