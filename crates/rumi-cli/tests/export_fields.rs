//! R13 (roadmap row `export-fields`): the `export` field of a `thermal_steady` or `structural_static`
//! request asks for ADR-0062's keys; the run is the one the core call gives, and a request without the
//! field, or with `"faces"`, is the run it was before.
//!
//! oracle: property same inputs give the same run id (ADR-0010 content hash); spec ADR-0062 for the keys.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rumi_core::{BodyForce, Conductivity, Cte, HeatGeneration, Length, Ratio, Stress, Temperature};
use rumi_mcp::call;
use rumi_mesh::{FieldExport, FullExport};
use rumi_mesh_gmsh::{ElementOrder, MeshSpec};
use rumi_structural::{
    Axis, ElasticMaterial, ExportDetail, FacePlane, RunId, StaticInput, run_static,
};
use rumi_thermal::{SteadyLoads, run_steady_meshed_exporting};
use serde_json::json;

#[test]
fn the_export_field_gives_the_core_runs() {
    let runs =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("the_export_field_gives_the_core_runs");
    let _ = std::fs::remove_dir_all(&runs);
    let step = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/bar.step");
    let thermal_request = |export: Option<&str>| {
        let mut request = json!({
            "mesh": {"step_path": step, "size_mm": 5.0, "order": "linear"},
            "fixed": [
                {"axis": "z", "at_mm": 0.0, "t_k": 350.0},
                {"axis": "z", "at_mm": 100.0, "t_k": 350.0}
            ],
            "conductivity_w_per_m_k": {"gmsh:1": 1.0}
        });
        if let Some(export) = export {
            request["export"] = export.into();
        }
        request.to_string()
    };
    let plain = call("thermal_steady", &thermal_request(None), &runs).expect("thermal call");
    let faces =
        call("thermal_steady", &thermal_request(Some("faces")), &runs).expect("thermal call");
    assert_eq!(plain.run_id, faces.run_id, "`faces` is the default");
    let thermal =
        call("thermal_steady", &thermal_request(Some("regions")), &runs).expect("thermal call");
    assert_ne!(thermal.run_id, plain.run_id);

    let plane = |axis, at: f64| FacePlane {
        axis,
        at: Length::new(at),
    };
    let t = Temperature::new(350.0);
    let k = BTreeMap::from([("gmsh:1".to_string(), Conductivity::new(1.0))]);
    let direct = run_steady_meshed_exporting(
        &step,
        &MeshSpec {
            size: Length::new(5.0),
            order: ElementOrder::Linear,
            boolean_tolerance: rumi_core::tolerance::IMPORT_BOOLEAN.length(),
        },
        &SteadyLoads {
            fixed: &[(plane(Axis::Z, 0.0), t), (plane(Axis::Z, 100.0), t)],
            fixed_faces: &[],
            convection: &[],
            flux: &[],
            power: &[],
            k: &k,
            q: HeatGeneration::default(),
            source: None,
        },
        ExportDetail::Regions,
        &runs,
    )
    .expect("direct thermal");
    assert_eq!(thermal.run_id, direct.as_str());

    let structural_request = |export: Option<&str>| {
        let mut request = json!({
            "thermal_run_id": thermal.run_id,
            "t_ref_k": 293.15,
            "materials": {"gmsh:1": {"e_pa": 69e9, "nu": 0.33, "alpha_per_k": 2.3e-5}},
            "rollers": [
                {"axis": "z", "at_mm": 0.0, "fix": "z"},
                {"axis": "x", "at_mm": 0.0, "fix": "x"},
                {"axis": "y", "at_mm": 0.0, "fix": "y"}
            ]
        });
        if let Some(export) = export {
            request["export"] = export.into();
        }
        request.to_string()
    };
    let plain = call("structural_static", &structural_request(None), &runs).expect("structural");
    let faces = call(
        "structural_static",
        &structural_request(Some("faces")),
        &runs,
    )
    .expect("structural");
    assert_eq!(plain.run_id, faces.run_id, "`faces` is the default");
    let out = call(
        "structural_static",
        &structural_request(Some("stress")),
        &runs,
    )
    .expect("structural");
    let materials = BTreeMap::from([(
        "gmsh:1".to_string(),
        ElasticMaterial {
            e: Stress::new(69e9),
            nu: Ratio::new(0.33),
            alpha: Cte::new(2.3e-5),
        },
    )]);
    let thermal_id: RunId = serde_json::from_value(thermal.run_id.clone().into()).unwrap();
    let direct = run_static(
        &thermal_id,
        &StaticInput {
            t_ref: Temperature::new(293.15),
            materials: &materials,
            body_force: [BodyForce::default(); 3],
            rollers: &[
                (plane(Axis::Z, 0.0), Axis::Z),
                (plane(Axis::X, 0.0), Axis::X),
                (plane(Axis::Y, 0.0), Axis::Y),
            ],
            mounts: &[],
            nodal_stress: false,
        },
        &rumi_structural::StaticOptions {
            export: ExportDetail::Stress,
            ..Default::default()
        },
        &runs,
    )
    .expect("direct structural");
    assert_eq!(out.run_id, direct.as_str());

    // The files: the thermal run's regions, the structural run's stress, each read by both readers.
    let read = |id: &str| {
        let text = std::fs::read_to_string(runs.join(id).join("export.json")).expect("export.json");
        let _: FieldExport = serde_json::from_str(&text).expect("a version 1 reader");
        serde_json::from_str::<FullExport>(&text).expect("the extended reader")
    };
    assert!(read(&thermal.run_id).regions["gmsh:1"].cells.is_some());
    let structural = read(&out.run_id);
    assert!(structural.faces.values().all(|f| f.sigma_pa.is_some()));
    assert!(structural.regions["gmsh:1"].peak_tensile_pa.is_some());
    assert!(read(&plain.run_id).regions.is_empty());

    // Any other value is refused before anything runs.
    let e = call(
        "structural_static",
        &structural_request(Some("everything")),
        &runs,
    )
    .expect_err("an unknown export value");
    assert_eq!(e.kind, "invalid_request", "{e:?}");
}
