//! The command-line example of `docs/getting-started.md`: `docs/examples/heated-mirror/thermal.json`, then
//! `structural.json` with the thermal run's id in place of `THERMAL_RUN_ID`, as the page says.
//!
//! oracle: closed-form a free disc whose temperature varies linearly through its thickness bows into a sphere:
//! measured from the rim, u_z(r) = α ΔT (a² − r²) / (2 h) (Boley and Weiner 1960, *Theory of Thermal Stresses*),
//! within `MIRROR_BOW_REL`, the bound `rumi-structural`'s `mirror_under_load.rs` derives for the same case.

#[path = "../../rumi-structural/tests/tolerances.rs"]
mod tolerances;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

/// The text of a request file of the example.
fn request(name: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/examples/heated-mirror");
    std::fs::read_to_string(dir.join(name)).expect("the example's request file")
}

/// `rumi <tool> - --runs <runs>` with `request` on standard input: the run id it prints.
fn rumi(tool: &str, request: &str, runs: &Path) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rumi"))
        .args([tool, "-", "--runs"])
        .arg(runs)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start rumi");
    let mut stdin = child.stdin.take().expect("standard input");
    stdin
        .write_all(request.as_bytes())
        .expect("send the request");
    drop(stdin);
    let out = child.wait_with_output().expect("run rumi");
    assert!(
        out.status.success(),
        "rumi {tool}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .expect("utf-8")
        .trim()
        .to_string()
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("{v} is not a number"))
}

/// Given the page's two request files; when `rumi` runs them one after the other; then every node of the
/// mirror's front face moves along the axis as the closed form says.
#[test]
fn the_documented_mirror_bows_as_the_closed_form_says() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("getting_started");
    let _ = std::fs::remove_dir_all(&runs);
    let (thermal, structural) = (request("thermal.json"), request("structural.json"));

    let thermal_run = rumi("thermal_steady", &thermal, &runs);
    let run = rumi(
        "structural_static",
        &structural.replace("THERMAL_RUN_ID", &thermal_run),
        &runs,
    );

    let thermal: Value = serde_json::from_str(&thermal).expect("thermal.json is JSON");
    let structural: Value = serde_json::from_str(&structural).expect("structural.json is JSON");
    let disc = &thermal["mesh"]["parts"][0];
    let (a, h) = (number(&disc["radius_mm"]), number(&disc["thickness_mm"]));
    let rise = number(&thermal["fixed"][1]["t_k"]) - number(&thermal["fixed"][0]["t_k"]);
    let alpha = number(&structural["materials"]["mirror"]["alpha_per_k"]);
    let exact = |r2: f64| alpha * rise * (a * a - r2) / (2.0 * h);

    let export = std::fs::read_to_string(runs.join(&run).join("export.json")).expect("export.json");
    let export: Value = serde_json::from_str(&export).expect("export.json is JSON");
    let front = &export["faces"]["mirror:front"];
    let xyz = front["xyz_mm"].as_array().expect("the face's nodes");
    let u = front["u_mm"].as_array().expect("their displacements");
    assert!(!xyz.is_empty(), "the front face has nodes");
    assert_eq!(xyz.len(), u.len(), "one displacement for each node");
    let worst = xyz
        .iter()
        .zip(u)
        .map(|(p, u)| {
            let (x, y) = (number(&p[0]), number(&p[1]));
            (number(&u[2]) - exact(x * x + y * y)).abs()
        })
        .fold(0.0, f64::max);
    println!("worst error {worst:e} mm of a bow of {:e} mm", exact(0.0));
    assert!(
        worst <= tolerances::MIRROR_BOW_REL * exact(0.0).abs(),
        "worst error {worst:e} mm, bow {:e} mm",
        exact(0.0)
    );
}
