//! O1 of plan #2794 (spec E2-04, the hit rule): a repeated `mesh` of the same build reuses its run and never
//! rewrites it; a run of another build, or one that lists no outputs, is rebuilt.
//! oracle: property the run directory's bytes and mtimes are equal before and after a hit

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rumi_mcp::call;

fn mesh_request() -> String {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    serde_json::json!({"step_path": step, "size_mm": 5.0, "order": "linear"}).to_string()
}

/// A fresh runs root, cleared at the start of the test.
fn root(name: &str) -> PathBuf {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs);
    runs
}

/// Every file of `dir` with its bytes and mtime.
fn snapshot(dir: &Path) -> BTreeMap<String, (Vec<u8>, SystemTime)> {
    std::fs::read_dir(dir)
        .expect("read run dir")
        .map(|e| {
            let p = e.expect("entry").path();
            let mtime = std::fs::metadata(&p).unwrap().modified().unwrap();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, (std::fs::read(&p).unwrap(), mtime))
        })
        .collect()
}

fn manifest(dir: &Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).expect("manifest"))
        .expect("manifest json")
}

fn set_manifest(dir: &Path, m: &serde_json::Value) {
    std::fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec_pretty(m).unwrap(),
    )
    .unwrap();
}

/// Given an empty runs root and `bar.step`; when `mesh` runs twice with one request; then the second result
/// says `hit: true` with the same `run_id`, and every file of the run directory has the same bytes and mtime
/// before and after.
#[test]
#[ignore = "#2798: unskipped by #2806 once Run::start and the mesh hit exist"]
fn a_repeated_mesh_is_a_hit() {
    let runs = root("a_repeated_mesh_is_a_hit");
    let first = call("mesh", &mesh_request(), &runs).expect("first mesh");
    assert_eq!(first.result["hit"], false);
    let dir = runs.join(&first.run_id);
    let before = snapshot(&dir);

    let second = call("mesh", &mesh_request(), &runs).expect("second mesh");
    assert_eq!(second.run_id, first.run_id);
    assert_eq!(second.result["hit"], true);
    assert_eq!(snapshot(&dir), before);
}

/// Given the run of `mesh` with its manifest's `build` changed (another build); when `mesh` runs again; then
/// `hit: false` and the manifest lists every output with its SHA-256.
#[test]
#[ignore = "#2798: unskipped by #2806 once Run::start and the mesh hit exist"]
fn another_builds_run_is_rebuilt() {
    let runs = root("another_builds_run_is_rebuilt");
    let first = call("mesh", &mesh_request(), &runs).expect("first mesh");
    let dir = runs.join(&first.run_id);
    let mut m = manifest(&dir);
    m["build"] = serde_json::json!("0000000000000000000000000000000000000000");
    set_manifest(&dir, &m);

    let second = call("mesh", &mesh_request(), &runs).expect("second mesh");
    assert_eq!(second.run_id, first.run_id);
    assert_eq!(second.result["hit"], false);
    assert_all_outputs_listed(&dir);
}

/// Given the run of `mesh` with its manifest's `outputs` removed (a run from before this plan); when `mesh`
/// runs again; then `hit: false` and the manifest lists every output with its SHA-256.
#[test]
#[ignore = "#2798: unskipped by #2806 once Run::start and the mesh hit exist"]
fn a_run_listing_no_outputs_is_rebuilt() {
    let runs = root("a_run_listing_no_outputs_is_rebuilt");
    let first = call("mesh", &mesh_request(), &runs).expect("first mesh");
    let dir = runs.join(&first.run_id);
    let mut m = manifest(&dir);
    m.as_object_mut().unwrap().remove("outputs");
    set_manifest(&dir, &m);

    let second = call("mesh", &mesh_request(), &runs).expect("second mesh");
    assert_eq!(second.run_id, first.run_id);
    assert_eq!(second.result["hit"], false);
    assert_all_outputs_listed(&dir);
}

/// Every file of `dir` but `manifest.json` is listed in the manifest's `outputs` with its SHA-256 (64 hex).
fn assert_all_outputs_listed(dir: &Path) {
    let outputs = manifest(dir)["outputs"]
        .as_object()
        .cloned()
        .expect("outputs listed");
    let files: Vec<String> = snapshot(dir)
        .into_keys()
        .filter(|n| n != "manifest.json")
        .collect();
    assert!(!files.is_empty());
    for f in &files {
        let h = outputs
            .get(f)
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| panic!("{f} not listed"));
        assert!(
            h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()),
            "{f}: {h}"
        );
    }
    assert_eq!(outputs.len(), files.len());
}
