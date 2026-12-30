//! R13 (roadmap row `export-fields`): a thermal run's `export.json` carries, on request, each face's region
//! and each region's nodes, cells and temperature (ADR-0062), and the bar's linear profile is read back
//! from it at every node of the region, mid-edge nodes included.
//!
//! oracle: closed-form steady conduction along a bar between two fixed ends, no source:
//! T(z) = T0 + (T1 − T0) z / L (Incropera and DeWitt, *Fundamentals of Heat and Mass Transfer*, the plane
//! wall). A linear field, which the elements hold to round-off. spec ADR-0062 for the keys.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::{Conductivity, HeatGeneration, Length, Temperature};
use rumi_mesh::{FieldExport, FullExport};
use rumi_thermal::{
    Axis, ElementOrder, ExportDetail, FacePlane, MeshSpec, RunId, SteadyLoads, run_steady_meshed,
    run_steady_meshed_exporting,
};

use common::read_json;

const T0: f64 = 300.0;
const T1: f64 = 400.0;
const LENGTH_MM: f64 = 100.0;

/// The 10 × 10 × 100 mm bar (`fixtures/README.md`) at 5 mm Tet10, its ends at `T0` and `T1`, run with
/// `detail`, or by `run_steady_meshed` when `detail` is `None`.
fn bar(detail: Option<ExportDetail>, runs_root: &Path) -> RunId {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let plane = |z: f64| FacePlane {
        axis: Axis::Z,
        at: Length::new(z),
    };
    let spec = MeshSpec {
        size: Length::new(5.0),
        order: ElementOrder::Quadratic,
        boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
    };
    let fixed = [
        (plane(0.0), Temperature::new(T0)),
        (plane(LENGTH_MM), Temperature::new(T1)),
    ];
    let k = BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(1.0))]);
    let q = HeatGeneration::default();
    match detail {
        Some(detail) => {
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
            run_steady_meshed_exporting(&step, &spec, &loads, detail, runs_root)
        }
        None => run_steady_meshed(&step, &spec, &fixed, &[], &k, q, runs_root),
    }
    .expect("thermal run")
}

fn profile(z_mm: f64) -> f64 {
    T0 + (T1 - T0) * z_mm / LENGTH_MM
}

#[test]
fn bar_profile_reads_back_from_the_region() {
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("export_fields_bar");
    let _ = std::fs::remove_dir_all(&runs_root);
    let run = bar(Some(ExportDetail::Regions), &runs_root);
    let dir = runs_root.join(run.as_str());
    let text = std::fs::read_to_string(dir.join("export.json")).expect("export.json");
    println!("export: {}", dir.join("export.json").display());
    let export: FullExport = serde_json::from_str(&text).expect("the extended reader");
    let v1: FieldExport = serde_json::from_str(&text).expect("a version 1 reader reads the export");
    assert_eq!(export.version, 1);
    assert_eq!(v1.faces.len(), export.faces.len());
    for (tag, face) in &export.faces {
        assert_eq!(face.region.as_deref(), Some("gmsh:1"), "{tag}");
        assert_eq!(v1.faces[tag].t_k, face.t_k, "{tag}");
        assert!(face.sigma_pa.is_none() && face.u_mm.is_none(), "{tag}");
    }

    let region = &export.regions["gmsh:1"];
    let nodes = region.nodes.as_ref().expect("region nodes");
    let all: Vec<u64> = read_json(&dir.join("nodal.json"))
        .as_array()
        .expect("nodal.json is an array")
        .iter()
        .map(|n| n["id"].as_u64().expect("node id"))
        .collect();
    assert_eq!(nodes, &all, "the one region lists every node, ascending");
    let cells = &region.cells.as_ref().expect("region cells")["tet10"];
    assert!(!cells.is_empty() && cells.iter().all(|c| c.len() == 10));
    let xyz = region.xyz_mm.as_ref().expect("region xyz_mm");
    let t = region.t_k.as_ref().expect("region T_K");
    assert_eq!((xyz.len(), t.len()), (nodes.len(), nodes.len()));
    let mut worst: f64 = 0.0;
    for (p, t) in xyz.iter().zip(t) {
        let err = (t - profile(p[2])).abs();
        worst = worst.max(err);
        assert!(
            err <= tolerances::TEMPERATURE_K,
            "T at {p:?}: error {err} K"
        );
    }
    println!(
        "{} nodes, {} cells, largest error {worst:.3e} K",
        nodes.len(),
        cells.len()
    );
    assert!(region.u_mm.is_none() && region.sigma_pa.is_none() && region.peak_tensile_pa.is_none());
}

#[test]
fn an_export_nobody_asked_more_of_is_version_1_as_before() {
    // oracle: spec ADR-0062: `ExportDetail::Faces` is ADR-0018's file and the run `run_steady_meshed` gives.
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("export_fields_default");
    let _ = std::fs::remove_dir_all(&runs_root);
    let plain = bar(None, &runs_root);
    assert_eq!(bar(Some(ExportDetail::Faces), &runs_root), plain);
    let value = read_json(&runs_root.join(plain.as_str()).join("export.json"));
    let top: Vec<&str> = value
        .as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(top, ["faces", "frame", "run", "upstream", "version"]);
    for (tag, face) in value["faces"].as_object().expect("faces") {
        let keys: Vec<&str> = face
            .as_object()
            .expect("face")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(keys, ["T_K", "nodes", "xyz_mm"], "{tag}");
    }
    let stress = bar(Some(ExportDetail::Stress), &runs_root);
    assert_ne!(stress, plain, "the detail is a run input");
}
