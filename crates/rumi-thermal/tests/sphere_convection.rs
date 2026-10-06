//! O3 (plan #133): a solid sphere with a uniform heat source, cooled by convection on its one face, gives the
//! radial closed form, and the convective face carries all the heat generated out.
//!
//! oracle: closed-form T − T∞ = q·R/(3h) + q·(R² − r²)/(6k), a sphere with uniform generation and a convective
//! surface (Incropera and DeWitt, *Fundamentals of Heat and Mass Transfer*, §3.5, radial systems with
//! generation); property energy balance: in steady state the heat flow into the body through `sphere:outer`
//! is −q·V, which the consistent Galerkin assembly keeps to round-off on the meshed volume, so it differs
//! from −q·(4/3)πR³ only by the faceting's volume deficit.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::path::PathBuf;

use rumi_core::{Conductivity, HeatGeneration, HeatTransferCoeff, Length, Temperature};
use rumi_thermal::{Convection, run_steady_with_convection};
use serde_json::Value;

use common::read_json;

/// Distance from the origin of `xyz_mm`, in m.
fn r_m(xyz: &Value) -> f64 {
    let c = |i: usize| xyz[i].as_f64().expect("xyz_mm is three numbers");
    Length::new((c(0).powi(2) + c(1).powi(2) + c(2).powi(2)).sqrt()).m()
}

#[test]
#[ignore = "#139: run_steady_with_convection does not apply convection yet"]
fn sphere_with_convection() {
    // Solid sphere R = 10 mm at the origin, one face named `sphere:outer` (fixtures/README.md).
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/sphere.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sphere_convection");
    // k in W/(m·K), q in W/m³, h in W/(m²·K), T∞ in K: 3.33 K rise at the surface, 5.00 K at the centre.
    let (k, q, h, t_inf) = (1.0, 1e5, 100.0, 300.0);
    let radius_m = Length::new(10.0).m();

    let run = run_steady_with_convection(
        &step,
        Length::new(1.0),
        &[],
        &[Convection {
            face: "sphere:outer".to_string(),
            h: HeatTransferCoeff::new(h),
            ambient: Temperature::new(t_inf),
        }],
        &BTreeMap::from([("sphere".to_string(), Conductivity::new(k))]),
        HeatGeneration::new(q),
        &runs_root,
    )
    .expect("thermal run");
    let dir = runs_root.join(run.as_str());
    println!("thermal run: {}", dir.display());

    // Relative L2 error over the nodes of T − T∞ against the closed form.
    let want = |r: f64| q * radius_m / (3.0 * h) + q * (radius_m.powi(2) - r * r) / (6.0 * k);
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let (mut err2, mut ref2) = (0.0, 0.0);
    let (mut centre_r, mut centre_t) = (f64::INFINITY, f64::NAN);
    for n in nodes {
        let r = r_m(&n["xyz_mm"]);
        let t = n["T_K"].as_f64().expect("T_K");
        err2 += (t - t_inf - want(r)).powi(2);
        ref2 += want(r).powi(2);
        if r < centre_r {
            (centre_r, centre_t) = (r, t);
        }
    }
    let rel = (err2 / ref2).sqrt();
    let fields = read_json(&dir.join("fields.json"));
    let surface: Vec<f64> = fields["sphere:outer"]["T_K"]
        .as_array()
        .expect("sphere:outer in fields.json")
        .iter()
        .map(|t| t.as_f64().expect("T_K"))
        .collect();
    let surface_t = surface.iter().sum::<f64>() / surface.len() as f64;
    println!("relative L2 error of T − T∞: {rel:.3e}");
    println!(
        "centre T − T∞: {:.3} K (want {:.3} K, node at r = {:.3} mm)",
        centre_t - t_inf,
        want(centre_r),
        centre_r * 1e3
    );
    println!(
        "mean surface T − T∞: {:.3} K (want {:.3} K)",
        surface_t - t_inf,
        want(radius_m)
    );
    assert!(
        rel <= tolerances::SPHERE_PROFILE_REL,
        "relative L2 error {rel}, tolerance {}",
        tolerances::SPHERE_PROFILE_REL
    );

    // Energy balance: the heat flow into the body through the convective face is −q·V, in W.
    let reactions = read_json(&dir.join("reactions.json"));
    let flow = reactions["sphere:outer"]
        .as_f64()
        .expect("sphere:outer in reactions.json");
    let want_flow = -q * 4.0 / 3.0 * PI * radius_m.powi(3);
    println!("heat flow into sphere:outer: {flow:.4} W (want {want_flow:.4} W)");
    assert!(
        (flow - want_flow).abs() <= tolerances::SPHERE_OUTFLOW_REL * want_flow.abs(),
        "Q = {flow} W, want {want_flow} W"
    );
}
