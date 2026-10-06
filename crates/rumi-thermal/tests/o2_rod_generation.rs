//! O2 (plan #25): a uniform heat source in the bar, both ends at 300 K and the sides insulated, gives the
//! 1D parabola through the product API, and each end carries half the heat generated.
//!
//! oracle: closed-form T − 300 K = q·z·(L − z)/(2k); each end's reaction −q·A·L/2 (exact for Galerkin:
//! the test function z/L is in the FE space, so the end flux is exact).

mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{Conductivity, HeatGeneration, Length, Temperature};
use rumi_thermal::{Axis, FacePlane, run_steady_from_step};
use serde_json::Value;

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn z_of(xyz: &Value) -> f64 {
    xyz[2].as_f64().expect("xyz_mm[2] is a number")
}

#[test]
fn rod_parabolic_profile() {
    // Box 10 x 10 x 100 mm at the origin (fixtures/README.md).
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("o2_rod_generation");
    // q in W/m³, k in W/(m·K), the section A in m², lengths in mm: a 12.5 K peak rise.
    let (t0, length_mm, area_m2) = (300.0, 100.0, 1e-4);
    let (q, k) = (1e5, 10.0);
    let plane = |z: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };

    let run = run_steady_from_step(
        &step,
        Length::new(5.0),
        &[
            (plane(0.0), Temperature::new(t0)),
            (plane(length_mm), Temperature::new(t0)),
        ],
        &BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(k))]),
        HeatGeneration::new(q),
        &runs_root,
    )
    .expect("thermal run");
    let dir = runs_root.join(run.as_str());
    println!("thermal run: {}", dir.display());
    assert!(
        dir.join("result.vtk").is_file(),
        "result.vtk in {}",
        dir.display()
    );

    // Relative L2 error over the nodes of T − 300 K against q·z·(L − z)/(2k), z and L in m.
    let length_m = Length::new(length_mm).m();
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let (mut err2, mut ref2) = (0.0, 0.0);
    for n in nodes {
        let z = Length::new(z_of(&n["xyz_mm"])).m();
        let rise = n["T_K"].as_f64().expect("T_K") - t0;
        let want = q * z * (length_m - z) / (2.0 * k);
        err2 += (rise - want).powi(2);
        ref2 += want * want;
    }
    let rel = (err2 / ref2).sqrt();
    println!("relative L2 error of the rise: {rel:.3e}");
    assert!(
        rel <= tolerances::ROD_PROFILE_REL,
        "relative L2 error {rel}, tolerance {}",
        tolerances::ROD_PROFILE_REL
    );

    // Each end: the heat flow into the body is −q·A·L/2, in W.
    let tol = COINCIDENT.length().value();
    let fields = read_json(&dir.join("fields.json"));
    let fields = fields.as_object().expect("fields.json is an object");
    let tag_at = |z0: f64| {
        fields
            .iter()
            .find(|(_, f)| {
                let xyz = f["xyz_mm"].as_array().expect("xyz_mm");
                !xyz.is_empty() && xyz.iter().all(|p| (z_of(p) - z0).abs() <= tol)
            })
            .map(|(tag, _)| tag.clone())
            .unwrap_or_else(|| panic!("a tag on z = {z0} mm"))
    };
    let reactions = read_json(&dir.join("reactions.json"));
    let want_q = -q * area_m2 * length_m / 2.0;
    for z0 in [0.0, length_mm] {
        let r = reactions[tag_at(z0).as_str()]
            .as_f64()
            .unwrap_or_else(|| panic!("heat flow at z = {z0} mm"));
        assert!(
            (r - want_q).abs() <= tolerances::HEAT_FLOW_REL * want_q.abs(),
            "z = {z0} mm: Q = {r} W, want {want_q} W"
        );
    }
}
