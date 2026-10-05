//! O1 (plan #60): steady conduction through two bonded parts of different materials, `metal` under
//! `glass`, on one conformal Gmsh mesh, with a conductivity per part.
//!
//! oracle: closed-form series conduction through a composite wall (Incropera, *Fundamentals of Heat and
//! Mass Transfer*, ch. 3): T is linear in each part, the interface sits at
//! T_i = (T₀·k_m/L_m + T₁·k_g/L_g)/(k_m/L_m + k_g/L_g), and the heat flow is (T₁ − T₀)·A/(L_m/k_m + L_g/k_g).
//! Exact for Tet4: the solution is piecewise linear and the interface is a mesh face.

mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{Conductivity, Error, HeatGeneration, Length, Temperature};
use rumi_thermal::{Axis, FacePlane, RunId};
use serde_json::Value;

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn z_of(xyz: &Value) -> f64 {
    xyz[2].as_f64().expect("xyz_mm[2] is a number")
}

/// `rumi_thermal::run_steady_from_step` with a conductivity per region, the signature plan #60 names.
/// #67 gives it that signature, replaces this body with the call and unskips the test.
fn run_steady_from_step(
    _step: &Path,
    _mesh_size: Length,
    _fixed: &[(FacePlane, Temperature)],
    _k: &BTreeMap<String, Conductivity>,
    _q: HeatGeneration,
    _runs_root: &Path,
) -> Result<RunId, Error> {
    Err(Error::NotImplemented {
        what: "rumi_thermal::run_steady_from_step with a conductivity per region (#67)",
    })
}

#[test]
#[ignore = "#67: run_steady_from_step takes a conductivity per region in the last M2 item"]
fn series_wall() {
    // metal 10 x 10 x 30 mm under glass 10 x 10 x 20 mm, touching on z = 30 mm (fixtures/README.md).
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("two_slab");
    // k in W/(m·K), lengths in mm, the section A in m².
    let (t0, t1) = (300.0, 320.0);
    let (k_m, k_g) = (200.0, 1.0);
    let (l_m, l_g, area_m2) = (30.0, 20.0, 1e-4);
    let plane = |z: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(k_m)),
        ("glass".to_string(), Conductivity::new(k_g)),
    ]
    .into();

    let run = run_steady_from_step(
        &step,
        Length::new(5.0),
        &[
            (plane(0.0), Temperature::new(t0)),
            (plane(l_m + l_g), Temperature::new(t1)),
        ],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");
    let dir = runs_root.join(run.as_str());
    println!("thermal run: {}", dir.display());

    // Every node: linear in each part, through the interface temperature.
    let (l_m_m, l_g_m) = (Length::new(l_m).m(), Length::new(l_g).m());
    let (g_m, g_g) = (k_m / l_m_m, k_g / l_g_m);
    let t_i = (t0 * g_m + t1 * g_g) / (g_m + g_g);
    println!("interface temperature: {t_i} K");
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let mut max_err: f64 = 0.0;
    for n in nodes {
        let z = z_of(&n["xyz_mm"]);
        let t = n["T_K"].as_f64().expect("T_K");
        let want = if z <= l_m {
            t0 + (t_i - t0) * z / l_m
        } else {
            t_i + (t1 - t_i) * (z - l_m) / l_g
        };
        max_err = max_err.max((t - want).abs());
        assert!(
            (t - want).abs() <= tolerances::SERIES_WALL_TEMPERATURE_K,
            "node {} at z = {z} mm: T = {t} K, want {want} K",
            n["id"]
        );
    }
    println!("max nodal error: {max_err:e} K");

    // End reactions: ±(T₁ − T₀)·A/(L_m/k_m + L_g/k_g), in W, opposite in sign.
    let tol = COINCIDENT.length().value();
    let fields = read_json(&dir.join("fields.json"));
    let fields = fields.as_object().expect("fields.json is an object");
    let tag_at = |z: f64| {
        fields
            .iter()
            .find(|(_, f)| {
                let xyz = f["xyz_mm"].as_array().expect("xyz_mm");
                !xyz.is_empty() && xyz.iter().all(|p| (z_of(p) - z).abs() <= tol)
            })
            .map(|(tag, _)| tag.clone())
            .unwrap_or_else(|| panic!("a tag on z = {z} mm: {:?}", fields.keys()))
    };
    let reactions = read_json(&dir.join("reactions.json"));
    let reaction = |z: f64| {
        let tag = tag_at(z);
        reactions[tag.as_str()]
            .as_f64()
            .unwrap_or_else(|| panic!("heat flow at {tag}"))
    };
    let (q0, q1) = (reaction(0.0), reaction(l_m + l_g));
    let want_q = (t1 - t0) * area_m2 / (l_m_m / k_m + l_g_m / k_g);
    for (z, q) in [(0.0, q0), (l_m + l_g, q1)] {
        assert!(
            (q.abs() - want_q).abs() <= tolerances::SERIES_WALL_HEAT_FLOW_REL * want_q,
            "Q at z = {z} mm = {q} W, want ±{want_q} W"
        );
    }
    assert!(
        q0 * q1 < 0.0,
        "end reactions {q0} W and {q1} W have one sign"
    );
}
