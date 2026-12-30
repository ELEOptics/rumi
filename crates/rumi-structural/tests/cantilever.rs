//! O1 (plan #472): a Tet10 bar clamped at z = 0 and loaded by a uniform lateral body force (−ρ|g|, 0, 0)
//! bends as Timoshenko's cantilever, through the product API chained mesh → thermal → structural.
//!
//! oracle: closed-form Timoshenko beam, a cantilever under a uniform load w: tip deflection
//! wL⁴/(8EI) + wL²/(2κGA) (Timoshenko and Gere, *Mechanics of Materials*), with w = ρ|g|·A, I = h⁴/12,
//! G = E/2 (ν = 0) and κ = 10(1 + ν)/(12 + 11ν) = 5/6 for a rectangle (Cowper 1966, *J. Appl. Mech.* 33).

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{BodyForce, Conductivity, Cte, HeatGeneration, Length, Ratio, Stress, Temperature};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, run_static};
use rumi_thermal::{ElementOrder, MeshSpec};

use common::{read_json, upstream_of};

/// The mean u_x, in mm, of every node of `nodal.json` on z = `length_mm`, of the bar meshed to `spec`.
fn tip_ux_mm(spec: &MeshSpec, length_mm: f64, runs_root: &Path) -> f64 {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let t0 = 293.15;
    // Aluminium-like E (Pa) and ρ|g| (N/m³: 2700 kg/m³ × 9.81 m/s²); ν = 0.
    let (e, alpha, rho_g) = (69e9, 2.3e-5, 2700.0 * 9.81);
    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };
    // Uniform T0, equal to t_ref: no thermal strain.
    let t = Temperature::new(t0);
    let thermal = rumi_thermal::run_steady_meshed(
        &step,
        spec,
        &[(plane(Axis::Z, 0.0), t), (plane(Axis::Z, length_mm), t)],
        &[],
        &BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(1.0))]),
        HeatGeneration::default(),
        runs_root,
    )
    .expect("thermal run");
    // The clamp: rollers x, y and z on the plane z = 0.
    let clamp = [
        (plane(Axis::Z, 0.0), Axis::X),
        (plane(Axis::Z, 0.0), Axis::Y),
        (plane(Axis::Z, 0.0), Axis::Z),
    ];
    let run = run_static(
        &thermal,
        &rumi_structural::StaticInput {
            t_ref: Temperature::new(t0),
            materials: &BTreeMap::from([(
                "gmsh:1".to_string(),
                ElasticMaterial {
                    e: Stress::new(e),
                    nu: Ratio::new(0.0),
                    alpha: Cte::new(alpha),
                },
            )]),
            body_force: [
                BodyForce::new(-rho_g),
                BodyForce::new(0.0),
                BodyForce::new(0.0),
            ],
            rollers: &clamp,
            mounts: &[],
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        runs_root,
    )
    .expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());
    // Provenance: this run's one upstream is the thermal run.
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());
    let nodal = read_json(&dir.join("nodal.json"));
    let tip: Vec<f64> = nodal
        .as_array()
        .expect("nodal.json is an array")
        .iter()
        .filter(|n| {
            (n["xyz_mm"][2].as_f64().expect("xyz_mm") - length_mm).abs()
                <= COINCIDENT.length().value()
        })
        .map(|n| n["u_mm"][0].as_f64().expect("u_mm"))
        .collect();
    assert!(!tip.is_empty(), "nodes on z = {length_mm} mm");
    tip.iter().sum::<f64>() / tip.len() as f64
}

#[test]
fn tet10_cantilever_under_self_weight() {
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cantilever");
    let _ = std::fs::remove_dir_all(&runs_root);
    let size = Length::new(2.5);
    let (e, rho_g) = (69e9, 2700.0 * 9.81);
    // 10 x 10 x 100 mm bar (fixtures/README.md), in m.
    let (side, length): (f64, f64) = (0.010, 0.100);
    let (area, inertia) = (side * side, side.powi(4) / 12.0);
    let (g, kappa) = (e / 2.0, 5.0 / 6.0);
    let w = rho_g * area;
    let bending = w * length.powi(4) / (8.0 * e * inertia);
    let shear = w * length * length / (2.0 * kappa * g * area);
    let want_mm = -Length::from_m(bending + shear).value();

    let tet10 = tip_ux_mm(
        &MeshSpec {
            size,
            order: ElementOrder::Quadratic,
            boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        },
        Length::from_m(length).value(),
        &runs_root,
    );
    let tet4 = tip_ux_mm(
        &MeshSpec {
            size,
            order: ElementOrder::Linear,
            boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        },
        Length::from_m(length).value(),
        &runs_root,
    );
    println!("tip u_x: Tet10 {tet10:.6e} mm, Timoshenko {want_mm:.6e} mm, Tet4 {tet4:.6e} mm");
    let rel = (tet10 - want_mm).abs() / want_mm.abs();
    assert!(
        rel <= tolerances::CANTILEVER_TIP_REL,
        "Tet10 tip {tet10} mm, closed form {want_mm} mm, relative error {rel}, tolerance {}",
        tolerances::CANTILEVER_TIP_REL
    );
}
