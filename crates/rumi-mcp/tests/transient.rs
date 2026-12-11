//! O1 of plan #3128 (spec E5-06, spec E8-01's `thermal_transient`): the bar cooled through films on every face,
//! end to end through `rumi_mcp::call`, written first and skipped until the tool exists.
//! oracle: closed-form lumped-capacitance cooling, spec E5-06 Test plan check (2); spec E2-04 (reuse)

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rumi_mcp::call;
use serde_json::Value;

/// The committed request: the bar (10 x 10 x 100 mm, `fixtures/step/bar.step`) at 400 K, a film of h = 10 W/(m^2 K)
/// to 300 K on each of its six faces, k = 1e6 W/(m K) (Bi = h L / k = 1e-6 on L = 0.1 m), rho = 1000 kg/m^3,
/// cp = 420 J/(kg K), dt = 1 s, outputs at 25, 50 and 100 s. `step_path` is relative to the crate directory,
/// where `cargo test` runs.
fn request() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/demo/bar_cooling.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A fresh runs root, cleared at the start of the test.
fn root(name: &str) -> PathBuf {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs);
    runs
}

fn read(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Every file under `dir` (recursively) with its bytes and mtime.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    let mut files = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(&d).expect("read run dir") {
            let p = entry.expect("entry").path();
            if p.is_dir() {
                todo.push(p);
            } else {
                let mtime = std::fs::metadata(&p).unwrap().modified().unwrap();
                files.insert(p.clone(), (std::fs::read(&p).unwrap(), mtime));
            }
        }
    }
    files
}

/// Given the committed bar-cooling request; when `thermal_transient` runs it; then each `t/<key>/nodal.json` has
/// every node within `0.6 lambda^2 t dt exp(-lambda t) |T0 - T_inf|` of `T_inf + (T0 - T_inf) exp(-lambda t)`
/// (spec E5-06 check (2): lambda dt = 0.01, 100 steps), `times.json` lists the keys, and the run has no top-level
/// `nodal.json`.
#[test]
#[ignore = "#3131: thermal_transient does not exist yet (the tool item, then the unskip item)"]
fn thermal_transient_cools_the_bar_as_the_closed_form() {
    let runs = root("thermal_transient_cools_the_bar");
    let req = request();
    let out = call("thermal_transient", &req.to_string(), &runs).expect("thermal_transient");
    let dir = runs.join(&out.run_id);

    // lambda = h A / (rho cp V), the bar's A = 4200 mm^2 and V = 10000 mm^3 (`fixtures/step/bar.props.json`).
    let h = 10.0;
    let a_over_v_per_m = 4200.0 / 10000.0 * 1000.0;
    let lambda = h * a_over_v_per_m / (1000.0 * 420.0);
    let dt = 1.0_f64;
    assert_eq!((lambda * dt * 100.0).round(), 1.0, "lambda dt is 0.01");
    let (t0, t_inf) = (400.0_f64, 300.0_f64);

    let times = read(&dir.join("times.json"));
    assert_eq!(times["keys"], serde_json::json!(["25", "50", "100"]));
    assert_eq!(times["times_s"], serde_json::json!([25.0, 50.0, 100.0]));
    assert!(
        !dir.join("nodal.json").exists(),
        "a transient run has no top-level nodal.json"
    );

    for t in [25.0_f64, 50.0, 100.0] {
        let nodal = read(&dir.join("t").join(format!("{t}")).join("nodal.json"));
        let nodes = nodal.as_array().expect("nodal.json is an array");
        assert!(!nodes.is_empty(), "no nodes at t = {t}");
        let exact = t_inf + (t0 - t_inf) * (-lambda * t).exp();
        let bound = 0.6 * lambda * lambda * t * dt * (-lambda * t).exp() * (t0 - t_inf).abs();
        for n in nodes {
            let temp = n["T_K"].as_f64().expect("T_K");
            assert!(
                (temp - exact).abs() <= bound,
                "t = {t}, node {}: T {temp}, exact {exact}, bound {bound}",
                n["id"]
            );
        }
    }
}

/// Given a `thermal_transient` run; when the same request runs again; then it is the same run id and every file
/// of the run directory has the same bytes and mtime (spec E2-04's hit rule).
#[test]
#[ignore = "#3131: thermal_transient does not exist yet (the tool item, then the unskip item)"]
fn a_repeated_thermal_transient_is_a_hit() {
    let runs = root("a_repeated_thermal_transient_is_a_hit");
    let req = request().to_string();
    let first = call("thermal_transient", &req, &runs).expect("first call");
    let dir = runs.join(&first.run_id);
    let before = snapshot(&dir);
    assert!(before.keys().any(|p| p.ends_with("t/25/nodal.json")));

    let second = call("thermal_transient", &req, &runs).expect("second call");
    assert_eq!(second.run_id, first.run_id);
    assert_eq!(snapshot(&dir), before);
}

/// Given an output time of 1.5 dt; when `thermal_transient` runs; then it is `invalid_request` and the detail names
/// the time and the nearest multiples of dt (spec E5-06 item 3).
#[test]
#[ignore = "#3131: thermal_transient does not exist yet (the tool item, then the unskip item)"]
fn an_output_time_off_the_step_grid_is_refused() {
    let runs = root("an_output_time_off_the_step_grid");
    let mut req = request();
    req["output_times_s"] = serde_json::json!([1.5]);
    let err = call("thermal_transient", &req.to_string(), &runs).expect_err("off the grid");
    assert_eq!(err.kind, "invalid_request", "{}", err.detail);
    for needle in ["1.5", "1", "2"] {
        assert!(
            err.detail.contains(needle),
            "{needle} not in {}",
            err.detail
        );
    }
}
