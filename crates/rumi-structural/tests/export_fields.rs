//! R13 (roadmap row `export-fields`): a structural run's `export.json` carries, on request, the stress at
//! the nodes of tagged faces, each region's nodes, cells, temperature, displacement and stress, and each
//! region's peak tensile stress and the force on each support (ADR-0062), and the constrained bar's stress and
//! end reactions are read back from it.
//!
//! oracle: closed-form uniaxially constrained thermal expansion (Timoshenko and Goodier, *Theory of
//! Elasticity*, thermal stress): ε_zz = 0 with traction-free lateral faces gives σ_zz = −EαΔT and every
//! other component zero, so the largest principal stress is zero and each end support carries EαΔT times
//! the section. A linear field, so Tet10 holds it to round-off. spec ADR-0062 for the keys.

mod common;
mod tolerances;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rumi_core::{BodyForce, Conductivity, Cte, HeatGeneration, Length, Ratio, Stress, Temperature};
use rumi_mesh::{FieldExport, FullExport, SupportKind};
use rumi_structural::{
    Axis, ElasticMaterial, ExportDetail, FacePlane, RunId, StaticInput, run_static,
};
use rumi_thermal::{ElementOrder, MeshSpec};

use common::{read_json, upstream_of};

const T_REF: f64 = 293.15;
const T_HOT: f64 = 313.15;
const LENGTH_MM: f64 = 100.0;
const E: f64 = 69e9;
const NU: f64 = 0.33;
const ALPHA: f64 = 2.3e-5;

fn plane(axis: Axis, at: f64) -> FacePlane {
    FacePlane {
        axis,
        at: Length::new(at),
    }
}

/// The bar of `constrained_bar.rs` (5 mm Tet10, both ends at 313.15 K, rollers on both ends and on x = 0 and
/// y = 0), run with `detail`, or with default options when `detail` is `None`. Returns the thermal and the
/// structural run.
fn bar(detail: Option<ExportDetail>, runs_root: &Path) -> (RunId, RunId) {
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let hot = Temperature::new(T_HOT);
    let thermal = rumi_thermal::run_steady_meshed(
        &step,
        &MeshSpec {
            size: Length::new(5.0),
            order: ElementOrder::Quadratic,
            boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        },
        &[(plane(Axis::Z, 0.0), hot), (plane(Axis::Z, LENGTH_MM), hot)],
        &[],
        &BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(1.0))]),
        HeatGeneration::default(),
        runs_root,
    )
    .expect("thermal run");
    let materials = BTreeMap::from([(
        "gmsh:1".to_string(),
        ElasticMaterial {
            e: Stress::new(E),
            nu: Ratio::new(NU),
            alpha: Cte::new(ALPHA),
        },
    )]);
    let rollers = [
        (plane(Axis::Z, 0.0), Axis::Z),
        (plane(Axis::Z, LENGTH_MM), Axis::Z),
        (plane(Axis::X, 0.0), Axis::X),
        (plane(Axis::Y, 0.0), Axis::Y),
    ];
    let input = StaticInput {
        t_ref: Temperature::new(T_REF),
        materials: &materials,
        body_force: [BodyForce::default(); 3],
        rollers: &rollers,
        mounts: &[],
        nodal_stress: false,
    };
    let run = match detail {
        Some(detail) => run_static(
            &thermal,
            &input,
            &rumi_structural::StaticOptions {
                export: detail,
                ..Default::default()
            },
            runs_root,
        ),
        None => run_static(
            &thermal,
            &input,
            &rumi_structural::StaticOptions::default(),
            runs_root,
        ),
    }
    .expect("structural run");
    (thermal, run)
}

fn export_of(runs_root: &Path, run: &RunId) -> (String, FullExport) {
    let path = runs_root.join(run.as_str()).join("export.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let full = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    (text, full)
}

/// Asserts every σ of `sigma` is (0, 0, −EαΔT, 0, 0, 0) within `STRESS_REL` of EαΔT.
fn assert_bar_stress(what: &str, sigma: &[[f64; 6]]) {
    let s = E * ALPHA * (T_HOT - T_REF);
    let want = [0.0, 0.0, -s, 0.0, 0.0, 0.0];
    assert!(!sigma.is_empty(), "{what}: no stress");
    for (i, sig) in sigma.iter().enumerate() {
        for k in 0..6 {
            let rel = (sig[k] - want[k]).abs() / s;
            assert!(
                rel <= tolerances::STRESS_REL,
                "{what} entry {i} sigma[{k}]: relative error {rel}"
            );
        }
    }
}

#[test]
fn constrained_bar_stress_reads_back_from_the_export() {
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("export_fields_bar");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (thermal, run) = bar(Some(ExportDetail::Regions), &runs_root);
    let dir = runs_root.join(run.as_str());
    let (text, export) = export_of(&runs_root, &run);
    println!("export: {}", dir.join("export.json").display());
    assert_eq!(export.version, 1);
    assert_eq!(export.run, run.as_str());
    assert_eq!(export.upstream[0], thermal.as_str());
    assert_eq!(
        upstream_of(&read_json(&dir.join("manifest.json"))),
        thermal.as_str()
    );

    // A version 1 reader reads it, and reads the faces' displacement.
    let v1: FieldExport = serde_json::from_str(&text).expect("a version 1 reader reads the export");
    assert_eq!(v1.faces.len(), export.faces.len());

    // On every tagged face: its region, and the bar's stress at its nodes.
    assert!(!export.faces.is_empty());
    for (tag, face) in &export.faces {
        assert_eq!(face.region.as_deref(), Some("gmsh:1"), "{tag}");
        let sigma = face
            .sigma_pa
            .as_ref()
            .unwrap_or_else(|| panic!("{tag}: sigma_Pa"));
        assert_eq!(sigma.len(), face.nodes.len(), "{tag}");
        assert_bar_stress(tag, sigma);
        assert_eq!(v1.faces[tag].u_mm, face.u_mm, "{tag}");
        let t = face.t_k.as_ref().unwrap_or_else(|| panic!("{tag}: T_K"));
        assert!(
            t.iter()
                .all(|t| (t - T_HOT).abs() <= tolerances::TEMPERATURE_K),
            "{tag}: T_K"
        );
    }

    // In the region: every node of the run, its cells, and the fields index for index.
    let region = &export.regions["gmsh:1"];
    let nodal = read_json(&dir.join("nodal.json"));
    let all: Vec<u64> = nodal
        .as_array()
        .expect("nodal.json is an array")
        .iter()
        .map(|n| n["id"].as_u64().expect("node id"))
        .collect();
    let nodes = region.nodes.as_ref().expect("region nodes");
    assert_eq!(nodes, &all, "the one region lists every node, ascending");
    let cells = &region.cells.as_ref().expect("region cells")["tet10"];
    let tets = read_json(&dir.join("stress.json"));
    assert_eq!(cells.len(), tets.as_array().expect("stress.json").len());
    assert!(cells.iter().all(|c| c.len() == 10));
    let sigma = region.sigma_pa.as_ref().expect("region sigma_Pa");
    assert_eq!(sigma.len(), nodes.len());
    assert_bar_stress("gmsh:1", sigma);
    let u = region.u_mm.as_ref().expect("region u_mm");
    let xyz = region.xyz_mm.as_ref().expect("region xyz_mm");
    let lateral = (1.0 + NU) * ALPHA * (T_HOT - T_REF);
    for (p, u) in xyz.iter().zip(u) {
        let want = [lateral * p[0], lateral * p[1], 0.0];
        for k in 0..3 {
            assert!(
                (u[k] - want[k]).abs() <= tolerances::DISPLACEMENT_MM,
                "u[{k}] at {p:?}"
            );
        }
    }
    assert_eq!(region.t_k.as_ref().expect("region T_K").len(), nodes.len());

    // The bar is in compression along z and stress-free across it: the largest principal stress is zero.
    let s = E * ALPHA * (T_HOT - T_REF);
    let peak = region.peak_tensile_pa.expect("peak_tensile_Pa");
    let at = region.peak_tensile_node.expect("peak_tensile_node");
    println!("peak tensile stress {peak:.3e} Pa at node {at}, EαΔT = {s:.3e} Pa");
    assert!(
        peak.abs() <= tolerances::STRESS_REL * s,
        "peak tensile {peak} Pa"
    );
    assert!(
        nodes.binary_search(&at).is_ok(),
        "peak node {at} is a node of the region"
    );

    // What each support carries: the end rollers hold E α ΔT over the 10 × 10 mm section (the support at
    // z = 0 pushes the bar along +z, the one at z = L along −z); the lateral rollers carry nothing.
    let push = s * 1e-4;
    let want = [[0.0, 0.0, push], [0.0, 0.0, -push], [0.0; 3], [0.0; 3]];
    assert_eq!(export.reactions.len(), want.len());
    for (k, (r, want)) in export.reactions.iter().zip(want).enumerate() {
        assert_eq!((r.kind, r.index), (SupportKind::Roller, k as u64));
        println!("roller {k}: {:?} N", r.force_n);
        for (c, (got, want)) in r.force_n.iter().zip(want).enumerate() {
            let err = (got - want).abs();
            assert!(
                err <= tolerances::STRESS_REL * push,
                "roller {k} force[{c}]: {got} N"
            );
        }
    }
}

#[test]
fn an_export_nobody_asked_more_of_is_version_1_as_before() {
    // oracle: spec ADR-0062: `ExportDetail::Faces` is ADR-0018's file and the run `run_static` gives with default options;
    // `ExportDetail::Stress` adds `region`, `sigma_Pa` and the peak, and no region nodes or cells.
    let runs_root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("export_fields_default");
    let _ = std::fs::remove_dir_all(&runs_root);
    let (_, plain) = bar(None, &runs_root);
    let (_, faces) = bar(Some(ExportDetail::Faces), &runs_root);
    assert_eq!(
        plain, faces,
        "the default detail is the run run_static gives with default options"
    );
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
        assert_eq!(keys, ["nodes", "u_mm", "xyz_mm"], "{tag}");
    }

    let (_, stress) = bar(Some(ExportDetail::Stress), &runs_root);
    assert_ne!(stress, plain, "the detail is a run input");
    let (_, export) = export_of(&runs_root, &stress);
    for (tag, face) in &export.faces {
        assert_bar_stress(
            tag,
            face.sigma_pa
                .as_ref()
                .unwrap_or_else(|| panic!("{tag}: sigma_Pa")),
        );
    }
    let region = &export.regions["gmsh:1"];
    assert!(region.peak_tensile_pa.is_some());
    assert!(region.nodes.is_none() && region.cells.is_none() && region.sigma_pa.is_none());
    assert_eq!(export.reactions.len(), 4, "one per roller");
}
