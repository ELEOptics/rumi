//! R16 (roadmap row `modal`, ADR-0066): `rumi modal` runs the `modal` tool of `rumi-mcp`'s table.
//! oracle: spec E8-01 (the CLI prints the run id and nothing else, the same request names the same run,
//! a tool error is `error: <kind>: <detail>` and exit 1), as amended by row `modal`

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn rumi(tool: &str, request: &Path, runs: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rumi"))
        .args([
            tool,
            request.to_str().unwrap(),
            "--runs",
            runs.to_str().unwrap(),
        ])
        .output()
        .expect("run rumi")
}

/// Given the bar's mesh run; when `rumi modal` runs twice on one request, then on one with no mode; then it
/// prints the same run id line both times, the run holds `modes.json` with the modes asked, and the bad
/// request is `error: invalid_request: ...` with exit 1.
#[test]
fn rumi_modal_prints_the_run_id() {
    let bar = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/bar");
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli_modal_runs");
    let _ = std::fs::remove_dir_all(&runs);
    let mesh = rumi("mesh", &bar.join("mesh.json"), &runs);
    assert!(
        mesh.status.success(),
        "{}",
        String::from_utf8_lossy(&mesh.stderr)
    );
    let mesh_id = String::from_utf8(mesh.stdout).unwrap().trim().to_string();

    let request = |modes: usize| {
        serde_json::json!({
            "mesh_run_id": mesh_id,
            "materials": {"gmsh:1": {"e_pa": 69e9, "nu": 0.33}},
            "density_kg_per_m3": {"gmsh:1": 2700.0},
            "rollers": [
                {"axis": "z", "at_mm": 0.0, "fix": "x"},
                {"axis": "z", "at_mm": 0.0, "fix": "y"},
                {"axis": "z", "at_mm": 0.0, "fix": "z"}
            ],
            "modes": modes
        })
        .to_string()
    };
    std::fs::create_dir_all(&runs).unwrap();
    let good = runs.join("modal.json");
    std::fs::write(&good, request(3)).unwrap();
    let mut ids = Vec::new();
    for _ in 0..2 {
        let out = rumi("modal", &good, &runs);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8(out.stdout).unwrap();
        assert_eq!(text.lines().count(), 1, "stdout was {text:?}");
        ids.push(text.trim().to_string());
    }
    assert_eq!(ids[0], ids[1]);
    let modes: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(runs.join(&ids[0]).join("modes.json")).expect("modes.json"),
    )
    .expect("modes.json parses");
    assert_eq!(modes["modes"].as_array().map(Vec::len), Some(3), "{modes}");

    let bad = runs.join("modal-none.json");
    std::fs::write(&bad, request(0)).unwrap();
    let out = rumi("modal", &bad, &runs);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.starts_with("error: invalid_request: "),
        "stderr was {err:?}"
    );
}
