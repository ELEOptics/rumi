//! `mode_residual` of `modal` (spec E8-01, ADR-0107): how accurate the modes are. Left out, the run is as before; given, it is a run input,
//! also at the default's value; out of its range, or not reached, it is named.
//!
//! oracle: property spec E2-04 (the same inputs give the same run id); spec E8-01 for the field, the range and the error kinds

use std::path::{Path, PathBuf};

use rumi_mcp::call;
use serde_json::{Value, json};

fn fresh(name: &str) -> PathBuf {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs);
    runs
}

/// A mesh run of the 10 x 10 x 100 mm bar by the in-house mesher, and a request for twelve modes of it with nothing held, with
/// `mode_residual` unless that is null.
fn twelve_of_the_bar(runs: &Path) -> impl Fn(Value) -> Value {
    let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let mesh = json!({"step_path": step, "size_mm": 10.0, "order": "linear", "mesher": "inhouse"});
    let mesh = call("mesh", &mesh.to_string(), runs).expect("a mesh");
    let region = mesh.result["regions"][0]
        .as_str()
        .expect("a region")
        .to_string();
    move |residual| {
        let mut request = json!({
            "mesh_run_id": mesh.run_id,
            "materials": {region.clone(): {"e_pa": 69e9, "nu": 0.33}},
            "density_kg_per_m3": {region.clone(): 2700.0},
            "rollers": [],
            "modes": 12
        });
        if !residual.is_null() {
            request["mode_residual"] = residual;
        }
        request
    }
}

fn made(request: &Value, runs: &Path) -> String {
    let out = call("modal", &request.to_string(), runs);
    out.unwrap_or_else(|e| panic!("{request}: {e:?}")).run_id
}

/// The kind and the text of a refusal.
fn refused(request: &Value, runs: &Path) -> (&'static str, String) {
    let e = call("modal", &request.to_string(), runs).expect_err("a refusal");
    (e.kind, e.detail)
}

fn read(runs: &Path, run: &str, file: &str) -> Vec<u8> {
    std::fs::read(runs.join(run).join(file)).expect(file)
}

/// Given the free bar; when `mode_residual` is left out; then the run doesn't mention it; given at the default's value, it is a run of its
/// own that holds it, with the same modes and shapes byte for byte; a thousand times larger, the solve takes fewer iterations.
#[test]
fn a_mode_residual_given_is_a_run_input_and_one_left_out_is_not() {
    let runs = fresh("mcp_mode_residual_run");
    let request = twelve_of_the_bar(&runs);
    let default = rumi_core::tolerance::MODAL_RESIDUAL.ratio().value();
    let without = made(&request(Value::Null), &runs);
    let given = made(&request(json!(default)), &runs);
    let loose = made(&request(json!(1000.0 * default)), &runs);
    assert_ne!(given, without);
    assert_ne!(loose, given);
    let inputs = |run: &str| -> Value {
        let manifest: Value = serde_json::from_slice(&read(&runs, run, "manifest.json")).unwrap();
        manifest["inputs"].clone()
    };
    assert!(inputs(&without).get("mode_residual").is_none());
    assert!(inputs(&given).get("mode_residual").is_some());
    for file in ["modes.json", "fields.json"] {
        assert_eq!(read(&runs, &given, file), read(&runs, &without, file));
    }
    let iterations = |run: &str| {
        let modes: Value = serde_json::from_slice(&read(&runs, run, "modes.json")).unwrap();
        modes["iterations"].as_u64().expect("a count")
    };
    assert!(iterations(&loose) < iterations(&without));
}

/// Given the free bar; when `mode_residual` is not a number above 0 and below 1; then it is `invalid_request` by its name. When it is one that
/// rounding keeps out of reach; then the solve is `solve_failed`, which names it with its value, and no modal run is left.
#[test]
fn a_mode_residual_out_of_range_or_out_of_reach_is_named() {
    let runs = fresh("mcp_mode_residual_refused");
    let request = twelve_of_the_bar(&runs);
    let count = || std::fs::read_dir(&runs).expect("runs").count();
    let before = count();
    for value in [json!(0), json!(1), json!(-1e-6), json!(2.5), json!("1e-3")] {
        let (kind, detail) = refused(&request(value.clone()), &runs);
        assert_eq!(kind, "invalid_request", "{detail}");
        let text = format!("mode_residual: {value} must be a number above 0 and below 1");
        assert!(detail.contains(&text), "{detail}");
    }
    let (kind, detail) = refused(&request(json!(1e-20)), &runs);
    assert_eq!(kind, "solve_failed", "{detail}");
    assert!(detail.contains("mode_residual 1e-20"), "{detail}");
    assert_eq!(count(), before, "a refused request leaves no run");
}
