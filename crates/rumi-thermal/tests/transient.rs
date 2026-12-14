//! The transient run (plan #3128 row AS, spec E5-06 items 3-5): one run per request, each output time a
//! steady-form result under `t/<key>/`.
//!
//! O3 (same plan): the bar against the slab series, first order in dt, and the steady limit.
//!
//! oracle: spec E2-04 (reuse); spec E5-06 items 3-5; each stored field is compared with `solve_transient`'s
//! at the same step; closed-form slab series (Carslaw and Jaeger 1959 section 3.3); property: long-time limit.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rumi_core::{
    Conductivity, Density, HeatGeneration, HeatTransferCoeff, Length, SpecificHeat, Temperature,
    Time,
};
use rumi_fem::{ConvectiveFace, TransientInput, solve_transient};
use rumi_mesh::VolumeMesh;
use rumi_thermal::{
    Axis, Convection, ElementOrder, FacePlane, MeshSpec, RunId, TransientRunInput, fixed_nodes,
    run_steady_on_mesh, run_transient_on_mesh,
};

use common::read_json;
use rumi_core::tolerance::{
    COINCIDENT, TRANSIENT_ORDER_RATIO, TRANSIENT_ORDER_SIGNAL_T, TRANSIENT_SLAB_T,
    TRANSIENT_STEADY_T,
};

/// The 10 x 10 x 100 mm bar (`fixtures/README.md`) at 5 mm Tet4, meshed into a fresh runs root.
fn bar(name: &str) -> (VolumeMesh, RunId, PathBuf) {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let runs = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&runs);
    let spec = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let (run, mesh) = rumi_mesh_gmsh::mesh_step_spec(&step, &spec, &runs).expect("mesh the bar");
    (mesh, run.id, runs)
}

/// Everything a request holds, owned, so a test changes one field.
struct Request {
    fixed: Vec<(FacePlane, Temperature)>,
    convection: Vec<Convection>,
    k: BTreeMap<String, Conductivity>,
    rho: BTreeMap<String, Density>,
    cp: BTreeMap<String, SpecificHeat>,
    q: f64,
    t0: f64,
    dt: f64,
    times: Vec<f64>,
}

impl Request {
    /// z = 0 held at 400 K, the other faces insulated, from 300 K, dt = 1 s, outputs at 2 and 5 s.
    fn new() -> Self {
        let at = |z: f64| FacePlane {
            axis: Axis::Z,
            at: Length::new(z),
        };
        let region = "gmsh:1".to_string();
        Request {
            fixed: vec![(at(0.0), Temperature::new(400.0))],
            convection: vec![],
            k: BTreeMap::from([(region.clone(), Conductivity::new(167.0))]),
            rho: BTreeMap::from([(region.clone(), Density::new(2330.0))]),
            cp: BTreeMap::from([(region, SpecificHeat::new(700.0))]),
            q: 0.0,
            t0: 300.0,
            dt: 1.0,
            times: vec![2.0, 5.0],
        }
    }

    fn run(
        &self,
        mesh: &VolumeMesh,
        mesh_run: &RunId,
        runs: &Path,
    ) -> Result<RunId, rumi_core::Error> {
        let times: Vec<Time> = self.times.iter().map(|&t| Time::new(t)).collect();
        let input = TransientRunInput {
            fixed: &self.fixed,
            convection: &self.convection,
            k: &self.k,
            q: HeatGeneration::new(self.q),
            t0: Temperature::new(self.t0),
            dt: Time::new(self.dt),
            times: &times,
            rho: &self.rho,
            cp: &self.cp,
        };
        run_transient_on_mesh(mesh, mesh_run, &input, runs)
    }

    fn check(&self) -> Result<(), rumi_core::Error> {
        let times: Vec<Time> = self.times.iter().map(|&t| Time::new(t)).collect();
        TransientRunInput {
            fixed: &self.fixed,
            convection: &self.convection,
            k: &self.k,
            q: HeatGeneration::new(self.q),
            t0: Temperature::new(self.t0),
            dt: Time::new(self.dt),
            times: &times,
            rho: &self.rho,
            cp: &self.cp,
        }
        .check()
    }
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

/// Given a transient run; when the same request runs again; then it is the same run id and every file of the
/// run has the same bytes and mtime (spec E2-04's hit rule), and the run holds `t/<key>/` per time, `times.json`,
/// and no `reactions.json` or top-level field file (spec E5-06 item 5).
#[test]
fn a_second_call_is_a_hit_with_the_same_id() {
    let (mesh, mesh_run, runs) = bar("transient_a_second_call_is_a_hit");
    let req = Request::new();
    let first = req.run(&mesh, &mesh_run, &runs).expect("first run");
    let dir = runs.join(first.as_str());
    let before = snapshot(&dir);
    for key in ["2", "5"] {
        for file in ["nodal.json", "fields.json", "export.json", "result.vtk"] {
            assert!(
                dir.join("t").join(key).join(file).is_file(),
                "t/{key}/{file}"
            );
        }
    }
    for gone in [
        "reactions.json",
        "nodal.json",
        "fields.json",
        "export.json",
        "result.vtk",
    ] {
        assert!(
            !dir.join(gone).exists(),
            "a transient run has no top-level {gone}"
        );
    }
    let times = read_json(&dir.join("times.json"));
    assert_eq!(times["keys"], serde_json::json!(["2", "5"]));
    assert_eq!(times["times_s"], serde_json::json!([2.0, 5.0]));
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(manifest["tool"], "rumi-thermal-transient");

    let second = req.run(&mesh, &mesh_run, &runs).expect("second run");
    assert_eq!(second, first);
    assert_eq!(snapshot(&dir), before);

    // A different dt is a different run.
    let mut other = Request::new();
    other.dt = 0.5;
    assert_ne!(other.run(&mesh, &mesh_run, &runs).expect("dt 0.5"), first);
}

/// Given an output time of 1.5 dt; when the run is asked for; then it is refused, naming the time and the
/// nearest multiples of dt, before anything is written (spec E5-06 item 3).
#[test]
fn a_time_off_the_step_grid_is_refused() {
    let (mesh, mesh_run, runs) = bar("transient_a_time_off_the_step_grid");
    let mut req = Request::new();
    req.times = vec![1.5];
    for err in [
        req.check().expect_err("check"),
        req.run(&mesh, &mesh_run, &runs).expect_err("run"),
    ] {
        let text = err.to_string();
        for needle in ["1.5", "1 s", "2 s"] {
            assert!(text.contains(needle), "{needle} not in {text}");
        }
    }
    assert!(!runs.join("times.json").exists());
}

/// Given dt 1 s and an output time 0.3 s (below half a step); when the request is checked; then the refusal
/// names the one nearest multiple once.
#[test]
fn a_time_below_half_a_step_names_one_multiple() {
    let mut req = Request::new();
    req.times = vec![0.3];
    let text = req.check().expect_err("check").to_string();
    assert!(text.contains("(nearest: 1 s)"), "{text}");
}

/// Given dt 1 s and output times 1 s and 1.0000000001 s (one step); when the request is checked; then it is
/// refused as invalid, naming both times.
#[test]
fn two_times_on_one_step_are_refused() {
    let mut req = Request::new();
    req.times = vec![1.0, 1.000_000_000_1];
    let text = req.check().expect_err("check").to_string();
    for needle in ["1 s", "1.0000000001 s", "one step"] {
        assert!(text.contains(needle), "{needle} not in {text}");
    }
}

/// Given dt 1e-9 s and an output time 1e9 s (1e18 steps); when the request is checked and run; then it is
/// refused before any solve, the message naming the step count and the 1e8 cap (spec E5-06 item 3).
#[test]
fn a_run_over_the_step_cap_is_refused() {
    let (mesh, mesh_run, runs) = bar("transient_a_run_over_the_step_cap");
    let mut req = Request::new();
    req.dt = 1e-9;
    req.times = vec![1e9];
    for err in [
        req.check().expect_err("check"),
        req.run(&mesh, &mesh_run, &runs).expect_err("run"),
    ] {
        let text = err.to_string();
        for needle in ["1000000000000000000", "100000000"] {
            assert!(text.contains(needle), "{needle} not in {text}");
        }
    }
    assert!(!runs.join("times.json").exists());
}

/// A change to a good request.
type Change = Box<dyn Fn(&mut Request)>;

/// One table over the refusals of `TransientRunInput::check` (spec E5-06 items 3 and 4): dt, t0, rho and cp
/// not finite or not positive; times empty, unordered or not positive; a key over 64 bytes; a missing or an
/// extra region. Two times on one step and the 1e8-step cap have their own tests,
/// `two_times_on_one_step_are_refused` and `a_run_over_the_step_cap_is_refused`.
#[test]
fn each_bad_transient_request_is_refused() {
    Request::new().check().expect("the base request is good");
    let region = || "gmsh:1".to_string();
    let bad: Vec<(&str, Change)> = vec![
        ("dt zero", Box::new(|r| r.dt = 0.0)),
        ("dt negative", Box::new(|r| r.dt = -1.0)),
        ("dt nan", Box::new(|r| r.dt = f64::NAN)),
        ("dt infinite", Box::new(|r| r.dt = f64::INFINITY)),
        ("t0 zero", Box::new(|r| r.t0 = 0.0)),
        ("t0 negative", Box::new(|r| r.t0 = -3.0)),
        ("t0 nan", Box::new(|r| r.t0 = f64::NAN)),
        ("t0 infinite", Box::new(|r| r.t0 = f64::INFINITY)),
        (
            "rho zero",
            Box::new(move |r| {
                r.rho.insert(region(), Density::new(0.0));
            }),
        ),
        (
            "rho negative",
            Box::new(move |r| {
                r.rho.insert(region(), Density::new(-1.0));
            }),
        ),
        (
            "rho nan",
            Box::new(move |r| {
                r.rho.insert(region(), Density::new(f64::NAN));
            }),
        ),
        (
            "cp zero",
            Box::new(move |r| {
                r.cp.insert(region(), SpecificHeat::new(0.0));
            }),
        ),
        (
            "cp infinite",
            Box::new(move |r| {
                r.cp.insert(region(), SpecificHeat::new(f64::INFINITY));
            }),
        ),
        ("times empty", Box::new(|r| r.times = vec![])),
        ("times unordered", Box::new(|r| r.times = vec![5.0, 2.0])),
        ("times repeated", Box::new(|r| r.times = vec![2.0, 2.0])),
        ("time zero", Box::new(|r| r.times = vec![0.0, 2.0])),
        ("time negative", Box::new(|r| r.times = vec![-1.0])),
        ("time nan", Box::new(|r| r.times = vec![f64::NAN])),
        ("time infinite", Box::new(|r| r.times = vec![f64::INFINITY])),
        (
            "key over 64 bytes",
            Box::new(|r| {
                r.dt = 1e-300;
                r.times = vec![1e-300];
            }),
        ),
        ("rho missing", Box::new(|r| r.rho.clear())),
        ("cp missing", Box::new(|r| r.cp.clear())),
        (
            "rho extra",
            Box::new(|r| {
                r.rho.insert("gmsh:2".into(), Density::new(1.0));
            }),
        ),
        (
            "cp extra",
            Box::new(|r| {
                r.cp.insert("gmsh:2".into(), SpecificHeat::new(1.0));
            }),
        ),
    ];
    for (name, change) in &bad {
        let mut req = Request::new();
        change(&mut req);
        assert!(req.check().is_err(), "{name} was accepted");
    }
}

/// Given a run with a film and a source; when each output time's `nodal.json` is read; then it equals
/// `solve_transient`'s field at that step bit for bit, and the files parse as a steady run's do.
#[test]
fn each_output_time_is_a_steady_form_result() {
    let (mesh, mesh_run, runs) = bar("transient_each_output_time");
    let mut req = Request::new();
    req.q = 1e5;
    req.convection = vec![Convection {
        face: mesh.boundary.keys().next().expect("a boundary tag").clone(),
        h: HeatTransferCoeff::new(25.0),
        ambient: Temperature::new(293.0),
    }];
    let id = req.run(&mesh, &mesh_run, &runs).expect("run");
    let dir = runs.join(id.as_str());

    let k = vec![Conductivity::new(167.0); mesh.tets.len()];
    let rho = vec![Density::new(2330.0); mesh.tets.len()];
    let cp = vec![SpecificHeat::new(700.0); mesh.tets.len()];
    let source = vec![HeatGeneration::new(req.q); mesh.nodes.len()];
    let fixed = fixed_nodes(&mesh, &req.fixed).expect("fixed nodes");
    let faces: Vec<ConvectiveFace> = req
        .convection
        .iter()
        .map(|c| ConvectiveFace {
            triangles: mesh.boundary[&c.face].clone(),
            h: c.h,
            t_inf: c.ambient,
        })
        .collect();
    let input = TransientInput {
        k: &k,
        rho: &rho,
        cp: &cp,
        source: &source,
        fixed: &fixed,
        convection: &faces,
        t0: Temperature::new(300.0),
        dt: Time::new(1.0),
    };
    let want = solve_transient(&mesh, &input, &[2, 5]).expect("solve_transient");
    for (key, field) in ["2", "5"].iter().zip(&want.temperature) {
        // The file's text, parsed with `f64::from_str` (exact; `serde_json` without `float_roundtrip` can be
        // one ulp off).
        let text = std::fs::read_to_string(dir.join("t").join(key).join("nodal.json"))
            .expect("nodal.json");
        let got: Vec<f64> = text
            .lines()
            .filter_map(|l| l.trim().strip_prefix("\"T_K\": "))
            .map(|v| v.trim_end_matches(',').parse().expect("T_K"))
            .collect();
        assert_eq!(got.len(), mesh.nodes.len());
        for (n, (g, t)) in got.iter().zip(field).enumerate() {
            assert_eq!(*g, t.value(), "t = {key}, node {n}");
        }
        let nodal = read_json(&dir.join("t").join(key).join("nodal.json"));
        assert_eq!(
            nodal.as_array().expect("nodal.json is an array").len(),
            mesh.nodes.len()
        );
        let export = read_json(&dir.join("t").join(key).join("export.json"));
        assert_eq!(export["version"], 1);
        assert_eq!(export["run"], id.as_str());
        assert_eq!(export["upstream"], serde_json::json!([mesh_run.as_str()]));
    }
}

/// The `T_K` of every node of the run's `nodal.json` at `rel` (`t/<key>/nodal.json`, or `nodal.json`).
fn nodal_t(dir: &Path, rel: &str) -> Vec<f64> {
    let text = std::fs::read_to_string(dir.join(rel).join("nodal.json")).expect("nodal.json");
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("\"T_K\": "))
        .map(|v| v.trim_end_matches(',').parse().expect("T_K"))
        .collect()
}

const BAR_L_M: f64 = 0.1;
const BAR_K: f64 = 167.0;
const BAR_RHO: f64 = 2330.0;
const BAR_CP: f64 = 700.0;

/// Carslaw and Jaeger 1959 section 3.3: a slab of length `BAR_L_M`, initially at `t0`, its z = 0 face held at
/// `t1` and its z = L face insulated, at the insulated end and time `t` (s), 400 terms.
fn slab_end(t0: f64, t1: f64, t: f64) -> f64 {
    let alpha = BAR_K / (BAR_RHO * BAR_CP);
    let sum: f64 = (0..400)
        .map(|n| {
            let m = (2 * n + 1) as f64 * std::f64::consts::PI / (2.0 * BAR_L_M);
            let sign = if n % 2 == 0 { 1.0 } else { -1.0 };
            4.0 / ((2 * n + 1) as f64 * std::f64::consts::PI) * sign * (-alpha * m * m * t).exp()
        })
        .sum();
    t1 - (t1 - t0) * sum
}

/// The mean temperature of the nodes on the insulated end (z = 100 mm).
fn insulated_end(mesh: &VolumeMesh, field: &[f64]) -> f64 {
    let ends: Vec<f64> = mesh
        .nodes
        .iter()
        .zip(field)
        .filter(|(p, _)| (p.z.value() - 100.0).abs() <= COINCIDENT.length().value())
        .map(|(_, t)| *t)
        .collect();
    assert!(!ends.is_empty(), "the z = 100 mm end has nodes");
    ends.iter().sum::<f64>() / ends.len() as f64
}

/// The bar's z = 0 face stepped from 300 K to 400 K, the other faces insulated, run at `dt` with outputs at
/// `times`; the insulated end's mean temperature at each time.
fn end_series(
    (mesh, mesh_run, runs): &(VolumeMesh, RunId, PathBuf),
    dt: f64,
    times: &[f64],
) -> Vec<f64> {
    let mut req = Request::new();
    req.dt = dt;
    req.times = times.to_vec();
    let id = req.run(mesh, mesh_run, runs).expect("transient run");
    let dir = runs.join(id.as_str());
    times
        .iter()
        .map(|t| insulated_end(mesh, &nodal_t(&dir, &format!("t/{t}"))))
        .collect()
}

/// Given the bar with z = 0 stepped by 100 K; when it runs at dt = 1 s and 0.5 s; then the Richardson value
/// `2 T_{dt/2} - T_dt` at the insulated end at 40 s is within `TRANSIENT_SLAB_T` of the 400-term series.
#[test]
fn bar_matches_the_slab_series_after_richardson() {
    let bar = bar("transient_slab_series");
    let times = [10.0, 20.0, 30.0, 40.0];
    let coarse = end_series(&bar, 1.0, &times);
    let fine = end_series(&bar, 0.5, &times);
    println!("t (s)   T(dt=1)     T(dt=0.5)   series");
    for (i, t) in times.iter().enumerate() {
        println!(
            "{t:5}   {:.5}   {:.5}   {:.5}",
            coarse[i],
            fine[i],
            slab_end(300.0, 400.0, *t)
        );
    }
    let richardson = 2.0 * fine[3] - coarse[3];
    let series = slab_end(300.0, 400.0, 40.0);
    let tol = TRANSIENT_SLAB_T.kelvin().value();
    println!(
        "Richardson {richardson:.5} K, series {series:.5} K, residual {:.5} K beside {tol} K",
        (richardson - series).abs()
    );
    assert!(
        (richardson - series).abs() <= tol,
        "Richardson {richardson} vs series {series} within {tol}"
    );
}

/// Given the bar run at dt = 4, 2 and 1 s; when the insulated end at 40 s is compared; then the ratio of
/// successive differences is inside `TRANSIENT_ORDER_RATIO` (first order in dt) and each difference is at
/// least 100 times the 1e-4 K print resolution of CalculiX's `job.dat` (`nodal.json` is full precision).
#[test]
fn error_is_first_order_in_dt() {
    let bar = bar("transient_first_order");
    let t: Vec<f64> = [4.0, 2.0, 1.0]
        .iter()
        .map(|&dt| end_series(&bar, dt, &[40.0])[0])
        .collect();
    let (d1, d2) = (t[0] - t[1], t[1] - t[2]);
    let ratio = d1 / d2;
    let (lo, hi) = TRANSIENT_ORDER_RATIO;
    let signal = TRANSIENT_ORDER_SIGNAL_T.kelvin().value();
    println!(
        "T = {t:?}, differences {d1:e}, {d2:e}, ratio {ratio} in ({}, {})",
        lo.value(),
        hi.value()
    );
    assert!(
        d1.abs() >= signal && d2.abs() >= signal,
        "differences {d1}, {d2} too small to be signal"
    );
    assert!(
        ratio > lo.value() && ratio < hi.value(),
        "ratio {ratio} outside ({}, {})",
        lo.value(),
        hi.value()
    );
}

/// Given the bar with z = 0 fixed, a film on one face and a source; when it runs 30 slowest time constants at
/// dt <= tau/10; then every node is within `TRANSIENT_STEADY_T` of `run_steady_on_mesh`'s `nodal.json`.
#[test]
fn long_time_limit_equals_thermal_steady() {
    let (mesh, mesh_run, runs) = bar("transient_steady_limit");
    let mut req = Request::new();
    req.q = 1e5;
    req.convection = vec![Convection {
        face: mesh.boundary.keys().next().expect("a boundary tag").clone(),
        h: HeatTransferCoeff::new(25.0),
        ambient: Temperature::new(293.0),
    }];
    // The slowest time constant of the bar with z = 0 fixed: 4 rho cp L^2 / (pi^2 k).
    let tau = 4.0 * BAR_RHO * BAR_CP * BAR_L_M * BAR_L_M / (std::f64::consts::PI.powi(2) * BAR_K);
    let dt = 3.0;
    assert!(dt <= tau / 10.0, "dt {dt} s over tau/10 = {} s", tau / 10.0);
    let steps = (30.0 * tau / dt).ceil();
    let t_end = steps * dt;
    req.dt = dt;
    req.times = vec![t_end];
    let id = req.run(&mesh, &mesh_run, &runs).expect("transient run");
    let steady = run_steady_on_mesh(
        &mesh,
        &mesh_run,
        &req.fixed,
        &req.convection,
        &req.k,
        HeatGeneration::new(req.q),
        &runs,
    )
    .expect("steady run");
    let got = nodal_t(&runs.join(id.as_str()), &format!("t/{t_end}"));
    let want = nodal_t(&runs.join(steady.as_str()), "");
    assert_eq!(got.len(), want.len());
    let tol = TRANSIENT_STEADY_T.kelvin().value();
    let worst = got
        .iter()
        .zip(&want)
        .map(|(g, w)| (g - w).abs())
        .fold(0.0, f64::max);
    println!(
        "tau {tau:.2} s, {steps} steps to {t_end} s; largest gap to thermal_steady {worst:e} K beside {tol:e} K"
    );
    assert!(worst <= tol, "gap {worst} K over {tol} K");
}

/// Spec E5-06 item 7 (one source): the run's `export_series.json` has the run's output times, and on every
/// face each time's `T_K_series[i]` is that time's `t/<key>/export.json` `T_K`.
///
/// oracle: property spec E5-06 item 7 (the series is the per-time exports gathered, with no second source).
#[test]
fn the_series_export_holds_every_output_time() {
    let (mesh, mesh_run, runs) = bar("transient_series_export");
    let id = Request::new().run(&mesh, &mesh_run, &runs).expect("run");
    let dir = runs.join(id.as_str());
    let times = read_json(&dir.join("times.json"));
    let series = read_json(&dir.join("export_series.json"));
    assert_eq!(series["times_s"], times["times_s"]);
    assert_eq!(series["run"], id.as_str());
    let faces = series["faces"].as_object().expect("faces");
    assert!(!faces.is_empty());
    for (tag, face) in faces {
        let got = face["T_K_series"].as_array().expect("T_K_series");
        assert_eq!(got.len(), 2, "{tag}");
        for (i, key) in times["keys"].as_array().expect("keys").iter().enumerate() {
            let key = key.as_str().expect("key");
            let export = read_json(&dir.join("t").join(key).join("export.json"));
            assert_eq!(got[i], export["faces"][tag]["T_K"], "{tag} at t = {key}");
        }
    }
}
