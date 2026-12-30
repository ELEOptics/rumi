//! ADR-0101 through the tools (spec E8-01): a mesh from Gmsh that lies far off the round faces of its part has a `warnings`
//! text, on the run that made it and on each reuse, and `inspect` repeats it.
//!
//! oracle: property at 8 mm one element spans the half-round rims of `nist_ftc_11`, of 1.5 mm radius (`TOROIDAL_SURFACE` #168
//! of the file), and `bar.step` has flat faces only

use std::path::{Path, PathBuf};

use rumi_mcp::call;
use serde_json::{Value, json};

/// Given `nist_ftc_11` at 8 mm in `linear`; when it is meshed, twice, and inspected; then both `mesh` results have one text,
/// the same, that says how far off, at which radius, on which face and which size to ask for, and the `inspect` report, which finds
/// no violation, holds it. `warn_angle_deg` 0 leaves out the warning of flat elements, which such a mesh has too. `bar.step` has no `warnings` key and nothing in its report.
#[test]
fn a_mesh_far_off_its_part_warns_in_its_result_and_in_inspect() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mcp-off-part");
    let _ = std::fs::remove_dir_all(&runs);
    let ok = |tool: &str, request: Value| {
        call(tool, &request.to_string(), &runs)
            .unwrap_or_else(|e| panic!("{tool}: {e:?}"))
            .result
    };
    let mesh = |name: &str| {
        let step = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step")
            .join(name);
        ok(
            "mesh",
            json!({"step_path": step, "size_mm": 8.0, "order": "linear", "mesher": "gmsh", "warn_angle_deg": 0.0}),
        )
    };
    let report = |made: &Value| {
        let report = ok("inspect", json!({"mesh_run_id": made["run_id"]}));
        report["report"].as_str().expect("a report").to_string()
    };

    let made = mesh("nist/nist_ftc_11_asme1_rb.stp");
    let texts = made["warnings"].as_array().expect("a list");
    let [text] = &texts[..] else {
        panic!("one text: {made}");
    };
    let text = text.as_str().expect("a text");
    for part in [
        "the mesh lies far off the part on 2 of its 6 faces",
        "mm off at a radius of 1.5 mm",
        "elements_per_turn 12",
        "an element size of 0.75 mm or less",
    ] {
        assert!(text.contains(part), "{text:?} lacks {part:?}");
    }
    let face = text.split('"').nth(1).expect("a quoted face");
    let faces = made["faces"].as_array().expect("a list");
    assert!(faces.contains(&json!(face)), "{face} in {made}");

    let again = mesh("nist/nist_ftc_11_asme1_rb.stp");
    assert_eq!(again["hit"], true);
    assert_eq!(again["warnings"], made["warnings"]);
    let inspected = report(&made);
    assert!(
        inspected.contains(&format!("\nwarning: {text}\n")),
        "{inspected}"
    );

    let bar = mesh("bar.step");
    assert!(bar.get("warnings").is_none(), "{bar}");
    assert!(!report(&bar).contains("warning: "));
}
