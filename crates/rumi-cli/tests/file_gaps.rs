//! The `mesh` tool's `warnings` (spec E8-01, ADR-0093): a run whose file has a gap over the chord says so in the result, and so
//! does a thermal run on it (ADR-0100).

use std::path::{Path, PathBuf};

use rumi_mcp::call;

/// Given `beyond_far.step`, an edge of which the file puts 0.015 mm off its two faces, over the 0.01 mm chord, and `bar.step`,
/// which has no such edge; when `mesh` meshes each in-house, the first twice; then the first's result has one warning per face,
/// naming the edge, the reused run's has the same, and `bar.step`'s has no `warnings` key.
/// oracle: closed-form the gap (`fixtures/step/beyond.py`); property the user's "Warn clearly everywhere" (CR #3432, 2026-12-23)
#[test]
fn mesh_warns_of_a_file_gap_in_its_result() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mesh_warns_of_a_file_gap");
    let _ = std::fs::remove_dir_all(&runs);
    let mesh = |stem: &str| {
        let step = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step")
            .join(format!("{stem}.step"));
        let request = serde_json::json!({"step_path": step, "size_mm": 2.0, "order": "linear", "mesher": "inhouse"});
        call("mesh", &request.to_string(), &runs)
            .unwrap_or_else(|e| panic!("{stem}: {e:?}"))
            .result
    };
    let first = mesh("beyond_far");
    let warnings = first["warnings"].as_array().expect("a list");
    assert_eq!(warnings.len(), 2, "{first}");
    for (warning, face) in warnings.iter().zip([0, 2]) {
        let start = format!("face {face}: edge 0 lies up to 0.015 mm off the face in the file");
        assert!(warning.as_str().unwrap().starts_with(&start), "{warning}");
    }
    let again = mesh("beyond_far");
    assert_eq!(again["hit"], true);
    assert_eq!(again["warnings"], first["warnings"]);
    assert!(mesh("bar").get("warnings").is_none());
}

/// Given the same two files; when `thermal_steady` solves on each in-house mesh; then its result has the warnings of the `mesh`
/// result, and no `warnings` key where that has none.
/// oracle: property spec E8-01 (a thermal tool gives what its mesh run warns of as `warnings`)
#[test]
fn a_thermal_result_warns_as_its_mesh_does() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("a_thermal_result_warns");
    let _ = std::fs::remove_dir_all(&runs);
    for (stem, warned) in [("beyond_far", true), ("bar", false)] {
        let step = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step")
            .join(format!("{stem}.step"));
        let result = |tool: &str, request: &serde_json::Value| {
            call(tool, &request.to_string(), &runs)
                .unwrap_or_else(|e| panic!("{stem}: {tool}: {e:?}"))
                .result
        };
        let mesh = serde_json::json!({"step_path": step, "size_mm": 2.0, "order": "linear", "mesher": "inhouse"});
        let made = result("mesh", &mesh);
        let region = made["regions"][0].as_str().expect("one region");
        let thermal = result(
            "thermal_steady",
            &serde_json::json!({
                "mesh": mesh,
                "fixed": [],
                "convection": [{"face": made["faces"][0], "h_w_per_m2_k": 10.0, "ambient_k": 300.0}],
                "conductivity_w_per_m_k": {region: 1.0},
            }),
        );
        assert_eq!(made.get("warnings").is_some(), warned, "{stem}");
        assert_eq!(thermal.get("warnings"), made.get("warnings"), "{stem}");
    }
}
