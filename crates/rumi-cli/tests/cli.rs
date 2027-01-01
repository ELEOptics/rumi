//! Command-line surface of `rumi` that needs no tool run.
//! oracle: spec E8-01 (the CLI's usage line) and review M1 round 1, finding 10

use std::process::Command;

/// Given no arguments; when `rumi` runs; then it exits 2 and stderr is `error: usage: rumi <tool> ...`, with
/// `usage:` appearing once.
#[test]
fn usage_says_usage_once() {
    let out = Command::new(env!("CARGO_BIN_EXE_rumi"))
        .output()
        .expect("run rumi");
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.starts_with("error: usage: rumi <tool>"),
        "stderr was {err:?}"
    );
    assert_eq!(err.matches("usage:").count(), 1, "stderr was {err:?}");
}

/// Given an unknown tool and a request file that does not exist; when `rumi` runs; then it exits 1 with
/// `error: invalid_request: unknown tool`, not an io error (spec E8-01 puts `invalid_request` first).
#[test]
fn unknown_tool_before_reading_file() {
    let out = Command::new(env!("CARGO_BIN_EXE_rumi"))
        .args(["bogus", "missing.json"])
        .output()
        .expect("run rumi");
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.starts_with("error: invalid_request: unknown tool"),
        "stderr was {err:?}"
    );
}

/// Given an argument that is not UTF-8; when `rumi` runs; then it exits 2 with `error: usage: ...`, not a panic.
#[cfg(unix)]
#[test]
fn non_utf8_argument_is_usage_error() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let out = Command::new(env!("CARGO_BIN_EXE_rumi"))
        .arg(OsStr::from_bytes(b"to\xffol"))
        .output()
        .expect("run rumi");
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.starts_with("error: usage: "), "stderr was {err:?}");
    assert!(!err.contains("panicked"), "stderr was {err:?}");
}

/// Given the bar's mesh run; when `rumi mesh` and `rumi inspect` run; then `mesh` prints exactly one line (the
/// run id), and `inspect` prints a 64-hex run id line followed by the report text (spec E8-01).
#[test]
fn inspect_prints_report() {
    let bar = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/bar");
    let runs = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("inspect_report_runs");
    let _ = std::fs::remove_dir_all(&runs);
    let run = |tool: &str, request: &std::path::Path| {
        let out = Command::new(env!("CARGO_BIN_EXE_rumi"))
            .args([
                tool,
                request.to_str().unwrap(),
                "--runs",
                runs.to_str().unwrap(),
            ])
            .output()
            .expect("run rumi");
        assert!(
            out.status.success(),
            "rumi {tool}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let is_id = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());

    let mesh_out = run("mesh", &bar.join("mesh.json"));
    assert_eq!(mesh_out.lines().count(), 1, "mesh stdout was {mesh_out:?}");
    let mesh_id = mesh_out.trim();
    assert!(is_id(mesh_id), "mesh stdout was {mesh_out:?}");

    std::fs::create_dir_all(&runs).unwrap();
    let request = runs.join("inspect.json");
    std::fs::write(&request, format!(r#"{{"mesh_run_id": "{mesh_id}"}}"#)).unwrap();
    let out = run("inspect", &request);
    let (first, rest) = out.split_once('\n').expect("run id line");
    assert!(is_id(first), "first line was {first:?}");
    assert!(rest.contains("worst"), "report was {rest:?}");
    assert!(rest.contains("dihedral histogram"), "report was {rest:?}");
}

/// Given an `inspect` run; when `rumi inspect` prints; then stdout past the run id line equals that run's
/// `report.txt` byte for byte, so `main.rs` passes a result's report through without naming the tool.
#[test]
fn report_is_passed_through() {
    let bar = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/bar");
    let runs =
        std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("report_passthrough_runs");
    let _ = std::fs::remove_dir_all(&runs);
    let run = |tool: &str, request: &std::path::Path| {
        let out = Command::new(env!("CARGO_BIN_EXE_rumi"))
            .args([
                tool,
                request.to_str().unwrap(),
                "--runs",
                runs.to_str().unwrap(),
            ])
            .output()
            .expect("run rumi");
        assert!(
            out.status.success(),
            "rumi {tool}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let mesh_out = run("mesh", &bar.join("mesh.json"));
    let mesh_id = mesh_out.trim();

    std::fs::create_dir_all(&runs).unwrap();
    let request = runs.join("inspect.json");
    std::fs::write(&request, format!(r#"{{"mesh_run_id": "{mesh_id}"}}"#)).unwrap();
    let out = run("inspect", &request);
    let (run_id, rest) = out.split_once('\n').expect("run id line");
    let report = std::fs::read_to_string(runs.join(run_id).join("report.txt")).expect("report.txt");
    assert_eq!(rest, report);
}

/// Given a 0.3 mm sheet meshed at 30 mm, whose elements are under 15 degrees; when `rumi mesh` makes the run and then reuses it;
/// then stdout is the run id alone and stderr has the low-angle warning both times (spec E8-01).
/// oracle: closed-form a tet on a surface triangle of inradius r across a wall of thickness t has a dihedral of at most atan(t / r)
#[test]
fn a_low_angle_is_a_warning_on_stderr() {
    let step = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/thin/sheet.step");
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("low_angle_stderr");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let request = root.join("mesh.json");
    let text = serde_json::json!({"step_path": step, "size_mm": 30.0, "order": "linear", "mesher": "inhouse"});
    std::fs::write(&request, text.to_string()).unwrap();
    for turn in ["made", "reused"] {
        let out = Command::new(env!("CARGO_BIN_EXE_rumi"))
            .args(["mesh", request.to_str().unwrap(), "--runs"])
            .arg(root.join("runs"))
            .output()
            .expect("run rumi");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{turn}: {err}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).lines().count(),
            1,
            "{turn}"
        );
        assert!(
            err.contains("warning: the worst angle of the mesh is "),
            "{turn}: {err:?}"
        );
    }
}

/// Given a part whose rims are far smaller than the element size; when `rumi mesh` makes its mesh and then reuses it; then stdout is the
/// run id alone both times, and stderr says each time that the mesh lies far off the part (ADR-0101).
#[test]
fn mesh_says_on_stderr_that_it_lies_off_the_part() {
    let step = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/step/nist/nist_ftc_11_asme1_rb.stp");
    let runs = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("off_part_runs");
    let _ = std::fs::remove_dir_all(&runs);
    std::fs::create_dir_all(&runs).unwrap();
    let request = runs.join("mesh.json");
    let body = serde_json::json!({"step_path": step, "size_mm": 8.0, "order": "linear"});
    std::fs::write(&request, body.to_string()).unwrap();
    let ids = [(); 2].map(|()| {
        let out = Command::new(env!("CARGO_BIN_EXE_rumi"))
            .args(["mesh", request.to_str().unwrap()])
            .args(["--runs", runs.to_str().unwrap()])
            .output()
            .expect("run rumi");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "stderr was {err:?}");
        let said = err.matches("warning: the mesh lies far off the part");
        assert_eq!(said.count(), 1, "stderr was {err:?}");
        String::from_utf8(out.stdout).unwrap()
    });
    assert_eq!(ids[0].trim_end().len(), 64, "stdout was {:?}", ids[0]);
    assert_eq!(ids[0], ids[1]);
}
