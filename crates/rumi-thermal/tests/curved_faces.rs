//! Roadmap row `loads-by-face`, beyond its approved oracles (own closed forms): the loads by face name on
//! curved faces. A fixed temperature on the mirror blank's cylindrical rim, and a flux and a power on the
//! sphere's one face.
//!
//! oracle: closed-form (1) a disc of radius a with a uniform source q, its rim held at T0 and its flat
//! faces insulated: T − T0 = q (a² − r²) / (4k), the radial solution of k (1/r)(r T′)′ = −q (Incropera
//! and DeWitt, *Fundamentals of Heat and Mass Transfer*, §3.5, the solid cylinder with generation).
//! (2) A body with no source, a flux q″ into its whole surface and a film h to T∞ on the same surface is
//! uniform at T∞ + q″ / h: the uniform field carries no conduction and balances the two at every point,
//! on the faceted mesh as on the sphere (the flux's and the film's consistent loads are the same
//! integral over each triangle, times q″ and h (T − T∞)). (3) The same with a power P in place of the
//! flux: uniform at T∞ + P / (h A), A = 4πR².

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use rumi_core::{
    Conductivity, HeatFlow, HeatFlux, HeatGeneration, HeatTransferCoeff, Length, Temperature,
};
use rumi_thermal::{
    Convection, ElementOrder, ExportDetail, Flux, MeshSpec, Power, SteadyLoads,
    run_steady_meshed_exporting,
};

use common::read_json;

fn fixture(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(path)
}

fn tet4(size_mm: f64) -> MeshSpec {
    MeshSpec {
        size: Length::new(size_mm),
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    }
}

fn fresh(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    root
}

#[test]
fn rim_held_by_name_gives_the_disc_with_a_source() {
    // The mirror blank (`fixtures/mirror/README.md`): a = 100 mm, 10 mm thick, axis z through the origin,
    // its rim the four faces `mirror:rim0..3`, one region `mirror`. q in W/m³, k in W/(m·K): a 25 K rise
    // at the centre.
    let runs_root = fresh("curved_faces_rim");
    let (t0, q, k) = (300.0, 1e4, 1.0);
    let a_m = Length::new(100.0).m();
    let rim: Vec<(String, Temperature)> = (0..4)
        .map(|i| (format!("mirror:rim{i}"), Temperature::new(t0)))
        .collect();
    let conductivity = BTreeMap::from([("mirror".to_string(), Conductivity::new(k))]);
    let loads = SteadyLoads {
        fixed: &[],
        fixed_faces: &rim,
        convection: &[],
        flux: &[],
        power: &[],
        k: &conductivity,
        q: HeatGeneration::new(q),
        source: None,
    };
    let run = run_steady_meshed_exporting(
        &fixture("mirror/mirror.step"),
        &tet4(5.0),
        &loads,
        ExportDetail::Faces,
        &runs_root,
    )
    .expect("thermal run");
    let dir = runs_root.join(run.as_str());
    println!("thermal run: {}", dir.display());

    let want = |r: f64| q * (a_m * a_m - r * r) / (4.0 * k);
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let (mut err2, mut ref2, mut peak) = (0.0, 0.0, 0.0_f64);
    for n in nodes {
        let c = |i: usize| Length::new(n["xyz_mm"][i].as_f64().expect("xyz_mm")).m();
        let r = c(0).hypot(c(1));
        let rise = n["T_K"].as_f64().expect("T_K") - t0;
        err2 += (rise - want(r)).powi(2);
        ref2 += want(r).powi(2);
        peak = peak.max(rise);
    }
    let rel = (err2 / ref2).sqrt();
    println!(
        "relative L2 error of the rise: {rel:.3e} (peak {peak:.3} K, want {:.3} K)",
        want(0.0)
    );
    assert!(
        rel <= tolerances::DISC_PROFILE_REL,
        "relative L2 error {rel}, tolerance {}",
        tolerances::DISC_PROFILE_REL
    );

    // The rim's four tags, and only they, are in reactions.json; every rim node is at T0 exactly.
    let reactions = read_json(&dir.join("reactions.json"));
    let tags: Vec<&String> = reactions.as_object().expect("an object").keys().collect();
    assert_eq!(tags, rim.iter().map(|(name, _)| name).collect::<Vec<_>>());
    let fields = read_json(&dir.join("fields.json"));
    for (name, _) in &rim {
        let held = fields[name.as_str()]["T_K"].as_array().expect("T_K");
        assert!(!held.is_empty());
        assert!(held.iter().all(|t| t.as_f64() == Some(t0)), "{name} at T0");
    }
}

/// The sphere at a 1 mm mesh with the film `h` to `t_inf` on `sphere:outer` and `flux` or `power` on it.
/// Returns the run's directory.
fn sphere(
    runs_root: &Path,
    h: f64,
    t_inf: f64,
    flux: Option<HeatFlux>,
    power: Option<HeatFlow>,
) -> PathBuf {
    let face = "sphere:outer".to_string();
    let film = [Convection {
        face: face.clone(),
        h: HeatTransferCoeff::new(h),
        ambient: Temperature::new(t_inf),
    }];
    let flux: Vec<Flux> = flux
        .map(|q| Flux {
            face: face.clone(),
            q,
        })
        .into_iter()
        .collect();
    let power: Vec<Power> = power
        .map(|p| Power {
            face: face.clone(),
            p,
        })
        .into_iter()
        .collect();
    let k = BTreeMap::from([("sphere".to_string(), Conductivity::new(1.0))]);
    let loads = SteadyLoads {
        fixed: &[],
        fixed_faces: &[],
        convection: &film,
        flux: &flux,
        power: &power,
        k: &k,
        q: HeatGeneration::default(),
        source: None,
    };
    let run = run_steady_meshed_exporting(
        &fixture("step/sphere.step"),
        &tet4(1.0),
        &loads,
        ExportDetail::Faces,
        runs_root,
    )
    .expect("thermal run");
    runs_root.join(run.as_str())
}

/// The least and greatest nodal temperature of the run in `dir`, in K.
fn span(dir: &Path) -> (f64, f64) {
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    nodes
        .iter()
        .map(|n| n["T_K"].as_f64().expect("T_K"))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), t| {
            (lo.min(t), hi.max(t))
        })
}

#[test]
fn flux_and_film_on_the_sphere_give_a_uniform_rise() {
    // h in W/(m²·K), q″ in W/m²: a 5 K rise, T∞ + q″ / h, at every node. Exact on the mesh, so
    // `TEMPERATURE_K` carries over: round-off only, and the film on the whole surface conditions the
    // system better than the O1 bar's two held ends (lowest mode h A / C against k A / (L C): the film's
    // 100 W/(m²·K) is the conductance of 10 mm of this k = 1 W/(m·K), the sphere's own radius).
    let runs_root = fresh("curved_faces_flux");
    let (h, t_inf, q_flux) = (100.0, 300.0, 500.0);
    let dir = sphere(&runs_root, h, t_inf, Some(HeatFlux::new(q_flux)), None);
    println!("thermal run: {}", dir.display());
    let want = t_inf + q_flux / h;
    let (lo, hi) = span(&dir);
    println!("T from {lo:.9} K to {hi:.9} K, want {want} K");
    assert!((lo - want).abs() <= tolerances::TEMPERATURE_K, "{lo} K");
    assert!((hi - want).abs() <= tolerances::TEMPERATURE_K, "{hi} K");
    // The face's entry in reactions.json is the flux's heat plus the film's, which take each other out.
    let reactions = read_json(&dir.join("reactions.json"));
    let net = reactions["sphere:outer"].as_f64().expect("sphere:outer");
    let heat = q_flux * 4.0 * PI * Length::new(10.0).m().powi(2);
    println!("net heat flow through sphere:outer: {net:.3e} W of {heat:.4} W put in");
    assert!(net.abs() <= tolerances::HEAT_FLOW_REL * heat, "{net} W");
}

#[test]
fn power_and_film_on_the_sphere_give_p_over_h_a() {
    // P in W over A = 4πR² = 1.2566e-3 m²: a 0.796 K rise.
    let runs_root = fresh("curved_faces_power");
    let (h, t_inf, p) = (100.0, 300.0, 0.1);
    let dir = sphere(&runs_root, h, t_inf, None, Some(HeatFlow::new(p)));
    println!("thermal run: {}", dir.display());
    let (lo, hi) = span(&dir);
    // Uniform on the mesh, as the flux: the power is the flux P / A_mesh.
    assert!(
        hi - lo <= tolerances::TEMPERATURE_K,
        "T from {lo} K to {hi} K"
    );
    let want = p / (h * 4.0 * PI * Length::new(10.0).m().powi(2));
    let rise = 0.5 * (lo + hi) - t_inf;
    let rel = (rise - want).abs() / want;
    println!("rise {rise:.6} K, want {want:.6} K: relative error {rel:.3e}");
    assert!(
        rel <= tolerances::SPHERE_AREA_REL,
        "rise {rise} K, want {want} K"
    );
    assert!(
        rise >= want,
        "the faceted area is under 4πR², so the rise is over"
    );
}
