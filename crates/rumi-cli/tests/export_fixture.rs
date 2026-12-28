//! R13 (roadmap row `export-fields`): the recorded exports that carry ADR-0062's optional keys
//! (`fixtures/bar/`, `fixtures/mirror/export/pads.stress.json`), which phos-core's reader and Phos's chain
//! test read at a pinned revision. Two things are held: the committed files give the closed forms, and the
//! committed requests, run through `rumi`, give the committed files again.
//!
//! oracle: closed-form the uniaxially constrained heated bar (Timoshenko and Goodier, *Theory of
//! Elasticity*, thermal stress): σ_zz = −EαΔT, every other component zero, each end support carrying EαΔT
//! times the section; and statics: the three pads' reactions sum to the mirror's weight ρ g π a² h.
//! fixture `fixtures/bar/export/`, `fixtures/mirror/export/pads.stress.json`, recorded from the requests
//! beside them (how: `fixtures/bar/README.md`, `fixtures/mirror/README.md`).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

mod replay;
/// `rumi-structural`'s test tolerances, one definition for both crates' tests.
#[path = "../../rumi-structural/tests/tolerances.rs"]
mod tolerances;
use replay::{RECORDED_MESHES, same_displacement_where_meshes_meet};
use tolerances::{
    DISPLACEMENT_MM, MIRROR_REPLAY_REL, MIRROR_WEIGHT_REL, STRESS_REL, TEMPERATURE_K,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn fixture(path: &str) -> Value {
    read_json(&root().join("fixtures").join(path))
}

/// The numbers under `v` (a number, or arrays of them to any depth), in order.
fn numbers(v: &Value) -> Vec<f64> {
    match v {
        Value::Array(items) => items.iter().flat_map(numbers).collect(),
        other => vec![
            other
                .as_f64()
                .unwrap_or_else(|| panic!("a number: {other}")),
        ],
    }
}

fn rows<const N: usize>(v: &Value) -> Vec<[f64; N]> {
    v.as_array()
        .unwrap_or_else(|| panic!("an array: {v}"))
        .iter()
        .map(|row| numbers(row).try_into().expect("a row of N numbers"))
        .collect()
}

/// The bar's structural and thermal exports against the closed form.
fn bar_holds_the_closed_forms(bar: &Value, thermal: &Value) {
    // The bar: E, ν, α, the 20 K rise and the 10 × 10 mm section of `fixtures/bar/README.md`.
    let (e, nu, alpha, dt, area_m2) = (69e9, 0.33, 2.3e-5, 20.0, 1e-4);
    let s = e * alpha * dt;
    assert_eq!(bar["version"], 1);
    let region = &bar["regions"]["gmsh:1"];
    let nodes = region["nodes"].as_array().expect("nodes");
    let sigma = rows::<6>(&region["sigma_Pa"]);
    let xyz = rows::<3>(&region["xyz_mm"]);
    let u = rows::<3>(&region["u_mm"]);
    let t = numbers(&region["T_K"]);
    assert_eq!(
        [sigma.len(), xyz.len(), u.len(), t.len()],
        [nodes.len(); 4],
        "the region's fields run index for index with its nodes"
    );
    let lateral = (1.0 + nu) * alpha * dt;
    for i in 0..nodes.len() {
        let want = [0.0, 0.0, -s, 0.0, 0.0, 0.0];
        for k in 0..6 {
            let rel = (sigma[i][k] - want[k]).abs() / s;
            assert!(rel <= STRESS_REL, "bar node {i} sigma[{k}]: {rel}");
        }
        let want = [lateral * xyz[i][0], lateral * xyz[i][1], 0.0];
        for k in 0..3 {
            assert!(
                (u[i][k] - want[k]).abs() <= DISPLACEMENT_MM,
                "bar node {i} u[{k}]"
            );
        }
        assert!((t[i] - 313.15).abs() <= TEMPERATURE_K, "bar node {i} T");
    }
    let cells = region["cells"]["tet10"].as_array().expect("tet10 cells");
    assert!(!cells.is_empty());
    for cell in cells {
        let ids = numbers(cell);
        assert_eq!(ids.len(), 10);
        assert!(
            ids.iter()
                .all(|id| nodes.contains(&Value::from(*id as u64)))
        );
    }
    let peak = region["peak_tensile_Pa"].as_f64().expect("peak_tensile_Pa");
    assert!(peak.abs() <= STRESS_REL * s, "bar peak tensile {peak} Pa");
    let push = s * area_m2;
    let want = [[0.0, 0.0, push], [0.0, 0.0, -push], [0.0; 3], [0.0; 3]];
    let reactions = bar["reactions"].as_array().expect("reactions");
    assert_eq!(reactions.len(), want.len());
    for (k, (r, want)) in reactions.iter().zip(want).enumerate() {
        assert_eq!(
            (&r["kind"], &r["index"]),
            (&Value::from("roller"), &Value::from(k))
        );
        let force = numbers(&r["force_N"]);
        for c in 0..3 {
            let err = (force[c] - want[c]).abs();
            assert!(
                err <= STRESS_REL * push,
                "bar roller {k} force[{c}]: {} N",
                force[c]
            );
        }
    }
    for (tag, face) in bar["faces"].as_object().expect("faces") {
        assert_eq!(face["region"], "gmsh:1", "{tag}");
        for (i, sig) in rows::<6>(&face["sigma_Pa"]).iter().enumerate() {
            let rel = (sig[2] + s).abs() / s;
            assert!(rel <= STRESS_REL, "bar {tag} node {i} sigma_zz: {rel}");
        }
    }
    println!(
        "bar: {} nodes, {} cells, end reactions ±{push} N",
        nodes.len(),
        cells.len()
    );

    // The bar's thermal run: the region's temperature at every node, and no structural key.
    let region = &thermal["regions"]["gmsh:1"];
    assert_eq!(region["nodes"], bar["regions"]["gmsh:1"]["nodes"]);
    assert_eq!(region["cells"], bar["regions"]["gmsh:1"]["cells"]);
    for t in numbers(&region["T_K"]) {
        assert!((t - 313.15).abs() <= TEMPERATURE_K);
    }
    assert!(region.get("u_mm").is_none() && region.get("sigma_Pa").is_none());
    assert!(thermal.get("reactions").is_none());
}

/// The stress export of the mirror on its pads against statics.
fn pads_carry_the_mirror(pads: &Value) {
    // The mirror on its pads: the three pads carry its weight; the constants of `fixtures/mirror/README.md`.
    let (rho_g, a, h) = (21582.0, 0.1, 0.01);
    let weight = rho_g * std::f64::consts::PI * a * a * h;
    assert_eq!(pads["version"], 1);
    let reactions = pads["reactions"].as_array().expect("reactions");
    assert_eq!(reactions.len(), 6, "one per mount of the request");
    let mut carried = 0.0;
    for (k, r) in reactions.iter().enumerate() {
        assert_eq!(
            (&r["kind"], &r["index"]),
            (&Value::from("mount"), &Value::from(k))
        );
        let force = numbers(&r["force_N"]);
        if k < 3 {
            assert!(
                force[2] > 0.0,
                "pad {k} pushes the mirror up: {} N",
                force[2]
            );
            carried += force[2];
        } else {
            // The three rim points only hold the mirror in its plane: gravity is along z.
            let lateral = force.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
            assert!(
                lateral <= MIRROR_WEIGHT_REL * weight,
                "rim point {k}: {lateral} N"
            );
        }
    }
    println!(
        "mirror: the pads carry {carried:.6} N, the weight is {weight:.6} N, {:.2e} apart",
        (carried - weight).abs() / weight
    );
    assert!(
        (carried - weight).abs() <= MIRROR_WEIGHT_REL * weight,
        "the pads carry {carried} N, the mirror weighs {weight} N"
    );
    let optical = &pads["faces"]["opt:0"];
    assert_eq!(optical["region"], "mirror");
    let count = optical["nodes"].as_array().expect("nodes").len();
    assert_eq!(rows::<6>(&optical["sigma_Pa"]).len(), count);
    assert_eq!(numbers(&optical["T_K"]).len(), count);
    assert_eq!(rows::<3>(&optical["u_mm"]).len(), count);
    assert!(
        pads["regions"]["mirror"]["peak_tensile_Pa"]
            .as_f64()
            .expect("peak")
            > 0.0
    );
}

#[test]
fn committed_exports_hold_the_closed_forms() {
    bar_holds_the_closed_forms(
        &fixture("bar/export/structural.regions.json"),
        &fixture("bar/export/thermal.regions.json"),
    );
    let pads = fixture("mirror/export/pads.stress.json");
    pads_carry_the_mirror(&pads);
    // The same case as `pads.json` with more written: the version 1 fields agree (two recordings, so to
    // the replay tolerance, not bit for bit).
    let optical = &pads["faces"]["opt:0"];
    let plain = &fixture("mirror/export/pads.json")["faces"]["opt:0"];
    assert_same(
        "pads.stress opt:0 nodes",
        &optical["nodes"],
        &plain["nodes"],
        &[],
    );
    assert_same(
        "pads.stress opt:0 u_mm",
        &optical["u_mm"],
        &plain["u_mm"],
        &[],
    );
}

/// Runs `rumi <tool>` from the repository root with `request` on stdin; returns the run id it prints.
fn rumi(tool: &str, request: &Value, runs: &Path) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rumi"))
        .current_dir(root())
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
        .write_all(request.to_string().as_bytes())
        .expect("write stdin");
    let out = child.wait_with_output().expect("wait rumi");
    assert!(
        out.status.success(),
        "rumi {tool}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// Asserts `fresh` is `kept`: the same keys and strings, the same integers (node ids, cells, indices), and
/// every array of numbers within `MIRROR_REPLAY_REL` of that array's largest magnitude in `kept`. `skip`
/// names keys not compared.
fn assert_same(path: &str, fresh: &Value, kept: &Value, skip: &[&str]) {
    match (fresh, kept) {
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(
                a.keys().collect::<Vec<_>>(),
                b.keys().collect::<Vec<_>>(),
                "{path}: keys"
            );
            for (key, kept) in b {
                if !skip.contains(&key.as_str()) {
                    assert_same(&format!("{path}.{key}"), &a[key], kept, skip);
                }
            }
        }
        (Value::Array(a), Value::Array(b)) if b.iter().any(Value::is_object) => {
            assert_eq!(a.len(), b.len(), "{path}: length");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                assert_same(&format!("{path}[{i}]"), a, b, skip);
            }
        }
        (Value::Array(_), Value::Array(_)) | (Value::Number(_), Value::Number(_)) => {
            let integers = |v: &Value| -> bool {
                match v {
                    Value::Array(items) => items.iter().all(|i| match i {
                        Value::Array(_) => true,
                        other => other.is_u64(),
                    }),
                    other => other.is_u64(),
                }
            };
            if integers(kept) && integers(fresh) && !path.ends_with("_mm") && !path.ends_with("_K")
            {
                assert_eq!(fresh, kept, "{path}");
                return;
            }
            let (a, b) = (numbers(fresh), numbers(kept));
            assert_eq!(a.len(), b.len(), "{path}: length");
            let scale = b.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
            let off = a
                .iter()
                .zip(&b)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f64::max);
            assert!(
                off <= MIRROR_REPLAY_REL * scale,
                "{path}: differs by {off} from the committed export (largest {scale})"
            );
        }
        _ => assert_eq!(fresh, kept, "{path}"),
    }
}

/// The two exports' `reactions`, support for support: the same kinds and indices, and each force component
/// within `MIRROR_REPLAY_REL` of the largest force in the committed file (a component that is zero in the
/// closed form is round-off, so it is held against the forces that are not).
fn assert_same_reactions(label: &str, fresh: &Value, kept: &Value) {
    let list = |v: &Value| -> Vec<Value> { v["reactions"].as_array().expect("reactions").clone() };
    let (a, b) = (list(fresh), list(kept));
    assert_eq!(a.len(), b.len(), "{label}: reactions");
    let scale = b
        .iter()
        .flat_map(|r| numbers(&r["force_N"]))
        .fold(0.0_f64, |m, v| m.max(v.abs()));
    for (i, (a, b)) in a.iter().zip(&b).enumerate() {
        assert_eq!(a["kind"], b["kind"], "{label}: reaction {i}");
        assert_eq!(a["index"], b["index"], "{label}: reaction {i}");
        for (c, (a, b)) in numbers(&a["force_N"])
            .iter()
            .zip(numbers(&b["force_N"]))
            .enumerate()
        {
            assert!(
                (a - b).abs() <= MIRROR_REPLAY_REL * scale,
                "{label}: reaction {i} component {c}: {a} N against {b} N"
            );
        }
    }
}

#[test]
fn committed_requests_give_the_committed_exports() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("export_fixture_runs");
    let _ = std::fs::remove_dir_all(&runs);
    let fixtures = root().join("fixtures");
    // The ids are the recording's; the bar's peak is round-off and its node arbitrary; the reactions are
    // compared by `assert_same_reactions`.
    let ids = ["run", "upstream"];

    // The bar, as recorded.
    let thermal = rumi(
        "thermal_steady",
        &read_json(&fixtures.join("bar/requests/thermal.json")),
        &runs,
    );
    let mut request = read_json(&fixtures.join("bar/requests/structural.json"));
    request["thermal_run_id"] = thermal.clone().into();
    let structural = rumi("structural_static", &request, &runs);
    let fresh_thermal = read_json(&runs.join(&thermal).join("export.json"));
    let fresh = read_json(&runs.join(&structural).join("export.json"));
    let kept = fixture("bar/export/structural.regions.json");
    bar_holds_the_closed_forms(&fresh, &fresh_thermal);
    assert_same_reactions("bar structural", &fresh, &kept);
    same_displacement_where_meshes_meet("bar structural", &fresh, &kept);
    if RECORDED_MESHES {
        assert_same(
            "bar thermal",
            &fresh_thermal,
            &fixture("bar/export/thermal.regions.json"),
            &ids,
        );
        assert_same(
            "bar structural",
            &fresh,
            &kept,
            &[
                "run",
                "upstream",
                "peak_tensile_Pa",
                "peak_tensile_node",
                "reactions",
            ],
        );
        println!("bar: runs {thermal} and {structural} give the committed exports");
    }

    // The mirror on its pads, its committed requests with `"export": "stress"` added.
    let mut request = read_json(&fixtures.join("mirror/requests/thermal.gradient.json"));
    request["export"] = "stress".into();
    let thermal = rumi("thermal_steady", &request, &runs);
    let mut request = read_json(&fixtures.join("mirror/requests/structural.pads.json"));
    request["export"] = "stress".into();
    request["thermal_run_id"] = thermal.into();
    let structural = rumi("structural_static", &request, &runs);
    let fresh = read_json(&runs.join(&structural).join("export.json"));
    let kept = fixture("mirror/export/pads.stress.json");
    pads_carry_the_mirror(&fresh);
    same_displacement_where_meshes_meet("mirror pads", &fresh, &kept);
    if !RECORDED_MESHES {
        println!("mirror: run {structural} gives the committed export's results on another mesh");
        return;
    }
    assert_same(
        "mirror pads",
        &fresh,
        &kept,
        &["run", "upstream", "reactions"],
    );
    assert_same_reactions("mirror pads", &fresh, &kept);
    println!("mirror: run {structural} gives the committed stress export");
}
