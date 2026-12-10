//! Roadmap row `loads-by-face`, beyond its approved oracles (own closed forms): gravity with a density per
//! region and a pressure on a named face, on the two-part column of `two_slab.step` (`metal`
//! 10 × 10 × 30 mm under `glass` 10 × 10 × 20 mm, bonded on z = 30 mm), ν = 0, standing on a z roller at
//! its base with x and y rollers on two sides, at a uniform temperature. Tet4 at 5 mm.
//!
//! oracle: closed-form a column under its own weight, ν = 0, each part with its own density: the stress is
//! σ_zz(z) = −g ∫_z^L ρ dz′ and nothing else, so u_z(z) = ∫_0^z σ_zz / E dz′, a parabola in each part:
//! −(g / E_m) ((ρ_m L_m + ρ_g L_g) z − ρ_m z² / 2) in the metal and, above it,
//! u_z(L_m) − (g ρ_g / E_g) (L (z − L_m) − (z² − L_m²) / 2); the base carries the weight g Σ ρ_i V_i. With
//! ν = 0 the 1D solution satisfies the 3D equations and the free sides. closed-form the same column with
//! the pressure p on `glass:top` and no weight: σ_zz = −p in both parts, u_z = −p z / E_m in the metal and
//! −p L_m / E_m − p (z − L_m) / E_g above, piecewise linear with its kink on a mesh face, which Tet4 holds
//! to round-off; the base carries p A.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::{
    Acceleration, BodyForce, Conductivity, Cte, Density, Error, HeatGeneration, Length, Ratio,
    Stress, Temperature,
};
use rumi_mesh::FullExport;
use rumi_structural::{
    Axis, ElasticMaterial, ExportDetail, FacePlane, Gravity, Pressure, RunId, StaticInput,
    StaticOptions, run_static,
};

use common::{read_json, upstream_of};

/// The parts, in mm, and the section, in m².
const L_M: f64 = 30.0;
const L_G: f64 = 20.0;
const AREA_M2: f64 = 1e-4;
/// E in Pa and ρ in kg/m³ of each part; ν = 0.
const E_M: f64 = 70e9;
const E_G: f64 = 80e9;
const RHO_M: f64 = 2700.0;
const RHO_G: f64 = 2200.0;
/// m/s², along −z.
const G: f64 = 9.81;
const T: f64 = 300.0;

fn plane(axis: Axis, at: f64) -> FacePlane {
    FacePlane {
        axis,
        at: Length::new(at),
    }
}

fn fresh(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    root
}

/// The column's thermal run at a uniform `T`, under `runs_root`.
fn thermal(runs_root: &Path) -> RunId {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let t = Temperature::new(T);
    let k: BTreeMap<String, Conductivity> = [
        ("metal".to_string(), Conductivity::new(1.0)),
        ("glass".to_string(), Conductivity::new(1.0)),
    ]
    .into();
    rumi_thermal::run_steady_from_step(
        &step,
        Length::new(5.0),
        &[(plane(Axis::Z, 0.0), t), (plane(Axis::Z, L_M + L_G), t)],
        &k,
        HeatGeneration::default(),
        runs_root,
    )
    .expect("thermal run")
}

fn materials() -> BTreeMap<String, ElasticMaterial> {
    let material = |e: f64| ElasticMaterial {
        e: Stress::new(e),
        nu: Ratio::new(0.0),
        alpha: Cte::new(0.0),
    };
    [
        ("metal".to_string(), material(E_M)),
        ("glass".to_string(), material(E_G)),
    ]
    .into()
}

/// The z roller at the base, then the x and y rollers on the sides through the origin.
fn rollers() -> [(FacePlane, Axis); 3] {
    [
        (plane(Axis::Z, 0.0), Axis::Z),
        (plane(Axis::X, 0.0), Axis::X),
        (plane(Axis::Y, 0.0), Axis::Y),
    ]
}

fn densities() -> BTreeMap<String, Density> {
    [
        ("metal".to_string(), Density::new(RHO_M)),
        ("glass".to_string(), Density::new(RHO_G)),
    ]
    .into()
}

fn down() -> [Acceleration; 3] {
    [
        Acceleration::new(0.0),
        Acceleration::new(0.0),
        Acceleration::new(-G),
    ]
}

/// Asserts the base roller carries `load` N along +z and the three rollers nothing else.
fn assert_base_carries(export: &FullExport, load: f64) {
    assert_eq!(export.reactions.len(), 3, "one per roller");
    let tol = tolerances::REACTION_REL * load;
    for (k, r) in export.reactions.iter().enumerate() {
        for (c, force) in r.force_n.iter().enumerate() {
            let want = if (k, c) == (0, 2) { load } else { 0.0 };
            assert!(
                (force - want).abs() <= tol,
                "roller {k} component {c} carries {force} N, want {want} N"
            );
        }
    }
}

#[test]
fn column_with_a_density_per_region_weighs_on_its_base() {
    let runs_root = fresh("column_loads_gravity");
    let thermal = thermal(&runs_root);
    let (materials, rollers, density) = (materials(), rollers(), densities());
    let input = StaticInput {
        t_ref: Temperature::new(T),
        materials: &materials,
        body_force: [BodyForce::default(); 3],
        rollers: &rollers,
        mounts: &[],
        nodal_stress: false,
    };
    let options = StaticOptions {
        export: ExportDetail::Stress,
        pressure: &[],
        gravity: Some(Gravity {
            g: down(),
            density: &density,
        }),
        ..Default::default()
    };
    let run = run_static(&thermal, &input, &options, &runs_root).expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());
    // Provenance: the structural run's one upstream is the thermal run (ADR-0010).
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());

    // The base carries the weight; the side rollers nothing.
    let export: FullExport =
        serde_json::from_value(read_json(&dir.join("export.json"))).expect("export.json");
    let weight = G * AREA_M2 * (RHO_M * Length::new(L_M).m() + RHO_G * Length::new(L_G).m());
    println!(
        "the base carries {:.12} N; g Σ ρ V = {weight:.12} N",
        export.reactions[0].force_n[2]
    );
    assert_base_carries(&export, weight);

    // u_z against the two parabolas, relative L2 over the nodes; lengths in m.
    let (l_m, l) = (Length::new(L_M).m(), Length::new(L_M + L_G).m());
    let in_metal =
        |z: f64| -(G / E_M) * ((RHO_M * l_m + RHO_G * (l - l_m)) * z - RHO_M * z * z / 2.0);
    let want = |z: f64| {
        if z <= l_m {
            in_metal(z)
        } else {
            in_metal(l_m) - (G * RHO_G / E_G) * (l * (z - l_m) - (z * z - l_m * l_m) / 2.0)
        }
    };
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let (mut err2, mut ref2) = (0.0, 0.0);
    for n in nodes {
        let z = Length::new(n["xyz_mm"][2].as_f64().expect("xyz_mm")).m();
        let u_z = Length::new(n["u_mm"][2].as_f64().expect("u_mm")).m();
        err2 += (u_z - want(z)).powi(2);
        ref2 += want(z).powi(2);
    }
    let rel = (err2 / ref2).sqrt();
    println!(
        "relative L2 error of u_z: {rel:.3e} (the top sinks {:.4e} mm)",
        -want(l) * 1e3
    );
    assert!(
        rel <= tolerances::BIMATERIAL_SAG_REL,
        "relative L2 error {rel}, tolerance {}",
        tolerances::BIMATERIAL_SAG_REL
    );

    // Gravity adds to the uniform body force: half the weight by each is the same base reaction.
    let half: BTreeMap<String, Density> = density
        .iter()
        .map(|(region, rho)| (region.clone(), Density::new(rho.value() / 2.0)))
        .collect();
    // The uniform body force is one value for both parts, so give it the mean density's half weight and
    // the rest by region: Σ (ρ_i / 2) V_i + b V = the weight when b V = the weight / 2.
    let volume_m3 = AREA_M2 * l;
    let both = StaticInput {
        body_force: [
            BodyForce::default(),
            BodyForce::default(),
            BodyForce::new(-weight / 2.0 / volume_m3),
        ],
        ..input
    };
    let options = StaticOptions {
        gravity: Some(Gravity {
            g: down(),
            density: &half,
        }),
        ..options
    };
    let run = run_static(&thermal, &both, &options, &runs_root).expect("structural run");
    let export: FullExport =
        serde_json::from_value(read_json(&runs_root.join(run.as_str()).join("export.json")))
            .expect("export.json");
    assert_base_carries(&export, weight);
}

#[test]
fn column_pressed_on_its_top_is_in_uniaxial_compression() {
    let runs_root = fresh("column_loads_pressure");
    let thermal = thermal(&runs_root);
    let (materials, rollers) = (materials(), rollers());
    // 1 MPa on the 1e-4 m² top: 100 N.
    let p = 1.0e6;
    let input = StaticInput {
        t_ref: Temperature::new(T),
        materials: &materials,
        body_force: [BodyForce::default(); 3],
        rollers: &rollers,
        mounts: &[],
        nodal_stress: false,
    };
    let pressure = [Pressure {
        face: "glass:top".to_string(),
        p: Stress::new(p),
    }];
    let options = StaticOptions {
        export: ExportDetail::Stress,
        pressure: &pressure,
        gravity: None,
        ..Default::default()
    };
    let run = run_static(&thermal, &input, &options, &runs_root).expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());

    let export: FullExport =
        serde_json::from_value(read_json(&dir.join("export.json"))).expect("export.json");
    assert_base_carries(&export, p * AREA_M2);

    // Every node: u = (0, 0, u_z(z)), piecewise linear. `DISPLACEMENT_MM` carries over from the O2
    // bimaterial column: the same mesh and materials' moduli, an exact Tet4 field, and a largest u of
    // 6.8e-4 mm against its 0.017 mm, so round-off sits further below it; the smallest nonzero u_z, a
    // node 1 mm above the base, is 1.4e-5 mm.
    let nodal = read_json(&dir.join("nodal.json"));
    let mut worst: f64 = 0.0;
    for n in nodal.as_array().expect("nodal.json is an array") {
        let z = n["xyz_mm"][2].as_f64().expect("xyz_mm");
        // mm: p / E is a strain, times a length in mm.
        let want_z = if z <= L_M {
            -p / E_M * z
        } else {
            -p / E_M * L_M - p / E_G * (z - L_M)
        };
        for (c, want) in [0.0, 0.0, want_z].into_iter().enumerate() {
            let got = n["u_mm"][c].as_f64().expect("u_mm");
            worst = worst.max((got - want).abs());
            assert!(
                (got - want).abs() <= tolerances::DISPLACEMENT_MM,
                "u[{c}] = {got} mm at z = {z} mm, want {want} mm"
            );
        }
    }
    println!("largest nodal displacement error: {worst:.3e} mm");

    // Every tet: σ_zz = −p and nothing else. `STRESS_REL` carries over with p as the reference stress:
    // σ = D B u with u exact to round-off, as for the thermal stress it was set for.
    let stress = read_json(&dir.join("stress.json"));
    let tets = stress.as_array().expect("stress.json is an array");
    assert!(!tets.is_empty());
    for t in tets {
        for c in 0..6 {
            let got = t["sigma_Pa"][c].as_f64().expect("sigma_Pa");
            let want = if c == 2 { -p } else { 0.0 };
            assert!(
                (got - want).abs() <= tolerances::STRESS_REL * p,
                "tet {}: sigma[{c}] = {got} Pa, want {want} Pa",
                t["id"]
            );
        }
    }

    // A negative pressure pulls: the base roller would have to pull back, so the reaction changes sign.
    let pull = [Pressure {
        face: "glass:top".to_string(),
        p: Stress::new(-p),
    }];
    let options = StaticOptions {
        pressure: &pull,
        ..options
    };
    let run = run_static(&thermal, &input, &options, &runs_root).expect("structural run");
    let export: FullExport =
        serde_json::from_value(read_json(&runs_root.join(run.as_str()).join("export.json")))
            .expect("export.json");
    let pulled = export.reactions[0].force_n[2];
    assert!(
        (pulled + p * AREA_M2).abs() <= tolerances::REACTION_REL * p * AREA_M2,
        "the base carries {pulled} N under a pull"
    );
}

#[test]
fn loads_not_given_are_not_run_inputs_and_bad_ones_are_refused() {
    // oracle: property ADR-0010: a run id is the hash of its inputs, and a pressure or gravity is an
    // input only when given, so the default options are the run with no options and an export detail
    // alone is the run with only that option (ADR-0074). spec the refusals `run_static` documents.
    let runs_root = fresh("column_loads_options");
    let thermal = thermal(&runs_root);
    let (materials, rollers, density) = (materials(), rollers(), densities());
    let input = StaticInput {
        t_ref: Temperature::new(T),
        materials: &materials,
        body_force: [BodyForce::default(); 3],
        rollers: &rollers,
        mounts: &[],
        nodal_stress: false,
    };
    let plain = run_static(
        &thermal,
        &input,
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("structural run");
    let default = run_static(&thermal, &input, &StaticOptions::default(), &runs_root)
        .expect("structural run");
    assert_eq!(default, plain);
    let exporting = run_static(
        &thermal,
        &input,
        &rumi_structural::StaticOptions {
            export: ExportDetail::Stress,
            ..Default::default()
        },
        &runs_root,
    )
    .expect("structural run");
    let stress_only = StaticOptions {
        export: ExportDetail::Stress,
        ..StaticOptions::default()
    };
    let by_opts = run_static(&thermal, &input, &stress_only, &runs_root).expect("structural run");
    assert_eq!(by_opts, exporting);
    assert_ne!(exporting, plain);
    for id in [&plain, &exporting] {
        let manifest = read_json(&runs_root.join(id.as_str()).join("manifest.json"));
        for name in ["pressure", "gravity"] {
            assert!(
                manifest["inputs"].get(name).is_none(),
                "{name} is not an input"
            );
        }
    }

    // Given, each is an input; the order of the pressures is not.
    let press = |face: &str, p: f64| Pressure {
        face: face.to_string(),
        p: Stress::new(p),
    };
    let with = |pressure: &[Pressure], gravity: Option<Gravity>| {
        let options = StaticOptions {
            export: ExportDetail::Faces,
            pressure,
            gravity,
            ..Default::default()
        };
        run_static(&thermal, &input, &options, &runs_root)
    };
    let two = [press("glass:top", 1e5), press("metal:bottom", 2e5)];
    let swapped = [two[1].clone(), two[0].clone()];
    let a = with(&two, None).expect("structural run");
    assert_eq!(with(&swapped, None).expect("structural run"), a);
    assert_ne!(a, plain);
    let manifest = read_json(&runs_root.join(a.as_str()).join("manifest.json"));
    assert!(manifest["inputs"]["pressure"].is_string());
    assert!(manifest["inputs"].get("gravity").is_none());
    let gravity = Gravity {
        g: down(),
        density: &density,
    };
    let weighed = with(&[], Some(gravity)).expect("structural run");
    assert_ne!(weighed, plain);
    let manifest = read_json(&runs_root.join(weighed.as_str()).join("manifest.json"));
    assert!(manifest["inputs"]["gravity"].is_string());
    assert!(manifest["inputs"].get("pressure").is_none());

    // The refusals.
    let refused = |what: &str, r: Result<RunId, Error>| match r {
        Err(Error::Failed { what: got, detail }) if got == what => detail,
        other => panic!("want Error::Failed {{ what: {what:?} }}, got {other:?}"),
    };
    let detail = refused("face selection", with(&[press("glass:lid", 1e5)], None));
    assert!(detail.contains("pressure on glass:lid"), "{detail}");
    assert!(
        detail.contains("glass:top") && detail.contains("metal:bottom"),
        "{detail}"
    );
    let twice = [press("glass:top", 1e5), press("glass:top", 1e5)];
    let detail = refused("face selection", with(&twice, None));
    assert!(
        detail.contains("glass:top has a pressure twice"),
        "{detail}"
    );
    let detail = refused("pressure", with(&[press("glass:top", f64::NAN)], None));
    assert!(detail.contains("glass:top"), "{detail}");

    let mut no_glass = density.clone();
    no_glass.remove("glass");
    let lacking = Gravity {
        g: down(),
        density: &no_glass,
    };
    let detail = refused("material", with(&[], Some(lacking)));
    assert!(
        detail.contains("regions with no density: glass"),
        "{detail}"
    );
    let mut negative = density.clone();
    negative.insert("metal".to_string(), Density::new(-1.0));
    let lighter = Gravity {
        g: down(),
        density: &negative,
    };
    let detail = refused("gravity", with(&[], Some(lighter)));
    assert!(detail.contains("metal"), "{detail}");
    let mut g = down();
    g[0] = Acceleration::new(f64::INFINITY);
    let detail = refused(
        "gravity",
        with(
            &[],
            Some(Gravity {
                g,
                density: &density,
            }),
        ),
    );
    assert!(detail.contains("inf"), "{detail}");
}
