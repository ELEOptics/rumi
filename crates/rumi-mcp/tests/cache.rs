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

const INHOUSE_REGION: &str = "Open CASCADE STEP translator 7.8 1";

/// A `thermal_steady` request (both ends fixed) on the `mesh` object, with `region` conducting 1 W/m/K.
fn thermal_request(mesh: &serde_json::Value, region: &str) -> String {
    serde_json::json!({
        "mesh": mesh,
        "fixed": [
            {"axis": "z", "at_mm": 0.0, "t_k": 393.15},
            {"axis": "z", "at_mm": 100.0, "t_k": 393.15}
        ],
        "conductivity_w_per_m_k": {region: 1.0}
    })
    .to_string()
}

/// Given `mesh` then `thermal_steady` on the same `mesh` object; when the mesh run is compared before and after;
/// then its files are unchanged and the thermal manifest records the mesh run's output hashes.
fn assert_thermal_reuses_the_mesh(name: &str, mesh: serde_json::Value, region: &str) {
    let runs = root(name);
    let meshed = call("mesh", &mesh.to_string(), &runs).expect("mesh");
    let mesh_dir = runs.join(&meshed.run_id);
    let before = snapshot(&mesh_dir);

    let thermal = call("thermal_steady", &thermal_request(&mesh, region), &runs).expect("thermal");
    assert_eq!(
        snapshot(&mesh_dir),
        before,
        "thermal_steady rewrote the mesh run"
    );
    let recorded =
        manifest(&runs.join(&thermal.run_id))["upstream_outputs"][&meshed.run_id].clone();
    assert_eq!(recorded, manifest(&mesh_dir)["outputs"]);
}

/// O2, Gmsh: guide steps 1 and 3 on `bar.step`.
#[test]
#[ignore = "#2814: O2 is unskipped when #2808 to #2812 have built the reuse"]
fn thermal_steady_reuses_the_mesh_run() {
    let mesh: serde_json::Value = serde_json::from_str(&mesh_request()).unwrap();
    assert_thermal_reuses_the_mesh("thermal_steady_reuses_the_mesh_run", mesh, "gmsh:1");
}

/// O2, `mesher: inhouse`: guide steps 1 and 3 on `bar.step`.
#[test]
#[ignore = "#2814: O2 is unskipped when #2808 to #2812 have built the reuse"]
fn an_inhouse_pipeline_meshes_once() {
    let mut mesh: serde_json::Value = serde_json::from_str(&mesh_request()).unwrap();
    mesh["mesher"] = "inhouse".into();
    assert_thermal_reuses_the_mesh("an_inhouse_pipeline_meshes_once", mesh, INHOUSE_REGION);
}

/// Given a thermal run whose mesh run's `file` was rewritten to `garbage` since; when `structural_static` runs on
/// it; then the error kind is `stale_run`, naming the mesh run and the file.
fn assert_stale_mesh_is_refused(
    name: &str,
    mesh: serde_json::Value,
    region: &str,
    file: &str,
    garbage: &[u8],
) {
    let runs = root(name);
    let meshed = call("mesh", &mesh.to_string(), &runs).expect("mesh");
    let thermal = call("thermal_steady", &thermal_request(&mesh, region), &runs).expect("thermal");
    std::fs::write(runs.join(&meshed.run_id).join(file), garbage).unwrap();

    let request = serde_json::json!({
        "thermal_run_id": thermal.run_id,
        "t_ref_k": 293.15,
        "materials": {region: {"e_pa": 69e9, "nu": 0.33, "alpha_per_k": 2.3e-5}},
        "rollers": [
            {"axis": "x", "at_mm": 0.0, "fix": "x"},
            {"axis": "y", "at_mm": 0.0, "fix": "y"},
            {"axis": "z", "at_mm": 0.0, "fix": "z"}
        ]
    });
    let err = call("structural_static", &request.to_string(), &runs).expect_err("stale");
    assert_eq!(err.kind, "stale_run");
    let text = err.detail;
    assert!(
        text.contains(&meshed.run_id) && text.contains(file),
        "{text}"
    );
}

/// O2, Gmsh: `mesh.msh` rewritten to other bytes (a valid header and no nodes).
#[test]
#[ignore = "#2814: O2 is unskipped when #2808 to #2812 have built the reuse"]
fn a_stale_mesh_under_a_thermal_run_is_refused() {
    let mesh: serde_json::Value = serde_json::from_str(&mesh_request()).unwrap();
    assert_stale_mesh_is_refused(
        "a_stale_mesh_under_a_thermal_run_is_refused",
        mesh,
        "gmsh:1",
        "mesh.msh",
        b"$MeshFormat\n4.1 0 8\n$EndMeshFormat\n",
    );
}

/// O2, `mesher: inhouse`: the mesh run's `mesh.vtk` (the in-house mesh file; there is no `mesh.msh`) rewritten to
/// bytes that no longer parse; the check runs before the mesh is opened, so the kind is still `stale_run`.
#[test]
#[ignore = "#2814: O2 is unskipped when #2808 to #2812 have built the reuse"]
fn a_stale_inhouse_mesh_under_a_thermal_run_is_refused() {
    let mut mesh: serde_json::Value = serde_json::from_str(&mesh_request()).unwrap();
    mesh["mesher"] = "inhouse".into();
    assert_stale_mesh_is_refused(
        "a_stale_inhouse_mesh_under_a_thermal_run_is_refused",
        mesh,
        INHOUSE_REGION,
        "mesh.vtk",
        b"not a mesh",
    );
}
