//! The `mesh` tool's `warnings` (spec E8-01, ADR-0093): a run whose file has a gap over the chord says so in the result.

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
