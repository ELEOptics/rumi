//! R17 (roadmap row `own-meshers`) on the mirror of `fixtures/mirror/`: the in-house run of the mirror built from
//! parameters against the Gmsh run of `mirror.step`, on `opt:0`, both Tet10.
//!
//! oracle: metamorphic R9's band (roadmap R9, R17): the in-house run differs from the Gmsh Tet10 value
//! Richardson-extrapolated from two sizes by at most twice the in-house run's own change under one halving,
//! the band no narrower than the Gmsh run's own change under the halving (R17's floor, the user's 2026-12-08)
//! oracle: closed-form the free plate's bow of curvature alpha dT / h (`fixtures/mirror/README.md`)

use std::path::{Path, PathBuf};

use rumi_mcp::call;
use serde_json::{Value, json};

/// The mirror's radius, in mm (`fixtures/mirror/README.md`).
const A_MM: f64 = 100.0;
/// The two sizes of each mesher, in mm: the fixture's committed size and its half (`fixtures/mirror/README.md`).
const SIZES_MM: [f64; 2] = [10.0, 5.0];
/// The radius of the window about the axis over which the centre value is fitted, in mm: a fifth of the mirror's
/// radius, 20 to 80 nodes of `opt:0` at these sizes, over which both closed forms are a constant plus a term in
/// `r^2` to 1e-3 of the centre value.
const FIT_RADIUS_MM: f64 = 20.0;
/// The order of the Richardson extrapolation of the Gmsh Tet10 value from two sizes: 2. R9 names no order. The
/// halving record of `crates/rumi-structural/tests/mirror_under_load.rs` (errors 4.72e-3, 3.67e-3, 3.49e-3 of
/// the sag at 10, 5 and 2.5 mm) gives changes of 1.05e-3 and 1.8e-4, a ratio of 5.8, order 2.5; 2 is the whole
/// order under it and moves the extrapolated value further from the fine run than 3 would.
const RICHARDSON_ORDER: i32 = 2;
/// R17's band: R9's, floored at the Gmsh run's own change (`tests/r9_band.rs`).
mod r9_band;

/// `rumi-structural`'s test tolerances: `MIRROR_BOW_REL` is the mirror's, one definition for the crates' tests
/// (as `crates/rumi-cli/tests/mirror_fixture.rs`).
#[path = "../../rumi-structural/tests/tolerances.rs"]
mod tolerances;
use tolerances::MIRROR_BOW_REL;

/// The free mirror's bow at the centre, in mm: alpha dT a^2 / (2 h) with alpha = 0.55e-6 /K, dT = 1 K,
/// a = 100 mm, h = 10 mm (`fixtures/mirror/README.md`, case `free-gradient`: 2.75e-4 mm toward the back).
const BOW_MM: f64 = 0.55e-6 * 1.0 * A_MM * A_MM / (2.0 * 10.0);

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The fixture mirror from parameters, a disc (`fixtures/mirror/README.md`): radius 100 mm, 10 mm thick, the
/// front face tagged `opt:0` on z = 0 facing -z, three pads of radius 3 mm at 64.5 mm from the axis at 90, 210 and 330
/// degrees. Its faces are the fixture's: `opt:0`, `mirror:back`, `mirror:rim0` to `rim3`, `mirror:pad0` to `pad2`.
fn mirror_parts() -> Value {
    let pad =
        |deg: f64| json!({"radial_mm": 64.5, "azimuth_rad": deg.to_radians(), "radius_mm": 3.0});
    json!([{
        "kind": "disc", "name": "mirror", "radius_mm": A_MM, "thickness_mm": 10.0,
        "front_tag": "opt:0", "pads": [pad(90.0), pad(210.0), pad(330.0)]
    }])
}

/// Runs the committed requests `thermal.<thermal>.json` and `structural.<case>.json` on `mesh`; returns the
/// structural run's faces.
fn run_case(mesh: &Value, thermal: &str, case: &str, runs: &Path) -> Value {
    let requests = repo().join("fixtures/mirror/requests");
    let mut request = read_json(&requests.join(format!("thermal.{thermal}.json")));
    request["mesh"] = mesh.clone();
    let thermal_run = call("thermal_steady", &request.to_string(), runs)
        .unwrap_or_else(|e| panic!("{case} thermal on {mesh}: {} {}", e.kind, e.detail));
    let mut request = read_json(&requests.join(format!("structural.{case}.json")));
    request["thermal_run_id"] = thermal_run.run_id.into();
    let run = call("structural_static", &request.to_string(), runs)
        .unwrap_or_else(|e| panic!("{case} structural on {mesh}: {} {}", e.kind, e.detail));
    read_json(&runs.join(&run.run_id).join("export.json"))["faces"].take()
}

/// `u_z` on the axis of `opt:0`, in mm: the constant of the least-squares fit `u_z = c0 + c2 r^2` over the
/// face's nodes within `FIT_RADIUS_MM` of the axis; and how many nodes that is.
fn centre(faces: &Value) -> (f64, usize) {
    let face = &faces["opt:0"];
    let xyz = face["xyz_mm"].as_array().expect("opt:0 xyz_mm");
    let u = face["u_mm"].as_array().expect("opt:0 u_mm");
    assert_eq!(xyz.len(), u.len());
    let f = |v: &Value| v.as_f64().expect("number");
    // Normal equations of [1, r^2], with r^2 scaled by the window so the matrix is well conditioned.
    let (mut n, mut s2, mut s4, mut b0, mut b2) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (p, u) in xyz.iter().zip(u) {
        let r2 = (f(&p[0]).powi(2) + f(&p[1]).powi(2)) / (FIT_RADIUS_MM * FIT_RADIUS_MM);
        if r2 > 1.0 {
            continue;
        }
        let uz = f(&u[2]);
        n += 1.0;
        s2 += r2;
        s4 += r2 * r2;
        b0 += uz;
        b2 += uz * r2;
    }
    assert!(
        n >= 6.0,
        "{n} nodes of opt:0 within {FIT_RADIUS_MM} mm of the axis"
    );
    ((b0 * s4 - b2 * s2) / (n * s4 - s2 * s2), n as usize)
}

/// Given the mirror's committed load cases `edge-gravity` and `free-gradient`, each run on Gmsh's Tet10 mesh of
/// `mirror.step` and on the in-house Tet10 mesh of the mirror from parameters, at 10 mm and at 5 mm; when the
/// centre `u_z` of `opt:0` is read from each (the centre sag for the edge case, the bow for the gradient); then
/// the in-house mesh has the fixture's nine faces; on each case the in-house 5 mm value differs from the
/// Gmsh value extrapolated from its two sizes by at most R17's band (twice the in-house value's change from
/// 10 mm to 5 mm, R9's band, and no narrower than the Gmsh value's own change from 10 mm to 5 mm); on
/// `free-gradient` the in-house 5 mm value is also the closed-form bow within `MIRROR_BOW_REL`.
///
/// The scalar is the centre value because it is what each case's closed form states (the sag of a plate on
/// its edge, the bow of a free plate under a gradient) and the largest displacement of the face; it is fitted
/// over a window because no two of the four meshes share a node near the axis.
///
/// R9's band without the floor was not met on `free-gradient` with the order chosen before the run, and it
/// was recorded as a miss, not loosened; the user then floored the band (roadmap R17, 2026-12-08), and the
/// floored band is asserted on both cases. The record that led to it, measured 2026-12-07 (Gmsh 4.15.2): Gmsh Tet10
/// 2.750043133e-4 mm at 10 mm and 2.750006444e-4 mm at 5 mm, extrapolated at order 2 to 2.749994215e-4 mm;
/// in-house Tet10 2.750002326e-4 mm and 2.750005087e-4 mm, a change of 2.76e-10 mm, so the band is 5.52e-10 mm
/// and the in-house value is 1.09e-9 mm from the extrapolated one. The exact field is quadratic, which Tet10
/// carries almost exactly: every one of the four runs is within 1.6e-5 of the closed form 2.75e-4 mm, the
/// in-house 5 mm run within 1.8e-6 and nearer it than Gmsh's (2.3e-6), and the in-house change under the
/// halving (1.0e-6 of the bow) is 13 times smaller than Gmsh's (1.3e-5), so the reference's own extrapolation
/// step (1.2e-9 mm) is larger than the band. At order 3 the same numbers are inside the band (3.9e-10 mm).
/// With the floor, the band there is Gmsh's own change, 3.67e-9 mm, and the 1.09e-9 mm is inside it.
/// oracle: metamorphic R17's band (roadmap R9, R17); closed-form the free plate's bow
#[test]
fn the_inhouse_mirror_is_within_r9s_band_of_gmsh_on_opt_0() {
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("r17_mirror");
    let _ = std::fs::remove_dir_all(&runs);
    let step = repo().join("fixtures/mirror/mirror.step");
    let gmsh = |size: f64| json!({"step_path": step, "size_mm": size, "order": "quadratic"});
    let inhouse = |size: f64| json!({"parts": mirror_parts(), "size_mm": size, "order": "quadratic", "mesher": "inhouse"});
    let mut failures = Vec::new();
    for (case, thermal) in [("edge-gravity", "uniform"), ("free-gradient", "gradient")] {
        let g = SIZES_MM.map(|h| centre(&run_case(&gmsh(h), thermal, case, &runs)));
        let faces = SIZES_MM.map(|h| run_case(&inhouse(h), thermal, case, &runs));
        let mut names: Vec<&str> = faces[1]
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
            ],
            "{case}: the in-house mirror's faces"
        );
        let i = [centre(&faces[0]), centre(&faces[1])];
        let extrapolated = g[1].0 + (g[1].0 - g[0].0) / (2.0_f64.powi(RICHARDSON_ORDER) - 1.0);
        let change = (i[1].0 - i[0].0).abs();
        let gmsh_change = (g[1].0 - g[0].0).abs();
        let band = r9_band::band(change, gmsh_change);
        let off = (i[1].0 - extrapolated).abs();
        println!(
            "{case}: centre u_z on opt:0, mm. Gmsh Tet10 {:.9e} at 10 mm ({} nodes fitted), {:.9e} at 5 mm ({}), \
             extrapolated (order {RICHARDSON_ORDER}) {extrapolated:.9e}. In-house Tet10 {:.9e} at 10 mm ({}), \
             {:.9e} at 5 mm ({}); its change {change:.3e}, its distance from the extrapolated value {off:.3e} \
             ({:.3e} of the value); R9's band {:.3e}, Gmsh's change {gmsh_change:.3e}, R17's band {band:.3e}",
            g[0].0,
            g[0].1,
            g[1].0,
            g[1].1,
            i[0].0,
            i[0].1,
            i[1].0,
            i[1].1,
            off / extrapolated.abs(),
            r9_band::BAND_FACTOR * change
        );
        if case == "free-gradient" {
            let off_bow = (i[1].0 - BOW_MM).abs();
            println!(
                "{case}: in-house 5 mm is {:.3e} of the closed-form bow {BOW_MM:e} mm off it; Gmsh 5 mm {:.3e}",
                off_bow / BOW_MM,
                (g[1].0 - BOW_MM).abs() / BOW_MM
            );
            if off_bow > MIRROR_BOW_REL * BOW_MM {
                failures.push(format!(
                    "{case}: in-house {:e} mm is {off_bow:e} mm from the closed-form bow {BOW_MM:e} mm, tolerance {MIRROR_BOW_REL} of it",
                    i[1].0
                ));
            }
        }
        if off > band {
            failures.push(format!(
                "{case}: in-house {:e} mm is {off:e} mm from Gmsh's extrapolated {extrapolated:e} mm; R17's band is {band:e} mm",
                i[1].0
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
