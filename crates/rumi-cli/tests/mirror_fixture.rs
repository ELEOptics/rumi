//! R12 (roadmap row `mirror-under-load`): the mirror's committed requests and exports
//! (`fixtures/mirror/README.md`), which phos-core's reader and Phos's chain test read at a pinned revision
//! (ADR-0060). Two things are held: the committed exports give the plate closed forms on `opt:0`, and the
//! committed requests, run through `rumi`, give the committed exports again.
//!
//! oracle: closed-form the simply supported plate under its own weight with the shear term (Timoshenko and
//! Woinowsky-Krieger 1959, arts. 16 and 20) and the free plate's bow of curvature α ΔT / h, as
//! `crates/rumi-structural/tests/mirror_under_load.rs` states them; fixture `fixtures/mirror/export/`,
//! recorded from the requests in `fixtures/mirror/requests/` (how: `fixtures/mirror/README.md`).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

/// The mirror and its constants, as `fixtures/mirror/requests/` hold them: a, h in mm; E in Pa; ν; α in 1/K;
/// ρ|g| in N/m³; the gradient's ΔT in K.
const A_MM: f64 = 100.0;
const H_MM: f64 = 10.0;
const E: f64 = 73e9;
const NU: f64 = 0.17;
const ALPHA: f64 = 0.55e-6;
const RHO_G: f64 = 21582.0;
const DT: f64 = 1.0;

/// Largest error of `opt:0`'s u_z against the plate closed form, relative to the centre sag: the value and
/// justification of `rumi-structural`'s `MIRROR_SAG_REL` (`crates/rumi-structural/tests/tolerances.rs`, not
/// reachable from this crate's tests). The fixture's mesh is 10 mm, one Tet10 through the thickness, where
/// `mirror_under_load.rs`'s halving record puts the error at 0.47% of the sag.
const MIRROR_SAG_REL: f64 = 1e-2;

/// As `rumi-structural`'s `MIRROR_BOW_REL`: the bow is a quadratic field, exact in Tet10 but for the rim's
/// curved elements.
const MIRROR_BOW_REL: f64 = 1e-3;

/// A fresh run against the committed export, per displacement component, relative to the largest |u| of the
/// face: the same code on the same mesh differs by the direct solve's round-off and, across machines, by
/// Gmsh's node positions to its own round-off. 1e-6 is far above both and far below any change of load,
/// mount, material or mesh size (each moves u by 1e-3 or more).
const REPLAY_REL: f64 = 1e-6;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn committed(case: &str) -> Value {
    read_json(&root().join(format!("fixtures/mirror/export/{case}.json")))
}

/// `(r, u_z)` in mm at every node of the export's `opt:0`.
fn optical_face(export: &Value) -> Vec<(f64, f64)> {
    let face = &export["faces"]["opt:0"];
    let xyz = face["xyz_mm"].as_array().expect("opt:0 xyz_mm");
    let u = face["u_mm"].as_array().expect("opt:0 u_mm");
    assert_eq!(xyz.len(), u.len());
    assert!(!xyz.is_empty(), "opt:0 has nodes");
    let f = |v: &Value| v.as_f64().expect("number");
    xyz.iter()
        .zip(u)
        .map(|(p, u)| (f(&p[0]).hypot(f(&p[1])), f(&u[2])))
        .collect()
}

fn worst(face: &[(f64, f64)], want: impl Fn(f64) -> f64) -> f64 {
    face.iter()
        .map(|&(r, uz)| (uz - want(r)).abs())
        .fold(0.0, f64::max)
}

/// The plate's deflection at `r_mm`, in mm, positive along the load: bending plus shear. SI inside.
fn plate_sag_mm(r_mm: f64) -> f64 {
    let (a, h, r) = (A_MM * 1e-3, H_MM * 1e-3, r_mm * 1e-3);
    let q = RHO_G * h;
    let d = E * h.powi(3) / (12.0 * (1.0 - NU * NU));
    let g = E / (2.0 * (1.0 + NU));
    let bending = q * (a * a - r * r) * ((5.0 + NU) / (1.0 + NU) * a * a - r * r) / (64.0 * d);
    let shear = 3.0 * q * (a * a - r * r) / (8.0 * g * h);
    (bending + shear) * 1e3
}

#[test]
fn committed_exports_give_the_plate_closed_forms() {
    let edge = committed("edge-gravity");
    assert_eq!(edge["version"], 1);
    assert_eq!(edge["frame"], "step");
    let sag = plate_sag_mm(0.0);
    let off = worst(&optical_face(&edge), |r| -plate_sag_mm(r));
    println!(
        "edge-gravity: largest |u_z - w(r)| {off:.3e} mm, {:.3e} of the sag {sag:.6e} mm",
        off / sag
    );
    assert!(
        off <= MIRROR_SAG_REL * sag,
        "edge-gravity: {off} mm off the plate, tolerance {MIRROR_SAG_REL} of {sag} mm"
    );

    let free = committed("free-gradient");
    let curvature = ALPHA * DT / H_MM;
    let bow = curvature * A_MM * A_MM / 2.0;
    let off = worst(&optical_face(&free), |r| {
        curvature * (A_MM * A_MM - r * r) / 2.0
    });
    println!(
        "free-gradient: largest |u_z - bow(r)| {off:.3e} mm, {:.3e} of the bow {bow:.6e} mm",
        off / bow
    );
    assert!(
        off <= MIRROR_BOW_REL * bow,
        "free-gradient: {off} mm off the bow, tolerance {MIRROR_BOW_REL} of {bow} mm"
    );

    // The three-pad case carries both loads: every face of the fixture is in it, by name.
    let pads = committed("pads");
    let mut names: Vec<&str> = pads["faces"]
        .as_object()
        .expect("faces")
        .keys()
        .map(String::as_str)
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "mirror:back",
            "mirror:pad0",
            "mirror:pad1",
            "mirror:pad2",
            "mirror:rim0",
            "mirror:rim1",
            "mirror:rim2",
            "mirror:rim3",
            "opt:0"
        ]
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

#[test]
fn committed_requests_give_the_committed_exports() {
    let requests = root().join("fixtures/mirror/requests");
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mirror_fixture_runs");
    let _ = std::fs::remove_dir_all(&runs);
    for (case, thermal) in [
        ("edge-gravity", "uniform"),
        ("free-gradient", "gradient"),
        ("pads", "gradient"),
    ] {
        let thermal_id = rumi(
            "thermal_steady",
            &read_json(&requests.join(format!("thermal.{thermal}.json"))),
            &runs,
        );
        let mut request = read_json(&requests.join(format!("structural.{case}.json")));
        request["thermal_run_id"] = thermal_id.into();
        let id = rumi("structural_static", &request, &runs);
        let fresh = read_json(&runs.join(&id).join("export.json"));
        let kept = committed(case);
        let (fresh_faces, kept_faces) = (
            fresh["faces"].as_object().expect("faces"),
            kept["faces"].as_object().expect("faces"),
        );
        assert_eq!(
            fresh_faces.keys().collect::<Vec<_>>(),
            kept_faces.keys().collect::<Vec<_>>(),
            "{case}: face names"
        );
        for (name, kept_face) in kept_faces {
            let fresh_face = &fresh_faces[name];
            assert_eq!(
                fresh_face["nodes"], kept_face["nodes"],
                "{case} {name}: nodes"
            );
            let rows = |v: &Value, key: &str| -> Vec<f64> {
                v[key]
                    .as_array()
                    .unwrap_or_else(|| panic!("{case} {name}: {key}"))
                    .iter()
                    .flat_map(|row| row.as_array().expect("a row").iter())
                    .map(|c| c.as_f64().expect("number"))
                    .collect()
            };
            for key in ["xyz_mm", "u_mm"] {
                let (a, b) = (rows(fresh_face, key), rows(kept_face, key));
                assert_eq!(a.len(), b.len(), "{case} {name}: {key} length");
                let scale = b.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
                let off = a
                    .iter()
                    .zip(&b)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0, f64::max);
                assert!(
                    off <= REPLAY_REL * scale,
                    "{case} {name}: {key} differs by {off} mm from the committed export (largest {scale} mm)"
                );
            }
        }
        println!("{case}: run {id} gives the committed export");
    }
}
