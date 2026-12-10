//! Roadmap row `interface-layers` (R14, ADR-0067): a joint between two regions through the steady run.
//!
//! oracle: closed-form the wall with a joint resistance (Incropera, *Fundamentals of Heat and Mass Transfer*,
//! ch. 3, "Contact resistance"): `two_slab.step` held at T₀ and T₁ at its ends with a joint h between `metal` and
//! `glass` carries q = (T₁ − T₀) / (L₁/k₁ + 1/h + L₂/k₂), each slab linear, the jump q / h. Read from the run's
//! files: `nodal.json` on the split mesh, `interfaces.json`, `export.json`. Property ADR-0010: a run id is the hash
//! of its inputs, and the joints are an input only when given.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::{Conductivity, Error, HeatGeneration, HeatTransferCoeff, Length, Temperature};
use rumi_thermal::{
    Axis, ElementOrder, ExportDetail, FacePlane, Joint, MeshSpec, SteadyLoads, run_steady_meshed,
    run_steady_meshed_joined,
};

use common::read_json;
use tolerances::{HEAT_FLOW_REL, TEMPERATURE_K};

const T0: f64 = 300.0;
const T1: f64 = 400.0;
const L1_MM: f64 = 30.0;
const L2_MM: f64 = 20.0;
const AREA_M2: f64 = 1e-4;
const K1: f64 = 10.0;
const K2: f64 = 1.0;
const H: f64 = 500.0;

fn fresh(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    root
}

fn step() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/two_slab.step")
}

fn spec(order: ElementOrder) -> MeshSpec {
    MeshSpec {
        size: Length::new(5.0),
        order,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    }
}

fn ends() -> [(FacePlane, Temperature); 2] {
    let plane = |z: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };
    [
        (plane(0.0), Temperature::new(T0)),
        (plane(L1_MM + L2_MM), Temperature::new(T1)),
    ]
}

fn k() -> BTreeMap<String, Conductivity> {
    BTreeMap::from([
        ("metal".to_string(), Conductivity::new(K1)),
        ("glass".to_string(), Conductivity::new(K2)),
    ])
}

fn loads<'a>(
    fixed: &'a [(FacePlane, Temperature)],
    k: &'a BTreeMap<String, Conductivity>,
) -> SteadyLoads<'a> {
    SteadyLoads {
        fixed,
        fixed_faces: &[],
        convection: &[],
        flux: &[],
        power: &[],
        k,
        q: HeatGeneration::default(),
        source: None,
    }
}

fn joint(a: &str, b: &str, h: f64) -> Joint {
    Joint {
        between: [a.to_string(), b.to_string()],
        h: HeatTransferCoeff::new(h),
    }
}

/// Every file of a run but its manifest, by name.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir)
        .expect("run directory")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.file_name().is_some_and(|n| n != "manifest.json"))
        .map(|path| {
            let name = path
                .file_name()
                .expect("name")
                .to_string_lossy()
                .into_owned();
            (name, std::fs::read(&path).expect("file"))
        })
        .collect()
}

fn wall_through_the_run(order: ElementOrder) {
    let runs_root = fresh(&format!("joints-{order:?}"));
    let (fixed, k) = (ends(), k());
    let run = run_steady_meshed_joined(
        &step(),
        &spec(order),
        &loads(&fixed, &k),
        ExportDetail::Regions,
        &BTreeMap::new(),
        &[joint("metal", "glass", H)],
        &runs_root,
    )
    .expect("thermal run with a joint");
    let dir = runs_root.join(run.as_str());
    let manifest = read_json(&dir.join("manifest.json"));
    assert!(
        manifest["inputs"].get("joints").is_some(),
        "joints is a run input"
    );

    let (l1, l2) = (L1_MM / 1000.0, L2_MM / 1000.0);
    let q = (T1 - T0) / (l1 / K1 + 1.0 / H + l2 / K2);
    let interfaces = read_json(&dir.join("interfaces.json"));
    let split = &interfaces[0];
    assert_eq!(
        (split["a"].as_str(), split["b"].as_str()),
        (Some("metal"), Some("glass"))
    );
    let first = split["first"].as_u64().expect("first") as usize;
    let copied: Vec<usize> = split["copied"]
        .as_array()
        .expect("copied")
        .iter()
        .map(|v| v.as_u64().expect("id") as usize)
        .collect();
    let flow = split["heat_flow_W"].as_f64().expect("heat flow");
    assert!(
        (flow + q * AREA_M2).abs() <= HEAT_FLOW_REL * q * AREA_M2,
        "joint flow {flow} W"
    );

    // nodal.json: the original ids, then the copies, each at its node's place and on the wall's profile.
    let nodal = read_json(&dir.join("nodal.json"));
    let nodal = nodal.as_array().expect("nodal");
    assert_eq!(nodal.len(), first + copied.len());
    let at = |n: usize| -> [f64; 3] {
        std::array::from_fn(|c| nodal[n]["xyz_mm"][c].as_f64().expect("xyz"))
    };
    for (i, &c) in copied.iter().enumerate() {
        assert_eq!(at(first + i), at(c), "copy {} of {c}", first + i);
        assert!(c < first);
    }
    for (n, entry) in nodal.iter().enumerate() {
        let z = at(n)[2] / 1000.0;
        let on_b = n >= first || z > l1;
        let want = if on_b {
            T1 - q * (l1 + l2 - z) / K2
        } else {
            T0 + q * z / K1
        };
        let got = entry["T_K"].as_f64().expect("T_K");
        assert!(
            (got - want).abs() <= TEMPERATURE_K,
            "node {n} at z {z} m: {got} K, want {want} K"
        );
    }
    // export.json: the regions share no node id any more; glass's nodes on z = 30 mm are the copies.
    let export = read_json(&dir.join("export.json"));
    let ids = |r: &str| -> Vec<usize> {
        export["regions"][r]["nodes"]
            .as_array()
            .expect("region nodes")
            .iter()
            .map(|v| v.as_u64().expect("id") as usize)
            .collect()
    };
    let (metal, glass) = (ids("metal"), ids("glass"));
    assert!(metal.iter().all(|n| !glass.contains(n)));
    assert!(glass.iter().any(|&n| n >= first));
    println!(
        "{order:?}: q = {q} W/m², jump {} K, {} copies",
        q / H,
        copied.len()
    );
}

#[test]
fn wall_with_a_joint_through_the_run_tet4() {
    wall_through_the_run(ElementOrder::Linear);
}

#[test]
fn wall_with_a_joint_through_the_run_tet10() {
    wall_through_the_run(ElementOrder::Quadratic);
}

/// No joint is the run as before: `run_steady_meshed_joined` with no joints and no tensor gives
/// `run_steady_meshed`'s run id and the same bytes in every file (built twice, the first removed between).
#[test]
fn no_joint_is_the_run_as_before() {
    let runs_root = fresh("joints-none");
    let (fixed, k) = (ends(), k());
    let joined = run_steady_meshed_joined(
        &step(),
        &spec(ElementOrder::Linear),
        &loads(&fixed, &k),
        ExportDetail::Faces,
        &BTreeMap::new(),
        &[],
        &runs_root,
    )
    .expect("thermal run");
    let dir = runs_root.join(joined.as_str());
    let written = files(&dir);
    assert!(!written.contains_key("interfaces.json"));
    std::fs::remove_dir_all(&dir).expect("remove the run");
    let before = run_steady_meshed(
        &step(),
        &spec(ElementOrder::Linear),
        &fixed,
        &[],
        &k,
        HeatGeneration::default(),
        &runs_root,
    )
    .expect("thermal run");
    assert_eq!(joined, before);
    assert_eq!(files(&runs_root.join(before.as_str())), written);
}

/// The thermal run directories under `runs_root`.
fn thermal_runs(runs_root: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(runs_root)
        .map(|d| d.map(|e| e.expect("entry").path()).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|p| {
            std::fs::read_to_string(p.join("manifest.json"))
                .is_ok_and(|m| m.contains("rumi-thermal"))
        })
        .collect()
}

/// A bad joint is refused as `joint` before a run directory exists.
#[test]
fn bad_joints_are_refused_before_the_run() {
    let runs_root = fresh("joints-refused");
    let (fixed, k) = (ends(), k());
    for (joints, want) in [
        (vec![joint("metal", "glass", 0.0)], "not positive"),
        (vec![joint("metal", "glass", f64::NAN)], "not positive"),
        (vec![joint("metal", "steel", H)], "no region \"steel\""),
        (vec![joint("metal", "metal", H)], "both are"),
        (
            vec![joint("metal", "glass", H), joint("glass", "metal", H)],
            "share no triangle",
        ),
    ] {
        match run_steady_meshed_joined(
            &step(),
            &spec(ElementOrder::Linear),
            &loads(&fixed, &k),
            ExportDetail::Faces,
            &BTreeMap::new(),
            &joints,
            &runs_root,
        ) {
            Err(Error::Failed {
                what: "joint",
                detail,
            }) => {
                assert!(detail.contains(want), "{detail}")
            }
            other => panic!("want Failed joint naming {want:?}, got {other:?}"),
        }
        assert!(
            thermal_runs(&runs_root).is_empty(),
            "a refused joint left a run"
        );
    }
}
