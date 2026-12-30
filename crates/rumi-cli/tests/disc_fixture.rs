//! R13 (roadmap rows `export-fields` and `loads-by-face`): the recorded export of the disc in diametral
//! compression (`fixtures/disc/`), which phos-core's reader and Phos's chain test may read at a pinned
//! revision. Two things are held: the committed file gives the closed form, and the committed requests, run
//! through `rumi`, give the committed file again.
//!
//! oracle: closed-form a disc compressed by two opposite point loads P on its diameter, plane stress
//! (Timoshenko and Goodier, *Theory of Elasticity*, 3rd ed., art. 41, stresses in a circular disk): with
//! the loads at (0, ±R), r1² = x² + (R − y)² and r2² = x² + (R + y)²,
//! σ_x − σ_y = (2P / (π t)) ((R − y)((R − y)² − x²) / r1⁴ + (R + y)((R + y)² − x²) / r2⁴), which is
//! 8P / (π D t) at the centre; and statics: the held flat carries P = p w t.
//! fixture `fixtures/disc/export/structural.stress.json`, recorded from the requests beside it (how:
//! `fixtures/disc/README.md`).

use std::f64::consts::PI;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

mod replay;
/// `rumi-structural`'s test tolerances, one definition for both crates' tests.
#[path = "../../rumi-structural/tests/tolerances.rs"]
mod tolerances;
use replay::{RECORDED_MESHES, same_stretch_where_meshes_meet};
use tolerances::{DISC_LOAD_REL, DISC_STRESS_REL, MIRROR_REPLAY_REL};

/// The disc and its load (`fixtures/disc/README.md`): D, t and w in m, p in Pa.
const D: f64 = 0.1;
const T: f64 = 0.01;
const W: f64 = 0.006;
const P_PA: f64 = 1.0e7;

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

/// σ_x − σ_y of the disc under the point loads `load` N at (`x_mm`, `y_mm`), in Pa.
fn stress_difference_pa(load: f64, x_mm: f64, y_mm: f64) -> f64 {
    let (r, x, y) = (D / 2.0, x_mm * 1e-3, y_mm * 1e-3);
    let term = |d: f64| d * (d * d - x * x) / (x * x + d * d).powi(2);
    2.0 * load / (PI * T) * (term(r - y) + term(r + y))
}

/// The disc's stress export against statics and the closed form.
fn holds_the_disc_closed_form(export: &Value) {
    assert_eq!(export["version"], 1);
    let load = P_PA * W * T;

    // The held flat carries the load; the two rim vertices nothing.
    let reactions = export["reactions"].as_array().expect("reactions");
    assert_eq!(reactions.len(), 3, "one per mount of the request");
    for (k, r) in reactions.iter().enumerate() {
        assert_eq!(
            (&r["kind"], &r["index"]),
            (&Value::from("mount"), &Value::from(k))
        );
        for (c, force) in numbers(&r["force_N"]).into_iter().enumerate() {
            let want = if (k, c) == (0, 1) { load } else { 0.0 };
            assert!(
                (force - want).abs() <= DISC_LOAD_REL * load,
                "mount {k} component {c} carries {force} N, want {want} N"
            );
        }
    }

    // σ_xx − σ_yy on the two flat faces within 10 mm of the axis, node by node against the field.
    let centre = 8.0 * load / (PI * D * T);
    let (mut worst, mut count) = (0.0_f64, 0);
    let (mut nearest_r, mut nearest) = (f64::INFINITY, f64::NAN);
    for name in ["disc:front", "disc:back"] {
        let face = &export["faces"][name];
        assert_eq!(face["region"], "disc", "{name}");
        let xyz = rows::<3>(&face["xyz_mm"]);
        let sigma = rows::<6>(&face["sigma_Pa"]);
        assert_eq!(xyz.len(), sigma.len(), "{name}");
        for (p, s) in xyz.iter().zip(&sigma) {
            let r = p[0].hypot(p[1]);
            if r > 10.0 {
                continue;
            }
            let got = s[0] - s[1];
            worst = worst.max((got - stress_difference_pa(load, p[0], p[1])).abs());
            count += 1;
            if r < nearest_r {
                (nearest_r, nearest) = (r, got);
            }
        }
    }
    assert!(count >= 10, "{count} nodes within 10 mm of the axis");
    println!(
        "disc: {count} nodes within 10 mm of the axis; 8P/(πDt) = {centre:.6e} Pa; largest error of \
         σ_xx − σ_yy {worst:.3e} Pa ({:.3e} of it); the node nearest the axis (r = {nearest_r:.3} mm) \
         holds {nearest:.6e} Pa ({:.4} of it)",
        worst / centre,
        nearest / centre
    );
    assert!(
        worst <= DISC_STRESS_REL * centre,
        "largest error {worst} Pa of σ_xx − σ_yy near the axis, tolerance {DISC_STRESS_REL} of \
         8P/(πDt) = {centre} Pa"
    );
    // The disc is in tension across the loaded diameter (2P/(πDt) in the closed form) and beside the
    // flats, so its peak tensile stress is above zero; its value is the mesh's beside a flat, not held.
    let peak = export["regions"]["disc"]["peak_tensile_Pa"]
        .as_f64()
        .expect("peak_tensile_Pa");
    assert!(peak > 0.0, "peak tensile {peak} Pa");
}

#[test]
fn committed_export_holds_the_disc_closed_form() {
    holds_the_disc_closed_form(&fixture("disc/export/structural.stress.json"));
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

/// Asserts `fresh` is `kept`: the same keys and strings, the same integers (node ids, indices), and every
/// array of numbers within `MIRROR_REPLAY_REL` of that array's largest magnitude in `kept`. `skip` names
/// keys not compared. As `export_fixture.rs`'s; `MIRROR_REPLAY_REL` carries over, its argument being the
/// same code on the same mesh (round-off and the JSON round trip), whatever the part.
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

#[test]
fn committed_requests_give_the_committed_export() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("disc_fixture_runs");
    let _ = std::fs::remove_dir_all(&runs);
    let fixtures = root().join("fixtures");
    let thermal = rumi(
        "thermal_steady",
        &read_json(&fixtures.join("disc/requests/thermal.json")),
        &runs,
    );
    let mut request = read_json(&fixtures.join("disc/requests/structural.json"));
    request["thermal_run_id"] = thermal.into();
    let structural = rumi("structural_static", &request, &runs);
    let fresh = read_json(&runs.join(&structural).join("export.json"));
    let kept = fixture("disc/export/structural.stress.json");
    holds_the_disc_closed_form(&fresh);
    // Not the displacement: the disc stands on a flat 6 mm wide, and each mesh lets it rock by its own few 1e-6 rad.
    same_stretch_where_meshes_meet("disc", &fresh, &kept);
    if !RECORDED_MESHES {
        println!("disc: run {structural} gives the committed export's results on another mesh");
        return;
    }
    // The ids are the recording's (a later build gives others); a force that is zero in the closed form
    // is round-off, so the reactions are compared below against the one that is not.
    assert_same("disc", &fresh, &kept, &["run", "upstream", "reactions"]);
    let forces = |v: &Value| -> Vec<f64> {
        let list = v["reactions"].as_array().expect("reactions");
        list.iter().flat_map(|r| numbers(&r["force_N"])).collect()
    };
    let (a, b) = (forces(&fresh), forces(&kept));
    assert_eq!(a.len(), b.len());
    let scale = b.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    for (i, (a, b)) in a.iter().zip(&b).enumerate() {
        assert!(
            (a - b).abs() <= MIRROR_REPLAY_REL * scale,
            "disc reaction component {i}: {a} against {b}"
        );
    }
    println!("disc: run {structural} gives the committed export");
}
