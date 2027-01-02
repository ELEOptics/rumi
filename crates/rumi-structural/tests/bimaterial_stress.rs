//! O4 (plan #133): each structural run writes its element stresses, von Mises and principal stresses
//! (`stress.json`). Plan #60 O2's set-up: the O1 fixture (`metal` under `glass`, bonded on z = 30 mm) at a
//! uniform 320 K against t_ref = 300 K, on rollers at the base and on all four sides.
//!
//! oracle: closed-form laterally constrained bimaterial column with ν = 0 (plan #60 O2, the oracle of
//! `bimaterial_column.rs`): ε_zz = αΔT and ε_xx = ε_yy = 0 in each part, so σ_xx = σ_yy = −E·α·ΔT of the
//! part, σ_zz = 0 and no shear; von Mises is then E·α·ΔT and the principal stresses, ascending, are
//! (−EαΔT, −EαΔT, 0). The displacement is piecewise linear with the interface a mesh face, so Tet4's
//! constant element stress reproduces it to round-off.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{BodyForce, Conductivity, Cte, HeatGeneration, Length, Ratio, Stress, Temperature};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, run_static};

use common::{read_json, upstream_of};

#[test]
fn bimaterial_column_stress() {
    // metal 10 x 10 x 30 mm under glass 10 x 10 x 20 mm, touching on z = 30 mm (fixtures/README.md).
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bimaterial_stress");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (t_ref, t) = (300.0, 320.0);
    let dt = t - t_ref;
    let (height, side) = (50.0, 10.0);
    // E in Pa, α in 1/K; ν = 0 for the exact 1D solution.
    let parts = [("metal", 70e9, 23e-6), ("glass", 80e9, 7e-6)];
    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };

    // Uniform 320 K: both ends at the same temperature.
    let hot = Temperature::new(t);
    let k: BTreeMap<String, Conductivity> = parts
        .iter()
        .map(|(name, _, _)| (name.to_string(), Conductivity::new(1.0)))
        .collect();
    let thermal = rumi_thermal::run_steady_from_step(
        &step,
        Length::new(5.0),
        &[(plane(Axis::Z, 0.0), hot), (plane(Axis::Z, height), hot)],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");

    let materials: BTreeMap<String, ElasticMaterial> = parts
        .iter()
        .map(|&(name, e, alpha)| {
            (
                name.to_string(),
                ElasticMaterial {
                    e: Stress::new(e),
                    nu: Ratio::new(0.0),
                    alpha: Cte::new(alpha),
                },
            )
        })
        .collect();
    // Rollers on the base (u_z) and on all four sides (u_x, u_y): lateral expansion is held.
    let run = run_static(
        &thermal,
        &rumi_structural::StaticInput {
            t_ref: Temperature::new(t_ref),
            materials: &materials,
            body_force: [BodyForce::default(); 3],
            rollers: &[
                (plane(Axis::Z, 0.0), Axis::Z),
                (plane(Axis::X, 0.0), Axis::X),
                (plane(Axis::X, side), Axis::X),
                (plane(Axis::Y, 0.0), Axis::Y),
                (plane(Axis::Y, side), Axis::Y),
            ],
            mounts: &[],
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());
    // stress.json belongs to this run, whose one upstream is the thermal run.
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());

    // Per region, E·α·ΔT in Pa: the closed form's lateral compression.
    let s: BTreeMap<&str, f64> = parts
        .iter()
        .map(|&(name, e, alpha)| (name, e * alpha * dt))
        .collect();
    // Per region: tets seen, and max |deviation| / EαΔT of σ, von Mises and the principal stresses.
    let mut dev: BTreeMap<&str, (usize, f64, f64, f64)> =
        s.keys().map(|&name| (name, (0, 0.0, 0.0, 0.0))).collect();

    let stress = read_json(&dir.join("stress.json"));
    let tets = stress.as_array().expect("stress.json is an array");
    assert!(!tets.is_empty(), "stress.json has tets");
    for (i, tet) in tets.iter().enumerate() {
        assert_eq!(tet["id"], i, "stress.json is in tet id order");
        let region = tet["region"].as_str().expect("region");
        let s = *s
            .get(region)
            .unwrap_or_else(|| panic!("tet {i}: region {region} is not metal or glass"));
        let values = |key: &str, len: usize| -> Vec<f64> {
            let a = tet[key]
                .as_array()
                .unwrap_or_else(|| panic!("tet {i}: {key}"));
            assert_eq!(a.len(), len, "tet {i}: {key} has {len} values");
            a.iter()
                .map(|v| v.as_f64().unwrap_or_else(|| panic!("tet {i}: {key}")))
                .collect()
        };
        let check = |what: &str, got: &[f64], want: &[f64]| -> f64 {
            let mut worst: f64 = 0.0;
            for (k, (g, w)) in got.iter().zip(want).enumerate() {
                let rel = (g - w).abs() / s;
                worst = worst.max(rel);
                assert!(
                    rel <= tolerances::STRESS_REL,
                    "tet {i} ({region}) {what}[{k}]: {g} Pa, want {w} Pa"
                );
            }
            worst
        };
        // Voigt [xx, yy, zz, xy, yz, zx], as rumi-fem's elastic.rs.
        let sigma = check(
            "sigma_Pa",
            &values("sigma_Pa", 6),
            &[-s, -s, 0.0, 0.0, 0.0, 0.0],
        );
        let vm = tet["von_mises_Pa"]
            .as_f64()
            .unwrap_or_else(|| panic!("tet {i}: von_mises_Pa"));
        let vm = check("von_mises_Pa", &[vm], &[s]);
        let principal = check("principal_Pa", &values("principal_Pa", 3), &[-s, -s, 0.0]);
        let d = dev.get_mut(region).expect("region");
        d.0 += 1;
        d.1 = d.1.max(sigma);
        d.2 = d.2.max(vm);
        d.3 = d.3.max(principal);
    }
    for (region, (n, sigma, vm, principal)) in &dev {
        assert!(*n > 0, "no tet in {region}");
        println!(
            "{region}: {n} tets, E·α·ΔT = {:e} Pa, max deviation / E·α·ΔT: sigma {sigma:e}, \
             von Mises {vm:e}, principal {principal:e}",
            s[region]
        );
    }
}
