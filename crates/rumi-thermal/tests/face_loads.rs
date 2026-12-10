//! R14 (roadmap row `loads-by-face`): a heat flux on a named face. The bar with its z = 0 end held at T0
//! and the flux q″ into its z = L end has the plane wall's linear profile, and the held end gives the
//! heat back.
//!
//! oracle: closed-form steady conduction in a plane wall with one face held and a flux on the other, no
//! source: T(z) = T0 + q″ z / k, and the held face's heat flow into the body is −q″ A (Incropera and
//! DeWitt, *Fundamentals of Heat and Mass Transfer*, the plane wall with a prescribed surface flux). A
//! linear field, which Tet4 holds to round-off, so `TEMPERATURE_K` and `HEAT_FLOW_REL` carry over from
//! the O1 bar: the same 5 mm mesh of the same bar, the same 300 K to 400 K span, and a flux adds a load
//! vector only, not a stiffness term, so cond(K) is the O1 bar's with one end free (larger by a factor
//! of about 4, the ratio of the fixed-free and fixed-fixed lowest modes, still far inside the margin).
//!
//! Beyond the row's approved oracles (own closed form): a power P on the same end is the flux P / A, so
//! the same profile with q″ = P / A.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::tolerance::COINCIDENT;
use rumi_core::{Conductivity, HeatFlow, HeatFlux, HeatGeneration, Length, Temperature};
use rumi_mesh::VolumeMesh;
use rumi_thermal::{
    Axis, ElementOrder, ExportDetail, FacePlane, Flux, MeshSpec, Power, RunId, SteadyLoads,
    run_steady_meshed, run_steady_meshed_exporting, run_steady_on_mesh_exporting,
};

use common::read_json;

const T0: f64 = 300.0;
const LENGTH_MM: f64 = 100.0;
/// The bar's section, 10 mm × 10 mm, in m².
const AREA_M2: f64 = 1e-4;
/// W/(m·K).
const K: f64 = 10.0;
/// W/m²: a 100 K rise over the bar, q″ L / k.
const Q_FLUX: f64 = 1e4;

fn step() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step")
}

fn spec() -> MeshSpec {
    MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Linear,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    }
}

fn plane(z: f64) -> FacePlane {
    FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    }
}

fn fresh(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    root
}

/// The one boundary tag of `mesh` whose nodes all lie in the plane z = `z0` mm.
fn tag_at(mesh: &VolumeMesh, z0: f64) -> String {
    let tol = COINCIDENT.length().value();
    let mut tags = mesh.boundary.iter().filter(|(_, tris)| {
        tris.iter()
            .flatten()
            .all(|&n| (mesh.nodes[n].z.value() - z0).abs() <= tol)
    });
    let (tag, _) = tags
        .next()
        .unwrap_or_else(|| panic!("a tag on z = {z0} mm"));
    assert!(tags.next().is_none(), "one tag on z = {z0} mm");
    tag.clone()
}

/// The bar meshed under `root`, its z = 0 end at `T0`, with `flux` or `power` on its z = L end (the
/// closure gets that end's tag). Returns the run's directory and the two ends' tags, z = 0 first.
fn loaded_bar(
    root: &Path,
    flux: Option<HeatFlux>,
    power: Option<HeatFlow>,
) -> (PathBuf, [String; 2]) {
    let (mesh_run, mesh) =
        rumi_mesh_gmsh::mesh_step_spec(&step(), &spec(), root).expect("gmsh mesh of the bar");
    let ends = [tag_at(&mesh, 0.0), tag_at(&mesh, LENGTH_MM)];
    let fixed = [(plane(0.0), Temperature::new(T0))];
    let k = BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(K))]);
    let flux: Vec<Flux> = flux
        .map(|q| Flux {
            face: ends[1].clone(),
            q,
        })
        .into_iter()
        .collect();
    let power: Vec<Power> = power
        .map(|p| Power {
            face: ends[1].clone(),
            p,
        })
        .into_iter()
        .collect();
    let loads = SteadyLoads {
        fixed: &fixed,
        fixed_faces: &[],
        convection: &[],
        flux: &flux,
        power: &power,
        k: &k,
        q: HeatGeneration::default(),
        source: None,
    };
    let run = run_steady_on_mesh_exporting(&mesh, &mesh_run.id, &loads, ExportDetail::Faces, root)
        .expect("thermal run");
    (root.join(run.as_str()), ends)
}

/// Asserts the profile T0 + `q_flux` z / k at every node of the run in `dir`, and the ends' heat flows
/// −`q_flux` A and +`q_flux` A.
fn assert_wall(dir: &Path, ends: &[String; 2], q_flux: f64) {
    let nodal = read_json(&dir.join("nodal.json"));
    let nodes = nodal.as_array().expect("nodal.json is an array");
    assert!(!nodes.is_empty());
    let mut worst: f64 = 0.0;
    for n in nodes {
        let z = Length::new(n["xyz_mm"][2].as_f64().expect("xyz_mm[2]")).m();
        let t = n["T_K"].as_f64().expect("T_K");
        let want = T0 + q_flux * z / K;
        worst = worst.max((t - want).abs());
        assert!(
            (t - want).abs() <= tolerances::TEMPERATURE_K,
            "T = {t} K at z = {z} m, want {want} K"
        );
    }
    println!("largest nodal temperature error: {worst:.3e} K");

    let heat = q_flux * AREA_M2;
    let reactions = read_json(&dir.join("reactions.json"));
    let reactions = reactions.as_object().expect("reactions.json is an object");
    assert_eq!(
        reactions.keys().collect::<Vec<_>>(),
        ends.iter().collect::<Vec<_>>(),
        "the held end and the loaded end, no other tag"
    );
    let flow = |tag: &String| reactions[tag].as_f64().expect("a heat flow in W");
    let (held, loaded) = (flow(&ends[0]), flow(&ends[1]));
    println!(
        "held end: {held:.9} W (want {:.9} W); loaded end: {loaded:.9} W",
        -heat
    );
    assert!(
        (held + heat).abs() <= tolerances::HEAT_FLOW_REL * heat,
        "the held end carries {held} W, want {} W",
        -heat
    );
    assert!(
        (loaded - heat).abs() <= tolerances::HEAT_FLOW_REL * heat,
        "the loaded end carries {loaded} W, want {heat} W"
    );
    assert!(
        (held + loaded).abs() <= tolerances::HEAT_FLOW_REL * heat,
        "no source: the flows sum to zero, not {} W",
        held + loaded
    );
}

#[test]
fn rod_with_an_end_flux_has_the_linear_profile() {
    let root = fresh("face_loads_flux");
    let (dir, ends) = loaded_bar(&root, Some(HeatFlux::new(Q_FLUX)), None);
    println!("thermal run: {}", dir.display());
    assert_wall(&dir, &ends, Q_FLUX);
    // A flux out of the bar cools it by the same profile.
    let (dir, ends) = loaded_bar(&root, Some(HeatFlux::new(-Q_FLUX / 4.0)), None);
    let nodal = read_json(&dir.join("nodal.json"));
    for n in nodal.as_array().expect("nodal.json is an array") {
        let z = Length::new(n["xyz_mm"][2].as_f64().expect("xyz_mm[2]")).m();
        let want = T0 - Q_FLUX / 4.0 * z / K;
        assert!((n["T_K"].as_f64().expect("T_K") - want).abs() <= tolerances::TEMPERATURE_K);
    }
    let reactions = read_json(&dir.join("reactions.json"));
    let heat = Q_FLUX / 4.0 * AREA_M2;
    let out = reactions[ends[1].as_str()]
        .as_f64()
        .expect("the loaded end");
    assert!((out + heat).abs() <= tolerances::HEAT_FLOW_REL * heat);
}

#[test]
fn a_power_on_the_end_is_the_flux_p_over_a() {
    // P = q″ A = 1 W on the 1e-4 m² end.
    let root = fresh("face_loads_power");
    let (dir, ends) = loaded_bar(&root, None, Some(HeatFlow::new(Q_FLUX * AREA_M2)));
    println!("thermal run: {}", dir.display());
    assert_wall(&dir, &ends, Q_FLUX);
}

#[test]
fn a_flux_and_a_power_on_one_end_add() {
    // q″ and P = q″ A together are twice the flux: the profile of 2 q″ (the solve is linear in its loads).
    let root = fresh("face_loads_both");
    let (dir, ends) = loaded_bar(
        &root,
        Some(HeatFlux::new(Q_FLUX / 2.0)),
        Some(HeatFlow::new(Q_FLUX / 2.0 * AREA_M2)),
    );
    assert_wall(&dir, &ends, Q_FLUX);
}

#[test]
fn no_load_by_face_is_the_run_as_before() {
    // oracle: property ADR-0010: a run id is the hash of its inputs, and each load by face is an input
    // only when given, so the loads with none of them are `run_steady_meshed`'s run.
    let root = fresh("face_loads_none");
    let fixed = [
        (plane(0.0), Temperature::new(T0)),
        (plane(LENGTH_MM), Temperature::new(400.0)),
    ];
    let k = BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(K))]);
    let q = HeatGeneration::new(1e5);
    let before: RunId =
        run_steady_meshed(&step(), &spec(), &fixed, &[], &k, q, &root).expect("thermal run");
    let loads = SteadyLoads {
        fixed: &fixed,
        fixed_faces: &[],
        convection: &[],
        flux: &[],
        power: &[],
        k: &k,
        q,
        source: None,
    };
    let after = run_steady_meshed_exporting(&step(), &spec(), &loads, ExportDetail::Faces, &root)
        .expect("thermal run");
    assert_eq!(after, before);
}
