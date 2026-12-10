//! O6 (plan #186): a structural run can write nodal stresses averaged per region, never across a bonded
//! interface (`stress_nodal.json`). Plan #133 O4's set-up: the O1 fixture (`metal` under `glass`, bonded on
//! z = 30 mm) at a uniform 320 K against t_ref = 300 K, ν = 0, on rollers at the base and on all four sides,
//! with `nodal_stress: true`; and the same run with `nodal_stress: false`, which writes no
//! `stress_nodal.json`.
//!
//! oracle: closed-form laterally constrained bimaterial column with ν = 0 (plan #133 O4, the oracle of
//! `bimaterial_stress.rs`): σ_xx = σ_yy = −E·α·ΔT of the part, σ_zz = 0 and no shear, uniform in each
//! region, so the per-region average at every node is the same; von Mises is E·α·ΔT and the principal
//! stresses, ascending, are (−EαΔT, −EαΔT, 0). A node on the interface belongs to both regions and has each
//! region's value there; a mean across the interface would be neither.

mod common;
mod tolerances;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{BodyForce, Conductivity, Cte, HeatGeneration, Length, Ratio, Stress, Temperature};
use rumi_structural::{Axis, ElasticMaterial, FacePlane, StaticInput, run_static};

use common::{read_json, upstream_of};

#[test]
fn nodal_stress_per_region() {
    // metal 10 x 10 x 30 mm under glass 10 x 10 x 20 mm, touching on z = 30 mm (fixtures/README.md).
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step");
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("nodal_stress");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (t_ref, t) = (300.0, 320.0);
    let dt = t - t_ref;
    let (height, side, interface_z) = (50.0, 10.0, 30.0);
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
    let rollers = [
        (plane(Axis::Z, 0.0), Axis::Z),
        (plane(Axis::X, 0.0), Axis::X),
        (plane(Axis::X, side), Axis::X),
        (plane(Axis::Y, 0.0), Axis::Y),
        (plane(Axis::Y, side), Axis::Y),
    ];
    let input = |nodal_stress| StaticInput {
        t_ref: Temperature::new(t_ref),
        materials: &materials,
        body_force: [BodyForce::default(); 3],
        rollers: &rollers,
        mounts: &[],
        nodal_stress,
    };

    let run = run_static(
        &thermal,
        &input(true),
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("structural run");
    let dir = runs_root.join(run.as_str());
    println!("structural run: {}", dir.display());
    // stress_nodal.json belongs to this run, whose one upstream is the thermal run.
    let manifest = read_json(&dir.join("manifest.json"));
    assert_eq!(upstream_of(&manifest), thermal.as_str());

    // Node coordinates by id, from nodal.json.
    let nodal = read_json(&dir.join("nodal.json"));
    let z: BTreeMap<u64, f64> = nodal
        .as_array()
        .expect("nodal.json is an array")
        .iter()
        .map(|n| {
            let id = n["id"].as_u64().expect("node id");
            let z = n["xyz_mm"][2]
                .as_f64()
                .unwrap_or_else(|| panic!("node {id}: xyz_mm"));
            (id, z)
        })
        .collect();
    // The nodes on the bonded interface, within COINCIDENT of z = 30 mm.
    let on_interface: BTreeSet<u64> = z
        .iter()
        .filter(|&(_, &z)| (z - interface_z).abs() <= COINCIDENT.length().value())
        .map(|(&id, _)| id)
        .collect();
    assert!(!on_interface.is_empty(), "no node on z = {interface_z} mm");

    // Per region, E·α·ΔT in Pa: the closed form's lateral compression.
    let s: BTreeMap<&str, f64> = parts
        .iter()
        .map(|&(name, e, alpha)| (name, e * alpha * dt))
        .collect();

    // stress_nodal.json: per region, `nodes` and, in the same order, `sigma_Pa` (Voigt
    // [xx, yy, zz, xy, yz, zx], as stress.json), `von_mises_Pa` and `principal_Pa` ascending.
    let nodal_stress = read_json(&dir.join("stress_nodal.json"));
    let regions = nodal_stress
        .as_object()
        .expect("stress_nodal.json is an object keyed by region");
    assert_eq!(
        regions.keys().map(String::as_str).collect::<BTreeSet<_>>(),
        s.keys().copied().collect::<BTreeSet<_>>(),
        "stress_nodal.json has one entry per region"
    );
    // Per region, node id -> σ_xx, for the interface's two values.
    let mut sigma_xx: BTreeMap<&str, BTreeMap<u64, f64>> = BTreeMap::new();
    for (region, entry) in regions {
        let region = region.as_str();
        let s = s[region];
        let array = |key: &str| -> &Vec<serde_json::Value> {
            entry[key]
                .as_array()
                .unwrap_or_else(|| panic!("{region}: {key} is an array"))
        };
        let nodes: Vec<u64> = array("nodes")
            .iter()
            .map(|n| n.as_u64().unwrap_or_else(|| panic!("{region}: node id")))
            .collect();
        assert!(!nodes.is_empty(), "{region}: no node");
        assert_eq!(
            nodes.iter().collect::<BTreeSet<_>>().len(),
            nodes.len(),
            "{region}: a node appears once"
        );
        for key in ["sigma_Pa", "von_mises_Pa", "principal_Pa"] {
            assert_eq!(
                array(key).len(),
                nodes.len(),
                "{region}: one {key} per node"
            );
        }
        let values = |v: &serde_json::Value, what: &str, len: usize| -> Vec<f64> {
            let a = v
                .as_array()
                .unwrap_or_else(|| panic!("{region}: {what} is an array"));
            assert_eq!(a.len(), len, "{region}: {what} has {len} values");
            a.iter()
                .map(|x| x.as_f64().unwrap_or_else(|| panic!("{region}: {what}")))
                .collect()
        };
        let check = |node: u64, what: &str, got: &[f64], want: &[f64]| {
            for (k, (g, w)) in got.iter().zip(want).enumerate() {
                assert!(
                    (g - w).abs() / s <= tolerances::STRESS_REL,
                    "node {node} ({region}) {what}[{k}]: {g} Pa, want {w} Pa"
                );
            }
        };
        let xx = sigma_xx.entry(region).or_default();
        for (i, &node) in nodes.iter().enumerate() {
            assert!(
                z.contains_key(&node),
                "{region}: node {node} not in nodal.json"
            );
            let sigma = values(&array("sigma_Pa")[i], "sigma_Pa", 6);
            check(node, "sigma_Pa", &sigma, &[-s, -s, 0.0, 0.0, 0.0, 0.0]);
            let vm = array("von_mises_Pa")[i]
                .as_f64()
                .unwrap_or_else(|| panic!("{region}: von_mises_Pa"));
            check(node, "von_mises_Pa", &[vm], &[s]);
            let principal = values(&array("principal_Pa")[i], "principal_Pa", 3);
            check(node, "principal_Pa", &principal, &[-s, -s, 0.0]);
            xx.insert(node, sigma[0]);
        }
    }

    // Every node is in some region; an interface node is in both, each with its region's value.
    let in_metal: BTreeSet<u64> = sigma_xx["metal"].keys().copied().collect();
    let in_glass: BTreeSet<u64> = sigma_xx["glass"].keys().copied().collect();
    assert_eq!(
        in_metal.union(&in_glass).copied().collect::<BTreeSet<_>>(),
        z.keys().copied().collect::<BTreeSet<_>>(),
        "every node is in a region"
    );
    assert_eq!(
        in_metal
            .intersection(&in_glass)
            .copied()
            .collect::<BTreeSet<_>>(),
        on_interface,
        "the nodes in both regions are the interface nodes"
    );

    for (region, xx) in &sigma_xx {
        let lo = xx.values().copied().fold(f64::INFINITY, f64::min);
        let hi = xx.values().copied().fold(f64::NEG_INFINITY, f64::max);
        println!(
            "{region}: {} nodes, sigma_xx in [{lo:e}, {hi:e}] Pa, -E·α·ΔT = {:e} Pa",
            xx.len(),
            -s[region]
        );
    }
    let node = *on_interface.first().expect("an interface node");
    println!(
        "interface node {node}: sigma_xx metal {:e} Pa, glass {:e} Pa",
        sigma_xx["metal"][&node], sigma_xx["glass"][&node]
    );

    // With nodal_stress: false, the run writes no stress_nodal.json.
    let run = run_static(
        &thermal,
        &input(false),
        &rumi_structural::StaticOptions::default(),
        &runs_root,
    )
    .expect("structural run");
    let dir = runs_root.join(run.as_str());
    assert!(dir.join("stress.json").is_file(), "stress.json is written");
    assert!(
        !dir.join("stress_nodal.json").exists(),
        "nodal_stress: false writes no stress_nodal.json"
    );
}
