//! O1 (plan 572): `rumi` runs mesh -> thermal -> structural on `bar.step` as a scripted session.
//! oracle: closed-form free expansion u = αΔT·x of the bar (R1)

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Nodal displacement error, in mm: the value and justification of `rumi-structural`'s test tolerance
/// `DISPLACEMENT_MM` (`crates/rumi-structural/tests/tolerances.rs`, not reachable from this crate's tests).
/// A Tet4 solve reproduces the linear free-expansion field exactly, so only the direct solve's roundoff
/// remains: under 1e-10 mm for a 5 mm mesh of the 100 mm bar. 1e-8 mm sits clear of that and more than four
/// decades below the smallest nonzero u.
const DISPLACEMENT_MM: f64 = 1e-8;

/// The bar's request values, as `o2_free_expansion.rs` takes them: T0 293.15 K, both ends at T0 + 100 K,
/// alpha 2.3e-5 per K, x measured from the origin (the bar sits at the origin).
const DT_K: f64 = 100.0;
const ALPHA_PER_K: f64 = 2.3e-5;

fn rumi(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_rumi"))
        .args(args)
        .output()
        .expect("spawn rumi")
}

/// `rumi <tool> -` with `request` on stdin: the structural request carries the thermal run id the CLI printed.
fn rumi_stdin(tool: &str, request: &str, runs: &Path) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rumi"))
        .args([tool, "-", "--runs", runs.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rumi");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.as_bytes())
        .expect("write stdin");
    child.wait_with_output().expect("wait rumi")
}

fn read_json(path: &Path) -> serde_json::Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Given `bar.step`, both ends at T0 + ΔT and three rollers (as `o2_free_expansion.rs`) as request JSON
/// files; when `rumi mesh`, `rumi thermal_steady` and `rumi structural_static` run in turn; then each prints
/// a run id, the thermal manifest's upstream holds the mesh run id, the structural request takes the thermal
/// run id, and the structural `nodal.json` has u = αΔT·x at every node (closed form, R1).
#[test]
fn bar_session() {
    let bar = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/bar");
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bar_session_runs");
    let mut ids: Vec<String> = Vec::new();
    for tool in ["mesh", "thermal_steady", "structural_static"] {
        let request = bar.join(format!("{tool}.json"));
        let out = if tool == "structural_static" {
            // The structural request takes the thermal run id (E8-01 spec: `thermal_run_id`) printed above.
            let mut body = read_json(&request);
            body["thermal_run_id"] = ids[1].clone().into();
            rumi_stdin(tool, &body.to_string(), &runs)
        } else {
            rumi(&[
                tool,
                request.to_str().unwrap(),
                "--runs",
                runs.to_str().unwrap(),
            ])
        };
        assert!(
            out.status.success(),
            "rumi {tool}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let id = String::from_utf8(out.stdout).unwrap();
        assert!(
            id.ends_with('\n'),
            "rumi {tool} prints the id and a newline"
        );
        let id = id.trim().to_string();
        assert!(
            id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()),
            "rumi {tool} prints a 64-hex run id, got {id:?}"
        );
        ids.push(id);
    }
    let (mesh, thermal, structural) = (&ids[0], &ids[1], &ids[2]);

    // Provenance: the thermal run's upstream is the mesh run.
    let manifest = read_json(&runs.join(thermal).join("manifest.json"));
    let upstream: Vec<&str> = manifest["upstream"]
        .as_array()
        .expect("upstream")
        .iter()
        .map(|u| u.as_str().expect("upstream id"))
        .collect();
    assert_eq!(
        upstream,
        [mesh.as_str()],
        "thermal upstream is the mesh run"
    );

    // Every node: u = α·ΔT·x (closed form, R1).
    let nodal = read_json(&runs.join(structural).join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    for n in nodes {
        for i in 0..3 {
            let x = n["xyz_mm"][i].as_f64().expect("xyz_mm");
            let u = n["u_mm"][i].as_f64().expect("u_mm");
            let want = ALPHA_PER_K * DT_K * x;
            assert!(
                (u - want).abs() <= DISPLACEMENT_MM,
                "node {} component {i}: u = {u} mm, want {want} mm",
                n["id"]
            );
        }
    }
}

/// Given the in-house request set (`tests/bar-inhouse/`: the Gmsh set with `"mesher": "inhouse"` and the STEP
/// product name as region key) and each `rumi` spawned with `PATH` set to an empty scratch directory, so no Gmsh
/// is reachable (rumi reaches it only through `python3`); when `rumi mesh`, `inspect`, `thermal_steady` and
/// `structural_static` run in turn; then each prints a run id, the inspect report's first line ends `no violation`, the
/// thermal upstream is the mesh run, and `nodal.json` has u = αΔT·x at every node (closed form, R1).
#[test]
#[ignore = "#2725: structural_static refuses an in-house thermal run until #2727"]
fn bar_session_inhouse() {
    let bar = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/bar-inhouse");
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let runs = tmp.join("bar_session_inhouse_runs");
    let empty_path = tmp.join("bar_session_inhouse_empty_path");
    let _ = std::fs::remove_dir_all(&empty_path);
    std::fs::create_dir_all(&empty_path).expect("empty PATH dir");
    let run_with = |tool: &str, body: Option<&str>, file: Option<&Path>| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_rumi"));
        cmd.env("PATH", &empty_path);
        let runs_s = runs.to_str().unwrap();
        match (body, file) {
            (Some(b), _) => {
                let mut child = cmd
                    .args([tool, "-", "--runs", runs_s])
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .expect("spawn rumi");
                child
                    .stdin
                    .take()
                    .unwrap()
                    .write_all(b.as_bytes())
                    .expect("write stdin");
                child.wait_with_output().expect("wait rumi")
            }
            (None, f) => cmd
                .args([tool, f.unwrap().to_str().unwrap(), "--runs", runs_s])
                .output()
                .expect("spawn rumi"),
        }
    };
    let first_id = |tool: &str, out: &std::process::Output| -> String {
        assert!(
            out.status.success(),
            "rumi {tool}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8(out.stdout.clone()).unwrap();
        let id = text.lines().next().unwrap_or("").to_string();
        assert!(
            id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()),
            "rumi {tool} prints a 64-hex run id first, got {id:?}"
        );
        id
    };

    let mesh_out = run_with("mesh", None, Some(&bar.join("mesh.json")));
    let mesh = first_id("mesh", &mesh_out);

    let inspect_out = run_with(
        "inspect",
        Some(&serde_json::json!({ "mesh_run_id": mesh }).to_string()),
        None,
    );
    first_id("inspect", &inspect_out);
    let report = String::from_utf8(inspect_out.stdout).unwrap();
    let report = report.lines().nth(1).unwrap_or("");
    assert!(
        report.ends_with("no violation"),
        "inspect report's first line ends no violation, got {report:?}"
    );

    let thermal_out = run_with(
        "thermal_steady",
        None,
        Some(&bar.join("thermal_steady.json")),
    );
    let thermal = first_id("thermal_steady", &thermal_out);

    let mut body = read_json(&bar.join("structural_static.json"));
    body["thermal_run_id"] = thermal.clone().into();
    let structural_out = run_with("structural_static", Some(&body.to_string()), None);
    let structural = first_id("structural_static", &structural_out);

    let manifest = read_json(&runs.join(&thermal).join("manifest.json"));
    let upstream: Vec<&str> = manifest["upstream"]
        .as_array()
        .expect("upstream")
        .iter()
        .map(|u| u.as_str().expect("upstream id"))
        .collect();
    assert_eq!(
        upstream,
        [mesh.as_str()],
        "thermal upstream is the mesh run"
    );

    let nodal = read_json(&runs.join(&structural).join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    for n in nodes {
        for i in 0..3 {
            let x = n["xyz_mm"][i].as_f64().expect("xyz_mm");
            let u = n["u_mm"][i].as_f64().expect("u_mm");
            let want = ALPHA_PER_K * DT_K * x;
            assert!(
                (u - want).abs() <= DISPLACEMENT_MM,
                "node {} component {i}: u = {u} mm, want {want} mm",
                n["id"]
            );
        }
    }
}
